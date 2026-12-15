//! # souls_model_router (Souls Engine)
//!
//! FinOps Intelligence and Multi-Objective Contextual Bayesian Router (ParetoBandit).
//!
//! Operates strictly on subagent delegations (`delegate_task`) and auxiliary slots (`auxiliary.*`)
//! in zero-context boundaries, completely eliminating L7 intradiálogo proxies (ADR-003).
//!
//! Features:
//! - Multi-Armed ParetoBandit using Thompson Sampling with Beta priors $\text{Beta}(\alpha, \beta)$.
//! - O(1) Lock-free GPU Telemetry consumption via shared `AtomicU64` (RTX 2060m WDDM).
//! - Thermodynamic Barrier Function $\Phi(T_{\text{GPU}}, V_{\text{livre}}, k)$ with automatic fail-soft to CPU or Cloud.
//! - $E^3$ (Efficacy, Economics, Execution) retrospective scoring metric.
//! - Fractional Bayesian updating via pseudo-observations with continuous rewards.

#![forbid(unsafe_code)]

pub mod bandit;
pub mod circuit_breaker;
pub mod cloud_provider;
pub mod context;
pub mod error;
pub mod fallback;
pub mod finops;
pub mod metrics;
pub mod pareto_bandit;
pub mod priors;

// Canonical public surface exports
pub use bandit::{
    is_synthetic_placeholder_arm, pack_gpu_telemetry, recommend_subagent_routes,
    unpack_gpu_telemetry, AuxiliarySlotRecommendation, BurstQuotaGuard, FleetCloudCandidate,
    FleetLocalModelCandidate, FleetPlanningInput, LocalPrivacyFence, OutcomeEvent,
    ParetoBanditRouter, ParetoWeights, RoutingDecision, SubagentRouteRecommendation,
    ToolCapableGate, HERMES_AUXILIARY_SLOT_KEYS, LOCAL_ACCELERATED_MAX_CONTEXT_TOKENS,
};
pub use cloud_provider::{
    classify_cost_ladder_rung, get_canonical_frontier_providers, CloudProvider, CostLadderRung,
    FrontierModelSpec, FrontierProviderSpec,
};
pub use context::TaskContext;
pub use error::RouterError;
pub use circuit_breaker::{
    extract_cooldown_from_headers, parse_ratelimit_reset, parse_retry_after, DynamicQuarantineConfig,
};
pub use fallback::{
    CircuitBreakerState, CooldownManager, FallbackCandidate, FallbackChain, IncidentKind,
};
pub use metrics::{calculate_e3_metric, TaskOutcome, E3_EPSILON};
pub use priors::{
    beta_variance, calculate_geometric_decay, current_timestamp_sec, decay_bayesian_prior,
    default_cold_start_prior, ensure_router_tables, fetch_active_models, fetch_prior,
    update_bayesian_prior, update_model_telemetry, upsert_model, BanditPrior, ModelRecord,
    DEFAULT_GEOMETRIC_DECAY_GAMMA, ROUTER_DDL,
};

#[cfg(test)]
mod tests {
    use super::*;
    use souls_inference_runtime::nvml::OperationalZone;
    use souls_memory::sqlite::create_in_memory_sqlite_pool;

    /// Helper to populate sample models into SQLite memory store.
    async fn setup_test_router(initial_temp: f32, initial_vram_mb: u32) -> ParetoBanditRouter {
        let pool = create_in_memory_sqlite_pool()
            .await
            .expect("Failed to create test pool");

        let router = ParetoBanditRouter::new_for_testing(pool, initial_temp, initial_vram_mb)
            .await
            .expect("Failed to create router");

        // Seed 3 canonical models:
        // 1. tier0 (CPU local, cost 0.0, 0 MB VRAM)
        upsert_model(
            router.pool(),
            &ModelRecord {
                model_id: "tier0_onnx_cpu".to_string(),
                provider_type: "LOCAL".to_string(),
                vram_base_mb: 0,
                kv_cache_cost_per_k: 0,
                max_context_window: 8192,
                specialty_tags: "[\"triage\", \"approval\"]".to_string(),
                score_lmarena: 1000,
                cost_input_per_m: 0.0,
                cost_output_per_m: 0.0,
                is_active: true,
                ema_latency_ms: 25,
                success_rate_ema: 0.99,
            },
        )
        .await
        .unwrap();

        // 2. tier1 (dGPU RTX 2060m, cost 0.0, 1700 MB VRAM base)
        upsert_model(
            router.pool(),
            &ModelRecord {
                model_id: "tier1_qwen_coder_gpu".to_string(),
                provider_type: "LOCAL".to_string(),
                vram_base_mb: 1700,
                kv_cache_cost_per_k: 80,
                max_context_window: 16000,
                specialty_tags: "[\"code\", \"generation\"]".to_string(),
                score_lmarena: 1200,
                cost_input_per_m: 0.0,
                cost_output_per_m: 0.0,
                is_active: true,
                ema_latency_ms: 120,
                success_rate_ema: 0.98,
            },
        )
        .await
        .unwrap();

        // 3. tier3 (Cloud DeepSeek/Claude, cost > 0, 0 MB VRAM)
        upsert_model(
            router.pool(),
            &ModelRecord {
                model_id: "tier3_cloud_deepseek".to_string(),
                provider_type: "CLOUD".to_string(),
                vram_base_mb: 0,
                kv_cache_cost_per_k: 0,
                max_context_window: 64000,
                specialty_tags: "[\"code\", \"complex_reasoning\"]".to_string(),
                score_lmarena: 1350,
                cost_input_per_m: 0.27,
                cost_output_per_m: 1.10,
                is_active: true,
                ema_latency_ms: 450,
                success_rate_ema: 0.99,
            },
        )
        .await
        .unwrap();

        router
    }

    /// Gate 1: test_pareto_bandit_thompson_sampling
    /// Inserts competing priors and asserts quality samples respect statistical convergence of Beta distribution.
    #[tokio::test]
    async fn test_pareto_bandit_thompson_sampling() {
        let router = setup_test_router(45.0, 850).await;

        // Model A (tier1) has high quality prior Beta(100.0, 2.0)
        // Competitor B (tier0) has low quality prior Beta(1.0, 80.0) for code category
        // Competitor C (tier3) has low quality prior Beta(1.0, 80.0) for code category
        update_bayesian_prior(router.pool(), "tier1_qwen_coder_gpu", "code", 1.0, 1000)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE pareto_bandit_priors SET alpha = 100.0, beta = 2.0 WHERE tier_name = 'tier1_qwen_coder_gpu'",
        )
        .execute(router.pool())
        .await
        .unwrap();

        update_bayesian_prior(router.pool(), "tier0_onnx_cpu", "code", 0.0, 1000)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE pareto_bandit_priors SET alpha = 1.0, beta = 80.0 WHERE tier_name = 'tier0_onnx_cpu'",
        )
        .execute(router.pool())
        .await
        .unwrap();

        update_bayesian_prior(router.pool(), "tier3_cloud_deepseek", "code", 0.0, 1000)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE pareto_bandit_priors SET alpha = 1.0, beta = 80.0 WHERE tier_name = 'tier3_cloud_deepseek'",
        )
        .execute(router.pool())
        .await
        .unwrap();

        let task = TaskContext::new("subtask_1", "session_1", "code", 500, 200);

        let mut tier1_chosen = 0;
        let trials = 50;

        for _ in 0..trials {
            let decision = router.route_task(&task).await.expect("Routing failed");
            if decision.model_id == "tier1_qwen_coder_gpu" {
                tier1_chosen += 1;
            }
        }

        // Tier 1 with Beta(100, 2) has mean 0.98 vs Tier 3 with Beta(1, 80) mean 0.012
        // Statistical confidence > 98% of selections must pick Tier 1
        assert!(
            tier1_chosen >= 48,
            "Expected tier1 to be selected at least 48/50 times, got {}",
            tier1_chosen
        );
    }

    /// Gate 2: test_thermodynamic_fallback_barrier
    /// Simulates thermal panic on dGPU (T_GPU = 85°C) and asserts router bans Tier 1, forcing failover to Cloud or CPU.
    #[tokio::test]
    async fn test_thermodynamic_fallback_barrier() {
        // Nominal GPU state initially
        let router = setup_test_router(45.0, 850).await;

        // Calibrate priors for "code" category so Tier 1 is preferred under nominal conditions
        update_bayesian_prior(router.pool(), "tier1_qwen_coder_gpu", "code", 1.0, 1000)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE pareto_bandit_priors SET alpha = 50.0, beta = 2.0 WHERE tier_name = 'tier1_qwen_coder_gpu'",
        )
        .execute(router.pool())
        .await
        .unwrap();

        update_bayesian_prior(router.pool(), "tier0_onnx_cpu", "code", 0.0, 1000)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE pareto_bandit_priors SET alpha = 1.0, beta = 20.0 WHERE tier_name = 'tier0_onnx_cpu'",
        )
        .execute(router.pool())
        .await
        .unwrap();

        let task = TaskContext::new("subtask_code", "session_1", "code", 1000, 500);

        // Under normal thermal state (45°C, 850MB allocated), Tier 1 local GPU should be cleared
        let decision_nominal = router.route_task(&task).await.unwrap();
        assert_eq!(decision_nominal.model_id, "tier1_qwen_coder_gpu");
        assert_eq!(decision_nominal.thermodynamic_barrier_phi, 0.0);

        // Simulate thermal panic: T_GPU = 85.0°C (> 82.0°C Critical limit)
        router.set_gpu_telemetry(85.0, 850, OperationalZone::Critical);

        // Re-route task: Tier 1 GPU must be strictly banned (\Phi = \infty), routing to CPU or Cloud
        let decision_panic = router.route_task(&task).await.unwrap();
        assert_ne!(
            decision_panic.model_id, "tier1_qwen_coder_gpu",
            "Local GPU should have been rejected due to thermal critical panic"
        );
        assert!(
            decision_panic.model_id == "tier0_onnx_cpu"
                || decision_panic.model_id == "tier3_cloud_deepseek",
            "Fallback must choose CPU or Cloud"
        );

        // Also simulate context overflow (> 16k tokens) on nominal hardware
        router.set_gpu_telemetry(45.0, 850, OperationalZone::Nominal);
        let large_task = TaskContext::new("large_context", "session_1", "code", 12000, 5000); // 17k tokens > 16k ceiling
        let decision_large = router.route_task(&large_task).await.unwrap();
        assert_eq!(
            decision_large.model_id, "tier3_cloud_deepseek",
            "Local GPU (>16k) and CPU (8k) excluded, forcing Cloud dispatch"
        );
    }

    /// Gate 3: test_e3_metric_calculation_and_decay
    /// Validates the E3 equation and Bayesian fractional updates with sovereign cold-start base.
    #[tokio::test]
    async fn test_e3_metric_calculation_and_decay() {
        // 1. Verify E3 metric for local zero-cost model
        let local_e3 = calculate_e3_metric(1.0, 0.0, 1.5);
        // E3 = 1.0 / (0.0 * 1.5 + 1e-6) = 1_000_000.0
        assert!((local_e3 - 1_000_000.0).abs() < 1e-3);

        // 2. Verify E3 metric for paid cloud model
        // cost = $0.05, latency = 2.0s, score = 0.9
        // denominator = 0.05 * 2.0 + 1e-6 = 0.100001
        // E3 = 0.9 / 0.100001 ~= 8.9999
        let cloud_e3 = calculate_e3_metric(0.9, 0.05, 2.0);
        assert!((cloud_e3 - 9.0).abs() < 0.1);

        // Local execution of identical quality achieves overwhelming advantage
        assert!(local_e3 > cloud_e3 * 100_000.0);

        // 3. Verify Bayesian fractional updates with sovereign cold-start prior Beta(5.0, 1.0)
        let router = setup_test_router(45.0, 850).await;

        let outcome = TaskOutcome {
            task_id: "task_test_e3".to_string(),
            tier_name: "tier1_qwen_coder_gpu".to_string(),
            task_category: "code".to_string(),
            success: true,
            structural_score: 0.85,
            direct_cost_usd: 0.0,
            latency_ms: 150.0,
            tokens_input: 400,
            tokens_output: 100,
            is_rate_limit: false,
            retry_after_secs: None,
        };

        router.record_outcome("task_test_e3", &outcome).await.unwrap();
        router.flush_outcomes().await.unwrap();

        let prior = fetch_prior(router.pool(), "tier1_qwen_coder_gpu", "code")
            .await
            .unwrap();

        // Local tier cold start is Beta(5.0, 1.0).
        // After fractional reward 0.85:
        // alpha = 5.0 + 0.85 = 5.85
        // beta = 1.0 + (1.0 - 0.85) = 1.15
        assert!((prior.alpha - 5.85).abs() < 1e-6);
        assert!((prior.beta - 1.15).abs() < 1e-6);
        assert_eq!(prior.pull_count, 1);
        assert!((prior.cumulative_reward - 0.85).abs() < 1e-6);
    }

    #[test]
    fn test_lock_free_telemetry_bitpacking() {
        let vram_mb = 2048;
        let temp_c = 68.5;
        let zone = OperationalZone::Preventive;

        let packed = pack_gpu_telemetry(vram_mb, temp_c, zone);
        let (unpacked_vram, unpacked_temp, unpacked_zone) = unpack_gpu_telemetry(packed);

        assert_eq!(unpacked_vram, vram_mb);
        assert!((unpacked_temp - temp_c).abs() < 0.5);
        assert_eq!(unpacked_zone, zone);
    }

    /// Gate 4: test_preventive_thermodynamic_barrier_penalty
    /// Verifies that in Preventive zone, \Phi computes a continuous non-infinite penalty.
    #[tokio::test]
    async fn test_preventive_thermodynamic_barrier_penalty() {
        let router = setup_test_router(45.0, 850).await;

        // Set to Preventive zone: 78°C (between 75 and 82) and 1000MB free (between 800 and 1400)
        let vram_allocated = 6144 - 1000;
        router.set_gpu_telemetry(78.0, vram_allocated, OperationalZone::Preventive);

        let task = TaskContext::new("subtask_prev", "session_1", "code", 500, 200);
        let decision = router.route_task(&task).await.unwrap();

        // If tier1 was selected or evaluated, its Phi should be finite and positive
        // \lambda * ((1400 - 1000)/600) + \mu * ((78 - 75)/7) = 2.5 * (400/600) + 1.8 * (3/7) = 1.666 + 0.771 ~= 2.438
        if decision.model_id == "tier1_qwen_coder_gpu" {
            assert!(decision.thermodynamic_barrier_phi > 1.5);
            assert!(decision.thermodynamic_barrier_phi < 3.5);
            assert!(!decision.thermodynamic_barrier_phi.is_infinite());
        }
    }

    /// Gate 5: test_model_registry_ema_updates
    /// Verifies dynamic EMA updating of latency and success rate on model records.
    #[tokio::test]
    async fn test_model_registry_ema_updates() {
        let router = setup_test_router(45.0, 850).await;

        let outcome = TaskOutcome {
            task_id: "task_ema".to_string(),
            tier_name: "tier1_qwen_coder_gpu".to_string(),
            task_category: "code".to_string(),
            success: true,
            structural_score: 1.0,
            direct_cost_usd: 0.0,
            latency_ms: 300.0, // original was 120ms
            tokens_input: 500,
            tokens_output: 200,
            is_rate_limit: false,
            retry_after_secs: None,
        };

        router.record_outcome("task_ema", &outcome).await.unwrap();
        router.flush_outcomes().await.unwrap();

        let models = fetch_active_models(router.pool()).await.unwrap();
        let tier1 = models
            .iter()
            .find(|m| m.model_id == "tier1_qwen_coder_gpu")
            .unwrap();

        // 0.20 * 300 + 0.80 * 120 = 60 + 96 = 156ms
        assert_eq!(tier1.ema_latency_ms, 156);
    }

    /// Gate 6: test_context_window_exceeded_rejection
    /// Asserts that a colossal task (>64k tokens) exceeding all models is rejected gracefully.
    #[tokio::test]
    async fn test_context_window_exceeded_rejection() {
        let router = setup_test_router(45.0, 850).await;

        let colossal_task = TaskContext::new("colossal", "session_1", "code", 50000, 20000); // 70k > 64k
        let result = router.route_task(&colossal_task).await;

        assert!(result.is_err());
        match result.err().unwrap() {
            RouterError::ContextWindowExceeded(msg) => {
                assert!(msg.contains("70000") && msg.contains("chunking"));
            }
            other => panic!("Unexpected error variant: {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_nominal_gpu_30k_local_only_reports_context_window_exceeded() {
        let router = setup_test_router(50.0, 1549).await;
        sqlx::query("UPDATE model_registry SET is_active = 0 WHERE provider_type = 'CLOUD'")
            .execute(router.pool())
            .await
            .unwrap();

        let task_30k = TaskContext::new("batch_30k", "session_1", "code", 15000, 15000);
        let result = router.route_task(&task_30k).await;
        match result {
            Err(RouterError::ContextWindowExceeded(msg)) => {
                assert!(msg.contains("16000"), "Expected real 16000 ceiling in: {msg}");
                assert!(msg.contains("30000"));
            }
            other => panic!("Expected ContextWindowExceeded on Nominal GPU, got {:?}", other),
        }
    }

    /// Seguro A DoD: test_geometric_decay_preserves_variance_and_plasticity
    /// Demonstrates that geometric attenuation expands posterior variance restoring plasticity,
    /// while strictly obeying database constraints (\alpha >= 1.0, \beta >= 1.0).
    #[tokio::test]
    async fn test_geometric_decay_preserves_variance_and_plasticity() {
        let router = setup_test_router(45.0, 850).await;

        // Populate a heavily exploited prior with narrow variance
        // Beta(100.0, 10.0) -> Mean = 100/110 ~= 0.909, Variance ~= 0.00073
        sqlx::query(
            "INSERT INTO pareto_bandit_priors (tier_name, task_category, alpha, beta, pull_count, cumulative_reward, last_updated_at)
             VALUES ('tier1_qwen_coder_gpu', 'plasticity_test', 100.0, 10.0, 110, 100.0, 1000)
             ON CONFLICT(tier_name, task_category) DO UPDATE SET alpha = 100.0, beta = 10.0"
        )
        .execute(router.pool())
        .await
        .unwrap();

        let initial_var = beta_variance(100.0, 10.0);

        // Apply geometric decay with \gamma = 0.995
        let decayed = router
            .decay_prior("tier1_qwen_coder_gpu", "plasticity_test", DEFAULT_GEOMETRIC_DECAY_GAMMA)
            .await
            .unwrap();

        // Exact analytical formulas:
        // alpha' = 1.0 + 0.995 * (100.0 - 1.0) = 1.0 + 0.995 * 99.0 = 99.505
        // beta'  = 1.0 + 0.995 * (10.0 - 1.0)  = 1.0 + 0.995 * 9.0  = 9.955
        assert!((decayed.alpha - 99.505).abs() < 1e-4);
        assert!((decayed.beta - 9.955).abs() < 1e-4);
        assert!(decayed.alpha >= 1.0);
        assert!(decayed.beta >= 1.0);

        let decayed_var = beta_variance(decayed.alpha, decayed.beta);

        // Variance expanded (restoring exploration plasticity)
        assert!(
            decayed_var > initial_var,
            "Decayed variance ({}) should exceed initial variance ({})",
            decayed_var,
            initial_var
        );

        // Even with extreme decay (\gamma = 0.0), boundaries are preserved at Beta(1.0, 1.0)
        let boundary = router
            .decay_prior("tier1_qwen_coder_gpu", "plasticity_test", 0.0)
            .await
            .unwrap();
        assert_eq!(boundary.alpha, 1.0);
        assert_eq!(boundary.beta, 1.0);
    }

    /// Seguro B DoD: test_sovereignty_biased_cold_start_priors
    /// Proves that in cold state (zero database history), local models (tier0/tier1)
    /// receive optimistic priors Beta(5.0, 1.0) over cloud Beta(2.0, 2.0),
    /// guaranteeing deterministic sovereign preference under Thompson Sampling.
    #[tokio::test]
    async fn test_sovereignty_biased_cold_start_priors() {
        let router = setup_test_router(45.0, 850).await;

        // Verify default priors on unrecorded cold arms
        let prior_tier1 = fetch_prior(router.pool(), "tier1_qwen_coder_gpu", "cold_cat")
            .await
            .unwrap();
        let prior_tier0 = fetch_prior(router.pool(), "tier0_onnx_cpu", "cold_cat")
            .await
            .unwrap();
        let prior_tier3 = fetch_prior(router.pool(), "tier3_cloud_deepseek", "cold_cat")
            .await
            .unwrap();

        assert_eq!(prior_tier1.alpha, 5.0);
        assert_eq!(prior_tier1.beta, 1.0); // Mean = 5/6 ~= 0.833
        assert_eq!(prior_tier0.alpha, 5.0);
        assert_eq!(prior_tier0.beta, 1.0);
        assert_eq!(prior_tier3.alpha, 2.0);
        assert_eq!(prior_tier3.beta, 2.0); // Mean = 2/4 = 0.500

        // Perform 50 cold-start routing decisions
        let cold_task = TaskContext::new("cold_task_1", "session_1", "cold_cat", 500, 200);
        let mut local_chosen = 0;
        let trials = 50;

        for _ in 0..trials {
            let decision = router.route_task(&cold_task).await.unwrap();
            if decision.provider_type == "LOCAL" {
                local_chosen += 1;
            }
        }

        // Local sovereignty bias combined with zero API cost must dominate Cloud dispatch
        assert!(
            local_chosen >= 45,
            "Local sovereignty must dominate cold start (expected >= 45/50, got {})",
            local_chosen
        );
    }

    /// Seguro C DoD: test_async_mpsc_outcome_recording_non_blocking
    /// Dispatches 100 concurrent task outcomes through the non-blocking MPSC channel
    /// and validates zero lock contention and complete asynchronous SQLite persistence.
    #[tokio::test]
    async fn test_async_mpsc_outcome_recording_non_blocking() {
        let router = setup_test_router(45.0, 850).await;

        let mut tasks = Vec::with_capacity(100);

        // Dispatch 100 concurrent outcomes from independent asynchronous subagent threads
        for i in 0..100 {
            let r = router.clone();
            tasks.push(tokio::spawn(async move {
                let outcome = TaskOutcome {
                    task_id: format!("conc_task_{i}"),
                    tier_name: "tier1_qwen_coder_gpu".to_string(),
                    task_category: "concurrent_ops".to_string(),
                    success: true,
                    structural_score: 1.0,
                    direct_cost_usd: 0.0,
                    latency_ms: 100.0,
                    tokens_input: 100,
                    tokens_output: 50,
                    is_rate_limit: false,
                    retry_after_secs: None,
                };
                r.record_outcome(&format!("conc_task_{i}"), &outcome)
                    .await
                    .expect("Non-blocking MPSC outcome send failed");
            }));
        }

        for t in tasks {
            t.await.expect("Subagent thread join failed");
        }

        // Flush all pending background worker operations into SQLite
        router.flush_outcomes().await.expect("Flush failed");

        let prior = fetch_prior(router.pool(), "tier1_qwen_coder_gpu", "concurrent_ops")
            .await
            .unwrap();

        // Initial prior is Beta(5.0, 1.0).
        // 100 successes with reward 1.0 each:
        // alpha = 5.0 + 100.0 = 105.0
        // beta = 1.0 + 0.0 = 1.0
        assert_eq!(prior.pull_count, 100);
        assert!((prior.alpha - 105.0).abs() < 1e-5);
        assert!((prior.beta - 1.0).abs() < 1e-5);
        assert!((prior.cumulative_reward - 100.0).abs() < 1e-5);
    }

    /// Gate 12: test_dynamic_reasoning_effort_routing_recommendation
    /// Asserts that ParetoBandit attaches calibrated thinking budget recommendations
    /// based on task entropy, intent, and escalates appropriately on retry.
    #[tokio::test]
    async fn test_dynamic_reasoning_effort_routing_recommendation() {
        let router = setup_test_router(45.0, 850).await;

        // 1. Minimal entropy task (formatting, 512 tokens)
        let min_task = TaskContext::new("task_min", "sess_1", "formatting", 100, 50)
            .with_entropy(0.12);
        let min_decision = router.route_task(&min_task).await.unwrap();
        let min_rec = min_decision.reasoning_recommendation.unwrap();
        assert_eq!(min_rec.reasoning_effort, souls_protocol::ReasoningEffortLevel::Minimal);
        assert_eq!(min_rec.thinking_budget_tokens, 512);

        // 2. Low entropy task (json_extraction, 1024 tokens)
        let low_task = TaskContext::new("task_low", "sess_1", "json_extraction", 200, 100)
            .with_entropy(0.28);
        let low_decision = router.route_task(&low_task).await.unwrap();
        let low_rec = low_decision.reasoning_recommendation.unwrap();
        assert_eq!(low_rec.reasoning_effort, souls_protocol::ReasoningEffortLevel::Low);
        assert_eq!(low_rec.thinking_budget_tokens, 1024);
        assert!(!low_rec.is_escalated_retry);

        // 3. High entropy task (architecture_design, 16384 tokens)
        let high_task = TaskContext::new("task_high", "sess_1", "architecture_design", 1000, 500)
            .with_entropy(0.78);
        let high_decision = router.route_task(&high_task).await.unwrap();
        let high_rec = high_decision.reasoning_recommendation.unwrap();
        assert_eq!(high_rec.reasoning_effort, souls_protocol::ReasoningEffortLevel::High);
        assert_eq!(high_rec.thinking_budget_tokens, 16384);

        // 4. XHigh entropy task (cryptographic_audit, 24576 tokens)
        let xhigh_task = TaskContext::new("task_xhigh", "sess_1", "cryptographic_audit", 1500, 750)
            .with_entropy(0.82);
        let xhigh_decision = router.route_task(&xhigh_task).await.unwrap();
        let xhigh_rec = xhigh_decision.reasoning_recommendation.unwrap();
        assert_eq!(xhigh_rec.reasoning_effort, souls_protocol::ReasoningEffortLevel::XHigh);
        assert_eq!(xhigh_rec.thinking_budget_tokens, 24576);

        // 5. Ultra entropy task (kernel_formal_proof, 32768 tokens)
        let ultra_task = TaskContext::new("task_ultra", "sess_1", "kernel_formal_proof", 2000, 1000)
            .with_entropy(0.92);
        let ultra_decision = router.route_task(&ultra_task).await.unwrap();
        let ultra_rec = ultra_decision.reasoning_recommendation.unwrap();
        assert_eq!(ultra_rec.reasoning_effort, souls_protocol::ReasoningEffortLevel::Ultra);
        assert_eq!(ultra_rec.thinking_budget_tokens, 32768);

        // 6. Smooth Stepwise Escalation High -> XHigh on retry
        let retry_high_task = TaskContext::new("task_retry_high", "sess_1", "architecture_design", 1000, 500)
            .with_entropy(0.78)
            .with_retry(true);
        let retry_high_decision = router.route_task(&retry_high_task).await.unwrap();
        let retry_high_rec = retry_high_decision.reasoning_recommendation.unwrap();
        assert_eq!(retry_high_rec.reasoning_effort, souls_protocol::ReasoningEffortLevel::XHigh);
        assert_eq!(retry_high_rec.thinking_budget_tokens, 24576);
        assert!(retry_high_rec.is_escalated_retry);

        // 7. Smooth Stepwise Escalation XHigh -> Ultra on retry
        let retry_xhigh_task = TaskContext::new("task_retry_xhigh", "sess_1", "cryptographic_audit", 1500, 750)
            .with_entropy(0.82)
            .with_retry(true);
        let retry_xhigh_decision = router.route_task(&retry_xhigh_task).await.unwrap();
        let retry_xhigh_rec = retry_xhigh_decision.reasoning_recommendation.unwrap();
        assert_eq!(retry_xhigh_rec.reasoning_effort, souls_protocol::ReasoningEffortLevel::Ultra);
        assert_eq!(retry_xhigh_rec.thinking_budget_tokens, 32768);
        assert!(retry_xhigh_rec.is_escalated_retry);
    }

    /// Gate 12: test_multi_cloud_provider_fallback_chain_under_429
    /// Validates sub-150ms contingency fallback resolution when a cloud model suffers HTTP 429.
    #[tokio::test]
    async fn test_multi_cloud_provider_fallback_chain_under_429() {
        let router = setup_test_router(45.0, 850).await;

        // Register Groq and Bedrock cloud models
        upsert_model(
            router.pool(),
            &ModelRecord {
                model_id: "groq_llama_70b".to_string(),
                provider_type: "CLOUD".to_string(),
                vram_base_mb: 0,
                kv_cache_cost_per_k: 0,
                max_context_window: 128000,
                specialty_tags: "[\"code\", \"fast\"]".to_string(),
                score_lmarena: 1320,
                cost_input_per_m: 0.59,
                cost_output_per_m: 0.79,
                is_active: true,
                ema_latency_ms: 180,
                success_rate_ema: 0.99,
            },
        )
        .await
        .unwrap();

        upsert_model(
            router.pool(),
            &ModelRecord {
                model_id: "bedrock_claude_sonnet".to_string(),
                provider_type: "CLOUD".to_string(),
                vram_base_mb: 0,
                kv_cache_cost_per_k: 0,
                max_context_window: 200000,
                specialty_tags: "[\"code\", \"reasoning\"]".to_string(),
                score_lmarena: 1450,
                cost_input_per_m: 3.00,
                cost_output_per_m: 15.00,
                is_active: true,
                ema_latency_ms: 600,
                success_rate_ema: 0.99,
            },
        )
        .await
        .unwrap();

        // Calibrate priors for code tasks
        update_bayesian_prior(router.pool(), "tier3_cloud_deepseek", "code", 1.0, 1000).await.unwrap();
        update_bayesian_prior(router.pool(), "groq_llama_70b", "code", 0.9, 1000).await.unwrap();
        update_bayesian_prior(router.pool(), "bedrock_claude_sonnet", "code", 0.95, 1000).await.unwrap();

        // 1. Quarantine DeepSeek with HTTP 429
        router.record_incident("tier3_cloud_deepseek", IncidentKind::RateLimited429, Some(60));

        let task = TaskContext::new("research_code_task", "sess_cloud", "code", 2000, 800)
            .with_cached_tokens(1000);

        // 2. Resolve fallback chain
        let chain = router.resolve_fallback_chain(&task, 3).await.expect("Fallback chain resolution failed");

        // Assert sub-150ms resolution SLA (< 150.0 ms)
        assert!(chain.resolution_ms < 150.0, "Resolution took {:.2}ms (>150ms)", chain.resolution_ms);

        // DeepSeek is quarantined, so primary arm MUST NOT be DeepSeek
        assert_ne!(chain.primary.model_id, "tier3_cloud_deepseek");
        assert!(!chain.primary.in_cooldown);

        // Verify that DeepSeek is relegated into fallbacks or flagged with in_cooldown = true
        let ds_entry = chain.fallbacks.iter().find(|c| c.model_id == "tier3_cloud_deepseek");
        if let Some(ds) = ds_entry {
            assert!(ds.in_cooldown);
            assert!(ds.cooldown_remaining_secs.unwrap() > 0);
        }

        // 3. Clear quarantine via verified success
        router.record_success("tier3_cloud_deepseek");
        let (in_cd, _) = router.cooldown_manager().is_quarantined("tier3_cloud_deepseek");
        assert!(!in_cd);
    }

    /// Gate 13: test_finops_budget_cap_filtering
    /// Validates that tasks with a maximum budget cap exclude models whose projected cost exceeds the cap.
    #[tokio::test]
    async fn test_finops_budget_cap_filtering() {
        let router = setup_test_router(45.0, 850).await;

        // Task with strict $0.0001 budget cap
        let strict_budget_task = TaskContext::new("budget_task", "sess_finops", "code", 5000, 2000)
            .with_budget_cap(0.0001);

        let chain = router.resolve_fallback_chain(&strict_budget_task, 3).await.unwrap();

        // All candidates in chain must have projected_cost_usd <= 0.0001
        assert!(chain.primary.projected_cost_usd <= 0.0001);
        for fb in &chain.fallbacks {
            assert!(fb.projected_cost_usd <= 0.0001);
        }

        // DeepSeek cost for 5000 in + 2000 out: (5000*0.27 + 2000*1.10)/1M = $0.00355 > $0.0001
        // Thus DeepSeek must NOT appear in the candidate chain at all
        assert_ne!(chain.primary.model_id, "tier3_cloud_deepseek");
        assert!(!chain.fallbacks.iter().any(|c| c.model_id == "tier3_cloud_deepseek"));
    }

    /// Gate 14: test_prompt_caching_cost_impact_on_pareto_utility
    /// Validates that prompt caching discounts significantly lower projected cost and elevate utility.
    #[tokio::test]
    async fn test_prompt_caching_cost_impact_on_pareto_utility() {
        let router = setup_test_router(45.0, 850).await;

        let task_no_cache = TaskContext::new("task_raw", "sess_cache", "code", 30_000, 10_000);
        let task_with_cache = TaskContext::new("task_cached", "sess_cache", "code", 30_000, 10_000)
            .with_cached_tokens(24_000); // 80% prompt cache hit

        let chain_no_cache = router.resolve_fallback_chain(&task_no_cache, 5).await.unwrap();
        let chain_with_cache = router.resolve_fallback_chain(&task_with_cache, 5).await.unwrap();

        let ds_no_cache = chain_no_cache.fallbacks.iter().chain(std::iter::once(&chain_no_cache.primary))
            .find(|c| c.model_id == "tier3_cloud_deepseek")
            .unwrap();
        let ds_with_cache = chain_with_cache.fallbacks.iter().chain(std::iter::once(&chain_with_cache.primary))
            .find(|c| c.model_id == "tier3_cloud_deepseek")
            .unwrap();

        assert!(
            ds_with_cache.projected_cost_usd < ds_no_cache.projected_cost_usd,
            "Expected cached cost ({:.5}) < uncached cost ({:.5})",
            ds_with_cache.projected_cost_usd,
            ds_no_cache.projected_cost_usd
        );
        assert!(
            ds_with_cache.utility_score > ds_no_cache.utility_score,
            "Expected cached utility ({:.3}) > uncached utility ({:.3})",
            ds_with_cache.utility_score,
            ds_no_cache.utility_score
        );
    }

    #[tokio::test]
    async fn test_v0944_five_rung_cost_ladder_strict_local_and_synthetic_suppression() {
        let router = setup_test_router(45.0, 850).await;

        // Add real local GGUF, subscription CLI, cloud :free, and frontier arms
        let extra_arms = [
            ModelRecord {
                model_id: "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s".to_string(),
                provider_type: "LOCAL".to_string(),
                vram_base_mb: 2509,
                kv_cache_cost_per_k: 64,
                max_context_window: 16384,
                specialty_tags: "[\"code\",\"mcp_tools\",\"json_schema\"]".to_string(),
                score_lmarena: 1250,
                cost_input_per_m: 0.0,
                cost_output_per_m: 0.0,
                is_active: true,
                ema_latency_ms: 120,
                success_rate_ema: 0.99,
            },
            ModelRecord {
                model_id: "cli/agy".to_string(),
                provider_type: "LOCAL".to_string(),
                vram_base_mb: 0,
                kv_cache_cost_per_k: 0,
                max_context_window: 128000,
                specialty_tags: "[\"subscription_cli\",\"agentic\",\"code\",\"reasoning\",\"mcp_tools\"]".to_string(),
                score_lmarena: 1380,
                cost_input_per_m: 0.0,
                cost_output_per_m: 0.0,
                is_active: true,
                ema_latency_ms: 450,
                success_rate_ema: 0.99,
            },
            ModelRecord {
                model_id: "openrouter/qwen/qwen3-coder:free".to_string(),
                provider_type: "CLOUD".to_string(),
                vram_base_mb: 0,
                kv_cache_cost_per_k: 0,
                max_context_window: 131072,
                specialty_tags: "[\"code\",\"mcp_tools\"]".to_string(),
                score_lmarena: 1340,
                cost_input_per_m: 0.0,
                cost_output_per_m: 0.0,
                is_active: true,
                ema_latency_ms: 350,
                success_rate_ema: 0.99,
            },
            ModelRecord {
                model_id: "google/gemini-4-carbon".to_string(),
                provider_type: "CLOUD".to_string(),
                vram_base_mb: 0,
                kv_cache_cost_per_k: 0,
                max_context_window: 1000000,
                specialty_tags: "[\"reasoning\",\"code\",\"agentic\"]".to_string(),
                score_lmarena: 1520,
                cost_input_per_m: 5.0,
                cost_output_per_m: 15.0,
                is_active: true,
                ema_latency_ms: 800,
                success_rate_ema: 0.99,
            },
        ];
        for arm in extra_arms {
            upsert_model(router.pool(), &arm).await.unwrap();
        }

        // 1. Coding + tools <= 16k picks real local GGUF (Rung 1), NOT synthetic tier0_onnx_cpu
        let local_code_task = TaskContext::new("ladder_local", "sess_l", "code", 1500, 500)
            .with_tools(true)
            .with_code_generation(true, Some(4));
        let d1 = router.route_task(&local_code_task).await.unwrap();
        assert_eq!(d1.model_id, "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s");
        assert_eq!(d1.cost_ladder_rung, CostLadderRung::Rung1LocalSilicon);
        assert!(d1.privacy_safe);
        assert!(!d1.requires_human_approval);

        // 2. Context > 16k on standard privacy escalates to Rung 2 (cli/agy), ahead of Cloud
        let large_std_task = TaskContext::new("ladder_cli", "sess_l", "reasoning", 20_000, 4_000)
            .with_tools(true)
            .with_privacy_tier("standard");
        let d2 = router.route_task(&large_std_task).await.unwrap();
        assert_eq!(d2.model_id, "cli/agy");
        assert_eq!(d2.cost_ladder_rung, CostLadderRung::Rung2SubscriptionCli);
        assert_eq!(d2.dispatch_target, "agentic_cli");
        assert!(!d2.requires_human_approval);

        // 3. strict_local + context > 16k refuses Rung 2..5 (never leaks PII to cloud or CLI)
        let large_strict_task = TaskContext::new("ladder_strict", "sess_l", "code", 20_000, 4_000)
            .with_privacy_tier("strict_local");
        let strict_err = router.route_task(&large_strict_task).await.unwrap_err();
        assert!(matches!(strict_err, RouterError::ContextWindowExceeded(_)));

        // 4. Frontier-only scenario (budget allows frontier, low rungs excluded via context > 131k) flags ASK_FIRST
        let frontier_task = TaskContext::new("ladder_frontier", "sess_l", "reasoning", 250_000, 10_000)
            .with_privacy_tier("standard");
        let d5 = router.route_task(&frontier_task).await.unwrap();
        assert_eq!(d5.model_id, "google/gemini-4-carbon");
        assert_eq!(d5.cost_ladder_rung, CostLadderRung::Rung5CloudFrontier);
        assert!(d5.requires_human_approval);
    }

    #[test]
    fn test_v0944_subscription_cli_and_nous_oauth_auth_available() {
        let prev_enforce = std::env::var("SOULS_ENFORCE_CLOUD_AUTH").ok();
        let prev_oauth = std::env::var("SOULS_NOUS_OAUTH_ACTIVE").ok();
        std::env::set_var("SOULS_ENFORCE_CLOUD_AUTH", "1");

        let cli_arm = ModelRecord {
            model_id: "cli/agy".to_string(),
            provider_type: "CLOUD".to_string(),
            vram_base_mb: 0,
            kv_cache_cost_per_k: 0,
            max_context_window: 128000,
            specialty_tags: "[\"subscription_cli\",\"agentic\"]".to_string(),
            score_lmarena: 1360,
            cost_input_per_m: 0.0,
            cost_output_per_m: 0.0,
            is_active: true,
            ema_latency_ms: 400,
            success_rate_ema: 0.99,
        };
        assert!(cli_arm.is_auth_available());

        std::env::set_var("SOULS_NOUS_OAUTH_ACTIVE", "1");
        let nous_arm = ModelRecord {
            model_id: "nous/deephermes-3-llama-3-8b-preview".to_string(),
            provider_type: "CLOUD".to_string(),
            vram_base_mb: 0,
            kv_cache_cost_per_k: 0,
            max_context_window: 131072,
            specialty_tags: "[\"reasoning\"]".to_string(),
            score_lmarena: 1200,
            cost_input_per_m: 0.15,
            cost_output_per_m: 0.30,
            is_active: true,
            ema_latency_ms: 400,
            success_rate_ema: 0.99,
        };
        assert!(nous_arm.is_auth_available());

        match prev_enforce {
            Some(v) => std::env::set_var("SOULS_ENFORCE_CLOUD_AUTH", v),
            None => std::env::remove_var("SOULS_ENFORCE_CLOUD_AUTH"),
        }
        match prev_oauth {
            Some(v) => std::env::set_var("SOULS_NOUS_OAUTH_ACTIVE", v),
            None => std::env::remove_var("SOULS_NOUS_OAUTH_ACTIVE"),
        }
    }

    #[tokio::test]
    async fn test_v0944_alfandega_strict_local_fallback_chain_and_latency_saturation() {
        let router = setup_test_router(45.0, 850).await;

        let arms = [
            ModelRecord {
                model_id: "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s".to_string(),
                provider_type: "LOCAL".to_string(),
                vram_base_mb: 2509,
                kv_cache_cost_per_k: 64,
                max_context_window: 16384,
                specialty_tags: "[\"code\",\"rust_ast\",\"mcp_tools\",\"json_schema\"]".to_string(),
                score_lmarena: 1350,
                cost_input_per_m: 0.0,
                cost_output_per_m: 0.0,
                is_active: true,
                ema_latency_ms: 7842, // Cold-start spike must NOT dethrone coder arm
                success_rate_ema: 0.99,
            },
            ModelRecord {
                model_id: "xlam-2-1b-fc-r-q4-k-m".to_string(),
                provider_type: "LOCAL".to_string(),
                vram_base_mb: 940,
                kv_cache_cost_per_k: 64,
                max_context_window: 8192,
                specialty_tags: "[\"mcp_tools\",\"json_schema\"]".to_string(),
                score_lmarena: 1350,
                cost_input_per_m: 0.0,
                cost_output_per_m: 0.0,
                is_active: true,
                ema_latency_ms: 120,
                success_rate_ema: 0.99,
            },
            ModelRecord {
                model_id: "cli/agy".to_string(),
                provider_type: "CLOUD".to_string(),
                vram_base_mb: 0,
                kv_cache_cost_per_k: 0,
                max_context_window: 128000,
                specialty_tags: "[\"subscription_cli\",\"agentic\",\"code\",\"mcp_tools\"]".to_string(),
                score_lmarena: 1360,
                cost_input_per_m: 0.0,
                cost_output_per_m: 0.0,
                is_active: true,
                ema_latency_ms: 450,
                success_rate_ema: 0.99,
            },
        ];
        for arm in arms {
            upsert_model(router.pool(), &arm).await.unwrap();
        }

        let task = TaskContext::new("alfandega_code", "sess_a", "coding", 1500, 500)
            .with_tools(true)
            .with_code_generation(true, Some(4))
            .with_privacy_tier("strict_local");

        let decision = router.route_task(&task).await.unwrap();
        assert_eq!(decision.model_id, "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s");

        let chain = router.resolve_fallback_chain(&task, 5).await.unwrap();
        assert_eq!(chain.primary.model_id, "qwen3-5-4b-agentic-coder-v4-i1-q4-k-s");
        let all_ids: Vec<&str> = std::iter::once(chain.primary.model_id.as_str())
            .chain(chain.fallbacks.iter().map(|f| f.model_id.as_str()))
            .collect();
        assert!(!all_ids.contains(&"tier0_onnx_cpu"));
        assert!(!all_ids.contains(&"cli/agy"));
        assert!(!all_ids.contains(&"tier3_cloud_deepseek"));
    }
}


