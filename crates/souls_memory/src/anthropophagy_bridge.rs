//! Bridge promoting curated Souls Anthropophagy verdicts into Hipocampo L3
//! (`organ_vault`, `epistemic_memories` STABLE + FTS5 + optional LanceDB vector, and LadybugDB).

use serde::{Deserialize, Serialize};
use serde_json::json;
use souls_protocol::{AnthropophagySolutionDto, EpistemicMemoryRecord, EpistemicPartition};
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
    let raw: String = project_name
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let trimmed = raw.trim_matches('_');
    if trimmed.is_empty() {
        "unknown_repo".to_string()
    } else {
        trimmed.to_string()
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
    let ast_kind = enum_snake(&solution.cannibalization_action, "concept");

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

    let do_not_absorb = if solution.do_not_absorb.is_empty() {
        "- N/A".to_string()
    } else {
        solution
            .do_not_absorb
            .iter()
            .map(|item| format!("- {item}"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let pure_implementation = format!(
        "# {project}\n\n\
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
            salience: ((solution.score_overall_fit / 10.0).clamp(0.5, 1.0)) as f32,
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
                    .insert_vector(&memory_id, &solution.project_name, &content, "STABLE", vec)
                    .await
                {
                    Ok(()) => vector_indexed = true,
                    Err(e) => warn!(
                        "Failed to index promoted anthropophagy vector for '{}': {e}",
                        solution.project_name
                    ),
                }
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
        "banned_patterns": solution.do_not_absorb,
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
                banned_patterns: solution.do_not_absorb.clone(),
            },
            now_epoch_sec,
        )
        .await?;

    let edge_weight = ((solution.score_overall_fit / 10.0).clamp(0.1, 1.0)) as f32;
    let existing_neighbors = store.ladybug().get_neighbors(&ladybug_node_id).await;
    let mut ladybug_edges_created = 0usize;

    for target_crate in &solution.target_crates {
        let crate_name = enum_snake(target_crate, "souls_core");
        let crate_node_id = format!("crate_{crate_name}");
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

        if existing_neighbors
            .iter()
            .any(|e| e.target_id == crate_node_id && e.relationship == "relates_to")
        {
            store
                .ladybug()
                .remove_edge_by_rel(&pool, &ladybug_node_id, &crate_node_id, "relates_to")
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
        CannibalizationAction, CatnapSliceRecordDto, HumanDecision, TargetCrate,
        TerminalClassification, CATNAP_SLICE_ANTHROPOPHAGY_DRIFT,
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
        assert_eq!(report.organ_id, "organ_anthro_acme_csr_slab");
        assert_eq!(
            report.epistemic_memory_id.as_deref(),
            Some("mem_anthro_acme_csr_slab")
        );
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
            .get_epistemic_memory("mem_anthro_acme_csr_slab")
            .await
            .unwrap()
            .expect("epistemic record present");
        assert_eq!(mem.partition, EpistemicPartition::Stable);

        let neighbors = store.ladybug().get_neighbors(&report.ladybug_node_id).await;
        assert_eq!(neighbors.len(), 2);
        assert!(neighbors.iter().all(|e| e.relationship == "relates_to"));

        // Re-promoting an updated version remains idempotent without duplicating RAM/SQLite edges
        let mut sol_v2 = sol.clone();
        sol_v2.analyzed_version = "v1.5.0".to_string();
        let report_v2 = store
            .promote_anthropophagy_to_memory(&sol_v2, true, None, 1_700_000_900)
            .await
            .unwrap();
        assert_eq!(report_v2.ladybug_edges_created, 2);
        let neighbors_v2 = store.ladybug().get_neighbors(&report.ladybug_node_id).await;
        assert_eq!(neighbors_v2.len(), 2);
    }

    fn chrono_like_now() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(1)
    }
}
