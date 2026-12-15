//! Handler for `POST /v1/chat/completions` OpenAI-compatible endpoint.
//!
//! Features:
//! - Full OpenAI API contract compliance (Sync JSON and SSE Streaming).
//! - Native OpenAI agentic `tools`, `tool_choice`, `tool_calls`, `role: "tool"`, and multimodal/null `content`.
//! - Automatic `model: "auto"` resolution (compact CPU worker for triage vs pinned agentic GGUF).
//! - Managed warm `llama-server --jinja` proxy with WDDM/NVML fallback & `llama-completion` fallback.
//! - Non-blocking FinOps MPSC outcome recording for ParetoBandit and E³ metric.
//! - Silicon protection: `tx.is_closed()` client disconnect cancellation in streaming mode.
//! - RAII `ConnectionGuard` tracking on all execution paths.

use std::convert::Infallible;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Json, Response};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio_stream::wrappers::ReceiverStream;
use tracing::{info, warn};

use souls_inference_runtime::{heal_json_response, GenParams};
use souls_model_router::metrics::TaskOutcome;
use souls_model_router::priors::current_timestamp_sec;

use crate::state::AppState;

/// OpenAI Chat Message format supporting `string`, `null`, content arrays, and tool calls.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl ChatMessage {
    /// Extracts flattened text for token counting, category classification, and `llama-completion` fallback.
    pub fn text_for_telemetry(&self) -> String {
        let mut parts = Vec::new();
        if let Some(ref c) = self.content {
            match c {
                Value::String(s) => {
                    if !s.is_empty() {
                        parts.push(s.clone());
                    }
                }
                Value::Array(arr) => {
                    for item in arr {
                        if let Some(t) = item.get("text").and_then(Value::as_str) {
                            parts.push(t.to_string());
                        } else if let Some(s) = item.as_str() {
                            parts.push(s.to_string());
                        }
                    }
                }
                Value::Null => {}
                other => parts.push(other.to_string()),
            }
        }
        if let Some(ref tc) = self.tool_calls {
            parts.push(tc.to_string());
        }
        parts.join(" ")
    }
}

/// JSON Schema / Response Format specifier.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseFormat {
    #[serde(rename = "type")]
    pub format_type: Option<String>,
    pub json_schema: Option<Value>,
}

/// Incoming Chat Completion payload (OpenAI-compatible with tool calling).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionRequest {
    #[serde(default)]
    pub model: Option<String>,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub top_p: Option<f32>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub stream: bool,
    #[serde(default)]
    pub response_format: Option<ResponseFormat>,
    #[serde(default)]
    pub stop: Option<Vec<String>>,
    #[serde(default)]
    pub tools: Option<Value>,
    #[serde(default)]
    pub tool_choice: Option<Value>,
    #[serde(default)]
    pub parallel_tool_calls: Option<bool>,
    #[serde(default)]
    pub stream_options: Option<Value>,
    #[serde(default)]
    pub chat_template_kwargs: Option<Value>,
    #[serde(default)]
    pub cache_prompt: Option<bool>,
    #[serde(default)]
    pub seed: Option<u64>,
}

/// Choice in standard non-streaming response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatChoice {
    pub index: usize,
    pub message: ChatMessage,
    pub finish_reason: String,
}

/// Prompt token details breakdown (OpenAI-compatible prefix cache telemetry).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptTokensDetails {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub padded_tokens: Option<u32>,
}

/// Usage statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageInfo {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prompt_tokens_details: Option<PromptTokensDetails>,
}

/// Non-streaming Chat Completion response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionResponse {
    pub id: String,
    pub object: &'static str,
    pub created: i64,
    pub model: String,
    pub choices: Vec<ChatChoice>,
    pub usage: UsageInfo,
}

/// Delta payload for SSE chunk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaContent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

/// Chunk choice for SSE stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatChunkChoice {
    pub index: usize,
    pub delta: DeltaContent,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
}

/// Streaming Chat Completion Chunk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatCompletionChunk {
    pub id: String,
    pub object: &'static str,
    pub created: i64,
    pub model: String,
    pub choices: Vec<ChatChunkChoice>,
}

/// Resolves `"auto"` / `"souls-auto"` / `"souls/auto-worker"` / empty model into the optimal local GGUF slug.
pub fn resolve_auto_local_model(
    requested: Option<&str>,
    has_tools: bool,
    prompt_tokens: u32,
    task_category: &str,
) -> String {
    if let Some(raw) = requested {
        let trimmed = raw.trim();
        if !trimmed.is_empty()
            && !trimmed.eq_ignore_ascii_case("auto")
            && !trimmed.eq_ignore_ascii_case("souls-auto")
            && !trimmed.eq_ignore_ascii_case("souls/auto-worker")
        {
            return trimmed.to_string();
        }
    }

    let inventory = souls_llm_local_arena::LocalModelInventory::scan();
    let models = inventory.list_models();
    if models.is_empty() {
        return "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s".to_string();
    }

    // Simple short non-tool, non-code triage -> prefer compact CPU AVX2 worker
    if !has_tools && prompt_tokens <= 1_200 && task_category != "code" {
        for preferred in [
            "smollm2-360m-instruct-q8-0",
            "qwen2-5-coder-0-5b-instruct-q4-k-m",
            "temper-1-1-5b-q4-k-m",
        ] {
            if models.iter().any(|m| m.model_id == preferred) {
                return preferred.to_string();
            }
        }
    }

    // Agentic / tool-calling / coding -> prefer pinned Qwen3.5 4B Agentic Coder
    for preferred in [
        "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s",
        "arch-function-chat-3b-q5-k-m",
        "phi-4-mini-instruct-q4-k-m",
        "hermes-3-llama-3.2-3b-q4-k-m",
    ] {
        if models.iter().any(|m| m.model_id == preferred) {
            return preferred.to_string();
        }
    }

    models
        .iter()
        .find(|m| souls_model_router::ToolCapableGate::allows(has_tools, &m.model_id, ""))
        .or_else(|| models.first())
        .map(|m| m.model_id.clone())
        .unwrap_or_else(|| "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s".to_string())
}

/// Resolves `souls/auto-worker` strictly within local silicon (CPU AVX2 vs dGPU Tier 1)
/// using `ParetoBanditRouter` + Watchdog NVML + `ToolCapableGate` (zero cloud proxy).
pub async fn resolve_souls_auto_worker_model(
    state: &AppState,
    requested: Option<&str>,
    has_tools: bool,
    prompt_tokens: u32,
    task_category: &str,
) -> String {
    if let Some(raw) = requested {
        let trimmed = raw.trim();
        if !trimmed.is_empty()
            && !trimmed.eq_ignore_ascii_case("auto")
            && !trimmed.eq_ignore_ascii_case("souls-auto")
            && !trimmed.eq_ignore_ascii_case("souls/auto-worker")
        {
            return trimmed.to_string();
        }
    }

    let mut ctx = souls_model_router::TaskContext::new(
        "auto_worker",
        "v1_chat_completions",
        task_category,
        prompt_tokens,
        512,
    )
    .with_tools(has_tools)
    .with_privacy_tier("local_only");
    if has_tools || task_category == "code" {
        ctx = ctx.with_code_generation(true, None);
    }

    // Execute route_task on a dedicated current-thread runtime to isolate its !Send ThreadRng future
    let router = std::sync::Arc::clone(&state.router);
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let res = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()
            .map(|rt| rt.block_on(async move { router.route_task(&ctx).await }));
        if let Some(decision_res) = res {
            let _ = tx.send(decision_res);
        }
    });

    if let Ok(Ok(decision)) = rx.await {
        if !souls_model_router::is_synthetic_placeholder_arm(&decision.model_id)
            && decision.cost_ladder_rung == souls_model_router::CostLadderRung::Rung1LocalSilicon
            && souls_model_router::ToolCapableGate::allows(has_tools, &decision.model_id, "")
        {
            return decision.model_id;
        }
    }

    resolve_auto_local_model(requested, has_tools, prompt_tokens, task_category)
}

/// Builds the upstream OpenAI-compatible JSON body preserving `messages`, `tools`, `tool_choice`, and `response_format`.
pub fn build_upstream_openai_body(payload: &ChatCompletionRequest, model_name: &str, stream: bool) -> Value {
    let mut body = json!({
        "model": model_name,
        "messages": payload.messages,
        "temperature": payload.temperature.unwrap_or(0.2),
        "top_p": payload.top_p.unwrap_or(0.95),
        "max_tokens": payload.max_tokens.unwrap_or(2048),
        "stream": stream,
    });
    if let Some(obj) = body.as_object_mut() {
        if let Some(ref tools) = payload.tools {
            obj.insert("tools".to_string(), tools.clone());
        }
        if let Some(ref tc) = payload.tool_choice {
            obj.insert("tool_choice".to_string(), tc.clone());
        }
        if let Some(ptc) = payload.parallel_tool_calls {
            obj.insert("parallel_tool_calls".to_string(), json!(ptc));
        }
        if let Some(ref stop) = payload.stop {
            if !stop.is_empty() {
                obj.insert("stop".to_string(), json!(stop));
            }
        }
        if let Some(ref rf) = payload.response_format {
            obj.insert("response_format".to_string(), serde_json::to_value(rf).unwrap_or(Value::Null));
        }
        if let Some(ref ctk) = payload.chat_template_kwargs {
            obj.insert("chat_template_kwargs".to_string(), ctk.clone());
        }
        obj.insert("cache_prompt".to_string(), json!(payload.cache_prompt.unwrap_or(true)));
        if let Some(seed) = payload.seed {
            obj.insert("seed".to_string(), json!(seed));
        }
        if stream {
            let so = payload
                .stream_options
                .clone()
                .unwrap_or_else(|| json!({"include_usage": true}));
            obj.insert("stream_options".to_string(), so);
        }
    }
    body
}

fn resolve_upstream_http_timeout_secs() -> u64 {
    std::env::var("SOULS_UPSTREAM_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|&s| s >= 30)
        .unwrap_or(900)
}

/// Extracts real server `usage` token counts (never SSE chunk count) and surfaces
/// `llama-server` `timings.cache_n` into OpenAI `usage.prompt_tokens_details.cached_tokens`.
pub fn normalize_upstream_usage_and_cache(parsed: &mut Value) -> (Option<u32>, Option<u32>, Option<u32>) {
    let cache_n = parsed
        .get("timings")
        .and_then(|t| t.get("cache_n"))
        .and_then(Value::as_u64)
        .map(|n| n as u32);

    if let Some(cn) = cache_n.filter(|&n| n > 0) {
        if let Some(usage_obj) = parsed.get_mut("usage").and_then(Value::as_object_mut) {
            let details = usage_obj
                .entry("prompt_tokens_details")
                .or_insert_with(|| json!({}));
            if let Some(d_obj) = details.as_object_mut() {
                let existing = d_obj
                    .get("cached_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                if existing == 0 {
                    d_obj.insert("cached_tokens".to_string(), json!(cn));
                }
            }
        }
    }

    let pt = parsed
        .get("usage")
        .and_then(|u| u.get("prompt_tokens"))
        .and_then(Value::as_u64)
        .map(|n| n as u32);
    let ct = parsed
        .get("usage")
        .and_then(|u| u.get("completion_tokens"))
        .and_then(Value::as_u64)
        .map(|n| n as u32);
    let cached = parsed
        .get("usage")
        .and_then(|u| u.get("prompt_tokens_details"))
        .and_then(|d| d.get("cached_tokens"))
        .and_then(Value::as_u64)
        .map(|n| n as u32)
        .or(cache_n);

    (pt, ct, cached)
}

/// POST /v1/chat/completions handler.
pub async fn chat_completions_handler(
    State(state): State<AppState>,
    Json(payload): Json<ChatCompletionRequest>,
) -> Response {
    let conn_guard = state.acquire_connection();

    if payload.messages.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": {
                    "message": "Messages array cannot be empty.",
                    "type": "invalid_request_error"
                }
            })),
        )
            .into_response();
    }

    if payload
        .model
        .as_deref()
        .is_some_and(|m| m.trim().starts_with("souls/moa:"))
    {
        drop(conn_guard);
        return crate::moa_local::handle_moa_chat_completion(state, payload).await;
    }

    let prompt = payload
        .messages
        .iter()
        .map(|m| format!("{}: {}", m.role, m.text_for_telemetry()))
        .collect::<Vec<_>>()
        .join("\n");

    let has_tools = payload
        .tools
        .as_ref()
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty());

    let lower_prompt = prompt.to_lowercase();
    let task_category = if lower_prompt.contains("code")
        || lower_prompt.contains("fn ")
        || lower_prompt.contains("def ")
        || has_tools
    {
        "code"
    } else {
        "chat"
    };

    let preliminary_tokens = ((prompt.len() / 4).max(1)) as u32;
    let model_name = resolve_souls_auto_worker_model(
        &state,
        payload.model.as_deref(),
        has_tools,
        preliminary_tokens,
        task_category,
    )
    .await;

    let packaging = state.runtime.package_prompt(&prompt, &model_name);
    let prompt_tokens = packaging.raw_token_estimate as u32;
    let padded_tokens = packaging.padded_token_boundary as u32;

    info!(
        "Chat request packaging: model='{}', tools={}, prompt_tokens={}, padded_boundary={} (PadTokenId={}, 64Aligned={})",
        model_name, has_tools, prompt_tokens, padded_tokens, packaging.pad_token_id, packaging.is_64_aligned
    );

    let completion_id = format!(
        "chatcmpl-{}",
        souls_core::fs::validate_canonical_path(&souls_core::paths::workspace_root())
            .map(|_| uuid_like_id())
            .unwrap_or_else(|_| uuid_like_id())
    );
    let created_ts = current_timestamp_sec();

    let mut params = GenParams {
        max_tokens: payload.max_tokens.unwrap_or(2048),
        temperature: payload.temperature.unwrap_or(0.2),
        top_p: payload.top_p.unwrap_or(0.95),
        stop_sequences: payload.stop.clone().unwrap_or_default(),
        json_schema: None,
    };

    if let Some(ref rf) = payload.response_format {
        if let Some(ref schema) = rf.json_schema {
            params.json_schema = Some(schema.clone());
        } else if rf.format_type.as_deref() == Some("json_object") {
            params.json_schema = Some(serde_json::json!({
                "type": "object"
            }));
        }
    }

    if payload.stream {
        handle_streaming_completion(
            state,
            conn_guard,
            payload,
            prompt,
            model_name,
            completion_id,
            created_ts,
            params,
            prompt_tokens,
            padded_tokens,
            task_category,
        )
        .await
    } else {
        handle_sync_completion(
            state,
            payload,
            prompt,
            model_name,
            completion_id,
            created_ts,
            params,
            prompt_tokens,
            padded_tokens,
            task_category,
        )
        .await
    }
}

/// Resolves upstream native llama-server endpoint URL (default: http://127.0.0.1:8080).
pub fn resolve_llama_server_endpoint() -> String {
    if let Ok(endpoint) = std::env::var("SOULS_LLAMA_SERVER_URL") {
        return endpoint.trim_end_matches('/').to_string();
    }
    let port = std::env::var("SOULS_LLAMA_SERVER_PORT")
        .or_else(|_| std::env::var("LLAMA_ARG_PORT"))
        .unwrap_or_else(|_| "8080".to_string());
    format!("http://127.0.0.1:{port}")
}

/// Checks if an upstream native llama-server instance is responsive.
pub async fn probe_upstream_llama_server(client: &reqwest::Client, endpoint: &str) -> bool {
    let health_url = format!("{endpoint}/health");
    match client
        .get(&health_url)
        .timeout(std::time::Duration::from_millis(350))
        .send()
        .await
    {
        Ok(resp) => resp.status().is_success(),
        Err(_) => false,
    }
}

fn should_skip_upstream_in_test() -> bool {
    std::env::var("SOULS_TEST_MODE")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
        && std::env::var("SOULS_TEST_ALLOW_UPSTREAM").is_err()
}

/// Ensures an upstream warm `llama-server --jinja` is ready (if available and not in test mode).
pub(crate) async fn ensure_upstream_warm_server_endpoint(
    state: &AppState,
    client: &reqwest::Client,
    model_name: &str,
) -> Option<String> {
    if should_skip_upstream_in_test() {
        return None;
    }

    let endpoint = resolve_llama_server_endpoint();
    if let Some(model_path) =
        souls_llm_local_arena::LocalModelInventory::scan().resolve_model_path(model_name)
    {
        match state
            .runtime
            .warm_server()
            .ensure_model_ready(&model_path, model_name, None)
            .await
        {
            Ok(status) => return Some(status.endpoint),
            Err(e) => {
                warn!("Warm llama-server unavailable for '{}': {e}", model_name);
            }
        }
    }

    if probe_upstream_llama_server(client, &endpoint).await {
        return Some(endpoint);
    }

    None
}

#[allow(clippy::too_many_arguments)]
fn spawn_outcome_recording(
    router: Arc<souls_model_router::ParetoBanditRouter>,
    completion_id: String,
    model_name: String,
    task_category: &'static str,
    success: bool,
    elapsed_ms: f64,
    prompt_tokens: u32,
    completion_tokens: u32,
) {
    let outcome = TaskOutcome {
        task_id: completion_id.clone(),
        tier_name: model_name,
        task_category: task_category.to_string(),
        success,
        structural_score: if success { 1.0 } else { 0.0 },
        direct_cost_usd: 0.0,
        latency_ms: elapsed_ms,
        tokens_input: prompt_tokens,
        tokens_output: completion_tokens,
        is_rate_limit: false,
        retry_after_secs: None,
    };

    tokio::spawn(async move {
        if let Err(e) = router.record_outcome(&completion_id, &outcome).await {
            warn!("Failed to record outcome via MPSC: {e}");
        }
    });
}

/// Handles non-streaming JSON response (preserving `tool_calls` from upstream `llama-server`).
#[allow(clippy::too_many_arguments)]
async fn handle_sync_completion(
    state: AppState,
    payload: ChatCompletionRequest,
    prompt: String,
    model_name: String,
    completion_id: String,
    created_ts: i64,
    params: GenParams,
    prompt_tokens: u32,
    padded_tokens: u32,
    task_category: &'static str,
) -> Response {
    let client = reqwest::Client::new();

    // 1. Primary agentic path: forward full OpenAI payload (with tools/tool_calls) to warm llama-server
    if let Some(upstream_endpoint) =
        ensure_upstream_warm_server_endpoint(&state, &client, &model_name).await
    {
        let gpu_lock = crate::moa_local::acquire_moa_gpu_lock_handle();
        let _gpu_guard = gpu_lock.lock().await;
        let infer_start = Instant::now();
        let req_body = build_upstream_openai_body(&payload, &model_name, false);
        let timeout_secs = resolve_upstream_http_timeout_secs();
        match client
            .post(format!("{upstream_endpoint}/v1/chat/completions"))
            .json(&req_body)
            .timeout(std::time::Duration::from_secs(timeout_secs))
            .send()
            .await
        {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(mut json_resp) = resp.json::<Value>().await {
                    if let Some(obj) = json_resp.as_object_mut() {
                        obj.insert("model".to_string(), json!(model_name));
                    }
                    let (u_pt, u_ct, _) = normalize_upstream_usage_and_cache(&mut json_resp);
                    let completion_tokens = u_ct.unwrap_or(64);
                    spawn_outcome_recording(
                        Arc::clone(&state.router),
                        completion_id,
                        model_name,
                        task_category,
                        true,
                        infer_start.elapsed().as_millis() as f64,
                        u_pt.unwrap_or(prompt_tokens),
                        completion_tokens,
                    );
                    return (StatusCode::OK, Json(json_resp)).into_response();
                }
            }
            Ok(resp) => {
                warn!("Upstream llama-server sync HTTP {}: falling back to llama-completion", resp.status());
            }
            Err(e) => {
                warn!("Upstream llama-server sync error ({e}): falling back to llama-completion");
            }
        }
    }

    // 2. Fallback path via llama-completion
    let start = Instant::now();
    let gen_res = if let Some(model_path) =
        souls_llm_local_arena::LocalModelInventory::scan().resolve_model_path(&model_name)
    {
        state
            .runtime
            .infer_model_generate(&model_path, &prompt, &params)
            .await
            .map(|out| out.text)
    } else {
        state.runtime.infer_tier1_generate(&prompt, &params).await
    };

    let raw_text = match gen_res {
        Ok(t) => t,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({
                    "error": {
                        "message": format!("Inference error: {e}"),
                        "type": "inference_error"
                    }
                })),
            )
                .into_response();
        }
    };

    let healed_text = if params.json_schema.is_some()
        || raw_text.trim_start().starts_with('{')
        || raw_text.trim_start().starts_with('[')
    {
        match heal_json_response(&raw_text) {
            Ok(v) => v.to_string(),
            Err(_) => raw_text,
        }
    } else {
        raw_text
    };

    let elapsed_ms = start.elapsed().as_millis() as f64;
    let completion_tokens = (healed_text.len() / 4).max(1) as u32;

    spawn_outcome_recording(
        Arc::clone(&state.router),
        completion_id.clone(),
        model_name.clone(),
        task_category,
        true,
        elapsed_ms,
        prompt_tokens,
        completion_tokens,
    );

    let resp = ChatCompletionResponse {
        id: completion_id,
        object: "chat.completion",
        created: created_ts,
        model: model_name,
        choices: vec![ChatChoice {
            index: 0,
            message: ChatMessage {
                role: "assistant".to_string(),
                content: Some(Value::String(healed_text)),
                name: None,
                tool_calls: None,
                tool_call_id: None,
            },
            finish_reason: "stop".to_string(),
        }],
        usage: UsageInfo {
            prompt_tokens,
            completion_tokens,
            total_tokens: prompt_tokens + completion_tokens,
            prompt_tokens_details: Some(PromptTokensDetails {
                cached_tokens: if padded_tokens >= prompt_tokens {
                    Some(padded_tokens - prompt_tokens)
                } else {
                    None
                },
                padded_tokens: Some(padded_tokens),
            }),
        },
    };

    (StatusCode::OK, Json(resp)).into_response()
}

/// Handles SSE streaming response with native upstream `llama-server` passthrough & disconnect cancellation.
#[allow(clippy::too_many_arguments)]
async fn handle_streaming_completion(
    state: AppState,
    conn_guard: crate::state::ConnectionGuard,
    payload: ChatCompletionRequest,
    prompt: String,
    model_name: String,
    completion_id: String,
    created_ts: i64,
    params: GenParams,
    prompt_tokens: u32,
    _padded_tokens: u32,
    task_category: &'static str,
) -> Response {
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(64);

    let stream_model = model_name.clone();
    let stream_cid = completion_id.clone();
    let router = Arc::clone(&state.router);

    tokio::spawn(async move {
        let _stream_guard = conn_guard;
        let client = reqwest::Client::new();

        // 1. Primary path: live SSE streaming passthrough from warm llama-server --jinja
        if let Some(upstream_endpoint) =
            ensure_upstream_warm_server_endpoint(&state, &client, &stream_model).await
        {
            let _gpu_guard = crate::moa_local::acquire_moa_gpu_lock_handle().lock_owned().await;
            let infer_start = Instant::now();
            let req_body = build_upstream_openai_body(&payload, &stream_model, true);
            let timeout_secs = resolve_upstream_http_timeout_secs();
            if let Ok(mut resp) = client
                .post(format!("{upstream_endpoint}/v1/chat/completions"))
                .json(&req_body)
                .timeout(std::time::Duration::from_secs(timeout_secs))
                .send()
                .await
            {
                if resp.status().is_success() {
                    let mut buf = String::new();
                    let mut emitted = 0u32;
                    let mut usage_prompt_tokens: Option<u32> = None;
                    let mut usage_completion_tokens: Option<u32> = None;
                    let mut client_aborted = false;
                    let mut saw_done = false;

                    'stream: while let Ok(Some(chunk)) = resp.chunk().await {
                        if tx.is_closed() {
                            client_aborted = true;
                            break;
                        }
                        buf.push_str(&String::from_utf8_lossy(&chunk));
                        while let Some(pos) = buf.find('\n') {
                            let line = buf[..pos].trim_end_matches('\r').to_string();
                            buf.drain(..=pos);
                            if let Some(data_payload) = line.strip_prefix("data:") {
                                let trimmed = data_payload.trim();
                                if trimmed.is_empty() {
                                    continue;
                                }
                                let out_data = if trimmed == "[DONE]" {
                                    saw_done = true;
                                    "[DONE]".to_string()
                                } else {
                                    emitted += 1;
                                    if let Ok(mut parsed) = serde_json::from_str::<Value>(trimmed) {
                                        if let Some(obj) = parsed.as_object_mut() {
                                            obj.insert("model".to_string(), json!(stream_model));
                                        }
                                        let (u_pt, u_ct, _) = normalize_upstream_usage_and_cache(&mut parsed);
                                        if let Some(pt) = u_pt {
                                            usage_prompt_tokens = Some(pt);
                                        }
                                        if let Some(ct) = u_ct {
                                            usage_completion_tokens = Some(ct);
                                        }
                                        serde_json::to_string(&parsed)
                                            .unwrap_or_else(|_| trimmed.to_string())
                                    } else {
                                        trimmed.to_string()
                                    }
                                };
                                if tx.send(Ok(Event::default().data(out_data))).await.is_err() {
                                    client_aborted = true;
                                    break 'stream;
                                }
                            }
                        }
                    }

                    if !client_aborted && !saw_done {
                        let _ = tx.send(Ok(Event::default().data("[DONE]"))).await;
                    }

                    // Always count tokens via upstream usage stats when present (never SSE chunks)
                    let final_prompt_tokens = usage_prompt_tokens.unwrap_or(prompt_tokens);
                    let final_completion_tokens = usage_completion_tokens.unwrap_or_else(|| emitted.max(1));

                    spawn_outcome_recording(
                        router,
                        stream_cid,
                        stream_model,
                        task_category,
                        !client_aborted,
                        infer_start.elapsed().as_millis() as f64,
                        final_prompt_tokens,
                        final_completion_tokens,
                    );
                    return;
                }
            }
        }

        // 2. Fallback SSE path via llama-completion
        let start = Instant::now();
        let initial_chunk = ChatCompletionChunk {
            id: stream_cid.clone(),
            object: "chat.completion.chunk",
            created: created_ts,
            model: stream_model.clone(),
            choices: vec![ChatChunkChoice {
                index: 0,
                delta: DeltaContent {
                    role: Some("assistant".to_string()),
                    content: None,
                },
                finish_reason: None,
            }],
        };

        if let Ok(json) = serde_json::to_string(&initial_chunk) {
            if tx.send(Ok(Event::default().data(json))).await.is_err() {
                warn!("Client disconnected before initial chunk. Aborting generation.");
                return;
            }
        }

        let gen_result = if let Some(model_path) =
            souls_llm_local_arena::LocalModelInventory::scan().resolve_model_path(&stream_model)
        {
            state
                .runtime
                .infer_model_generate(&model_path, &prompt, &params)
                .await
                .map(|out| out.text)
        } else {
            state.runtime.infer_tier1_generate(&prompt, &params).await
        };

        let generated_text = match gen_result {
            Ok(text) => text,
            Err(e) => {
                let err_chunk = ChatCompletionChunk {
                    id: stream_cid.clone(),
                    object: "chat.completion.chunk",
                    created: created_ts,
                    model: stream_model.clone(),
                    choices: vec![ChatChunkChoice {
                        index: 0,
                        delta: DeltaContent {
                            role: None,
                            content: Some(format!(" [Inference error: {e}]")),
                        },
                        finish_reason: Some("error".to_string()),
                    }],
                };
                if let Ok(json) = serde_json::to_string(&err_chunk) {
                    let _ = tx.send(Ok(Event::default().data(json))).await;
                }
                let _ = tx.send(Ok(Event::default().data("[DONE]"))).await;
                return;
            }
        };

        let words: Vec<&str> = generated_text.split_inclusive(' ').collect();
        let mut emitted_tokens = 0u32;
        let mut client_aborted = false;

        for word in words {
            if tx.is_closed() {
                warn!(
                    "SSE client disconnected during token streaming! Aborting CUDA generation for task: {}",
                    stream_cid
                );
                client_aborted = true;
                break;
            }

            let chunk = ChatCompletionChunk {
                id: stream_cid.clone(),
                object: "chat.completion.chunk",
                created: created_ts,
                model: stream_model.clone(),
                choices: vec![ChatChunkChoice {
                    index: 0,
                    delta: DeltaContent {
                        role: None,
                        content: Some(word.to_string()),
                    },
                    finish_reason: None,
                }],
            };

            if let Ok(json) = serde_json::to_string(&chunk) {
                if tx.send(Ok(Event::default().data(json))).await.is_err() {
                    warn!("Failed to send chunk to disconnected client; halting generation.");
                    client_aborted = true;
                    break;
                }
            }

            emitted_tokens += 1;
            tokio::task::yield_now().await;
        }

        if !client_aborted {
            let stop_chunk = ChatCompletionChunk {
                id: stream_cid.clone(),
                object: "chat.completion.chunk",
                created: created_ts,
                model: stream_model.clone(),
                choices: vec![ChatChunkChoice {
                    index: 0,
                    delta: DeltaContent {
                        role: None,
                        content: None,
                    },
                    finish_reason: Some("stop".to_string()),
                }],
            };

            if let Ok(json) = serde_json::to_string(&stop_chunk) {
                let _ = tx.send(Ok(Event::default().data(json))).await;
            }
            let _ = tx.send(Ok(Event::default().data("[DONE]"))).await;
        }

        spawn_outcome_recording(
            router,
            stream_cid,
            stream_model,
            task_category,
            !client_aborted,
            start.elapsed().as_millis() as f64,
            prompt_tokens,
            emitted_tokens,
        );
    });

    let receiver_stream = ReceiverStream::new(rx);
    Sse::new(receiver_stream)
        .keep_alive(KeepAlive::default())
        .into_response()
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

fn uuid_like_id() -> String {
    let count = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let now = current_timestamp_sec();
    format!("{now:x}-{count:06x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_llama_server_endpoint_default_and_env() {
        let endpoint = resolve_llama_server_endpoint();
        assert!(endpoint.starts_with("http://127.0.0.1:"));

        std::env::set_var("SOULS_LLAMA_SERVER_PORT", "9999");
        assert_eq!(resolve_llama_server_endpoint(), "http://127.0.0.1:9999");
        std::env::remove_var("SOULS_LLAMA_SERVER_PORT");
    }

    #[tokio::test]
    async fn test_probe_upstream_llama_server_offline() {
        let client = reqwest::Client::new();
        let online = probe_upstream_llama_server(&client, "http://127.0.0.1:59999").await;
        assert!(!online, "Offline endpoint must probe false gracefully without panicking");
    }

    #[test]
    fn test_openai_agentic_message_deserialization_and_auto_resolution() {
        let req_json = serde_json::json!({
            "model": "auto",
            "messages": [
                {"role": "system", "content": [{"type": "text", "text": "You are an agent."}]},
                {"role": "assistant", "content": null, "tool_calls": [{"id": "call_1", "type": "function", "function": {"name": "outline", "arguments": "{}"}}]},
                {"role": "tool", "tool_call_id": "call_1", "name": "outline", "content": "pub fn ok() {}"}
            ],
            "tools": [{"type": "function", "function": {"name": "outline", "parameters": {"type": "object"}}}],
            "tool_choice": "auto"
        });
        let req: ChatCompletionRequest = serde_json::from_value(req_json).unwrap();
        assert_eq!(req.messages.len(), 3);
        assert!(req.messages[1].content.is_none());
        assert!(req.messages[0].text_for_telemetry().contains("You are an agent."));

        let resolved = resolve_auto_local_model(req.model.as_deref(), true, 300, "code");
        assert!(!resolved.is_empty());
        assert_ne!(resolved, "auto");

        let upstream = build_upstream_openai_body(&req, &resolved, false);
        assert_eq!(upstream["tools"][0]["function"]["name"], "outline");
        assert_eq!(upstream["tool_choice"], "auto");
        assert_eq!(upstream["messages"][2]["role"], "tool");
        assert_eq!(upstream["cache_prompt"], true);

        let req_stream: ChatCompletionRequest = serde_json::from_value(serde_json::json!({
            "model": "lfm3-1-7b-q4-k-m",
            "messages": [{"role": "user", "content": "hi"}],
            "chat_template_kwargs": {"enable_thinking": false},
            "stream": true
        })).unwrap();
        let upstream_stream = build_upstream_openai_body(&req_stream, "lfm3-1-7b-q4-k-m", true);
        assert_eq!(upstream_stream["chat_template_kwargs"]["enable_thinking"], false);
        assert_eq!(upstream_stream["stream_options"]["include_usage"], true);

        let mut raw_ev = serde_json::json!({
            "usage": {"prompt_tokens": 120, "completion_tokens": 48},
            "timings": {"cache_n": 96}
        });
        let (pt, ct, cached) = normalize_upstream_usage_and_cache(&mut raw_ev);
        assert_eq!(pt, Some(120));
        assert_eq!(ct, Some(48));
        assert_eq!(cached, Some(96));
        assert_eq!(raw_ev["usage"]["prompt_tokens_details"]["cached_tokens"], 96);
    }

    #[tokio::test]
    async fn test_wave2b_souls_auto_worker_is_local_sovereign_and_tool_gated() {
        let state = crate::tests::create_test_state().await;
        let resolved_tools = resolve_souls_auto_worker_model(
            &state,
            Some("souls/auto-worker"),
            true,
            400,
            "code",
        )
        .await;
        assert!(!resolved_tools.is_empty());
        assert_ne!(resolved_tools, "souls/auto-worker");
        assert!(
            souls_model_router::ToolCapableGate::allows(true, &resolved_tools, ""),
            "souls/auto-worker with tools=true must never select sub-3B SLM: got {resolved_tools}"
        );
        assert!(
            !resolved_tools.contains("openrouter") && !resolved_tools.ends_with(":free"),
            "souls/auto-worker must remain 100% local silicon: got {resolved_tools}"
        );
    }
}
