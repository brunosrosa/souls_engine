//! Handler for `GET /v1/models` OpenAI-compatible endpoint.
//!
//! Exposes registered and active model arms from `model_registry`.
//! Seeds canonical local models if the database is in cold-start state.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Json};
use serde::{Deserialize, Serialize};
use tracing::info;

use souls_model_router::priors::{
    ensure_router_tables, fetch_active_models, upsert_model, ModelRecord,
};

use crate::state::AppState;

/// OpenAI model item representation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelItem {
    pub id: String,
    pub object: &'static str,
    pub created: i64,
    pub owned_by: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_context_window: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vram_base_mb: Option<u32>,
}

/// OpenAI list models response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelsListResponse {
    pub object: &'static str,
    pub data: Vec<ModelItem>,
}

/// Seeds canonical local and frontier cloud models into SQLite model_registry.
pub async fn ensure_canonical_models_seeded(
    pool: &sqlx::Pool<sqlx::Sqlite>,
) -> Result<(), souls_model_router::error::RouterError> {
    ensure_router_tables(pool).await?;

    // Always sync physical GGUFs from LocalModelInventory so newly added local models appear immediately
    let inventory = souls_llm_local_arena::LocalModelInventory::scan();
    for item in inventory.list_models() {
        let vram = if item.is_gpu_accelerated { item.size_mb as u32 } else { 0 };
        let tags_json = serde_json::to_string(&item.tags).unwrap_or_else(|_| "[\"general\"]".to_string());
        let _ = upsert_model(
            pool,
            &ModelRecord {
                model_id: item.model_id.clone(),
                provider_type: "LOCAL".to_string(),
                vram_base_mb: vram,
                kv_cache_cost_per_k: if item.is_gpu_accelerated { 80 } else { 0 },
                max_context_window: item.context_window,
                specialty_tags: tags_json,
                score_lmarena: if item.tier.contains("Tier 1") { 1350 } else { 1100 },
                cost_input_per_m: 0.0,
                cost_output_per_m: 0.0,
                is_active: true,
                ema_latency_ms: if item.is_gpu_accelerated { 120 } else { 30 },
                success_rate_ema: 1.0,
            },
        )
        .await;
    }

    let active = fetch_active_models(pool).await?;
    if active.len() >= 25 {
        return Ok(());
    }

    info!("Cold-start or sparse registry detected in model_registry: seeding canonical local and cloud frontier arms.");

    // 1. Seed base generic arms
    let _ = upsert_model(
        pool,
        &ModelRecord {
            model_id: "tier0_onnx_cpu".to_string(),
            provider_type: "LOCAL".to_string(),
            vram_base_mb: 0,
            kv_cache_cost_per_k: 0,
            max_context_window: 8192,
            specialty_tags: "[\"triage\", \"classifier\"]".to_string(),
            score_lmarena: 1000,
            cost_input_per_m: 0.0,
            cost_output_per_m: 0.0,
            is_active: true,
            ema_latency_ms: 25,
            success_rate_ema: 1.0,
        },
    )
    .await;

    let _ = upsert_model(
        pool,
        &ModelRecord {
            model_id: "tier05_llama_cpu".to_string(),
            provider_type: "LOCAL".to_string(),
            vram_base_mb: 0,
            kv_cache_cost_per_k: 0,
            max_context_window: 8192,
            specialty_tags: "[\"probing\", \"entropy\"]".to_string(),
            score_lmarena: 1100,
            cost_input_per_m: 0.0,
            cost_output_per_m: 0.0,
            is_active: true,
            ema_latency_ms: 80,
            success_rate_ema: 1.0,
        },
    )
    .await;

    let _ = upsert_model(
        pool,
        &ModelRecord {
            model_id: "tier1_qwen_coder_gpu".to_string(),
            provider_type: "LOCAL".to_string(),
            vram_base_mb: 1700,
            kv_cache_cost_per_k: 80,
            max_context_window: 16000,
            specialty_tags: "[\"generation\", \"code\"]".to_string(),
            score_lmarena: 1250,
            cost_input_per_m: 0.0,
            cost_output_per_m: 0.0,
            is_active: true,
            ema_latency_ms: 150,
            success_rate_ema: 1.0,
        },
    )
    .await;

    // 2. Seed canonical frontier cloud models
    let frontier_providers = souls_model_router::cloud_provider::get_canonical_frontier_providers();
    for prov in frontier_providers {
        for m_spec in prov.models {
            let mut record = m_spec.to_model_record(&prov.provider);
            record.is_active = record.is_auth_available();
            let _ = upsert_model(pool, &record).await;
        }
    }

    Ok(())
}

/// Synchronizes subscription CLI arms (`cli/agy`, `cli/claude`, `cli/codex`), `:free` Cloud arms,
/// and authenticated Cloud gateway flags on production daemon startup.
pub async fn sync_cost_ladder_arms(
    pool: &sqlx::Pool<sqlx::Sqlite>,
    hermes_root: &std::path::Path,
) {
    // 1. Register installed subscription CLIs (Cost Ladder Rung 2)
    let clis = souls_core::harness::detect_installed_clis().await;
    for cli in clis {
        let model_id = format!("cli/{}", cli.binary_name);
        let _ = upsert_model(
            pool,
            &ModelRecord {
                model_id,
                provider_type: "CLOUD".to_string(),
                vram_base_mb: 0,
                kv_cache_cost_per_k: 0,
                max_context_window: 128_000,
                specialty_tags: r#"["subscription_cli","agentic","code","reasoning","mcp_tools"]"#.to_string(),
                score_lmarena: 1360,
                cost_input_per_m: 0.0,
                cost_output_per_m: 0.0,
                is_active: cli.is_installed,
                ema_latency_ms: 450,
                success_rate_ema: 0.99,
            },
        )
        .await;
    }

    // 2. Inspect Hermes Customs credentials and sync authenticated Cloud / :free arms
    let customs = crate::profiles::inspect_hermes_customs_with_options(hermes_root, true).await;
    let nous_active = !customs.nous_needs_reauth;
    if nous_active {
        std::env::set_var("SOULS_NOUS_OAUTH_ACTIVE", "1");
    } else {
        std::env::remove_var("SOULS_NOUS_OAUTH_ACTIVE");
    }

    let openrouter_active = customs.active_gateway_ids.iter().any(|g| g == "openrouter");
    let deepseek_active = customs.active_gateway_ids.iter().any(|g| g == "deepseek");

    let extra_ladder_arms = [
        (
            "nous/tencent/hy4-flash:free",
            128_000u32,
            r#"["fast","code","free"]"#,
            1310u32,
            0.0f64,
            0.0f64,
            nous_active,
        ),
        (
            "nous/stepfun/step-3.7-flash:free",
            128_000u32,
            r#"["fast","reasoning","free"]"#,
            1320u32,
            0.0f64,
            0.0f64,
            nous_active,
        ),
        (
            "nous/upstage/solar-mini4:free",
            128_000u32,
            r#"["fast","general","free"]"#,
            1280u32,
            0.0f64,
            0.0f64,
            nous_active,
        ),
        (
            "nous/deepseek/deepseek-chat",
            64_000u32,
            r#"["code","agentic"]"#,
            1350u32,
            0.27f64,
            1.10f64,
            nous_active,
        ),
        (
            "openrouter/qwen/qwen3-coder:free",
            131_072u32,
            r#"["code","mcp_tools","free"]"#,
            1330u32,
            0.0f64,
            0.0f64,
            openrouter_active,
        ),
        (
            "openrouter/stepfun/step-3.5-flash:free",
            128_000u32,
            r#"["fast","reasoning","free"]"#,
            1290u32,
            0.0f64,
            0.0f64,
            openrouter_active,
        ),
        (
            "deepseek-chat",
            64_000u32,
            r#"["code","agentic"]"#,
            1340u32,
            0.27f64,
            1.10f64,
            deepseek_active,
        ),
        (
            "nous/deephermes-3-llama-3-8b-preview",
            131_072u32,
            r#"["reasoning","fast"]"#,
            1220u32,
            0.15f64,
            0.30f64,
            nous_active,
        ),
    ];

    for (model_id, ctx, tags, score, cin, cout, is_active) in extra_ladder_arms {
        let _ = upsert_model(
            pool,
            &ModelRecord {
                model_id: model_id.to_string(),
                provider_type: "CLOUD".to_string(),
                vram_base_mb: 0,
                kv_cache_cost_per_k: 0,
                max_context_window: ctx,
                specialty_tags: tags.to_string(),
                score_lmarena: score,
                cost_input_per_m: cin,
                cost_output_per_m: cout,
                is_active,
                ema_latency_ms: 380,
                success_rate_ema: 0.99,
            },
        )
        .await;
    }

    // Normalize any stale cold-start latency spikes (> 3000ms) on local silicon arms
    let _ = sqlx::query(
        "UPDATE model_registry SET ema_latency_ms = 250 WHERE provider_type = 'LOCAL' AND ema_latency_ms > 3000",
    )
    .execute(pool)
    .await;
}

/// GET /v1/models handler.
pub async fn models_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let pool = state.memory.pool();

    if let Err(e) = ensure_canonical_models_seeded(&pool).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({
                "error": {
                    "message": format!("Failed to ensure models: {e}"),
                    "type": "server_error"
                }
            })),
        );
    }

    let records = match fetch_active_models(&pool).await {
        Ok(m) => m,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": {
                        "message": format!("Failed to fetch models: {e}"),
                        "type": "server_error"
                    }
                })),
            );
        }
    };

    let mut items: Vec<ModelItem> = records
        .into_iter()
        .map(|r| ModelItem {
            id: r.model_id,
            object: "model",
            created: 1700000000,
            owned_by: "souls_engine",
            provider_type: Some(r.provider_type),
            max_context_window: Some(r.max_context_window),
            vram_base_mb: Some(r.vram_base_mb),
        })
        .collect();

    if !items.iter().any(|m| m.id == "souls/auto-worker") {
        items.insert(
            0,
            ModelItem {
                id: "souls/auto-worker".to_string(),
                object: "model",
                created: 1700000000,
                owned_by: "souls_engine",
                provider_type: Some("LOCAL".to_string()),
                max_context_window: Some(32_768),
                vram_base_mb: Some(0),
            },
        );
    }

    for moa_id in crate::moa_local::list_local_moa_virtual_model_ids(&crate::resolve_data_dir()) {
        if !items.iter().any(|m| m.id == moa_id) {
            items.push(ModelItem {
                id: moa_id,
                object: "model",
                created: 1700000000,
                owned_by: "souls_engine",
                provider_type: Some("LOCAL".to_string()),
                max_context_window: Some(16_384),
                vram_base_mb: Some(0),
            });
        }
    }

    (
        StatusCode::OK,
        Json(serde_json::to_value(ModelsListResponse {
            object: "list",
            data: items,
        }).unwrap()),
    )
}
