//! # cloud_arena_tests.rs — Testes de Integração e Domínio da Cloud Arena

use souls_llm_cloud_arena::{
    analytics::{
        calculate_pareto_evaluations, compute_blended_cost, compute_composite_score,
        compute_roi_index, EvaluationCandidate,
    },
    canonical::CanonicalResolver,
    domain::{
        BenchmarkSnapshot, CanonicalModel, DailyEvaluation, ParetoTag, PricingTelemetrySnapshot,
        TaskProfileKind,
    },
    report::generate_markdown_report,
    storage::{run_migrations, CloudArenaRepository},
    CloudArenaConfig, CloudArenaCoordinator,
};
use sqlx::sqlite::SqlitePoolOptions;

#[tokio::test]
async fn test_sqlite_strict_migrations_and_repository() {
    let pool = SqlitePoolOptions::new()
        .connect("sqlite::memory:")
        .await
        .expect("Falha ao abrir SQLite em memória");

    run_migrations(&pool)
        .await
        .expect("Falha ao executar migrations STRICT");

    let repo = CloudArenaRepository::new(pool);

    let model = CanonicalModel {
        id: "claude-3-7-sonnet".to_string(),
        display_name: "Claude 3.7 Sonnet".to_string(),
        family: "Claude".to_string(),
        developer: "Anthropic".to_string(),
        context_window: 200_000,
        supports_tools: true,
        supports_structured_outputs: true,
        supports_caching: true,
        is_multimodal: true,
        is_open_weight: false,
        is_moderated: false,
        zdr_available: false,
        released_at: None,
        created_at: "2026-10-12T00:00:00Z".to_string(),
    };

    repo.upsert_canonical_model(&model)
        .await
        .expect("Falha ao inserir modelo canônico");

    repo.upsert_model_alias("anthropic/claude-3-7-sonnet", "claude-3-7-sonnet", "openrouter")
        .await
        .expect("Falha ao inserir alias");

    let pricing = PricingTelemetrySnapshot {
        canonical_id: "claude-3-7-sonnet".to_string(),
        source: "nous_portal".to_string(),
        prompt_price_per_m: 3.40,
        completion_price_per_m: 15.00,
        cache_read_price_per_m: 0.35,
        cache_write_price_per_m: 3.75,
        original_prompt_price_per_m: None,
        original_completion_price_per_m: None,
        discount_pct: None,
        ttft_ms: Some(400.0),
        throughput_tps: Some(70.0),
        recorded_at: "2026-10-12".to_string(),
    };

    repo.record_pricing_snapshot(&pricing)
        .await
        .expect("Falha ao registrar snapshot de preço");

    let bench = BenchmarkSnapshot {
        canonical_id: "claude-3-7-sonnet".to_string(),
        general_elo: Some(1380.0),
        coding_elo: Some(1420.0),
        hard_prompts_elo: Some(1395.0),
        bfcl_score: Some(95.5),
        ifeval_score: Some(93.8),
        gpqa_score: Some(74.2),
        vqa_multimodal_score: Some(94.0),
        recorded_at: "2026-10-12".to_string(),
    };

    repo.record_benchmark_snapshot(&bench)
        .await
        .expect("Falha ao registrar snapshot de benchmark");

    let aliases = repo.get_model_aliases().await.expect("Falha ao ler aliases");
    assert_eq!(aliases.len(), 1);
    assert_eq!(aliases[0].0, "anthropic/claude-3-7-sonnet");
}

#[test]
fn test_resolver_canonical_behavior() {
    let resolver = CanonicalResolver::new();
    assert_eq!(resolver.resolve("~anthropic/claude-sonnet-5.5"), "anthropic/claude-sonnet-5.5");
    assert_eq!(resolver.resolve("anthropic/claude-sonnet-5.5:beta"), "anthropic/claude-sonnet-5.5");
    assert_eq!(resolver.resolve("gemini-4-argon-high"), "google/gemini-4-argon");
    assert_eq!(resolver.resolve("~openai/gpt-astra-latest"), "openai/gpt-6-astra");
}

#[test]
fn test_scoring_and_blended_cost_across_5_profiles() {
    let bench = BenchmarkSnapshot {
        canonical_id: "claude-3-7-sonnet".to_string(),
        general_elo: Some(1380.0),
        coding_elo: Some(1420.0),
        hard_prompts_elo: Some(1395.0),
        bfcl_score: Some(95.5),
        ifeval_score: Some(93.8),
        gpqa_score: Some(74.2),
        vqa_multimodal_score: Some(94.0),
        recorded_at: "2026-10-12".to_string(),
    };

    let price = PricingTelemetrySnapshot {
        canonical_id: "claude-3-7-sonnet".to_string(),
        source: "nous_portal".to_string(),
        prompt_price_per_m: 3.40,
        completion_price_per_m: 15.00,
        cache_read_price_per_m: 0.35,
        cache_write_price_per_m: 3.75,
        original_prompt_price_per_m: None,
        original_completion_price_per_m: None,
        discount_pct: None,
        ttft_ms: Some(400.0),
        throughput_tps: Some(72.0),
        recorded_at: "2026-10-12".to_string(),
    };

    for &profile in TaskProfileKind::all() {
        let score = compute_composite_score(&bench, &price, profile);
        let cost = compute_blended_cost(&price, profile);
        let roi = compute_roi_index(score, cost);

        assert!(
            (60.0..=100.0).contains(&score),
            "Score fora da faixa: {}",
            score
        );
        assert!(cost > 0.5 && cost < 10.0, "Custo fora da faixa: {}", cost);
        assert!(roi > 20.0 && roi < 100.0, "ROI fora da faixa: {}", roi);
    }
}

#[test]
fn test_pareto_dominance_matrix() {
    let candidates = vec![
        EvaluationCandidate {
            canonical_id: "claude-3-7-sonnet".to_string(),
            composite_score: 95.0,
            blended_cost: 3.40,
            roi_index: 38.0,
            is_verified: true,
            is_eligible: true,
        },
        EvaluationCandidate {
            canonical_id: "deepseek-v3".to_string(),
            composite_score: 88.0,
            blended_cost: 0.28,
            roi_index: 75.0,
            is_verified: true,
            is_eligible: true,
        },
        EvaluationCandidate {
            canonical_id: "qwen-2.5-coder-32b".to_string(),
            composite_score: 82.0,
            blended_cost: 0.18,
            roi_index: 70.0,
            is_verified: true,
            is_eligible: true,
        },
        EvaluationCandidate {
            canonical_id: "outclassed-model".to_string(),
            composite_score: 80.0,
            blended_cost: 4.00,
            roi_index: 30.0,
            is_verified: true,
            is_eligible: true,
        },
        EvaluationCandidate {
            canonical_id: "unverified-flash".to_string(),
            composite_score: 85.0,
            blended_cost: 0.02,
            roi_index: 83.0,
            is_verified: false,
            is_eligible: true,
        },
    ];

    let evals = calculate_pareto_evaluations(&candidates, TaskProfileKind::Coding, "2026-10-12");

    let claude = evals.iter().find(|e| e.canonical_id == "claude-3-7-sonnet").unwrap();
    assert!(claude.is_pareto_optimal);
    assert_eq!(claude.pareto_tag, ParetoTag::Leader);

    let deepseek = evals.iter().find(|e| e.canonical_id == "deepseek-v3").unwrap();
    assert!(deepseek.is_pareto_optimal);
    assert_eq!(deepseek.pareto_tag, ParetoTag::BestValue);

    let qwen = evals.iter().find(|e| e.canonical_id == "qwen-2.5-coder-32b").unwrap();
    assert!(qwen.is_pareto_optimal);
    assert_eq!(qwen.pareto_tag, ParetoTag::UltraLowCost);

    let outclassed = evals.iter().find(|e| e.canonical_id == "outclassed-model").unwrap();
    assert!(!outclassed.is_pareto_optimal);
    assert_eq!(outclassed.pareto_tag, ParetoTag::Dominated);

    let unverified = evals.iter().find(|e| e.canonical_id == "unverified-flash").unwrap();
    assert!(!unverified.is_pareto_optimal);
    assert_eq!(unverified.pareto_tag, ParetoTag::Estimated);
}

#[test]
fn test_profile_eligibility_and_nine_profiles() {
    assert_eq!(TaskProfileKind::all().len(), 9);
    assert_eq!(TaskProfileKind::from_str_lossy("orchestrator"), Some(TaskProfileKind::Executive));
    assert_eq!(TaskProfileKind::from_str_lossy("maestro"), Some(TaskProfileKind::Executive));
    assert_eq!(TaskProfileKind::from_str_lossy("research"), Some(TaskProfileKind::Research));
    assert_eq!(TaskProfileKind::from_str_lossy("security"), Some(TaskProfileKind::Security));
    assert_eq!(TaskProfileKind::from_str_lossy("curation"), Some(TaskProfileKind::Curation));

    let embed_model = CanonicalModel {
        id: "sentence-transformers/all-minilm-l12-v2".to_string(),
        display_name: "MiniLM".to_string(),
        family: "minilm".to_string(),
        developer: "sentence-transformers".to_string(),
        context_window: 512,
        supports_tools: false,
        supports_structured_outputs: false,
        supports_caching: false,
        is_multimodal: false,
        is_open_weight: false,
        is_moderated: false,
        zdr_available: false,
        released_at: None,
        created_at: "2026-11-17".to_string(),
    };
    assert!(!embed_model.is_generative_llm());
    assert!(!embed_model.is_eligible_for_profile(TaskProfileKind::Fast));
    assert!(!embed_model.is_eligible_for_profile(TaskProfileKind::Executive));

    let text_only = CanonicalModel {
        id: "deepseek/deepseek-chat".to_string(),
        display_name: "DeepSeek Chat".to_string(),
        family: "deepseek".to_string(),
        developer: "deepseek".to_string(),
        context_window: 163_840,
        supports_tools: true,
        supports_structured_outputs: true,
        supports_caching: true,
        is_multimodal: false,
        is_open_weight: false,
        is_moderated: false,
        zdr_available: false,
        released_at: None,
        created_at: "2026-11-17".to_string(),
    };
    assert!(text_only.is_eligible_for_profile(TaskProfileKind::Executive));
    assert!(text_only.is_eligible_for_profile(TaskProfileKind::Coding));
    assert!(!text_only.is_eligible_for_profile(TaskProfileKind::Design));
    assert!(!text_only.is_eligible_for_profile(TaskProfileKind::Research));
}

#[tokio::test]
async fn test_full_coordinator_pipeline_in_memory() {
    let pool = SqlitePoolOptions::new()
        .connect("sqlite::memory:")
        .await
        .expect("Falha ao abrir SQLite");

    let config = CloudArenaConfig {
        database_path: std::path::PathBuf::from(":memory:"),
        nous_api_key: None,
        openrouter_api_key: None,
        nous_base_url: "https://invalid-host-mock.internal/v1".to_string(),
        openrouter_base_url: "https://invalid-host-mock.internal/api/v1".to_string(),
        request_timeout_secs: 1,
    };

    let coordinator = CloudArenaCoordinator::from_pool(config, pool);

    let outcome = coordinator
        .force_sync(Some("2026-10-12"))
        .await
        .expect("Falha no pipeline de sincronização com fallback gracioso");

    assert!(outcome.models_synced >= 10);
    assert!(outcome.benchmark_snapshots >= 10);
    assert!(outcome.evaluations_calculated >= 90);

    let champions = coordinator
        .get_all_champions(Some("2026-10-12"))
        .await
        .expect("Falha ao obter campeões");

    assert_eq!(champions.len(), 9);
    let exec = champions.iter().find(|c| c.profile == TaskProfileKind::Executive).unwrap();
    assert!(exec.quality_leader.is_some());
    assert!(exec.best_value.is_some());
    assert!(exec.ultra_low_cost.is_some());

    let report = generate_markdown_report("2026-10-12", &champions);
    assert!(report.contains("Executive / Master Brain (Maestro)"));
    assert!(report.contains("Autonomous Coding & SWE"));
    assert!(report.contains("Design & Multimodal UI"));
    assert!(report.contains("Research & Deep Synthesis"));
    assert!(report.contains("Security & Code Audit"));
    assert!(report.contains("Technical Writing & Obsidian Curator"));
    assert!(report.contains("Líder (Qualidade)"));
}

#[test]
fn test_foreign_key_protection_against_unknown_models() {
    let resolver = CanonicalResolver::new();

    // Modelos conhecidos resolvem perfeitamente
    assert_eq!(resolver.try_resolve("~anthropic/claude-sonnet-5.5"), Some("anthropic/claude-sonnet-5.5".to_string()));
    assert_eq!(resolver.try_resolve("gemini-4-argon-high"), Some("google/gemini-4-argon".to_string()));
    assert_eq!(resolver.try_resolve("~openai/gpt-astra-latest"), Some("openai/gpt-6-astra".to_string()));

    // Modelos desconhecidos fora da arena retornam None para blindar FK SQLite
    assert_eq!(resolver.try_resolve("random-provider/some-random-unknown-model"), None);
    assert_eq!(resolver.try_resolve("mistralai/mistral-large-2407"), None);
    assert_eq!(resolver.try_resolve("cohere/command-r-plus"), None);
}

#[test]
fn test_universal_cloud_gateway_canonical_resolution() {
    let resolver = CanonicalResolver::new();

    // DeepSeek V3 & R1
    assert_eq!(resolver.resolve("deepseek-chat"), "deepseek/deepseek-chat");
    assert_eq!(resolver.resolve("deepseek-v3"), "deepseek/deepseek-chat");
    assert_eq!(resolver.resolve("deepseek-ai/deepseek-v3"), "deepseek/deepseek-chat");
    assert_eq!(resolver.resolve("deepseek-reasoner"), "deepseek/deepseek-reasoner");
    assert_eq!(resolver.resolve("deepseek-r1"), "deepseek/deepseek-reasoner");

    // Groq & Cerebras Llama 3.3 70B
    assert_eq!(resolver.resolve("groq/llama-3.3-70b-versatile"), "meta/llama-3.3-70b-instruct");
    assert_eq!(resolver.resolve("cerebras/llama3.3-70b"), "meta/llama-3.3-70b-instruct");
    assert_eq!(resolver.resolve("together/meta-llama/Llama-3.3-70B-Instruct-Turbo"), "meta/llama-3.3-70b-instruct");

    // Bedrock & Azure
    assert_eq!(resolver.resolve("bedrock/anthropic.claude-3-5-sonnet"), "anthropic/claude-3.5-sonnet");
    assert_eq!(resolver.resolve("azure/gpt-4o"), "openai/gpt-4o");
}

#[test]
fn test_variant_and_free_preservation_in_resolver() {
    let mut resolver = CanonicalResolver::new();
    resolver.register_canonical("openai/gpt-6.1-sol");
    resolver.register_canonical("openai/gpt-6.1-sol-pro");
    resolver.register_canonical("openai/gpt-sol-latest");
    resolver.register_canonical("deepseek/deepseek-v4-pro");
    resolver.register_canonical("deepseek/deepseek-v4.1-flash");
    resolver.register_canonical("qwen/qwen4-max");
    resolver.register_canonical("qwen/qwen4-max:free");

    assert_eq!(resolver.resolve("openai/gpt-6.1-sol"), "openai/gpt-6.1-sol");
    assert_eq!(resolver.resolve("openai/gpt-6.1-sol-pro"), "openai/gpt-6.1-sol-pro");
    assert_eq!(resolver.resolve("openai/gpt-sol-latest"), "openai/gpt-sol-latest");
    assert_eq!(resolver.resolve("deepseek/deepseek-v4-pro"), "deepseek/deepseek-v4-pro");
    assert_eq!(resolver.resolve("deepseek/deepseek-v4.1-flash"), "deepseek/deepseek-v4.1-flash");

    // :free nunca colapsa para o modelo pago
    assert_eq!(resolver.resolve("qwen/qwen4-max:free"), "qwen/qwen4-max:free");
    assert_eq!(resolver.resolve("inclusionai/ling-3.2-flash:free"), "inclusionai/ling-3.2-flash:free");
    assert_eq!(resolver.try_resolve("qwen/qwen4-max:free"), Some("qwen/qwen4-max:free".to_string()));
    assert_eq!(resolver.try_resolve("unregistered/model:free"), None);
}

#[tokio::test]
async fn test_hermes_usage_ledger_ddl_daily_eval_idempotency_and_canonical_provider() {
    let pool = SqlitePoolOptions::new()
        .connect("sqlite::memory:")
        .await
        .expect("Falha ao abrir SQLite em memória");

    run_migrations(&pool).await.expect("Falha nas migrations");
    let repo = CloudArenaRepository::new(pool.clone());

    // Verifica criação da tabela STRICT hermes_usage_ledger
    sqlx::query(
        r#"
        INSERT INTO hermes_usage_ledger (
            usage_key, session_id, profile_name, source_channel, model_id, canonical_id,
            billing_provider, task_kind, api_call_count, input_tokens, output_tokens,
            cache_read_tokens, cache_write_tokens, reasoning_tokens,
            hermes_reported_cost_usd, computed_cost_usd, cache_saved_usd,
            first_seen_ts, last_seen_ts, synced_at
        ) VALUES (
            'default::s1::deepseek/deepseek-chat::nous::', 's1', 'default', 'desktop',
            'deepseek/deepseek-chat', 'deepseek/deepseek-chat', 'nous', '',
            3, 12000, 1500, 8000, 0, 0, 0.0, 0.0042, 0.0018, 1791000000.0, 1791000100.0, '2026-11-20T00:00:00Z'
        )
        "#,
    )
    .execute(&pool)
    .await
    .expect("Tabela hermes_usage_ledger deve aceitar registros STRICT");

    // Idempotência de daily_evaluations sem duplicação
    let model = CanonicalModel {
        id: "openai/gpt-6.1-sol-pro".to_string(),
        display_name: "OpenAI: GPT-6.1 Sol Pro".to_string(),
        family: "gpt".to_string(),
        developer: "openai".to_string(),
        context_window: 1_050_000,
        supports_tools: true,
        supports_structured_outputs: true,
        supports_caching: true,
        is_multimodal: true,
        is_open_weight: false,
        is_moderated: false,
        zdr_available: false,
        released_at: Some(1795132800),
        created_at: "2026-11-20T00:00:00Z".to_string(),
    };
    repo.upsert_canonical_model(&model).await.unwrap();
    repo.record_pricing_snapshot(&PricingTelemetrySnapshot {
        canonical_id: model.id.clone(),
        source: "nous_portal".to_string(),
        prompt_price_per_m: 2.0,
        completion_price_per_m: 10.0,
        cache_read_price_per_m: 0.2,
        cache_write_price_per_m: 2.5,
        original_prompt_price_per_m: None,
        original_completion_price_per_m: None,
        discount_pct: None,
        ttft_ms: Some(400.0),
        throughput_tps: Some(85.0),
        recorded_at: "2026-11-20".to_string(),
    })
    .await
    .unwrap();

    let eval1 = DailyEvaluation {
        canonical_id: model.id.clone(),
        evaluation_date: "2026-11-20".to_string(),
        profile_task: TaskProfileKind::Executive,
        composite_score: 88.5,
        task_blended_cost: 2.40,
        roi_index: 40.0,
        is_pareto_optimal: true,
        pareto_tag: ParetoTag::Leader,
    };
    repo.record_daily_evaluation(&eval1).await.unwrap();
    repo.record_daily_evaluation(&DailyEvaluation {
        composite_score: 90.0,
        ..eval1.clone()
    })
    .await
    .unwrap();

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM daily_evaluations WHERE canonical_id = ?")
        .bind(&model.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count.0, 1, "Índice único deve impedir duplicação diária");

    // Champion provider deve ser slug canônico do Hermes ("nous", nunca "nous_portal")
    let report = repo.get_champions(TaskProfileKind::Executive, "2026-11-20").await.unwrap();
    let leader = report.quality_leader.expect("Leader esperado");
    assert_eq!(leader.provider, "nous");
}

#[tokio::test]
async fn test_sync_ingests_free_and_openrouter_exclusive_models() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    let server_handle = tokio::spawn(async move {
        for _ in 0..2 {
            if let Ok((mut socket, _)) = listener.accept().await {
                let mut buf = [0u8; 4096];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let body = if req.contains("GET /nous/models") {
                    serde_json::json!({
                        "data": [
                            {
                                "id": "meituan/longcat-2.5:free",
                                "name": "LongCat-2.5:Free",
                                "context_length": 1048576,
                                "supported_parameters": ["tools", "response_format"],
                                "pricing": {"prompt": "0", "completion": "0"}
                            },
                            {
                                "id": "openai/gpt-6.1-sol-pro",
                                "name": "OpenAI: GPT-6.1 Sol Pro",
                                "context_length": 1050000,
                                "supported_parameters": ["tools", "response_format"],
                                "pricing": {"prompt": "0.000002", "completion": "0.00001"}
                            }
                        ]
                    })
                    .to_string()
                } else {
                    serde_json::json!({
                        "data": [
                            {
                                "id": "openai/gpt-6.1-sol-pro",
                                "name": "OpenAI: GPT-6.1 Sol Pro",
                                "context_length": 1050000,
                                "supported_parameters": ["tools", "response_format"],
                                "pricing": {"prompt": "0.0000021", "completion": "0.00001"}
                            },
                            {
                                "id": "openai/gpt-6.1-sol-pro:batch",
                                "name": "OpenAI: GPT-6.1 Sol Pro (batch)",
                                "context_length": 1050000,
                                "pricing": {"prompt": "0.000001", "completion": "0.000005"}
                            },
                            {
                                "id": "exclusive-lab/or-only-pro",
                                "name": "Exclusive Lab: OR Only Pro",
                                "context_length": 200000,
                                "supported_parameters": ["tools", "response_format"],
                                "pricing": {"prompt": "0.000001", "completion": "0.000003"}
                            },
                            {
                                "id": "exclusive-lab/or-free-chat:free",
                                "name": "Exclusive Lab: Free Chat (free)",
                                "context_length": 128000,
                                "supported_parameters": ["tools"],
                                "pricing": {"prompt": "0", "completion": "0"}
                            }
                        ]
                    })
                    .to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            }
        }
    });

    let pool = SqlitePoolOptions::new().connect("sqlite::memory:").await.unwrap();
    let config = CloudArenaConfig {
        database_path: std::path::PathBuf::from(":memory:"),
        nous_api_key: None,
        openrouter_api_key: None,
        nous_base_url: format!("http://{}/nous", addr),
        openrouter_base_url: format!("http://{}/or", addr),
        request_timeout_secs: 5,
    };

    let coordinator = CloudArenaCoordinator::from_pool(config, pool.clone());
    let outcome = coordinator.force_sync(Some("2026-11-20")).await.unwrap();
    server_handle.abort();

    assert_eq!(outcome.models_synced, 4, "Deve incluir Nous (:free + Pro) + 2 exclusivos OpenRouter");

    let ids: Vec<(String,)> = sqlx::query_as("SELECT id FROM canonical_models ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();
    let id_list: Vec<String> = ids.into_iter().map(|r| r.0).collect();
    assert!(id_list.contains(&"meituan/longcat-2.5:free".to_string()));
    assert!(id_list.contains(&"openai/gpt-6.1-sol-pro".to_string()));
    assert!(id_list.contains(&"exclusive-lab/or-only-pro".to_string()));
    assert!(id_list.contains(&"exclusive-lab/or-free-chat:free".to_string()));
    assert!(!id_list.contains(&"openai/gpt-6.1-sol-pro:batch".to_string()));
}
