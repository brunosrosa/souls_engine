//! # moa_local.rs — 3-Archetype Mixture of Agents (Local Self-MoA / Dual-Silicon / Sequential, Hybrid & Cloud)
//!
//! - `full_local` (`souls/moa:<preset>`): executes on local silicon under `gpu_async_execution_lock()`:
//!   - `self_moa` (0-Swap default): 1 warm GPU model evaluates base prompt (`cache_prompt: true`) across 2-3 diverse temperatures/personas + aggregation.
//!   - `dual_silicon`: dGPU (4B-8B) + CPU AVX2 SLM (`0 MB VRAM`) critique in parallel + dGPU synthesis.
//!   - `sequential`: iterates multiple local GGUFs via `llama-server b12969` Router Mode (`--models-max 1`) emitting live SSE progress.
//! - `hybrid`: local/free advisors (`http://127.0.0.1:9123/v1`) + **Direct Cloud Aggregator** in Hermes `config.yaml` (ZERO L7 proxy!).
//! - `full_cloud`: native Hermes `moa.presets.<name>` across authenticated cloud providers.

#![forbid(unsafe_code)]

use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Json, Response};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use souls_inference_runtime::{gpu_async_execution_lock, RouterPresetModelSpec};
use souls_llm_local_arena::LocalModelInventory;
use souls_model_router::LocalPrivacyFence;

use crate::hermes_yaml::{
    write_hermes_yaml_lossless_atomic, HermesMoaPresetConfig, HermesMoaReferenceEntry,
    HermesYamlMutations,
};
use crate::profiles::{
    discover_hermes_profile_configs, load_profile_privacy_policies,
    normalize_hermes_provider_and_route,
};
use crate::routes::chat::ChatCompletionRequest;
use crate::state::AppState;

const LOCAL_OPENAI_BASE: &str = "http://127.0.0.1:9123/v1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MoaAdvisorSpec {
    pub role: String,
    pub provider: String,
    pub model: String,
    #[serde(default = "default_temp")]
    pub temperature: f32,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_temp() -> f32 {
    0.4
}
fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MoaPresetDefinition {
    pub name: String,
    pub label: String,
    /// `"full_local"` | `"hybrid"` | `"full_cloud"`
    pub archetype: String,
    /// Used when `archetype == "full_local"`: `"self_moa"` | `"dual_silicon"` | `"sequential"`
    #[serde(default = "default_local_mode")]
    pub local_mode: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub advisors: Vec<MoaAdvisorSpec>,
    pub aggregator_provider: String,
    pub aggregator_model: String,
    #[serde(default)]
    pub aggregator_base_url: Option<String>,
}

fn default_local_mode() -> String {
    "self_moa".to_string()
}

pub fn default_moa_presets() -> Vec<MoaPresetDefinition> {
    vec![
        MoaPresetDefinition {
            name: "self_moa_fast".to_string(),
            label: "Relâmpago Self-MoA (0-Swap GPU)".to_string(),
            archetype: "full_local".to_string(),
            local_mode: "self_moa".to_string(),
            enabled: true,
            advisors: vec![
                MoaAdvisorSpec {
                    role: "Pragmático".to_string(),
                    provider: "custom".to_string(),
                    model: "souls/auto-worker".to_string(),
                    temperature: 0.2,
                    base_url: Some(LOCAL_OPENAI_BASE.to_string()),
                    enabled: true,
                },
                MoaAdvisorSpec {
                    role: "Crítico".to_string(),
                    provider: "custom".to_string(),
                    model: "souls/auto-worker".to_string(),
                    temperature: 0.6,
                    base_url: Some(LOCAL_OPENAI_BASE.to_string()),
                    enabled: true,
                },
                MoaAdvisorSpec {
                    role: "Criativo".to_string(),
                    provider: "custom".to_string(),
                    model: "souls/auto-worker".to_string(),
                    temperature: 0.8,
                    base_url: Some(LOCAL_OPENAI_BASE.to_string()),
                    enabled: true,
                },
            ],
            aggregator_provider: "custom".to_string(),
            aggregator_model: "souls/auto-worker".to_string(),
            aggregator_base_url: Some(LOCAL_OPENAI_BASE.to_string()),
        },
        MoaPresetDefinition {
            name: "dual_silicon_balanced".to_string(),
            label: "Dual-Silicon (GPU + CPU AVX2, 0-Swap)".to_string(),
            archetype: "full_local".to_string(),
            local_mode: "dual_silicon".to_string(),
            enabled: true,
            advisors: vec![
                MoaAdvisorSpec {
                    role: "Especialista GPU".to_string(),
                    provider: "custom".to_string(),
                    model: "souls/auto-worker".to_string(),
                    temperature: 0.3,
                    base_url: Some(LOCAL_OPENAI_BASE.to_string()),
                    enabled: true,
                },
                MoaAdvisorSpec {
                    role: "Revisor CPU ($0 VRAM)".to_string(),
                    provider: "custom".to_string(),
                    model: "cpu-compact-slm".to_string(),
                    temperature: 0.5,
                    base_url: Some(LOCAL_OPENAI_BASE.to_string()),
                    enabled: true,
                },
            ],
            aggregator_provider: "custom".to_string(),
            aggregator_model: "souls/auto-worker".to_string(),
            aggregator_base_url: Some(LOCAL_OPENAI_BASE.to_string()),
        },
        MoaPresetDefinition {
            name: "deep_council".to_string(),
            label: "Conselho Profundo (Multi-Modelo Sequencial)".to_string(),
            archetype: "full_local".to_string(),
            local_mode: "sequential".to_string(),
            enabled: false,
            advisors: vec![
                MoaAdvisorSpec {
                    role: "Conselheiro 1".to_string(),
                    provider: "custom".to_string(),
                    model: "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s".to_string(),
                    temperature: 0.2,
                    base_url: Some(LOCAL_OPENAI_BASE.to_string()),
                    enabled: true,
                },
                MoaAdvisorSpec {
                    role: "Conselheiro 2".to_string(),
                    provider: "custom".to_string(),
                    model: "hermes-3-llama-3.2-3b-q4-k-m".to_string(),
                    temperature: 0.6,
                    base_url: Some(LOCAL_OPENAI_BASE.to_string()),
                    enabled: true,
                },
            ],
            aggregator_provider: "custom".to_string(),
            aggregator_model: "souls/auto-worker".to_string(),
            aggregator_base_url: Some(LOCAL_OPENAI_BASE.to_string()),
        },
    ]
}

fn validate_preset_name(name: &str) -> Result<String, String> {
    let clean = name.trim();
    if clean.is_empty()
        || clean.len() > 48
        || !clean
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(
            "Nome de preset MoA inválido; use letras ASCII, números, '_' ou '-' (máx 48 chars)."
                .to_string(),
        );
    }
    Ok(clean.to_string())
}

/// Loads saved MoA presets from `<data_dir>/moa_presets.json`, seeding defaults if absent.
pub fn load_moa_presets(data_dir: &Path) -> Vec<MoaPresetDefinition> {
    let path = data_dir.join("moa_presets.json");
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(list) = serde_json::from_str::<Vec<MoaPresetDefinition>>(&raw) {
            if !list.is_empty() {
                return list;
            }
        }
    }
    let seeded = default_moa_presets();
    let _ = save_moa_presets(data_dir, &seeded);
    seeded
}

/// Saves MoA presets atomically as LF UTF-8 JSON to `<data_dir>/moa_presets.json`.
pub fn save_moa_presets(data_dir: &Path, presets: &[MoaPresetDefinition]) -> Result<(), String> {
    std::fs::create_dir_all(data_dir).map_err(|e| format!("create_dir_all failed: {e}"))?;
    let path = data_dir.join("moa_presets.json");
    let tmp = data_dir.join("moa_presets.json.tmp");
    let txt = serde_json::to_string_pretty(presets)
        .map_err(|e| format!("Falha ao serializar moa_presets.json: {e}"))?;
    std::fs::write(&tmp, format!("{}\n", txt.replace("\r\n", "\n")).as_bytes())
        .map_err(|e| format!("Falha ao gravar moa_presets temporário: {e}"))?;
    let _ = std::fs::remove_file(&path);
    std::fs::rename(&tmp, &path).map_err(|e| format!("Falha ao gravar moa_presets.json: {e}"))
}

fn is_local_provider(provider: &str) -> bool {
    matches!(
        provider.trim().to_ascii_lowercase().as_str(),
        "custom" | "local" | "llamacpp" | "llama.cpp"
    )
}

fn is_loopback_9123(url: Option<&str>) -> bool {
    url.map(|u| {
        let low = u.to_ascii_lowercase();
        low.contains("127.0.0.1:9123") || low.contains("localhost:9123")
    })
    .unwrap_or(false)
}

/// Converts a high-level `MoaPresetDefinition` into the literal Hermes YAML `HermesMoaPresetConfig`,
/// strictly enforcing:
/// - **LocalPrivacyFence** on `local_only` profiles.
/// - **Zero L7 Proxy (Red Line #2):** Hybrid and Cloud aggregators MUST go directly from Hermes
///   to their cloud provider (never proxied through `127.0.0.1:9123`).
pub fn build_hermes_moa_yaml_entry(
    preset: &MoaPresetDefinition,
    privacy_mode: &str,
) -> Result<HermesMoaPresetConfig, String> {
    let arch = preset.archetype.trim().to_ascii_lowercase();
    if LocalPrivacyFence::is_local_only(privacy_mode) && arch != "full_local" {
        return Err(
            "Cerca Local (100% Offline) ativa neste perfil: apenas Conselhos Locais são permitidos."
                .to_string(),
        );
    }

    match arch.as_str() {
        "full_local" => {
            let model_virtual = format!("souls/moa:{}", preset.name);
            Ok(HermesMoaPresetConfig {
                name: preset.name.clone(),
                enabled: preset.enabled,
                reference_models: vec![HermesMoaReferenceEntry {
                    provider: "custom".to_string(),
                    model: model_virtual.clone(),
                    base_url: Some(LOCAL_OPENAI_BASE.to_string()),
                    enabled: true,
                }],
                aggregator_provider: "custom".to_string(),
                aggregator_model: model_virtual,
                aggregator_base_url: Some(LOCAL_OPENAI_BASE.to_string()),
            })
        }
        "hybrid" => {
            if is_local_provider(&preset.aggregator_provider)
                || is_loopback_9123(preset.aggregator_base_url.as_deref())
            {
                return Err(
                    "Modo Híbrido exige um Agregador Cloud conectado diretamente (nunca proxy :9123)."
                        .to_string(),
                );
            }
            let agg_route = normalize_hermes_provider_and_route(
                &preset.aggregator_provider,
                &preset.aggregator_model,
            );
            if agg_route.provider == "custom" || is_loopback_9123(agg_route.base_url.as_deref()) {
                return Err(
                    "Agregador Cloud do Modo Híbrido deve usar provedor externo direto sem proxy L7."
                        .to_string(),
                );
            }
            let refs = preset
                .advisors
                .iter()
                .map(|a| {
                    let norm = normalize_hermes_provider_and_route(&a.provider, &a.model);
                    let bu = if norm.provider == "custom" {
                        Some(LOCAL_OPENAI_BASE.to_string())
                    } else {
                        a.base_url.clone().or(norm.base_url)
                    };
                    HermesMoaReferenceEntry {
                        provider: norm.provider,
                        model: a.model.clone(),
                        base_url: bu,
                        enabled: a.enabled,
                    }
                })
                .collect();
            Ok(HermesMoaPresetConfig {
                name: preset.name.clone(),
                enabled: preset.enabled,
                reference_models: refs,
                aggregator_provider: agg_route.provider,
                aggregator_model: preset.aggregator_model.clone(),
                aggregator_base_url: agg_route.base_url,
            })
        }
        "full_cloud" => {
            let agg_route = normalize_hermes_provider_and_route(
                &preset.aggregator_provider,
                &preset.aggregator_model,
            );
            if agg_route.provider == "custom" || is_loopback_9123(agg_route.base_url.as_deref()) {
                return Err("Modo Full Cloud requer agregador em provedor cloud.".to_string());
            }
            let refs = preset
                .advisors
                .iter()
                .map(|a| {
                    let norm = normalize_hermes_provider_and_route(&a.provider, &a.model);
                    HermesMoaReferenceEntry {
                        provider: norm.provider,
                        model: a.model.clone(),
                        base_url: a.base_url.clone().or(norm.base_url),
                        enabled: a.enabled,
                    }
                })
                .collect();
            Ok(HermesMoaPresetConfig {
                name: preset.name.clone(),
                enabled: preset.enabled,
                reference_models: refs,
                aggregator_provider: agg_route.provider,
                aggregator_model: preset.aggregator_model.clone(),
                aggregator_base_url: agg_route.base_url,
            })
        }
        other => Err(format!("Arquétipo MoA inválido: '{other}'")),
    }
}

/// Upserts an MoA preset in `moa_presets.json` and syncs `moa.presets.<name>` into target Hermes profile YAML.
pub fn upsert_moa_preset_and_sync_hermes(
    hermes_root: &Path,
    data_dir: &Path,
    profile_id: &str,
    mut preset: MoaPresetDefinition,
    make_active: bool,
) -> Result<Vec<MoaPresetDefinition>, String> {
    preset.name = validate_preset_name(&preset.name)?;
    let policies = load_profile_privacy_policies(data_dir);
    let privacy_mode = policies
        .get(&profile_id.trim().to_lowercase())
        .map(String::as_str)
        .unwrap_or("standard");

    let yaml_entry = build_hermes_moa_yaml_entry(&preset, privacy_mode)?;

    let mut all = load_moa_presets(data_dir);
    if let Some(existing) = all.iter_mut().find(|p| p.name == preset.name) {
        *existing = preset.clone();
    } else {
        all.push(preset.clone());
    }
    save_moa_presets(data_dir, &all)?;

    let cfg_path = discover_hermes_profile_configs(hermes_root)
        .into_iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(profile_id.trim()))
        .map(|(_, p)| p);

    if let Some(path) = cfg_path {
        let muts = HermesYamlMutations {
            moa_active_preset: make_active.then(|| preset.name.clone()),
            moa_preset_upsert: Some(yaml_entry),
            ..Default::default()
        };
        write_hermes_yaml_lossless_atomic(&path, &muts)?;
    }

    Ok(all)
}

/// Removes an MoA preset from `moa_presets.json` and Hermes `config.yaml`.
pub fn delete_moa_preset_and_sync_hermes(
    hermes_root: &Path,
    data_dir: &Path,
    profile_id: &str,
    preset_name: &str,
) -> Result<Vec<MoaPresetDefinition>, String> {
    let clean = validate_preset_name(preset_name)?;
    let mut all = load_moa_presets(data_dir);
    all.retain(|p| p.name != clean);
    save_moa_presets(data_dir, &all)?;

    let cfg_path = discover_hermes_profile_configs(hermes_root)
        .into_iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(profile_id.trim()))
        .map(|(_, p)| p);

    if let Some(path) = cfg_path {
        let muts = HermesYamlMutations {
            moa_preset_delete: Some(clean),
            ..Default::default()
        };
        write_hermes_yaml_lossless_atomic(&path, &muts)?;
    }

    Ok(all)
}

fn current_epoch_i64() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

async fn call_openai_chat_once(
    client: &reqwest::Client,
    upstream_base: &str,
    model: &str,
    messages: &[Value],
    temperature: f32,
    max_tokens: u32,
) -> Result<String, String> {
    let url = format!("{}/v1/chat/completions", upstream_base.trim_end_matches('/'));
    let body = json!({
        "model": model,
        "messages": messages,
        "temperature": temperature,
        "max_tokens": max_tokens,
        "cache_prompt": true,
        "stream": false,
    });
    let resp = client
        .post(&url)
        .json(&body)
        .timeout(std::time::Duration::from_secs(120))
        .send()
        .await
        .map_err(|e| format!("Falha ao chamar '{model}': {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Modelo '{model}' retornou HTTP {}", resp.status()));
    }
    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("Resposta inválida de '{model}': {e}"))?;
    let content = val
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if !content.is_empty() {
        return Ok(content);
    }
    // Fallback if a reasoning model exhausted its token budget inside reasoning_content
    Ok(val
        .pointer("/choices/0/message/reasoning_content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string())
}

fn build_sse_delta_event(cid: &str, model_id: &str, created: i64, delta_text: &str) -> Result<Event, Infallible> {
    let chunk = json!({
        "id": cid,
        "object": "chat.completion.chunk",
        "created": created,
        "model": model_id,
        "choices": [{
            "index": 0,
            "delta": { "content": delta_text },
            "finish_reason": null
        }]
    });
    Ok(Event::default().data(chunk.to_string()))
}

fn build_aggregator_messages(user_messages: &[Value], opinions: &[(String, String)]) -> Vec<Value> {
    let synth_prompt = opinions
        .iter()
        .enumerate()
        .map(|(idx, (role, txt))| format!("### Parecer {} ({})\n{}", idx + 1, role, txt))
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut agg_msgs = user_messages.to_vec();
    agg_msgs.insert(
        0,
        json!({
            "role": "system",
            "content": format!("Você é o Agregador do Conselho. Sintetize a melhor resposta final unificando acertos e eliminando contradições destes pareceres:\n\n{synth_prompt}")
        }),
    );
    agg_msgs
}

/// Core testable executor for `souls/moa:<preset>` against any OpenAI-compatible base endpoint.
pub async fn execute_moa_sync_against_base(
    preset: &MoaPresetDefinition,
    user_messages: &[Value],
    upstream_base: &str,
    max_tokens: u32,
) -> Result<(String, Vec<(String, String)>), String> {
    let client = reqwest::Client::new();
    let gpu_lock = gpu_async_execution_lock();
    let active_advisors: Vec<&MoaAdvisorSpec> =
        preset.advisors.iter().filter(|a| a.enabled).collect();
    let mut opinions = Vec::new();

    if preset.local_mode.eq_ignore_ascii_case("dual_silicon") && active_advisors.len() >= 2 {
        // Dual-Silicon 0-Swap: CPU AVX2 advisor runs concurrently while GPU lock guards dGPU advisor
        let adv_gpu = active_advisors[0];
        let adv_cpu = active_advisors[1];
        let mut msg_gpu = user_messages.to_vec();
        msg_gpu.insert(
            0,
            json!({"role": "system", "content": format!("Você atua como conselheiro: {}. Seja objetivo.", adv_gpu.role)}),
        );
        let mut msg_cpu = user_messages.to_vec();
        msg_cpu.insert(
            0,
            json!({"role": "system", "content": format!("Você atua como conselheiro: {}. Seja conciso.", adv_cpu.role)}),
        );

        let gpu_fut = async {
            let _g = gpu_lock.lock().await;
            call_openai_chat_once(&client, upstream_base, &adv_gpu.model, &msg_gpu, adv_gpu.temperature, max_tokens.min(1024)).await
        };
        let cpu_fut = call_openai_chat_once(&client, upstream_base, &adv_cpu.model, &msg_cpu, adv_cpu.temperature, max_tokens.min(768));

        let (res_gpu, res_cpu) = tokio::join!(gpu_fut, cpu_fut);
        opinions.push((adv_gpu.role.clone(), res_gpu?));
        opinions.push((adv_cpu.role.clone(), res_cpu?));
    } else {
        // Self-MoA (0-Swap) and Sequential both serialize GPU calls strictly under gpu_async_execution_lock
        for adv in &active_advisors {
            let mut msgs = user_messages.to_vec();
            msgs.insert(
                0,
                json!({"role": "system", "content": format!("Você é o conselheiro '{}'. Dê uma análise independente e direta.", adv.role)}),
            );
            let _g = gpu_lock.lock().await;
            let text = call_openai_chat_once(
                &client,
                upstream_base,
                &adv.model,
                &msgs,
                adv.temperature,
                max_tokens.min(1024),
            )
            .await?;
            opinions.push((adv.role.clone(), text));
        }
    }

    // Final Aggregation Pass under GPU lock (system prompt MUST precede user messages for Jinja templates)
    let agg_msgs = build_aggregator_messages(user_messages, &opinions);

    let _g = gpu_lock.lock().await;
    let final_answer = call_openai_chat_once(
        &client,
        upstream_base,
        &preset.aggregator_model,
        &agg_msgs,
        0.2,
        max_tokens.max(512),
    )
    .await?;

    Ok((final_answer, opinions))
}

async fn wait_shutdown_signal(rx: &mut tokio::sync::watch::Receiver<bool>) {
    loop {
        if *rx.borrow_and_update() {
            return;
        }
        if rx.changed().await.is_err() {
            std::future::pending::<()>().await;
        }
    }
}

/// Streams live progress deltas + final synthesis while obeying cooperative shutdown (`subscribe_shutdown()`).
pub fn execute_moa_stream_against_base(
    preset: MoaPresetDefinition,
    user_messages: Vec<Value>,
    upstream_base: String,
    model_id: String,
    max_tokens: u32,
    mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
) -> Response {
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(32);
    tokio::spawn(async move {
        let cid = format!("chatcmpl-moa-{}", current_epoch_i64());
        let created = current_epoch_i64();
        let client = reqwest::Client::new();
        let gpu_lock = gpu_async_execution_lock();
        let active_advisors: Vec<MoaAdvisorSpec> =
            preset.advisors.into_iter().filter(|a| a.enabled).collect();
        let total = active_advisors.len().max(1);
        let mut opinions = Vec::new();

        for (idx, adv) in active_advisors.iter().enumerate() {
            let progress = format!("> Conselheiro {}/{} ({}) analisando...\n", idx + 1, total, adv.role);
            if tx.send(build_sse_delta_event(&cid, &model_id, created, &progress)).await.is_err() {
                return;
            }
            let mut msgs = user_messages.clone();
            msgs.insert(
                0,
                json!({"role": "system", "content": format!("Você é o conselheiro '{}'. Responda de forma objetiva.", adv.role)}),
            );

            let fut = async {
                let _g = gpu_lock.lock().await;
                call_openai_chat_once(
                    &client,
                    &upstream_base,
                    &adv.model,
                    &msgs,
                    adv.temperature,
                    max_tokens.min(1024),
                )
                .await
            };

            tokio::select! {
                _ = wait_shutdown_signal(&mut shutdown_rx) => {
                    let _ = tx.send(build_sse_delta_event(&cid, &model_id, created, "\n[Execução interrompida pelo desligamento do motor]\n")).await;
                    let _ = tx.send(Ok(Event::default().data("[DONE]"))).await;
                    return;
                }
                res = fut => {
                    match res {
                        Ok(txt) => opinions.push((adv.role.clone(), txt)),
                        Err(e) => {
                            let _ = tx.send(build_sse_delta_event(&cid, &model_id, created, &format!("\n[Aviso conselheiro {}: {}]\n", adv.role, e))).await;
                        }
                    }
                }
            }
        }

        let _ = tx
            .send(build_sse_delta_event(
                &cid,
                &model_id,
                created,
                "> Sintetizando resposta final...\n\n",
            ))
            .await;

        let agg_msgs = build_aggregator_messages(&user_messages, &opinions);

        let agg_fut = async {
            let _g = gpu_lock.lock().await;
            call_openai_chat_once(
                &client,
                &upstream_base,
                &preset.aggregator_model,
                &agg_msgs,
                0.2,
                max_tokens.max(512),
            )
            .await
        };

        tokio::select! {
            _ = wait_shutdown_signal(&mut shutdown_rx) => {}
            res = agg_fut => {
                match res {
                    Ok(ans) => {
                        let _ = tx.send(build_sse_delta_event(&cid, &model_id, created, &ans)).await;
                    }
                    Err(e) => {
                        let _ = tx.send(build_sse_delta_event(&cid, &model_id, created, &format!("Erro na síntese: {e}"))).await;
                    }
                }
            }
        }

        let _ = tx.send(Ok(Event::default().data("[DONE]"))).await;
    });

    let stream = tokio_stream::wrappers::ReceiverStream::new(rx);
    Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(std::time::Duration::from_secs(15)))
        .into_response()
}

fn ensure_sequential_router_specs(preset: &MoaPresetDefinition) -> Vec<RouterPresetModelSpec> {
    let inventory = LocalModelInventory::scan();
    let mut specs = Vec::new();
    for adv in &preset.advisors {
        if !adv.enabled {
            continue;
        }
        if let Some(item) = inventory
            .models
            .iter()
            .find(|m| m.model_id.eq_ignore_ascii_case(&adv.model))
        {
            specs.push(RouterPresetModelSpec {
                alias: item.model_id.clone(),
                model_path: item.file_path.clone(),
                ctx_size: item.context_window.clamp(4_096, 16_384),
                cpu_only: !item.is_gpu_accelerated,
            });
        }
    }
    specs
}

/// Endpoint dispatcher invoked by `/v1/chat/completions` when `model` starts with `"souls/moa:"`.
pub async fn handle_moa_chat_completion(
    state: AppState,
    payload: ChatCompletionRequest,
) -> Response {
    let raw_model = payload.model.clone().unwrap_or_default();
    let preset_name = raw_model.trim().strip_prefix("souls/moa:").unwrap_or("self_moa_fast");
    let data_dir = crate::resolve_data_dir();
    let presets = load_moa_presets(&data_dir);
    let mut preset = presets
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(preset_name))
        .unwrap_or_else(|| default_moa_presets().remove(0));

    let is_sequential = preset.local_mode.eq_ignore_ascii_case("sequential");
    if !is_sequential {
        preset.aggregator_model = crate::routes::chat::resolve_souls_auto_worker_model(
            &state,
            Some(&preset.aggregator_model),
            false,
            256,
            "chat",
        )
        .await;
        for adv in &mut preset.advisors {
            if !adv.enabled {
                continue;
            }
            if adv.model.trim().is_empty()
                || adv.model.eq_ignore_ascii_case("souls/auto-worker")
                || adv.model.eq_ignore_ascii_case("auto")
                || adv.model.eq_ignore_ascii_case("souls-auto")
                || adv.model.eq_ignore_ascii_case("cpu-compact-slm")
            {
                adv.model = if adv.model.eq_ignore_ascii_case("cpu-compact-slm") {
                    crate::routes::chat::resolve_auto_local_model(None, false, 256, "chat")
                } else {
                    crate::routes::chat::resolve_souls_auto_worker_model(
                        &state,
                        Some(&adv.model),
                        false,
                        256,
                        "chat",
                    )
                    .await
                };
            }
        }
    }

    let endpoint = if is_sequential {
        let specs = ensure_sequential_router_specs(&preset);
        if !specs.is_empty() {
            let runtime_dir = data_dir.join("runtime");
            if let Ok(st) = state
                .runtime
                .warm_server()
                .ensure_router_mode_ready(&runtime_dir, &specs, 850)
                .await
            {
                st.endpoint
            } else {
                crate::routes::chat::resolve_llama_server_endpoint()
            }
        } else {
            crate::routes::chat::resolve_llama_server_endpoint()
        }
    } else {
        let primary_model = preset
            .advisors
            .iter()
            .find(|a| a.enabled)
            .map(|a| a.model.clone())
            .unwrap_or_else(|| preset.aggregator_model.clone());
        let client = reqwest::Client::new();
        crate::routes::chat::ensure_upstream_warm_server_endpoint(&state, &client, &primary_model)
            .await
            .unwrap_or_else(crate::routes::chat::resolve_llama_server_endpoint)
    };

    let user_messages: Vec<Value> = payload
        .messages
        .iter()
        .map(|m| json!({"role": m.role, "content": m.text_for_telemetry()}))
        .collect();
    let max_tokens = payload.max_tokens.unwrap_or(1536);

    if payload.stream {
        return execute_moa_stream_against_base(
            preset,
            user_messages,
            endpoint,
            raw_model,
            max_tokens,
            state.subscribe_shutdown(),
        );
    }

    match execute_moa_sync_against_base(&preset, &user_messages, &endpoint, max_tokens).await {
        Ok((answer, opinions)) => {
            let mut advisors_meta: BTreeMap<String, String> = BTreeMap::new();
            for (r, txt) in opinions {
                advisors_meta.insert(r, txt.chars().take(180).collect());
            }
            (
                StatusCode::OK,
                Json(json!({
                    "id": format!("chatcmpl-moa-{}", current_epoch_i64()),
                    "object": "chat.completion",
                    "created": current_epoch_i64(),
                    "model": raw_model,
                    "choices": [{
                        "index": 0,
                        "message": { "role": "assistant", "content": answer },
                        "finish_reason": "stop"
                    }],
                    "moa_advisors_summary": advisors_meta,
                })),
            )
                .into_response()
        }
        Err(err) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({
                "error": {
                    "message": format!("Falha no Conselho MoA Local ({preset_name}): {err}"),
                    "type": "moa_execution_error"
                }
            })),
        )
            .into_response(),
    }
}

/// Resolves all enabled local MoA virtual model IDs (`souls/moa:<preset>`) for `/v1/models`.
pub fn list_local_moa_virtual_model_ids(data_dir: &Path) -> Vec<String> {
    load_moa_presets(data_dir)
        .into_iter()
        .filter(|p| p.archetype == "full_local" && p.enabled)
        .map(|p| format!("souls/moa:{}", p.name))
        .collect()
}

/// Wraps an Arc mutex lock call for external modules needing GPU serialization.
pub fn acquire_moa_gpu_lock_handle() -> Arc<tokio::sync::Mutex<()>> {
    gpu_async_execution_lock()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::post;
    use axum::Router;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn test_wave3_self_moa_and_sequential_sse_against_mock_server() {
        let calls = Arc::new(AtomicUsize::new(0));
        let calls_ref = Arc::clone(&calls);

        let mock = Router::new().route(
            "/v1/chat/completions",
            post(move |Json(body): Json<Value>| {
                let c = calls_ref.fetch_add(1, Ordering::SeqCst) + 1;
                async move {
                    let temp = body.get("temperature").and_then(Value::as_f64).unwrap_or(0.0);
                    let cache_prompt = body.get("cache_prompt").and_then(Value::as_bool).unwrap_or(false);
                    assert!(cache_prompt, "Self-MoA must send cache_prompt=true");
                    Json(json!({
                        "choices": [{
                            "message": { "role": "assistant", "content": format!("resp-{c}-t{temp:.1}") }
                        }]
                    }))
                }
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server_task = tokio::spawn(async move {
            let _ = axum::serve(listener, mock).await;
        });

        let preset = default_moa_presets().remove(0); // self_moa_fast (3 advisors + 1 aggregator = 4 calls)
        let msgs = vec![json!({"role": "user", "content": "Como otimizar Rust?"})];
        let base = format!("http://{addr}");

        let (final_ans, opinions) =
            execute_moa_sync_against_base(&preset, &msgs, &base, 512)
                .await
                .unwrap();
        assert_eq!(opinions.len(), 3);
        assert_eq!(calls.load(Ordering::SeqCst), 4);
        assert!(final_ans.contains("resp-4"));

        // Sequential SSE stream test emitting live advisor progress deltas
        let seq_preset = default_moa_presets().remove(2); // deep_council (2 advisors)
        let (_shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let sse_resp = execute_moa_stream_against_base(
            seq_preset,
            msgs,
            base,
            "souls/moa:deep_council".to_string(),
            512,
            shutdown_rx,
        );
        assert_eq!(sse_resp.status(), StatusCode::OK);
        let body_bytes = axum::body::to_bytes(sse_resp.into_body(), 1024 * 64)
            .await
            .unwrap();
        let body_str = String::from_utf8_lossy(&body_bytes);
        assert!(body_str.contains("Conselheiro 1/2"));
        assert!(body_str.contains("Conselheiro 2/2"));
        assert!(body_str.contains("Sintetizando resposta final"));
        assert!(body_str.contains("[DONE]"));

        server_task.abort();
    }

    #[test]
    fn test_wave3_hybrid_moa_never_proxies_cloud_aggregator_and_respects_privacy_fence() {
        let dir = std::env::temp_dir().join(format!(
            "souls_moa_hybrid_test_{}",
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        let hermes_root = dir.join("hermes");
        let data_dir = dir.join("data");
        std::fs::create_dir_all(hermes_root.join("profiles").join("isolated_local")).unwrap();
        std::fs::create_dir_all(&data_dir).unwrap();
        std::fs::write(
            hermes_root.join("config.yaml"),
            "# root comment\nmodel:\n  default: deepseek/deepseek-chat\n  provider: nous\n",
        )
        .unwrap();
        std::fs::write(
            hermes_root.join("profiles").join("isolated_local").join("config.yaml"),
            "model:\n  default: qwen3.5-4b\n  provider: custom\n",
        )
        .unwrap();
        crate::profiles::save_profile_privacy_policy(&data_dir, "isolated_local", "local_only")
            .unwrap();

        let hybrid = MoaPresetDefinition {
            name: "hybrid_council".to_string(),
            label: "Híbrido Soberano".to_string(),
            archetype: "hybrid".to_string(),
            local_mode: "self_moa".to_string(),
            enabled: true,
            advisors: vec![MoaAdvisorSpec {
                role: "Local Reviewer".to_string(),
                provider: "custom".to_string(),
                model: "qwen3.5-4b".to_string(),
                temperature: 0.3,
                base_url: None,
                enabled: true,
            }],
            aggregator_provider: "nous".to_string(),
            aggregator_model: "deepseek/deepseek-chat".to_string(),
            aggregator_base_url: None,
        };

        // 1. Must FAIL closed on local_only profile
        let err = upsert_moa_preset_and_sync_hermes(
            &hermes_root,
            &data_dir,
            "isolated_local",
            hybrid.clone(),
            true,
        )
        .unwrap_err();
        assert!(err.contains("Cerca Local"));

        // 2. Must SUCCEED on default profile and ensure Cloud Aggregator goes DIRECT (NO :9123 proxy!)
        upsert_moa_preset_and_sync_hermes(&hermes_root, &data_dir, "default", hybrid, true)
            .unwrap();
        let updated = std::fs::read_to_string(hermes_root.join("config.yaml")).unwrap();
        let snap = crate::hermes_yaml::read_hermes_fleet_snapshot(&updated).unwrap();
        let synced = snap
            .moa_presets
            .iter()
            .find(|p| p.name == "hybrid_council")
            .expect("hybrid_council preset in Hermes YAML");
        assert_eq!(synced.reference_models[0].provider, "custom");
        assert_eq!(
            synced.reference_models[0].base_url.as_deref(),
            Some("http://127.0.0.1:9123/v1")
        );
        assert_eq!(synced.aggregator_provider, "nous");
        assert_eq!(
            synced.aggregator_base_url.as_deref(),
            Some("https://inference-api.nousresearch.com/v1")
        );
        assert!(!synced
            .aggregator_base_url
            .as_deref()
            .unwrap_or("")
            .contains("9123"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
