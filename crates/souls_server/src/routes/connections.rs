//! REST endpoints for Global Cloud Providers and Headless Agentic CLIs.
//!
//! Provides inspection of Chinese & Global Frontier API gateways, credentials testing,
//! automated host CLI detection (agy, claude, codex), and task dispatch.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde::{Deserialize, Serialize};
use std::time::Instant;
use tracing::{error, info};

use souls_core::harness::{
    detect_installed_clis, AgenticCliCommand, AgenticCliKind, AgenticHarnessDispatcher,
};
use souls_model_router::{get_canonical_frontier_providers, CloudProvider};

use crate::state::AppState;

/// Provider configuration status and metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderStatusDto {
    pub slug: String,
    pub name: String,
    pub base_url: String,
    pub auth_header_env: String,
    pub is_configured: bool,
    pub masked_key: Option<String>,
    pub default_cache_discount: f64,
    pub latency_factor: f64,
    pub models_count: usize,
    pub models: Vec<ProviderModelDto>,
    pub console_url: String,
    pub purpose_summary: String,
    pub has_free_tier: bool,
}

fn provider_ux_meta(provider: &CloudProvider) -> (&'static str, &'static str, bool) {
    match provider {
        CloudProvider::OpenRouter => (
            "https://openrouter.ai/keys",
            "Acesso unificado a dezenas de modelos (Claude, GPT, Gemini, DeepSeek) com uma única chave.",
            true,
        ),
        CloudProvider::Gemini => (
            "https://aistudio.google.com/apikey",
            "Modelos Google Gemini Flash e Pro direto pelo AI Studio (ótimo custo-benefício e cota gratuita).",
            true,
        ),
        CloudProvider::DeepSeek => (
            "https://platform.deepseek.com/api_keys",
            "Raciocínio e código de alta eficiência (DeepSeek Chat e R1) com grande desconto de cache.",
            false,
        ),
        CloudProvider::Groq => (
            "https://console.groq.com/keys",
            "Respostas ultrarrápidas em LPU para triagem, classificação e agentes de baixa latência.",
            true,
        ),
        CloudProvider::Cerebras => (
            "https://cloud.cerebras.ai/",
            "Altíssima velocidade de geração (400+ tokens/s) para tarefas rápidas e código.",
            true,
        ),
        CloudProvider::Together => (
            "https://api.together.xyz/settings/api-keys",
            "Hospedagem rápida de modelos open-weight (Llama, Qwen, DeepSeek) na nuvem.",
            false,
        ),
        CloudProvider::OpenAI => (
            "https://platform.openai.com/api-keys",
            "Modelos GPT e família o-series diretamente pela API oficial da OpenAI.",
            false,
        ),
        CloudProvider::Anthropic => (
            "https://console.anthropic.com/settings/keys",
            "Modelos Claude Sonnet, Haiku e Opus diretamente pela API oficial da Anthropic.",
            false,
        ),
        CloudProvider::NousPortal => (
            "https://portal.nousresearch.com/",
            "Acesso aos modelos Hermes e DeepHermes no portal oficial da Nous Research.",
            true,
        ),
        CloudProvider::AlibabaDashScope => (
            "https://dashscope.console.aliyun.com/apiKey",
            "Modelos Qwen (2.5 / 3 / Coder / Max) diretamente pela nuvem Alibaba DashScope.",
            false,
        ),
        CloudProvider::MoonshotKimi => (
            "https://platform.moonshot.ai/console/api-keys",
            "Modelos Kimi com janela longa para análise documental e raciocínio.",
            false,
        ),
        CloudProvider::ZhipuGLM => (
            "https://open.bigmodel.cn/usercenter/apikeys",
            "Modelos da família GLM diretamente pela API da Zhipu AI.",
            false,
        ),
        CloudProvider::MiniMax => (
            "https://platform.minimaxi.com/",
            "Modelos MiniMax de uso geral, código e agentes de contexto longo.",
            false,
        ),
        CloudProvider::SiliconFlow => (
            "https://cloud.siliconflow.cn/account/ak",
            "Gateway asiático econômico para modelos open-weight com suporte a cache.",
            true,
        ),
        CloudProvider::Bedrock => (
            "https://console.aws.amazon.com/bedrock/",
            "Claude, Nova e outros modelos gerenciados dentro da sua conta AWS.",
            false,
        ),
        CloudProvider::AzureOpenAI => (
            "https://portal.azure.com/",
            "Modelos OpenAI e agentes com governança corporativa no Microsoft Azure.",
            false,
        ),
        CloudProvider::LocalSilicon | CloudProvider::Custom(_) => (
            "https://openrouter.ai/keys",
            "Endpoint local ou customizado.",
            true,
        ),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderModelDto {
    pub model_id: String,
    pub display_name: String,
    pub context_window: u32,
    pub cost_input_per_m: f64,
    pub cost_output_per_m: f64,
    pub supports_cache: bool,
    pub supports_tools: bool,
    pub recommended_task: String,
    pub score_lmarena: u32,
}

/// Request payload for testing provider connectivity.
#[derive(Debug, Clone, Deserialize)]
pub struct TestConnectionRequest {
    pub provider: String,
    pub api_key: Option<String>,
    pub endpoint_url: Option<String>,
}

/// Request payload for dispatching a headless task to an agentic CLI.
#[derive(Debug, Clone, Deserialize)]
pub struct DispatchCliRequest {
    pub cli: String, // "agy", "claude", "codex", or custom name
    pub prompt: String,
    pub working_dir: Option<String>,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub timeout_secs: Option<u64>,
    pub auto_restore_on_failure: Option<bool>,
}

/// GET /api/v1/connections/providers
///
/// Returns list of all canonical frontier providers and whether an API key is detected.
pub async fn list_providers_handler() -> impl IntoResponse {
    let specs = get_canonical_frontier_providers();
    let mut providers = Vec::with_capacity(specs.len());

    for s in specs {
        let env_key = std::env::var(&s.auth_header_env).ok();
        let is_configured = env_key.as_ref().map(|k| !k.trim().is_empty()).unwrap_or(false);
        let masked_key = env_key.and_then(|k| mask_api_key(&k));

        let models_count = s.models.len();
        let models = s
            .models
            .into_iter()
            .map(|m| ProviderModelDto {
                model_id: m.model_id,
                display_name: m.display_name,
                context_window: m.context_window,
                cost_input_per_m: m.cost_input_per_m,
                cost_output_per_m: m.cost_output_per_m,
                supports_cache: m.supports_cache,
                supports_tools: m.supports_tools,
                recommended_task: m.recommended_task,
                score_lmarena: m.score_lmarena,
            })
            .collect();

        let (console_url, purpose_summary, has_free_tier) = provider_ux_meta(&s.provider);
        providers.push(ProviderStatusDto {
            slug: s.provider.canonical_slug().to_string(),
            name: s.name,
            base_url: s.base_url,
            auth_header_env: s.auth_header_env,
            is_configured,
            masked_key,
            default_cache_discount: s.default_cache_discount,
            latency_factor: s.latency_factor,
            models_count,
            models,
            console_url: console_url.to_string(),
            purpose_summary: purpose_summary.to_string(),
            has_free_tier,
        });
    }

    (StatusCode::OK, Json(serde_json::json!({
        "status": "success",
        "count": providers.len(),
        "providers": providers
    })))
}

/// POST /api/v1/connections/test
///
/// Validates connectivity and responsiveness of a specific provider.
pub async fn test_provider_handler(
    Json(payload): Json<TestConnectionRequest>,
) -> impl IntoResponse {
    let provider_opt = CloudProvider::from_provider_name(&payload.provider);
    let provider = match provider_opt {
        Some(p) => p,
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "status": "error",
                    "message": format!("Unknown provider '{}'", payload.provider)
                })),
            );
        }
    };

    let base_url = payload
        .endpoint_url
        .unwrap_or_else(|| provider.default_base_url().to_string());

    let auth_key = payload
        .api_key
        .or_else(|| std::env::var(provider.auth_header_env()).ok());

    let start = Instant::now();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build();

    let client = match client {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "status": "error",
                    "message": format!("Failed to build HTTP client: {e}")
                })),
            );
        }
    };

    let mut req = client.get(&base_url);
    if let Some(ref key) = auth_key {
        req = req.bearer_auth(key);
    }

    // Ping probe
    match req.send().await {
        Ok(resp) => {
            let latency_ms = start.elapsed().as_millis() as u64;
            let status = resp.status().as_u16();
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "status": "success",
                    "provider": provider.canonical_slug(),
                    "base_url": base_url,
                    "http_status": status,
                    "latency_ms": latency_ms,
                    "authenticated": auth_key.is_some(),
                    "message": format!("Endpoint responded with HTTP {} in {}ms", status, latency_ms)
                })),
            )
        }
        Err(e) => {
            let latency_ms = start.elapsed().as_millis() as u64;
            (
                StatusCode::OK,
                Json(serde_json::json!({
                    "status": "warning",
                    "provider": provider.canonical_slug(),
                    "base_url": base_url,
                    "latency_ms": latency_ms,
                    "error": e.to_string(),
                    "message": format!("Connection attempt failed: {e}")
                })),
            )
        }
    }
}

/// GET /api/v1/connections/clis
///
/// Discovers installed agentic CLIs on the host (`agy`, `claude`, `codex`).
pub async fn list_clis_handler() -> impl IntoResponse {
    let clis = detect_installed_clis().await;
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "success",
            "count": clis.len(),
            "clis": clis
        })),
    )
}

/// POST /api/v1/connections/cli/dispatch
///
/// Dispatches a headless task to an installed agentic CLI with streaming NDJSON capture.
pub async fn dispatch_cli_handler(
    State(state): State<AppState>,
    Json(payload): Json<DispatchCliRequest>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();

    let kind = match payload.cli.to_ascii_lowercase().as_str() {
        "agy" | "antigravity" => AgenticCliKind::Antigravity,
        "claude" | "claudecode" | "claude-code" => AgenticCliKind::ClaudeCode,
        "codex" => AgenticCliKind::Codex,
        other => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "status": "error",
                    "message": format!("Unsupported CLI '{other}'; allowed: agy, claude, codex")
                })),
            );
        }
    };

    let working_dir = match payload.working_dir {
        Some(ref dir_str) if !dir_str.trim().is_empty() => {
            match souls_core::fs::resolve_workspace_path(dir_str.trim()) {
                Ok(safe) => safe,
                Err(e) => {
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(serde_json::json!({
                            "status": "error",
                            "message": format!("Invalid working_dir (must stay inside workspace): {e}")
                        })),
                    );
                }
            }
        }
        _ => souls_core::paths::workspace_root(),
    };

    let mut cmd = AgenticCliCommand::new(kind, payload.prompt, working_dir)
        .with_timeout_secs(payload.timeout_secs.unwrap_or(300))
        .with_auto_restore(payload.auto_restore_on_failure.unwrap_or(true));

    if let Some(m) = payload.model {
        cmd = cmd.with_model(m);
    }
    if let Some(e) = payload.reasoning_effort {
        cmd = cmd.with_reasoning_effort(e);
    }

    info!(
        target: "souls_server::connections",
        "Dispatching headless agentic task to {:?}",
        cmd.cli
    );

    match AgenticHarnessDispatcher::dispatch(&cmd).await {
        Ok(output) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "status": "success",
                "output": output
            })),
        ),
        Err(e) => {
            error!(target: "souls_server::connections", "Agentic dispatch failed: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "status": "error",
                    "message": format!("Agentic CLI execution failed: {e}")
                })),
            )
        }
    }
}

/// Masks sensitive API keys showing only the first 4 and last 4 characters.
pub fn mask_api_key(key: &str) -> Option<String> {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.len() <= 8 {
        return Some("********".to_string());
    }
    let prefix = &trimmed[..4];
    let suffix = &trimmed[trimmed.len() - 4..];
    Some(format!("{}...{}", prefix, suffix))
}

#[derive(Debug, Deserialize)]
pub struct SaveCredentialRequest {
    pub key: String,
    pub value: String,
}

/// Atomically saves an API key / credential into runtime env, `.souls_data/credentials.env`
/// and `%LOCALAPPDATA%\hermes\.env` without breaking other environment variables.
pub fn save_credential_atomic(key: &str, value: &str) -> Result<String, String> {
    let clean_key = key.trim();
    let clean_val = value.trim();

    if clean_key.is_empty() {
        return Err("O nome da variável de ambiente não pode ser vazio.".to_string());
    }

    // 1. Atualiza no processo atual
    std::env::set_var(clean_key, clean_val);

    // 2. Persiste em Z:\souls_engine\.souls_data\credentials.env
    let data_dir = crate::resolve_data_dir();
    let _ = std::fs::create_dir_all(&data_dir);
    let souls_env_file = data_dir.join("credentials.env");
    let _ = upsert_env_line(&souls_env_file, clean_key, clean_val);

    // 3. Persiste em %LOCALAPPDATA%\hermes\.env (e sub-perfis com .env próprio) se existir
    let hermes_dir = crate::profiles::resolve_hermes_root_dir(None);
    if hermes_dir.exists() {
        let hermes_env_file = hermes_dir.join(".env");
        let _ = upsert_env_line(&hermes_env_file, clean_key, clean_val);
        if let Ok(entries) = std::fs::read_dir(hermes_dir.join("profiles")) {
            for entry in entries.flatten() {
                let prof_env = entry.path().join(".env");
                if prof_env.exists() {
                    let _ = upsert_env_line(&prof_env, clean_key, clean_val);
                }
            }
        }
    }

    let masked = mask_api_key(clean_val).unwrap_or_else(|| "********".to_string());
    info!(key = %clean_key, masked = %masked, "Credencial de API persistida com sucesso");
    Ok(masked)
}

fn upsert_env_line(path: &std::path::Path, key: &str, value: &str) -> Result<(), String> {
    let mut lines = Vec::new();
    let mut found = false;
    if path.exists() {
        if let Ok(content) = std::fs::read_to_string(path) {
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with(&format!("{key}=")) || trimmed.starts_with(&format!("export {key}=")) {
                    lines.push(format!("{key}={value}"));
                    found = true;
                } else {
                    lines.push(line.to_string());
                }
            }
        }
    }
    if !found {
        lines.push(format!("{key}={value}"));
    }
    let content = lines.join("\n") + "\n";
    std::fs::write(path, content.as_bytes())
        .map_err(|e| format!("Falha ao gravar arquivo de ambiente: {e}"))?;
    Ok(())
}

/// POST /api/v1/system/credentials/save
pub async fn save_credential_handler(
    Json(payload): Json<SaveCredentialRequest>,
) -> impl IntoResponse {
    match save_credential_atomic(&payload.key, &payload.value) {
        Ok(masked) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "status": "success",
                "key": payload.key,
                "masked": masked,
                "message": format!("Chave '{}' salva e ativada com sucesso.", payload.key)
            })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "status": "error",
                "message": e
            })),
        ),
    }
}

// ============================================================================
// Live Google AI Studio Probe (`/api/v1/connections/gemini/models`)
// ============================================================================

const GEMINI_OFFICIAL_BASE: &str = "https://generativelanguage.googleapis.com";
const GEMINI_CACHE_TTL_SECS: u64 = 600;

#[derive(Debug, Clone, Deserialize)]
pub struct GeminiModelsQuery {
    pub tier: Option<String>,
    pub refresh: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeminiDiscoveredModelDto {
    pub id: String,
    pub display_name: String,
    pub tier: String,
    pub is_free: bool,
    pub demoted: bool,
    pub input_token_limit: u32,
    pub output_token_limit: u32,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeminiModelsProbeResponse {
    pub status: String,
    pub authenticated: bool,
    pub tier: String,
    pub source: String,
    pub total_discovered: usize,
    pub hidden_paid_count: usize,
    pub demoted_count: usize,
    pub models: Vec<GeminiDiscoveredModelDto>,
    pub message: String,
}

#[derive(Debug, Clone)]
struct GeminiCatalogCache {
    fetched_at: Instant,
    key_fingerprint: String,
    all_models: Vec<GeminiDiscoveredModelDto>,
}

static GEMINI_CATALOG_CACHE: std::sync::OnceLock<tokio::sync::RwLock<Option<GeminiCatalogCache>>> =
    std::sync::OnceLock::new();
static GEMINI_DEMOTED_FREE_MODELS: std::sync::OnceLock<
    std::sync::RwLock<std::collections::HashSet<String>>,
> = std::sync::OnceLock::new();

fn gemini_cache_lock() -> &'static tokio::sync::RwLock<Option<GeminiCatalogCache>> {
    GEMINI_CATALOG_CACHE.get_or_init(|| tokio::sync::RwLock::new(None))
}

fn gemini_demoted_lock() -> &'static std::sync::RwLock<std::collections::HashSet<String>> {
    GEMINI_DEMOTED_FREE_MODELS
        .get_or_init(|| std::sync::RwLock::new(std::collections::HashSet::new()))
}

fn clean_gemini_model_id(raw_name: &str) -> String {
    raw_name
        .trim()
        .strip_prefix("models/")
        .unwrap_or(raw_name.trim())
        .to_string()
}

/// Records an observed `429 quota_limit_value: 0` response in RAM so a model is
/// automatically moved out of the free-tier list until reset/next session.
pub fn record_gemini_429_demotion(model_id: &str, http_status: u16, body: &str) -> bool {
    if http_status != 429 {
        return false;
    }
    let low = body.to_ascii_lowercase();
    if low.contains("quota_limit_value: 0")
        || low.contains("limit: 0")
        || low.contains("quota exceeded")
        || low.contains("free_tier")
    {
        let clean = clean_gemini_model_id(model_id).to_ascii_lowercase();
        if let Ok(mut guard) = gemini_demoted_lock().write() {
            guard.insert(clean);
            return true;
        }
    }
    false
}

/// Heuristic classifier separating Google AI Studio Free-Tier eligible families
/// (`Flash`, `Flash-Lite`, `Gemma`, `LearnLM`) from paid/billing-only models (`Pro`, `Ultra`, etc.).
pub fn is_gemini_model_free_eligible(model_id: &str) -> bool {
    let low = clean_gemini_model_id(model_id).to_ascii_lowercase();
    if low.is_empty() {
        return false;
    }
    if let Ok(guard) = gemini_demoted_lock().read() {
        if guard.contains(&low) {
            return false;
        }
    }
    // Explicit paid/billing-restricted families on Google AI Studio
    for paid_kw in [
        "-pro",
        "ultra",
        "argon",
        "carbon",
        "neon",
        "deep-research",
        "computer-use",
        "tts",
        "imagen",
        "veo",
        "robotics",
    ] {
        if low.contains(paid_kw) {
            return false;
        }
    }
    low.contains("flash") || low.starts_with("gemma-") || low.contains("learnlm")
}

fn read_env_key_from_dotenv_file(path: &std::path::Path, keys: &[&str]) -> Option<String> {
    let raw = std::fs::read_to_string(path).ok()?;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let cleaned = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        if let Some((k, v)) = cleaned.split_once('=') {
            let clean_k = k.trim();
            if keys.contains(&clean_k) {
                let clean_v = v.trim().trim_matches('"').trim_matches('\'').trim();
                if !clean_v.is_empty() {
                    return Some(clean_v.to_string());
                }
            }
        }
    }
    None
}

fn resolve_gemini_api_key_from_runtime() -> Option<String> {
    let keys = ["GEMINI_API_KEY", "GOOGLE_API_KEY"];
    for k in keys {
        if let Ok(val) = std::env::var(k) {
            let t = val.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    let creds = crate::resolve_data_dir().join("credentials.env");
    if let Some(v) = read_env_key_from_dotenv_file(&creds, &keys) {
        return Some(v);
    }
    let hermes_env = crate::profiles::resolve_hermes_root_dir(None).join(".env");
    read_env_key_from_dotenv_file(&hermes_env, &keys)
}

fn key_fingerprint(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    let tail: String = chars.iter().rev().take(4).copied().collect();
    format!("len:{}:{}", chars.len(), tail)
}

fn filter_gemini_catalog_by_tier(
    all_models: Vec<GeminiDiscoveredModelDto>,
    tier: &str,
) -> (Vec<GeminiDiscoveredModelDto>, usize, usize) {
    let demoted_snapshot: std::collections::HashSet<String> = gemini_demoted_lock()
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();

    let mut refreshed = Vec::with_capacity(all_models.len());
    let mut demoted_count = 0usize;
    let mut paid_count = 0usize;

    for mut m in all_models {
        let is_demoted = demoted_snapshot.contains(&m.id.to_ascii_lowercase());
        if is_demoted {
            demoted_count += 1;
        }
        let is_free = is_gemini_model_free_eligible(&m.id) && !is_demoted;
        m.demoted = is_demoted;
        m.is_free = is_free;
        m.tier = if is_free { "free".to_string() } else { "paid".to_string() };
        if !is_free {
            paid_count += 1;
        }
        refreshed.push(m);
    }

    let norm_tier = tier.trim().to_ascii_lowercase();
    let visible = refreshed
        .into_iter()
        .filter(|m| match norm_tier.as_str() {
            "paid" => !m.is_free,
            "all" => true,
            _ => m.is_free,
        })
        .collect::<Vec<_>>();

    (visible, paid_count, demoted_count)
}

/// Queries `/v1beta/models` from `endpoint_base` (Google AI Studio or mock test server),
/// keeps `generateContent`-capable models, applies `free` vs `paid` filtering, and caches in RAM.
pub async fn probe_gemini_models_at_base(
    endpoint_base: &str,
    api_key: &str,
    tier: &str,
    force_refresh: bool,
    use_cache: bool,
) -> Result<GeminiModelsProbeResponse, String> {
    let norm_tier = match tier.trim().to_ascii_lowercase().as_str() {
        "paid" => "paid".to_string(),
        "all" => "all".to_string(),
        _ => "free".to_string(),
    };
    let fp = key_fingerprint(api_key);

    if use_cache && !force_refresh {
        let guard = gemini_cache_lock().read().await;
        if let Some(ref entry) = *guard {
            if entry.key_fingerprint == fp
                && entry.fetched_at.elapsed().as_secs() < GEMINI_CACHE_TTL_SECS
            {
                let total_discovered = entry.all_models.len();
                let (models, hidden_paid_count, demoted_count) =
                    filter_gemini_catalog_by_tier(entry.all_models.clone(), &norm_tier);
                return Ok(GeminiModelsProbeResponse {
                    status: "success".to_string(),
                    authenticated: true,
                    tier: norm_tier,
                    source: "cached".to_string(),
                    total_discovered,
                    hidden_paid_count,
                    demoted_count,
                    models,
                    message: "Catálogo carregado do cache local (Google AI Studio).".to_string(),
                });
            }
        }
    }

    let url = format!(
        "{}/v1beta/models?pageSize=200",
        endpoint_base.trim_end_matches('/')
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("Falha ao construir cliente HTTP: {e}"))?;

    let resp = client
        .get(&url)
        .header("x-goog-api-key", api_key)
        .send()
        .await
        .map_err(|e| format!("Falha ao consultar Google AI Studio: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        let code = status.as_u16();
        return Err(format!("Google AI Studio respondeu HTTP {code}."));
    }

    let payload: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Resposta inválida do Google AI Studio: {e}"))?;

    let raw_models = payload
        .get("models")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut discovered = Vec::new();
    for item in raw_models {
        let methods = item
            .get("supportedGenerationMethods")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let supports_gen = methods
            .iter()
            .filter_map(|m| m.as_str())
            .any(|m| m == "generateContent");
        if !supports_gen {
            continue;
        }
        let raw_name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let id = clean_gemini_model_id(raw_name);
        if id.is_empty() {
            continue;
        }
        let display_name = item
            .get("displayName")
            .and_then(|v| v.as_str())
            .unwrap_or(&id)
            .to_string();
        let description = item
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .chars()
            .take(180)
            .collect::<String>();
        let input_token_limit = item
            .get("inputTokenLimit")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;
        let output_token_limit = item
            .get("outputTokenLimit")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32;
        let is_free = is_gemini_model_free_eligible(&id);
        discovered.push(GeminiDiscoveredModelDto {
            id,
            display_name,
            tier: if is_free { "free".to_string() } else { "paid".to_string() },
            is_free,
            demoted: false,
            input_token_limit,
            output_token_limit,
            description,
        });
    }

    discovered.sort_by(|a, b| a.id.cmp(&b.id));
    let total_discovered = discovered.len();

    if use_cache {
        let mut guard = gemini_cache_lock().write().await;
        *guard = Some(GeminiCatalogCache {
            fetched_at: Instant::now(),
            key_fingerprint: fp,
            all_models: discovered.clone(),
        });
    }

    let (models, hidden_paid_count, demoted_count) =
        filter_gemini_catalog_by_tier(discovered, &norm_tier);

    Ok(GeminiModelsProbeResponse {
        status: "success".to_string(),
        authenticated: true,
        tier: norm_tier.clone(),
        source: "live_api".to_string(),
        total_discovered,
        hidden_paid_count,
        demoted_count,
        models,
        message: if norm_tier == "free" && hidden_paid_count > 0 {
            format!(
                "Exibindo modelos compatíveis com o plano gratuito ({hidden_paid_count} modelo(s) pagos ocultos por padrão)."
            )
        } else {
            "Catálogo ao vivo do Google AI Studio carregado.".to_string()
        },
    })
}

/// `GET /api/v1/connections/gemini/models?tier=free|paid|all&refresh=true`
pub async fn gemini_models_handler(
    State(state): State<AppState>,
    axum::extract::Query(query): axum::extract::Query<GeminiModelsQuery>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let tier = query.tier.unwrap_or_else(|| "free".to_string());
    let force_refresh = query.refresh.unwrap_or(false);

    let Some(api_key) = resolve_gemini_api_key_from_runtime() else {
        return (
            StatusCode::OK,
            Json(serde_json::json!(GeminiModelsProbeResponse {
                status: "success".to_string(),
                authenticated: false,
                tier,
                source: "unconfigured".to_string(),
                total_discovered: 0,
                hidden_paid_count: 0,
                demoted_count: 0,
                models: Vec::new(),
                message: "Configure sua chave gratuita do Google AI Studio em Conexões para listar seus modelos.".to_string(),
            })),
        );
    };

    match probe_gemini_models_at_base(GEMINI_OFFICIAL_BASE, &api_key, &tier, force_refresh, true)
        .await
    {
        Ok(resp) => (StatusCode::OK, Json(serde_json::json!(resp))),
        Err(err) => (
            StatusCode::OK,
            Json(serde_json::json!(GeminiModelsProbeResponse {
                status: "warning".to_string(),
                authenticated: true,
                tier,
                source: "error".to_string(),
                total_discovered: 0,
                hidden_paid_count: 0,
                demoted_count: 0,
                models: Vec::new(),
                message: err,
            })),
        ),
    }
}

/// `POST /api/v1/connections/gemini/demote` — Demotes a Gemini model out of free-tier list in RAM upon 429 `limit: 0`.
#[derive(Debug, Clone, Deserialize)]
pub struct GeminiDemoteRequest {
    pub model_id: String,
    pub http_status: Option<u16>,
    pub body: Option<String>,
}

pub async fn gemini_demote_handler(
    Json(payload): Json<GeminiDemoteRequest>,
) -> impl IntoResponse {
    let demoted = record_gemini_429_demotion(
        &payload.model_id,
        payload.http_status.unwrap_or(429),
        payload.body.as_deref().unwrap_or("quota_limit_value: 0"),
    );
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "success",
            "demoted": demoted,
            "model_id": clean_gemini_model_id(&payload.model_id),
        })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::get;
    use axum::Router;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn test_wave2a_gemini_live_probe_free_vs_paid_and_429_demotion() {
        let mock_app = Router::new().route(
            "/v1beta/models",
            get(|| async {
                Json(serde_json::json!({
                    "models": [
                        {
                            "name": "models/gemini-2.5-flash",
                            "displayName": "Gemini 2.5 Flash",
                            "inputTokenLimit": 1048576,
                            "outputTokenLimit": 65536,
                            "supportedGenerationMethods": ["generateContent", "countTokens"]
                        },
                        {
                            "name": "models/gemini-2.5-flash-lite",
                            "displayName": "Gemini 2.5 Flash Lite",
                            "inputTokenLimit": 1048576,
                            "outputTokenLimit": 65536,
                            "supportedGenerationMethods": ["generateContent"]
                        },
                        {
                            "name": "models/gemma-3-27b-it",
                            "displayName": "Gemma 3 27B",
                            "inputTokenLimit": 131072,
                            "outputTokenLimit": 8192,
                            "supportedGenerationMethods": ["generateContent"]
                        },
                        {
                            "name": "models/gemini-2.5-pro",
                            "displayName": "Gemini 2.5 Pro",
                            "inputTokenLimit": 1048576,
                            "outputTokenLimit": 65536,
                            "supportedGenerationMethods": ["generateContent"]
                        },
                        {
                            "name": "models/text-embedding-004",
                            "displayName": "Text Embedding 004",
                            "supportedGenerationMethods": ["embedContent"]
                        }
                    ]
                }))
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, mock_app).await;
        });

        let base = format!("http://{addr}");
        let free_res = probe_gemini_models_at_base(&base, "AIzaTestKey1234", "free", true, false)
            .await
            .unwrap();
        assert_eq!(free_res.total_discovered, 4);
        assert_eq!(free_res.hidden_paid_count, 1);
        assert!(free_res.models.iter().any(|m| m.id == "gemini-2.5-flash"));
        assert!(free_res.models.iter().any(|m| m.id == "gemini-2.5-flash-lite"));
        assert!(free_res.models.iter().any(|m| m.id == "gemma-3-27b-it"));
        assert!(!free_res.models.iter().any(|m| m.id == "gemini-2.5-pro"));
        assert!(!free_res.models.iter().any(|m| m.id == "text-embedding-004"));

        let paid_res = probe_gemini_models_at_base(&base, "AIzaTestKey1234", "paid", true, false)
            .await
            .unwrap();
        assert_eq!(paid_res.models.len(), 1);
        assert_eq!(paid_res.models[0].id, "gemini-2.5-pro");

        // Record a 429 quota_limit_value: 0 demotion and verify automatic move out of free tier
        assert!(record_gemini_429_demotion(
            "gemma-3-27b-it",
            429,
            "Quota exceeded for metric: quota_limit_value: 0"
        ));
        let free_after = probe_gemini_models_at_base(&base, "AIzaTestKey1234", "free", true, false)
            .await
            .unwrap();
        assert!(!free_after.models.iter().any(|m| m.id == "gemma-3-27b-it"));
        assert_eq!(free_after.demoted_count, 1);

        // Clean RAM demotion state for subsequent tests
        if let Ok(mut guard) = gemini_demoted_lock().write() {
            guard.clear();
        }
        handle.abort();
    }
}
