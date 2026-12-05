//! FrankenSQLite STRICT WAL + FTS5 persistence store for `souls_anthropophagy.db`.

pub mod schema;

use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::Utc;
use serde::de::DeserializeOwned;
use serde::Serialize;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteRow, SqliteSynchronous,
};
use sqlx::{Row, SqlitePool};
use souls_protocol::{
    compute_derived_scores, AnthropophagyDossierDto, AnthropophagyOverviewDto,
    AnthropophagyQueryFilterDto, AnthropophagyRepoSummaryDto, AnthropophagyRunRecordDto,
    AnthropophagySolutionDto, AnthropophagySolutionsPageDto, AnthropophagyStage,
    AnthropophagyViewPreset, ArchitecturalTopology, BatchHumanDecisionDto, BlobArtifactDto,
    BlobQualityScoreDto, Block3JustificationDto, BurdenLevel, CannibalizationAction,
    CapabilityNaturePrimary, CategoryMacro, DegradationBehavior, DisciplineDependency,
    EmbargoStatus, EssenceArtifactDto, ExtractionHorizon, FitLevel4, HumanDecision,
    HumanDecisionUpdateDto, HumanPriority, IntegrationType, LandingVector, LicensePolicyStatus,
    PipelineStatus, RepoKind, RiskLevel4, Scale5, ScoringWeightsDto,
    SolutionHistorySnapshotDto, SwarmDebateDto, TargetCrate, TemporalStability,
    TerminalClassification,
};

use crate::blob_quality::{evaluate_blob_quality, sha256_hex};
use crate::error::AnthropophagyError;
use schema::ANTHROPOPHAGY_DDL_MANIFEST;

const SOLUTION_SELECT_COLUMNS: &str =
    "r.project_name, r.repo_url, r.batch_id, r.user_tags_json, r.intake_context_note,
     r.pipeline_status, r.last_completed_stage, r.analyzed_version, r.latest_online_version,
     r.version_drift_detected, r.stars_count, r.spdx_license, r.license_policy_status,
     r.stack_base_json, r.repo_kind, r.human_decision, r.human_priority, r.human_notes,
     r.human_decided_at, r.retry_count, r.last_error,
     s.declared_description, s.original_proposal_summary,
     s.lens_a_product_ux, s.lens_b_architecture, s.lens_c_operations,
     s.swarm_synthesis, s.existing_engine_overlap, s.decision_rationale, s.executive_verdict,
     s.optimistic_cannibalization_bullets_json, s.primary_risk, s.red_line_constraint,
     s.observations, s.where_ai_should_not_enter, s.gold_to_extract, s.deep_pattern,
     s.transplantable_core, s.logic_math_heuristic, s.real_structural_problem,
     s.technical_nuance, s.integration_exact_role,
     s.must_components_product_ux_json, s.must_components_architecture_json, s.must_components_operations_json,
     s.detected_toxic_deps_json, s.do_not_absorb_json,
     s.terminal_classification, s.cannibalization_action, s.category_macro, s.category_sub,
     s.extraction_horizon, s.integration_type, s.capability_nature_primary, s.architectural_topology,
     s.landing_vectors_json, s.target_crates_json,
     s.temporal_stability, s.bare_metal_fit, s.extractability_level, s.runtime_sovereignty_fit,
     s.local_first_fit, s.operability_level, s.adoptability_friction, s.sustainability_level,
     s.maintenance_evolution_burden, s.observability_recoverability, s.degradation_behavior,
     s.imperfection_tolerance, s.discipline_dependency, s.entropy_lockin_risk,
     s.design_misuse_risk, s.ethics_regulatory_risk,
     s.score_human_flow_value, s.score_novelty_delta, s.score_philosophical_fit,
     s.score_bare_metal_fit, s.score_architectural_extractability, s.score_operability,
     s.score_runtime_sovereignty, s.score_model_logic_value, s.score_ethics_safety,
     s.score_creep_risk, s.score_intrinsic_risk,
     s.score_final, s.score_overall_fit, s.score_architectural_priority,
     s.score_human_product_priority, s.score_absorption_readiness,
     s.score_operational_priority, s.score_sustainability_adjusted_fit,
     s.valid_from, s.valid_to, s.embargo_status, s.engine_signature, s.sgr_checkpoint_block, s.analyzed_at";

/// Thread-safe asynchronous SQLite STRICT WAL store for Souls Anthropophagy.
#[derive(Clone)]
pub struct AnthropophagyStore {
    pool: SqlitePool,
    db_path: PathBuf,
}

impl AnthropophagyStore {
    /// Opens (or creates) `souls_anthropophagy.db` with Win32-safe WAL PRAGMAs and applies DDL.
    pub async fn open(db_path: &Path) -> Result<Self, AnthropophagyError> {
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let options = SqliteConnectOptions::new()
            .filename(db_path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_millis(5000))
            .foreign_keys(true)
            .pragma("temp_store", "MEMORY")
            .pragma("cache_size", "-64000")
            .pragma("auto_vacuum", "NONE");

        let pool = SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(options)
            .await?;

        // Drop and recreate views on open so schema view updates apply seamlessly to existing DBs.
        sqlx::raw_sql("DROP VIEW IF EXISTS vw_quarantine_radar;")
            .execute(&pool)
            .await?;

        sqlx::raw_sql(ANTHROPOPHAGY_DDL_MANIFEST)
            .execute(&pool)
            .await?;

        // Migrate legacy FTS5 triggers (which lacked `rowid` keying) without dropping user data.
        let trigger_sql: Option<String> = sqlx::query_scalar(
            "SELECT sql FROM sqlite_master WHERE type = 'trigger' AND name = 'trg_anthro_sol_au'",
        )
        .fetch_optional(&pool)
        .await?;
        if trigger_sql
            .as_deref()
            .is_some_and(|s| !s.to_ascii_lowercase().contains("rowid"))
        {
            sqlx::raw_sql(
                "DROP TRIGGER IF EXISTS trg_anthro_sol_ai;
                 DROP TRIGGER IF EXISTS trg_anthro_sol_ad;
                 DROP TRIGGER IF EXISTS trg_anthro_sol_au;
                 CREATE TRIGGER IF NOT EXISTS trg_anthro_sol_ai
                 AFTER INSERT ON anthropophagy_solutions BEGIN
                     INSERT INTO anthropophagy_solutions_fts (
                         rowid, project_name, declared_description, original_proposal_summary,
                         gold_to_extract, deep_pattern, transplantable_core,
                         logic_math_heuristic, executive_verdict, existing_engine_overlap
                     ) VALUES (
                         new.rowid, new.project_name, new.declared_description, new.original_proposal_summary,
                         new.gold_to_extract, new.deep_pattern, new.transplantable_core,
                         new.logic_math_heuristic, new.executive_verdict, new.existing_engine_overlap
                     );
                 END;
                 CREATE TRIGGER IF NOT EXISTS trg_anthro_sol_ad
                 AFTER DELETE ON anthropophagy_solutions BEGIN
                     DELETE FROM anthropophagy_solutions_fts WHERE rowid = old.rowid;
                 END;
                 CREATE TRIGGER IF NOT EXISTS trg_anthro_sol_au
                 AFTER UPDATE OF
                     declared_description, original_proposal_summary, gold_to_extract,
                     deep_pattern, transplantable_core, logic_math_heuristic,
                     executive_verdict, existing_engine_overlap
                 ON anthropophagy_solutions BEGIN
                     DELETE FROM anthropophagy_solutions_fts WHERE rowid = old.rowid;
                     INSERT INTO anthropophagy_solutions_fts (
                         rowid, project_name, declared_description, original_proposal_summary,
                         gold_to_extract, deep_pattern, transplantable_core,
                         logic_math_heuristic, executive_verdict, existing_engine_overlap
                     ) VALUES (
                         new.rowid, new.project_name, new.declared_description, new.original_proposal_summary,
                         new.gold_to_extract, new.deep_pattern, new.transplantable_core,
                         new.logic_math_heuristic, new.executive_verdict, new.existing_engine_overlap
                     );
                 END;
                 DELETE FROM anthropophagy_solutions_fts;
                 INSERT INTO anthropophagy_solutions_fts (
                     rowid, project_name, declared_description, original_proposal_summary,
                     gold_to_extract, deep_pattern, transplantable_core,
                     logic_math_heuristic, executive_verdict, existing_engine_overlap
                 )
                 SELECT rowid, project_name, declared_description, original_proposal_summary,
                        gold_to_extract, deep_pattern, transplantable_core,
                        logic_math_heuristic, executive_verdict, existing_engine_overlap
                 FROM anthropophagy_solutions;",
            )
            .execute(&pool)
            .await?;
        }

        Ok(Self {
            pool,
            db_path: db_path.to_path_buf(),
        })
    }

    /// Returns a reference to the underlying `sqlx::SqlitePool`.
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Returns the filesystem path of the SQLite database.
    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    /// Flushes and truncates the WAL journal cleanly (called on graceful shutdown and `Flush WAL`).
    pub async fn checkpoint_wal_truncate(&self) -> Result<(), AnthropophagyError> {
        let row = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .fetch_optional(&self.pool)
            .await?;
        if let Some(r) = row {
            let busy: i64 = r.try_get(0).unwrap_or(0);
            if busy != 0 {
                tracing::warn!("PRAGMA wal_checkpoint(TRUNCATE) reported busy={busy}");
            }
        }
        Ok(())
    }

    /// Rolls back interrupted transient statuses on cold boot to stable resumable states
    /// and marks any lingering `running` batch runs as `interrupted`.
    pub async fn recover_interrupted_runs(&self) -> Result<usize, AnthropophagyError> {
        let now = Utc::now().timestamp();
        let rows = sqlx::query(
            "SELECT r.project_name, r.pipeline_status, r.last_completed_stage, \
                    COALESCE(s.sgr_checkpoint_block, 0) AS sgr_checkpoint_block \
             FROM anthropophagy_repos r \
             LEFT JOIN anthropophagy_solutions s ON s.project_name = r.project_name \
             WHERE r.pipeline_status IN ('harvesting', 'distilling', 'swarm_debating', 'synthesizing')",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut recovered = 0usize;
        let mut tx = self.pool.begin().await?;
        for row in rows {
            let project_name: String = row.try_get("project_name")?;
            let current_raw: String = row.try_get("pipeline_status")?;
            let last_stage_raw: Option<String> = row.try_get("last_completed_stage")?;
            let checkpoint: i64 = row.try_get("sgr_checkpoint_block")?;
            let current = PipelineStatus::from_str_lossy(&current_raw);

            let (fallback_status, error_note): (PipelineStatus, Option<&str>) = match current {
                PipelineStatus::Harvesting => match last_stage_raw.as_deref() {
                    Some("intake_radar") => (PipelineStatus::QueuedForTriage, None),
                    _ => (PipelineStatus::ApprovedForHarvest, None),
                },
                PipelineStatus::Distilling | PipelineStatus::SwarmDebating => {
                    (PipelineStatus::Harvested, None)
                }
                PipelineStatus::Synthesizing => match last_stage_raw.as_deref() {
                    Some("synthesis") if checkpoint == 5 => {
                        (PipelineStatus::ReadyForHitlDecision, None)
                    }
                    _ => (
                        PipelineStatus::StageError,
                        Some("Interrupted during synthesis; ready to resume from checkpoint"),
                    ),
                },
                _ => continue,
            };

            sqlx::query(
                "UPDATE anthropophagy_repos \
                 SET pipeline_status = ?, last_error = COALESCE(?, last_error), updated_at = ? \
                 WHERE project_name = ?",
            )
            .bind(fallback_status.as_str())
            .bind(error_note)
            .bind(now)
            .bind(&project_name)
            .execute(&mut *tx)
            .await?;
            recovered += 1;
        }

        let runs_res = sqlx::query(
            "UPDATE anthropophagy_runs \
             SET status = 'interrupted', finished_at = COALESCE(finished_at, ?) \
             WHERE status = 'running'",
        )
        .bind(now)
        .execute(&mut *tx)
        .await?;
        recovered += runs_res.rows_affected() as usize;

        tx.commit().await?;
        Ok(recovered)
    }

    /// Inserts a repository for intake or updates its intake metadata without touching HITL fields.
    /// Returns `true` if newly inserted, `false` if already present.
    pub async fn upsert_repo_intake(
        &self,
        project_name: &str,
        repo_url: &str,
        batch_id: &str,
        user_tags: &[String],
        intake_context_note: Option<&str>,
    ) -> Result<bool, AnthropophagyError> {
        let now = Utc::now().timestamp();
        let tags_json = serde_json::to_string(user_tags)?;
        let mut tx = self.pool.begin().await?;
        let existing: Option<String> = sqlx::query_scalar(
            "SELECT project_name FROM anthropophagy_repos WHERE project_name = ?",
        )
        .bind(project_name)
        .fetch_optional(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT INTO anthropophagy_repos (
                project_name, repo_url, batch_id, user_tags_json, intake_context_note,
                pipeline_status, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, 'intake_pending', ?, ?)
            ON CONFLICT(project_name) DO UPDATE SET
                repo_url = excluded.repo_url,
                batch_id = CASE WHEN excluded.batch_id != '' THEN excluded.batch_id ELSE anthropophagy_repos.batch_id END,
                user_tags_json = CASE WHEN excluded.user_tags_json != '[]' THEN excluded.user_tags_json ELSE anthropophagy_repos.user_tags_json END,
                intake_context_note = COALESCE(excluded.intake_context_note, anthropophagy_repos.intake_context_note),
                updated_at = excluded.updated_at",
        )
        .bind(project_name)
        .bind(repo_url)
        .bind(batch_id)
        .bind(&tags_json)
        .bind(intake_context_note)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(existing.is_none())
    }

    /// Updates pipeline status, last completed stage, error message, and retry count.
    pub async fn update_repo_status(
        &self,
        project_name: &str,
        status: PipelineStatus,
        last_completed_stage: Option<AnthropophagyStage>,
        last_error: Option<&str>,
        increment_retry: bool,
    ) -> Result<(), AnthropophagyError> {
        let now = Utc::now().timestamp();
        let stage_str = last_completed_stage.map(|s| s.as_str().to_string());
        let retry_delta: i64 = if increment_retry { 1 } else { 0 };
        let res = sqlx::query(
            "UPDATE anthropophagy_repos SET
                pipeline_status = ?,
                last_completed_stage = COALESCE(?, last_completed_stage),
                last_error = ?,
                retry_count = retry_count + ?,
                updated_at = ?
             WHERE project_name = ?",
        )
        .bind(status.as_str())
        .bind(stage_str)
        .bind(last_error)
        .bind(retry_delta)
        .bind(now)
        .bind(project_name)
        .execute(&self.pool)
        .await?;

        if res.rows_affected() == 0 {
            return Err(AnthropophagyError::NotFound(format!(
                "Repository '{project_name}' not found"
            )));
        }
        Ok(())
    }

    /// Updates GitHub Radar metadata (ETag, stars, SPDX license, online version, drift).
    #[allow(clippy::too_many_arguments)]
    pub async fn update_repo_radar_meta(
        &self,
        project_name: &str,
        etag: Option<&str>,
        latest_online_version: Option<&str>,
        drift_detected: bool,
        stars_count: u64,
        spdx_license: &str,
        license_policy: LicensePolicyStatus,
    ) -> Result<(), AnthropophagyError> {
        let now = Utc::now().timestamp();
        let drift_int: i64 = if drift_detected { 1 } else { 0 };
        let policy_str = enum_to_db(&license_policy);

        let res = sqlx::query(
            "UPDATE anthropophagy_repos SET
                etag = COALESCE(?, etag),
                latest_online_version = COALESCE(?, latest_online_version),
                version_drift_detected = ?,
                stars_count = CASE WHEN ? > 0 THEN ? ELSE stars_count END,
                spdx_license = CASE WHEN ? != '' THEN ? ELSE spdx_license END,
                license_policy_status = CASE WHEN ? != 'unknown' THEN ? ELSE license_policy_status END,
                updated_at = ?
             WHERE project_name = ?",
        )
        .bind(etag)
        .bind(latest_online_version)
        .bind(drift_int)
        .bind(stars_count as i64)
        .bind(stars_count as i64)
        .bind(spdx_license)
        .bind(spdx_license)
        .bind(&policy_str)
        .bind(&policy_str)
        .bind(now)
        .bind(project_name)
        .execute(&self.pool)
        .await?;

        if res.rows_affected() == 0 {
            return Err(AnthropophagyError::NotFound(format!(
                "Repository '{project_name}' not found"
            )));
        }
        Ok(())
    }

    /// Persists a raw Harvester blob while automatically computing SHA-256 and 0–100 quality score.
    pub async fn upsert_blob(
        &self,
        repo_id: &str,
        artifact_type: &str,
        payload_text: &str,
    ) -> Result<BlobArtifactDto, AnthropophagyError> {
        let now = Utc::now().timestamp();
        let sha256 = sha256_hex(payload_text);
        let quality = evaluate_blob_quality(artifact_type, payload_text);
        let quality_detail_json = serde_json::to_string(&quality)?;
        let byte_size = payload_text.len();

        sqlx::query(
            "INSERT INTO anthropophagy_blobs (
                repo_id, artifact_type, payload_text, byte_size, quality_score,
                quality_detail_json, sha256, extracted_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(repo_id, artifact_type) DO UPDATE SET
                payload_text = excluded.payload_text,
                byte_size = excluded.byte_size,
                quality_score = excluded.quality_score,
                quality_detail_json = excluded.quality_detail_json,
                sha256 = excluded.sha256,
                extracted_at = excluded.extracted_at",
        )
        .bind(repo_id)
        .bind(artifact_type)
        .bind(payload_text)
        .bind(byte_size as i64)
        .bind(quality.total_score)
        .bind(&quality_detail_json)
        .bind(&sha256)
        .bind(now)
        .execute(&self.pool)
        .await?;

        Ok(BlobArtifactDto {
            repo_id: repo_id.to_string(),
            artifact_type: artifact_type.to_string(),
            payload_text: payload_text.to_string(),
            byte_size,
            sha256,
            quality,
            extracted_at: now,
        })
    }

    /// Lists all harvested blobs for a given repository.
    pub async fn list_blobs(&self, repo_id: &str) -> Result<Vec<BlobArtifactDto>, AnthropophagyError> {
        let rows = sqlx::query(
            "SELECT repo_id, artifact_type, payload_text, byte_size, quality_detail_json, sha256, extracted_at \
             FROM anthropophagy_blobs WHERE repo_id = ? ORDER BY artifact_type ASC",
        )
        .bind(repo_id)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let detail_json: String = row.try_get("quality_detail_json")?;
            let quality: BlobQualityScoreDto =
                serde_json::from_str(&detail_json).unwrap_or_default();
            out.push(BlobArtifactDto {
                repo_id: row.try_get("repo_id")?,
                artifact_type: row.try_get("artifact_type")?,
                payload_text: row.try_get("payload_text")?,
                byte_size: row.try_get::<i64, _>("byte_size")?.max(0) as usize,
                sha256: row.try_get("sha256")?,
                quality,
                extracted_at: row.try_get("extracted_at")?,
            });
        }
        Ok(out)
    }

    /// Purges raw blobs for `rejected` or `short_circuited` repositories to save disk space
    /// while preserving solutions, debates, and essences.
    pub async fn purge_rejected_raw_blobs(&self) -> Result<u64, AnthropophagyError> {
        let res = sqlx::query(
            "DELETE FROM anthropophagy_blobs \
             WHERE repo_id IN ( \
                 SELECT project_name FROM anthropophagy_repos \
                 WHERE pipeline_status IN ('rejected', 'short_circuited') \
             )",
        )
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected())
    }

    /// Upserts a distilled essence artifact.
    pub async fn upsert_essence(
        &self,
        essence: &EssenceArtifactDto,
    ) -> Result<(), AnthropophagyError> {
        let now = if essence.distilled_at > 0 {
            essence.distilled_at
        } else {
            Utc::now().timestamp()
        };
        sqlx::query(
            "INSERT INTO anthropophagy_essences (
                repo_id, essence_name, routing_zone, token_count, model_used, payload_essence, distilled_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(repo_id, essence_name) DO UPDATE SET
                routing_zone = excluded.routing_zone,
                token_count = excluded.token_count,
                model_used = excluded.model_used,
                payload_essence = excluded.payload_essence,
                distilled_at = excluded.distilled_at",
        )
        .bind(&essence.repo_id)
        .bind(&essence.essence_name)
        .bind(&essence.routing_zone)
        .bind(essence.token_count as i64)
        .bind(&essence.model_used)
        .bind(&essence.payload_essence)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Lists distilled essences for a repository.
    pub async fn list_essences(
        &self,
        repo_id: &str,
    ) -> Result<Vec<EssenceArtifactDto>, AnthropophagyError> {
        let rows = sqlx::query(
            "SELECT repo_id, essence_name, routing_zone, token_count, model_used, payload_essence, distilled_at \
             FROM anthropophagy_essences WHERE repo_id = ? ORDER BY essence_name ASC",
        )
        .bind(repo_id)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(EssenceArtifactDto {
                repo_id: row.try_get("repo_id")?,
                essence_name: row.try_get("essence_name")?,
                routing_zone: row.try_get("routing_zone")?,
                token_count: row.try_get::<i64, _>("token_count")?.max(0) as usize,
                model_used: row.try_get("model_used")?,
                payload_essence: row.try_get("payload_essence")?,
                distilled_at: row.try_get("distilled_at")?,
            });
        }
        Ok(out)
    }

    /// Upserts an assembled package (`A`, `B`, or `C`) for Swarm lenses.
    pub async fn upsert_package(
        &self,
        repo_id: &str,
        package_name: &str,
        repo_kind: RepoKind,
        token_estimate: usize,
        payload_package: &str,
    ) -> Result<(), AnthropophagyError> {
        let now = Utc::now().timestamp();
        let repo_kind_str = enum_to_db(&repo_kind);
        sqlx::query(
            "INSERT INTO anthropophagy_packages (
                repo_id, package_name, repo_kind, token_estimate, payload_package, assembled_at
            ) VALUES (?, ?, ?, ?, ?, ?)
            ON CONFLICT(repo_id, package_name) DO UPDATE SET
                repo_kind = excluded.repo_kind,
                token_estimate = excluded.token_estimate,
                payload_package = excluded.payload_package,
                assembled_at = excluded.assembled_at",
        )
        .bind(repo_id)
        .bind(package_name)
        .bind(&repo_kind_str)
        .bind(token_estimate as i64)
        .bind(payload_package)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Retrieves an assembled package (`A`, `B`, or `C`) for a repository.
    pub async fn get_package(
        &self,
        repo_id: &str,
        package_name: &str,
    ) -> Result<Option<String>, AnthropophagyError> {
        let payload: Option<String> = sqlx::query_scalar(
            "SELECT payload_package FROM anthropophagy_packages WHERE repo_id = ? AND package_name = ?",
        )
        .bind(repo_id)
        .bind(package_name)
        .fetch_optional(&self.pool)
        .await?;
        Ok(payload)
    }

    /// Upserts the three-lens Swarm debate JSON payloads.
    pub async fn upsert_debate(&self, debate: &SwarmDebateDto) -> Result<(), AnthropophagyError> {
        let now = if debate.updated_at > 0 {
            debate.updated_at
        } else {
            Utc::now().timestamp()
        };
        sqlx::query(
            "INSERT INTO anthropophagy_debates (
                repo_id, lens_a_json, lens_b_json, lens_c_json, models_used_json, phase_status, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(repo_id) DO UPDATE SET
                lens_a_json = excluded.lens_a_json,
                lens_b_json = excluded.lens_b_json,
                lens_c_json = excluded.lens_c_json,
                models_used_json = excluded.models_used_json,
                phase_status = excluded.phase_status,
                updated_at = excluded.updated_at",
        )
        .bind(&debate.repo_id)
        .bind(&debate.lens_a_json)
        .bind(&debate.lens_b_json)
        .bind(&debate.lens_c_json)
        .bind(&debate.models_used_json)
        .bind(&debate.phase_status)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Retrieves the Swarm debate for a repository.
    pub async fn get_debate(
        &self,
        repo_id: &str,
    ) -> Result<Option<SwarmDebateDto>, AnthropophagyError> {
        let row = sqlx::query(
            "SELECT repo_id, lens_a_json, lens_b_json, lens_c_json, models_used_json, phase_status, updated_at \
             FROM anthropophagy_debates WHERE repo_id = ?",
        )
        .bind(repo_id)
        .fetch_optional(&self.pool)
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(SwarmDebateDto {
            repo_id: row.try_get("repo_id")?,
            lens_a_json: row.try_get("lens_a_json")?,
            lens_b_json: row.try_get("lens_b_json")?,
            lens_c_json: row.try_get("lens_c_json")?,
            models_used_json: row.try_get("models_used_json")?,
            phase_status: row.try_get("phase_status")?,
            updated_at: row.try_get("updated_at")?,
        }))
    }

    /// Upserts a complete or checkpointed synthesis row.
    ///
    /// Automatically preserves a point-in-time snapshot in `anthropophagy_solution_history`
    /// if a previously analyzed solution already exists, and never overwrites HITL human fields.
    pub async fn upsert_solution(
        &self,
        solution: &AnthropophagySolutionDto,
    ) -> Result<(), AnthropophagyError> {
        let now = Utc::now().timestamp();
        let mut tx = self.pool.begin().await?;

        // Snapshot previous analyzed version if present.
        let prev_sql = format!(
            "SELECT {SOLUTION_SELECT_COLUMNS}
             FROM anthropophagy_repos r
             JOIN anthropophagy_solutions s ON s.project_name = r.project_name
             WHERE r.project_name = ? AND s.analyzed_at IS NOT NULL"
        );
        let prev_row = sqlx::query(&prev_sql)
            .bind(&solution.project_name)
            .fetch_optional(&mut *tx)
            .await?;

        if let Some(prev) = prev_row {
            let prev_dto = row_to_solution(&prev)?;
            let is_completed_replacement = solution.sgr_checkpoint_block == 5
                && solution.analyzed_at.is_some()
                && (prev_dto.analyzed_at != solution.analyzed_at
                    || prev_dto.analyzed_version != solution.analyzed_version);
            if is_completed_replacement {
                let latest_snap_json: Option<String> = sqlx::query_scalar(
                    "SELECT snapshot_json FROM anthropophagy_solution_history \
                     WHERE project_name = ? ORDER BY snapshot_id DESC LIMIT 1",
                )
                .bind(&prev_dto.project_name)
                .fetch_optional(&mut *tx)
                .await?;
                let already_captured = latest_snap_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str::<AnthropophagySolutionDto>(s).ok())
                    .is_some_and(|last| {
                        last.analyzed_at == prev_dto.analyzed_at
                            && last.analyzed_version == prev_dto.analyzed_version
                    });
                if !already_captured {
                    let snapshot_json = serde_json::to_string(&prev_dto)?;
                    let prev_term = enum_to_db(&prev_dto.terminal_classification);
                    sqlx::query(
                        "INSERT INTO anthropophagy_solution_history (
                            project_name, analyzed_version, score_overall_fit, terminal_classification,
                            spdx_license, snapshot_json, captured_at
                        ) VALUES (?, ?, ?, ?, ?, ?, ?)",
                    )
                    .bind(&prev_dto.project_name)
                    .bind(&prev_dto.analyzed_version)
                    .bind(prev_dto.score_overall_fit)
                    .bind(&prev_term)
                    .bind(&prev_dto.spdx_license)
                    .bind(&snapshot_json)
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }

        // Update technical metadata in anthropophagy_repos (never overwriting human HITL fields).
        let stack_base_json = serde_json::to_string(&solution.stack_base)?;
        let repo_kind_str = enum_to_db(&solution.repo_kind);
        let license_policy_str = enum_to_db(&solution.license_policy_status);
        let drift_int: i64 = if solution.version_drift_detected { 1 } else { 0 };
        let last_stage_str = solution
            .last_completed_stage
            .map(|s| s.as_str().to_string());

        let is_complete_synthesis = solution.sgr_checkpoint_block == 5
            && solution.pipeline_status == PipelineStatus::ReadyForHitlDecision;

        sqlx::query(
            "UPDATE anthropophagy_repos SET
                analyzed_version = CASE WHEN ? != '' THEN ? ELSE analyzed_version END,
                latest_online_version = COALESCE(?, latest_online_version),
                version_drift_detected = ?,
                stars_count = CASE WHEN ? > 0 THEN ? ELSE stars_count END,
                spdx_license = CASE WHEN ? != '' THEN ? ELSE spdx_license END,
                license_policy_status = CASE WHEN ? != 'unknown' THEN ? ELSE license_policy_status END,
                stack_base_json = ?,
                repo_kind = ?,
                pipeline_status = CASE WHEN pipeline_status = 'rejected' THEN pipeline_status ELSE ? END,
                human_decision = CASE WHEN ? = 1 AND human_decision = 'approved_for_harvest' THEN 'undecided' ELSE human_decision END,
                last_completed_stage = COALESCE(?, last_completed_stage),
                last_error = ?,
                updated_at = ?
             WHERE project_name = ?",
        )
        .bind(&solution.analyzed_version)
        .bind(&solution.analyzed_version)
        .bind(&solution.latest_online_version)
        .bind(drift_int)
        .bind(solution.stars_count as i64)
        .bind(solution.stars_count as i64)
        .bind(&solution.spdx_license)
        .bind(&solution.spdx_license)
        .bind(&license_policy_str)
        .bind(&license_policy_str)
        .bind(&stack_base_json)
        .bind(&repo_kind_str)
        .bind(solution.pipeline_status.as_str())
        .bind(if is_complete_synthesis { 1i64 } else { 0i64 })
        .bind(last_stage_str)
        .bind(&solution.last_error)
        .bind(now)
        .bind(&solution.project_name)
        .execute(&mut *tx)
        .await?;

        let opt_bullets_json = serde_json::to_string(&solution.optimistic_cannibalization_bullets)?;
        let must_ux_json = serde_json::to_string(&solution.must_components_product_ux)?;
        let must_arq_json = serde_json::to_string(&solution.must_components_architecture)?;
        let must_ops_json = serde_json::to_string(&solution.must_components_operations)?;
        let toxic_json = serde_json::to_string(&solution.detected_toxic_deps)?;
        let do_not_json = serde_json::to_string(&solution.do_not_absorb)?;
        let vectors_json = serde_json::to_string(&solution.landing_vectors)?;
        let crates_json = serde_json::to_string(&solution.target_crates)?;

        sqlx::query(
            "INSERT INTO anthropophagy_solutions (
                project_name, declared_description, original_proposal_summary,
                lens_a_product_ux, lens_b_architecture, lens_c_operations,
                swarm_synthesis, existing_engine_overlap, decision_rationale, executive_verdict,
                optimistic_cannibalization_bullets_json, primary_risk, red_line_constraint,
                observations, where_ai_should_not_enter, gold_to_extract, deep_pattern,
                transplantable_core, logic_math_heuristic, real_structural_problem,
                technical_nuance, integration_exact_role,
                must_components_product_ux_json, must_components_architecture_json, must_components_operations_json,
                detected_toxic_deps_json, do_not_absorb_json,
                terminal_classification, cannibalization_action, category_macro, category_sub,
                extraction_horizon, integration_type, capability_nature_primary, architectural_topology,
                landing_vectors_json, target_crates_json,
                temporal_stability, bare_metal_fit, extractability_level, runtime_sovereignty_fit,
                local_first_fit, operability_level, adoptability_friction, sustainability_level,
                maintenance_evolution_burden, observability_recoverability, degradation_behavior,
                imperfection_tolerance, discipline_dependency, entropy_lockin_risk,
                design_misuse_risk, ethics_regulatory_risk,
                score_human_flow_value, score_novelty_delta, score_philosophical_fit,
                score_bare_metal_fit, score_architectural_extractability, score_operability,
                score_runtime_sovereignty, score_model_logic_value, score_ethics_safety,
                score_creep_risk, score_intrinsic_risk,
                score_final, score_overall_fit, score_architectural_priority,
                score_human_product_priority, score_absorption_readiness,
                score_operational_priority, score_sustainability_adjusted_fit,
                valid_from, valid_to, embargo_status, engine_signature, sgr_checkpoint_block, analyzed_at
            ) VALUES (
                ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,
                ?, ?, ?, ?, ?, ?, ?
            )
            ON CONFLICT(project_name) DO UPDATE SET
                declared_description = excluded.declared_description,
                original_proposal_summary = excluded.original_proposal_summary,
                lens_a_product_ux = excluded.lens_a_product_ux,
                lens_b_architecture = excluded.lens_b_architecture,
                lens_c_operations = excluded.lens_c_operations,
                swarm_synthesis = excluded.swarm_synthesis,
                existing_engine_overlap = excluded.existing_engine_overlap,
                decision_rationale = excluded.decision_rationale,
                executive_verdict = excluded.executive_verdict,
                optimistic_cannibalization_bullets_json = excluded.optimistic_cannibalization_bullets_json,
                primary_risk = excluded.primary_risk,
                red_line_constraint = excluded.red_line_constraint,
                observations = excluded.observations,
                where_ai_should_not_enter = excluded.where_ai_should_not_enter,
                gold_to_extract = excluded.gold_to_extract,
                deep_pattern = excluded.deep_pattern,
                transplantable_core = excluded.transplantable_core,
                logic_math_heuristic = excluded.logic_math_heuristic,
                real_structural_problem = excluded.real_structural_problem,
                technical_nuance = excluded.technical_nuance,
                integration_exact_role = excluded.integration_exact_role,
                must_components_product_ux_json = excluded.must_components_product_ux_json,
                must_components_architecture_json = excluded.must_components_architecture_json,
                must_components_operations_json = excluded.must_components_operations_json,
                detected_toxic_deps_json = excluded.detected_toxic_deps_json,
                do_not_absorb_json = excluded.do_not_absorb_json,
                terminal_classification = excluded.terminal_classification,
                cannibalization_action = excluded.cannibalization_action,
                category_macro = excluded.category_macro,
                category_sub = excluded.category_sub,
                extraction_horizon = excluded.extraction_horizon,
                integration_type = excluded.integration_type,
                capability_nature_primary = excluded.capability_nature_primary,
                architectural_topology = excluded.architectural_topology,
                landing_vectors_json = excluded.landing_vectors_json,
                target_crates_json = excluded.target_crates_json,
                temporal_stability = excluded.temporal_stability,
                bare_metal_fit = excluded.bare_metal_fit,
                extractability_level = excluded.extractability_level,
                runtime_sovereignty_fit = excluded.runtime_sovereignty_fit,
                local_first_fit = excluded.local_first_fit,
                operability_level = excluded.operability_level,
                adoptability_friction = excluded.adoptability_friction,
                sustainability_level = excluded.sustainability_level,
                maintenance_evolution_burden = excluded.maintenance_evolution_burden,
                observability_recoverability = excluded.observability_recoverability,
                degradation_behavior = excluded.degradation_behavior,
                imperfection_tolerance = excluded.imperfection_tolerance,
                discipline_dependency = excluded.discipline_dependency,
                entropy_lockin_risk = excluded.entropy_lockin_risk,
                design_misuse_risk = excluded.design_misuse_risk,
                ethics_regulatory_risk = excluded.ethics_regulatory_risk,
                score_human_flow_value = excluded.score_human_flow_value,
                score_novelty_delta = excluded.score_novelty_delta,
                score_philosophical_fit = excluded.score_philosophical_fit,
                score_bare_metal_fit = excluded.score_bare_metal_fit,
                score_architectural_extractability = excluded.score_architectural_extractability,
                score_operability = excluded.score_operability,
                score_runtime_sovereignty = excluded.score_runtime_sovereignty,
                score_model_logic_value = excluded.score_model_logic_value,
                score_ethics_safety = excluded.score_ethics_safety,
                score_creep_risk = excluded.score_creep_risk,
                score_intrinsic_risk = excluded.score_intrinsic_risk,
                score_final = excluded.score_final,
                score_overall_fit = excluded.score_overall_fit,
                score_architectural_priority = excluded.score_architectural_priority,
                score_human_product_priority = excluded.score_human_product_priority,
                score_absorption_readiness = excluded.score_absorption_readiness,
                score_operational_priority = excluded.score_operational_priority,
                score_sustainability_adjusted_fit = excluded.score_sustainability_adjusted_fit,
                valid_from = excluded.valid_from,
                valid_to = excluded.valid_to,
                embargo_status = excluded.embargo_status,
                engine_signature = excluded.engine_signature,
                sgr_checkpoint_block = excluded.sgr_checkpoint_block,
                analyzed_at = COALESCE(excluded.analyzed_at, anthropophagy_solutions.analyzed_at)",
        )
        .bind(&solution.project_name)
        .bind(&solution.declared_description)
        .bind(&solution.original_proposal_summary)
        .bind(&solution.lens_a_product_ux)
        .bind(&solution.lens_b_architecture)
        .bind(&solution.lens_c_operations)
        .bind(&solution.swarm_synthesis)
        .bind(&solution.existing_engine_overlap)
        .bind(&solution.decision_rationale)
        .bind(&solution.executive_verdict)
        .bind(&opt_bullets_json)
        .bind(&solution.primary_risk)
        .bind(&solution.red_line_constraint)
        .bind(&solution.observations)
        .bind(&solution.where_ai_should_not_enter)
        .bind(&solution.gold_to_extract)
        .bind(&solution.deep_pattern)
        .bind(&solution.transplantable_core)
        .bind(&solution.logic_math_heuristic)
        .bind(&solution.real_structural_problem)
        .bind(&solution.technical_nuance)
        .bind(&solution.integration_exact_role)
        .bind(&must_ux_json)
        .bind(&must_arq_json)
        .bind(&must_ops_json)
        .bind(&toxic_json)
        .bind(&do_not_json)
        .bind(enum_to_db(&solution.terminal_classification))
        .bind(enum_to_db(&solution.cannibalization_action))
        .bind(enum_to_db(&solution.category_macro))
        .bind(&solution.category_sub)
        .bind(enum_to_db(&solution.extraction_horizon))
        .bind(enum_to_db(&solution.integration_type))
        .bind(enum_to_db(&solution.capability_nature_primary))
        .bind(enum_to_db(&solution.architectural_topology))
        .bind(&vectors_json)
        .bind(&crates_json)
        .bind(enum_to_db(&solution.temporal_stability))
        .bind(enum_to_db(&solution.bare_metal_fit))
        .bind(enum_to_db(&solution.extractability_level))
        .bind(enum_to_db(&solution.runtime_sovereignty_fit))
        .bind(enum_to_db(&solution.local_first_fit))
        .bind(enum_to_db(&solution.operability_level))
        .bind(enum_to_db(&solution.adoptability_friction))
        .bind(enum_to_db(&solution.sustainability_level))
        .bind(enum_to_db(&solution.maintenance_evolution_burden))
        .bind(enum_to_db(&solution.observability_recoverability))
        .bind(enum_to_db(&solution.degradation_behavior))
        .bind(enum_to_db(&solution.imperfection_tolerance))
        .bind(enum_to_db(&solution.discipline_dependency))
        .bind(enum_to_db(&solution.entropy_lockin_risk))
        .bind(enum_to_db(&solution.design_misuse_risk))
        .bind(enum_to_db(&solution.ethics_regulatory_risk))
        .bind(i64::from(solution.score_human_flow_value))
        .bind(i64::from(solution.score_novelty_delta))
        .bind(i64::from(solution.score_philosophical_fit))
        .bind(i64::from(solution.score_bare_metal_fit))
        .bind(i64::from(solution.score_architectural_extractability))
        .bind(i64::from(solution.score_operability))
        .bind(i64::from(solution.score_runtime_sovereignty))
        .bind(i64::from(solution.score_model_logic_value))
        .bind(i64::from(solution.score_ethics_safety))
        .bind(i64::from(solution.score_creep_risk))
        .bind(i64::from(solution.score_intrinsic_risk))
        .bind(solution.score_final)
        .bind(solution.score_overall_fit)
        .bind(solution.score_architectural_priority)
        .bind(solution.score_human_product_priority)
        .bind(solution.score_absorption_readiness)
        .bind(solution.score_operational_priority)
        .bind(solution.score_sustainability_adjusted_fit)
        .bind(solution.valid_from)
        .bind(solution.valid_to)
        .bind(enum_to_db(&solution.embargo_status))
        .bind(&solution.engine_signature)
        .bind(i64::from(solution.sgr_checkpoint_block))
        .bind(solution.analyzed_at)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    /// Saves Scout triage fields without triggering solution history (`analyzed_at = NULL`).
    pub async fn upsert_triage_preview(
        &self,
        project_name: &str,
        original_proposal_summary: &str,
        category_macro: CategoryMacro,
        category_sub: &str,
    ) -> Result<(), AnthropophagyError> {
        let macro_str = enum_to_db(&category_macro);
        sqlx::query(
            "INSERT INTO anthropophagy_solutions (
                project_name, original_proposal_summary, category_macro, category_sub, analyzed_at
            ) VALUES (?, ?, ?, ?, NULL)
            ON CONFLICT(project_name) DO UPDATE SET
                original_proposal_summary = excluded.original_proposal_summary,
                category_macro = excluded.category_macro,
                category_sub = excluded.category_sub",
        )
        .bind(project_name)
        .bind(original_proposal_summary)
        .bind(&macro_str)
        .bind(category_sub)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Resets `sgr_checkpoint_block = 0` so all 5 Synthesis blocks re-run on fresh blobs.
    /// Resets the SGR checkpoint to block `0` before re-running Stage 5 Synthesis,
    /// preserving any completed `sgr_checkpoint_block == 5` snapshot into `anthropophagy_solution_history`
    /// before partial Block 1..4 writes can overwrite `anthropophagy_solutions`.
    pub async fn reset_sgr_checkpoint(&self, project_name: &str) -> Result<(), AnthropophagyError> {
        let now = Utc::now().timestamp();
        let mut tx = self.pool.begin().await?;
        let prev_sql = format!(
            "SELECT {SOLUTION_SELECT_COLUMNS}
             FROM anthropophagy_repos r
             JOIN anthropophagy_solutions s ON s.project_name = r.project_name
             WHERE r.project_name = ? AND s.analyzed_at IS NOT NULL AND s.sgr_checkpoint_block = 5"
        );
        if let Some(prev) = sqlx::query(&prev_sql)
            .bind(project_name)
            .fetch_optional(&mut *tx)
            .await?
        {
            let prev_dto = row_to_solution(&prev)?;
            let latest_snap_json: Option<String> = sqlx::query_scalar(
                "SELECT snapshot_json FROM anthropophagy_solution_history \
                 WHERE project_name = ? ORDER BY snapshot_id DESC LIMIT 1",
            )
            .bind(&prev_dto.project_name)
            .fetch_optional(&mut *tx)
            .await?;
            let already_captured = latest_snap_json
                .as_deref()
                .and_then(|s| serde_json::from_str::<AnthropophagySolutionDto>(s).ok())
                .is_some_and(|last| last.analyzed_at == prev_dto.analyzed_at);
            if !already_captured {
                let snapshot_json = serde_json::to_string(&prev_dto)?;
                let prev_term = enum_to_db(&prev_dto.terminal_classification);
                sqlx::query(
                    "INSERT INTO anthropophagy_solution_history (
                        project_name, analyzed_version, score_overall_fit, terminal_classification,
                        spdx_license, snapshot_json, captured_at
                    ) VALUES (?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(&prev_dto.project_name)
                .bind(&prev_dto.analyzed_version)
                .bind(prev_dto.score_overall_fit)
                .bind(&prev_term)
                .bind(&prev_dto.spdx_license)
                .bind(&snapshot_json)
                .bind(now)
                .execute(&mut *tx)
                .await?;
            }
        }
        sqlx::query("UPDATE anthropophagy_solutions SET sgr_checkpoint_block = 0 WHERE project_name = ?")
            .bind(project_name)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Lightweight metadata query used by Stage 4a/4b without hydrating full 8-table dossiers.
    pub async fn get_repo_distill_context(
        &self,
        project_name: &str,
    ) -> Result<(RepoKind, Option<String>), AnthropophagyError> {
        let row = sqlx::query(
            "SELECT repo_kind, intake_context_note FROM anthropophagy_repos WHERE project_name = ?",
        )
        .bind(project_name)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Err(AnthropophagyError::NotFound(format!(
                "Repository '{project_name}' not found"
            )));
        };
        let rk_raw: String = row.try_get("repo_kind")?;
        let note: Option<String> = row.try_get("intake_context_note")?;
        Ok((db_to_enum(&rk_raw), note))
    }

    /// Atomically persists all 11 harvested blobs, updates repo stack/version/license metadata
    /// (clearing `version_drift_detected` when matching `latest_online_version`), snapshots any
    /// previous SGR solution before resetting `sgr_checkpoint_block`, and marks `Harvested`.
    #[allow(clippy::too_many_arguments)]
    pub async fn persist_harvest_results(
        &self,
        project_name: &str,
        blobs: &[(&str, String)],
        analyzed_version: &str,
        stack_json: &str,
        repo_kind_str: &str,
        effective_spdx: &str,
        license_policy_str: &str,
    ) -> Result<Vec<BlobArtifactDto>, AnthropophagyError> {
        let now = Utc::now().timestamp();
        let mut persisted = Vec::with_capacity(blobs.len());
        let mut tx = self.pool.begin().await?;

        for (artifact_type, payload_text) in blobs {
            let sha256 = sha256_hex(payload_text);
            let quality = evaluate_blob_quality(artifact_type, payload_text);
            let quality_detail_json = serde_json::to_string(&quality)?;
            let byte_size = payload_text.len();

            sqlx::query(
                "INSERT INTO anthropophagy_blobs (
                    repo_id, artifact_type, payload_text, byte_size, quality_score,
                    quality_detail_json, sha256, extracted_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(repo_id, artifact_type) DO UPDATE SET
                    payload_text = excluded.payload_text,
                    byte_size = excluded.byte_size,
                    quality_score = excluded.quality_score,
                    quality_detail_json = excluded.quality_detail_json,
                    sha256 = excluded.sha256,
                    extracted_at = excluded.extracted_at",
            )
            .bind(project_name)
            .bind(*artifact_type)
            .bind(payload_text)
            .bind(byte_size as i64)
            .bind(quality.total_score)
            .bind(&quality_detail_json)
            .bind(&sha256)
            .bind(now)
            .execute(&mut *tx)
            .await?;

            persisted.push(BlobArtifactDto {
                repo_id: project_name.to_string(),
                artifact_type: (*artifact_type).to_string(),
                payload_text: payload_text.clone(),
                byte_size,
                sha256,
                quality,
                extracted_at: now,
            });
        }

        let res = sqlx::query(
            "UPDATE anthropophagy_repos SET
                analyzed_version = CASE WHEN ? != '' THEN ? ELSE analyzed_version END,
                version_drift_detected = CASE WHEN latest_online_version IS NOT NULL AND ? != '' AND ? = latest_online_version THEN 0 ELSE version_drift_detected END,
                stack_base_json = ?,
                repo_kind = ?,
                spdx_license = CASE WHEN spdx_license = '' AND ? != '' THEN ? ELSE spdx_license END,
                license_policy_status = CASE WHEN license_policy_status = 'unknown' AND ? != 'unknown' THEN ? ELSE license_policy_status END,
                pipeline_status = ?,
                last_completed_stage = ?,
                last_error = NULL,
                updated_at = ?
             WHERE project_name = ?",
        )
        .bind(analyzed_version)
        .bind(analyzed_version)
        .bind(analyzed_version)
        .bind(analyzed_version)
        .bind(stack_json)
        .bind(repo_kind_str)
        .bind(effective_spdx)
        .bind(effective_spdx)
        .bind(license_policy_str)
        .bind(license_policy_str)
        .bind(PipelineStatus::Harvested.as_str())
        .bind(AnthropophagyStage::HarvesterStatic.as_str())
        .bind(now)
        .bind(project_name)
        .execute(&mut *tx)
        .await?;

        if res.rows_affected() == 0 {
            return Err(AnthropophagyError::NotFound(format!(
                "Repository '{project_name}' not found"
            )));
        }

        // Preserve any prior completed SGR snapshot before resetting checkpoint for re-synthesis.
        let prev_sql = format!(
            "SELECT {SOLUTION_SELECT_COLUMNS}
             FROM anthropophagy_repos r
             JOIN anthropophagy_solutions s ON s.project_name = r.project_name
             WHERE r.project_name = ? AND s.analyzed_at IS NOT NULL AND s.sgr_checkpoint_block = 5"
        );
        if let Some(prev) = sqlx::query(&prev_sql)
            .bind(project_name)
            .fetch_optional(&mut *tx)
            .await?
        {
            let prev_dto = row_to_solution(&prev)?;
            let snapshot_json = serde_json::to_string(&prev_dto)?;
            let prev_term = enum_to_db(&prev_dto.terminal_classification);
            sqlx::query(
                "INSERT INTO anthropophagy_solution_history (
                    project_name, analyzed_version, score_overall_fit, terminal_classification,
                    spdx_license, snapshot_json, captured_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&prev_dto.project_name)
            .bind(&prev_dto.analyzed_version)
            .bind(prev_dto.score_overall_fit)
            .bind(&prev_term)
            .bind(&prev_dto.spdx_license)
            .bind(&snapshot_json)
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("UPDATE anthropophagy_solutions SET sgr_checkpoint_block = 0 WHERE project_name = ?")
            .bind(project_name)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;
        Ok(persisted)
    }

    /// Reads previously persisted Radar metadata so Harvester can hydrate `blob_09` and version when `radar` is `None`.
    pub async fn get_repo_radar_snapshot(
        &self,
        project_name: &str,
    ) -> Result<Option<crate::radar::GitHubRadarSnapshot>, AnthropophagyError> {
        let row = sqlx::query(
            "SELECT project_name, etag, latest_online_version, version_drift_detected,
                    stars_count, spdx_license, license_policy_status
             FROM anthropophagy_repos WHERE project_name = ?",
        )
        .bind(project_name)
        .fetch_optional(&self.pool)
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };

        let spdx_license: String = row.try_get("spdx_license")?;
        let policy_raw: String = row.try_get("license_policy_status")?;
        Ok(Some(crate::radar::GitHubRadarSnapshot {
            canonical_project_name: row.try_get("project_name")?,
            etag: row.try_get("etag")?,
            not_modified: false,
            latest_online_version: row.try_get("latest_online_version")?,
            version_drift_detected: row.try_get::<i64, _>("version_drift_detected")? != 0,
            stars_count: row.try_get::<i64, _>("stars_count")?.max(0) as u64,
            forks_count: 0,
            open_issues_count: 0,
            description: String::new(),
            default_branch: "main".to_string(),
            spdx_license,
            license_policy: db_to_enum::<LicensePolicyStatus>(&policy_raw),
            archived: false,
            pushed_at: String::new(),
            raw_community_json: String::new(),
        }))
    }

    /// Reads intake context note and repo URL for a repository.
    pub async fn get_repo_intake_context(
        &self,
        project_name: &str,
    ) -> Result<Option<(String, Option<String>)>, AnthropophagyError> {
        let row = sqlx::query(
            "SELECT repo_url, intake_context_note FROM anthropophagy_repos WHERE project_name = ?",
        )
        .bind(project_name)
        .fetch_optional(&self.pool)
        .await?;

        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some((
            row.try_get("repo_url")?,
            row.try_get("intake_context_note")?,
        )))
    }

    /// Upserts Block 3 discriminating justifications for a project.
    pub async fn upsert_justifications(
        &self,
        j: &Block3JustificationDto,
    ) -> Result<(), AnthropophagyError> {
        let now = if j.created_at > 0 {
            j.created_at
        } else {
            Utc::now().timestamp()
        };
        sqlx::query(
            "INSERT INTO anthropophagy_justifications (
                project_name, block_name, justifications_json, created_at
            ) VALUES (?, ?, ?, ?)
            ON CONFLICT(project_name, block_name) DO UPDATE SET
                justifications_json = excluded.justifications_json,
                created_at = excluded.created_at",
        )
        .bind(&j.project_name)
        .bind(&j.block_name)
        .bind(&j.justifications_json)
        .bind(now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Lists Block 3 justifications for a project.
    pub async fn list_justifications(
        &self,
        project_name: &str,
    ) -> Result<Vec<Block3JustificationDto>, AnthropophagyError> {
        let rows = sqlx::query(
            "SELECT project_name, block_name, justifications_json, created_at \
             FROM anthropophagy_justifications WHERE project_name = ? ORDER BY block_name ASC",
        )
        .bind(project_name)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(Block3JustificationDto {
                project_name: row.try_get("project_name")?,
                block_name: row.try_get("block_name")?,
                justifications_json: row.try_get("justifications_json")?,
                created_at: row.try_get("created_at")?,
            });
        }
        Ok(out)
    }

    /// Lists historical snapshots captured before version re-analyses.
    pub async fn list_history(
        &self,
        project_name: &str,
    ) -> Result<Vec<SolutionHistorySnapshotDto>, AnthropophagyError> {
        let rows = sqlx::query(
            "SELECT snapshot_id, project_name, analyzed_version, score_overall_fit, \
                    terminal_classification, spdx_license, snapshot_json, captured_at \
             FROM anthropophagy_solution_history WHERE project_name = ? ORDER BY captured_at DESC, snapshot_id DESC",
        )
        .bind(project_name)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let term_raw: String = row.try_get("terminal_classification")?;
            out.push(SolutionHistorySnapshotDto {
                snapshot_id: row.try_get("snapshot_id")?,
                project_name: row.try_get("project_name")?,
                analyzed_version: row.try_get("analyzed_version")?,
                score_overall_fit: row.try_get("score_overall_fit")?,
                terminal_classification: db_to_enum(&term_raw),
                spdx_license: row.try_get("spdx_license")?,
                snapshot_json: row.try_get("snapshot_json")?,
                captured_at: row.try_get("captured_at")?,
            });
        }
        Ok(out)
    }

    /// Records the start of a batch or single-repo run.
    pub async fn record_run_start(
        &self,
        run: &AnthropophagyRunRecordDto,
    ) -> Result<(), AnthropophagyError> {
        let target_str = enum_to_db(&run.target_stage);
        sqlx::query(
            "INSERT INTO anthropophagy_runs (
                run_id, batch_id, target_stage, status, repos_total,
                repos_completed, repos_failed, input_tokens, cached_input_tokens,
                output_tokens, total_cost_usd, max_budget_usd, started_at, finished_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&run.run_id)
        .bind(&run.batch_id)
        .bind(&target_str)
        .bind(&run.status)
        .bind(run.repos_total as i64)
        .bind(run.repos_completed as i64)
        .bind(run.repos_failed as i64)
        .bind(run.input_tokens as i64)
        .bind(run.cached_input_tokens as i64)
        .bind(run.output_tokens as i64)
        .bind(run.total_cost_usd)
        .bind(run.max_budget_usd)
        .bind(run.started_at)
        .bind(run.finished_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Incrementally updates token and cost counters during a running batch.
    #[allow(clippy::too_many_arguments)]
    pub async fn update_run_metrics(
        &self,
        run_id: &str,
        repos_completed: usize,
        repos_failed: usize,
        input_tokens: u64,
        cached_input_tokens: u64,
        output_tokens: u64,
        total_cost_usd: f64,
    ) -> Result<(), AnthropophagyError> {
        sqlx::query(
            "UPDATE anthropophagy_runs SET
                repos_completed = MAX(repos_completed, ?),
                repos_failed = MAX(repos_failed, ?),
                input_tokens = MAX(input_tokens, ?),
                cached_input_tokens = MAX(cached_input_tokens, ?),
                output_tokens = MAX(output_tokens, ?),
                total_cost_usd = MAX(total_cost_usd, ?)
             WHERE run_id = ?",
        )
        .bind(repos_completed as i64)
        .bind(repos_failed as i64)
        .bind(input_tokens as i64)
        .bind(cached_input_tokens as i64)
        .bind(output_tokens as i64)
        .bind(total_cost_usd)
        .bind(run_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Marks a run finished (`completed`, `budget_capped`, `cancelled`, or `failed`).
    #[allow(clippy::too_many_arguments)]
    pub async fn finish_run(
        &self,
        run_id: &str,
        status: &str,
        repos_completed: usize,
        repos_failed: usize,
        input_tokens: u64,
        cached_input_tokens: u64,
        output_tokens: u64,
        total_cost_usd: f64,
    ) -> Result<(), AnthropophagyError> {
        let now = Utc::now().timestamp();
        sqlx::query(
            "UPDATE anthropophagy_runs SET
                status = ?,
                repos_completed = ?,
                repos_failed = ?,
                input_tokens = ?,
                cached_input_tokens = ?,
                output_tokens = ?,
                total_cost_usd = ?,
                finished_at = ?
             WHERE run_id = ?",
        )
        .bind(status)
        .bind(repos_completed as i64)
        .bind(repos_failed as i64)
        .bind(input_tokens as i64)
        .bind(cached_input_tokens as i64)
        .bind(output_tokens as i64)
        .bind(total_cost_usd)
        .bind(now)
        .bind(run_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Lists recent pipeline runs ordered newest first.
    pub async fn list_recent_runs(
        &self,
        limit: usize,
    ) -> Result<Vec<AnthropophagyRunRecordDto>, AnthropophagyError> {
        let rows = sqlx::query(
            "SELECT run_id, batch_id, target_stage, status, repos_total, repos_completed, repos_failed, \
                    input_tokens, cached_input_tokens, output_tokens, total_cost_usd, max_budget_usd, \
                    started_at, finished_at \
             FROM anthropophagy_runs ORDER BY started_at DESC LIMIT ?",
        )
        .bind(limit.clamp(1, 200) as i64)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(row_to_run_record(&row)?);
        }
        Ok(out)
    }

    /// Lists recent pipeline runs filtered to a specific `batch_id`, ordered newest first.
    pub async fn list_runs_for_batch(
        &self,
        batch_id: &str,
        limit: usize,
    ) -> Result<Vec<AnthropophagyRunRecordDto>, AnthropophagyError> {
        let rows = sqlx::query(
            "SELECT run_id, batch_id, target_stage, status, repos_total, repos_completed, repos_failed, \
                    input_tokens, cached_input_tokens, output_tokens, total_cost_usd, max_budget_usd, \
                    started_at, finished_at \
             FROM anthropophagy_runs WHERE batch_id = ? ORDER BY started_at DESC LIMIT ?",
        )
        .bind(batch_id)
        .bind(limit.clamp(1, 200) as i64)
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(row_to_run_record(&row)?);
        }
        Ok(out)
    }

    /// Resets `human_decision` to `undecided` when re-running synthesis on a post-Gate-2 repo.
    pub async fn reset_human_decision_for_rerun(
        &self,
        project_name: &str,
    ) -> Result<(), AnthropophagyError> {
        let now = Utc::now().timestamp();
        sqlx::query(
            "UPDATE anthropophagy_repos SET
                human_decision = 'undecided',
                human_decided_at = NULL,
                updated_at = ?
             WHERE project_name = ?",
        )
        .bind(now)
        .bind(project_name)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Applies an explicit HITL decision for a single repository and transitions its pipeline status.
    pub async fn set_human_decision(
        &self,
        update: &HumanDecisionUpdateDto,
    ) -> Result<PipelineStatus, AnthropophagyError> {
        let now = Utc::now().timestamp();
        let row = sqlx::query(
            "SELECT r.pipeline_status, r.human_decision, r.human_decided_at, r.last_completed_stage, \
                    COALESCE(s.sgr_checkpoint_block, 0) AS sgr_checkpoint_block \
             FROM anthropophagy_repos r \
             LEFT JOIN anthropophagy_solutions s ON s.project_name = r.project_name \
             WHERE r.project_name = ?",
        )
        .bind(&update.project_name)
        .fetch_optional(&self.pool)
        .await?;

        let Some(row) = row else {
            return Err(AnthropophagyError::NotFound(format!(
                "Repository '{}' not found",
                update.project_name
            )));
        };

        let current_raw: String = row.try_get("pipeline_status")?;
        let current_decision_raw: String = row.try_get("human_decision")?;
        let prev_decided_at: Option<i64> = row.try_get("human_decided_at")?;
        let last_stage_raw: Option<String> = row.try_get("last_completed_stage")?;
        let checkpoint: i64 = row.try_get("sgr_checkpoint_block")?;
        let current_status = PipelineStatus::from_str_lossy(&current_raw);
        let current_decision: HumanDecision = db_to_enum(&current_decision_raw);

        if current_status.is_transient() && update.decision != HumanDecision::Rejected {
            return Err(AnthropophagyError::Validation(format!(
                "Cannot set decision while '{}' is actively processing",
                update.project_name
            )));
        }

        let decision_changed = update.decision != current_decision;
        let (next_status, next_decided_at) = if !decision_changed {
            (current_status, prev_decided_at)
        } else {
            validate_decision_transition(
                &update.project_name,
                update.decision,
                current_status,
                last_stage_raw.as_deref(),
                checkpoint,
            )?;
            let mapped = map_decision_to_status(
                update.decision,
                current_status,
                last_stage_raw.as_deref(),
                checkpoint,
            );
            let ts = if update.decision == HumanDecision::Undecided {
                None
            } else {
                Some(now)
            };
            (mapped, ts)
        };

        let decision_str = enum_to_db(&update.decision);
        let priority_str = update.priority.map(|p| enum_to_db(&p));
        let tags_json = update
            .user_tags
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;

        sqlx::query(
            "UPDATE anthropophagy_repos SET
                human_decision = ?,
                human_priority = COALESCE(?, human_priority),
                human_notes = COALESCE(?, human_notes),
                user_tags_json = COALESCE(?, user_tags_json),
                human_decided_at = ?,
                pipeline_status = ?,
                updated_at = ?
             WHERE project_name = ?",
        )
        .bind(&decision_str)
        .bind(priority_str)
        .bind(&update.notes)
        .bind(tags_json)
        .bind(next_decided_at)
        .bind(next_status.as_str())
        .bind(now)
        .bind(&update.project_name)
        .execute(&self.pool)
        .await?;

        Ok(next_status)
    }

    /// Applies a single HITL decision across multiple selected repositories atomically.
    pub async fn batch_set_human_decision(
        &self,
        batch: &BatchHumanDecisionDto,
    ) -> Result<usize, AnthropophagyError> {
        let now = Utc::now().timestamp();
        let decision_str = enum_to_db(&batch.decision);
        let priority_str = batch.priority.map(|p| enum_to_db(&p));
        let mut updated = 0usize;

        let mut tx = self.pool.begin().await?;
        for project_name in &batch.project_names {
            let row = sqlx::query(
                "SELECT r.pipeline_status, r.human_decision, r.human_decided_at, r.last_completed_stage, \
                        COALESCE(s.sgr_checkpoint_block, 0) AS sgr_checkpoint_block \
                 FROM anthropophagy_repos r \
                 LEFT JOIN anthropophagy_solutions s ON s.project_name = r.project_name \
                 WHERE r.project_name = ?",
            )
            .bind(project_name)
            .fetch_optional(&mut *tx)
            .await?;

            let Some(row) = row else {
                continue;
            };
            let current_raw: String = row.try_get("pipeline_status")?;
            let current_decision_raw: String = row.try_get("human_decision")?;
            let prev_decided_at: Option<i64> = row.try_get("human_decided_at")?;
            let last_stage_raw: Option<String> = row.try_get("last_completed_stage")?;
            let checkpoint: i64 = row.try_get("sgr_checkpoint_block")?;
            let current_status = PipelineStatus::from_str_lossy(&current_raw);
            let current_decision: HumanDecision = db_to_enum(&current_decision_raw);

            if current_status.is_transient() && batch.decision != HumanDecision::Rejected {
                continue;
            }
            let (next_status, next_decided_at) = if batch.decision == current_decision {
                (current_status, prev_decided_at)
            } else {
                if validate_decision_transition(
                    project_name,
                    batch.decision,
                    current_status,
                    last_stage_raw.as_deref(),
                    checkpoint,
                )
                .is_err()
                {
                    continue;
                }
                let mapped = map_decision_to_status(
                    batch.decision,
                    current_status,
                    last_stage_raw.as_deref(),
                    checkpoint,
                );
                let ts = if batch.decision == HumanDecision::Undecided {
                    None
                } else {
                    Some(now)
                };
                (mapped, ts)
            };

            let res = sqlx::query(
                "UPDATE anthropophagy_repos SET
                    human_decision = ?,
                    human_priority = COALESCE(?, human_priority),
                    human_notes = COALESCE(?, human_notes),
                    human_decided_at = ?,
                    pipeline_status = ?,
                    updated_at = ?
                 WHERE project_name = ?",
            )
            .bind(&decision_str)
            .bind(&priority_str)
            .bind(&batch.notes)
            .bind(next_decided_at)
            .bind(next_status.as_str())
            .bind(now)
            .bind(project_name)
            .execute(&mut *tx)
            .await?;
            updated += res.rows_affected() as usize;
        }
        tx.commit().await?;
        Ok(updated)
    }

    /// Recomputes all 7 derived scores and embargo statuses across the database in one transaction.
    pub async fn recalculate_all_derived_scores(
        &self,
        weights: &ScoringWeightsDto,
    ) -> Result<usize, AnthropophagyError> {
        weights
            .validate()
            .map_err(AnthropophagyError::Validation)?;

        let rows = sqlx::query(
            "SELECT project_name, score_human_flow_value, score_novelty_delta, score_philosophical_fit,
                    score_bare_metal_fit, score_architectural_extractability, score_operability,
                    score_runtime_sovereignty, score_model_logic_value, score_ethics_safety,
                    score_creep_risk, score_intrinsic_risk
             FROM anthropophagy_solutions",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut tx = self.pool.begin().await?;
        let mut updated = 0usize;
        for row in rows {
            let project_name: String = row.try_get("project_name")?;
            let base = souls_protocol::BaseScoresDto {
                human_flow_value: row.try_get::<i64, _>("score_human_flow_value")?.clamp(0, 10) as u8,
                novelty_delta: row.try_get::<i64, _>("score_novelty_delta")?.clamp(0, 10) as u8,
                philosophical_fit: row.try_get::<i64, _>("score_philosophical_fit")?.clamp(0, 10) as u8,
                bare_metal_fit: row.try_get::<i64, _>("score_bare_metal_fit")?.clamp(0, 10) as u8,
                architectural_extractability: row
                    .try_get::<i64, _>("score_architectural_extractability")?
                    .clamp(0, 10) as u8,
                operability: row.try_get::<i64, _>("score_operability")?.clamp(0, 10) as u8,
                runtime_sovereignty: row
                    .try_get::<i64, _>("score_runtime_sovereignty")?
                    .clamp(0, 10) as u8,
                model_logic_value: row.try_get::<i64, _>("score_model_logic_value")?.clamp(0, 10) as u8,
                ethics_safety: row.try_get::<i64, _>("score_ethics_safety")?.clamp(0, 10) as u8,
                creep_risk: row.try_get::<i64, _>("score_creep_risk")?.clamp(0, 10) as u8,
                intrinsic_risk: row.try_get::<i64, _>("score_intrinsic_risk")?.clamp(0, 10) as u8,
            };
            let derived = compute_derived_scores(&base, weights);
            let embargo_str = enum_to_db(&derived.embargo_status);

            sqlx::query(
                "UPDATE anthropophagy_solutions SET
                    score_final = ?,
                    score_overall_fit = ?,
                    score_architectural_priority = ?,
                    score_human_product_priority = ?,
                    score_absorption_readiness = ?,
                    score_operational_priority = ?,
                    score_sustainability_adjusted_fit = ?,
                    embargo_status = ?
                 WHERE project_name = ?",
            )
            .bind(derived.score_final)
            .bind(derived.score_overall_fit)
            .bind(derived.score_architectural_priority)
            .bind(derived.score_human_product_priority)
            .bind(derived.score_absorption_readiness)
            .bind(derived.score_operational_priority)
            .bind(derived.score_sustainability_adjusted_fit)
            .bind(&embargo_str)
            .bind(&project_name)
            .execute(&mut *tx)
            .await?;
            updated += 1;
        }
        tx.commit().await?;
        Ok(updated)
    }

    /// Queries the Master Table using view presets, FTS5 full-text search, filters, sorting, and pagination.
    pub async fn query_solutions(
        &self,
        filter: &AnthropophagyQueryFilterDto,
    ) -> Result<AnthropophagySolutionsPageDto, AnthropophagyError> {
        let mut conditions: Vec<String> = Vec::new();
        let mut binds: Vec<String> = Vec::new();

        match filter.view {
            AnthropophagyViewPreset::All => {}
            AnthropophagyViewPreset::Hitl1Triage => {
                conditions.push("r.pipeline_status = 'triaged_awaiting_hitl'".to_string());
            }
            AnthropophagyViewPreset::Processing => {
                conditions.push(
                    "r.pipeline_status IN ('queued_for_triage', 'approved_for_harvest', 'harvesting', 'harvested', 'distilling', 'swarm_debating', 'synthesizing')"
                        .to_string(),
                );
            }
            AnthropophagyViewPreset::Hitl2Decision => {
                conditions.push("r.pipeline_status = 'ready_for_hitl_decision'".to_string());
            }
            AnthropophagyViewPreset::ActionMatrix => {
                conditions.push(
                    "COALESCE(s.terminal_classification, 'UNKNOWN') IN ('STACK_CORE_PLAN_A1','STACK_CORE_PLAN_A2','STACK_CORE_PLAN_B','INTEGRATE_AS_COMPONENT','ABSORB_PARTIALLY') \
                     AND COALESCE(s.embargo_status, 'free') = 'free'"
                        .to_string(),
                );
            }
            AnthropophagyViewPreset::QuarantineRadar => {
                conditions.push(
                    "(COALESCE(s.embargo_status, 'free') = 'embargoed' \
                      OR COALESCE(s.entropy_lockin_risk, 'low') IN ('high', 'critical') \
                      OR COALESCE(s.design_misuse_risk, 'low') IN ('high', 'critical') \
                      OR COALESCE(s.ethics_regulatory_risk, 'low') IN ('high', 'critical') \
                      OR r.license_policy_status IN ('copyleft_viral', 'restrictive') \
                      OR r.version_drift_detected = 1)"
                        .to_string(),
                );
            }
            AnthropophagyViewPreset::ApprovedDeepAnalysis => {
                conditions.push(
                    "(r.pipeline_status = 'approved_for_deep_analysis' OR r.human_decision = 'approved_for_deep_analysis')"
                        .to_string(),
                );
            }
            AnthropophagyViewPreset::Watchlist => {
                conditions.push(
                    "(r.pipeline_status = 'watchlist' OR r.human_decision = 'watchlist')"
                        .to_string(),
                );
            }
            AnthropophagyViewPreset::Rejected => {
                conditions.push(
                    "r.pipeline_status IN ('rejected', 'short_circuited')".to_string(),
                );
            }
        }

        if let Some(batch) = filter.batch_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            conditions.push("r.batch_id = ?".to_string());
            binds.push(batch.to_string());
        }
        if let Some(status) = filter.pipeline_status {
            conditions.push("r.pipeline_status = ?".to_string());
            binds.push(status.as_str().to_string());
        }
        if let Some(macro_cat) = filter.category_macro {
            conditions.push("COALESCE(s.category_macro, 'unknown') = ?".to_string());
            binds.push(enum_to_db(&macro_cat));
        }
        if let Some(term) = filter.terminal_classification {
            conditions.push("COALESCE(s.terminal_classification, 'UNKNOWN') = ?".to_string());
            binds.push(enum_to_db(&term));
        }
        if let Some(lic) = filter.license_policy {
            conditions.push("r.license_policy_status = ?".to_string());
            binds.push(enum_to_db(&lic));
        }

        if let Some(raw_q) = filter
            .search_query
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let escaped = escape_like_pattern(raw_q);
            let like_pat = format!("%{escaped}%");
            if let Some(fts_query) = sanitize_fts5_query(raw_q) {
                conditions.push(
                    "(r.project_name LIKE ? ESCAPE '\\' OR r.batch_id LIKE ? ESCAPE '\\' OR r.user_tags_json LIKE ? ESCAPE '\\' OR COALESCE(r.human_notes, '') LIKE ? ESCAPE '\\' \
                     OR r.project_name IN (SELECT project_name FROM anthropophagy_solutions_fts WHERE anthropophagy_solutions_fts MATCH ?))"
                        .to_string(),
                );
                binds.push(like_pat.clone());
                binds.push(like_pat.clone());
                binds.push(like_pat.clone());
                binds.push(like_pat);
                binds.push(fts_query);
            } else {
                conditions.push(
                    "(r.project_name LIKE ? ESCAPE '\\' OR r.batch_id LIKE ? ESCAPE '\\' OR r.user_tags_json LIKE ? ESCAPE '\\' OR COALESCE(r.human_notes, '') LIKE ? ESCAPE '\\')"
                        .to_string(),
                );
                binds.push(like_pat.clone());
                binds.push(like_pat.clone());
                binds.push(like_pat.clone());
                binds.push(like_pat);
            }
        }

        let where_clause = if conditions.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conditions.join(" AND "))
        };

        let count_sql = format!(
            "SELECT COUNT(*) FROM anthropophagy_repos r \
             LEFT JOIN anthropophagy_solutions s ON s.project_name = r.project_name \
             {where_clause}"
        );
        let mut count_q = sqlx::query_scalar::<_, i64>(&count_sql);
        for b in &binds {
            count_q = count_q.bind(b);
        }
        let total_count = count_q.fetch_one(&self.pool).await?.max(0) as usize;

        let hitl_pending_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM anthropophagy_repos \
             WHERE pipeline_status IN ('triaged_awaiting_hitl', 'ready_for_hitl_decision')",
        )
        .fetch_one(&self.pool)
        .await?
        .max(0) as usize;

        let sort_col = allowlisted_sort_column(filter.sort_by.as_deref());
        let sort_dir = if filter.sort_desc { "DESC" } else { "ASC" };
        let limit = filter.limit.unwrap_or(100).clamp(1, 500) as i64;
        let offset = filter.offset.unwrap_or(0) as i64;

        let select_sql = format!(
            "SELECT {SOLUTION_SELECT_COLUMNS}
             FROM anthropophagy_repos r
             LEFT JOIN anthropophagy_solutions s ON s.project_name = r.project_name
             {where_clause}
             ORDER BY {sort_col} {sort_dir}, r.updated_at DESC
             LIMIT ? OFFSET ?"
        );

        let mut query = sqlx::query(&select_sql);
        for b in &binds {
            query = query.bind(b);
        }
        query = query.bind(limit).bind(offset);

        let rows = query.fetch_all(&self.pool).await?;
        let mut items = Vec::with_capacity(rows.len());
        for row in rows {
            items.push(row_to_solution(&row)?);
        }

        Ok(AnthropophagySolutionsPageDto {
            total_count,
            hitl_pending_count,
            items,
        })
    }

    /// Loads lightweight repository summaries filtered optionally by batch or status (up to 10,000 rows).
    pub async fn list_repo_summaries(
        &self,
        batch_id: Option<&str>,
        status: Option<PipelineStatus>,
    ) -> Result<Vec<AnthropophagyRepoSummaryDto>, AnthropophagyError> {
        let mut conds = Vec::new();
        let mut binds: Vec<String> = Vec::new();
        if let Some(b) = batch_id.map(str::trim).filter(|s| !s.is_empty()) {
            conds.push("r.batch_id = ?");
            binds.push(b.to_string());
        }
        if let Some(st) = status {
            conds.push("r.pipeline_status = ?");
            binds.push(st.as_str().to_string());
        }
        let where_sql = if conds.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conds.join(" AND "))
        };
        let sql = format!(
            "SELECT r.project_name, r.repo_url, r.batch_id, r.pipeline_status,
                    r.human_decision, r.human_priority, r.spdx_license, r.license_policy_status,
                    r.stars_count, r.analyzed_version, r.version_drift_detected,
                    s.terminal_classification, s.category_macro, s.score_overall_fit,
                    s.score_human_flow_value, s.score_novelty_delta, s.embargo_status,
                    s.original_proposal_summary, s.gold_to_extract
             FROM anthropophagy_repos r
             LEFT JOIN anthropophagy_solutions s ON s.project_name = r.project_name
             {where_sql}
             ORDER BY r.updated_at DESC
             LIMIT 10000"
        );
        let mut q = sqlx::query(&sql);
        for b in &binds {
            q = q.bind(b);
        }
        let rows = q.fetch_all(&self.pool).await?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let status_raw: String = row.try_get("pipeline_status")?;
            out.push(AnthropophagyRepoSummaryDto {
                project_name: row.try_get("project_name")?,
                repo_url: row.try_get("repo_url")?,
                batch_id: row.try_get("batch_id")?,
                pipeline_status: PipelineStatus::from_str_lossy(&status_raw),
                human_decision: db_to_enum::<HumanDecision>(&row.try_get::<String, _>("human_decision")?),
                human_priority: db_to_enum::<HumanPriority>(&row.try_get::<String, _>("human_priority")?),
                terminal_classification: db_to_enum::<TerminalClassification>(&opt_str_col(
                    &row,
                    "terminal_classification",
                )?),
                category_macro: db_to_enum::<CategoryMacro>(&opt_str_col(&row, "category_macro")?),
                spdx_license: row.try_get("spdx_license")?,
                license_policy_status: db_to_enum::<LicensePolicyStatus>(
                    &row.try_get::<String, _>("license_policy_status")?,
                ),
                stars_count: row.try_get::<i64, _>("stars_count")?.max(0) as u64,
                analyzed_version: row.try_get("analyzed_version")?,
                version_drift_detected: row.try_get::<i64, _>("version_drift_detected")? != 0,
                score_overall_fit: opt_f64_col(&row, "score_overall_fit")?,
                score_human_flow_value: opt_u8_col(&row, "score_human_flow_value")?,
                score_novelty_delta: opt_u8_col(&row, "score_novelty_delta")?,
                embargo_status: db_to_enum::<EmbargoStatus>(&opt_str_col(&row, "embargo_status")?),
                original_proposal_summary: opt_str_col(&row, "original_proposal_summary")?,
                gold_to_extract: opt_str_col(&row, "gold_to_extract")?,
            });
        }
        Ok(out)
    }

    /// Retrieves the complete 360° dossier for a repository.
    pub async fn get_dossier(
        &self,
        project_name: &str,
        weights: &ScoringWeightsDto,
    ) -> Result<AnthropophagyDossierDto, AnthropophagyError> {
        let sql = format!(
            "SELECT {SOLUTION_SELECT_COLUMNS}
             FROM anthropophagy_repos r
             LEFT JOIN anthropophagy_solutions s ON s.project_name = r.project_name
             WHERE r.project_name = ?"
        );
        let row = sqlx::query(&sql)
            .bind(project_name)
            .fetch_optional(&self.pool)
            .await?;

        let Some(row) = row else {
            return Err(AnthropophagyError::NotFound(format!(
                "Repository '{project_name}' not found"
            )));
        };

        let solution = row_to_solution(&row)?;
        let derived = compute_derived_scores(&solution.base_scores(), weights);
        let blobs = self.list_blobs(project_name).await?;
        let essences = self.list_essences(project_name).await?;
        let debate = self.get_debate(project_name).await?;
        let justifications = self.list_justifications(project_name).await?;
        let history = self.list_history(project_name).await?;
        let runs = if !solution.batch_id.trim().is_empty() {
            self.list_runs_for_batch(&solution.batch_id, 10).await?
        } else {
            self.list_recent_runs(5).await?
        };

        Ok(AnthropophagyDossierDto {
            solution,
            score_breakdown: derived.breakdown,
            blobs,
            essences,
            debate,
            justifications,
            history,
            runs,
        })
    }

    /// Computes overview KPIs, HITL counters, FinOps totals, and average blob quality.
    pub async fn get_overview_metrics(&self) -> Result<AnthropophagyOverviewDto, AnthropophagyError> {
        let total_repos = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM anthropophagy_repos")
            .fetch_one(&self.pool)
            .await?
            .max(0) as usize;

        let hitl_1_pending_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM anthropophagy_repos WHERE pipeline_status = 'triaged_awaiting_hitl'",
        )
        .fetch_one(&self.pool)
        .await?
        .max(0) as usize;

        let hitl_2_pending_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM anthropophagy_repos WHERE pipeline_status = 'ready_for_hitl_decision'",
        )
        .fetch_one(&self.pool)
        .await?
        .max(0) as usize;

        let approved_deep_analysis_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM anthropophagy_repos WHERE pipeline_status = 'approved_for_deep_analysis' OR human_decision = 'approved_for_deep_analysis'",
        )
        .fetch_one(&self.pool)
        .await?
        .max(0) as usize;

        let quarantine_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM vw_quarantine_radar",
        )
        .fetch_one(&self.pool)
        .await?
        .max(0) as usize;

        let active_runs_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM anthropophagy_runs WHERE status = 'running'",
        )
        .fetch_one(&self.pool)
        .await?
        .max(0) as usize;

        let runs_agg = sqlx::query(
            "SELECT COALESCE(SUM(total_cost_usd), 0.0) AS cost_sum,
                    COALESCE(SUM(repos_completed), 0) AS repos_sum,
                    COALESCE(SUM(input_tokens), 0) AS in_toks,
                    COALESCE(SUM(cached_input_tokens), 0) AS cached_toks
             FROM anthropophagy_runs",
        )
        .fetch_one(&self.pool)
        .await?;

        let total_cost_usd: f64 = runs_agg.try_get("cost_sum")?;
        let repos_completed_sum = runs_agg.try_get::<i64, _>("repos_sum")?.max(0) as f64;
        let in_toks = runs_agg.try_get::<i64, _>("in_toks")?.max(0) as f64;
        let cached_toks = runs_agg.try_get::<i64, _>("cached_toks")?.max(0) as f64;

        let avg_cost_per_repo_usd = if repos_completed_sum > 0.0 {
            (total_cost_usd / repos_completed_sum * 10000.0).round() / 10000.0
        } else {
            0.0
        };
        let avg_cache_hit_ratio = if in_toks > 0.0 {
            ((cached_toks / in_toks).clamp(0.0, 1.0) * 1000.0).round() / 1000.0
        } else {
            0.0
        };

        let avg_blob_quality_score: f64 = sqlx::query_scalar::<_, f64>(
            "SELECT COALESCE(AVG(quality_score), 0.0) FROM anthropophagy_blobs",
        )
        .fetch_one(&self.pool)
        .await?;

        Ok(AnthropophagyOverviewDto {
            total_repos,
            hitl_1_pending_count,
            hitl_2_pending_count,
            hitl_total_pending: hitl_1_pending_count + hitl_2_pending_count,
            approved_deep_analysis_count,
            quarantine_count,
            active_runs_count,
            total_cost_usd: (total_cost_usd * 10000.0).round() / 10000.0,
            avg_cost_per_repo_usd,
            avg_cache_hit_ratio,
            avg_blob_quality_score: (avg_blob_quality_score * 100.0).round() / 100.0,
            ..Default::default()
        })
    }

    /// Aggregates average blob quality score and sample count per `artifact_type`.
    pub async fn get_blob_quality_summary(
        &self,
    ) -> Result<Vec<(String, f64, usize)>, AnthropophagyError> {
        let rows = sqlx::query(
            "SELECT artifact_type, COALESCE(AVG(quality_score), 0.0) AS avg_score, COUNT(*) AS n \
             FROM anthropophagy_blobs GROUP BY artifact_type ORDER BY artifact_type ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push((
                row.try_get("artifact_type")?,
                (row.try_get::<f64, _>("avg_score")? * 100.0).round() / 100.0,
                row.try_get::<i64, _>("n")?.max(0) as usize,
            ));
        }
        Ok(out)
    }
}

fn enum_to_db<T: Serialize>(val: &T) -> String {
    match serde_json::to_value(val) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

fn db_to_enum<T: DeserializeOwned + Default>(raw: &str) -> T {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return T::default();
    }
    serde_json::from_value(serde_json::Value::String(trimmed.to_string())).unwrap_or_default()
}

fn opt_str_col(row: &SqliteRow, col: &str) -> Result<String, AnthropophagyError> {
    Ok(row.try_get::<Option<String>, _>(col)?.unwrap_or_default())
}

fn opt_json_vec<T: DeserializeOwned>(
    row: &SqliteRow,
    col: &str,
) -> Result<Vec<T>, AnthropophagyError> {
    let raw = opt_str_col(row, col)?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_str::<Vec<T>>(&raw).unwrap_or_default())
}

fn opt_u8_col(row: &SqliteRow, col: &str) -> Result<u8, AnthropophagyError> {
    Ok(row
        .try_get::<Option<i64>, _>(col)?
        .unwrap_or(0)
        .clamp(0, 10) as u8)
}

fn opt_f64_col(row: &SqliteRow, col: &str) -> Result<f64, AnthropophagyError> {
    Ok(row.try_get::<Option<f64>, _>(col)?.unwrap_or(0.0))
}

fn parse_stage_opt(raw: Option<String>) -> Option<AnthropophagyStage> {
    match raw.as_deref() {
        Some("intake_radar") => Some(AnthropophagyStage::IntakeRadar),
        Some("scout_triage") => Some(AnthropophagyStage::ScoutTriage),
        Some("harvester_static") => Some(AnthropophagyStage::HarvesterStatic),
        Some("distillation") => Some(AnthropophagyStage::Distillation),
        Some("swarm_debate") => Some(AnthropophagyStage::SwarmDebate),
        Some("synthesis") => Some(AnthropophagyStage::Synthesis),
        Some("deep_analysis") => Some(AnthropophagyStage::DeepAnalysis),
        _ => None,
    }
}

fn escape_like_pattern(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn row_to_run_record(row: &SqliteRow) -> Result<AnthropophagyRunRecordDto, AnthropophagyError> {
    let stage_raw: String = row.try_get("target_stage")?;
    Ok(AnthropophagyRunRecordDto {
        run_id: row.try_get("run_id")?,
        batch_id: row.try_get("batch_id")?,
        target_stage: db_to_enum(&stage_raw),
        status: row.try_get("status")?,
        repos_total: row.try_get::<i64, _>("repos_total")?.max(0) as usize,
        repos_completed: row.try_get::<i64, _>("repos_completed")?.max(0) as usize,
        repos_failed: row.try_get::<i64, _>("repos_failed")?.max(0) as usize,
        input_tokens: row.try_get::<i64, _>("input_tokens")?.max(0) as u64,
        cached_input_tokens: row.try_get::<i64, _>("cached_input_tokens")?.max(0) as u64,
        output_tokens: row.try_get::<i64, _>("output_tokens")?.max(0) as u64,
        total_cost_usd: row.try_get("total_cost_usd")?,
        max_budget_usd: row.try_get("max_budget_usd")?,
        started_at: row.try_get("started_at")?,
        finished_at: row.try_get("finished_at")?,
    })
}

fn validate_decision_transition(
    project_name: &str,
    decision: HumanDecision,
    current: PipelineStatus,
    last_stage: Option<&str>,
    checkpoint: i64,
) -> Result<(), AnthropophagyError> {
    let is_synthesized = checkpoint == 5
        || matches!(last_stage, Some("synthesis" | "deep_analysis"))
        || matches!(
            current,
            PipelineStatus::ReadyForHitlDecision
                | PipelineStatus::ApprovedForDeepAnalysis
                | PipelineStatus::InspirationReference
        );
    match decision {
        HumanDecision::ApprovedForHarvest if is_synthesized => Err(AnthropophagyError::Validation(
            format!(
                "Repository '{project_name}' is already synthesized (Gate 2); use ReRunStageOnly or Gate 2 decisions instead of ApprovedForHarvest"
            ),
        )),
        HumanDecision::ApprovedForDeepAnalysis if !is_synthesized => Err(
            AnthropophagyError::Validation(format!(
                "Repository '{project_name}' has not completed Stage 5 Synthesis yet (Gate 1); approve for harvest first"
            )),
        ),
        _ => Ok(()),
    }
}

fn map_decision_to_status(
    decision: HumanDecision,
    current: PipelineStatus,
    last_stage: Option<&str>,
    checkpoint: i64,
) -> PipelineStatus {
    match decision {
        HumanDecision::Undecided => {
            if checkpoint == 5 || last_stage == Some("synthesis") {
                PipelineStatus::ReadyForHitlDecision
            } else if last_stage == Some("scout_triage") {
                PipelineStatus::TriagedAwaitingHitl
            } else if matches!(
                last_stage,
                Some("harvester_static" | "distillation" | "swarm_debate")
            ) {
                PipelineStatus::Harvested
            } else if last_stage == Some("intake_radar") {
                PipelineStatus::QueuedForTriage
            } else if matches!(
                current,
                PipelineStatus::Rejected
                    | PipelineStatus::Watchlist
                    | PipelineStatus::InspirationReference
                    | PipelineStatus::ApprovedForHarvest
                    | PipelineStatus::ApprovedForDeepAnalysis
            ) {
                PipelineStatus::IntakePending
            } else {
                current
            }
        }
        HumanDecision::ApprovedForHarvest => PipelineStatus::ApprovedForHarvest,
        HumanDecision::ApprovedForDeepAnalysis => PipelineStatus::ApprovedForDeepAnalysis,
        HumanDecision::InspirationReference => PipelineStatus::InspirationReference,
        HumanDecision::Watchlist => PipelineStatus::Watchlist,
        HumanDecision::Rejected => PipelineStatus::Rejected,
    }
}

fn allowlisted_sort_column(sort_by: Option<&str>) -> &'static str {
    match sort_by.unwrap_or("score_overall_fit") {
        "project_name" => "r.project_name",
        "batch_id" => "r.batch_id",
        "pipeline_status" => "r.pipeline_status",
        "stars_count" => "r.stars_count",
        "human_priority" => "r.human_priority",
        "human_decision" => "r.human_decision",
        "score_final" => "COALESCE(s.score_final, 0.0)",
        "score_overall_fit" => "COALESCE(s.score_overall_fit, 0.0)",
        "score_human_flow_value" => "COALESCE(s.score_human_flow_value, 0)",
        "score_novelty_delta" => "COALESCE(s.score_novelty_delta, 0)",
        "score_architectural_priority" => "COALESCE(s.score_architectural_priority, 0.0)",
        "score_human_product_priority" => "COALESCE(s.score_human_product_priority, 0.0)",
        "score_absorption_readiness" => "COALESCE(s.score_absorption_readiness, 0.0)",
        "score_operational_priority" => "COALESCE(s.score_operational_priority, 0.0)",
        "score_sustainability_adjusted_fit" => "COALESCE(s.score_sustainability_adjusted_fit, 0.0)",
        "analyzed_at" => "COALESCE(s.analyzed_at, 0)",
        "updated_at" => "r.updated_at",
        _ => "COALESCE(s.score_overall_fit, 0.0)",
    }
}

fn sanitize_fts5_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .map(|tok| {
            tok.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect::<String>()
        })
        .filter(|tok| !tok.is_empty())
        .map(|tok| format!("\"{tok}\"*"))
        .collect();

    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" "))
    }
}

fn row_to_solution(row: &SqliteRow) -> Result<AnthropophagySolutionDto, AnthropophagyError> {
    let status_raw: String = row.try_get("pipeline_status")?;
    let last_stage_raw: Option<String> = row.try_get("last_completed_stage")?;

    Ok(AnthropophagySolutionDto {
        project_name: row.try_get("project_name")?,
        repo_url: row.try_get("repo_url")?,
        batch_id: row.try_get("batch_id")?,
        user_tags: opt_json_vec(row, "user_tags_json")?,
        intake_context_note: row.try_get("intake_context_note")?,
        analyzed_version: row.try_get("analyzed_version")?,
        latest_online_version: row.try_get("latest_online_version")?,
        version_drift_detected: row.try_get::<i64, _>("version_drift_detected")? != 0,
        stars_count: row.try_get::<i64, _>("stars_count")?.max(0) as u64,
        spdx_license: row.try_get("spdx_license")?,
        license_policy_status: db_to_enum::<LicensePolicyStatus>(&row.try_get::<String, _>(
            "license_policy_status",
        )?),
        stack_base: opt_json_vec(row, "stack_base_json")?,
        repo_kind: db_to_enum::<RepoKind>(&row.try_get::<String, _>("repo_kind")?),

        pipeline_status: PipelineStatus::from_str_lossy(&status_raw),
        last_completed_stage: parse_stage_opt(last_stage_raw),
        human_decision: db_to_enum::<HumanDecision>(&row.try_get::<String, _>("human_decision")?),
        human_priority: db_to_enum::<HumanPriority>(&row.try_get::<String, _>("human_priority")?),
        human_notes: row.try_get("human_notes")?,
        human_decided_at: row.try_get("human_decided_at")?,
        analyzed_at: row.try_get::<Option<i64>, _>("analyzed_at")?,
        engine_signature: opt_str_col(row, "engine_signature")?,
        sgr_checkpoint_block: row
            .try_get::<Option<i64>, _>("sgr_checkpoint_block")?
            .unwrap_or(0)
            .clamp(0, 5) as u8,
        retry_count: row.try_get::<i64, _>("retry_count")?.max(0) as u32,
        last_error: row.try_get("last_error")?,

        declared_description: opt_str_col(row, "declared_description")?,
        original_proposal_summary: opt_str_col(row, "original_proposal_summary")?,
        lens_a_product_ux: opt_str_col(row, "lens_a_product_ux")?,
        lens_b_architecture: opt_str_col(row, "lens_b_architecture")?,
        lens_c_operations: opt_str_col(row, "lens_c_operations")?,
        swarm_synthesis: opt_str_col(row, "swarm_synthesis")?,
        existing_engine_overlap: opt_str_col(row, "existing_engine_overlap")?,

        decision_rationale: opt_str_col(row, "decision_rationale")?,
        executive_verdict: opt_str_col(row, "executive_verdict")?,
        optimistic_cannibalization_bullets: opt_json_vec(
            row,
            "optimistic_cannibalization_bullets_json",
        )?,
        primary_risk: opt_str_col(row, "primary_risk")?,
        red_line_constraint: opt_str_col(row, "red_line_constraint")?,
        observations: opt_str_col(row, "observations")?,
        where_ai_should_not_enter: opt_str_col(row, "where_ai_should_not_enter")?,

        gold_to_extract: opt_str_col(row, "gold_to_extract")?,
        deep_pattern: opt_str_col(row, "deep_pattern")?,
        transplantable_core: opt_str_col(row, "transplantable_core")?,
        logic_math_heuristic: opt_str_col(row, "logic_math_heuristic")?,
        real_structural_problem: opt_str_col(row, "real_structural_problem")?,
        technical_nuance: opt_str_col(row, "technical_nuance")?,
        integration_exact_role: opt_str_col(row, "integration_exact_role")?,
        must_components_product_ux: opt_json_vec(row, "must_components_product_ux_json")?,
        must_components_architecture: opt_json_vec(row, "must_components_architecture_json")?,
        must_components_operations: opt_json_vec(row, "must_components_operations_json")?,
        detected_toxic_deps: opt_json_vec(row, "detected_toxic_deps_json")?,
        do_not_absorb: opt_json_vec(row, "do_not_absorb_json")?,

        terminal_classification: db_to_enum::<TerminalClassification>(&opt_str_col(
            row,
            "terminal_classification",
        )?),
        cannibalization_action: db_to_enum::<CannibalizationAction>(&opt_str_col(
            row,
            "cannibalization_action",
        )?),
        category_macro: db_to_enum::<CategoryMacro>(&opt_str_col(row, "category_macro")?),
        category_sub: opt_str_col(row, "category_sub")?,
        extraction_horizon: db_to_enum::<ExtractionHorizon>(&opt_str_col(
            row,
            "extraction_horizon",
        )?),
        integration_type: db_to_enum::<IntegrationType>(&opt_str_col(row, "integration_type")?),
        capability_nature_primary: db_to_enum::<CapabilityNaturePrimary>(&opt_str_col(
            row,
            "capability_nature_primary",
        )?),
        architectural_topology: db_to_enum::<ArchitecturalTopology>(&opt_str_col(
            row,
            "architectural_topology",
        )?),
        landing_vectors: opt_json_vec::<LandingVector>(row, "landing_vectors_json")?,
        target_crates: opt_json_vec::<TargetCrate>(row, "target_crates_json")?,

        temporal_stability: db_to_enum::<TemporalStability>(&opt_str_col(
            row,
            "temporal_stability",
        )?),
        bare_metal_fit: db_to_enum::<FitLevel4>(&opt_str_col(row, "bare_metal_fit")?),
        extractability_level: db_to_enum::<FitLevel4>(&opt_str_col(row, "extractability_level")?),
        runtime_sovereignty_fit: db_to_enum::<FitLevel4>(&opt_str_col(
            row,
            "runtime_sovereignty_fit",
        )?),
        local_first_fit: db_to_enum::<FitLevel4>(&opt_str_col(row, "local_first_fit")?),
        operability_level: db_to_enum::<FitLevel4>(&opt_str_col(row, "operability_level")?),
        adoptability_friction: db_to_enum::<BurdenLevel>(&opt_str_col(
            row,
            "adoptability_friction",
        )?),
        sustainability_level: db_to_enum::<Scale5>(&opt_str_col(row, "sustainability_level")?),
        maintenance_evolution_burden: db_to_enum::<BurdenLevel>(&opt_str_col(
            row,
            "maintenance_evolution_burden",
        )?),
        observability_recoverability: db_to_enum::<Scale5>(&opt_str_col(
            row,
            "observability_recoverability",
        )?),
        degradation_behavior: db_to_enum::<DegradationBehavior>(&opt_str_col(
            row,
            "degradation_behavior",
        )?),
        imperfection_tolerance: db_to_enum::<Scale5>(&opt_str_col(
            row,
            "imperfection_tolerance",
        )?),
        discipline_dependency: db_to_enum::<DisciplineDependency>(&opt_str_col(
            row,
            "discipline_dependency",
        )?),
        entropy_lockin_risk: db_to_enum::<RiskLevel4>(&opt_str_col(row, "entropy_lockin_risk")?),
        design_misuse_risk: db_to_enum::<RiskLevel4>(&opt_str_col(row, "design_misuse_risk")?),
        ethics_regulatory_risk: db_to_enum::<RiskLevel4>(&opt_str_col(
            row,
            "ethics_regulatory_risk",
        )?),

        score_human_flow_value: opt_u8_col(row, "score_human_flow_value")?,
        score_novelty_delta: opt_u8_col(row, "score_novelty_delta")?,
        score_philosophical_fit: opt_u8_col(row, "score_philosophical_fit")?,
        score_bare_metal_fit: opt_u8_col(row, "score_bare_metal_fit")?,
        score_architectural_extractability: opt_u8_col(
            row,
            "score_architectural_extractability",
        )?,
        score_operability: opt_u8_col(row, "score_operability")?,
        score_runtime_sovereignty: opt_u8_col(row, "score_runtime_sovereignty")?,
        score_model_logic_value: opt_u8_col(row, "score_model_logic_value")?,
        score_ethics_safety: opt_u8_col(row, "score_ethics_safety")?,
        score_creep_risk: opt_u8_col(row, "score_creep_risk")?,
        score_intrinsic_risk: opt_u8_col(row, "score_intrinsic_risk")?,

        score_final: opt_f64_col(row, "score_final")?,
        score_overall_fit: opt_f64_col(row, "score_overall_fit")?,
        score_architectural_priority: opt_f64_col(row, "score_architectural_priority")?,
        score_human_product_priority: opt_f64_col(row, "score_human_product_priority")?,
        score_absorption_readiness: opt_f64_col(row, "score_absorption_readiness")?,
        score_operational_priority: opt_f64_col(row, "score_operational_priority")?,
        score_sustainability_adjusted_fit: opt_f64_col(
            row,
            "score_sustainability_adjusted_fit",
        )?,
        valid_from: row.try_get::<Option<i64>, _>("valid_from")?.unwrap_or(0),
        valid_to: row.try_get::<Option<i64>, _>("valid_to")?,
        embargo_status: db_to_enum::<EmbargoStatus>(&opt_str_col(row, "embargo_status")?),
    })
}
