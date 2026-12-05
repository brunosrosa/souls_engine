use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::{json, Map, Value};
use souls_anthropophagy::prompts::distiller_system_prompt;
use souls_anthropophagy::{
    extract_json_object, is_block3_homogenized, run_distillation_for_repo, run_scout_for_repo,
    run_swarm_for_repo, run_synthesizer_for_repo, AnthropophagyConfigStore,
    AnthropophagyEventSink, AnthropophagyLlmPort, AnthropophagyOrchestrator, AnthropophagyStore,
    GitHubRadarClient, HarvesterConfig, HarvesterEngine, CANONICAL_BLOB_TYPES,
};
use souls_protocol::{
    AnthropophagyLlmRequest, AnthropophagyLlmResponse, AnthropophagySolutionDto,
    AnthropophagySseEvent, AnthropophagyStage, BatchRunRequestDto, CategoryMacro,
    PipelineStatus, PromptOverridesDto, RunTargetStage, ScoringWeightsDto, StageExecutionMode,
    StageModelMatrixDto, StageModelSlot, TerminalClassification,
};
use tempfile::tempdir;

#[derive(Default)]
struct RecordingEventSink {
    events: Mutex<Vec<AnthropophagySseEvent>>,
}

impl RecordingEventSink {
    fn snapshot(&self) -> Vec<AnthropophagySseEvent> {
        self.events.lock().unwrap().clone()
    }
}

impl AnthropophagyEventSink for RecordingEventSink {
    fn emit(&self, event: AnthropophagySseEvent) {
        self.events.lock().unwrap().push(event);
    }
}

struct MockLlmPort {
    calls: AtomicUsize,
    seen_slots: Mutex<Vec<StageModelSlot>>,
    seen_modes: Mutex<Vec<(StageModelSlot, StageExecutionMode)>>,
    fail_lens_c: bool,
    fail_all_lenses: bool,
    homogenize_first_block3: bool,
    omit_block1_prefixes: bool,
    block3_calls: AtomicUsize,
    cost_per_call: f64,
    cancel_after_first_call: Option<Arc<AtomicBool>>,
}

impl Default for MockLlmPort {
    fn default() -> Self {
        Self {
            calls: AtomicUsize::new(0),
            seen_slots: Mutex::new(Vec::new()),
            seen_modes: Mutex::new(Vec::new()),
            fail_lens_c: false,
            fail_all_lenses: false,
            homogenize_first_block3: false,
            omit_block1_prefixes: false,
            block3_calls: AtomicUsize::new(0),
            cost_per_call: 0.005,
            cancel_after_first_call: None,
        }
    }
}

#[async_trait]
impl AnthropophagyLlmPort for MockLlmPort {
    async fn complete(
        &self,
        req: AnthropophagyLlmRequest,
    ) -> Result<AnthropophagyLlmResponse, souls_anthropophagy::AnthropophagyError> {
        let n = self.calls.fetch_add(1, Ordering::SeqCst);
        self.seen_slots.lock().unwrap().push(req.slot);
        self.seen_modes
            .lock()
            .unwrap()
            .push((req.slot, req.binding.mode));

        if let Some(flag) = &self.cancel_after_first_call {
            if n == 0 {
                flag.store(true, Ordering::SeqCst);
            }
        }

        if self.fail_all_lenses
            && matches!(
                req.slot,
                StageModelSlot::LensProductUx
                    | StageModelSlot::LensArchitecture
                    | StageModelSlot::LensOperations
            )
        {
            return Err(souls_anthropophagy::AnthropophagyError::Llm(
                "Simulated total Swarm failure".to_string(),
            ));
        }

        if self.fail_lens_c && req.slot == StageModelSlot::LensOperations {
            return Err(souls_anthropophagy::AnthropophagyError::Llm(
                "Simulated Lens C timeout".to_string(),
            ));
        }

        let content = match req.slot {
            StageModelSlot::Scout => json!({
                "original_proposal_summary": "Motor leve de busca lexical em Rust",
                "category_macro": "memory_knowledge",
                "category_sub": "Lexical Indexing",
                "relevance_signal": "high_value"
            })
            .to_string(),
            StageModelSlot::Distiller => "Essência destilada: algoritmo O(1) em Rust puro.".to_string(),
            StageModelSlot::LensProductUx => json!({
                "lens_summary": "Reduz atrito de busca no dia a dia",
                "key_findings": ["Zero setup", "Feedback imediato"],
                "risks_or_gaps": [],
                "human_flow_gains": ["Menos troca de contexto"],
                "recommended_ux_patterns": ["Instant filter bar"]
            })
            .to_string(),
            StageModelSlot::LensArchitecture => json!({
                "lens_summary": "Núcleo puro isolável para souls_memory",
                "key_findings": ["0 MB VRAM", "Zero unsafe"],
                "risks_or_gaps": [],
                "existing_engine_overlap": "Complementa FTS5 existente com prefix index",
                "transplantable_core": "Compact prefix trie",
                "logic_math_heuristic": "O(k) prefix scan",
                "target_crates": ["souls_memory"]
            })
            .to_string(),
            StageModelSlot::LensOperations => json!({
                "lens_summary": "Licença MIT limpa e baixo custo FinOps",
                "key_findings": ["MIT permissiva", "Sem daemon Node"],
                "risks_or_gaps": ["Sem telemetria nativa"],
                "toxic_dependencies": [],
                "red_lines": ["NUNCA FAZER polling síncrono na thread Tokio"]
            })
            .to_string(),
            StageModelSlot::SynthesizerNarrative => {
                if req.system_prompt.contains("Block 1") {
                    json!({
                        "declared_description": "Prefix trie determinístico em Rust",
                        "original_proposal_summary": "Indexador local rápido",
                        "lens_a_product_ux": "Melhora busca instantânea",
                        "lens_b_architecture": "Núcleo puro extraível",
                        "lens_c_operations": "MIT limpa e segura",
                        "swarm_synthesis": "Forte alinhamento Dupla Hélice",
                        "existing_engine_overlap": "Estende FTS5 em souls_memory",
                        "decision_rationale": "Ganho claro de latência sem VRAM",
                        "executive_verdict": "Absorver parcialmente em souls_memory",
                        "primary_risk": "Crescimento de RAM sem compactação",
                        "red_line_constraint": if self.omit_block1_prefixes {
                            "leitura síncrona bloqueante"
                        } else {
                            "NUNCA FAZER leitura síncrona bloqueante"
                        },
                        "observations": "Código limpo",
                        "where_ai_should_not_enter": if self.omit_block1_prefixes {
                            "mutar índices WAL por LLM"
                        } else {
                            "PROIBIDO mutar índices WAL por LLM"
                        }
                    })
                    .to_string()
                } else if req.system_prompt.contains("Block 2A") {
                    json!({
                        "optimistic_cannibalization_bullets": [
                            "Prefix trie zero-copy",
                            "Heurística de compactação de blocos",
                            "API pura em Rust"
                        ],
                        "gold_to_extract": "Prefix trie compacto",
                        "deep_pattern": "Cache-oblivious layout",
                        "transplantable_core": "CompactTrieSlab",
                        "logic_math_heuristic": "O(k) bitmask popcount",
                        "real_structural_problem": "Latência de autocomplete",
                        "technical_nuance": "Bit-packed nodes",
                        "integration_exact_role": "Acelerador de busca em souls_memory"
                    })
                    .to_string()
                } else if req.system_prompt.contains("Block 2B") {
                    json!({
                        "must_components_product_ux": ["Filtro instantâneo"],
                        "must_components_architecture": ["CompactTrieSlab"],
                        "must_components_operations": ["Limite de heap"],
                        "detected_toxic_deps": [],
                        "do_not_absorb": ["CLI wrapper antigo"]
                    })
                    .to_string()
                } else {
                    // Block 4
                    json!({
                        "score_human_flow_value": 9,
                        "score_novelty_delta": 8,
                        "score_philosophical_fit": 9,
                        "score_bare_metal_fit": 9,
                        "score_architectural_extractability": 8,
                        "score_operability": 8,
                        "score_runtime_sovereignty": 9,
                        "score_model_logic_value": 9,
                        "score_ethics_safety": 9,
                        "score_creep_risk": 2,
                        "score_intrinsic_risk": 1
                    })
                    .to_string()
                }
            }
            StageModelSlot::SynthesizerEnumsBlock3 => {
                let b3_n = self.block3_calls.fetch_add(1, Ordering::SeqCst);
                if self.homogenize_first_block3 && b3_n == 0 {
                    // Lazy all-medium response with tiny justifications
                    json!({
                        "terminal_classification": "ABSORB_PARTIALLY",
                        "cannibalization_action": "rust_crate_module",
                        "category_macro": "memory_knowledge",
                        "category_sub": "Trie",
                        "extraction_horizon": "short_term",
                        "integration_type": "native_rust_crate",
                        "capability_nature_primary": "retrieval",
                        "architectural_topology": "modular",
                        "landing_vectors": ["rust_crate"],
                        "target_crates": ["souls_memory"],
                        "temporal_stability": "unknown",
                        "bare_metal_fit": "medium",
                        "extractability_level": "medium",
                        "runtime_sovereignty_fit": "medium",
                        "local_first_fit": "medium",
                        "operability_level": "medium",
                        "adoptability_friction": "medium",
                        "sustainability_level": "medium",
                        "maintenance_evolution_burden": "medium",
                        "observability_recoverability": "medium",
                        "degradation_behavior": "acceptable",
                        "imperfection_tolerance": "medium",
                        "discipline_dependency": "medium",
                        "entropy_lockin_risk": "medium",
                        "design_misuse_risk": "medium",
                        "ethics_regulatory_risk": "medium",
                        "justifications": { "bare_metal_fit": "ok" }
                    })
                    .to_string()
                } else {
                    json!({
                        "terminal_classification": "ABSORB_PARTIALLY",
                        "cannibalization_action": "rust_crate_module",
                        "category_macro": "memory_knowledge",
                        "category_sub": "Prefix Index",
                        "extraction_horizon": "short_term",
                        "integration_type": "native_rust_crate",
                        "capability_nature_primary": "retrieval",
                        "architectural_topology": "modular",
                        "landing_vectors": ["rust_crate", "memory_ddl_graph"],
                        "target_crates": ["souls_memory"],
                        "temporal_stability": "stable",
                        "bare_metal_fit": "excellent",
                        "extractability_level": "high",
                        "runtime_sovereignty_fit": "excellent",
                        "local_first_fit": "excellent",
                        "operability_level": "high",
                        "adoptability_friction": "low",
                        "sustainability_level": "high",
                        "maintenance_evolution_burden": "low",
                        "observability_recoverability": "high",
                        "degradation_behavior": "graceful",
                        "imperfection_tolerance": "high",
                        "discipline_dependency": "none",
                        "entropy_lockin_risk": "low",
                        "design_misuse_risk": "low",
                        "ethics_regulatory_risk": "low",
                        "justifications": {
                            "bare_metal_fit": "Opera em memória pura com 0 MB VRAM e zero unsafe.",
                            "extractability_level": "Módulo de trie isolado sem acoplamento web.",
                            "runtime_sovereignty_fit": "100% local offline sem chamadas de nuvem.",
                            "local_first_fit": "Persistência compatível com arquivos mmap no disco.",
                            "discipline_dependency": "Não exige curadoria manual contínua do operador.",
                            "entropy_lockin_risk": "Licença MIT sem telemetria ou dependências tóxicas.",
                            "degradation_behavior": "Degrada de forma previsível sob limites de heap."
                        }
                    })
                    .to_string()
                }
            }
        };

        Ok(AnthropophagyLlmResponse {
            content,
            model_used: req
                .binding
                .model_id
                .unwrap_or_else(|| "mock/model-v1".to_string()),
            provider_used: "mock".to_string(),
            input_tokens: 1_000,
            cached_input_tokens: if req.cached_context.is_some() { 750 } else { 0 },
            output_tokens: 250,
            cost_usd: self.cost_per_call,
            latency_ms: 15,
            used_fallback: false,
        })
    }
}

async fn seed_harvested_repo(store: &AnthropophagyStore, project_name: &str) {
    store
        .upsert_repo_intake(
            project_name,
            &format!("https://github.com/{project_name}"),
            "batch_test",
            &["#memory".to_string()],
            Some("Check prefix index performance"),
        )
        .await
        .unwrap();

    let mut sol = store
        .get_dossier(project_name, &ScoringWeightsDto::default())
        .await
        .unwrap()
        .solution;
    sol.spdx_license = "MIT".to_string();
    sol.license_policy_status = souls_protocol::LicensePolicyStatus::Permissive;
    store.upsert_solution(&sol).await.unwrap();

    for (idx, blob_type) in CANONICAL_BLOB_TYPES.iter().enumerate() {
        let payload = if idx == 3 {
            // Make blob_04 exceed GREEN_MAX_TOKENS (1800 tokens = ~7200 bytes) to exercise Yellow LLM distillation
            "pub fn prefix_lookup(key: &str) -> Option<u64> { Some(1) }\n".repeat(160)
        } else if *blob_type == "blob_10_souls_canon_context" {
            "# Souls Canon v0.9.5\n11 crates bare-metal context.".to_string()
        } else {
            format!("Content for {blob_type} of {project_name}")
        };
        store.upsert_blob(project_name, blob_type, &payload).await.unwrap();
    }

    store
        .update_repo_status(
            project_name,
            PipelineStatus::Harvested,
            Some(AnthropophagyStage::HarvesterStatic),
            None,
            false,
        )
        .await
        .unwrap();
}

#[test]
fn extract_json_object_strips_fences_and_heals_truncated_json() {
    let fenced = "Here is the analysis:\n```json\n{\"key\": \"value\", \"count\": 3}\n```\nDone!";
    let v1 = extract_json_object(fenced).unwrap();
    assert_eq!(v1["key"], "value");
    assert_eq!(v1["count"], 3);

    let truncated = r#"{"executive_verdict": "Absorb", "items": ["a", "b"#;
    let v2 = extract_json_object(truncated).unwrap();
    assert_eq!(v2["executive_verdict"], "Absorb");
    assert_eq!(v2["items"][1], "b");
}

#[test]
fn distiller_prompts_fix_legacy_blob01_blob02_mismatch() {
    let ov = PromptOverridesDto::default();
    let p1 = distiller_system_prompt("blob_01_promessa_readme", &ov);
    let p2 = distiller_system_prompt("blob_02_dependency_manifest", &ov);
    let p_other = distiller_system_prompt("blob_unknown", &ov);

    assert!(p1.contains("repository promise"));
    assert!(p2.contains("toxic bloat"));
    assert_ne!(p1, p_other);
    assert_ne!(p2, p_other);
}

#[tokio::test]
async fn scout_distiller_and_swarm_partial_degradation() {
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();
    store
        .upsert_repo_intake(
            "acme/trie",
            "https://github.com/acme/trie",
            "batch_1",
            &[],
            Some("Check autocomplete"),
        )
        .await
        .unwrap();

    let mock_ok = MockLlmPort::default();
    let matrix = StageModelMatrixDto::default();
    let ov = PromptOverridesDto::default();

    let scout_out = run_scout_for_repo(
        &store,
        &mock_ok,
        matrix.binding_for(StageModelSlot::Scout).unwrap(),
        &ov,
        "acme/trie",
        Some("# Acme Trie\nFast Rust prefix index."),
    )
    .await
    .unwrap();
    assert_eq!(scout_out.category_macro, CategoryMacro::MemoryKnowledge);

    seed_harvested_repo(&store, "acme/trie").await;
    let dist_out = run_distillation_for_repo(
        &store,
        &mock_ok,
        matrix.binding_for(StageModelSlot::Distiller).unwrap(),
        &ov,
        "acme/trie",
    )
    .await
    .unwrap();
    assert_eq!(dist_out.essences_count, 10);
    assert_eq!(dist_out.packages_assembled, 3);
    let essences = store.list_essences("acme/trie").await.unwrap();
    assert!(essences.iter().any(|e| e.routing_zone == "green" && e.model_used == "passthrough"));
    assert!(essences.iter().any(|e| e.routing_zone == "yellow"));

    // Partial failure: LensOperations fails, LensA and LensB succeed
    let mock_partial = MockLlmPort {
        fail_lens_c: true,
        ..Default::default()
    };
    let (debate, _) = run_swarm_for_repo(&store, &mock_partial, &matrix, &ov, "acme/trie")
        .await
        .unwrap();
    assert_eq!(debate.phase_status, "partial");
    assert!(debate.lens_c_json.contains("error"));
}

#[tokio::test]
async fn synthesizer_anti_homogenization_and_checkpoint_resume() {
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();
    seed_harvested_repo(&store, "acme/sgr").await;

    let matrix = StageModelMatrixDto::default();
    let weights = ScoringWeightsDto::default();
    let ov = PromptOverridesDto::default();
    let mock_pre = MockLlmPort::default();
    run_distillation_for_repo(
        &store,
        &mock_pre,
        matrix.binding_for(StageModelSlot::Distiller).unwrap(),
        &ov,
        "acme/sgr",
    )
    .await
    .unwrap();
    run_swarm_for_repo(&store, &mock_pre, &matrix, &ov, "acme/sgr")
        .await
        .unwrap();

    // Verify anti-homogenization unit detector
    let lazy_map: Map<String, Value> = serde_json::from_str(r#"{"a":"ok"}"#).unwrap();
    assert!(is_block3_homogenized(&AnthropophagySolutionDto::default(), &lazy_map));

    // Full SGR with homogenized Block 3 on attempt 0 -> fallback resolves cleanly
    let mock_homog = MockLlmPort {
        homogenize_first_block3: true,
        ..Default::default()
    };
    let (sol, _) = run_synthesizer_for_repo(&store, &mock_homog, &matrix, &weights, &ov, "acme/sgr")
        .await
        .unwrap();
    assert_eq!(sol.pipeline_status, PipelineStatus::ReadyForHitlDecision);
    assert_eq!(sol.terminal_classification, TerminalClassification::AbsorbPartially);
    assert_eq!(sol.score_human_flow_value, 9);
    assert_eq!(sol.score_novelty_delta, 8);
    assert!(sol.score_overall_fit > 7.5);
    assert_eq!(mock_homog.block3_calls.load(Ordering::SeqCst), 2);
    assert!(!store.list_justifications("acme/sgr").await.unwrap().is_empty());

    // Checkpoint resume test: rewind checkpoint to 3 and verify Blocks 1/2A/2B are skipped!
    let mut rewound = sol.clone();
    rewound.sgr_checkpoint_block = 3;
    rewound.pipeline_status = PipelineStatus::StageError;
    store.upsert_solution(&rewound).await.unwrap();

    let mock_resume = MockLlmPort::default();
    let (resumed_sol, _) =
        run_synthesizer_for_repo(&store, &mock_resume, &matrix, &weights, &ov, "acme/sgr")
            .await
            .unwrap();
    assert_eq!(resumed_sol.sgr_checkpoint_block, 5);
    let slots = mock_resume.seen_slots.lock().unwrap().clone();
    // Should only invoke Block 3 (SynthesizerEnumsBlock3) and Block 4 (SynthesizerNarrative), total 2 calls!
    assert_eq!(
        slots,
        vec![
            StageModelSlot::SynthesizerEnumsBlock3,
            StageModelSlot::SynthesizerNarrative
        ]
    );
}

#[tokio::test]
async fn orchestrator_full_run_estimate_budget_cap_and_cancellation() {
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();
    let cfg = AnthropophagyConfigStore::new(dir.path().join("cfg"));
    let harvester = HarvesterEngine::new(HarvesterConfig::new(dir.path().join("workspaces")));
    let radar = GitHubRadarClient::new(None);

    seed_harvested_repo(&store, "acme/one").await;
    seed_harvested_repo(&store, "acme/two").await;

    let sink = Arc::new(RecordingEventSink::default());
    // Cost 0.015 per LLM call -> 1 full repo (1 distiller + 3 swarm + 5 synth = 9 calls = $0.135)
    // Set max_batch_cost_usd = 0.05 with max_concurrency = 1 -> repo 1 runs, exceeds $0.05, repo 2 is NOT started!
    let llm_budget = Arc::new(MockLlmPort {
        cost_per_call: 0.015,
        ..Default::default()
    });
    let orch = AnthropophagyOrchestrator::new(
        store.clone(),
        cfg.clone(),
        harvester.clone(),
        radar.clone(),
        llm_budget,
        sink.clone(),
    );

    let est = orch
        .estimate_batch_cost(&BatchRunRequestDto {
            batch_id: Some("batch_test".to_string()),
            target_stage: RunTargetStage::FullToVerdict,
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(est.repos_matched, 2);
    assert!(est.estimated_max_cost_usd > 0.0);

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let run_budget = orch
        .execute_run(
            "run_budget_1".to_string(),
            BatchRunRequestDto {
                batch_id: Some("batch_test".to_string()),
                target_stage: RunTargetStage::FullToVerdict,
                max_concurrency: Some(1),
                max_batch_cost_usd: Some(0.10),
                ..Default::default()
            },
            cancel_flag,
        )
        .await
        .unwrap();

    assert_eq!(run_budget.status, "budget_capped");
    assert_eq!(run_budget.repos_completed, 1);
    let events = sink.snapshot();
    assert!(events
        .iter()
        .any(|e| matches!(e, AnthropophagySseEvent::BudgetCapReached { .. })));

    let d1 = store
        .get_dossier("acme/one", &ScoringWeightsDto::default())
        .await
        .unwrap();
    let d2 = store
        .get_dossier("acme/two", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(d1.solution.pipeline_status, PipelineStatus::ReadyForHitlDecision);
    assert_eq!(d2.solution.pipeline_status, PipelineStatus::Harvested);

    // Cooperative cancellation test on acme/two
    let sink2 = Arc::new(RecordingEventSink::default());
    let cancel_flag2 = Arc::new(AtomicBool::new(false));
    let llm_cancel = Arc::new(MockLlmPort {
        cancel_after_first_call: Some(Arc::clone(&cancel_flag2)),
        ..Default::default()
    });
    let orch_cancel = AnthropophagyOrchestrator::new(
        store,
        cfg,
        harvester,
        radar,
        llm_cancel,
        sink2.clone(),
    );
    let run_cancel = orch_cancel
        .execute_run(
            "run_cancel_1".to_string(),
            BatchRunRequestDto {
                project_names: vec!["acme/two".to_string()],
                target_stage: RunTargetStage::FullToVerdict,
                max_concurrency: Some(1),
                ..Default::default()
            },
            cancel_flag2,
        )
        .await
        .unwrap();
    assert_eq!(run_cancel.status, "cancelled");
    assert_eq!(run_cancel.repos_failed, 0);
    let cancel_events = sink2.snapshot();
    assert!(cancel_events
        .iter()
        .any(|e| matches!(e, AnthropophagySseEvent::RunCancelled { .. })));
    assert!(!cancel_events
        .iter()
        .any(|e| matches!(e, AnthropophagySseEvent::RepoFailed { .. })));

    let cancelled_dossier = orch_cancel
        .store
        .get_dossier("acme/two", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_ne!(
        cancelled_dossier.solution.pipeline_status,
        PipelineStatus::StageError
    );
    assert_eq!(cancelled_dossier.solution.retry_count, 0);
}

#[tokio::test]
async fn hardening_stage_error_resume_prefix_normalization_fallback_mode_and_estimate() {
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();
    let cfg = AnthropophagyConfigStore::new(dir.path().join("cfg"));
    let harvester = HarvesterEngine::new(HarvesterConfig::new(dir.path().join("workspaces")));
    let radar = GitHubRadarClient::new(None);

    // 1. Estimate for UpToHarvest on IntakePending includes Scout LLM tokens
    store
        .upsert_repo_intake(
            "acme/est",
            "https://github.com/acme/est",
            "batch_est",
            &[],
            None,
        )
        .await
        .unwrap();
    let orch_est = AnthropophagyOrchestrator::new(
        store.clone(),
        cfg.clone(),
        harvester.clone(),
        radar.clone(),
        Arc::new(MockLlmPort::default()),
        Arc::new(RecordingEventSink::default()),
    );
    let est = orch_est
        .estimate_batch_cost(&BatchRunRequestDto {
            batch_id: Some("batch_est".to_string()),
            target_stage: RunTargetStage::UpToHarvest,
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(est.estimated_input_tokens > 0);
    assert!(est.estimated_max_cost_usd > 0.0);

    // 2. StageError with last_completed_stage = SwarmDebate resumes directly at Stage 5 Synthesis
    seed_harvested_repo(&store, "acme/resume").await;
    let prep_llm = MockLlmPort::default();
    let matrix = StageModelMatrixDto::default();
    let ov = PromptOverridesDto::default();
    run_distillation_for_repo(
        &store,
        &prep_llm,
        matrix.binding_for(StageModelSlot::Distiller).unwrap(),
        &ov,
        "acme/resume",
    )
    .await
    .unwrap();
    run_swarm_for_repo(&store, &prep_llm, &matrix, &ov, "acme/resume")
        .await
        .unwrap();
    store
        .update_repo_status(
            "acme/resume",
            PipelineStatus::StageError,
            Some(AnthropophagyStage::SwarmDebate),
            Some("Transient synthesis timeout"),
            true,
        )
        .await
        .unwrap();

    let resume_llm = Arc::new(MockLlmPort {
        homogenize_first_block3: true,
        omit_block1_prefixes: true,
        ..Default::default()
    });
    let orch_resume = AnthropophagyOrchestrator::new(
        store.clone(),
        cfg,
        harvester,
        radar,
        resume_llm.clone(),
        Arc::new(RecordingEventSink::default()),
    );
    let run_res = orch_resume
        .execute_run(
            "run_resume_s5".to_string(),
            BatchRunRequestDto {
                project_names: vec!["acme/resume".to_string()],
                target_stage: RunTargetStage::FullToVerdict,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
    assert_eq!(run_res.status, "completed");

    // Verify Swarm & Distiller were NOT re-run, Block 3 fallback switched to ExplicitCloud,
    // and missing Block 1 prefixes were normalized!
    let slots = resume_llm.seen_slots.lock().unwrap().clone();
    assert!(!slots.contains(&StageModelSlot::Distiller));
    assert!(!slots.contains(&StageModelSlot::LensArchitecture));
    let modes = resume_llm.seen_modes.lock().unwrap().clone();
    assert!(modes
        .iter()
        .any(|(s, m)| *s == StageModelSlot::SynthesizerEnumsBlock3 && *m == StageExecutionMode::ExplicitCloud));

    let final_dossier = store
        .get_dossier("acme/resume", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(
        final_dossier.solution.pipeline_status,
        PipelineStatus::ReadyForHitlDecision
    );
    assert!(final_dossier
        .solution
        .red_line_constraint
        .starts_with("NUNCA FAZER "));
    assert!(final_dossier
        .solution
        .where_ai_should_not_enter
        .starts_with("PROIBIDO "));

    // 3. ReRunStageOnly on ReadyForHitlDecision resets sgr_checkpoint_block=0 and re-runs all 5 blocks
    let rerun_llm = Arc::new(MockLlmPort::default());
    let orch_rerun = AnthropophagyOrchestrator::new(
        store,
        AnthropophagyConfigStore::new(dir.path().join("cfg")),
        HarvesterEngine::new(HarvesterConfig::new(dir.path().join("workspaces"))),
        GitHubRadarClient::new(None),
        rerun_llm.clone(),
        Arc::new(RecordingEventSink::default()),
    );
    orch_rerun
        .execute_run(
            "run_rerun_s5".to_string(),
            BatchRunRequestDto {
                project_names: vec!["acme/resume".to_string()],
                target_stage: RunTargetStage::ReRunStageOnly,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
    // 5 SGR blocks (Block 1, 2A, 2B, 3, 4) -> 5 calls
    assert_eq!(rerun_llm.calls.load(Ordering::SeqCst), 5);
}

#[tokio::test]
async fn alfandega_gate1_zero_budget_and_copyleft_block5_firewall() {
    use souls_protocol::{CannibalizationAction, LicensePolicyStatus};
    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();
    let cfg = AnthropophagyConfigStore::new(dir.path().join("cfg"));
    let harvester = HarvesterEngine::new(HarvesterConfig::new(dir.path().join("workspaces")));
    let radar = GitHubRadarClient::new(None);

    // 1. Gate 1 pause: QueuedForTriage under FullToVerdict MUST stop at TriagedAwaitingHitl
    store
        .upsert_repo_intake(
            "acme/gate1",
            "https://github.com/acme/gate1",
            "batch_g1",
            &[],
            None,
        )
        .await
        .unwrap();
    store
        .update_repo_status(
            "acme/gate1",
            PipelineStatus::QueuedForTriage,
            Some(AnthropophagyStage::IntakeRadar),
            None,
            false,
        )
        .await
        .unwrap();
    store
        .upsert_blob(
            "acme/gate1",
            "blob_01_promessa_readme",
            "# Gate1 Repo\nClean README.",
        )
        .await
        .unwrap();

    let gate1_llm = Arc::new(MockLlmPort::default());
    let sink = Arc::new(RecordingEventSink::default());
    let orch = AnthropophagyOrchestrator::new(
        store.clone(),
        cfg.clone(),
        harvester.clone(),
        radar.clone(),
        gate1_llm.clone(),
        sink.clone(),
    );

    let run_g1 = orch
        .execute_run(
            "run_gate1".to_string(),
            BatchRunRequestDto {
                project_names: vec!["acme/gate1".to_string()],
                target_stage: RunTargetStage::FullToVerdict,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
    assert_eq!(run_g1.status, "completed");
    assert_eq!(gate1_llm.calls.load(Ordering::SeqCst), 1); // Only Scout called!
    let d_g1 = store
        .get_dossier("acme/gate1", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(d_g1.solution.pipeline_status, PipelineStatus::TriagedAwaitingHitl);

    // 2. Strict $0.00 budget blocks paid stages without any LLM call
    let zero_llm = Arc::new(MockLlmPort::default());
    let zero_sink = Arc::new(RecordingEventSink::default());
    seed_harvested_repo(&store, "acme/zero-budget").await;
    let orch_zero = AnthropophagyOrchestrator::new(
        store.clone(),
        cfg,
        harvester,
        radar,
        zero_llm.clone(),
        zero_sink.clone(),
    );
    let run_zero = orch_zero
        .execute_run(
            "run_zero".to_string(),
            BatchRunRequestDto {
                project_names: vec!["acme/zero-budget".to_string()],
                target_stage: RunTargetStage::FullToVerdict,
                max_batch_cost_usd: Some(0.0),
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
    assert_eq!(run_zero.status, "budget_capped");
    assert_eq!(zero_llm.calls.load(Ordering::SeqCst), 0);
    assert!(zero_sink
        .snapshot()
        .iter()
        .any(|e| matches!(e, AnthropophagySseEvent::BudgetCapReached { .. })));

    // 3. CopyleftViral firewall in Stage 5 Block 5 downgrades code absorption to ConceptOnly
    seed_harvested_repo(&store, "acme/agpl-repo").await;
    store
        .update_repo_radar_meta(
            "acme/agpl-repo",
            None,
            None,
            false,
            500,
            "AGPL-3.0-only",
            LicensePolicyStatus::CopyleftViral,
        )
        .await
        .unwrap();
    let matrix = StageModelMatrixDto::default();
    let ov = PromptOverridesDto::default();
    let prep_llm = MockLlmPort::default();
    run_distillation_for_repo(
        &store,
        &prep_llm,
        matrix.binding_for(StageModelSlot::Distiller).unwrap(),
        &ov,
        "acme/agpl-repo",
    )
    .await
    .unwrap();
    run_swarm_for_repo(&store, &prep_llm, &matrix, &ov, "acme/agpl-repo")
        .await
        .unwrap();
    let (agpl_sol, _) = run_synthesizer_for_repo(
        &store,
        &prep_llm,
        &matrix,
        &ScoringWeightsDto::default(),
        &ov,
        "acme/agpl-repo",
    )
    .await
    .unwrap();
    assert_eq!(
        agpl_sol.terminal_classification,
        TerminalClassification::AbsorbConcept
    );
    assert_eq!(
        agpl_sol.cannibalization_action,
        CannibalizationAction::Concept
    );
    assert!(agpl_sol
        .red_line_constraint
        .to_ascii_lowercase()
        .contains("copyleft"));
}

#[tokio::test]
async fn alfandega_b_finops_rerun_swarm_retry_and_restrictive_firewall() {
    use souls_anthropophagy::prompts::lens_prompts_for_repo_kind;
    use souls_protocol::{
        CannibalizationAction, HumanDecision, HumanDecisionUpdateDto, LicensePolicyStatus, RepoKind,
    };

    let dir = tempdir().unwrap();
    let store = AnthropophagyStore::open(&dir.path().join("anthro.db"))
        .await
        .unwrap();
    let cfg = AnthropophagyConfigStore::new(dir.path().join("cfg"));
    let harvester = HarvesterEngine::new(HarvesterConfig::new(dir.path().join("workspaces")));
    let radar = GitHubRadarClient::new(None);

    // 1. Restrictive license (BUSL-1.1) also enforces clean-room downgrade in Block 5
    seed_harvested_repo(&store, "acme/busl-repo").await;
    store
        .update_repo_radar_meta(
            "acme/busl-repo",
            None,
            Some("v1.0.0"),
            false,
            300,
            "BUSL-1.1",
            LicensePolicyStatus::Restrictive,
        )
        .await
        .unwrap();
    let matrix = StageModelMatrixDto::default();
    let ov = PromptOverridesDto::default();
    let prep_llm = MockLlmPort::default();
    run_distillation_for_repo(
        &store,
        &prep_llm,
        matrix.binding_for(StageModelSlot::Distiller).unwrap(),
        &ov,
        "acme/busl-repo",
    )
    .await
    .unwrap();
    run_swarm_for_repo(&store, &prep_llm, &matrix, &ov, "acme/busl-repo")
        .await
        .unwrap();
    let (busl_sol, _) = run_synthesizer_for_repo(
        &store,
        &prep_llm,
        &matrix,
        &ScoringWeightsDto::default(),
        &ov,
        "acme/busl-repo",
    )
    .await
    .unwrap();
    assert_eq!(busl_sol.terminal_classification, TerminalClassification::AbsorbConcept);
    assert_eq!(busl_sol.cannibalization_action, CannibalizationAction::Concept);
    assert!(busl_sol
        .red_line_constraint
        .to_ascii_lowercase()
        .contains("restrit"));

    // 2. ReRunStageOnly on ApprovedForDeepAnalysis resets human_decision -> Undecided
    store
        .set_human_decision(&HumanDecisionUpdateDto {
            project_name: "acme/busl-repo".to_string(),
            decision: HumanDecision::ApprovedForDeepAnalysis,
            priority: None,
            notes: None,
            user_tags: None,
        })
        .await
        .unwrap();
    let orch_reset = AnthropophagyOrchestrator::new(
        store.clone(),
        cfg.clone(),
        harvester.clone(),
        radar.clone(),
        Arc::new(MockLlmPort::default()),
        Arc::new(RecordingEventSink::default()),
    );
    orch_reset
        .execute_run(
            "run_rerun_gate2_reset".to_string(),
            BatchRunRequestDto {
                project_names: vec!["acme/busl-repo".to_string()],
                target_stage: RunTargetStage::ReRunStageOnly,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
    let busl_after = store
        .get_dossier("acme/busl-repo", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(busl_after.solution.pipeline_status, PipelineStatus::ReadyForHitlDecision);
    assert_eq!(busl_after.solution.human_decision, HumanDecision::Undecided);

    // 3. Mid-repo budget cap stops AFTER Stage 4b Swarm ($0.060 >= $0.05) BEFORE Stage 5 Synthesis
    seed_harvested_repo(&store, "acme/mid-cap").await;
    let mid_llm = Arc::new(MockLlmPort {
        cost_per_call: 0.015,
        ..Default::default()
    });
    let orch_mid = AnthropophagyOrchestrator::new(
        store.clone(),
        cfg.clone(),
        harvester.clone(),
        radar.clone(),
        mid_llm.clone(),
        Arc::new(RecordingEventSink::default()),
    );
    let mid_run = orch_mid
        .execute_run(
            "run_mid_cap".to_string(),
            BatchRunRequestDto {
                project_names: vec!["acme/mid-cap".to_string()],
                target_stage: RunTargetStage::FullToVerdict,
                max_batch_cost_usd: Some(0.05),
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
    assert_eq!(mid_run.status, "budget_capped");
    let mid_slots = mid_llm.seen_slots.lock().unwrap().clone();
    assert!(!mid_slots.contains(&StageModelSlot::SynthesizerNarrative));
    let mid_dossier = store
        .get_dossier("acme/mid-cap", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(mid_dossier.solution.pipeline_status, PipelineStatus::Harvested);

    // 4. ReRunStageOnly on Harvested (post-Distillation) forces Distiller refresh without calling Swarm
    seed_harvested_repo(&store, "acme/rerun-distill").await;
    // Make blob_01 long (> 8000 chars) so Distiller enters yellow zone and invokes LLM
    store
        .upsert_blob(
            "acme/rerun-distill",
            "blob_01_promessa_readme",
            &"Long architectural prose line for yellow distillation routing.\n".repeat(200),
        )
        .await
        .unwrap();
    run_distillation_for_repo(
        &store,
        &MockLlmPort::default(),
        matrix.binding_for(StageModelSlot::Distiller).unwrap(),
        &ov,
        "acme/rerun-distill",
    )
    .await
    .unwrap();
    let refresh_llm = Arc::new(MockLlmPort::default());
    let orch_refresh = AnthropophagyOrchestrator::new(
        store.clone(),
        cfg.clone(),
        harvester.clone(),
        radar.clone(),
        refresh_llm.clone(),
        Arc::new(RecordingEventSink::default()),
    );
    orch_refresh
        .execute_run(
            "run_refresh_distill".to_string(),
            BatchRunRequestDto {
                project_names: vec!["acme/rerun-distill".to_string()],
                target_stage: RunTargetStage::ReRunStageOnly,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
    let refresh_slots = refresh_llm.seen_slots.lock().unwrap().clone();
    assert!(refresh_slots.contains(&StageModelSlot::Distiller));
    assert!(!refresh_slots.contains(&StageModelSlot::LensProductUx));

    // 5. estimate_batch_cost honors Gate 1 pause and zero USD for ExplicitLocal slots
    store
        .upsert_repo_intake(
            "acme/est-local",
            "https://github.com/acme/est-local",
            "batch_est_local",
            &[],
            None,
        )
        .await
        .unwrap();
    let mut local_matrix = StageModelMatrixDto::default();
    for b in &mut local_matrix.bindings {
        b.mode = StageExecutionMode::ExplicitLocal;
    }
    cfg.save_stage_models(&local_matrix).unwrap();
    let est_local = orch_refresh
        .estimate_batch_cost(&BatchRunRequestDto {
            batch_id: Some("batch_est_local".to_string()),
            target_stage: RunTargetStage::FullToVerdict,
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(est_local.estimated_input_tokens, 2_500);
    assert_eq!(est_local.estimated_max_cost_usd, 0.0);

    // 6. Total Swarm failure via execute_run increments retry_count by +1 (not +2)
    seed_harvested_repo(&store, "acme/swarm-fail").await;
    run_distillation_for_repo(
        &store,
        &MockLlmPort::default(),
        matrix.binding_for(StageModelSlot::Distiller).unwrap(),
        &ov,
        "acme/swarm-fail",
    )
    .await
    .unwrap();
    let orch_fail = AnthropophagyOrchestrator::new(
        store.clone(),
        cfg,
        harvester,
        radar,
        Arc::new(MockLlmPort {
            fail_all_lenses: true,
            ..Default::default()
        }),
        Arc::new(RecordingEventSink::default()),
    );
    let fail_run = orch_fail
        .execute_run(
            "run_swarm_retry".to_string(),
            BatchRunRequestDto {
                project_names: vec!["acme/swarm-fail".to_string()],
                target_stage: RunTargetStage::UpToSwarm,
                ..Default::default()
            },
            Arc::new(AtomicBool::new(false)),
        )
        .await
        .unwrap();
    assert_eq!(fail_run.repos_failed, 1);
    let fail_dossier = store
        .get_dossier("acme/swarm-fail", &ScoringWeightsDto::default())
        .await
        .unwrap();
    assert_eq!(fail_dossier.solution.pipeline_status, PipelineStatus::StageError);
    assert_eq!(fail_dossier.solution.retry_count, 1);

    // 7. SkillLibrary swarm prompt carries Content/Skill directive
    let (sys_skill, _) = lens_prompts_for_repo_kind(
        "architecture",
        &ov,
        "acme/skills-repo",
        RepoKind::SkillLibrary,
        None,
        "pkg",
    );
    assert!(sys_skill.contains("SkillLibrary/ContentRepo"));
}
