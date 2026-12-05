//! Unified Hub & Hexagonal Gateway bridging `souls_anthropophagy` with `souls_server`
//! (`ParetoBanditRouter`, `CloudArenaCoordinator`, frontier Cloud APIs, warm `llama-server` /
//! `InferenceRuntime`, `AgenticHarnessDispatcher`, SSE broadcast, Catnap drift scan, and exports).

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use async_trait::async_trait;
use serde_json::{json, Value};
use souls_anthropophagy::{
    cleanup_orphaned_workspaces, normalize_repo_url, AnthropophagyConfigStore, AnthropophagyError,
    AnthropophagyEventSink, AnthropophagyLlmPort, AnthropophagyOrchestrator, AnthropophagyStore,
    GitHubRadarClient, HarvesterConfig, HarvesterEngine,
};
use souls_core::harness::{AgenticCliCommand, AgenticCliKind, AgenticHarnessDispatcher};
use souls_inference_runtime::{heal_json_response, GenParams, InferenceRuntime};
use souls_llm_cloud_arena::{CloudArenaCoordinator, TaskProfileKind};
use souls_model_router::{
    get_canonical_frontier_providers, CloudProvider, CooldownManager, IncidentKind,
    ParetoBanditRouter,
};
use souls_protocol::{
    AnthropophagyLlmRequest, AnthropophagyLlmResponse, AnthropophagyQueryFilterDto,
    AnthropophagySolutionDto, AnthropophagySseEvent, BatchCostEstimateDto, BatchRunRequestDto,
    GitHubRateLimitDto, PipelineStatus, SidecarHealthDto, StageExecutionMode, StagePreset,
};
use tokio::sync::{broadcast, Notify, RwLock};
use tracing::{info, warn};

static TEST_ANTHRO_SEQ: AtomicU64 = AtomicU64::new(1);

type EnvCacheMap = HashMap<PathBuf, (Instant, Option<SystemTime>, HashMap<String, String>)>;
static ENV_FILE_CACHE: OnceLock<std::sync::Mutex<EnvCacheMap>> = OnceLock::new();
const ENV_CACHE_TTL: Duration = Duration::from_secs(5);

/// Canonicalizes a repository identifier (`owner/repo`, URL, `.git`, case) for lookup/write calls.
pub fn normalize_project_name_arg(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    normalize_repo_url(trimmed)
        .map(|c| c.project_name)
        .unwrap_or_else(|_| trimmed.to_ascii_lowercase())
}

/// Strict allowlist for `StageExecutionMode::AgenticCli` providers (forbids arbitrary `Custom` binaries).
pub fn validate_agentic_cli_provider(
    provider_id: Option<&str>,
) -> Result<AgenticCliKind, AnthropophagyError> {
    let raw = provider_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("claude");
    match raw.to_ascii_lowercase().as_str() {
        "agy" | "antigravity" => Ok(AgenticCliKind::Antigravity),
        "claude" | "claudecode" | "claude-code" => Ok(AgenticCliKind::ClaudeCode),
        "codex" => Ok(AgenticCliKind::Codex),
        other => Err(AnthropophagyError::InvalidInput(format!(
            "Provedor de CLI agêntico '{other}' não permitido pela allowlist (use 'claude', 'codex' ou 'agy')."
        ))),
    }
}

/// Validates budget, clamps concurrency, and normalizes project names on a batch run request.
pub(crate) fn normalize_and_validate_run_request(
    mut req: BatchRunRequestDto,
) -> Result<BatchRunRequestDto, String> {
    if let Some(cap) = req.max_batch_cost_usd {
        if !cap.is_finite() || cap < 0.0 {
            return Err(
                "max_batch_cost_usd inválido: deve ser número finito >= 0.0.".to_string(),
            );
        }
    }
    req.max_concurrency = req.max_concurrency.map(|c| c.clamp(1, 8));
    req.project_names = req
        .project_names
        .into_iter()
        .map(|p| normalize_project_name_arg(&p))
        .filter(|p| !p.is_empty())
        .collect();
    req.batch_id = req
        .batch_id
        .map(|b| b.trim().to_string())
        .filter(|b| !b.is_empty());
    Ok(req)
}

/// Enforces promotion readiness guardrails before writing a solution into L2 memory.
pub(crate) fn check_promotion_eligibility(
    sol: &AnthropophagySolutionDto,
    force: bool,
) -> Result<(), String> {
    if force {
        return Ok(());
    }
    if sol.analyzed_at.is_none() {
        return Err(
            "Repositório ainda não foi analisado completamente; execute a Síntese antes de promover (ou informe force=true)."
                .to_string(),
        );
    }
    if matches!(
        sol.pipeline_status,
        PipelineStatus::Rejected | PipelineStatus::ShortCircuited
    ) || sol.embargo_status == souls_protocol::EmbargoStatus::Embargoed
    {
        return Err(
            "Solução rejeitada, descartada ou embargada não pode ser promovida ao Hipocampo sem override explícito (force=true)."
                .to_string(),
        );
    }
    Ok(())
}

fn parse_env_map(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let stripped = trimmed.strip_prefix("export ").unwrap_or(trimmed).trim();
        let Some((k, v)) = stripped.split_once('=') else {
            continue;
        };
        let key = k.trim();
        let clean_v = v.trim().trim_matches(['"', '\'']).trim();
        if !key.is_empty() && !clean_v.is_empty() {
            map.insert(key.to_string(), clean_v.to_string());
        }
    }
    map
}

/// Reads an API key / token credential from process env first, then cached `.souls_data/credentials.env`
/// and `%LOCALAPPDATA%/hermes/{.env,credentials.env}` (5s TTL + mtime check).
pub fn resolve_env_credential(env_key: &str) -> Option<String> {
    if env_key.trim().is_empty() {
        return None;
    }
    if let Ok(val) = std::env::var(env_key) {
        let clean = val.trim();
        if !clean.is_empty() {
            return Some(clean.to_string());
        }
    }

    let hermes_dir = crate::profiles::resolve_hermes_root_dir(None);
    let candidate_files = [
        crate::resolve_data_dir().join("credentials.env"),
        hermes_dir.join(".env"),
        hermes_dir.join("credentials.env"),
    ];

    let cache = ENV_FILE_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
    let now = Instant::now();

    for file in candidate_files {
        let current_mtime = std::fs::metadata(&file).ok().and_then(|m| m.modified().ok());
        if let Ok(guard) = cache.lock() {
            if let Some((cached_at, cached_mtime, map)) = guard.get(&file) {
                if now.duration_since(*cached_at) < ENV_CACHE_TTL && *cached_mtime == current_mtime
                {
                    if let Some(found) = map.get(env_key) {
                        return Some(found.clone());
                    }
                    continue;
                }
            }
        }

        let map = match std::fs::read_to_string(&file) {
            Ok(raw) => parse_env_map(&raw),
            Err(_) => HashMap::new(),
        };
        let found = map.get(env_key).cloned();
        if let Ok(mut guard) = cache.lock() {
            guard.insert(file, (now, current_mtime, map));
        }
        if found.is_some() {
            return found;
        }
    }
    None
}

/// Resolves an optional GitHub Personal Access Token (`GITHUB_TOKEN` or `GH_TOKEN`).
pub fn resolve_github_token() -> Option<String> {
    resolve_env_credential("GITHUB_TOKEN").or_else(|| resolve_env_credential("GH_TOKEN"))
}

/// Real-time SSE sink forwarding `AnthropophagySseEvent` frames over Tokio broadcast.
#[derive(Clone)]
pub struct BroadcastAnthropophagySink {
    tx: broadcast::Sender<AnthropophagySseEvent>,
}

impl BroadcastAnthropophagySink {
    pub fn new(tx: broadcast::Sender<AnthropophagySseEvent>) -> Self {
        Self { tx }
    }
}

impl AnthropophagyEventSink for BroadcastAnthropophagySink {
    fn emit(&self, event: AnthropophagySseEvent) {
        let _ = self.tx.send(event);
    }
}

/// Unified hexagonal LLM adapter supporting `AutoPareto`, `ExplicitCloud`, `ExplicitLocal`,
/// and `AgenticCli` execution modes.
#[derive(Clone)]
pub struct UnifiedAnthropophagyLlmGateway {
    http: reqwest::Client,
    runtime: Arc<InferenceRuntime>,
    router: Arc<ParetoBanditRouter>,
    cloud_arena: Arc<CloudArenaCoordinator>,
    cooldowns: Arc<CooldownManager>,
    workspaces_root: PathBuf,
}

impl UnifiedAnthropophagyLlmGateway {
    pub fn new(
        runtime: Arc<InferenceRuntime>,
        router: Arc<ParetoBanditRouter>,
        cloud_arena: Arc<CloudArenaCoordinator>,
        workspaces_root: PathBuf,
    ) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(180))
            .build()
            .unwrap_or_default();
        Self {
            http,
            runtime,
            router,
            cloud_arena,
            cooldowns: Arc::new(CooldownManager::new()),
            workspaces_root,
        }
    }

    fn record_transport_incident(&self, cooldown_key: &str, err: &reqwest::Error) {
        let kind = if err.is_timeout() {
            IncidentKind::Timeout
        } else {
            IncidentKind::NetworkError
        };
        self.cooldowns.record_incident(cooldown_key, kind, None);
        self.router.record_incident(cooldown_key, kind, None);
    }

    fn record_status_incident(
        &self,
        cooldown_key: &str,
        status: reqwest::StatusCode,
        headers: &[(String, String)],
    ) {
        let kind = if status.as_u16() == 429 {
            IncidentKind::RateLimited429
        } else {
            IncidentKind::ServerUnavailable500
        };
        let now_sec = chrono::Utc::now().timestamp();
        self.cooldowns
            .record_incident_with_headers(cooldown_key, kind, headers.iter().map(|(k, v)| (k.as_str(), v.as_str())), now_sec);
        self.router
            .record_incident_with_headers(cooldown_key, kind, headers.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    }

    fn record_provider_success(&self, cooldown_key: &str) {
        self.cooldowns.record_success(cooldown_key);
        self.router.record_success(cooldown_key);
    }

    async fn resolve_autopareto_candidates(&self, req: &AnthropophagyLlmRequest) -> Vec<String> {
        let mut out = Vec::new();
        let profile = req
            .binding
            .model_id
            .as_deref()
            .and_then(TaskProfileKind::from_str_lossy)
            .unwrap_or(TaskProfileKind::Curation);

        if let Ok(champions) = self.cloud_arena.get_all_champions(None).await {
            if let Some(report) = champions.into_iter().find(|r| r.profile == profile) {
                for cand in [
                    report.best_value,
                    report.quality_leader,
                    report.ultra_low_cost,
                ]
                .into_iter()
                .flatten()
                {
                    if !out.contains(&cand.canonical_id) {
                        out.push(cand.canonical_id);
                    }
                }
            }
        }

        // If user supplied a literal model ID (e.g. "deepseek/deepseek-chat") rather than a profile hint
        if let Some(explicit) = req.binding.model_id.as_deref() {
            if explicit.contains('/') && !out.contains(&explicit.to_string()) {
                out.insert(0, explicit.to_string());
            }
        }

        for fb in &req.binding.fallback_models {
            if !fb.trim().is_empty() && !out.contains(fb) {
                out.push(fb.clone());
            }
        }

        if out.is_empty() {
            out.push("deepseek/deepseek-chat".to_string());
            out.push("google/gemini-2.5-flash".to_string());
            out.push("openrouter/free".to_string());
        }
        out
    }

    fn resolve_cloud_target(
        &self,
        explicit_provider: Option<&str>,
        raw_model_id: &str,
    ) -> Option<(CloudProvider, String, String, String)> {
        let direct_provider = explicit_provider
            .and_then(CloudProvider::from_provider_name)
            .unwrap_or_else(|| CloudProvider::from_model_id_and_type(raw_model_id, "CLOUD"));

        if direct_provider != CloudProvider::LocalSilicon
            && direct_provider != CloudProvider::Bedrock
            && !matches!(direct_provider, CloudProvider::Custom(_))
        {
            let env_name = direct_provider.auth_header_env();
            if let Some(key) = resolve_env_credential(env_name) {
                let model = strip_provider_prefix(&direct_provider, raw_model_id);
                return Some((
                    direct_provider.clone(),
                    direct_provider.default_base_url().to_string(),
                    key,
                    model,
                ));
            }
        }

        // Fall back to OpenRouter aggregator if available (supports vendor/model slugs directly)
        if let Some(or_key) = resolve_env_credential("OPENROUTER_API_KEY") {
            let model = if raw_model_id.contains('/') {
                raw_model_id.to_string()
            } else {
                let vendor = openrouter_vendor_slug(&direct_provider);
                format!("{vendor}/{raw_model_id}")
            };
            return Some((
                CloudProvider::OpenRouter,
                CloudProvider::OpenRouter.default_base_url().to_string(),
                or_key,
                model,
            ));
        }

        None
    }

    async fn dispatch_cloud_candidate(
        &self,
        provider: &CloudProvider,
        base_url: &str,
        api_key: &str,
        model: &str,
        cooldown_key: &str,
        req: &AnthropophagyLlmRequest,
    ) -> Result<AnthropophagyLlmResponse, AnthropophagyError> {
        let start = Instant::now();
        let timeout = Duration::from_secs(req.binding.timeout_secs.clamp(15, 600));

        let result = match provider {
            CloudProvider::Anthropic => {
                self.call_anthropic(base_url, api_key, model, cooldown_key, req, timeout)
                    .await
            }
            CloudProvider::Gemini => {
                self.call_gemini(base_url, api_key, model, cooldown_key, req, timeout)
                    .await
            }
            CloudProvider::Bedrock => {
                return Err(AnthropophagyError::Llm(
                    "Provedor Bedrock direto não suporta API OpenAI/chat-completions; configure OpenRouter.".to_string(),
                ));
            }
            _ => {
                self.call_openai_compatible(
                    provider,
                    base_url,
                    api_key,
                    model,
                    cooldown_key,
                    req,
                    timeout,
                )
                .await
            }
        };

        let mut resp = result?;
        resp.latency_ms = start.elapsed().as_millis() as u64;
        if resp.cost_usd <= 0.0 {
            resp.cost_usd = estimate_cloud_cost_usd(
                model,
                resp.input_tokens,
                resp.cached_input_tokens,
                resp.output_tokens,
            );
        }
        Ok(resp)
    }

    async fn check_http_status(
        &self,
        provider_label: &str,
        model: &str,
        cooldown_key: &str,
        resp: reqwest::Response,
    ) -> Result<reqwest::Response, AnthropophagyError> {
        let status = resp.status();
        if status.is_success() {
            return Ok(resp);
        }
        let headers: Vec<(String, String)> = resp
            .headers()
            .iter()
            .filter_map(|(k, v)| {
                v.to_str()
                    .ok()
                    .map(|val| (k.as_str().to_string(), val.to_string()))
            })
            .collect();
        if status.as_u16() == 429 || status.is_server_error() {
            self.record_status_incident(cooldown_key, status, &headers);
            let txt = resp.text().await.unwrap_or_default();
            return Err(AnthropophagyError::Llm(format!(
                "{provider_label} HTTP {status} ({model}): {}",
                truncate_preview(&txt, 240)
            )));
        }
        let txt = resp.text().await.unwrap_or_default();
        Err(AnthropophagyError::Llm(format!(
            "{provider_label} rejected request ({status}) for {model}: {}",
            truncate_preview(&txt, 240)
        )))
    }

    #[allow(clippy::too_many_arguments)]
    async fn call_openai_compatible(
        &self,
        provider: &CloudProvider,
        base_url: &str,
        api_key: &str,
        model: &str,
        cooldown_key: &str,
        req: &AnthropophagyLlmRequest,
        timeout: Duration,
    ) -> Result<AnthropophagyLlmResponse, AnthropophagyError> {
        let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
        let mut messages = vec![json!({
            "role": "system",
            "content": req.system_prompt,
        })];

        if let Some(ref cached) = req.cached_context {
            if !cached.trim().is_empty() {
                if *provider == CloudProvider::OpenRouter {
                    messages.push(json!({
                        "role": "system",
                        "content": [{
                            "type": "text",
                            "text": cached,
                            "cache_control": { "type": "ephemeral" }
                        }]
                    }));
                } else {
                    messages.push(json!({
                        "role": "system",
                        "content": cached,
                    }));
                }
            }
        }
        messages.push(json!({
            "role": "user",
            "content": req.user_prompt,
        }));

        let mut body = json!({
            "model": model,
            "messages": messages,
            "temperature": req.binding.temperature,
            "max_tokens": req.binding.max_tokens.max(256),
        });
        if req.json_mode {
            body["response_format"] = json!({ "type": "json_object" });
        }

        let mut http_req = self.http.post(&url).bearer_auth(api_key).timeout(timeout);
        if *provider == CloudProvider::OpenRouter {
            http_req = http_req
                .header("HTTP-Referer", "https://souls-engine.local")
                .header("X-Title", "Souls Engine Anthropophagy");
        }

        let resp = http_req.json(&body).send().await.map_err(|e| {
            self.record_transport_incident(cooldown_key, &e);
            AnthropophagyError::Llm(format!("Cloud HTTP error ({model}): {}", e.without_url()))
        })?;

        let resp = self
            .check_http_status("Cloud API", model, cooldown_key, resp)
            .await?;

        let val: Value = resp
            .json()
            .await
            .map_err(|e| AnthropophagyError::Llm(format!("Invalid JSON from {model}: {e}")))?;

        let content = val
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        if content.trim().is_empty() {
            return Err(AnthropophagyError::Llm(format!(
                "Empty completion returned by {model}"
            )));
        }

        let usage = val.get("usage");
        let input_tokens = usage
            .and_then(|u| u.get("prompt_tokens"))
            .and_then(Value::as_u64)
            .filter(|&n| n > 0)
            .unwrap_or_else(|| estimate_request_input_tokens(req));
        let cached_input_tokens = usage
            .and_then(|u| u.get("prompt_tokens_details"))
            .and_then(|d| d.get("cached_tokens"))
            .and_then(Value::as_u64)
            .or_else(|| {
                usage
                    .and_then(|u| u.get("prompt_cache_hit_tokens"))
                    .and_then(Value::as_u64)
            })
            .unwrap_or(0);
        let output_tokens = usage
            .and_then(|u| u.get("completion_tokens"))
            .and_then(Value::as_u64)
            .filter(|&n| n > 0)
            .unwrap_or_else(|| estimate_tokens_u64(&content));
        let reported_cost_usd = usage
            .and_then(|u| u.get("cost"))
            .and_then(Value::as_f64)
            .filter(|c| c.is_finite() && *c >= 0.0)
            .unwrap_or(0.0);

        self.record_provider_success(cooldown_key);

        Ok(AnthropophagyLlmResponse {
            content,
            model_used: model.to_string(),
            provider_used: provider.canonical_slug().to_string(),
            input_tokens,
            cached_input_tokens,
            output_tokens,
            cost_usd: reported_cost_usd,
            latency_ms: 0,
            used_fallback: false,
        })
    }

    async fn call_anthropic(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
        cooldown_key: &str,
        req: &AnthropophagyLlmRequest,
        timeout: Duration,
    ) -> Result<AnthropophagyLlmResponse, AnthropophagyError> {
        let url = format!("{}/messages", base_url.trim_end_matches('/'));
        let mut system_blocks = vec![json!({
            "type": "text",
            "text": req.system_prompt,
        })];
        if let Some(ref cached) = req.cached_context {
            if !cached.trim().is_empty() {
                system_blocks.push(json!({
                    "type": "text",
                    "text": cached,
                    "cache_control": { "type": "ephemeral" }
                }));
            }
        }

        let body = json!({
            "model": model,
            "max_tokens": req.binding.max_tokens.max(512),
            "temperature": req.binding.temperature,
            "system": system_blocks,
            "messages": [{ "role": "user", "content": req.user_prompt }],
        });

        let resp = self
            .http
            .post(&url)
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .timeout(timeout)
            .json(&body)
            .send()
            .await
            .map_err(|e| {
                self.record_transport_incident(cooldown_key, &e);
                AnthropophagyError::Llm(format!("Anthropic HTTP error ({model}): {}", e.without_url()))
            })?;

        let resp = self
            .check_http_status("Anthropic", model, cooldown_key, resp)
            .await?;

        let val: Value = resp
            .json()
            .await
            .map_err(|e| AnthropophagyError::Llm(format!("Invalid Anthropic JSON: {e}")))?;
        let content = val
            .get("content")
            .and_then(Value::as_array)
            .map(|blocks| {
                blocks
                    .iter()
                    .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                    .filter_map(|b| b.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();

        if content.trim().is_empty() {
            return Err(AnthropophagyError::Llm(format!(
                "Empty Anthropic response from {model}"
            )));
        }

        let usage = val.get("usage");
        let raw_input_tokens = usage
            .and_then(|u| u.get("input_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let cached_input_tokens = usage
            .and_then(|u| u.get("cache_read_input_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let cache_creation_tokens = usage
            .and_then(|u| u.get("cache_creation_input_tokens"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let total_in = raw_input_tokens
            .saturating_add(cached_input_tokens)
            .saturating_add(cache_creation_tokens);
        let input_tokens = if total_in > 0 {
            total_in
        } else {
            estimate_request_input_tokens(req)
        };
        let output_tokens = usage
            .and_then(|u| u.get("output_tokens"))
            .and_then(Value::as_u64)
            .filter(|&n| n > 0)
            .unwrap_or_else(|| estimate_tokens_u64(&content));

        self.record_provider_success(cooldown_key);

        Ok(AnthropophagyLlmResponse {
            content,
            model_used: model.to_string(),
            provider_used: "anthropic".to_string(),
            input_tokens,
            cached_input_tokens,
            output_tokens,
            cost_usd: 0.0,
            latency_ms: 0,
            used_fallback: false,
        })
    }

    async fn call_gemini(
        &self,
        base_url: &str,
        api_key: &str,
        model: &str,
        cooldown_key: &str,
        req: &AnthropophagyLlmRequest,
        timeout: Duration,
    ) -> Result<AnthropophagyLlmResponse, AnthropophagyError> {
        if model.is_empty()
            || !model
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        {
            return Err(AnthropophagyError::InvalidInput(format!(
                "Identificador de modelo Gemini inválido: '{model}'"
            )));
        }

        let url = format!(
            "{}/models/{}:generateContent",
            base_url.trim_end_matches('/'),
            model
        );

        let sys_combined = match &req.cached_context {
            Some(c) if !c.trim().is_empty() => format!("{}\n\n{c}", req.system_prompt),
            _ => req.system_prompt.clone(),
        };

        let mut gen_cfg = json!({
            "temperature": req.binding.temperature,
            "maxOutputTokens": req.binding.max_tokens.max(512),
        });
        if req.json_mode {
            gen_cfg["responseMimeType"] = json!("application/json");
        }

        let body = json!({
            "systemInstruction": { "parts": [{ "text": sys_combined }] },
            "contents": [{ "role": "user", "parts": [{ "text": req.user_prompt }] }],
            "generationConfig": gen_cfg,
        });

        let resp = self
            .http
            .post(&url)
            .header("x-goog-api-key", api_key)
            .timeout(timeout)
            .json(&body)
            .send()
            .await
            .map_err(|e| {
                self.record_transport_incident(cooldown_key, &e);
                AnthropophagyError::Llm(format!("Gemini HTTP error ({model}): {}", e.without_url()))
            })?;

        let resp = self
            .check_http_status("Gemini", model, cooldown_key, resp)
            .await?;

        let val: Value = resp
            .json()
            .await
            .map_err(|e| AnthropophagyError::Llm(format!("Invalid Gemini JSON: {e}")))?;
        let content = val
            .get("candidates")
            .and_then(Value::as_array)
            .and_then(|c| c.first())
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(Value::as_array)
            .map(|parts| {
                parts
                    .iter()
                    .filter(|p| p.get("thought").and_then(Value::as_bool) != Some(true))
                    .filter_map(|p| p.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();

        if content.trim().is_empty() {
            return Err(AnthropophagyError::Llm(format!(
                "Empty Gemini completion from {model}"
            )));
        }

        let usage = val.get("usageMetadata");
        let input_tokens = usage
            .and_then(|u| u.get("promptTokenCount"))
            .and_then(Value::as_u64)
            .filter(|&n| n > 0)
            .unwrap_or_else(|| estimate_request_input_tokens(req));
        let cached_input_tokens = usage
            .and_then(|u| u.get("cachedContentTokenCount"))
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let output_tokens = usage
            .and_then(|u| u.get("candidatesTokenCount"))
            .and_then(Value::as_u64)
            .filter(|&n| n > 0)
            .unwrap_or_else(|| estimate_tokens_u64(&content));

        self.record_provider_success(cooldown_key);

        Ok(AnthropophagyLlmResponse {
            content,
            model_used: model.to_string(),
            provider_used: "gemini".to_string(),
            input_tokens,
            cached_input_tokens,
            output_tokens,
            cost_usd: 0.0,
            latency_ms: 0,
            used_fallback: false,
        })
    }

    async fn complete_local(
        &self,
        req: &AnthropophagyLlmRequest,
        used_fallback: bool,
    ) -> Result<AnthropophagyLlmResponse, AnthropophagyError> {
        let start = Instant::now();
        let endpoint = crate::routes::chat::resolve_llama_server_endpoint();
        let model_hint = req
            .binding
            .model_id
            .as_deref()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or("local-auto")
            .to_string();

        let sys_combined = match &req.cached_context {
            Some(c) if !c.trim().is_empty() => format!("{}\n\n{c}", req.system_prompt),
            _ => req.system_prompt.clone(),
        };

        let skip_upstream = std::env::var("SOULS_TEST_MODE")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
            && std::env::var("SOULS_TEST_ALLOW_UPSTREAM").is_err();

        if !skip_upstream && crate::routes::chat::probe_upstream_llama_server(&self.http, &endpoint).await {
            let url = format!("{}/v1/chat/completions", endpoint.trim_end_matches('/'));
            let mut body = json!({
                "model": model_hint,
                "messages": [
                    { "role": "system", "content": sys_combined },
                    { "role": "user", "content": req.user_prompt },
                ],
                "temperature": req.binding.temperature,
                "max_tokens": req.binding.max_tokens.max(256),
                "cache_prompt": true,
            });
            if req.json_mode {
                body["response_format"] = json!({ "type": "json_object" });
            }

            if let Ok(resp) = self
                .http
                .post(&url)
                .timeout(Duration::from_secs(req.binding.timeout_secs.clamp(20, 300)))
                .json(&body)
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(val) = resp.json::<Value>().await {
                        let raw = val
                            .get("choices")
                            .and_then(Value::as_array)
                            .and_then(|a| a.first())
                            .and_then(|c| c.get("message"))
                            .and_then(|m| m.get("content"))
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        if !raw.trim().is_empty() {
                            let content = if req.json_mode {
                                heal_json_response(&raw)
                                    .map(|v| v.to_string())
                                    .unwrap_or(raw)
                            } else {
                                raw
                            };
                            let usage = val.get("usage");
                            return Ok(AnthropophagyLlmResponse {
                                input_tokens: usage
                                    .and_then(|u| u.get("prompt_tokens"))
                                    .and_then(Value::as_u64)
                                    .unwrap_or_else(|| estimate_tokens_u64(&sys_combined)),
                                cached_input_tokens: usage
                                    .and_then(|u| u.get("prompt_tokens_details"))
                                    .and_then(|d| d.get("cached_tokens"))
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0),
                                output_tokens: usage
                                    .and_then(|u| u.get("completion_tokens"))
                                    .and_then(Value::as_u64)
                                    .unwrap_or_else(|| estimate_tokens_u64(&content)),
                                content,
                                model_used: model_hint,
                                provider_used: "local_llama_server".to_string(),
                                cost_usd: 0.0,
                                latency_ms: start.elapsed().as_millis() as u64,
                                used_fallback,
                            });
                        }
                    }
                }
            }
        }

        // Fall back to direct runtime generation
        let prompt = format!("{sys_combined}\n\n{}\n", req.user_prompt);
        let params = GenParams {
            max_tokens: req.binding.max_tokens.max(256),
            temperature: req.binding.temperature,
            top_p: 0.95,
            stop_sequences: Vec::new(),
            json_schema: if req.json_mode {
                Some(json!({ "type": "object" }))
            } else {
                None
            },
        };
        let raw = self
            .runtime
            .infer_tier1_generate(&prompt, &params)
            .await
            .map_err(|e| AnthropophagyError::Llm(format!("Local inference failed: {e}")))?;

        let content = if req.json_mode {
            heal_json_response(&raw)
                .map(|v| v.to_string())
                .unwrap_or(raw)
        } else {
            raw
        };

        Ok(AnthropophagyLlmResponse {
            input_tokens: estimate_tokens_u64(&prompt),
            cached_input_tokens: 0,
            output_tokens: estimate_tokens_u64(&content),
            content,
            model_used: model_hint,
            provider_used: "local_runtime".to_string(),
            cost_usd: 0.0,
            latency_ms: start.elapsed().as_millis() as u64,
            used_fallback,
        })
    }

    async fn complete_agentic_cli(
        &self,
        req: &AnthropophagyLlmRequest,
    ) -> Result<AnthropophagyLlmResponse, AnthropophagyError> {
        let start = Instant::now();
        let kind = validate_agentic_cli_provider(req.binding.provider_id.as_deref())?;
        let cli_name = kind.binary_name().to_string();

        let full_prompt = format!(
            "{}\n\n{}\n\n{}",
            req.system_prompt,
            req.cached_context.as_deref().unwrap_or(""),
            req.user_prompt
        );

        let sandbox_dir = self.workspaces_root.join(format!(
            "cli_sandbox_{}_{}",
            std::process::id(),
            TEST_ANTHRO_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        tokio::fs::create_dir_all(&sandbox_dir)
            .await
            .map_err(|e| AnthropophagyError::Llm(format!("Falha ao criar sandbox CLI: {e}")))?;

        let mut cmd = AgenticCliCommand::new(kind, &full_prompt, sandbox_dir.clone())
            .with_timeout_secs(req.binding.timeout_secs.clamp(30, 600))
            .with_read_only(true)
            .with_stdin_prompt(true);
        if let Some(m) = req.binding.model_id.as_deref().filter(|s| !s.trim().is_empty()) {
            cmd = cmd.with_model(m);
        }

        let dispatch_res = AgenticHarnessDispatcher::dispatch(&cmd).await;
        let _ = tokio::fs::remove_dir_all(&sandbox_dir).await;

        let output = dispatch_res
            .map_err(|e| AnthropophagyError::Llm(format!("Agentic CLI dispatch failed: {e}")))?;
        let extracted = output.extract_final_text();
        if !output.success || extracted.trim().is_empty() {
            return Err(AnthropophagyError::Llm(format!(
                "Agentic CLI exited {} ({})",
                output.exit_code,
                truncate_preview(&output.stderr, 200)
            )));
        }

        let content = if req.json_mode {
            heal_json_response(&extracted)
                .map(|v| v.to_string())
                .unwrap_or(extracted)
        } else {
            extracted
        };

        Ok(AnthropophagyLlmResponse {
            input_tokens: estimate_tokens_u64(&full_prompt),
            cached_input_tokens: 0,
            output_tokens: estimate_tokens_u64(&content),
            content,
            model_used: req
                .binding
                .model_id
                .clone()
                .unwrap_or_else(|| cli_name.clone()),
            provider_used: format!("agentic_cli:{cli_name}"),
            cost_usd: 0.0,
            latency_ms: start.elapsed().as_millis() as u64,
            used_fallback: false,
        })
    }
}

#[async_trait]
impl AnthropophagyLlmPort for UnifiedAnthropophagyLlmGateway {
    async fn complete(
        &self,
        req: AnthropophagyLlmRequest,
    ) -> Result<AnthropophagyLlmResponse, AnthropophagyError> {
        match req.binding.mode {
            StageExecutionMode::ExplicitLocal => self.complete_local(&req, false).await,
            StageExecutionMode::AgenticCli => self.complete_agentic_cli(&req).await,
            StageExecutionMode::ExplicitCloud | StageExecutionMode::AutoPareto => {
                let candidates = if req.binding.mode == StageExecutionMode::AutoPareto {
                    self.resolve_autopareto_candidates(&req).await
                } else {
                    let mut list = Vec::new();
                    if let Some(m) = req.binding.model_id.as_deref().filter(|s| !s.trim().is_empty()) {
                        list.push(m.to_string());
                    }
                    for fb in &req.binding.fallback_models {
                        if !fb.trim().is_empty() && !list.contains(fb) {
                            list.push(fb.clone());
                        }
                    }
                    if list.is_empty() {
                        list.push("deepseek/deepseek-chat".to_string());
                    }
                    list
                };

                let mut last_err = None;
                for (idx, raw_model) in candidates.iter().enumerate() {
                    let explicit_prov = if idx == 0 {
                        req.binding.provider_id.as_deref()
                    } else {
                        None
                    };
                    let Some((provider, base_url, api_key, model)) =
                        self.resolve_cloud_target(explicit_prov, raw_model)
                    else {
                        continue;
                    };
                    let cooldown_key = format!("{}:{}", provider.canonical_slug(), model);
                    let (quarantined, _) = self.cooldowns.is_quarantined(&cooldown_key);
                    if quarantined {
                        continue;
                    }
                    match self
                        .dispatch_cloud_candidate(
                            &provider,
                            &base_url,
                            &api_key,
                            &model,
                            &cooldown_key,
                            &req,
                        )
                        .await
                    {
                        Ok(mut resp) => {
                            resp.used_fallback = idx > 0;
                            return Ok(resp);
                        }
                        Err(e) => {
                            warn!("Anthropophagy LLM candidate '{model}' failed: {e}");
                            last_err = Some(e);
                        }
                    }
                }

                if req.binding.mode == StageExecutionMode::AutoPareto {
                    // Graceful fallback to local silicon when no cloud credentials succeed in AutoPareto
                    match self.complete_local(&req, true).await {
                        Ok(resp) => Ok(resp),
                        Err(local_err) => Err(last_err.unwrap_or(local_err)),
                    }
                } else {
                    Err(last_err.unwrap_or_else(|| {
                        AnthropophagyError::Llm(
                            "Nenhum provedor/credencial cloud disponível para o modelo explícito configurado."
                                .to_string(),
                        )
                    }))
                }
            }
        }
    }
}

fn openrouter_vendor_slug(provider: &CloudProvider) -> &'static str {
    match provider {
        CloudProvider::Gemini => "google",
        CloudProvider::AlibabaDashScope => "qwen",
        CloudProvider::MoonshotKimi => "moonshotai",
        CloudProvider::ZhipuGLM => "z-ai",
        other => other.canonical_slug(),
    }
}

fn strip_provider_prefix(provider: &CloudProvider, model_id: &str) -> String {
    let prefixes: &[&str] = match provider {
        CloudProvider::OpenAI => &["openai/"],
        CloudProvider::Anthropic => &["anthropic/"],
        CloudProvider::Gemini => &["google/", "gemini/"],
        CloudProvider::DeepSeek => &["deepseek/"],
        CloudProvider::Groq => &["groq/"],
        CloudProvider::Together => &["together/"],
        CloudProvider::AlibabaDashScope => &["qwen/", "dashscope/", "alibaba/"],
        CloudProvider::MoonshotKimi => &["moonshot/", "moonshotai/", "kimi/"],
        CloudProvider::ZhipuGLM => &["zhipu/", "z-ai/", "glm/"],
        CloudProvider::MiniMax => &["minimax/"],
        CloudProvider::SiliconFlow => &["siliconflow/"],
        CloudProvider::NousPortal => &["nous/"],
        CloudProvider::Cerebras => &["cerebras/"],
        _ => &[],
    };
    let lower = model_id.to_ascii_lowercase();
    for prefix in prefixes {
        if lower.starts_with(prefix) {
            return model_id[prefix.len()..].to_string();
        }
    }
    let fallback_prefix = format!("{}/", provider.canonical_slug());
    if lower.starts_with(&fallback_prefix) {
        model_id[fallback_prefix.len()..].to_string()
    } else {
        model_id.to_string()
    }
}

fn estimate_cloud_cost_usd(
    model_id: &str,
    input_tokens: u64,
    cached_input_tokens: u64,
    output_tokens: u64,
) -> f64 {
    let req_lower = model_id.trim().to_ascii_lowercase();
    if req_lower.ends_with(":free") || req_lower == "openrouter/free" {
        return 0.0;
    }
    let req_bare = req_lower.rsplit('/').next().unwrap_or(&req_lower);

    let specs = get_canonical_frontier_providers();
    for prov in specs {
        for m in prov.models {
            let m_lower = m.model_id.trim().to_ascii_lowercase();
            let m_bare = m_lower.rsplit('/').next().unwrap_or(&m_lower);
            if m_lower == req_lower || m_bare == req_bare {
                let uncached_in = input_tokens.saturating_sub(cached_input_tokens) as f64;
                let cached_in = cached_input_tokens as f64;
                let out = output_tokens as f64;
                let cache_mult = (1.0 - prov.default_cache_discount).clamp(0.1, 1.0);
                let usd = (uncached_in * m.cost_input_per_m
                    + cached_in * m.cost_input_per_m * cache_mult
                    + out * m.cost_output_per_m)
                    / 1_000_000.0;
                return usd;
            }
        }
    }

    // Conservative fallback estimation (~$0.30/1M in, $1.00/1M out) without premature rounding
    let uncached = input_tokens.saturating_sub(cached_input_tokens) as f64;
    (uncached * 0.30 + (cached_input_tokens as f64) * 0.08 + (output_tokens as f64) * 1.0)
        / 1_000_000.0
}

fn estimate_request_input_tokens(req: &AnthropophagyLlmRequest) -> u64 {
    let cached_toks = req
        .cached_context
        .as_deref()
        .filter(|c| !c.trim().is_empty())
        .map(estimate_tokens_u64)
        .unwrap_or(0);
    estimate_tokens_u64(&req.system_prompt)
        .saturating_add(cached_toks)
        .saturating_add(estimate_tokens_u64(&req.user_prompt))
}

fn estimate_tokens_u64(text: &str) -> u64 {
    (text.len() / 4).max(1) as u64
}

fn truncate_preview(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect::<String>().replace('\n', " ")
}

struct ActiveRunEntry {
    cancel: Arc<AtomicBool>,
    handle: tokio::task::JoinHandle<()>,
}

const SIDECARS_CACHE_TTL: Duration = Duration::from_secs(600);
type SidecarsHealthCache = Arc<RwLock<Option<(Instant, Vec<SidecarHealthDto>)>>>;

/// Top-level Anthropophagy service mounted on `AppState`.
pub struct AnthropophagyService {
    store: AnthropophagyStore,
    config: AnthropophagyConfigStore,
    harvester: HarvesterEngine,
    events_tx: broadcast::Sender<AnthropophagySseEvent>,
    llm: Arc<dyn AnthropophagyLlmPort>,
    active_runs: Arc<RwLock<HashMap<String, ActiveRunEntry>>>,
    sidecars_cache: SidecarsHealthCache,
    last_github_rate_limit: Arc<RwLock<GitHubRateLimitDto>>,
    workspaces_root: PathBuf,
    workspace_root: PathBuf,
    ephemeral_test_dir: Option<PathBuf>,
}

impl Drop for AnthropophagyService {
    fn drop(&mut self) {
        if let Some(ref tmp) = self.ephemeral_test_dir {
            let _ = std::fs::remove_dir_all(tmp);
        }
    }
}

fn resolve_harvester_assets_root(workspace_root: &Path) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    candidates.push(workspace_root.join("crates").join("souls_anthropophagy"));
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("anthropophagy"));
        }
    }
    if let Some(local_app) = std::env::var_os("LOCALAPPDATA") {
        candidates.push(
            PathBuf::from(local_app)
                .join("SoulsEngine")
                .join("anthropophagy"),
        );
    }
    candidates.into_iter().find(|p| p.join("bin").exists())
}

impl AnthropophagyService {
    /// Initializes store, config store, static harvester, cold-boot recovery, and LLM gateway.
    pub async fn new(
        data_dir: &Path,
        runtime: Arc<InferenceRuntime>,
        router: Arc<ParetoBanditRouter>,
        cloud_arena: Arc<CloudArenaCoordinator>,
    ) -> Result<Self, String> {
        let is_mem = data_dir == Path::new(":memory:");
        let seq = TEST_ANTHRO_SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();

        let (db_path, cfg_dir, workspaces_root, workspace_root, ephemeral_test_dir) = if is_mem {
            let tmp_root = std::env::temp_dir().join(format!("souls_anthro_test_{pid}_{seq}"));
            let db_uri = format!("file:souls_anthro_{pid}_{seq}?mode=memory&cache=shared");
            let ws_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .parent()
                .and_then(|p| p.parent())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            (
                PathBuf::from(db_uri),
                tmp_root.join("anthropophagy"),
                tmp_root.join("anthropophagy_workspaces"),
                ws_root,
                Some(tmp_root),
            )
        } else {
            let db_dir = data_dir.join("db");
            std::fs::create_dir_all(&db_dir).map_err(|e| e.to_string())?;
            let ws_root = PathBuf::from(r"Z:\souls_engine");
            (
                db_dir.join("souls_anthropophagy.db"),
                data_dir.join("anthropophagy"),
                data_dir.join("anthropophagy_workspaces"),
                if ws_root.exists() {
                    ws_root
                } else {
                    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
                },
                None,
            )
        };

        let store = if is_mem {
            Self::open_in_memory_store(&db_path.to_string_lossy()).await?
        } else {
            AnthropophagyStore::open(&db_path)
                .await
                .map_err(|e| e.to_string())?
        };

        let recovered = store.recover_interrupted_runs().await.unwrap_or(0);
        let ws_clean = workspaces_root.clone();
        let orphan_ws = tokio::task::spawn_blocking(move || cleanup_orphaned_workspaces(&ws_clean))
            .await
            .unwrap_or(0);
        if recovered > 0 || orphan_ws > 0 {
            info!(
                "Anthropophagy cold-boot recovery: rolled_back={}, orphan_workspaces_removed={}",
                recovered, orphan_ws
            );
        }

        let config = AnthropophagyConfigStore::new(cfg_dir);
        let mut h_cfg = HarvesterConfig::new(&workspaces_root);
        h_cfg.workspace_root = Some(workspace_root.clone());
        h_cfg.assets_root = resolve_harvester_assets_root(&workspace_root);
        let harvester = HarvesterEngine::new(h_cfg);

        let (events_tx, _) = broadcast::channel(512);
        let llm: Arc<dyn AnthropophagyLlmPort> = Arc::new(UnifiedAnthropophagyLlmGateway::new(
            runtime,
            router,
            cloud_arena,
            workspaces_root.clone(),
        ));

        let initial_rl = GitHubRateLimitDto {
            token_configured: resolve_github_token().is_some(),
            ..Default::default()
        };

        Ok(Self {
            store,
            config,
            harvester,
            events_tx,
            llm,
            active_runs: Arc::new(RwLock::new(HashMap::new())),
            sidecars_cache: Arc::new(RwLock::new(None)),
            last_github_rate_limit: Arc::new(RwLock::new(initial_rl)),
            workspaces_root,
            workspace_root,
            ephemeral_test_dir,
        })
    }

    async fn open_in_memory_store(uri: &str) -> Result<AnthropophagyStore, String> {
        // AnthropophagyStore::open handles create_dir_all on parent; for URI without '/', pass Path directly
        AnthropophagyStore::open(Path::new(uri))
            .await
            .map_err(|e| e.to_string())
    }

    /// Replaces the LLM port implementation (useful for deterministic unit/integration tests).
    pub fn with_llm_port(mut self, llm: Arc<dyn AnthropophagyLlmPort>) -> Self {
        self.llm = llm;
        self
    }

    pub fn store(&self) -> &AnthropophagyStore {
        &self.store
    }

    pub fn config(&self) -> &AnthropophagyConfigStore {
        &self.config
    }

    pub fn harvester(&self) -> &HarvesterEngine {
        &self.harvester
    }

    pub fn workspace_root(&self) -> &Path {
        &self.workspace_root
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AnthropophagySseEvent> {
        self.events_tx.subscribe()
    }

    pub fn emit_event(&self, event: AnthropophagySseEvent) {
        let _ = self.events_tx.send(event);
    }

    pub async fn active_run_ids(&self) -> Vec<String> {
        self.active_runs.read().await.keys().cloned().collect()
    }

    /// Returns cached sidecar binary health probes (refreshed every 10 minutes or on demand).
    pub async fn get_sidecars_health(&self, force_refresh: bool) -> Vec<SidecarHealthDto> {
        if !force_refresh {
            let guard = self.sidecars_cache.read().await;
            if let Some((fetched_at, ref list)) = *guard {
                if fetched_at.elapsed() < SIDECARS_CACHE_TTL {
                    return list.clone();
                }
            }
        }
        let fresh = souls_anthropophagy::check_sidecars_health(
            self.harvester.config().assets_root.as_deref(),
        )
        .await;
        let mut guard = self.sidecars_cache.write().await;
        *guard = Some((Instant::now(), fresh.clone()));
        fresh
    }

    /// Returns the most recently observed GitHub API rate-limit telemetry.
    pub async fn github_rate_limit(&self) -> GitHubRateLimitDto {
        let mut rl = self.last_github_rate_limit.read().await.clone();
        rl.token_configured = resolve_github_token().is_some();
        rl
    }

    pub fn make_orchestrator(&self) -> AnthropophagyOrchestrator {
        AnthropophagyOrchestrator::new(
            self.store.clone(),
            self.config.clone(),
            self.harvester.clone(),
            GitHubRadarClient::new(resolve_github_token()),
            Arc::clone(&self.llm),
            Arc::new(BroadcastAnthropophagySink::new(self.events_tx.clone())),
        )
    }

    /// Starts an asynchronous batch/single-repo run and immediately returns `(run_id, estimate)`.
    pub async fn start_background_run(
        &self,
        req: BatchRunRequestDto,
    ) -> Result<(String, BatchCostEstimateDto), String> {
        let orch = self.make_orchestrator();
        let estimate = orch
            .estimate_batch_cost(&req)
            .await
            .map_err(|e| e.to_string())?;
        let seq = TEST_ANTHRO_SEQ.fetch_add(1, Ordering::Relaxed);
        let run_id = format!("anthro_run_{}_{}", chrono::Utc::now().timestamp(), seq);
        let cancel_flag = Arc::new(AtomicBool::new(false));

        let runs_map = Arc::clone(&self.active_runs);
        let rl_target = Arc::clone(&self.last_github_rate_limit);
        let run_id_bg = run_id.clone();
        let cancel_bg = Arc::clone(&cancel_flag);
        let mut guard = self.active_runs.write().await;
        let handle = tokio::spawn(async move {
            let res = orch.execute_run(run_id_bg.clone(), req, cancel_bg).await;
            let observed_rl = orch.radar.rate_limit();
            if observed_rl.limit.unwrap_or(0) > 0 {
                let mut rl_guard = rl_target.write().await;
                *rl_guard = observed_rl;
            }
            if let Err(err) = res {
                warn!("Anthropophagy background run '{}' failed: {err}", run_id_bg);
            }
            let mut rm = runs_map.write().await;
            rm.remove(&run_id_bg);
        });
        guard.insert(
            run_id.clone(),
            ActiveRunEntry {
                cancel: cancel_flag,
                handle,
            },
        );

        Ok((run_id, estimate))
    }

    /// Signals cooperative cancellation to an active run.
    pub async fn cancel_run(&self, run_id: &str) -> bool {
        let guard = self.active_runs.read().await;
        if let Some(entry) = guard.get(run_id) {
            entry.cancel.store(true, Ordering::SeqCst);
            true
        } else {
            false
        }
    }

    /// Signals cancellation across all active runs and returns count signalled.
    pub async fn cancel_all_active_runs(&self) -> usize {
        let guard = self.active_runs.read().await;
        for entry in guard.values() {
            entry.cancel.store(true, Ordering::SeqCst);
        }
        guard.len()
    }

    /// Cleanly drains active runs, removes ephemeral workspaces, truncates WAL, and closes DB pool.
    pub async fn shutdown(&self) -> Result<(), String> {
        let drained: Vec<ActiveRunEntry> = {
            let mut guard = self.active_runs.write().await;
            for entry in guard.values() {
                entry.cancel.store(true, Ordering::SeqCst);
            }
            guard.drain().map(|(_, entry)| entry).collect()
        };

        for mut entry in drained {
            if tokio::time::timeout(Duration::from_secs(5), &mut entry.handle)
                .await
                .is_err()
            {
                entry.handle.abort();
            }
        }

        let ws_root = self.workspaces_root.clone();
        let _ = tokio::task::spawn_blocking(move || cleanup_orphaned_workspaces(&ws_root)).await;

        let ckpt_res = self
            .store
            .checkpoint_wal_truncate()
            .await
            .map_err(|e| e.to_string());
        self.store.pool().close().await;
        ckpt_res
    }

    /// Executes the `$0.00` Cognitive Catnap drift check via GitHub ETag Radar on analyzed repos.
    /// Returns `(checked_count, drift_detected_count, preempted)`.
    pub async fn run_catnap_drift_check(
        &self,
        max_repos: usize,
        preempt_flag: Option<&AtomicBool>,
        preempt_notify: Option<Arc<Notify>>,
    ) -> Result<(usize, usize, bool), String> {
        let page = self
            .store
            .query_solutions(&AnthropophagyQueryFilterDto {
                sort_by: Some("updated_at".to_string()),
                sort_desc: false,
                limit: Some(500),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        // Oldest-updated first (SQL ORDER BY updated_at ASC) to prevent starvation when capped by `max_repos`
        let candidates: Vec<_> = page
            .items
            .into_iter()
            .filter(|r| {
                !r.analyzed_version.trim().is_empty()
                    && matches!(
                        r.pipeline_status,
                        PipelineStatus::ReadyForHitlDecision
                            | PipelineStatus::ApprovedForDeepAnalysis
                            | PipelineStatus::InspirationReference
                            | PipelineStatus::Watchlist
                    )
            })
            .take(max_repos.max(1))
            .collect();

        let radar = GitHubRadarClient::new(resolve_github_token());
        let mut checked = 0usize;
        let mut drifts = 0usize;

        for item in candidates {
            if preempt_flag.is_some_and(|f| f.load(Ordering::Relaxed)) {
                return Ok((checked, drifts, true));
            }
            let Ok(canon) = normalize_repo_url(&item.repo_url) else {
                continue;
            };
            let prev_snap = self
                .store
                .get_repo_radar_snapshot(&item.project_name)
                .await
                .ok()
                .flatten();
            let prev_etag = prev_snap.as_ref().and_then(|s| s.etag.as_deref());

            let fetch_res = match preempt_notify {
                Some(ref notify) => {
                    let notified = notify.notified();
                    tokio::select! {
                        biased;
                        _ = notified => {
                            return Ok((checked, drifts, true));
                        }
                        res = radar.fetch_repo_radar(
                            &canon.owner,
                            &canon.repo,
                            prev_etag,
                            &item.analyzed_version,
                        ) => res,
                    }
                }
                None => {
                    radar
                        .fetch_repo_radar(
                            &canon.owner,
                            &canon.repo,
                            prev_etag,
                            &item.analyzed_version,
                        )
                        .await
                }
            };

            let rl = radar.rate_limit();
            {
                let mut rl_guard = self.last_github_rate_limit.write().await;
                *rl_guard = rl;
            }

            match fetch_res {
                Ok(snap) => {
                    checked += 1;
                    if snap.not_modified {
                        // Bump `updated_at` even on HTTP 304 so oldest-first drift rotation never starves repos beyond `max_repos`.
                        let now_ts = chrono::Utc::now().timestamp();
                        let _ = sqlx::query(
                            "UPDATE anthropophagy_repos SET updated_at = ? WHERE project_name = ?",
                        )
                        .bind(now_ts)
                        .bind(&item.project_name)
                        .execute(self.store.pool())
                        .await;
                    } else {
                        match self
                            .store
                            .update_repo_radar_meta(
                                &item.project_name,
                                snap.etag.as_deref(),
                                snap.latest_online_version.as_deref(),
                                snap.version_drift_detected,
                                snap.stars_count,
                                &snap.spdx_license,
                                snap.license_policy,
                            )
                            .await
                        {
                            Ok(()) => {
                                if snap.version_drift_detected {
                                    drifts += 1;
                                    self.emit_event(AnthropophagySseEvent::DriftDetected {
                                        project_name: item.project_name.clone(),
                                        analyzed_version: item.analyzed_version.clone(),
                                        latest_online_version: snap
                                            .latest_online_version
                                            .unwrap_or_default(),
                                    });
                                }
                            }
                            Err(e) => {
                                warn!(
                                    "Anthropophagy Catnap failed to persist radar meta for '{}': {e}",
                                    item.project_name
                                );
                            }
                        }
                    }
                }
                Err(e) => {
                    warn!(
                        "Anthropophagy Catnap drift check skipped '{}': {e}",
                        item.project_name
                    );
                }
            }
        }

        Ok((checked, drifts, false))
    }

    /// Exports filtered Master Table rows in RFC 4180 CSV format.
    pub async fn export_solutions_csv(
        &self,
        mut filter: AnthropophagyQueryFilterDto,
    ) -> Result<String, String> {
        filter.limit = Some(500);
        let page = self
            .store
            .query_solutions(&filter)
            .await
            .map_err(|e| e.to_string())?;

        let mut out = String::from(
            "project_name,repo_url,batch_id,pipeline_status,human_decision,human_priority,spdx_license,license_policy_status,stars_count,analyzed_version,terminal_classification,cannibalization_action,category_macro,category_sub,score_overall_fit,score_human_flow_value,score_novelty_delta,score_architectural_priority,score_absorption_readiness,embargo_status,executive_verdict,gold_to_extract,transplantable_core,existing_engine_overlap,primary_risk,red_line_constraint,human_notes\n",
        );

        for s in &page.items {
            let fields = [
                csv_escape(&s.project_name),
                csv_escape(&s.repo_url),
                csv_escape(&s.batch_id),
                csv_escape(s.pipeline_status.as_str()),
                csv_escape(&enum_slug(&s.human_decision)),
                csv_escape(&enum_slug(&s.human_priority)),
                csv_escape(&s.spdx_license),
                csv_escape(&enum_slug(&s.license_policy_status)),
                s.stars_count.to_string(),
                csv_escape(&s.analyzed_version),
                csv_escape(&enum_slug(&s.terminal_classification)),
                csv_escape(&enum_slug(&s.cannibalization_action)),
                csv_escape(&enum_slug(&s.category_macro)),
                csv_escape(&s.category_sub),
                format!("{:.1}", s.score_overall_fit),
                s.score_human_flow_value.to_string(),
                s.score_novelty_delta.to_string(),
                format!("{:.1}", s.score_architectural_priority),
                format!("{:.1}", s.score_absorption_readiness),
                csv_escape(&enum_slug(&s.embargo_status)),
                csv_escape(&s.executive_verdict),
                csv_escape(&s.gold_to_extract),
                csv_escape(&s.transplantable_core),
                csv_escape(&s.existing_engine_overlap),
                csv_escape(&s.primary_risk),
                csv_escape(&s.red_line_constraint),
                csv_escape(s.human_notes.as_deref().unwrap_or("")),
            ];
            out.push_str(&fields.join(","));
            out.push('\n');
        }
        Ok(out)
    }

    /// Exports a Pre-F5 Spec Dossier in Markdown ready for deep analysis or worker handoff.
    pub async fn export_dossier_markdown(
        &self,
        project_name: &str,
    ) -> Result<String, AnthropophagyError> {
        let norm = normalize_project_name_arg(project_name);
        let cfg = self.config.clone();
        let weights = tokio::task::spawn_blocking(move || cfg.load_scoring_weights())
            .await
            .ok()
            .and_then(|r| r.ok())
            .unwrap_or_default();
        let dossier = self.store.get_dossier(&norm, &weights).await?;
        Ok(format_dossier_markdown(
            &dossier.solution,
            &dossier.score_breakdown,
        ))
    }
}

fn format_dossier_markdown(
    s: &AnthropophagySolutionDto,
    breakdown: &[souls_protocol::ScoreBreakdownItemDto],
) -> String {
    let mut md = format!(
        "# Spec Dossier — {project}\n\n\
         - **URL:** {url}\n\
         - **Batch:** `{batch}` | **Versão:** `{ver}` | **Stars:** {stars} | **Licença:** `{spdx}` (`{lic:?}`)\n\
         - **Status:** `{status}` | **Decisão Humana:** `{dec:?}` ({prio:?})\n\
         - **Classificação IA:** `{term:?}` | **Ação:** `{act:?}` | **Categoria:** `{cat:?}` / `{sub}`\n\
         - **Score Overall Fit:** **{fit:.1}/10** | Human Flow: **{hf}/10** | Novelty Delta: **{nd}/10** | Embargo: `{embargo:?}`\n\n\
         ## Veredito Executivo\n{verdict}\n\n\
         ## Sobreposição com o Souls Engine Atual\n{overlap}\n\n\
         ## Ouro a Extrair & Núcleo Transplantável\n- **Ouro:** {gold}\n- **Deep Pattern:** {deep}\n- **Core:** {core}\n- **Heurística / Matemática:** {heur}\n- **Papel Exato de Integração:** {role}\n\n\
         ## Riscos, Red Lines & Fronteiras\n- **Risco Primário:** {risk}\n- **Red Line:** {red_line}\n- **Onde IA Não Deve Entrar:** {no_ai}\n\n\
         ## Explicabilidade do Score\n",
        project = s.project_name,
        url = s.repo_url,
        batch = s.batch_id,
        ver = s.analyzed_version,
        stars = s.stars_count,
        spdx = s.spdx_license,
        lic = s.license_policy_status,
        status = s.pipeline_status.as_str(),
        dec = s.human_decision,
        prio = s.human_priority,
        term = s.terminal_classification,
        act = s.cannibalization_action,
        cat = s.category_macro,
        sub = s.category_sub,
        fit = s.score_overall_fit,
        hf = s.score_human_flow_value,
        nd = s.score_novelty_delta,
        embargo = s.embargo_status,
        verdict = s.executive_verdict,
        overlap = s.existing_engine_overlap,
        gold = s.gold_to_extract,
        deep = s.deep_pattern,
        core = s.transplantable_core,
        heur = s.logic_math_heuristic,
        role = s.integration_exact_role,
        risk = s.primary_risk,
        red_line = s.red_line_constraint,
        no_ai = s.where_ai_should_not_enter,
    );

    for item in breakdown {
        md.push_str(&format!(
            "- {}: `{}/10` × `{:.2}` = `{:+.2}`\n",
            item.label_pt, item.raw_score, item.weight, item.contribution
        ));
    }

    if !s.must_components_architecture.is_empty()
        || !s.must_components_product_ux.is_empty()
        || !s.must_components_operations.is_empty()
    {
        md.push_str("\n## Componentes Obrigatórios\n");
        for item in &s.must_components_product_ux {
            md.push_str(&format!("- [Produto/UX] {item}\n"));
        }
        for item in &s.must_components_architecture {
            md.push_str(&format!("- [Arquitetura] {item}\n"));
        }
        for item in &s.must_components_operations {
            md.push_str(&format!("- [Operações] {item}\n"));
        }
    }

    if !s.do_not_absorb.is_empty() || !s.detected_toxic_deps.is_empty() {
        md.push_str("\n## Quarentena — Não Absorver\n");
        for item in &s.detected_toxic_deps {
            md.push_str(&format!("- [Dependência Tóxica] {item}\n"));
        }
        for item in &s.do_not_absorb {
            md.push_str(&format!("- [Descartar] {item}\n"));
        }
    }

    if let Some(notes) = s.human_notes.as_deref().filter(|n| !n.trim().is_empty()) {
        md.push_str(&format!("\n## Notas do Operador (HITL)\n{notes}\n"));
    }

    md
}

pub(crate) fn csv_escape(s: &str) -> String {
    let mut clean = s.replace(['\r', '\n'], " ");
    if clean
        .trim_start()
        .starts_with(['=', '+', '-', '@'])
    {
        clean.insert(0, '\'');
    }
    if clean.contains([',', '"']) {
        format!("\"{}\"", clean.replace('"', "\"\""))
    } else {
        clean
    }
}

fn enum_slug<T: serde::Serialize>(val: &T) -> String {
    serde_json::to_value(val)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Estimates cost for an already-resolved preset cleanly when needed by tests/helpers.
pub fn default_budget_for_preset(preset: StagePreset) -> f64 {
    match preset {
        StagePreset::Economic => 0.25,
        StagePreset::Balanced => 2.00,
        StagePreset::MaxPrecision => 10.00,
    }
}

#[cfg(test)]
mod alfandega_turno_e_tests {
    use super::estimate_cloud_cost_usd;

    #[test]
    fn test_direct_frontier_models_use_real_pricing_above_fallback() {
        let fallback = (1_000_000.0 * 0.30 + 1_000_000.0 * 1.0) / 1_000_000.0;
        let claude = estimate_cloud_cost_usd("claude-3-7-sonnet", 1_000_000, 0, 1_000_000);
        let gpt = estimate_cloud_cost_usd("gpt-4o", 1_000_000, 0, 1_000_000);
        assert!(
            claude > fallback * 3.0,
            "expected claude-3-7-sonnet pricing > 3x fallback, got {claude}"
        );
        assert!(
            gpt > fallback * 3.0,
            "expected gpt-4o pricing > 3x fallback, got {gpt}"
        );
    }
}
