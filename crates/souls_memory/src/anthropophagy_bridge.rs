//! Bridge promoting curated Souls Anthropophagy verdicts into Hipocampo L3
//! (`organ_vault`, `epistemic_memories` STABLE + FTS5 + optional LanceDB vector, and LadybugDB).

use std::collections::HashSet;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use souls_protocol::{
    AnthropophagySolutionDto, EpistemicMemoryRecord, EpistemicPartition,
};
use tracing::warn;

use crate::error::MemoryError;
use crate::ladybug::{OntologicalEdge, OntologicalNode};
use crate::lancedb::VECTOR_DIMENSION;
use crate::sqlite::{upsert_organ_vault_record, OrganVaultRecord};
use crate::SoulsMemoryStore;

/// Summary of artifacts created or updated when promoting an Anthropophagy solution into Hipocampo L3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropophagyPromotionReport {
    pub project_name: String,
    pub organ_id: String,
    pub epistemic_memory_id: Option<String>,
    pub ladybug_node_id: String,
    pub ladybug_edges_created: usize,
    pub vector_indexed: bool,
}

fn deterministic_slug(project_name: &str) -> String {
    let canonical = project_name.trim().to_ascii_lowercase();
    let mut hasher = Sha256::new();
    hasher.update(canonical.as_bytes());
    let digest = hasher.finalize();
    let mut hash8 = String::with_capacity(8);
    for b in digest.iter().take(4) {
        let _ = write!(&mut hash8, "{b:02x}");
    }

    let raw: String = canonical
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let trimmed = raw.trim_matches('_');
    let base = if trimmed.is_empty() {
        "unknown_repo"
    } else {
        trimmed
    };
    format!("{base}_{hash8}")
}

#[inline]
fn sanitize_unit_score(raw: f64, min: f64, max: f64) -> f32 {
    if raw.is_finite() {
        (raw / 10.0).clamp(min, max) as f32
    } else {
        min as f32
    }
}

fn enum_snake<T: Serialize>(value: &T, fallback: &str) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

/// Promotes an approved or high-signal `AnthropophagySolutionDto` idempotently into:
/// 1. `organ_vault` (FrankenSQLite purified reusable core catalog),
/// 2. `epistemic_memories` (`STABLE` + FTS5 + optional LanceDB 384-d vector), and
/// 3. `LadybugDB` (`anthropophagy_solution` node + `relates_to` edges to `target_crates`).
pub async fn promote_anthropophagy_to_memory(
    store: &SoulsMemoryStore,
    solution: &AnthropophagySolutionDto,
    include_epistemic: bool,
    embedding: Option<Vec<f32>>,
    now_epoch_sec: i64,
) -> Result<AnthropophagyPromotionReport, MemoryError> {
    let blocks_code = solution.license_policy_status.blocks_code_absorption();
    let is_code_action = solution.cannibalization_action.is_code_absorption();
    let is_code_classification = solution.terminal_classification.is_code_absorption();
    if blocks_code && (is_code_action || is_code_classification) {
        return Err(MemoryError::OntologyViolation {
            reason: format!(
                "License firewall blocked code-organ promotion for {:?} repository '{}' (only clean-room conceptual reference is permitted)",
                solution.license_policy_status,
                solution.project_name
            ),
            violated_node: solution.project_name.clone(),
        });
    }

    let slug = deterministic_slug(&solution.project_name);
    let organ_id = format!("organ_anthro_{slug}");
    let memory_id = format!("mem_anthro_{slug}");
    let ladybug_node_id = format!("anthro_repo_{slug}");
    let pool = store.pool();

    let symbol_name = if solution.transplantable_core.trim().is_empty() {
        solution.project_name.clone()
    } else {
        solution.transplantable_core.trim().to_string()
    };
    let language = if solution.stack_base.is_empty() {
        "unknown".to_string()
    } else {
        solution.stack_base.join(",")
    };
    let spdx_license = if solution.spdx_license.trim().is_empty() {
        "UNKNOWN".to_string()
    } else {
        solution.spdx_license.trim().to_string()
    };
    let ast_kind = if blocks_code {
        "concept_clean_room".to_string()
    } else {
        enum_snake(&solution.cannibalization_action, "concept")
    };

    let mut deps = Vec::new();
    deps.extend(solution.must_components_architecture.iter().cloned());
    deps.extend(solution.must_components_product_ux.iter().cloned());
    deps.extend(solution.must_components_operations.iter().cloned());
    let dependencies_json = serde_json::to_string(&deps)?;

    let signature_decl = [
        solution.gold_to_extract.trim(),
        solution.logic_math_heuristic.trim(),
        solution.integration_exact_role.trim(),
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" | ");

    let clean_banned: Vec<String> = solution
        .do_not_absorb
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let do_not_absorb = if clean_banned.is_empty() {
        "- N/A".to_string()
    } else {
        clean_banned
            .iter()
            .map(|item| format!("- {item}"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let firewall_banner = solution.license_policy_status.firewall_banner();

    let pure_implementation = format!(
        "{firewall_banner}# {project}\n\n\
         - Version: {version}\n\
         - Classification: {term:?}\n\
         - Fit: {fit:.1} | Human Flow: {hf}/10 | Novelty Delta: {nd}/10\n\n\
         ## Executive Verdict\n{verdict}\n\n\
         ## Transplantable Core\n{core}\n\n\
         ## Deep Pattern\n{deep}\n\n\
         ## Logic / Math Heuristic\n{heuristic}\n\n\
         ## Red Line Constraint\n{red_line}\n\n\
         ## Where AI Should Not Enter\n{no_ai}\n\n\
         ## Do Not Absorb\n{do_not_absorb}\n",
        project = solution.project_name,
        version = solution.analyzed_version,
        term = solution.terminal_classification,
        fit = solution.score_overall_fit,
        hf = solution.score_human_flow_value,
        nd = solution.score_novelty_delta,
        verdict = solution.executive_verdict.trim(),
        core = solution.transplantable_core.trim(),
        deep = solution.deep_pattern.trim(),
        heuristic = solution.logic_math_heuristic.trim(),
        red_line = solution.red_line_constraint.trim(),
        no_ai = solution.where_ai_should_not_enter.trim(),
    );

    let organ = OrganVaultRecord {
        id: organ_id.clone(),
        symbol_name,
        language,
        spdx_license,
        source_repository: solution.repo_url.clone(),
        ast_kind,
        dependencies_json,
        signature_decl,
        loc_count: pure_implementation.lines().count().max(1) as i64,
        pure_implementation: pure_implementation.clone(),
        cyclomatic_complexity: i64::from(solution.score_creep_risk.max(solution.score_intrinsic_risk)),
        created_at: now_epoch_sec,
    };
    upsert_organ_vault_record(&pool, &organ).await?;

    let mut epistemic_memory_id = None;
    let mut vector_indexed = false;
    if include_epistemic {
        let content = format!(
            "[Anthropophagy Organ] {project} ({version}, {spdx}) — Fit {fit:.1}/10 | \
             Gold: {gold} | Core: {core} | Heuristic: {heur} | Overlap: {overlap} | Verdict: {verdict}",
            project = solution.project_name,
            version = solution.analyzed_version,
            spdx = organ.spdx_license,
            fit = solution.score_overall_fit,
            gold = solution.gold_to_extract.trim(),
            core = solution.transplantable_core.trim(),
            heur = solution.logic_math_heuristic.trim(),
            overlap = solution.existing_engine_overlap.trim(),
            verdict = solution.executive_verdict.trim(),
        );
        let record = EpistemicMemoryRecord {
            id: memory_id.clone(),
            session_id: "anthropophagy".to_string(),
            category: "anthropophagy_organ".to_string(),
            content: content.clone(),
            partition: EpistemicPartition::Stable,
            salience: sanitize_unit_score(solution.score_overall_fit, 0.5, 1.0),
            access_count: 1,
            source_ref: Some(format!(
                "anthropophagy:{}@{}",
                solution.project_name, solution.analyzed_version
            )),
            created_at: now_epoch_sec,
            last_accessed_at: now_epoch_sec,
            updated_at: now_epoch_sec,
        };
        store.upsert_epistemic_memory(&record).await?;
        epistemic_memory_id = Some(memory_id.clone());

        if let Some(vec) = embedding {
            if vec.len() == VECTOR_DIMENSION {
                match store
                    .lance_store()
                    .upsert_vector(&memory_id, &solution.project_name, &content, "STABLE", vec)
                    .await
                {
                    Ok(()) => vector_indexed = true,
                    Err(e) => warn!(
                        "Failed to index promoted anthropophagy vector for '{}': {e}",
                        solution.project_name
                    ),
                }
            } else {
                warn!(
                    "Skipping vector indexing for '{}': expected {} dims, got {}",
                    solution.project_name,
                    VECTOR_DIMENSION,
                    vec.len()
                );
            }
        }
    }

    let metadata_json = json!({
        "repo_url": solution.repo_url,
        "spdx_license": organ.spdx_license,
        "analyzed_version": solution.analyzed_version,
        "terminal_classification": solution.terminal_classification,
        "score_overall_fit": solution.score_overall_fit,
        "score_human_flow_value": solution.score_human_flow_value,
        "human_decision": solution.human_decision,
        "banned_patterns": clean_banned,
    })
    .to_string();

    store
        .ladybug()
        .insert_node(
            &pool,
            OntologicalNode {
                id: ladybug_node_id.clone(),
                node_type: "anthropophagy_solution".to_string(),
                canonical_name: solution.project_name.clone(),
                metadata_json,
                banned_patterns: clean_banned,
            },
            now_epoch_sec,
        )
        .await?;

    let edge_weight = sanitize_unit_score(solution.score_overall_fit, 0.1, 1.0);
    let existing_neighbors = store.ladybug().get_neighbors(&ladybug_node_id).await;

    let mut desired_crates = Vec::new();
    let mut desired_ids = HashSet::new();
    for target_crate in &solution.target_crates {
        let crate_name = enum_snake(target_crate, "souls_core");
        let crate_node_id = format!("crate_{crate_name}");
        if desired_ids.insert(crate_node_id.clone()) {
            desired_crates.push((crate_name, crate_node_id));
        }
    }

    for edge in &existing_neighbors {
        if edge.relationship == "relates_to" && !desired_ids.contains(&edge.target_id) {
            store
                .ladybug()
                .remove_edge_by_rel(&pool, &ladybug_node_id, &edge.target_id, "relates_to")
                .await?;
        }
    }

    let mut ladybug_edges_created = 0usize;
    for (crate_name, crate_node_id) in desired_crates {
        if !store.ladybug().has_node(&crate_node_id) {
            store
                .ladybug()
                .insert_node(
                    &pool,
                    OntologicalNode {
                        id: crate_node_id.clone(),
                        node_type: "souls_crate".to_string(),
                        canonical_name: crate_name,
                        metadata_json: "{}".to_string(),
                        banned_patterns: Vec::new(),
                    },
                    now_epoch_sec,
                )
                .await?;
        }

        store
            .ladybug()
            .insert_edge(
                &pool,
                OntologicalEdge {
                    source_id: ladybug_node_id.clone(),
                    target_id: crate_node_id,
                    relationship: "relates_to".to_string(),
                    weight: edge_weight,
                },
                now_epoch_sec,
            )
            .await?;
        ladybug_edges_created += 1;
    }

    Ok(AnthropophagyPromotionReport {
        project_name: solution.project_name.clone(),
        organ_id,
        epistemic_memory_id,
        ladybug_node_id,
        ladybug_edges_created,
        vector_indexed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evolve::{list_catnap_slices, record_catnap_slice};
    use crate::sqlite::{ensure_catnap_audit_columns, get_organ_vault_record};
    use souls_protocol::{
        CannibalizationAction, CatnapSliceRecordDto, HumanDecision, LicensePolicyStatus,
        TargetCrate, TerminalClassification, CATNAP_SLICE_ANTHROPOPHAGY_DRIFT,
    };
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use std::time::Duration;

    #[tokio::test]
    async fn catnap_ledger_migration_supports_anthropophagy_drift_check() {
        let uri = format!(
            "file:catnap_mig_anthro_{}_{}?mode=memory&cache=shared",
            std::process::id(),
            chrono_like_now()
        );
        let opts = SqliteConnectOptions::new()
            .filename(&uri)
            .busy_timeout(Duration::from_millis(2000));
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(opts)
            .await
            .unwrap();

        // Simulate a legacy pre-v0.9.5 ledger table lacking 'anthropophagy_drift_check'
        sqlx::query(
            r#"
            CREATE TABLE catnap_consolidation_ledger (
                slice_id TEXT PRIMARY KEY NOT NULL,
                slice_kind TEXT NOT NULL CHECK(slice_kind IN ('shadow_probe_ppc', 'ladybug_reconcile', 'obsidian_wiki_sync', 'langevin_micro_batch', 'diary_distillation', 'ralph_crystallize')),
                runmark_fingerprint TEXT NOT NULL,
                cursor_checkpoint TEXT NOT NULL,
                status TEXT NOT NULL CHECK(status IN ('completed', 'preempted', 'skipped', 'failed')),
                duration_ms REAL NOT NULL DEFAULT 0.0,
                cost_usd REAL NOT NULL DEFAULT 0.0,
                summary_pt TEXT NOT NULL,
                trigger_mode TEXT NOT NULL DEFAULT 'auto',
                actor TEXT NOT NULL DEFAULT 'catnap_scheduler',
                provenance_json TEXT NOT NULL DEFAULT '{}',
                created_at INTEGER NOT NULL
            ) STRICT;
            "#,
        )
        .execute(&pool)
        .await
        .unwrap();

        let legacy_slice = CatnapSliceRecordDto {
            slice_id: "slice_legacy_wiki".to_string(),
            slice_kind: "obsidian_wiki_sync".to_string(),
            runmark_fingerprint: "fp_1".to_string(),
            cursor_checkpoint: "cur_1".to_string(),
            status: "completed".to_string(),
            duration_ms: 12.0,
            cost_usd: 0.0,
            summary_pt: "Legacy Obsidian sync".to_string(),
            trigger_mode: "auto".to_string(),
            actor: "catnap_scheduler".to_string(),
            authorization_provenance: None,
            created_at: 1_700_000_000,
        };
        record_catnap_slice(&pool, &legacy_slice).await.unwrap();

        // Run migration twice to prove idempotency
        ensure_catnap_audit_columns(&pool).await.unwrap();
        ensure_catnap_audit_columns(&pool).await.unwrap();

        let drift_slice = CatnapSliceRecordDto {
            slice_id: "slice_anthro_drift_1".to_string(),
            slice_kind: CATNAP_SLICE_ANTHROPOPHAGY_DRIFT.to_string(),
            runmark_fingerprint: "fp_2".to_string(),
            cursor_checkpoint: "cur_2".to_string(),
            status: "completed".to_string(),
            duration_ms: 85.0,
            cost_usd: 0.0,
            summary_pt: "1 versão atualizada detectada via GitHub ETag ($0.00)".to_string(),
            trigger_mode: "auto".to_string(),
            actor: "catnap_scheduler".to_string(),
            authorization_provenance: None,
            created_at: 1_700_000_100,
        };
        record_catnap_slice(&pool, &drift_slice).await.unwrap();

        let slices = list_catnap_slices(&pool, 10).await.unwrap();
        assert_eq!(slices.len(), 2);
        assert!(slices.iter().any(|s| s.slice_kind == CATNAP_SLICE_ANTHROPOPHAGY_DRIFT));
        assert!(slices.iter().any(|s| s.slice_id == "slice_legacy_wiki"));
    }

    #[tokio::test]
    async fn promote_anthropophagy_to_memory_populates_organ_vault_fts5_and_ladybug() {
        let store = SoulsMemoryStore::new_in_memory().await.unwrap();
        let sol = AnthropophagySolutionDto {
            project_name: "acme/csr-slab".to_string(),
            repo_url: "https://github.com/acme/csr-slab".to_string(),
            analyzed_version: "v1.4.0".to_string(),
            spdx_license: "MIT".to_string(),
            license_policy_status: LicensePolicyStatus::Permissive,
            stack_base: vec!["Rust".to_string()],
            human_decision: HumanDecision::ApprovedForDeepAnalysis,
            executive_verdict: "Absorver índice CSR lock-free em souls_memory.".to_string(),
            gold_to_extract: "Compact CSR adjacency offsets".to_string(),
            deep_pattern: "Zero-copy Arena slice".to_string(),
            transplantable_core: "CsrSlabIndex".to_string(),
            logic_math_heuristic: "O(1) offset lookup via prefix sum".to_string(),
            existing_engine_overlap: "Estende grafo atual em souls_memory".to_string(),
            integration_exact_role: "Acelerador de arestas".to_string(),
            red_line_constraint: "NUNCA FAZER alocação no hot path".to_string(),
            where_ai_should_not_enter: "PROIBIDO mutar offsets via LLM".to_string(),
            must_components_architecture: vec!["CsrSlabIndex".to_string()],
            do_not_absorb: vec!["cli_wrapper_node".to_string()],
            terminal_classification: TerminalClassification::AbsorbPartially,
            cannibalization_action: CannibalizationAction::RustCrateModule,
            target_crates: vec![TargetCrate::SoulsMemory, TargetCrate::SoulsCore],
            score_overall_fit: 8.6,
            score_human_flow_value: 8,
            score_novelty_delta: 9,
            score_creep_risk: 2,
            score_intrinsic_risk: 1,
            ..Default::default()
        };

        let report = store
            .promote_anthropophagy_to_memory(&sol, true, None, 1_700_000_500)
            .await
            .unwrap();
        assert!(report.organ_id.starts_with("organ_anthro_acme_csr_slab_"));
        let expected_mem_id = report
            .epistemic_memory_id
            .clone()
            .expect("epistemic_memory_id present");
        assert!(expected_mem_id.starts_with("mem_anthro_acme_csr_slab_"));
        assert_eq!(report.ladybug_edges_created, 2);

        let organ = get_organ_vault_record(&store.pool(), &report.organ_id)
            .await
            .unwrap()
            .expect("organ_vault record present");
        assert_eq!(organ.symbol_name, "CsrSlabIndex");
        assert_eq!(organ.spdx_license, "MIT");
        assert_eq!(organ.cyclomatic_complexity, 2);

        let fts_hits = store.search_epistemic_fts5("CsrSlabIndex", 5).await.unwrap();
        assert_eq!(fts_hits.len(), 1);
        let mem = store
            .get_epistemic_memory(&expected_mem_id)
            .await
            .unwrap()
            .expect("epistemic record present");
        assert_eq!(mem.partition, EpistemicPartition::Stable);

        let neighbors = store.ladybug().get_neighbors(&report.ladybug_node_id).await;
        assert_eq!(neighbors.len(), 2);
        assert!(neighbors.iter().all(|e| e.relationship == "relates_to"));

        // Re-promoting an updated version with duplicate and shrunk target_crates prunes stale edges
        let mut sol_v2 = sol.clone();
        sol_v2.analyzed_version = "v1.5.0".to_string();
        sol_v2.target_crates = vec![TargetCrate::SoulsMemory, TargetCrate::SoulsMemory];
        let report_v2 = store
            .promote_anthropophagy_to_memory(&sol_v2, true, None, 1_700_000_900)
            .await
            .unwrap();
        assert_eq!(report_v2.ladybug_edges_created, 1);
        let neighbors_v2 = store.ladybug().get_neighbors(&report.ladybug_node_id).await;
        assert_eq!(neighbors_v2.len(), 1);
        assert_eq!(neighbors_v2[0].target_id, "crate_souls_memory");
    }

    #[tokio::test]
    async fn alfandega_slug_collision_copyleft_firewall_nan_and_residue_exemptions() {
        use crate::evolve::is_residue_ladybug_node;

        // 1. Slug hash prevents collision across punctuation variants
        let slug_a = deterministic_slug("foo/bar-baz");
        let slug_b = deterministic_slug("foo/bar_baz");
        let slug_c = deterministic_slug("foo-bar/baz");
        assert_ne!(slug_a, slug_b);
        assert_ne!(slug_a, slug_c);
        assert_ne!(slug_b, slug_c);

        // 2. CopyleftViral firewall rejects code-organ promotion, allows clean-room concept
        let store = SoulsMemoryStore::new_in_memory().await.unwrap();
        let mut gpl_code = AnthropophagySolutionDto {
            project_name: "acme/gpl-core".to_string(),
            spdx_license: "GPL-3.0".to_string(),
            license_policy_status: LicensePolicyStatus::CopyleftViral,
            terminal_classification: TerminalClassification::AbsorbPartially,
            cannibalization_action: CannibalizationAction::RustCrateModule,
            ..Default::default()
        };
        let blocked = store
            .promote_anthropophagy_to_memory(&gpl_code, true, None, 1_700_001_000)
            .await;
        assert!(matches!(blocked, Err(MemoryError::OntologyViolation { .. })));

        gpl_code.terminal_classification = TerminalClassification::AbsorbConcept;
        gpl_code.cannibalization_action = CannibalizationAction::Concept;
        gpl_code.score_overall_fit = f64::NAN; // Also verifies NaN salience sanitization
        let clean_report = store
            .promote_anthropophagy_to_memory(&gpl_code, true, None, 1_700_001_100)
            .await
            .unwrap();
        let organ = get_organ_vault_record(&store.pool(), &clean_report.organ_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(organ.ast_kind, "concept_clean_room");
        assert!(organ
            .pure_implementation
            .starts_with("[CLEAN-ROOM CONCEPT ONLY"));
        let mem = store
            .get_epistemic_memory(clean_report.epistemic_memory_id.as_deref().unwrap())
            .await
            .unwrap()
            .unwrap();
        assert!((mem.salience - 0.5).abs() < 1e-6);

        // 3. upsert_epistemic_memory updates partition from Evolving to Stable on conflict
        let mut evolving_mem = mem.clone();
        evolving_mem.id = "mem_partition_upgrade".to_string();
        evolving_mem.partition = EpistemicPartition::Evolving;
        store.upsert_epistemic_memory(&evolving_mem).await.unwrap();
        evolving_mem.partition = EpistemicPartition::Stable;
        evolving_mem.last_accessed_at = 1_700_002_000;
        store.upsert_epistemic_memory(&evolving_mem).await.unwrap();
        let upgraded = store
            .get_epistemic_memory("mem_partition_upgrade")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(upgraded.partition, EpistemicPartition::Stable);

        // 4. Catnap residue exemption protects anthropophagy_solution and souls_crate
        let long_repo = format!("TestOrg/{}", "a".repeat(90));
        assert!(!is_residue_ladybug_node("anthropophagy_solution", &long_repo));
        assert!(!is_residue_ladybug_node("souls_crate", "souls_memory"));
        assert!(is_residue_ladybug_node("epistemic_memory", &long_repo));
    }

    #[tokio::test]
    async fn test_license_firewall_blocks_all_code_actions_and_restrictive() {
        let store = SoulsMemoryStore::new_in_memory().await.unwrap();

        // All 9 code/implementation actions must be blocked under CopyleftViral
        for action in [
            CannibalizationAction::RustCrateModule,
            CannibalizationAction::McpTool,
            CannibalizationAction::ProceduralSkill,
            CannibalizationAction::DashboardSpaSurface,
            CannibalizationAction::MemoryDdlGraphSchema,
            CannibalizationAction::EvolutiveHarnessFiber,
            CannibalizationAction::LifeAutomationWorkflow,
            CannibalizationAction::DataModelSchema,
            CannibalizationAction::SandboxMechanism,
        ] {
            let sol = AnthropophagySolutionDto {
                project_name: "acme/gpl-action-check".to_string(),
                spdx_license: "GPL-3.0-only".to_string(),
                license_policy_status: LicensePolicyStatus::CopyleftViral,
                terminal_classification: TerminalClassification::AbsorbConcept,
                cannibalization_action: action,
                ..Default::default()
            };
            let res = store
                .promote_anthropophagy_to_memory(&sol, false, None, 1_700_003_000)
                .await;
            assert!(
                matches!(res, Err(MemoryError::OntologyViolation { .. })),
                "Expected OntologyViolation for CopyleftViral + {action:?}"
            );
        }

        // Restrictive license (BUSL-1.1) blocked for code actions and code classifications
        let busl_action = AnthropophagySolutionDto {
            project_name: "acme/busl-action".to_string(),
            spdx_license: "BUSL-1.1".to_string(),
            license_policy_status: LicensePolicyStatus::Restrictive,
            terminal_classification: TerminalClassification::AbsorbConcept,
            cannibalization_action: CannibalizationAction::RustCrateModule,
            ..Default::default()
        };
        assert!(matches!(
            store
                .promote_anthropophagy_to_memory(&busl_action, false, None, 1_700_003_100)
                .await,
            Err(MemoryError::OntologyViolation { .. })
        ));

        let busl_class = AnthropophagySolutionDto {
            project_name: "acme/busl-class".to_string(),
            spdx_license: "BUSL-1.1".to_string(),
            license_policy_status: LicensePolicyStatus::Restrictive,
            terminal_classification: TerminalClassification::AbsorbPartially,
            cannibalization_action: CannibalizationAction::Concept,
            ..Default::default()
        };
        assert!(matches!(
            store
                .promote_anthropophagy_to_memory(&busl_class, false, None, 1_700_003_200)
                .await,
            Err(MemoryError::OntologyViolation { .. })
        ));

        // Clean-room Concept + AbsorbConcept under Restrictive succeeds as concept_clean_room
        let busl_concept = AnthropophagySolutionDto {
            project_name: "acme/busl-concept".to_string(),
            spdx_license: "BUSL-1.1".to_string(),
            license_policy_status: LicensePolicyStatus::Restrictive,
            terminal_classification: TerminalClassification::AbsorbConcept,
            cannibalization_action: CannibalizationAction::Concept,
            ..Default::default()
        };
        let report = store
            .promote_anthropophagy_to_memory(&busl_concept, false, None, 1_700_003_300)
            .await
            .unwrap();
        let organ = get_organ_vault_record(&store.pool(), &report.organ_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(organ.ast_kind, "concept_clean_room");
        assert!(organ
            .pure_implementation
            .starts_with("[CLEAN-ROOM CONCEPT ONLY — RESTRICTIVE LICENSE FIREWALL]"));
    }

    #[tokio::test]
    async fn test_license_firewall_fails_closed_for_unknown_license() {
        let store = SoulsMemoryStore::new_in_memory().await.unwrap();

        let unknown_code_action = AnthropophagySolutionDto {
            project_name: "acme/unlicensed-action".to_string(),
            spdx_license: "UNKNOWN".to_string(),
            license_policy_status: LicensePolicyStatus::Unknown,
            terminal_classification: TerminalClassification::AbsorbConcept,
            cannibalization_action: CannibalizationAction::RustCrateModule,
            ..Default::default()
        };
        assert!(matches!(
            store
                .promote_anthropophagy_to_memory(&unknown_code_action, false, None, 1_700_004_000)
                .await,
            Err(MemoryError::OntologyViolation { .. })
        ));

        let unknown_code_class = AnthropophagySolutionDto {
            project_name: "acme/unlicensed-class".to_string(),
            spdx_license: "NOASSERTION".to_string(),
            license_policy_status: LicensePolicyStatus::Unknown,
            terminal_classification: TerminalClassification::AbsorbPartially,
            cannibalization_action: CannibalizationAction::Concept,
            ..Default::default()
        };
        assert!(matches!(
            store
                .promote_anthropophagy_to_memory(&unknown_code_class, false, None, 1_700_004_100)
                .await,
            Err(MemoryError::OntologyViolation { .. })
        ));

        let unknown_concept = AnthropophagySolutionDto {
            project_name: "acme/unlicensed-concept".to_string(),
            spdx_license: "NOASSERTION".to_string(),
            license_policy_status: LicensePolicyStatus::Unknown,
            terminal_classification: TerminalClassification::AbsorbConcept,
            cannibalization_action: CannibalizationAction::Concept,
            ..Default::default()
        };
        let report = store
            .promote_anthropophagy_to_memory(&unknown_concept, false, None, 1_700_004_200)
            .await
            .unwrap();
        let organ = get_organ_vault_record(&store.pool(), &report.organ_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(organ.ast_kind, "concept_clean_room");
        assert!(organ
            .pure_implementation
            .starts_with("[CLEAN-ROOM CONCEPT ONLY — UNKNOWN LICENSE FIREWALL]"));
    }

    fn chrono_like_now() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(1)
    }
}
