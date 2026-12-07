//! Contextual Multi-Armed ParetoBandit with Thompson Sampling and Lock-Free Thermodynamic Watchdog.

use rand_distr::{Beta, Distribution};
use sqlx::{Pool, Sqlite};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tracing::{debug, info, warn};

use souls_inference_runtime::calculate_reasoning_effort;
use souls_inference_runtime::nvml::{
    BARRIER_LAMBDA, BARRIER_MU, OperationalZone, RTX_2060M_VRAM_TOTAL_MB,
    THERMAL_CRITICAL_C, THERMAL_NOMINAL_MAX_C, VRAM_FREE_CRITICAL_MB, VRAM_FREE_NOMINAL_MIN_MB,
};
use souls_memory::SoulsMemoryStore;
use souls_protocol::DynamicReasoningRecommendation;

use crate::cloud_provider::{classify_cost_ladder_rung, CostLadderRung};
use crate::context::TaskContext;
use crate::error::RouterError;
use crate::fallback::{CooldownManager, FallbackCandidate, FallbackChain, IncidentKind};
use crate::metrics::{calculate_e3_metric, TaskOutcome};
use crate::priors::{
    current_timestamp_sec, decay_bayesian_prior, ensure_router_tables, fetch_active_models,
    fetch_prior, update_bayesian_prior, update_model_telemetry, ModelRecord,
};

/// Maximum context tokens tolerated by local accelerated Tier 1 before mandatory failover to Cloud.
pub const LOCAL_ACCELERATED_MAX_CONTEXT_TOKENS: u32 = 16_000;

/// Returns `true` for legacy synthetic placeholder arms (`tier0_onnx_cpu`, `tier05_llama_cpu`, `tier1_qwen_coder_gpu`).
#[inline]
pub fn is_synthetic_placeholder_arm(model_id: &str) -> bool {
    matches!(
        model_id,
        "tier0_onnx_cpu" | "tier05_llama_cpu" | "tier1_qwen_coder_gpu"
    )
}

/// Estimates capability quality in `[0.0, 1.0]` for checking whether an arm can "dar conta do recado".
fn estimate_arm_capability_quality(
    model: &ModelRecord,
    task: &TaskContext,
    prior_mean: f64,
    rung: CostLadderRung,
) -> f64 {
    let tags = model.specialty_tags.to_ascii_lowercase();
    let lower_id = model.model_id.to_ascii_lowercase();

    // Normalized arena baseline: 1000 -> ~0.55, 1200 -> ~0.70, 1400 -> ~0.85, 1500+ -> ~0.92
    let arena_norm = ((model.score_lmarena as f64 - 800.0) / 800.0).clamp(0.20, 0.95);
    let mut cap = 0.55 * arena_norm + 0.45 * prior_mean;

    let has_code_tag =
        tags.contains("code") || tags.contains("rust_ast") || tags.contains("generation");
    let has_tool_tag = tags.contains("mcp_tools")
        || tags.contains("json_schema")
        || tags.contains("agentic")
        || tags.contains("subscription_cli");

    // Bonus for explicit task specialty alignment
    if task.requires_code_generation && has_code_tag {
        cap += 0.08;
    }
    if task.requires_tools && has_tool_tag {
        cap += 0.08;
    }
    if task.requires_code_generation && task.requires_tools && has_code_tag && has_tool_tag {
        cap += 0.08;
    }
    if rung == CostLadderRung::Rung2SubscriptionCli || rung == CostLadderRung::Rung5CloudFrontier {
        cap = cap.max(0.84);
    }

    // Hard capability caps for unfit arms so weak/non-coding/vision models don't falsely win coding/tool tasks
    if (task.requires_tools || task.requires_code_generation)
        && (lower_id.contains("smollm2-135m") || lower_id.contains("smollm2-360m"))
    {
        cap = cap.min(0.45);
    }
    if task.requires_code_generation
        && !has_code_tag
        && rung != CostLadderRung::Rung2SubscriptionCli
        && rung != CostLadderRung::Rung5CloudFrontier
    {
        cap = cap.min(0.64);
    }
    if task.requires_tools && !has_tool_tag && !has_code_tag {
        cap = cap.min(0.52);
    }
    if tags.contains("vision_vlm") && !task.category.to_ascii_lowercase().contains("vision") {
        cap = cap.min(0.35);
    }
    if model.model_id == "tier0_onnx_cpu"
        && (task.requires_tools || task.requires_code_generation)
    {
        cap = cap.min(0.42);
    }

    cap.clamp(0.0, 1.0)
}

/// Asynchronous outcome event sent via MPSC channel to worker flusher.
#[derive(Debug, Clone, PartialEq)]
pub struct OutcomeEvent {
    pub task_id: String,
    pub outcome: TaskOutcome,
}

enum OutcomeMsg {
    Event(OutcomeEvent),
    Flush(tokio::sync::oneshot::Sender<()>),
}

/// Weighting configuration for the multi-objective Pareto utility scalarization:
///
/// $$U(k \mid x_i) = w_q \cdot \hat{Q}_{k,c} - w_c \cdot C_k(x_i) - w_l \cdot \hat{L}_k(x_i) - \Phi$$
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParetoWeights {
    /// Quality weight ($w_q$). Default: 1.0
    pub w_quality: f64,
    /// Direct cost weight ($w_c$). Default: 10.0
    pub w_cost: f64,
    /// Latency weight per ms ($w_l$). Default: 0.001 (1 sec penalty = 1.0)
    pub w_latency: f64,
}

impl Default for ParetoWeights {
    fn default() -> Self {
        Self {
            w_quality: 1.0,
            w_cost: 10.0,
            w_latency: 0.001,
        }
    }
}

/// Final decision produced by the ParetoBandit decision engine.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RoutingDecision {
    /// Selected model identifier.
    pub model_id: String,
    /// Execution tier (e.g. "tier1", "tier0", "tier3").
    pub tier_name: String,
    /// Host provider classification ("LOCAL" or "CLOUD").
    pub provider_type: String,
    /// Scalarized utility score $U(k \mid x_i)$.
    pub expected_utility: f64,
    /// Thompson-sampled quality estimate $\hat{Q}_{k,c} \in [0.0, 1.0]$.
    pub sampled_quality: f64,
    /// Projected FinOps cost in USD ($C_k$).
    pub projected_cost_usd: f64,
    /// Projected latency in milliseconds ($\hat{L}_k$).
    pub projected_latency_ms: f64,
    /// Evaluated thermodynamic barrier penalty $\Phi$.
    pub thermodynamic_barrier_phi: f32,
    /// Audit rationale explaining why this model was chosen.
    pub rationale: String,
    /// Dynamic reasoning and thinking budget recommendation based on Tier 0.5 entropy and FinOps calibration.
    pub reasoning_recommendation: Option<DynamicReasoningRecommendation>,
    /// Selected rung along the 5-rung FinOps Cost Ladder.
    pub cost_ladder_rung: CostLadderRung,
    /// Whether dispatching this arm requires explicit human approval (`ASK_FIRST`, Rung 5).
    pub requires_human_approval: bool,
    /// Dispatch target mechanism (`"local_openai" | "agentic_cli" | "cloud_api"`).
    pub dispatch_target: String,
    /// Whether all prompt data stays strictly on local silicon (`Rung1LocalSilicon`).
    pub privacy_safe: bool,
    /// Whether callers MUST pass text through the reversible pseudonymization customs
    /// before dispatching to a non-local model (`PrivacyPolicyLevel::Pseudonymized`).
    #[serde(default)]
    pub requires_pseudonymization: bool,
    /// Effective minimum capability quality floor enforced during selection.
    pub quality_floor_applied: f64,
}

/// Unpacks lock-free GPU telemetry from an atomic u64 state:
/// - Bits 0..19: Allocated VRAM (MB)
/// - Bits 20..29: GPU Temperature * 2.0 (0.5°C precision)
/// - Bits 30..31: Operational Zone (0 = Nominal, 1 = Preventive, 2 = Critical)
#[inline]
pub fn unpack_gpu_telemetry(packed: u64) -> (u32, f32, OperationalZone) {
    let vram_allocated_mb = (packed & 0xFFFFF) as u32;
    let temp_raw = ((packed >> 20) & 0x3FF) as f32;
    let gpu_temp_c = temp_raw / 2.0;
    let zone_val = (packed >> 30) & 0x3;
    let zone = match zone_val {
        0 => OperationalZone::Nominal,
        1 => OperationalZone::Preventive,
        _ => OperationalZone::Critical,
    };
    (vram_allocated_mb, gpu_temp_c, zone)
}

/// Packs telemetry into an atomic u64 for testing and synthetic state generation.
#[inline]
pub fn pack_gpu_telemetry(vram_mb: u32, gpu_temp_c: f32, zone: OperationalZone) -> u64 {
    let vram_part = (vram_mb as u64) & 0xFFFFF;
    let temp_part = (((gpu_temp_c * 2.0).clamp(0.0, 1023.0)) as u64) & 0x3FF;
    let zone_part = match zone {
        OperationalZone::Nominal => 0u64,
        OperationalZone::Preventive => 1u64,
        OperationalZone::Critical => 2u64,
    };
    vram_part | (temp_part << 20) | (zone_part << 30)
}

#[inline]
pub(crate) fn sanitize_beta_params(alpha: f64, beta: f64) -> (f64, f64) {
    if !alpha.is_finite() || alpha <= 0.0 || !beta.is_finite() || beta <= 0.0 {
        return (1.0, 1.0);
    }
    (alpha.clamp(0.5, 1_000_000.0), beta.clamp(0.5, 1_000_000.0))
}

/// Main Contextual ParetoBandit Router governing zero-context subagent and auxiliary requests.
#[derive(Clone)]
pub struct ParetoBanditRouter {
    pool: Pool<Sqlite>,
    gpu_telemetry_atomic: Arc<AtomicU64>,
    weights: ParetoWeights,
    outcome_tx: tokio::sync::mpsc::Sender<OutcomeMsg>,
    cooldown_manager: Arc<CooldownManager>,
}

impl ParetoBanditRouter {
    /// Creates a new ParetoBanditRouter with explicit components and spawns the background worker.
    pub fn new(
        pool: Pool<Sqlite>,
        gpu_telemetry_atomic: Arc<AtomicU64>,
        weights: ParetoWeights,
    ) -> Self {
        let (outcome_tx, mut outcome_rx) = tokio::sync::mpsc::channel::<OutcomeMsg>(256);
        let pool_worker = pool.clone();
        let cooldown_manager = Arc::new(CooldownManager::new());
        let cooldown_worker = Arc::clone(&cooldown_manager);

        tokio::spawn(async move {
            while let Some(msg) = outcome_rx.recv().await {
                match msg {
                    OutcomeMsg::Event(event) => {
                        let now_sec = current_timestamp_sec();

                        // If transient provider rate limit, apply dynamic quarantine without damaging Bayesian prior (beta)
                        if event.outcome.is_rate_limit {
                            let cd = event.outcome.retry_after_secs.unwrap_or(60);
                            cooldown_worker.record_incident(
                                &event.outcome.tier_name,
                                IncidentKind::RateLimited429,
                                Some(cd),
                            );
                            info!(
                                target: "souls_model_router::bandit",
                                "Arm '{}' dynamically quarantined for {}s due to rate limit; Bayesian priors preserved.",
                                event.outcome.tier_name,
                                cd
                            );
                            continue;
                        }

                        let reward = event.outcome.fractional_reward();
                        if event.outcome.success {
                            cooldown_worker.record_success(&event.outcome.tier_name);
                        }
                        if let Err(err) = update_bayesian_prior(
                            &pool_worker,
                            &event.outcome.tier_name,
                            &event.outcome.task_category,
                            reward,
                            now_sec,
                        )
                        .await
                        {
                            warn!("Asynchronous prior update failed: {}", err);
                        }
                        if let Err(err) = update_model_telemetry(
                            &pool_worker,
                            &event.outcome.tier_name,
                            event.outcome.latency_ms,
                            event.outcome.success,
                        )
                        .await
                        {
                            warn!("Asynchronous model telemetry update failed: {}", err);
                        }
                    }
                    OutcomeMsg::Flush(ack) => {
                        let _ = ack.send(());
                    }
                }
            }
        });

        Self {
            pool,
            gpu_telemetry_atomic,
            weights,
            outcome_tx,
            cooldown_manager,
        }
    }

    /// Initializes a router directly from a SoulsMemoryStore and atomic hardware watchdog handle.
    pub async fn from_memory_store(
        memory_store: &SoulsMemoryStore,
        gpu_telemetry_atomic: Arc<AtomicU64>,
    ) -> Result<Self, RouterError> {
        let pool = memory_store.pool();
        ensure_router_tables(&pool).await?;

        Ok(Self::new(
            (*pool).clone(),
            gpu_telemetry_atomic,
            ParetoWeights::default(),
        ))
    }

    /// Creates a test instance with synthetic in-memory SQLite and initial GPU telemetry.
    pub async fn new_for_testing(
        pool: Pool<Sqlite>,
        initial_temp_c: f32,
        initial_vram_allocated_mb: u32,
    ) -> Result<Self, RouterError> {
        ensure_router_tables(&pool).await?;

        let free = RTX_2060M_VRAM_TOTAL_MB.saturating_sub(initial_vram_allocated_mb);
        let zone = if free <= VRAM_FREE_CRITICAL_MB || initial_temp_c >= THERMAL_CRITICAL_C {
            OperationalZone::Critical
        } else if free <= VRAM_FREE_NOMINAL_MIN_MB || initial_temp_c >= THERMAL_NOMINAL_MAX_C {
            OperationalZone::Preventive
        } else {
            OperationalZone::Nominal
        };

        let packed = pack_gpu_telemetry(initial_vram_allocated_mb, initial_temp_c, zone);
        let atomic = Arc::new(AtomicU64::new(packed));

        Ok(Self::new(pool, atomic, ParetoWeights::default()))
    }

    /// Access the underlying connection pool.
    pub fn pool(&self) -> &Pool<Sqlite> {
        &self.pool
    }

    /// Access the lock-free shared atomic telemetry handle.
    pub fn gpu_telemetry_atomic(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.gpu_telemetry_atomic)
    }

    /// Mutates the shared atomic telemetry directly (ideal for test simulations).
    pub fn set_gpu_telemetry(&self, temp_c: f32, vram_allocated_mb: u32, zone: OperationalZone) {
        let packed = pack_gpu_telemetry(vram_allocated_mb, temp_c, zone);
        self.gpu_telemetry_atomic.store(packed, Ordering::Release);
    }

    /// Access the thread-safe CooldownManager handle.
    pub fn cooldown_manager(&self) -> Arc<CooldownManager> {
        Arc::clone(&self.cooldown_manager)
    }

    /// Records a provider incident (HTTP 429, 500, timeout) quarantining the model arm.
    pub fn record_incident(
        &self,
        model_id: &str,
        kind: IncidentKind,
        custom_cooldown_secs: Option<u64>,
    ) {
        self.cooldown_manager
            .record_incident(model_id, kind, custom_cooldown_secs);
    }

    /// Records a provider incident by inspecting HTTP response headers to compute dynamic quarantine.
    pub fn record_incident_with_headers<I, K, V>(
        &self,
        model_id: &str,
        kind: IncidentKind,
        headers: I,
    ) -> u64
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        self.cooldown_manager.record_incident_with_headers(
            model_id,
            kind,
            headers,
            current_timestamp_sec(),
        )
    }

    /// Explicitly clears quarantine state for a recovered model arm.
    pub fn record_success(&self, model_id: &str) {
        self.cooldown_manager.record_success(model_id);
    }

    /// Re-evaluates and routes a task context to the optimal model arm.
    pub async fn route_task(&self, task: &TaskContext) -> Result<RoutingDecision, RouterError> {
        // 1. Lock-free O(1) telemetry acquisition
        let packed = self.gpu_telemetry_atomic.load(Ordering::Acquire);
        let (vram_allocated_mb, gpu_temp_c, zone) = unpack_gpu_telemetry(packed);
        let vram_free_mb = RTX_2060M_VRAM_TOTAL_MB.saturating_sub(vram_allocated_mb);

        // 2. Fetch all active candidate models from SQLite
        let active_models = fetch_active_models(&self.pool).await?;
        if active_models.is_empty() {
            return Err(RouterError::NoActiveCandidates(
                "model_registry contains zero active models".to_string(),
            ));
        }

        let has_real_local_gguf = active_models.iter().any(|m| {
            m.is_local()
                && !is_synthetic_placeholder_arm(&m.model_id)
                && !m.model_id.starts_with("cli/")
        });
        let privacy_level = task.privacy_policy_level();
        let quality_floor = task.effective_min_quality_floor();

        struct EvaluatedCandidate {
            rung: CostLadderRung,
            capability_quality: f64,
            utility: f64,
            decision: RoutingDecision,
        }

        let mut evaluated: Vec<EvaluatedCandidate> = Vec::new();
        let mut rng = rand::thread_rng();
        let mut excluded_by_context: usize = 0;
        let mut excluded_by_thermal: usize = 0;
        let mut max_active_context_window: u32 = 0;

        // 1.5 Compute dynamic reasoning effort recommendation
        let entropy = task.entropy_score.unwrap_or(0.5);
        let is_retry = task.is_retry.unwrap_or(false);
        let reasoning_rec = calculate_reasoning_effort(entropy, &task.category, is_retry);

        let total_tokens = task.total_projected_tokens();

        for model in active_models {
            // Suppress synthetic placeholder arms whenever real local GGUF arms exist (prevents FEEDBACK-004 oscillation)
            if has_real_local_gguf
                && is_synthetic_placeholder_arm(&model.model_id)
                && !task.category.eq_ignore_ascii_case("intent_probe")
            {
                continue;
            }

            let rung = classify_cost_ladder_rung(
                &model.model_id,
                &model.provider_type,
                &model.specialty_tags,
                model.cost_input_per_m,
                model.cost_output_per_m,
            );

            // Strict local privacy gate: block Rungs 2..=5 completely
            // Privacy gate across Standard / Pseudonymized (blocks :free) / LocalOnly (blocks all cloud)
            if !rung.is_allowed_under_privacy(privacy_level) {
                continue;
            }

            // Check authentication credentials for cloud models
            if !model.is_auth_available() {
                debug!(
                    model_id = %model.model_id,
                    "Model excluded: no active authentication credentials found in environment"
                );
                continue;
            }

            let effective_ctx = if model.is_gpu_accelerated() {
                model.max_context_window.min(LOCAL_ACCELERATED_MAX_CONTEXT_TOKENS)
            } else {
                model.max_context_window
            };
            max_active_context_window = max_active_context_window.max(effective_ctx);

            // Check max context window of model
            if task.is_context_exceeded(model.max_context_window) {
                excluded_by_context += 1;
                debug!(
                    model_id = %model.model_id,
                    max_ctx = model.max_context_window,
                    tokens = total_tokens,
                    "Model excluded: task exceeds model context window"
                );
                continue;
            }

            // 3. Compute thermodynamic barrier \Phi(T_GPU, V_free, k)
            let barrier_phi: f32 = if model.is_gpu_accelerated() {
                // Rule 1: Preemption due to context overflow on RTX 2060m (> 16k tokens)
                if total_tokens > LOCAL_ACCELERATED_MAX_CONTEXT_TOKENS {
                    excluded_by_context += 1;
                    warn!(
                        total_tokens,
                        limit = LOCAL_ACCELERATED_MAX_CONTEXT_TOKENS,
                        "Local GPU Tier banned due to context token overflow (>16k tokens)"
                    );
                    f32::INFINITY
                // Rule 2: Critical thermal or VRAM exhaustion
                } else if zone == OperationalZone::Critical
                    || vram_free_mb <= VRAM_FREE_CRITICAL_MB
                    || gpu_temp_c >= THERMAL_CRITICAL_C
                {
                    excluded_by_thermal += 1;
                    warn!(
                        gpu_temp_c,
                        vram_free_mb,
                        "Local GPU Tier banned: RTX 2060m in Critical Zone"
                    );
                    f32::INFINITY
                // Rule 3: Preventive barrier penalty
                } else if zone == OperationalZone::Preventive
                    || vram_free_mb <= VRAM_FREE_NOMINAL_MIN_MB
                    || gpu_temp_c >= THERMAL_NOMINAL_MAX_C
                {
                    let vram_penalty = (1_400.0 - vram_free_mb as f32).max(0.0) / 600.0;
                    let temp_penalty = (gpu_temp_c - 75.0).max(0.0) / 7.0;
                    BARRIER_LAMBDA * vram_penalty + BARRIER_MU * temp_penalty
                } else {
                    0.0
                }
            } else {
                // Tier 0 (CPU ONNX), Tier 0.5 (CPU Probing), CLI, or Cloud models
                0.0
            };

            if barrier_phi.is_infinite() {
                continue;
            }

            // 4. Thompson Sampling from Beta(\alpha, \beta) anchored by Empirical-Bayes CapQ prior in cold-start
            let prior = fetch_prior(&self.pool, &model.model_id, &task.category).await?;
            let (safe_alpha, safe_beta) = sanitize_beta_params(prior.alpha, prior.beta);
            let prior_mean = (safe_alpha / (safe_alpha + safe_beta)).clamp(0.0, 1.0);
            let capability_quality =
                estimate_arm_capability_quality(&model, task, prior_mean, rung);
            let safe_cap_q = if capability_quality.is_finite() {
                capability_quality.clamp(0.0, 1.0)
            } else {
                prior_mean
            };
            let observed_trials = (safe_alpha + safe_beta - 2.0).max(0.0);
            let cold_anchor_strength = (10.0 - observed_trials).clamp(0.0, 10.0);
            let (eff_alpha, eff_beta) = sanitize_beta_params(
                safe_alpha + cold_anchor_strength * safe_cap_q,
                safe_beta + cold_anchor_strength * (1.0 - safe_cap_q),
            );
            let sampled_quality = match Beta::new(eff_alpha, eff_beta) {
                Ok(dist) => {
                    let s = dist.sample(&mut rng);
                    if s.is_finite() {
                        s.clamp(0.0, 1.0)
                    } else {
                        prior_mean
                    }
                }
                Err(e) => {
                    warn!("Invalid Beta parameters ({}, {}): {}", eff_alpha, eff_beta, e);
                    prior_mean
                }
            };

            // 5. Projected cost calculation C_k(x_i) taking caching into account
            let cached_in = task.estimated_cached_input_tokens.unwrap_or(0);
            let projected_cost_usd = model.calculate_projected_cost(
                task.estimated_input_tokens,
                cached_in,
                task.estimated_output_tokens,
            );

            if let Some(budget_cap) = task.max_budget_usd {
                if projected_cost_usd > budget_cap {
                    debug!(
                        model_id = %model.model_id,
                        projected_cost = projected_cost_usd,
                        budget_cap,
                        "Model excluded: projected cost exceeds task budget cap"
                    );
                    continue;
                }
            }

            // 6. Projected latency calculation \hat{L}_k(x_i) with provider scaling factor
            let provider = model.cloud_provider();
            let latency_factor = provider.latency_scaling_factor();
            let projected_latency_ms = (model.ema_latency_ms as f64)
                * (total_tokens as f64 / 1000.0).max(0.2)
                * latency_factor;

            // 6.5 Circuit breaker quarantine check
            let (in_cooldown, _remaining_cd) = self.cooldown_manager.is_quarantined(&model.model_id);
            let cooldown_penalty = if in_cooldown { 10_000.0 } else { 0.0 };

            // 7. Scalarized utility calculation U(k | x_i) with bounded latency term
            let bounded_latency_ms = projected_latency_ms.min(800.0);
            let raw_utility = (self.weights.w_quality * sampled_quality)
                + (0.30 * safe_cap_q)
                - (self.weights.w_cost * projected_cost_usd)
                - (self.weights.w_latency * bounded_latency_ms)
                - (barrier_phi as f64)
                - cooldown_penalty;
            let utility = if raw_utility.is_finite() {
                raw_utility
            } else {
                -1_000_000.0
            };

            let requires_human_approval = rung == CostLadderRung::Rung5CloudFrontier;
            let rationale = format!(
                "Arm {} [{}]: CapQ={:.3} (floor={:.2}), Q_hat={:.3}, Cost=${:.5}, Lat={:.1}ms, Phi={:.2}, CD_pen={:.1} => U={:.3}",
                model.model_id,
                rung.label(),
                capability_quality,
                quality_floor,
                sampled_quality,
                projected_cost_usd,
                projected_latency_ms,
                barrier_phi,
                cooldown_penalty,
                utility
            );

            evaluated.push(EvaluatedCandidate {
                rung,
                capability_quality,
                utility,
                decision: RoutingDecision {
                    model_id: model.model_id.clone(),
                    tier_name: model.model_id.clone(),
                    provider_type: model.provider_type.clone(),
                    expected_utility: utility,
                    sampled_quality,
                    projected_cost_usd,
                    projected_latency_ms,
                    thermodynamic_barrier_phi: barrier_phi,
                    rationale,
                    reasoning_recommendation: Some(reasoning_rec.clone()),
                    cost_ladder_rung: rung,
                    requires_human_approval,
                    dispatch_target: rung.dispatch_target().to_string(),
                    privacy_safe: rung.is_strict_local_safe(),
                    requires_pseudonymization: privacy_level
                        == souls_protocol::PrivacyPolicyLevel::Pseudonymized
                        && rung != CostLadderRung::Rung1LocalSilicon,
                    quality_floor_applied: quality_floor,
                },
            });
        }

        // 8. Select lowest CostLadderRung containing at least one healthy arm meeting the quality floor;
        //    if no arm meets the floor (e.g., degraded priors), pick highest-utility eligible arm overall.
        let winning_rung = [
            CostLadderRung::Rung1LocalSilicon,
            CostLadderRung::Rung2SubscriptionCli,
            CostLadderRung::Rung3CloudFree,
            CostLadderRung::Rung4CloudCheapFast,
            CostLadderRung::Rung5CloudFrontier,
        ]
        .into_iter()
        .find(|&r| {
            evaluated.iter().any(|c| {
                c.rung == r && c.capability_quality >= quality_floor && c.utility > -5_000.0
            })
        });

        let best_decision = if let Some(target_rung) = winning_rung {
            evaluated
                .into_iter()
                .filter(|c| c.rung == target_rung && c.capability_quality >= quality_floor)
                .max_by(|a, b| a.utility.total_cmp(&b.utility))
                .map(|c| c.decision)
        } else {
            evaluated
                .into_iter()
                .max_by(|a, b| a.utility.total_cmp(&b.utility))
                .map(|c| c.decision)
        };

        match best_decision {
            Some(decision) if decision.expected_utility > f64::NEG_INFINITY => {
                info!(
                    task_id = %task.task_id,
                    selected_model = %decision.model_id,
                    rung = %decision.cost_ladder_rung.label(),
                    utility = decision.expected_utility,
                    "Routing decision selected successfully"
                );
                Ok(decision)
            }
            _ if excluded_by_context > 0 && excluded_by_thermal == 0 => {
                Err(RouterError::ContextWindowExceeded(format!(
                    "estimated_tokens={total_tokens} excede o teto ativo de {max_active_context_window} tokens. Faça chunking/map-reduce abaixo de {max_active_context_window} tokens."
                )))
            }
            _ => Err(RouterError::NoActiveCandidates(
                "All model arms blocked by thermodynamic barrier, privacy gate, or context limits"
                    .to_string(),
            )),
        }
    }

    /// Evaluates all active models and builds a Pareto-optimal contingency fallback chain in <150ms.
    pub async fn resolve_fallback_chain(
        &self,
        task: &TaskContext,
        max_fallbacks: usize,
    ) -> Result<FallbackChain, RouterError> {
        let start = std::time::Instant::now();

        // 1. Lock-free O(1) telemetry acquisition
        let packed = self.gpu_telemetry_atomic.load(Ordering::Acquire);
        let (vram_allocated_mb, gpu_temp_c, zone) = unpack_gpu_telemetry(packed);
        let vram_free_mb = RTX_2060M_VRAM_TOTAL_MB.saturating_sub(vram_allocated_mb);

        // 2. Fetch all active candidate models from SQLite
        let active_models = fetch_active_models(&self.pool).await?;
        if active_models.is_empty() {
            return Err(RouterError::NoActiveCandidates(
                "model_registry contains zero active models".to_string(),
            ));
        }

        let has_real_local_gguf = active_models.iter().any(|m| {
            m.is_local()
                && !is_synthetic_placeholder_arm(&m.model_id)
                && !m.model_id.starts_with("cli/")
        });
        let privacy_level = task.privacy_policy_level();
        let quality_floor = task.effective_min_quality_floor();

        let total_tokens = task.total_projected_tokens();
        let cached_in = task.estimated_cached_input_tokens.unwrap_or(0);
        let mut candidates: Vec<FallbackCandidate> = Vec::new();

        for model in active_models {
            if has_real_local_gguf
                && is_synthetic_placeholder_arm(&model.model_id)
                && !task.category.eq_ignore_ascii_case("intent_probe")
            {
                continue;
            }

            let rung = classify_cost_ladder_rung(
                &model.model_id,
                &model.provider_type,
                &model.specialty_tags,
                model.cost_input_per_m,
                model.cost_output_per_m,
            );
            // Privacy gate across Standard / Pseudonymized (blocks :free) / LocalOnly (blocks all cloud)
            if !rung.is_allowed_under_privacy(privacy_level) {
                continue;
            }

            // Check authentication credentials for cloud models
            if !model.is_auth_available() {
                continue;
            }

            // Context window check
            if task.is_context_exceeded(model.max_context_window) {
                continue;
            }

            // FinOps cost check
            let projected_cost_usd = model.calculate_projected_cost(
                task.estimated_input_tokens,
                cached_in,
                task.estimated_output_tokens,
            );

            if let Some(budget_cap) = task.max_budget_usd {
                if projected_cost_usd > budget_cap {
                    continue;
                }
            }

            // Thermodynamic barrier for local models
            let barrier_phi: f32 = if model.is_gpu_accelerated() {
                if total_tokens > LOCAL_ACCELERATED_MAX_CONTEXT_TOKENS
                    || zone == OperationalZone::Critical
                    || vram_free_mb <= VRAM_FREE_CRITICAL_MB
                    || gpu_temp_c >= THERMAL_CRITICAL_C
                {
                    f32::INFINITY
                } else if zone == OperationalZone::Preventive
                    || vram_free_mb <= VRAM_FREE_NOMINAL_MIN_MB
                    || gpu_temp_c >= THERMAL_NOMINAL_MAX_C
                {
                    let vram_penalty = (1_400.0 - vram_free_mb as f32).max(0.0) / 600.0;
                    let temp_penalty = (gpu_temp_c - 75.0).max(0.0) / 7.0;
                    BARRIER_LAMBDA * vram_penalty + BARRIER_MU * temp_penalty
                } else {
                    0.0
                }
            } else {
                0.0
            };

            if barrier_phi.is_infinite() {
                continue;
            }

            // Expected quality E[Q] = alpha / (alpha + beta) for deterministic Pareto fallback ranking
            let prior = fetch_prior(&self.pool, &model.model_id, &task.category).await?;
            let (safe_alpha, safe_beta) = sanitize_beta_params(prior.alpha, prior.beta);
            let expected_quality = (safe_alpha / (safe_alpha + safe_beta)).clamp(0.0, 1.0);
            let capability_quality =
                estimate_arm_capability_quality(&model, task, expected_quality, rung);
            let floor_penalty = if capability_quality < quality_floor {
                5.0
            } else {
                0.0
            };

            let provider = model.cloud_provider();
            let latency_factor = provider.latency_scaling_factor();
            let projected_latency_ms = (model.ema_latency_ms as f64)
                * (total_tokens as f64 / 1000.0).max(0.2)
                * latency_factor;
            let bounded_latency_ms = projected_latency_ms.min(800.0);

            let (in_cooldown, remaining_cd) = self.cooldown_manager.is_quarantined(&model.model_id);
            let cooldown_penalty = if in_cooldown { 10_000.0 } else { 0.0 };

            let raw_utility = (self.weights.w_quality * expected_quality)
                + (0.15 * capability_quality)
                - (self.weights.w_cost * projected_cost_usd)
                - (self.weights.w_latency * bounded_latency_ms)
                - (barrier_phi as f64)
                - floor_penalty
                - cooldown_penalty;
            let utility = if raw_utility.is_finite() {
                raw_utility
            } else {
                -1_000_000.0
            };

            candidates.push(FallbackCandidate {
                model_id: model.model_id,
                provider,
                tier_name: rung.label().to_string(),
                utility_score: utility,
                projected_cost_usd,
                projected_latency_ms,
                in_cooldown,
                cooldown_remaining_secs: remaining_cd,
            });
        }

        if candidates.is_empty() {
            return Err(RouterError::NoActiveCandidates(
                "No viable model arms available for fallback chain".to_string(),
            ));
        }

        // Sort by health first (healthy models ahead of quarantined models), then by utility descending
        candidates.sort_by(|a, b| match (a.in_cooldown, b.in_cooldown) {
            (false, true) => std::cmp::Ordering::Less,
            (true, false) => std::cmp::Ordering::Greater,
            _ => b.utility_score.total_cmp(&a.utility_score),
        });

        let primary = candidates.remove(0);
        let fallbacks_count = candidates.len().min(max_fallbacks);
        let fallbacks = candidates.into_iter().take(fallbacks_count).collect();

        let resolution_ms = start.elapsed().as_secs_f64() * 1000.0;

        Ok(FallbackChain {
            task_id: task.task_id.clone(),
            primary,
            fallbacks,
            budget_ceiling_usd: task.max_budget_usd,
            resolution_ms,
        })
    }

    /// Asynchronously records task outcome feedback via non-blocking MPSC channel,
    /// completely decoupling caller threads from SQLite disk writes.
    pub async fn record_outcome(
        &self,
        task_id: &str,
        outcome: &TaskOutcome,
    ) -> Result<(), RouterError> {
        let event = OutcomeEvent {
            task_id: task_id.to_string(),
            outcome: outcome.clone(),
        };

        if let Err(tokio::sync::mpsc::error::TrySendError::Full(ev)) =
            self.outcome_tx.try_send(OutcomeMsg::Event(event))
        {
            self.outcome_tx.send(ev).await.map_err(|e| {
                RouterError::InvalidOutcome(format!("Outcome MPSC channel closed: {}", e))
            })?;
        }

        Ok(())
    }

    /// Flushes all pending asynchronous outcomes in the MPSC channel and awaits SQLite persistence.
    pub async fn flush_outcomes(&self) -> Result<(), RouterError> {
        let (ack_tx, ack_rx) = tokio::sync::oneshot::channel();
        self.outcome_tx
            .send(OutcomeMsg::Flush(ack_tx))
            .await
            .map_err(|e| {
                RouterError::InvalidOutcome(format!("Outcome MPSC channel closed: {}", e))
            })?;
        ack_rx
            .await
            .map_err(|e| RouterError::InvalidOutcome(format!("Outcome flush ACK dropped: {}", e)))?;
        Ok(())
    }

    /// Applies geometric decay factor (\gamma) on a stored Beta prior in SQLite:
    /// \alpha' = 1.0 + \gamma * (\alpha - 1.0)
    /// \beta' = 1.0 + \gamma * (\beta - 1.0)
    pub async fn decay_prior(
        &self,
        tier_name: &str,
        task_category: &str,
        gamma: f64,
    ) -> Result<crate::priors::BanditPrior, RouterError> {
        let now_sec = current_timestamp_sec();
        decay_bayesian_prior(&self.pool, tier_name, task_category, gamma, now_sec).await
    }

    /// Helper for computing the $E^3$ metric.
    pub fn calculate_e3_metric(structural_score: f64, direct_cost: f64, latency_sec: f64) -> f64 {
        calculate_e3_metric(structural_score, direct_cost, latency_sec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::priors::{upsert_model, ModelRecord};
    use souls_memory::sqlite::create_in_memory_sqlite_pool;

    #[tokio::test]
    async fn test_cold_start_empirical_bayes_favors_coding_tools_specialist() {
        let pool = create_in_memory_sqlite_pool().await.unwrap();
        let router = ParetoBanditRouter::new_for_testing(pool.clone(), 55.0, 2_000)
            .await
            .unwrap();

        let specialist = ModelRecord {
            model_id: "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s".to_string(),
            provider_type: "LOCAL".to_string(),
            vram_base_mb: 2_800,
            kv_cache_cost_per_k: 40,
            max_context_window: 32_768,
            specialty_tags: "code,mcp_tools,agentic,json_schema".to_string(),
            score_lmarena: 1250,
            cost_input_per_m: 0.0,
            cost_output_per_m: 0.0,
            is_active: true,
            ema_latency_ms: 420,
            success_rate_ema: 0.90,
        };

        let generalist = ModelRecord {
            model_id: "nvidia-nemotron-3-nano-4b-q4-k-m".to_string(),
            provider_type: "LOCAL".to_string(),
            vram_base_mb: 2_800,
            kv_cache_cost_per_k: 40,
            max_context_window: 32_768,
            specialty_tags: "general".to_string(),
            score_lmarena: 1200,
            cost_input_per_m: 0.0,
            cost_output_per_m: 0.0,
            is_active: true,
            ema_latency_ms: 420,
            success_rate_ema: 0.90,
        };

        upsert_model(&pool, &specialist).await.unwrap();
        upsert_model(&pool, &generalist).await.unwrap();

        let mut task = TaskContext::new("cold_start_coding", "sess_test", "coding", 1_500, 500);
        task.privacy_tier = Some("strict_local".to_string());
        task.requires_code_generation = true;
        task.requires_tools = true;

        let mut specialist_wins = 0usize;
        for _ in 0..30 {
            let d = router.route_task(&task).await.unwrap();
            if d.model_id == specialist.model_id {
                specialist_wins += 1;
            }
        }

        assert!(
            specialist_wins >= 24,
            "Expected specialist coding+tools arm to win >= 24/30 cold-start runs, got {specialist_wins}/30"
        );
    }

    #[tokio::test]
    async fn test_thompson_sampling_e3_and_priors_sanitize_non_finite_inputs() {
        for (a, b) in [
            (f64::NAN, 2.0),
            (2.0, f64::INFINITY),
            (f64::NEG_INFINITY, 1.0),
            (0.0, 1.0),
            (-5.0, 3.0),
        ] {
            let (sa, sb) = sanitize_beta_params(a, b);
            assert!(sa.is_finite() && sa >= 0.5);
            assert!(sb.is_finite() && sb >= 0.5);
            assert!(Beta::new(sa, sb).is_ok());
        }

        assert_eq!(crate::metrics::calculate_e3_metric(f64::NAN, 1.0, 1.0), 0.0);
        let finite_e3 = crate::metrics::calculate_e3_metric(1.0, f64::INFINITY, f64::NAN);
        assert!(finite_e3.is_finite() && finite_e3 > 0.0);

        let nan_outcome = crate::metrics::TaskOutcome {
            task_id: "t_nan".to_string(),
            tier_name: "tier1".to_string(),
            task_category: "code".to_string(),
            success: true,
            structural_score: f64::NAN,
            direct_cost_usd: 0.0,
            latency_ms: 10.0,
            tokens_input: 10,
            tokens_output: 10,
            is_rate_limit: false,
            retry_after_secs: None,
        };
        assert_eq!(nan_outcome.fractional_reward(), 0.0);

        let pool = create_in_memory_sqlite_pool().await.unwrap();
        ensure_router_tables(&pool).await.unwrap();
        let prior = update_bayesian_prior(&pool, "tier1_qwen", "code", f64::NAN, 1_700_000_000)
            .await
            .unwrap();
        assert!(prior.alpha.is_finite() && prior.beta.is_finite());
        assert_eq!(prior.cumulative_reward, 0.0);
    }

    #[tokio::test]
    async fn test_three_level_privacy_blocks_free_cloud_under_pseudonymized() {
        let pool = create_in_memory_sqlite_pool().await.unwrap();
        ensure_router_tables(&pool).await.unwrap();

        let free_cloud = ModelRecord {
            model_id: "openrouter:meta-llama/llama-3.3-70b-instruct:free".to_string(),
            provider_type: "CLOUD".to_string(),
            vram_base_mb: 0,
            kv_cache_cost_per_k: 0,
            max_context_window: 131_072,
            specialty_tags: "cloud,general,openrouter,free".to_string(),
            score_lmarena: 1310,
            cost_input_per_m: 0.0,
            cost_output_per_m: 0.0,
            is_active: true,
            ema_latency_ms: 800,
            success_rate_ema: 0.95,
        };
        let paid_cloud = ModelRecord {
            model_id: "openai/gpt-4o-mini".to_string(),
            provider_type: "CLOUD".to_string(),
            vram_base_mb: 0,
            kv_cache_cost_per_k: 0,
            max_context_window: 128_000,
            specialty_tags: "cloud,general".to_string(),
            score_lmarena: 1290,
            cost_input_per_m: 0.15,
            cost_output_per_m: 0.60,
            is_active: true,
            ema_latency_ms: 650,
            success_rate_ema: 0.98,
        };
        let local_arm = ModelRecord {
            model_id: "qwen2.5-0.5b-instruct-q4-k-m".to_string(),
            provider_type: "LOCAL".to_string(),
            vram_base_mb: 0,
            kv_cache_cost_per_k: 0,
            max_context_window: 32_768,
            specialty_tags: "cpu,general".to_string(),
            score_lmarena: 1080,
            cost_input_per_m: 0.0,
            cost_output_per_m: 0.0,
            is_active: true,
            ema_latency_ms: 500,
            success_rate_ema: 0.92,
        };

        upsert_model(&pool, &free_cloud).await.unwrap();
        upsert_model(&pool, &paid_cloud).await.unwrap();
        upsert_model(&pool, &local_arm).await.unwrap();

        let router = ParetoBanditRouter::new_for_testing(pool.clone(), 55.0, 2_000)
            .await
            .unwrap();

        let prev_openai = std::env::var("OPENAI_API_KEY").ok();
        let prev_openrouter = std::env::var("OPENROUTER_API_KEY").ok();
        std::env::set_var("OPENAI_API_KEY", "sk-test-pseudonymized-only");
        std::env::set_var("OPENROUTER_API_KEY", "sk-or-test-pseudonymized-only");

        let mut pseudo_task = TaskContext::new("pseudo_test", "sess_pseudo", "general", 1_000, 300);
        pseudo_task.privacy_tier = Some("pseudonymized".to_string());

        let chain = router.resolve_fallback_chain(&pseudo_task, 5).await.unwrap();
        assert!(
            chain.execution_order().all(|c| !c.model_id.contains(":free")),
            "Fallback chain under pseudonymized must never include :free models: {chain:?}"
        );

        let decision = router.route_task(&pseudo_task).await.unwrap();
        assert!(
            !decision.model_id.contains(":free"),
            "Primary decision under pseudonymized must never select :free model: {}",
            decision.model_id
        );
        if decision.cost_ladder_rung == CostLadderRung::Rung1LocalSilicon {
            assert!(!decision.requires_pseudonymization);
        } else {
            assert!(decision.requires_pseudonymization);
        }

        let mut local_task = TaskContext::new("local_test", "sess_local", "general", 1_000, 300);
        local_task.privacy_tier = Some("local_only".to_string());
        let local_decision = router.route_task(&local_task).await.unwrap();
        assert_eq!(local_decision.cost_ladder_rung, CostLadderRung::Rung1LocalSilicon);
        assert!(!local_decision.requires_pseudonymization);

        match prev_openai {
            Some(v) => std::env::set_var("OPENAI_API_KEY", v),
            None => std::env::remove_var("OPENAI_API_KEY"),
        }
        match prev_openrouter {
            Some(v) => std::env::set_var("OPENROUTER_API_KEY", v),
            None => std::env::remove_var("OPENROUTER_API_KEY"),
        }
    }
}
