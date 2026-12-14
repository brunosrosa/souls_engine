//! # nous.rs — Ingestor da Nous Research Inference API
//!
//! Consome o endpoint /v1/models público ou autenticado da Nous Research,
//! extraindo catálogo canônico de 342+ modelos reais, tarifas por token,
//! precificação batch e atalhos de roteamento dinâmico.

use crate::canonical::CanonicalResolver;
use crate::domain::{CanonicalModel, PricingTelemetrySnapshot};
use crate::error::CloudArenaError;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use serde::Deserialize;
use std::collections::HashSet;
use std::time::Duration;
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct NousIngestionResult {
    pub canonical_models: Vec<CanonicalModel>,
    pub pricing_snapshots: Vec<PricingTelemetrySnapshot>,
    pub batch_snapshots: Vec<PricingTelemetrySnapshot>,
    pub aliases: Vec<(String, String, String)>, // (alias, canonical_id, source)
}

#[derive(Debug, Deserialize)]
pub struct NousModelsResponse {
    pub data: Option<Vec<NousModelItem>>,
}

#[derive(Debug, Deserialize)]
pub struct NousModelItem {
    pub id: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub created: Option<i64>,
    pub context_length: Option<i64>,
    pub is_open_weight: Option<bool>,
    pub top_provider: Option<NousTopProvider>,
    pub architecture: Option<NousArchitecture>,
    pub pricing: Option<NousPricing>,
    pub supported_parameters: Option<Vec<String>>,
    pub aliases: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct NousTopProvider {
    pub is_moderated: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct NousArchitecture {
    pub modality: Option<String>,
    pub input_modalities: Option<Vec<String>>,
    pub output_modalities: Option<Vec<String>>,
    pub tokenizer: Option<String>,
    pub instruct_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct NousOriginalPricing {
    pub prompt: Option<serde_json::Value>,
    pub completion: Option<serde_json::Value>,
    pub input_cache_read: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct NousPricing {
    pub prompt: Option<serde_json::Value>,
    pub completion: Option<serde_json::Value>,
    pub input_cache_read: Option<serde_json::Value>,
    pub cache_read: Option<serde_json::Value>,
    pub cache_write: Option<serde_json::Value>,
    pub original: Option<NousOriginalPricing>,
}

pub struct NousPortalClient {
    client: reqwest::Client,
    base_url: String,
    _api_key: Option<String>,
}

impl NousPortalClient {
    pub fn new(base_url: &str, api_key: Option<String>, timeout_secs: u64) -> Self {
        let mut headers = HeaderMap::new();
        headers.insert(
            reqwest::header::USER_AGENT,
            HeaderValue::from_static(concat!(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) SoulsEngine/",
                env!("CARGO_PKG_VERSION")
            )),
        );
        headers.insert(
            reqwest::header::ACCEPT,
            HeaderValue::from_static("application/json"),
        );

        if let Some(ref key) = api_key {
            if let Ok(val) = HeaderValue::from_str(&format!("Bearer {}", key)) {
                headers.insert(AUTHORIZATION, val);
            }
        }

        let client = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(timeout_secs))
            .build()
            .unwrap_or_default();

        Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
            _api_key: api_key,
        }
    }

    /// Executa ingestão completa do catálogo oficial do Nous Portal via API direta.
    pub async fn fetch_catalog(&self, recorded_at: &str) -> Result<NousIngestionResult, CloudArenaError> {
        let url = format!("{}/models", self.base_url);
        info!("Consultando Nous Portal Inference API em {}...", url);

        let resp_res = self.client.get(&url).send().await;

        match resp_res {
            Ok(resp) if resp.status().is_success() => {
                let payload: NousModelsResponse = resp.json().await?;
                let mut canonical_models = Vec::new();
                let mut pricing_snapshots = Vec::new();
                let mut batch_snapshots = Vec::new();
                let mut aliases = Vec::new();
                let mut seen_canonicals = HashSet::new();

                if let Some(items) = payload.data {
                    for item in items {
                        let raw_id = item.id.clone();
                        let clean_id = raw_id.trim_start_matches('~').to_string();

                        // Trata variações de batch (:batch)
                        if clean_id.ends_with(":batch") {
                            let base_id = clean_id.trim_end_matches(":batch").to_string();
                            let ep = extract_pricing(item.pricing.as_ref());

                            batch_snapshots.push(PricingTelemetrySnapshot {
                                canonical_id: base_id.clone(),
                                source: "nous_portal_batch".to_string(),
                                prompt_price_per_m: ep.prompt_m,
                                completion_price_per_m: ep.comp_m,
                                cache_read_price_per_m: ep.cread_m,
                                cache_write_price_per_m: ep.cwrite_m,
                                original_prompt_price_per_m: ep.orig_prompt_m,
                                original_completion_price_per_m: ep.orig_comp_m,
                                discount_pct: ep.discount_pct,
                                ttft_ms: Some(5000.0), // SLA assíncrono em batch
                                throughput_tps: Some(150.0),
                                recorded_at: recorded_at.to_string(),
                            });

                            aliases.push((raw_id.clone(), base_id.clone(), "nous_batch".to_string()));
                            if raw_id != clean_id {
                                aliases.push((clean_id.clone(), base_id, "nous_batch".to_string()));
                            }
                            continue;
                        }

                        // Trata variações :nitro como aliases de velocidade para o base pago;
                        // preserva :free como modelo gratuito canônico ($0.00/1M) utilizável no Hermes.
                        if clean_id.ends_with(":nitro") {
                            let base_id = clean_id.split(':').next().unwrap_or(&clean_id).to_string();
                            aliases.push((raw_id.clone(), base_id.clone(), "nous_variant".to_string()));
                            if raw_id != clean_id {
                                aliases.push((clean_id.clone(), base_id, "nous_variant".to_string()));
                            }
                            continue;
                        }

                        // Registra alias de roteamento se o ID original começava com ~
                        if raw_id.starts_with('~') {
                            aliases.push((raw_id.clone(), clean_id.clone(), "nous_router".to_string()));
                        }

                        // Se o modelo canônico já foi registrado (ex: versão sem ~ após com ~), evita duplicatas
                        if seen_canonicals.contains(&clean_id) {
                            continue;
                        }
                        seen_canonicals.insert(clean_id.clone());

                        // Determina developer e família
                        let (developer, family) = infer_developer_and_family(&clean_id);

                        // Determina suporte a tools, structured output e caching
                        let supports_tools = item
                            .supported_parameters
                            .as_ref()
                            .map(|params| params.iter().any(|p| p == "tools" || p == "tool_choice"))
                            .unwrap_or(false);

                        let supports_structured_outputs = item
                            .supported_parameters
                            .as_ref()
                            .map(|params| params.iter().any(|p| p == "response_format"))
                            .unwrap_or(false);

                        let mut ep = extract_pricing(item.pricing.as_ref());
                        if clean_id.ends_with(":free") {
                            ep.prompt_m = 0.0;
                            ep.comp_m = 0.0;
                            ep.cread_m = 0.0;
                            ep.cwrite_m = 0.0;
                            ep.orig_prompt_m = None;
                            ep.orig_comp_m = None;
                            ep.discount_pct = None;
                        }
                        let supports_caching = ep.cread_m > 0.0;
                        let is_open_weight = item.is_open_weight.unwrap_or(false);
                        let is_moderated = item
                            .top_provider
                            .as_ref()
                            .and_then(|tp| tp.is_moderated)
                            .unwrap_or(false);

                        let is_multimodal = item
                            .architecture
                            .as_ref()
                            .map(|arch| {
                                let mod_str = arch.modality.as_deref().unwrap_or("").to_lowercase();
                                let inputs = arch.input_modalities.as_ref();
                                mod_str.contains("image")
                                    || mod_str.contains("vision")
                                    || mod_str.contains("audio")
                                    || inputs
                                        .map(|inps| inps.iter().any(|i| i == "image" || i == "vision" || i == "audio"))
                                        .unwrap_or(false)
                            })
                            .unwrap_or(false);

                        let display_name = format_model_display_name(item.name.clone(), &clean_id);
                        let context_window = item.context_length.unwrap_or(128_000);

                        canonical_models.push(CanonicalModel {
                            id: clean_id.clone(),
                            display_name,
                            family,
                            developer,
                            context_window,
                            supports_tools,
                            supports_structured_outputs,
                            supports_caching,
                            is_multimodal,
                            is_open_weight,
                            is_moderated,
                            zdr_available: false,
                            released_at: item.created.filter(|ts| *ts > 0),
                            created_at: recorded_at.to_string(),
                        });

                        pricing_snapshots.push(PricingTelemetrySnapshot {
                            canonical_id: clean_id.clone(),
                            source: "nous_portal".to_string(),
                            prompt_price_per_m: ep.prompt_m,
                            completion_price_per_m: ep.comp_m,
                            cache_read_price_per_m: ep.cread_m,
                            cache_write_price_per_m: ep.cwrite_m,
                            original_prompt_price_per_m: ep.orig_prompt_m,
                            original_completion_price_per_m: ep.orig_comp_m,
                            discount_pct: ep.discount_pct,
                            ttft_ms: Some(estimate_ttft(&clean_id)),
                            throughput_tps: Some(estimate_throughput(&clean_id)),
                            recorded_at: recorded_at.to_string(),
                        });

                        // Registra aliases adicionais do modelo
                        if let Some(ref model_aliases) = item.aliases {
                            for a in model_aliases {
                                if a != &clean_id && a != &raw_id {
                                    aliases.push((a.clone(), clean_id.clone(), "nous_api".to_string()));
                                }
                            }
                        }
                    }
                }

                info!(
                    "Ingestão do Nous Portal concluída com sucesso: {} modelos canônicos, {} tarifas realtime, {} tarifas batch, {} aliases.",
                    canonical_models.len(),
                    pricing_snapshots.len(),
                    batch_snapshots.len(),
                    aliases.len()
                );

                Ok(NousIngestionResult {
                    canonical_models,
                    pricing_snapshots,
                    batch_snapshots,
                    aliases,
                })
            }
            Ok(resp) => {
                let status = resp.status();
                warn!("Nous Portal retornou status HTTP {}: utilizando catálogo de fallback.", status);
                Ok(get_offline_fallback_result(recorded_at))
            }
            Err(e) => {
                warn!("Falha de conexão com Nous Portal ({}): utilizando catálogo de fallback.", e);
                Ok(get_offline_fallback_result(recorded_at))
            }
        }
    }

    /// Método de compatibilidade que extrai snapshots de precificação.
    pub async fn fetch_pricing_snapshots(
        &self,
        _resolver: &CanonicalResolver,
        recorded_at: &str,
    ) -> Result<Vec<PricingTelemetrySnapshot>, CloudArenaError> {
        let res = self.fetch_catalog(recorded_at).await?;
        Ok(res.pricing_snapshots)
    }
}

struct ExtractedNousPricing {
    prompt_m: f64,
    comp_m: f64,
    cread_m: f64,
    cwrite_m: f64,
    orig_prompt_m: Option<f64>,
    orig_comp_m: Option<f64>,
    discount_pct: Option<f64>,
}

/// Converte valor unitário (< 0.01 USD/token) para USD por 1M tokens.
pub(crate) fn normalize_price_per_m(raw: f64) -> f64 {
    if raw > 0.0 && raw < 0.01 {
        raw * 1_000_000.0
    } else {
        raw
    }
}

/// Extrai precificação atual e promocional (`pricing.original`) em USD por 1M tokens.
fn extract_pricing(pricing: Option<&NousPricing>) -> ExtractedNousPricing {
    let Some(p) = pricing else {
        return ExtractedNousPricing {
            prompt_m: 0.0,
            comp_m: 0.0,
            cread_m: 0.0,
            cwrite_m: 0.0,
            orig_prompt_m: None,
            orig_comp_m: None,
            discount_pct: None,
        };
    };

    let p_prompt = normalize_price_per_m(parse_price_value(p.prompt.as_ref()));
    let p_comp = normalize_price_per_m(parse_price_value(p.completion.as_ref()));
    let raw_cread = parse_price_value(p.input_cache_read.as_ref())
        .max(parse_price_value(p.cache_read.as_ref()));
    let raw_cwrite = parse_price_value(p.cache_write.as_ref());

    let p_cread = if raw_cread > 0.0 {
        normalize_price_per_m(raw_cread)
    } else if p_prompt > 0.0 {
        p_prompt * 0.20
    } else {
        0.0
    };
    let p_cwrite = if raw_cwrite > 0.0 {
        normalize_price_per_m(raw_cwrite)
    } else if p_prompt > 0.0 {
        p_prompt * 1.25
    } else {
        0.0
    };

    let (orig_prompt_m, orig_comp_m, discount_pct) = if let Some(ref orig) = p.original {
        let op = normalize_price_per_m(parse_price_value(orig.prompt.as_ref()));
        let oc = normalize_price_per_m(parse_price_value(orig.completion.as_ref()));
        let orig_blended = 0.25 * op + 0.75 * oc;
        let cur_blended = 0.25 * p_prompt + 0.75 * p_comp;
        if orig_blended > 0.0 && cur_blended < orig_blended * 0.99 {
            let pct = (((orig_blended - cur_blended) / orig_blended) * 100.0 * 10.0).round() / 10.0;
            (Some(op), Some(oc), Some(pct))
        } else {
            (None, None, None)
        }
    } else {
        (None, None, None)
    };

    ExtractedNousPricing {
        prompt_m: p_prompt,
        comp_m: p_comp,
        cread_m: p_cread,
        cwrite_m: p_cwrite,
        orig_prompt_m,
        orig_comp_m,
        discount_pct,
    }
}

/// Formata o display_name oficial preservando marcador explícito em variantes `:free`.
pub(crate) fn format_model_display_name(raw_name: Option<String>, id: &str) -> String {
    let base = raw_name
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| id.to_string());
    if id.ends_with(":free") && !base.to_lowercase().contains("free") {
        format!("{} (Free)", base)
    } else {
        base
    }
}

/// Faz parsing flexível de campos de preço (string ou número).
pub(crate) fn parse_price_value(val: Option<&serde_json::Value>) -> f64 {
    match val {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(serde_json::Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Infere fornecedor (developer) e família a partir do slug do modelo.
pub(crate) fn infer_developer_and_family(id: &str) -> (String, String) {
    let clean = id.trim_start_matches('~');
    let parts: Vec<&str> = clean.split('/').collect();
    let developer = if parts.len() > 1 {
        parts[0].to_string()
    } else {
        "nous".to_string()
    };
    let model_name = if parts.len() > 1 { parts[1] } else { parts[0] };
    let lower = model_name.to_lowercase();

    let family = if lower.contains("claude") {
        "claude".to_string()
    } else if lower.contains("gpt") {
        "gpt".to_string()
    } else if lower.contains("gemini") {
        "gemini".to_string()
    } else if lower.contains("deepseek") {
        "deepseek".to_string()
    } else if lower.contains("qwen") {
        "qwen".to_string()
    } else if lower.contains("glm") {
        "glm".to_string()
    } else if lower.contains("mistral") || lower.contains("mixtral") || lower.contains("codestral") {
        "mistral".to_string()
    } else if lower.contains("llama") || lower.contains("hermes") {
        "llama-hermes".to_string()
    } else if lower.contains("grok") {
        "grok".to_string()
    } else if lower.contains("kimi") || lower.contains("moonshot") {
        "kimi".to_string()
    } else if lower.contains("mimo") {
        "mimo".to_string()
    } else if lower.contains("muse") {
        "muse".to_string()
    } else if lower.contains("hy4") || lower.contains("hunyuan") || developer == "tencent" {
        "hy".to_string()
    } else if lower.contains("solar") || developer == "upstage" {
        "solar".to_string()
    } else if lower.contains("longcat") || developer == "meituan" {
        "longcat".to_string()
    } else if lower.contains("minimax") || developer == "minimax" {
        "minimax".to_string()
    } else if lower.contains("nemotron") || developer == "nvidia" {
        "nemotron".to_string()
    } else if lower.contains("nova") || developer == "amazon" {
        "nova".to_string()
    } else if lower.contains("command") || developer == "cohere" {
        "cohere".to_string()
    } else if lower.contains("sonar") || developer == "perplexity" {
        "sonar".to_string()
    } else if lower.contains("doubao") || lower.contains("seed") || developer == "bytedance-seed" {
        "seed".to_string()
    } else {
        developer.clone()
    };

    (developer, family)
}

/// Estima TTFT típico (ms) e Throughput típico (TPS) por classe arquitetural real.
fn estimate_latency_and_throughput(id: &str) -> (f64, f64) {
    let lower = id.to_lowercase();
    if lower.contains("cerebras") {
        (160.0, 420.0)
    } else if lower.contains("groq") {
        (190.0, 280.0)
    } else if lower.contains("flash-lite") || lower.contains("nano") || lower.contains("-3b") {
        (185.0, 160.0)
    } else if lower.contains("flash")
        || lower.contains("haiku")
        || lower.contains("luna")
        || lower.contains("-8b")
        || ((lower.contains("-mini") || lower.contains("mini-") || lower.contains("solar-mini") || lower.ends_with("mini"))
            && !lower.contains("gemini")
            && !lower.contains("minimax"))
    {
        (220.0, 145.0)
    } else if lower.contains("opus")
        || lower.contains("fable")
        || lower.contains("astra")
        || lower.contains("reasoner")
        || lower.contains("-r1")
        || lower.contains("405b")
        || lower.contains("2.4t")
        || lower.contains("501b")
        || lower.contains("550b")
        || lower.contains("wonder")
    {
        (760.0, 48.0)
    } else if lower.contains("hydrogen")
        || lower.contains("deepseek-chat")
        || lower.contains("deepseek-v3")
        || lower.contains("minimax-m")
        || lower.contains("-plus")
        || lower.contains("70b")
        || lower.contains("27b")
    {
        (340.0, 102.0)
    } else if lower.contains("glm-5.3") && !lower.contains("prime") {
        (360.0, 98.0)
    } else if lower.contains("carbon")
        || lower.contains("argon")
        || lower.contains("sonnet")
        || lower.contains("sol")
        || lower.contains("terra")
        || lower.contains("max")
        || lower.contains("prime")
        || lower.contains("grok-4")
        || lower.contains("kimi-k3")
        || lower.contains("-pro")
        || lower.contains("coder")
    {
        (430.0, 85.0)
    } else {
        (460.0, 75.0)
    }
}

/// Estima TTFT típico em milissegundos para modelos conhecidos.
pub fn estimate_ttft(id: &str) -> f64 {
    estimate_latency_and_throughput(id).0
}

/// Estima Throughput típico em TPS para modelos conhecidos.
pub fn estimate_throughput(id: &str) -> f64 {
    estimate_latency_and_throughput(id).1
}

/// Fornece catálogo canônico de fallback quando o Nous Portal estiver inacessível offline.
fn get_offline_fallback_result(recorded_at: &str) -> NousIngestionResult {
    let seeds = crate::canonical::seed_aliases::get_initial_seed_models();
    let mut canonical_models = Vec::new();
    let mut pricing_snapshots = Vec::new();
    let mut aliases = Vec::new();

    for item in seeds {
        let m = item.model;
        let p_prompt = if m.id.contains("opus") || m.id.contains("astra") {
            10.0
        } else if m.id.contains("sonnet") || m.id.contains("argon") || m.id.contains("sol") {
            2.0
        } else if m.id.contains("flash") || m.id.contains("mini") || m.id.contains("luna") {
            0.08
        } else {
            0.40
        };
        let p_comp = p_prompt * 4.0;
        pricing_snapshots.push(PricingTelemetrySnapshot {
            canonical_id: m.id.clone(),
            source: "nous_portal".to_string(),
            prompt_price_per_m: p_prompt,
            completion_price_per_m: p_comp,
            cache_read_price_per_m: p_prompt * 0.20,
            cache_write_price_per_m: p_prompt * 1.25,
            original_prompt_price_per_m: None,
            original_completion_price_per_m: None,
            discount_pct: None,
            ttft_ms: Some(estimate_ttft(&m.id)),
            throughput_tps: Some(estimate_throughput(&m.id)),
            recorded_at: recorded_at.to_string(),
        });
        for (alias, src) in item.aliases {
            aliases.push((alias.to_string(), m.id.clone(), src.to_string()));
        }
        canonical_models.push(m);
    }

    NousIngestionResult {
        canonical_models,
        pricing_snapshots,
        batch_snapshots: Vec::new(),
        aliases,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_pricing_parses_nous_original_discount_pct() {
        let json = serde_json::json!({
            "prompt": "0.0000001668",
            "completion": "0.0000005002",
            "input_cache_read": "0.0000000084",
            "original": {
                "prompt": "0.0000008340",
                "completion": "0.0000025010",
                "input_cache_read": "0.0000000420"
            }
        });
        let parsed: NousPricing = serde_json::from_value(json).expect("valid NousPricing JSON");
        let ep = extract_pricing(Some(&parsed));
        assert!((ep.prompt_m - 0.1668).abs() < 1e-4);
        assert!((ep.orig_prompt_m.unwrap() - 0.8340).abs() < 1e-4);
        assert_eq!(ep.discount_pct, Some(80.0));
    }
}
