//! # openrouter.rs — Ingestor da API OpenRouter
//!
//! Consome o endpoint /api/v1/models da OpenRouter, extraindo tarifas de mercado
//! (Market Price) para comparação com o Nous Portal, e os benchmarks oficiais
//! do Artificial Analysis (Intelligence Index, Coding Index e Agentic Index).

use crate::canonical::CanonicalResolver;
use crate::domain::{BenchmarkSnapshot, CanonicalModel, PricingTelemetrySnapshot};
use crate::error::CloudArenaError;
use crate::sources::nous::{format_model_display_name, infer_developer_and_family, parse_price_value};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION};
use serde::Deserialize;
use std::collections::HashSet;
use std::time::Duration;
use tracing::info;

#[derive(Debug, Clone)]
pub struct OpenRouterIngestionResult {
    pub canonical_models: Vec<CanonicalModel>,
    pub pricing_snapshots: Vec<PricingTelemetrySnapshot>,
    pub benchmark_snapshots: Vec<BenchmarkSnapshot>,
}

#[derive(Debug, Deserialize)]
pub struct OpenRouterModelsResponse {
    pub data: Vec<OpenRouterModelItem>,
}

#[derive(Debug, Deserialize)]
pub struct OpenRouterArchitecture {
    pub modality: Option<String>,
    pub input_modalities: Option<Vec<String>>,
    pub output_modalities: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct OpenRouterTopProvider {
    pub is_moderated: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct OpenRouterModelItem {
    pub id: String,
    pub name: Option<String>,
    pub created: Option<i64>,
    pub context_length: Option<i64>,
    pub is_open_weight: Option<bool>,
    pub top_provider: Option<OpenRouterTopProvider>,
    pub architecture: Option<OpenRouterArchitecture>,
    pub pricing: Option<OpenRouterPricing>,
    pub supported_parameters: Option<Vec<String>>,
    pub benchmarks: Option<OpenRouterBenchmarks>,
}

#[derive(Debug, Deserialize)]
pub struct OpenRouterPricing {
    pub prompt: Option<serde_json::Value>,
    pub completion: Option<serde_json::Value>,
    pub input_cache_read: Option<serde_json::Value>,
    pub input_cache_write: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct DesignArenaBenchmark {
    pub category: Option<String>,
    pub elo: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct OpenRouterBenchmarks {
    pub artificial_analysis: Option<ArtificialAnalysisScores>,
    pub design_arena: Option<Vec<DesignArenaBenchmark>>,
}

#[derive(Debug, Deserialize)]
pub struct ArtificialAnalysisScores {
    pub intelligence_index: Option<f64>,
    pub coding_index: Option<f64>,
    pub agentic_index: Option<f64>,
    pub engineering_index: Option<f64>,
    pub finance_and_accounting_index: Option<f64>,
    pub cyber_index: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct OpenRouterZdrResponse {
    data: Option<Vec<OpenRouterZdrItem>>,
}

#[derive(Debug, Deserialize)]
struct OpenRouterZdrItem {
    model_id: String,
}

pub struct OpenRouterClient {
    client: reqwest::Client,
    base_url: String,
    _api_key: Option<String>,
}

impl OpenRouterClient {
    pub fn new(base_url: &str, api_key: Option<String>, timeout_secs: u64) -> Self {
        let mut headers = HeaderMap::new();
        headers.insert("HTTP-Referer", HeaderValue::from_static("https://soulsengine.ai"));
        headers.insert("X-Title", HeaderValue::from_static("Souls Engine Bare-Metal"));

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

    /// Executa requisição para /api/v1/models e normaliza para snapshots de precificação de mercado e benchmarks do Artificial Analysis.
    pub async fn fetch_market_pricing_and_benchmarks(
        &self,
        resolver: &CanonicalResolver,
        recorded_at: &str,
    ) -> Result<OpenRouterIngestionResult, CloudArenaError> {
        let url = format!("{}/models", self.base_url);
        info!("Consultando OpenRouter API em {} para precificação de mercado e benchmarks...", url);
        let resp = self.client.get(&url).send().await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(CloudArenaError::SyncFailed(format!(
                "OpenRouter API retornou status {}: {}",
                status, body
            )));
        }

        let payload: OpenRouterModelsResponse = resp.json().await?;
        let mut canonical_models = Vec::new();
        let mut pricing_snapshots = Vec::new();
        let mut benchmark_snapshots = Vec::new();
        let mut seen_canonicals = HashSet::new();

        for item in payload.data {
            let raw_id = item.id.trim().to_string();
            if raw_id.is_empty() || raw_id.ends_with(":batch") || raw_id.ends_with(":nitro") {
                continue;
            }
            let clean_id = raw_id.trim_start_matches('~').to_lowercase();

            let canonical_id = match resolver.try_resolve(&clean_id) {
                Some(id) => id,
                None => clean_id.clone(),
            };

            let is_free = canonical_id.ends_with(":free");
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

            let (prompt_price_m, comp_price_m, cache_read_m, cache_write_m) = if is_free {
                (0.0, 0.0, 0.0, 0.0)
            } else if let Some(ref p) = item.pricing {
                let prompt_val = parse_price_value(p.prompt.as_ref());
                let comp_val = parse_price_value(p.completion.as_ref());
                let cread_val = parse_price_value(p.input_cache_read.as_ref());
                let cwrite_val = parse_price_value(p.input_cache_write.as_ref());

                let pm = prompt_val * 1_000_000.0;
                let cm = comp_val * 1_000_000.0;
                let cr = if cread_val > 0.0 {
                    cread_val * 1_000_000.0
                } else {
                    pm * 0.25
                };
                let cw = if cwrite_val > 0.0 {
                    cwrite_val * 1_000_000.0
                } else {
                    pm * 1.25
                };
                (pm, cm, cr, cw)
            } else {
                (0.0, 0.0, 0.0, 0.0)
            };

            let supports_caching = cache_read_m > 0.0;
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

            let (developer, family) = infer_developer_and_family(&canonical_id);
            let display_name = format_model_display_name(item.name.clone(), &canonical_id);
            let context_window = item.context_length.unwrap_or(128_000);

            let model_entry = CanonicalModel {
                id: canonical_id.clone(),
                display_name,
                family,
                developer,
                context_window,
                supports_tools,
                supports_structured_outputs,
                supports_caching,
                is_multimodal,
                is_open_weight: item.is_open_weight.unwrap_or(false),
                is_moderated: item
                    .top_provider
                    .as_ref()
                    .and_then(|tp| tp.is_moderated)
                    .unwrap_or(false),
                zdr_available: false,
                released_at: item.created.filter(|ts| *ts > 0),
                created_at: recorded_at.to_string(),
            };

            if !model_entry.is_generative_llm() {
                continue;
            }

            if seen_canonicals.insert(canonical_id.clone()) {
                canonical_models.push(model_entry);

                // 1. Extração de preços spot de mercado (inclusive $0.00 para modelos :free)
                if item.pricing.is_some() || is_free {
                    let throughput = crate::sources::nous::estimate_throughput(&canonical_id);
                    let ttft = crate::sources::nous::estimate_ttft(&canonical_id);

                    pricing_snapshots.push(PricingTelemetrySnapshot {
                        canonical_id: canonical_id.clone(),
                        source: "openrouter_market".to_string(),
                        prompt_price_per_m: prompt_price_m,
                        completion_price_per_m: comp_price_m,
                        cache_read_price_per_m: cache_read_m,
                        cache_write_price_per_m: cache_write_m,
                        original_prompt_price_per_m: None,
                        original_completion_price_per_m: None,
                        discount_pct: None,
                        ttft_ms: Some(ttft),
                        throughput_tps: Some(throughput),
                        recorded_at: recorded_at.to_string(),
                    });
                }
            }

            // 2. Extração de Benchmarks do Artificial Analysis e Design Arena
            if let Some(ref bm) = item.benchmarks {
                let design_score = bm.design_arena.as_ref().and_then(|entries| {
                    let vals: Vec<f64> = entries
                        .iter()
                        .filter(|e| {
                            matches!(
                                e.category.as_deref(),
                                Some("uicomponent" | "website" | "fullstack" | "codecategories")
                            )
                        })
                        .filter_map(|e| e.elo)
                        .collect();
                    if vals.is_empty() {
                        None
                    } else {
                        let avg_elo = vals.iter().sum::<f64>() / vals.len() as f64;
                        Some(((avg_elo - 900.0) / 7.0).clamp(25.0, 95.0))
                    }
                });

                let aa_opt = bm.artificial_analysis.as_ref();
                let general = aa_opt.and_then(|aa| aa.intelligence_index);
                let coding = aa_opt.and_then(|aa| aa.coding_index.or(aa.engineering_index));
                let agentic = aa_opt.and_then(|aa| aa.agentic_index);
                let hard = aa_opt.and_then(|aa| aa.intelligence_index.or(aa.cyber_index));

                if general.is_some() || coding.is_some() || agentic.is_some() || design_score.is_some() {
                    benchmark_snapshots.push(BenchmarkSnapshot {
                        canonical_id: canonical_id.clone(),
                        general_elo: general,
                        coding_elo: coding,
                        hard_prompts_elo: hard,
                        bfcl_score: agentic,
                        ifeval_score: None,
                        gpqa_score: aa_opt.and_then(|aa| aa.finance_and_accounting_index),
                        vqa_multimodal_score: design_score,
                        recorded_at: recorded_at.to_string(),
                    });
                }
            }
        }

        info!(
            "OpenRouter processado com sucesso: {} modelos canônicos, {} snapshots de mercado e {} benchmarks do Artificial Analysis.",
            canonical_models.len(),
            pricing_snapshots.len(),
            benchmark_snapshots.len()
        );

        Ok(OpenRouterIngestionResult {
            canonical_models,
            pricing_snapshots,
            benchmark_snapshots,
        })
    }

    /// Consulta `/endpoints/zdr` na OpenRouter para identificar modelos com Zero Data Retention.
    pub async fn fetch_zdr_model_ids(&self, resolver: &CanonicalResolver) -> HashSet<String> {
        let url = format!("{}/endpoints/zdr", self.base_url);
        let resp = match self
            .client
            .get(&url)
            .timeout(Duration::from_secs(8))
            .send()
            .await
        {
            Ok(r) if r.status().is_success() => r,
            _ => return HashSet::new(),
        };

        let payload: OpenRouterZdrResponse = match resp.json().await {
            Ok(p) => p,
            Err(_) => return HashSet::new(),
        };

        let mut ids = HashSet::new();
        if let Some(items) = payload.data {
            for item in items {
                let clean = item.model_id.trim().trim_start_matches('~').to_lowercase();
                if clean.is_empty() {
                    continue;
                }
                let resolved = resolver.try_resolve(&clean).unwrap_or(clean);
                ids.insert(resolved);
            }
        }
        ids
    }

    /// Método de compatibilidade para extração de snapshots de preços da OpenRouter.
    pub async fn fetch_pricing_snapshots(
        &self,
        resolver: &CanonicalResolver,
        recorded_at: &str,
    ) -> Result<Vec<PricingTelemetrySnapshot>, CloudArenaError> {
        let res = self.fetch_market_pricing_and_benchmarks(resolver, recorded_at).await?;
        Ok(res.pricing_snapshots)
    }
}
