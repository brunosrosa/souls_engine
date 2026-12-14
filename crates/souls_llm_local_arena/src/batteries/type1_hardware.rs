//! Type 1: HardwareProfile benchmark battery implementation.

use std::path::PathBuf;
use std::time::Instant;
use souls_inference_runtime::HardwareWatchdog;
use crate::domain::engine::{ArenaInferEngine, EngineType, InferenceRunParams};
use crate::domain::model::ModelDescriptor;
use crate::domain::result::HardwareProfileResult;
use crate::error::ArenaError;
use crate::harness::nvml_guard::{
    check_hardware_safeguards_for_model, get_current_process_ram_mb, resolve_wddm_usable_vram_mb,
};

const TYPE1_PROMPT_PANEL: [&str; 6] = [
    "Write a Python implementation of an LRU cache with O(1) get and put, with docstrings and tests.",
    "Explain, step by step, how TCP congestion control works, including slow start and fast recovery.",
    "Write a short story (about 300 words) about a lighthouse keeper who finds a message in a bottle.",
    "Compare B-trees and LSM-trees for a write-heavy database workload. Use a table and give a recommendation.",
    "Write a bash script that backs up a directory to a timestamped tar.gz and keeps only the last 7 backups.",
    "Summarise the causes and consequences of the 1929 stock market crash in three concise paragraphs.",
];

/// Computes the statistical median of a non-empty slice of finite values.
pub fn median_f64(values: &[f64]) -> f64 {
    let mut clean: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if clean.is_empty() {
        return 0.0;
    }
    clean.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = clean.len() / 2;
    if clean.len() % 2 == 1 {
        clean[mid]
    } else {
        (clean[mid - 1] + clean[mid]) / 2.0
    }
}

fn load_measured_bandwidth_gbs() -> Option<f64> {
    if let Ok(v) = std::env::var("SOULS_GPU_BANDWIDTH_GBS") {
        if let Ok(bw) = v.trim().parse::<f64>() {
            if bw > 0.0 {
                return Some(bw);
            }
        }
    }
    let cal_paths = [
        souls_core::paths::config_dir().join("hardware_calibration.json"),
        PathBuf::from(".souls_data/config/hardware_calibration.json"),
    ];
    for p in &cal_paths {
        if let Ok(raw) = std::fs::read_to_string(p) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) {
                if let Some(bw) = json.get("measured_bandwidth_gbs").and_then(|v| v.as_f64()) {
                    if bw > 0.0 {
                        return Some(bw);
                    }
                }
            }
        }
    }
    None
}

/// Executes Type 1 HardwareProfile with default sample count (`>=6` on physical engines, `1` on Mock).
pub async fn run_hardware_profile(
    descriptor: &ModelDescriptor,
    engine: &dyn ArenaInferEngine,
    watchdog: &mut HardwareWatchdog,
) -> Result<HardwareProfileResult, ArenaError> {
    let default_reps = if engine.engine_type() == EngineType::Mock {
        1
    } else {
        std::env::var("SOULS_ARENA_TYPE1_REPS")
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or(6)
            .max(6)
    };
    run_hardware_profile_with_reps(descriptor, engine, watchdog, default_reps).await
}

/// Executes Type 1 HardwareProfile over `reps` samples and reports the median TPS/TTFT/TPOT.
pub async fn run_hardware_profile_with_reps(
    descriptor: &ModelDescriptor,
    engine: &dyn ArenaInferEngine,
    watchdog: &mut HardwareWatchdog,
    reps: usize,
) -> Result<HardwareProfileResult, ArenaError> {
    let sample_count = reps.max(1);

    // 1. Model-aware GPU VRAM & thermal guardrail check BEFORE launching inference
    check_hardware_safeguards_for_model(watchdog, descriptor, 0.0, None, engine.engine_type())?;

    let initial_telemetry = watchdog.sample_once();
    let initial_vram_mb = initial_telemetry.vram_allocated_mb as f64;
    let initial_ram_mb = get_current_process_ram_mb();
    let is_gpu = matches!(
        engine.engine_type(),
        EngineType::LlamaCppCuda | EngineType::LlamaCppVulkan
    );
    let gpu_util_before_pct = if is_gpu {
        Some(f64::from(watchdog.gpu_utilization_pct()))
    } else {
        None
    };
    let gpu_temp_before_c = if is_gpu {
        Some(f64::from(initial_telemetry.gpu_temp_c))
    } else {
        None
    };

    // 2. Measure Cold Load timing (graceful fallback if path is synthetic or during test)
    let cold_start = Instant::now();
    let file_exists = descriptor.file_path.exists();
    if file_exists {
        let _ = descriptor.file_path.metadata();
    }
    let cold_load_ms = if file_exists {
        cold_start.elapsed().as_secs_f64() * 1000.0
    } else {
        15.0
    };

    // Optional warm-up sample discarded on physical multi-sample runs (avoids cold JIT/cache bias)
    if engine.engine_type() != EngineType::Mock && sample_count > 1 {
        let warmup_params = InferenceRunParams {
            prompt: "Reply with the single word: ready.".to_string(),
            system_prompt: Some("Be concise.".to_string()),
            max_tokens: 16,
            temperature: 0.1,
            top_p: 0.9,
            json_schema: None,
            hardware_profile_only: true,
        };
        let _ = engine.execute(descriptor, &warmup_params).await;
    }

    // 3. Collect N samples across fixed deterministic panel
    let mut tps_samples = Vec::with_capacity(sample_count);
    let mut ttft_samples = Vec::with_capacity(sample_count);
    let mut tpot_samples = Vec::with_capacity(sample_count);
    let mut cold_load_acc = cold_load_ms;
    let mut peak_vram_seen = initial_vram_mb;
    let mut peak_ram_seen = initial_ram_mb;

    for i in 0..sample_count {
        let prompt_txt = TYPE1_PROMPT_PANEL[i % TYPE1_PROMPT_PANEL.len()].to_string();
        let test_params = InferenceRunParams {
            prompt: prompt_txt,
            system_prompt: Some("You are an expert low-level systems programming AI.".to_string()),
            max_tokens: 128,
            temperature: 0.1,
            top_p: 0.9,
            json_schema: None,
            hardware_profile_only: true,
        };

        let output = engine.execute(descriptor, &test_params).await?;
        tps_samples.push(output.tps);
        ttft_samples.push(output.ttft_ms);
        tpot_samples.push(output.tpot_ms);
        cold_load_acc = cold_load_acc.max(output.cold_load_ms);
        peak_vram_seen = peak_vram_seen.max(output.peak_vram_mb);
        peak_ram_seen = peak_ram_seen.max(output.ram_mb);
    }

    let median_tps = median_f64(&tps_samples);
    let median_ttft_ms = median_f64(&ttft_samples);
    let median_tpot_ms = median_f64(&tpot_samples);

    // 4. Sample peak hardware after execution (read actual allocated VRAM to avoid false 6144 MB on CPU-only hosts)
    let wddm_ceiling_mb = resolve_wddm_usable_vram_mb(watchdog);
    let final_telemetry = watchdog.sample_once();
    let final_vram_mb = final_telemetry.vram_allocated_mb as f64;
    let final_ram_mb = get_current_process_ram_mb();
    let gpu_temp_after_c = if is_gpu {
        Some(f64::from(final_telemetry.gpu_temp_c))
    } else {
        None
    };
    let host_under_load = classify_host_load_guard(
        is_gpu,
        gpu_util_before_pct.unwrap_or(0.0),
        f64::from(initial_telemetry.gpu_temp_c),
    );

    let peak_vram_mb = peak_vram_seen.max(final_vram_mb);
    let peak_ram_mb = peak_ram_seen.max(final_ram_mb);

    // 5. Evaluate status against WDDM ceiling and host load (A8)
    let status = if peak_vram_mb > wddm_ceiling_mb {
        "VRAM_SPILLOVER_WARNING".to_string()
    } else if final_telemetry.gpu_temp_c >= 78.0 {
        "THERMAL_WARNING".to_string()
    } else if host_under_load {
        "HOST_BUSY_WARNING".to_string()
    } else {
        "NOMINAL".to_string()
    };

    // 6. Calculate KV Cache descriptor and theoretical ceiling if measured bandwidth is available
    let kv_cache_desc = format!("{}k (asym)", descriptor.ctx_max / 1024);
    let (ceiling_tps, ceiling_pct) = if is_gpu && descriptor.size_mb > 0.0 {
        if let Some(bw_gbs) = load_measured_bandwidth_gbs() {
            let weights_gb = descriptor.size_mb / 1024.0;
            let ceil = bw_gbs / weights_gb;
            let pct = if ceil > 0.0 { (median_tps / ceil) * 100.0 } else { 0.0 };
            (Some((ceil * 10.0).round() / 10.0), Some((pct * 10.0).round() / 10.0))
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    // 7. Calculate E3 hardware score from median metrics
    let ttft_sec = median_ttft_ms / 1000.0;
    let e3_score = if ttft_sec > 0.0 {
        ((median_tps * median_tps) / (ttft_sec + 0.001)).min(9999.0)
    } else {
        median_tps
    };

    let is_cpu = engine.engine_type() == EngineType::LlamaCppCpu
        || engine.engine_type() == EngineType::OnnxCpu;
    let is_hybrid = descriptor.tier == crate::domain::model::ModelTier::Tier2Background;

    Ok(HardwareProfileResult {
        model_id: descriptor.model_id.clone(),
        model_path: descriptor.file_path.to_string_lossy().to_string(),
        tier: descriptor.tier.as_str().to_string(),
        engine: engine.engine_type().as_str().to_string(),
        size_gb: descriptor.size_mb / 1024.0,
        ctx_max: descriptor.ctx_max,
        quant: descriptor.quant.clone(),
        is_cpu,
        is_gpu,
        is_hybrid,
        cold_load_ms: cold_load_acc,
        ttft_ms: median_ttft_ms,
        tpot_ms: median_tpot_ms,
        tps: median_tps,
        peak_vram_mb,
        ram_mb: peak_ram_mb,
        kv_cache_desc,
        e3_score,
        status,
        samples_count: sample_count as u32,
        tps_samples,
        ceiling_tps,
        ceiling_pct,
        gpu_util_before_pct,
        gpu_temp_before_c,
        gpu_temp_after_c,
        host_under_load,
    })
}

/// Evaluates whether a GPU run started under busy or thermally elevated host conditions (A8).
/// Measured strictly before inference begins so active runs are never aborted mid-flight;
/// 40% threshold accommodates idle Windows 11 DWM / multi-monitor compositing (~23-32% baseline).
pub fn classify_host_load_guard(is_gpu: bool, gpu_util_before_pct: f64, gpu_temp_before_c: f64) -> bool {
    is_gpu && (gpu_util_before_pct >= 40.0 || gpu_temp_before_c >= 65.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::MockInferEngine;

    #[test]
    fn test_median_f64_odd_and_even() {
        assert!((median_f64(&[10.0, 50.0, 20.0]) - 20.0).abs() < 1e-6);
        assert!((median_f64(&[49.5, 51.0, 52.0, 53.8, 50.2, 60.0]) - 51.5).abs() < 1e-6);
    }

    #[tokio::test]
    async fn test_type1_with_6_reps_computes_median_and_samples_count() {
        let desc = ModelDescriptor::from_file("lfm3-1.7b.gguf");
        let engine = MockInferEngine;
        let mut wd = HardwareWatchdog::new();
        let res = run_hardware_profile_with_reps(&desc, &engine, &mut wd, 6).await.unwrap();
        assert_eq!(res.samples_count, 6);
        assert_eq!(res.tps_samples.len(), 6);
        assert!(res.tps > 0.0);
        assert!(!res.host_under_load);
    }

    #[test]
    fn test_a8_classify_host_load_guard_flags_busy_or_hot_gpu() {
        assert!(!classify_host_load_guard(true, 28.0, 40.0));
        assert!(classify_host_load_guard(true, 42.0, 45.0));
        assert!(classify_host_load_guard(true, 15.0, 66.0));
        assert!(!classify_host_load_guard(false, 90.0, 80.0));
    }
}
