use std::path::PathBuf;

use souls_anthropophagy::{
    evaluate_blob_quality, AnthropophagyConfigStore, AnthropophagyError, AnthropophagyStore,
    CANONICAL_BLOB_TYPES,
};
use souls_protocol::{
    compute_derived_scores, AnthropophagyQueryFilterDto, AnthropophagyRunRecordDto,
    AnthropophagySolutionDto, AnthropophagyStage, AnthropophagyViewPreset, BatchHumanDecisionDto,
    Block3JustificationDto, CategoryMacro, EmbargoStatus, EssenceArtifactDto, HumanDecision,
    HumanDecisionUpdateDto, HumanPriority, LandingVector, LicensePolicyStatus, PipelineStatus,
    PromptOverridesDto, RepoKind, RunTargetStage, ScoringWeightsDto, StagePreset,
    StrategicFocusConfigDto, SwarmDebateDto, TargetCrate, TerminalClassification,
};
use tempfile::tempdir;

fn make_sample_solution(project_name: &str, version: &str) -> AnthropophagySolutionDto {
    let mut s = AnthropophagySolutionDto {
        project_name: project_name.to_string(),
        repo_url: format!("https://github.com/{project_name}"),
        batch_id: "batch_core_01".to_string(),
        user_tags: vec!["#memory".to_string(), "#rust".to_string()],
        intake_context_note: Some("Compare against LadybugDB".to_string()),
        analyzed_version: version.to_string(),
        latest_online_version: Some(version.to_string()),
        stars_count: 1_250,
        spdx_license: "MIT".to_string(),
        license_policy_status: LicensePolicyStatus::Permissive,
        stack_base: vec!["Rust".to_string()],
        repo_kind: RepoKind::CodeRepo,
        pipeline_status: PipelineStatus::ReadyForHitlDecision,
        last_completed_stage: Some(AnthropophagyStage::Synthesis),
        engine_signature: "souls_anthropophagy_v0.9.5".to_string(),
        sgr_checkpoint_block: 5,
        analyzed_at: Some(1_700_000_000),
        declared_description: "Deterministic hybrid graph and vector index in Rust".to_string(),
        original_proposal_summary: "Fast local-first epistemic graph indexer".to_string(),
        gold_to_extract: "Lock-free adjacency list with WAL checkpointing".to_string(),
        deep_pattern: "Zero-copy mmap read path".to_string(),
        transplantable_core: "Adjacency slab allocator".to_string(),
        logic_math_heuristic: "O(1) edge lookup via CSR offsets".to_string(),
        executive_verdict: "Absorb core CSR slab logic into souls_memory".to_string(),
        existing_engine_overlap: "Partial overlap with LadybugDB".to_string(),
        terminal_classification: TerminalClassification::AbsorbPartially,
        category_macro: CategoryMacro::MemoryKnowledge,
        landing_vectors: vec![LandingVector::RustCrate, LandingVector::MemoryDdlGraph],
        target_crates: vec![TargetCrate::SoulsMemory],
        score_human_flow_value: 8,
        score_novelty_delta: 7,
        score_philosophical_fit: 9,
        score_bare_metal_fit: 9,
        score_architectural_extractability: 8,
        score_operability: 8,
        score_runtime_sovereignty: 9,
        score_model_logic_value: 9,
        score_ethics_safety: 9,
        score_creep_risk: 2,
        score_intrinsic_risk: 2,
        valid_from: 1_700_000_000,
        ..Default::default()
    };
    let derived = compute_derived_scores(&s.base_scores(), &ScoringWeightsDto::default());
    s.apply_derived_scores(&derived);
    s
}

#[tokio::test]
async fn store_initializes_strict_schema_and_checkpoints_wal() {
    let dir = tempdir().unwrap();
    let db_path: PathBuf = dir.path().join("souls_anthropophagy.db");
    let store = AnthropophagyStore::open(&db_path).await.unwrap();
    store.checkpoint_wal_truncate().await.unwrap();
    assert!(db_path.exists());
}

#[tokio::test]
async fn intake_dedup_and_hitl_decisions_preserve_human_fields() {
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();

    let inserted = store
        .upsert_repo_intake(
            "acme/alpha",
            "https://github.com/acme/alpha",
            "batch_1",
            &["#finops".to_string()],
            Some("Check token cache math"),
        )
        .await
        .unwrap();
    assert!(inserted);

    let inserted_again = store
        .upsert_repo_intake(
            "acme/alpha",
            "https://github.com/acme/alpha",
            "batch_1",
            &[],
            None,
        )
        .await
        .unwrap();
    assert!(!inserted_again);

    // Synthesize initial solution first so Gate 2 transition (`ApprovedForDeepAnalysis`) is valid
    let sol_v1 = make_sample_solution("acme/alpha", "v1.1.0");
    store.upsert_solution(&sol_v1).await.unwrap();

    let next = store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/alpha".to_string(),
            decision: HumanDecision::ApprovedForDeepAnalysis,
            priority: Some(HumanPriority::P0Critical),
            notes: Some("Bring CSR engine to souls_memory".to_string()),
            user_tags: None,
        })
        .await
        .unwrap();
    assert_eq!(next, PipelineStatus::ApprovedForDeepAnalysis);

    // Re-upserting solution must NOT overwrite Gate 2 human_decision / human_notes / human_priority
    let sol = make_sample_solution("acme/alpha", "v1.2.0");
    store.upsert_solution(&sol).await.unwrap();

    let dossier = store
        .get_dossier("acme/alpha", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(
        dossier.solution.human_decision,
        HumanDecision::ApprovedForDeepAnalysis
    );
    assert_eq!(dossier.solution.human_priority, HumanPriority::P0Critical);
    assert_eq!(
        dossier.solution.human_notes.as_deref(),
        Some("Bring CSR engine to souls_memory")
    );
    assert_eq!(dossier.solution.embargo_status, EmbargoStatus::Free);

    // Batch HITL decision
    store
        .upsert_repo_intake(
            "acme/beta",
            "https://github.com/acme/beta",
            "batch_1",
            &[],
            None,
        )
        .await
        .unwrap();
    let batch_count = store
        .batch_set_human_decision(&BatchHumanDecisionDto {
            project_names: vec!["acme/beta".to_string(), "missing/repo".to_string()],
            decision: HumanDecision::Watchlist,
            priority: Some(HumanPriority::P2Medium),
            notes: Some("Monitor v2 release".to_string()),
        })
        .await
        .unwrap();
    assert_eq!(batch_count, 1);
}

#[tokio::test]
async fn solution_fts5_search_view_presets_and_reanalysis_history() {
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();

    store
        .upsert_repo_intake(
            "acme/graph-slab",
            "https://github.com/acme/graph-slab",
            "batch_core_01",
            &["#memory".to_string()],
            None,
        )
        .await
        .unwrap();

    let v1 = make_sample_solution("acme/graph-slab", "v1.0.0");
    store.upsert_solution(&v1).await.unwrap();

    // FTS5 search
    let fts_page = store
        .query_solutions(&AnthropophagyQueryFilterDto {
            search_query: Some("adjacency".to_string()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(fts_page.total_count, 1);
    assert_eq!(fts_page.items[0].project_name, "acme/graph-slab");

    // ActionMatrix view preset
    let action_page = store
        .query_solutions(&AnthropophagyQueryFilterDto {
            view: AnthropophagyViewPreset::ActionMatrix,
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(action_page.total_count, 1);

    // Re-analysis creates history snapshot automatically
    let mut v2 = make_sample_solution("acme/graph-slab", "v2.0.0");
    v2.score_novelty_delta = 10;
    let derived_v2 = compute_derived_scores(&v2.base_scores(), &ScoringWeightsDto::default());
    v2.apply_derived_scores(&derived_v2);
    store.upsert_solution(&v2).await.unwrap();

    let history = store.list_history("acme/graph-slab").await.unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].analyzed_version, "v1.0.0");

    // Recalculate all derived scores with custom weights
    let custom_weights = ScoringWeightsDto {
        human_flow_value: 0.40,
        model_logic_value: 0.20,
        novelty_delta: 0.15,
        architectural_extractability: 0.05,
        bare_metal_fit: 0.05,
        runtime_sovereignty: 0.05,
        operability: 0.05,
        philosophical_fit: 0.05,
        creep_risk_penalty: 0.10,
        intrinsic_risk_penalty: 0.10,
    };
    let updated_rows = store
        .recalculate_all_derived_scores(&custom_weights)
        .await
        .unwrap();
    assert_eq!(updated_rows, 1);
    let dossier = store
        .get_dossier("acme/graph-slab", &custom_weights)
        .await
        .unwrap();
    assert_eq!(
        dossier.solution.score_overall_fit,
        compute_derived_scores(&dossier.solution.base_scores(), &custom_weights).score_overall_fit
    );
}

#[tokio::test]
async fn recover_interrupted_runs_resets_transient_repos_and_running_batches() {
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();

    store
        .upsert_repo_intake(
            "acme/crashed",
            "https://github.com/acme/crashed",
            "batch_crash",
            &[],
            None,
        )
        .await
        .unwrap();
    store
        .update_repo_status(
            "acme/crashed",
            PipelineStatus::Synthesizing,
            Some(AnthropophagyStage::SwarmDebate),
            None,
            false,
        )
        .await
        .unwrap();

    store
        .record_run_start(&AnthropophagyRunRecordDto {
            run_id: "run_crash_1".to_string(),
            batch_id: "batch_crash".to_string(),
            target_stage: RunTargetStage::FullToVerdict,
            status: "running".to_string(),
            repos_total: 1,
            repos_completed: 0,
            repos_failed: 0,
            input_tokens: 100,
            cached_input_tokens: 0,
            output_tokens: 20,
            total_cost_usd: 0.01,
            max_budget_usd: 1.0,
            started_at: 1_700_000_000,
            finished_at: None,
        })
        .await
        .unwrap();

    let recovered = store.recover_interrupted_runs().await.unwrap();
    assert_eq!(recovered, 2);

    let dossier = store
        .get_dossier("acme/crashed", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert!(!dossier.solution.pipeline_status.is_transient());
    assert_eq!(
        dossier.solution.last_completed_stage,
        Some(AnthropophagyStage::SwarmDebate)
    );

    let runs = store.list_recent_runs(5).await.unwrap();
    assert_eq!(runs[0].status, "interrupted");
    assert!(runs[0].finished_at.is_some());
}

#[tokio::test]
async fn blob_quality_evaluator_and_purge_rejected_blobs() {
    assert_eq!(CANONICAL_BLOB_TYPES.len(), 11);

    // 1. Healthy report (findings=0)
    let q_health = evaluate_blob_quality(
        "blob_08_health_report",
        "[DOMAIN: rust]\nsummary: findings=0\nSem divida tecnica detectada.",
    );
    assert!(q_health.lei_iv_compliant);
    assert!(q_health.total_score >= 85.0);

    // 2. Lei IV violation caps score at <= 50
    let q_timeout = evaluate_blob_quality(
        "blob_06_unsafe_hotspots",
        "[DOMAIN: rust]\nmain.rs::L10 Warning: Timeout running opengrep",
    );
    assert!(!q_timeout.lei_iv_compliant);
    assert!(q_timeout.total_score <= 50.0);

    // 3. Valid community JSON
    let q_json = evaluate_blob_quality(
        "blob_09_community_meta",
        r#"{"stargazers_count": 420, "forks_count": 19, "open_issues_count": 4, "pushed_at": "2026-11-20T00:00:00Z"}"#,
    );
    assert!(q_json.total_score >= 80.0);

    // 4. Backend-only UX contracts
    let q_ux = evaluate_blob_quality("blob_11_ux_contracts", "backend_only_blob");
    assert!(q_ux.total_score >= 90.0);

    // 5. Large multi-byte UTF-8 payload (> 6KB) never panics on char boundaries
    let large_utf8 = "Resumo técnico em Português com acentuação e símbolos — çãõé. ".repeat(250);
    let q_large = evaluate_blob_quality("blob_01_promessa_readme", &large_utf8);
    assert!(q_large.total_score > 0.0);

    // DB blob persistence + essences + debate + purge for rejected
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();
    store
        .upsert_repo_intake(
            "acme/reject-me",
            "https://github.com/acme/reject-me",
            "batch_purge",
            &[],
            None,
        )
        .await
        .unwrap();
    store
        .upsert_blob("acme/reject-me", "blob_01_promessa_readme", &large_utf8)
        .await
        .unwrap();
    store
        .upsert_essence(&EssenceArtifactDto {
            repo_id: "acme/reject-me".to_string(),
            essence_name: "_essence_01_promessa".to_string(),
            routing_zone: "green".to_string(),
            token_count: 120,
            model_used: "passthrough".to_string(),
            payload_essence: "summary".to_string(),
            distilled_at: 1_700_000_000,
        })
        .await
        .unwrap();
    store
        .upsert_debate(&SwarmDebateDto {
            repo_id: "acme/reject-me".to_string(),
            lens_a_json: "{\"ok\":true}".to_string(),
            lens_b_json: "{\"ok\":true}".to_string(),
            lens_c_json: "{\"ok\":true}".to_string(),
            models_used_json: "{}".to_string(),
            phase_status: "ok".to_string(),
            updated_at: 1_700_000_000,
        })
        .await
        .unwrap();
    store
        .upsert_justifications(&Block3JustificationDto {
            project_name: "acme/reject-me".to_string(),
            block_name: "block3".to_string(),
            justifications_json: "{}".to_string(),
            created_at: 1_700_000_000,
        })
        .await
        .unwrap();
    store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/reject-me".to_string(),
            decision: HumanDecision::Rejected,
            priority: None,
            notes: None,
            user_tags: None,
        })
        .await
        .unwrap();

    let purged = store.purge_rejected_raw_blobs().await.unwrap();
    assert_eq!(purged, 1);
    assert!(store.list_blobs("acme/reject-me").await.unwrap().is_empty());
    assert_eq!(store.list_essences("acme/reject-me").await.unwrap().len(), 1);
    assert!(store.get_debate("acme/reject-me").await.unwrap().is_some());
}

#[test]
fn config_store_saves_validates_presets_and_resets_overrides() {
    let dir = tempdir().unwrap();
    let cfg = AnthropophagyConfigStore::new(dir.path());

    let matrix = cfg.apply_stage_preset(StagePreset::Economic).unwrap();
    assert_eq!(matrix.active_preset, Some(StagePreset::Economic));
    assert_eq!(cfg.load_stage_models().unwrap(), matrix);

    let bad_weights = ScoringWeightsDto {
        human_flow_value: 0.99,
        ..Default::default()
    };
    assert!(matches!(
        cfg.save_scoring_weights(&bad_weights),
        Err(AnthropophagyError::Validation(_))
    ));

    let good_weights = ScoringWeightsDto::default();
    cfg.save_scoring_weights(&good_weights).unwrap();
    assert_eq!(cfg.load_scoring_weights().unwrap(), good_weights);

    let focus = StrategicFocusConfigDto {
        priorities_markdown: "Focus on audio PT-BR".to_string(),
        deprioritize_markdown: "Skip Electron".to_string(),
        updated_at: 1_700_000_000,
    };
    cfg.save_strategic_focus(&focus).unwrap();
    assert_eq!(cfg.load_strategic_focus().unwrap().priorities_markdown, "Focus on audio PT-BR");

    let overrides = PromptOverridesDto {
        lens_a_criteria: Some("Custom lens A criteria".to_string()),
        ..Default::default()
    };
    cfg.save_prompt_overrides(&overrides).unwrap();
    assert_eq!(
        cfg.load_prompt_overrides().unwrap().lens_a_criteria.as_deref(),
        Some("Custom lens A criteria")
    );
    let reset = cfg.reset_prompt_overrides().unwrap();
    assert!(reset.lens_a_criteria.is_none());

    // Ensure no CRLF written
    let raw = std::fs::read_to_string(dir.path().join("stage_models.json")).unwrap();
    assert!(!raw.contains("\r\n"));
}

#[tokio::test]
async fn history_skips_partial_checkpoints_and_blob_quality_calibrates_clean_artifacts() {
    // 1. Clean security blob_06 and package.json blob_02 calibration + English dimension names
    let q_sec = evaluate_blob_quality(
        "blob_06_unsafe_hotspots",
        "[DOMAIN: Rust]\nsummary: hotspots=0\nNo critical unsafe or injection hotspots detected statically.\n",
    );
    assert!(q_sec.lei_iv_compliant);
    assert!(q_sec.total_score >= 95.0, "clean blob_06 score={}", q_sec.total_score);
    assert!(q_sec.dimensions.iter().any(|d| d.dimension == "healthy_size"));
    assert!(q_sec.dimensions.iter().any(|d| d.dimension == "canonical_structure"));

    let q_pkg = evaluate_blob_quality(
        "blob_02_dependency_manifest",
        &format!(
            "=== MANIFEST: package.json ===\n{{\"name\": \"demo\", \"version\": \"1.0.0\", \"license\": \"MIT\", \"dependencies\": {{\"zod\": \"3.22.0\"}}}}\n{}",
            " ".repeat(1_000)
        ),
    );
    assert!(q_pkg.total_score >= 75.0, "package.json blob_02 score={}", q_pkg.total_score);

    // 2. Intermediate SGR checkpoints (analyzed_at = None) do NOT inflate history;
    // only a distinct completed analyzed_at snapshots the previous version once.
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();
    store
        .upsert_repo_intake(
            "acme/hist-test",
            "https://github.com/acme/hist-test",
            "batch_h",
            &[],
            None,
        )
        .await
        .unwrap();

    let mut v1 = make_sample_solution("acme/hist-test", "v1.0.0");
    v1.analyzed_at = Some(1_700_000_000);
    store.upsert_solution(&v1).await.unwrap();

    // Intermediate checkpoint updates (analyzed_at = None)
    let mut partial = v1.clone();
    partial.analyzed_at = None;
    partial.sgr_checkpoint_block = 2;
    store.upsert_solution(&partial).await.unwrap();
    assert_eq!(store.list_history("acme/hist-test").await.unwrap().len(), 0);

    // Final Block 5 of new version (analyzed_at = Some(t2)) snapshots v1 once
    let mut v2 = make_sample_solution("acme/hist-test", "v2.0.0");
    v2.analyzed_at = Some(1_700_010_000);
    store.upsert_solution(&v2).await.unwrap();
    let hist = store.list_history("acme/hist-test").await.unwrap();
    assert_eq!(hist.len(), 1);
    assert_eq!(hist[0].analyzed_version, "v1.0.0");

    // Reset SGR checkpoint works and snapshots v2 before clearing sgr_checkpoint_block = 0
    store.reset_sgr_checkpoint("acme/hist-test").await.unwrap();
    let after_reset = store
        .get_dossier("acme/hist-test", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(after_reset.solution.sgr_checkpoint_block, 0);
    let hist_after_reset = store.list_history("acme/hist-test").await.unwrap();
    assert_eq!(hist_after_reset.len(), 2);
    assert_eq!(hist_after_reset[0].analyzed_version, "v2.0.0");

    // Partial checkpoint overwrite after reset leaves v2 history intact
    let mut overwrite_b1 = v2.clone();
    overwrite_b1.executive_verdict = "Partial rewrite".to_string();
    overwrite_b1.sgr_checkpoint_block = 1;
    overwrite_b1.analyzed_at = None;
    store.upsert_solution(&overwrite_b1).await.unwrap();
    let hist_stable = store.list_history("acme/hist-test").await.unwrap();
    assert_eq!(hist_stable.len(), 2);
    let restored_v2: AnthropophagySolutionDto =
        serde_json::from_str(&hist_stable[0].snapshot_json).unwrap();
    assert_ne!(restored_v2.executive_verdict, "Partial rewrite");
}

#[tokio::test]
async fn radar_meta_preserves_copyleft_and_undo_restores_hitl_queue() {
    use souls_protocol::{AnthropophagyStage, LicensePolicyStatus};
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();

    store
        .upsert_repo_intake(
            "acme/gpl-lib",
            "https://github.com/acme/gpl-lib",
            "batch_sec",
            &[],
            None,
        )
        .await
        .unwrap();
    store
        .update_repo_radar_meta(
            "acme/gpl-lib",
            Some("\"etag1\""),
            Some("v1.0"),
            false,
            1500,
            "GPL-3.0",
            LicensePolicyStatus::CopyleftViral,
        )
        .await
        .unwrap();

    // Fallback with stars=0 and Unknown policy must NOT erase stars or CopyleftViral
    store
        .update_repo_radar_meta(
            "acme/gpl-lib",
            None,
            Some("v1.1"),
            true,
            0,
            "",
            LicensePolicyStatus::Unknown,
        )
        .await
        .unwrap();
    let snap = store
        .get_repo_radar_snapshot("acme/gpl-lib")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(snap.stars_count, 1500);
    assert_eq!(snap.license_policy, LicensePolicyStatus::CopyleftViral);

    // Undo (Undecided) restores TriagedAwaitingHitl after ScoutTriage
    store
        .update_repo_status(
            "acme/gpl-lib",
            PipelineStatus::TriagedAwaitingHitl,
            Some(AnthropophagyStage::ScoutTriage),
            None,
            false,
        )
        .await
        .unwrap();
    store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/gpl-lib".to_string(),
            decision: HumanDecision::Rejected,
            priority: None,
            notes: None,
            user_tags: None,
        })
        .await
        .unwrap();
    let undone_gate1 = store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/gpl-lib".to_string(),
            decision: HumanDecision::Undecided,
            priority: None,
            notes: None,
            user_tags: None,
        })
        .await
        .unwrap();
    assert_eq!(undone_gate1, PipelineStatus::TriagedAwaitingHitl);

    // Undo (Undecided) restores ReadyForHitlDecision after Stage 5 Synthesis
    let sol = make_sample_solution("acme/gpl-lib", "v1.1");
    store.upsert_solution(&sol).await.unwrap();
    store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/gpl-lib".to_string(),
            decision: HumanDecision::Watchlist,
            priority: None,
            notes: None,
            user_tags: None,
        })
        .await
        .unwrap();
    let undone_gate2 = store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/gpl-lib".to_string(),
            decision: HumanDecision::Undecided,
            priority: None,
            notes: None,
            user_tags: None,
        })
        .await
        .unwrap();
    assert_eq!(undone_gate2, PipelineStatus::ReadyForHitlDecision);
}

#[tokio::test]
async fn alfandega_general_store_state_machine_quarantine_and_runs_filtering() {
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();

    // 1. Pre-synthesis CopyleftViral, Restrictive, and Drift repos MUST appear in vw_quarantine_radar
    store
        .upsert_repo_intake(
            "acme/pre-gpl",
            "https://github.com/acme/pre-gpl",
            "batch_alpha",
            &[],
            None,
        )
        .await
        .unwrap();
    store
        .update_repo_radar_meta(
            "acme/pre-gpl",
            None,
            Some("v1.0.0"),
            false,
            200,
            "GPL-3.0-only",
            LicensePolicyStatus::CopyleftViral,
        )
        .await
        .unwrap();

    store
        .upsert_repo_intake(
            "acme/pre-busl",
            "https://github.com/acme/pre-busl",
            "batch_alpha",
            &[],
            None,
        )
        .await
        .unwrap();
    store
        .update_repo_radar_meta(
            "acme/pre-busl",
            None,
            Some("v2.0.0"),
            false,
            150,
            "BUSL-1.1",
            LicensePolicyStatus::Restrictive,
        )
        .await
        .unwrap();

    store
        .upsert_repo_intake(
            "acme/pre-drift",
            "https://github.com/acme/pre-drift",
            "batch_beta",
            &[],
            None,
        )
        .await
        .unwrap();
    store
        .update_repo_radar_meta(
            "acme/pre-drift",
            None,
            Some("v2.1.0"),
            true,
            90,
            "MIT",
            LicensePolicyStatus::Permissive,
        )
        .await
        .unwrap();

    let ov = store.get_overview_metrics().await.unwrap();
    assert_eq!(ov.quarantine_count, 3);
    let q_page = store
        .query_solutions(&AnthropophagyQueryFilterDto {
            view: AnthropophagyViewPreset::QuarantineRadar,
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(q_page.total_count, 3);

    // 2. Gate 1 vs Gate 2 transition guards
    let err_gate2_early = store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/pre-drift".to_string(),
            decision: HumanDecision::ApprovedForDeepAnalysis,
            priority: None,
            notes: None,
            user_tags: None,
        })
        .await;
    assert!(matches!(err_gate2_early, Err(AnthropophagyError::Validation(_))));

    let mut synth = make_sample_solution("acme/pre-drift", "v2.1.0");
    synth.batch_id = "batch_beta".to_string();
    store.upsert_solution(&synth).await.unwrap();
    let err_gate1_late = store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/pre-drift".to_string(),
            decision: HumanDecision::ApprovedForHarvest,
            priority: None,
            notes: None,
            user_tags: None,
        })
        .await;
    assert!(matches!(err_gate1_late, Err(AnthropophagyError::Validation(_))));

    // 3. Undo on IntakePending -> Rejected restores IntakePending
    store
        .upsert_repo_intake(
            "acme/undo-intake",
            "https://github.com/acme/undo-intake",
            "batch_alpha",
            &[],
            None,
        )
        .await
        .unwrap();
    let rej_st = store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/undo-intake".to_string(),
            decision: HumanDecision::Rejected,
            priority: None,
            notes: None,
            user_tags: None,
        })
        .await
        .unwrap();
    assert_eq!(rej_st, PipelineStatus::Rejected);
    let restored_st = store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/undo-intake".to_string(),
            decision: HumanDecision::Undecided,
            priority: None,
            notes: None,
            user_tags: None,
        })
        .await
        .unwrap();
    assert_eq!(restored_st, PipelineStatus::IntakePending);

    // 4. Priority-only update preserves StageError without overwriting pipeline_status
    store
        .update_repo_status(
            "acme/pre-gpl",
            PipelineStatus::StageError,
            Some(AnthropophagyStage::ScoutTriage),
            Some("Simulated error"),
            true,
        )
        .await
        .unwrap();
    let prio_st = store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/pre-gpl".to_string(),
            decision: HumanDecision::Undecided,
            priority: Some(HumanPriority::P1High),
            notes: None,
            user_tags: None,
        })
        .await
        .unwrap();
    assert_eq!(prio_st, PipelineStatus::StageError);

    // 5. get_dossier filters runs by repository's batch_id
    store
        .record_run_start(&AnthropophagyRunRecordDto {
            run_id: "run_alpha".to_string(),
            batch_id: "batch_alpha".to_string(),
            target_stage: RunTargetStage::RadarOnly,
            status: "completed".to_string(),
            repos_total: 1,
            repos_completed: 1,
            repos_failed: 0,
            input_tokens: 0,
            cached_input_tokens: 0,
            output_tokens: 0,
            total_cost_usd: 0.0,
            max_budget_usd: 0.0,
            started_at: 100,
            finished_at: Some(101),
        })
        .await
        .unwrap();
    store
        .record_run_start(&AnthropophagyRunRecordDto {
            run_id: "run_beta".to_string(),
            batch_id: "batch_beta".to_string(),
            target_stage: RunTargetStage::FullToVerdict,
            status: "completed".to_string(),
            repos_total: 1,
            repos_completed: 1,
            repos_failed: 0,
            input_tokens: 0,
            cached_input_tokens: 0,
            output_tokens: 0,
            total_cost_usd: 0.0,
            max_budget_usd: 0.0,
            started_at: 200,
            finished_at: Some(201),
        })
        .await
        .unwrap();

    let dossier_beta = store
        .get_dossier("acme/pre-drift", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(dossier_beta.runs.len(), 1);
    assert_eq!(dossier_beta.runs[0].run_id, "run_beta");
}
