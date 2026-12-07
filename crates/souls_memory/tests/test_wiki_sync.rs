use std::sync::atomic::AtomicBool;

use souls_memory::{
    search_epistemic_fts5, sync_obsidian_wiki_to_l3, upsert_epistemic_memory,
    EpistemicMemoryRecord, EpistemicPartition, SoulsMemoryStore, WikiSyncOptions,
};

fn write_lf(path: &std::path::Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content.replace("\r\n", "\n")).unwrap();
}

#[tokio::test]
async fn test_obsidian_wiki_to_l3_ingestion_idempotency_edges_exclusions_and_preemption() {
    let store = SoulsMemoryStore::new_in_memory().await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let vault = tmp.path();

    // Curated notes inside the 4 canonical subdirs
    write_lf(
        &vault.join("wiki/entities/souls_engine.md"),
        "---\ntype: entity\ntags: [rust, hipocampo]\ntemporal_status: active\n---\n\n# Souls Engine\n\nImplementa [[obsidian_sync_spec]] e depende de [[raw/never_touch_this]].\n",
    );
    write_lf(
        &vault.join("wiki/concepts/obsidian_sync_spec.md"),
        "---\ntype: concept\ntags: [wiki, l3]\n---\n\n# Obsidian Sync Spec\n\nRelacionado a [[souls_engine|Motor Souls]].\n",
    );
    write_lf(
        &vault.join("wiki/summaries/resumo_fase2.md"),
        "---\ntype: summary\ntags: [fase2]\nprivacy: LOCAL_ONLY\n---\n\n# Resumo Fase 2\n\nResumo deterministico do [[souls_engine]].\n",
    );
    write_lf(
        &vault.join("wiki/queries/q_rastrear.md"),
        "---\ntype: query\ntags: [auditoria]\n---\n\n# Query Rastrear\n\nConsulta sobre [[obsidian_sync_spec]].\n",
    );

    // Excluded files: infra indexes, .pre_* backups, audit/, archive/, raw/, Residue test names
    write_lf(&vault.join("wiki/entities/entities.md"), "# Index\nShould be skipped\n");
    write_lf(
        &vault.join("wiki/queries/q_rastrear.md.pre_quitacao_20261128.md"),
        "# Backup\nShould be skipped\n",
    );
    write_lf(&vault.join("wiki/audit/audit_report.md"), "# Audit\nExcluded subdir\n");
    write_lf(&vault.join("wiki/archive/old_note.md"), "# Archive\nExcluded subdir\n");
    write_lf(&vault.join("raw/secret_source.md"), "# Raw\nNever scanned\n");
    write_lf(&vault.join("wiki/entities/TestFakeNode.md"), "# TestResidue\nShould be skipped\n");

    // Pre-seed a STABLE memory with the exact wiki_mem id to verify STABLE immunity
    let stable_mem = EpistemicMemoryRecord {
        id: "wiki_mem:queries:q_rastrear".to_string(),
        session_id: "user".to_string(),
        category: "pinned".to_string(),
        content: "Immortal STABLE user rule".to_string(),
        partition: EpistemicPartition::Stable,
        salience: 1.0,
        access_count: 5,
        source_ref: Some("manual".to_string()),
        created_at: 1000,
        last_accessed_at: 1000,
        updated_at: 1000,
    };
    upsert_epistemic_memory(&store.pool(), &stable_mem)
        .await
        .unwrap();

    // Preemption guard: pre-triggered flag aborts before ingesting anything
    let preempted_flag = AtomicBool::new(true);
    let r_pre = sync_obsidian_wiki_to_l3(
        &store,
        vault,
        WikiSyncOptions::default(),
        Some(&preempted_flag),
    )
    .await
    .unwrap();
    assert!(r_pre.preempted);
    assert_eq!(r_pre.notes_ingested, 0);

    // Real first pass
    let active_flag = AtomicBool::new(false);
    let r1 = sync_obsidian_wiki_to_l3(
        &store,
        vault,
        WikiSyncOptions::default(),
        Some(&active_flag),
    )
    .await
    .unwrap();
    assert!(r1.wiki_dir_found);
    assert!(!r1.preempted);
    assert_eq!(r1.notes_ingested, 4);
    assert_eq!(r1.notes_unchanged, 0);
    assert_eq!(r1.memories_upserted, 3); // q_rastrear stayed STABLE and untouched!
    assert!(r1.edges_upserted >= 3);

    // Check STABLE memory remained intact & uncorrupted
    let pool = store.pool();
    let stable_after = souls_memory::get_epistemic_memory(&pool, "wiki_mem:queries:q_rastrear")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stable_after.content, "Immortal STABLE user rule");

    // Check FTS5 search finds newly ingested curated note
    let hits = search_epistemic_fts5(&pool, "Obsidian", 5).await.unwrap();
    assert!(
        hits.iter().any(|h| h.0 == "wiki_mem:concepts:obsidian_sync_spec"),
        "FTS5 should return ingested wiki note"
    );

    // Check LadybugDB node privacy_tier + exclusion of raw/audit/archive/TestFakeNode
    assert!(store
        .ladybug()
        .get_neighbors("wiki:entities:souls_engine")
        .await
        .iter()
        .any(|e| e.target_id == "wiki:concepts:obsidian_sync_spec" && e.relationship == "implements"));
    let summary_row: String = sqlx::query_scalar(
        "SELECT metadata_json FROM ladybug_nodes WHERE id = 'wiki:summaries:resumo_fase2'",
    )
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert!(summary_row.contains("\"privacy_tier\":\"LOCAL_ONLY\""));
    let excluded_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ladybug_nodes WHERE canonical_name IN ('audit_report', 'old_note', 'secret_source', 'TestFakeNode', 'entities')",
    )
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert_eq!(excluded_count, 0);

    // Second pass must be 100% incremental no-op
    let r2 = sync_obsidian_wiki_to_l3(&store, vault, WikiSyncOptions::default(), None)
        .await
        .unwrap();
    assert_eq!(r2.notes_ingested, 0);
    assert_eq!(r2.notes_unchanged, 4);
    assert_eq!(r2.memories_upserted, 0);
    assert_eq!(r2.edges_upserted, 0);

    // Edit 1 note -> only 1 note re-ingested
    write_lf(
        &vault.join("wiki/concepts/obsidian_sync_spec.md"),
        "---\ntype: concept\ntags: [wiki, l3, v2]\n---\n\n# Obsidian Sync Spec v2\n\nConteudo atualizado para [[souls_engine]].\n",
    );
    let r3 = sync_obsidian_wiki_to_l3(&store, vault, WikiSyncOptions::default(), None)
        .await
        .unwrap();
    assert_eq!(r3.notes_ingested, 1);
    assert_eq!(r3.notes_unchanged, 3);
    assert_eq!(r3.memories_upserted, 1);
    assert_eq!(r3.edges_upserted, 0);
}

#[tokio::test]
async fn test_wiki_sync_prunes_deleted_evolving_notes_and_preserves_stable() {
    let store = SoulsMemoryStore::new_in_memory().await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let vault = tmp.path();

    write_lf(
        &vault.join("wiki/entities/alpha.md"),
        "---\ntype: entity\ntags: [prune]\n---\n\n# Alpha\n\nRelacionado a [[beta]].\n",
    );
    write_lf(
        &vault.join("wiki/entities/beta.md"),
        "---\ntype: entity\ntags: [stable]\n---\n\n# Beta\n\nNota que sera promovida para STABLE.\n",
    );
    write_lf(
        &vault.join("wiki/entities/gamma.md"),
        "---\ntype: entity\ntags: [keep]\n---\n\n# Gamma\n\nNota mantida no cofre.\n",
    );

    let r1 = sync_obsidian_wiki_to_l3(
        &store,
        vault,
        WikiSyncOptions {
            force_full: false,
            max_notes: 100,
        },
        None,
    )
    .await
    .unwrap();
    assert_eq!(r1.notes_ingested, 3);
    assert_eq!(r1.notes_pruned, 0);

    let pool = store.pool();
    sqlx::query("UPDATE epistemic_memories SET partition = 'STABLE' WHERE id = 'wiki_mem:entities:beta'")
        .execute(&*pool)
        .await
        .unwrap();

    // Remove alpha and beta from curated wiki/, while adding delta & epsilon to test max_notes truncation guard
    std::fs::remove_file(vault.join("wiki/entities/alpha.md")).unwrap();
    std::fs::remove_file(vault.join("wiki/entities/beta.md")).unwrap();
    write_lf(
        &vault.join("wiki/entities/delta.md"),
        "---\ntype: entity\n---\n\n# Delta\n\nNova nota 1.\n",
    );
    write_lf(
        &vault.join("wiki/entities/epsilon.md"),
        "---\ntype: entity\n---\n\n# Epsilon\n\nNova nota 2.\n",
    );

    // Partial sync (max_notes = 1 truncates new ingestions) must suppress pruning
    let r_trunc = sync_obsidian_wiki_to_l3(
        &store,
        vault,
        WikiSyncOptions {
            force_full: false,
            max_notes: 1,
        },
        None,
    )
    .await
    .unwrap();
    assert_eq!(r_trunc.notes_ingested, 1);
    assert_eq!(r_trunc.notes_pruned, 0);

    // Full pass finishes remaining note AND prunes deleted EVOLVING alpha while preserving STABLE beta
    let r_full = sync_obsidian_wiki_to_l3(
        &store,
        vault,
        WikiSyncOptions {
            force_full: false,
            max_notes: 100,
        },
        None,
    )
    .await
    .unwrap();
    assert_eq!(r_full.notes_ingested, 1);
    assert_eq!(r_full.notes_pruned, 1);

    // Verify alpha node and memory removed
    let alpha_node: Option<String> =
        sqlx::query_scalar("SELECT id FROM ladybug_nodes WHERE id = 'wiki:entities:alpha'")
            .fetch_optional(&*pool)
            .await
            .unwrap();
    assert!(alpha_node.is_none(), "Deleted EVOLVING wiki node must be pruned");
    assert!(
        souls_memory::get_epistemic_memory(&pool, "wiki_mem:entities:alpha")
            .await
            .unwrap()
            .is_none(),
        "Deleted EVOLVING wiki memory must be pruned"
    );

    // Verify STABLE beta node and memory preserved
    let beta_node: Option<String> =
        sqlx::query_scalar("SELECT id FROM ladybug_nodes WHERE id = 'wiki:entities:beta'")
            .fetch_optional(&*pool)
            .await
            .unwrap();
    assert_eq!(beta_node.as_deref(), Some("wiki:entities:beta"));
    let beta_mem = souls_memory::get_epistemic_memory(&pool, "wiki_mem:entities:beta")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(beta_mem.partition, EpistemicPartition::Stable);
}

#[tokio::test]
async fn test_wiki_sync_a9_provenance_source_hint_staging_guard_and_generic_privacy() {
    let store = SoulsMemoryStore::new_in_memory().await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let vault = tmp.path();

    // raw/ and staging/inbox/ must remain immutable data sources, never scanned as graph nodes
    write_lf(&vault.join("raw/extrato.md"), "# Raw Statement\nData only\n");
    write_lf(&vault.join("staging/inbox/nota_bruta.md"), "# Staging Note\nUnreviewed\n");
    write_lf(
        &vault.join("wiki/concepts/planejamento_pessoal.md"),
        "---\ntype: concept\nsource_hint: \"staging/inbox/nota_bruta.md\"\n---\n\n# Planejamento Pessoal\n\nBaseado em [[raw/extrato]] e [[staging/inbox/nota_bruta]].\n",
    );
    write_lf(
        &vault.join("wiki/entities/finance_budget.md"),
        "---\ntype: entity\n---\n\n# Finance Budget\n\nControle mensal de despesas.\n",
    );

    let report = sync_obsidian_wiki_to_l3(&store, vault, WikiSyncOptions::default(), None)
        .await
        .unwrap();
    assert_eq!(report.notes_ingested, 2);

    let pool = store.pool();
    let plan_meta: String = sqlx::query_scalar(
        "SELECT metadata_json FROM ladybug_nodes WHERE id = 'wiki:concepts:planejamento_pessoal'",
    )
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert!(plan_meta.contains("\"source_hint\":\"staging/inbox/nota_bruta.md\""));
    assert!(plan_meta.contains("\"data_only_provenance\":true"));

    let fin_meta: String = sqlx::query_scalar(
        "SELECT metadata_json FROM ladybug_nodes WHERE id = 'wiki:entities:finance_budget'",
    )
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert!(fin_meta.contains("\"privacy_tier\":\"LOCAL_ONLY\""));

    let raw_or_staging_nodes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ladybug_nodes WHERE canonical_name IN ('extrato', 'nota_bruta')",
    )
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert_eq!(raw_or_staging_nodes, 0);
}

#[tokio::test]
async fn test_llm_wiki_syntheses_daily_human_lock_sources_and_schema_isolation() {
    let store = SoulsMemoryStore::new_in_memory().await.unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let vault = tmp.path();

    // Infrastructure/schema/obsidian files must NEVER enter L3 graph
    write_lf(&vault.join("SCHEMA.md"), "# Schema\nRoot constitution\n");
    write_lf(&vault.join("index.md"), "# Index\nRoot map\n");
    write_lf(&vault.join("_schema/templates/tpl-synthesis.md"), "# Template\n");
    write_lf(&vault.join(".obsidian/app.md"), "# Obsidian Config\n");
    write_lf(&vault.join("raw/articles/doc.md"), "# Raw Article\nSource\n");

    // Curated LLM Wiki notes under syntheses/ and daily/
    write_lf(
        &vault.join("wiki/syntheses/orcamento_anual.md"),
        "---\nid: \"orcamento-anual\"\ntype: synthesis\nstatus: evergreen\ncurated_by: human\naliases:\n  - Planejamento Financeiro\nsources:\n  - \"raw/articles/doc.md\"\ntags:\n  - financas\n  - metas\n---\n\n# Orcamento Anual\n\n<!-- human-lock -->\nRevisado manualmente com foco em reserva.\n",
    );
    write_lf(
        &vault.join("wiki/daily/2026-12-06.md"),
        "---\ntype: daily\nstatus: growing\ncurated_by: hermes\n---\n\n# Registro 2026-12-06\n\nConectado a [[wiki/syntheses/orcamento_anual]].\n",
    );

    let report = sync_obsidian_wiki_to_l3(&store, vault, WikiSyncOptions::default(), None)
        .await
        .unwrap();
    assert_eq!(report.notes_ingested, 2);
    assert!(report.edges_upserted >= 1);

    let pool = store.pool();
    let syn_meta: String = sqlx::query_scalar(
        "SELECT metadata_json FROM ladybug_nodes WHERE id = 'wiki:syntheses:orcamento_anual'",
    )
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert!(syn_meta.contains("\"temporal_status\":\"evergreen\""));
    assert!(syn_meta.contains("\"curated_by\":\"human\""));
    assert!(syn_meta.contains("\"human_locked\":true"));
    assert!(syn_meta.contains("\"data_only_provenance\":true"));
    assert!(syn_meta.contains("Planejamento Financeiro"));
    assert!(syn_meta.contains("raw/articles/doc.md"));

    let daily_type: String = sqlx::query_scalar(
        "SELECT node_type FROM ladybug_nodes WHERE id = 'wiki:daily:2026-12-06'",
    )
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert_eq!(daily_type, "wiki_daily");

    let infra_nodes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ladybug_nodes WHERE canonical_name IN ('SCHEMA', 'index', 'tpl-synthesis', 'app', 'doc')",
    )
    .fetch_one(&*pool)
    .await
    .unwrap();
    assert_eq!(infra_nodes, 0);
}
