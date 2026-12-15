//! # souls_inference_runtime (Souls Engine)
//!
//! Bare-metal silicon execution and inference governance layer:
//! - Tier 0: ONNX Runtime on CPU AVX2 (GLiClass Multilang Ultra / ModernBERT) with 0 MB VRAM.
//! - Tier 0.5: Logit Probing probability engine (Gemma-4 / Phi-4-mini) on CPU Host with 0 MB VRAM.
//! - Tier 1: Upstream official llama.cpp engine on dGPU RTX 2060m with Asymmetric KV Cache (Key: FP16, Value: Q4_0).
//! - Hardware Watchdog: Active thermodynamic monitoring via NVML and EWMA thermal prediction (ADR-004).
//! - GGUF Parser: Zero-copy O(1) header inspection via `memmap2`.
//! - Response Healing: Deterministic stack-based JSON repair pipeline.

pub mod cohomology;
pub mod constrained;
pub mod dxgi_probe;
pub mod embeddings;
pub mod error;
pub mod gguf_mmap;
pub mod healing;
pub mod inference;
pub mod llamacpp;
pub mod minions;
pub mod nvml;
pub mod onnx;
pub mod padder;
pub mod vision_ephemeral;
pub mod warm_server;

// Re-export canonical types and functions
pub use cohomology::{
    boost_memory_conflict, compute_cohomology, CohomologyResult, FactEdge, RelationKind,
    RestrictionMatrix, SocraticFactGraph,
};
pub use constrained::{
    ByteMask, GbnfGrammarGenerator, JsonParserState, StreamConstraintDecoder,
};
pub use dxgi_probe::{
    classify_gpu_kind, classify_hardware_tier, detect_npu_info, enumerate_gpu_adapters,
    query_disk_space_info, recommend_backend_for_adapter,
};
pub use embeddings::{
    discover_local_embedding_model, format_embedding_input, infer_pooling_for_model,
    truncate_mrl_and_l2_normalize, EmbeddingServerConfig, LocalEmbeddingProvider,
    ManagedEmbeddingServer,
};
pub use error::InferenceError;
pub use gguf_mmap::{
    inspect_gguf_metadata_o1, parse_gguf_slice, BoundedGgufPool, GgufMappedReader,
    GgufMetadataInfo, MAX_MAPPED_HANDLES,
};
pub use healing::heal_json_response;
pub use inference::{
    get_or_compile_grammar, gpu_execution_lock, grammar_cache, is_auxiliary_gguf_artifact_public,
    resolve_llama_bench_binary, resolve_llama_cli_binary, resolve_llama_completion_binary,
    resolve_llama_server_binary, resolve_llamacpp_binary_for_backend, resolve_latest_llamacpp_binary,
    runtime_dir, CompiledGrammar, GenOutput, GenParams, HardwareProfileMetrics, KvCacheConfig,
    KvCacheType, Tier1GenerativeEngine,
};
pub use llamacpp::{
    LlamaBatchLayout, LlamaLogitProber, LogitProbingOutput,
    CANONICAL_VOCAB_PROJECTION_SIZE, ENTROPY_CIRCUIT_BREAKER_THRESHOLD,
};
pub use minions::{
    EpistemicClaimOutput, MinionBatchOrchestrator, MinionDeviceTarget, MinionTask, MinionTaskKind,
    StatisticDataPoint, StructuredLocalOutput, WDDM_MINIONS_SAFE_VRAM_CEILING_MB,
};
pub use nvml::{
    compute_thermodynamic_barrier, current_process_ram_mb, evaluate_operational_zone,
    evaluate_operational_zone_agnostic, get_idle_seconds, query_system_ram_mb,
    GpuTelemetrySnapshot, HardwareSnapshot, HardwareWatchdog, HostCpuLoadSampler,
    OperationalZone, RTX_2060M_VRAM_TOTAL_MB, simulated_rtx2060m_snapshot,
};
pub use onnx::{
    ClassificationLabel, ClassificationOutput, OrtClassifierEngine, OrtSessionBuilder,
    OrtSessionConfig, MAX_TRIAGE_CHARS,
};
pub use padder::{
    apply_block_boundary_padding, resolve_model_pad_token, resolve_model_pad_token_from_path,
    BlockBoundaryPadder, IngestedBuffer, PromptPackagingInfo, BLOCK_BOUNDARY_ALIGNMENT,
    MMAP_THRESHOLD_BYTES,
};
pub use vision_ephemeral::{
    EphemeralVisionOutcome, EphemeralVisionRequest, EphemeralVisionRunner,
    EPHEMERAL_VLM_MAX_TEMP_C, EPHEMERAL_VLM_MAX_VRAM_USED_MB,
};
pub use warm_server::{
    build_router_mode_args, compute_warm_server_plan, compute_warm_server_plan_with_alias,
    compute_warm_server_plan_with_config, generate_router_models_preset_ini,
    gpu_async_execution_lock, parse_kv_cache_type, probe_local_llama_server_health,
    strip_windows_unc_prefix, write_router_models_preset_ini, ManagedLlamaServer,
    RouterPresetModelSpec, WarmServerConfig, WarmServerLaunchPlan, WarmServerStatus,
};
pub use souls_protocol::{
    DynamicReasoningRecommendation, ProviderReasoningPayloads, ReasoningEffortLevel,
};

use std::path::Path;
use std::sync::{Arc, Mutex};

/// Unified Facade for the Souls Inference Runtime.
pub struct InferenceRuntime {
    watchdog: Arc<Mutex<HardwareWatchdog>>,
    classifier: &'static OrtClassifierEngine,
    prober: LlamaLogitProber,
    tier1: Tier1GenerativeEngine,
    gguf_pool: Arc<BoundedGgufPool>,
    warm_server: Arc<ManagedLlamaServer>,
}

impl InferenceRuntime {
    /// Creates a unified inference runtime with default configuration.
    pub fn new() -> Self {
        let watchdog = Arc::new(Mutex::new(HardwareWatchdog::new()));
        let warm_server = Arc::new(ManagedLlamaServer::new(
            Arc::clone(&watchdog),
            WarmServerConfig::default(),
        ));
        Self {
            watchdog,
            classifier: OrtClassifierEngine::global(),
            prober: LlamaLogitProber::new(),
            tier1: Tier1GenerativeEngine::new(),
            gguf_pool: Arc::new(BoundedGgufPool::new()),
            warm_server,
        }
    }

    /// Obtains a clone of the hardware watchdog mutex.
    pub fn watchdog(&self) -> Arc<Mutex<HardwareWatchdog>> {
        Arc::clone(&self.watchdog)
    }

    /// Obtains a clone of the bounded GGUF handle pool.
    pub fn gguf_pool(&self) -> Arc<BoundedGgufPool> {
        Arc::clone(&self.gguf_pool)
    }

    /// Obtains a handle to the managed warm `llama-server --jinja` lifecycle controller.
    pub fn warm_server(&self) -> Arc<ManagedLlamaServer> {
        Arc::clone(&self.warm_server)
    }

    /// Tier 0 Classification (CPU Host AVX2, 0 MB VRAM).
    pub async fn infer_tier0_classify(
        &self,
        input: &str,
    ) -> Result<ClassificationOutput, InferenceError> {
        let candidates = ["code", "chat", "security", "memory", "general"];
        self.classifier.classify(input, &candidates)
    }

    /// Tier 0.5 Logit Probing (CPU Host AVX2, 0 MB VRAM).
    pub async fn infer_tier05_probe(
        &self,
        prompt: &str,
    ) -> Result<LogitProbingOutput, InferenceError> {
        self.prober.probe_logits(prompt)
    }

    /// Combined Tier 0 + Tier 0.5 Intent evaluation and Epistemic entropy probing (0 MB VRAM).
    pub async fn evaluate_intent(
        &self,
        prompt: &str,
    ) -> Result<serde_json::Value, InferenceError> {
        self.evaluate_intent_with_retry(prompt, false).await
    }

    /// Combined Tier 0 + Tier 0.5 Intent evaluation with Fallback Escalation support.
    pub async fn evaluate_intent_with_retry(
        &self,
        prompt: &str,
        is_retry: bool,
    ) -> Result<serde_json::Value, InferenceError> {
        let classify = self.infer_tier0_classify(prompt).await?;
        let probe = self.infer_tier05_probe(prompt).await?;
        let reasoning = calculate_reasoning_effort(probe.entropy, &classify.top_label, is_retry);

        Ok(serde_json::json!({
            "intent": classify.top_label,
            "confidence": classify.confidence,
            "entropy": probe.entropy,
            "binary_entropy": probe.binary_entropy,
            "circuit_breaker_triggered": probe.circuit_breaker_triggered,
            "latency_ms": probe.latency_ms + classify.latency_ms,
            "vram_mb": 0,
            "source": probe.source,
            "scores": classify.scores,
            "reasoning_recommendation": reasoning,
        }))
    }

    /// Tier 1 Generation (dGPU RTX 2060m with Asymmetric KV Cache).
    pub async fn infer_tier1_generate(
        &self,
        prompt: &str,
        params: &GenParams,
    ) -> Result<String, InferenceError> {
        let mut wd = self.watchdog.lock().map_err(|_| {
            InferenceError::OnnxError("Watchdog lock poisoned".to_string())
        })?;

        let res = self.tier1.generate(prompt, params, &mut wd)?;
        Ok(res.text)
    }

    /// Physical token generation against a designated model path and prompt.
    pub async fn infer_model_generate(
        &self,
        model_path: &Path,
        prompt: &str,
        params: &GenParams,
    ) -> Result<GenOutput, InferenceError> {
        let mut wd = self.watchdog.lock().map_err(|_| {
            InferenceError::OnnxError("Watchdog lock poisoned".to_string())
        })?;

        self.tier1.generate_with_model(model_path, prompt, params, &mut wd)
    }

    /// Zero-copy O(1) GGUF metadata inspection backed by the bounded handle pool.
    pub fn inspect_gguf(&self, path: &Path) -> Result<GgufMetadataInfo, InferenceError> {
        self.gguf_pool.inspect_metadata(path)
    }

    /// In-flight JSON healing pipeline.
    pub fn heal_json(&self, raw: &str) -> Result<serde_json::Value, InferenceError> {
        heal_json_response(raw)
    }

    /// Measures physical hardware profiling metrics (TTFT, TPOT, TPS) on bare-metal silicion.
    pub fn profile_hardware(
        &self,
        model_path: &Path,
        n_prompt: u32,
        n_gen: u32,
        force_cpu: bool,
    ) -> Result<HardwareProfileMetrics, InferenceError> {
        self.tier1.profile_model_hardware(model_path, n_prompt, n_gen, force_cpu)
    }

    /// Returns a block boundary padder configured dynamically for a specific model or architecture family.
    pub fn block_padder(&self, model_id_or_arch: &str) -> BlockBoundaryPadder {
        BlockBoundaryPadder::for_model(model_id_or_arch)
    }

    /// Calculates packaging metrics for an inference prompt with 64-token block boundary alignment.
    pub fn package_prompt(&self, prompt: &str, model_id_or_arch: &str) -> PromptPackagingInfo {
        let padder = self.block_padder(model_id_or_arch);
        let raw_tokens = (prompt.len() / 4).max(1);
        PromptPackagingInfo::from_raw_tokens(raw_tokens, &padder)
    }
}

impl Default for InferenceRuntime {
    fn default() -> Self {
        Self::new()
    }
}

/// Calculates dynamic reasoning effort and token thinking budget based on Tier 0.5 epistemic entropy,
/// intent categorization, and progressive escalation for retries (FinOps ADR).
pub fn calculate_reasoning_effort(
    entropy: f32,
    intent: &str,
    is_retry: bool,
) -> DynamicReasoningRecommendation {
    let base_level = if intent == "echo" || intent == "passthrough" {
        ReasoningEffortLevel::None
    } else if entropy < 0.18 || intent == "formatting" || intent == "docstring" {
        ReasoningEffortLevel::Minimal
    } else if entropy < 0.35 || intent == "json_extraction" {
        ReasoningEffortLevel::Low
    } else if entropy > 0.88 || intent == "kernel_formal_proof" {
        ReasoningEffortLevel::Ultra
    } else if entropy > 0.78 || intent == "mathematics" {
        ReasoningEffortLevel::XHigh
    } else if entropy > 0.65
        || intent == "architecture_design"
        || intent == "security"
    {
        ReasoningEffortLevel::High
    } else {
        ReasoningEffortLevel::Medium
    };

    let (final_level, escalated) = if is_retry {
        let escalated_level = base_level.escalate_retry();
        (escalated_level, true)
    } else {
        (base_level, false)
    };

    let budget = match final_level {
        ReasoningEffortLevel::None => 0,
        ReasoningEffortLevel::Minimal => 512,
        ReasoningEffortLevel::Low => 1024,
        ReasoningEffortLevel::Medium => 4096,
        ReasoningEffortLevel::High => 16384,
        ReasoningEffortLevel::XHigh => 24576,
        ReasoningEffortLevel::Ultra => 32768,
    };

    let rationale = if escalated {
        format!(
            "Escalated reasoning effort due to retry on {} (entropy: {:.2})",
            intent, entropy
        )
    } else {
        format!(
            "Calculated reasoning effort based on intent {} and entropy {:.2}",
            intent, entropy
        )
    };

    DynamicReasoningRecommendation::new(
        final_level,
        budget,
        entropy as f64,
        escalated,
        rationale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_unified_inference_runtime_tier0() {
        let runtime = InferenceRuntime::new();
        let res = runtime
            .infer_tier0_classify("fn compute_entropy() -> f32")
            .await
            .expect("Tier 0 classification failed");

        assert_eq!(res.top_label, "code");
        assert_eq!(res.vram_mb, 0);
    }

    #[tokio::test]
    async fn test_unified_inference_runtime_tier05() {
        let runtime = InferenceRuntime::new();
        let res = runtime
            .infer_tier05_probe("Evaluate concurrency lock contention")
            .await
            .expect("Tier 0.5 probing failed");

        assert_eq!(res.vram_mb, 0);
        assert!(res.latency_ms < 150.0);
    }

    #[tokio::test]
    async fn test_unified_inference_runtime_tier1() {
        let runtime = InferenceRuntime::new();
        let params = GenParams::default();
        let res = runtime
            .infer_tier1_generate("Generate a short answer", &params)
            .await
            .expect("Tier 1 generation failed");

        assert!(!res.is_empty());
    }

    #[tokio::test]
    async fn test_unified_inference_runtime_evaluate_intent() {
        let runtime = InferenceRuntime::new();
        let res = runtime
            .evaluate_intent("Write a rust parser with nom")
            .await
            .expect("evaluate_intent failed");

        assert_eq!(res["intent"], "code");
        assert_eq!(res["vram_mb"], 0);
        assert!(res["latency_ms"].as_f64().unwrap() > 0.0);
        assert!(res["reasoning_recommendation"]["reasoning_effort"].is_string());
        assert!(res["reasoning_recommendation"]["thinking_budget_tokens"].as_u64().unwrap() > 0);
    }

    #[test]
    fn test_calculate_reasoning_effort_stages_and_fallback() {
        // Estágio 1: Minimal (H < 0.18)
        let min = calculate_reasoning_effort(0.12, "formatting", false);
        assert_eq!(min.reasoning_effort, ReasoningEffortLevel::Minimal);
        assert_eq!(min.thinking_budget_tokens, 512);
        assert!(!min.is_escalated_retry);

        // Estágio 2: Baixa entropia (0.18 <= H < 0.35)
        let low = calculate_reasoning_effort(0.28, "json_extraction", false);
        assert_eq!(low.reasoning_effort, ReasoningEffortLevel::Low);
        assert_eq!(low.thinking_budget_tokens, 1024);
        assert!(!low.is_escalated_retry);

        // Estágio 3: Média entropia (0.35 <= H <= 0.65)
        let med = calculate_reasoning_effort(0.48, "code_refactoring", false);
        assert_eq!(med.reasoning_effort, ReasoningEffortLevel::Medium);
        assert_eq!(med.thinking_budget_tokens, 4096);

        // Estágio 4: Alta entropia (0.65 < H <= 0.78)
        let high = calculate_reasoning_effort(0.70, "architecture_design", false);
        assert_eq!(high.reasoning_effort, ReasoningEffortLevel::High);
        assert_eq!(high.thinking_budget_tokens, 16384);

        // Estágio 5: Extra-Alta entropia (0.78 < H <= 0.88)
        let xhigh = calculate_reasoning_effort(0.82, "mathematics", false);
        assert_eq!(xhigh.reasoning_effort, ReasoningEffortLevel::XHigh);
        assert_eq!(xhigh.thinking_budget_tokens, 24576);

        // Estágio 6: Ultra entropia (H > 0.88)
        let ultra = calculate_reasoning_effort(0.92, "kernel_formal_proof", false);
        assert_eq!(ultra.reasoning_effort, ReasoningEffortLevel::Ultra);
        assert_eq!(ultra.thinking_budget_tokens, 32768);

        // Teste de Fallback Escalation em retry: Minimal -> Low
        let esc_min = calculate_reasoning_effort(0.12, "formatting", true);
        assert_eq!(esc_min.reasoning_effort, ReasoningEffortLevel::Low);
        assert_eq!(esc_min.thinking_budget_tokens, 1024);
        assert!(esc_min.is_escalated_retry);

        // Teste de Fallback Escalation em retry: Low -> Medium
        let esc_low = calculate_reasoning_effort(0.28, "json_extraction", true);
        assert_eq!(esc_low.reasoning_effort, ReasoningEffortLevel::Medium);
        assert_eq!(esc_low.thinking_budget_tokens, 4096);
        assert!(esc_low.is_escalated_retry);

        // Teste de Fallback Escalation em retry: Medium -> High
        let esc_med = calculate_reasoning_effort(0.48, "code_refactoring", true);
        assert_eq!(esc_med.reasoning_effort, ReasoningEffortLevel::High);
        assert_eq!(esc_med.thinking_budget_tokens, 16384);
        assert!(esc_med.is_escalated_retry);

        // Teste de Fallback Escalation em retry: High -> XHigh (não pula degrau!)
        let esc_high = calculate_reasoning_effort(0.70, "architecture_design", true);
        assert_eq!(esc_high.reasoning_effort, ReasoningEffortLevel::XHigh);
        assert_eq!(esc_high.thinking_budget_tokens, 24576);
        assert!(esc_high.is_escalated_retry);

        // Teste de Fallback Escalation em retry: XHigh -> Ultra
        let esc_xhigh = calculate_reasoning_effort(0.82, "mathematics", true);
        assert_eq!(esc_xhigh.reasoning_effort, ReasoningEffortLevel::Ultra);
        assert_eq!(esc_xhigh.thinking_budget_tokens, 32768);
        assert!(esc_xhigh.is_escalated_retry);
    }

    #[test]
    fn test_unified_inference_runtime_prompt_packaging_and_padder() {
        let runtime = InferenceRuntime::new();

        // Qwen model family
        let qwen_padder = runtime.block_padder("qwen2.5-coder-7b-instruct");
        assert_eq!(qwen_padder.pad_token_id, 151643);
        assert_eq!(qwen_padder.alignment, 64);

        let qwen_pkg = runtime.package_prompt("fn test() { let x = 1; }", "qwen2.5");
        assert_eq!(qwen_pkg.pad_token_id, 151643);
        assert_eq!(qwen_pkg.padded_token_boundary % 64, 0);
        assert!(qwen_pkg.is_64_aligned);
        assert!(qwen_pkg.prefix_cache_friendly);

        // Llama / DeepSeek family
        let llama_pkg = runtime.package_prompt("Explain monads in category theory", "llama-3.2-3b");
        assert_eq!(llama_pkg.pad_token_id, 128001);
        assert_eq!(llama_pkg.padded_token_boundary % 64, 0);
        assert!(llama_pkg.is_64_aligned);
    }
}
