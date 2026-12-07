//! Hardware and thermal safeguards wrapping the NVML Watchdog.

use crate::domain::engine::EngineType;
use crate::domain::model::ModelDescriptor;
use crate::error::ArenaError;
use souls_inference_runtime::{HardwareWatchdog, OperationalZone};

/// Default reserve allocated to Windows Desktop Window Manager (WDDM) in MB.
const DEFAULT_WDDM_RESERVE_MB: u32 = 850;

/// Safe ceiling for useful VRAM under Windows 11 WDDM derived from `RTX_2060M_VRAM_TOTAL_MB` (ADR-004).
pub const SAFE_WDDM_VRAM_CEILING_MB: f64 =
    (souls_inference_runtime::RTX_2060M_VRAM_TOTAL_MB - DEFAULT_WDDM_RESERVE_MB) as f64;

fn wddm_reserve_mb_for_total(total_vram_mb: u32) -> u32 {
    std::env::var("SOULS_WDDM_RESERVE_MB")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|&mb| mb < total_vram_mb.max(DEFAULT_WDDM_RESERVE_MB + 1))
        .unwrap_or(DEFAULT_WDDM_RESERVE_MB)
}

/// Derives usable WDDM VRAM headroom in runtime from NVML/DXGI total VRAM minus WDDM reserve.
pub fn resolve_wddm_usable_vram_mb(watchdog: &mut HardwareWatchdog) -> f64 {
    let snap = watchdog.sample_once();
    let total = if snap.vram_total_mb > 0 {
        snap.vram_total_mb
    } else {
        souls_inference_runtime::RTX_2060M_VRAM_TOTAL_MB
    };
    let reserve = wddm_reserve_mb_for_total(total);
    total.saturating_sub(reserve) as f64
}

/// Computes the current usable WDDM VRAM ceiling using a 30-second TTL cache
/// so frequent model catalog scans never spam NVML initialization.
pub fn default_wddm_usable_vram_mb() -> f64 {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    static WDDM_CACHE: OnceLock<Mutex<Option<(Instant, f64)>>> = OnceLock::new();
    const TTL: Duration = Duration::from_secs(30);

    let cache = WDDM_CACHE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = cache.lock() {
        if let Some((captured_at, val)) = *guard {
            if captured_at.elapsed() < TTL {
                return val;
            }
        }
    }

    let mut wd = HardwareWatchdog::new();
    let val = resolve_wddm_usable_vram_mb(&mut wd);
    if let Ok(mut guard) = cache.lock() {
        *guard = Some((Instant::now(), val));
    }
    val
}

/// Thermal abort threshold for RTX 2060m.
pub const THERMAL_ABORT_THRESHOLD_C: f32 = 82.0;

/// Minimum critical free VRAM floor before launching GPU inference (MB).
pub const CRITICAL_VRAM_FREE_FLOOR_MB: u32 = 800;

/// Base runtime + KV overhead allowance for WDDM safety margin (MB).
pub const BASE_KV_MARGIN_MB: f64 = 450.0;

/// Checks GPU physical status before launching inference.
pub fn check_hardware_safeguards(watchdog: &mut HardwareWatchdog) -> Result<(), ArenaError> {
    let telemetry = watchdog.sample_once();

    if telemetry.gpu_temp_c >= THERMAL_ABORT_THRESHOLD_C {
        return Err(ArenaError::ThermalThrottled(format!(
            "GPU temperature {:.1}°C reached critical threshold ({:.1}°C)",
            telemetry.gpu_temp_c, THERMAL_ABORT_THRESHOLD_C
        )));
    }

    if telemetry.operational_zone == OperationalZone::Critical {
        return Err(ArenaError::ThermalThrottled(
            "HardwareWatchdog in Critical operational zone; execution blocked".to_string(),
        ));
    }

    if telemetry.vram_free_mb < CRITICAL_VRAM_FREE_FLOOR_MB {
        return Err(ArenaError::ThermalThrottled(format!(
            "VRAM livre insuficiente: {} MB (< {} MB). Abortando antes do spillover PCIe.",
            telemetry.vram_free_mb, CRITICAL_VRAM_FREE_FLOOR_MB
        )));
    }

    Ok(())
}

/// Estimates a conservative KV cache + CUDA runtime margin in MB for a model and active context.
pub fn estimate_kv_margin_mb(descriptor: &ModelDescriptor, active_ctx: Option<u32>) -> f64 {
    let ctx = active_ctx.unwrap_or_else(|| descriptor.ctx_max.min(16_384));
    let extra_ctx_mb = if ctx > 8_192 {
        ((ctx - 8_192) as f64 / 1024.0) * 16.0
    } else {
        0.0
    };
    BASE_KV_MARGIN_MB + extra_ctx_mb
}

/// Checks GPU thermals and verifies free VRAM suffices for `descriptor` + `extra_model_mb` + KV margin.
pub fn check_hardware_safeguards_for_model(
    watchdog: &mut HardwareWatchdog,
    descriptor: &ModelDescriptor,
    extra_model_mb: f64,
    active_ctx: Option<u32>,
    engine_type: EngineType,
) -> Result<(), ArenaError> {
    match engine_type {
        EngineType::Mock => return Ok(()),
        EngineType::LlamaCppCpu | EngineType::OnnxCpu => {
            let telemetry = watchdog.sample_once();
            if telemetry.gpu_temp_c >= THERMAL_ABORT_THRESHOLD_C {
                return Err(ArenaError::ThermalThrottled(format!(
                    "GPU temperature {:.1}°C reached critical threshold ({:.1}°C)",
                    telemetry.gpu_temp_c, THERMAL_ABORT_THRESHOLD_C
                )));
            }
            return Ok(());
        }
        EngineType::LlamaCppCuda | EngineType::LlamaCppVulkan => {}
    }

    check_hardware_safeguards(watchdog)?;
    let telemetry = watchdog.sample_once();
    let kv_margin = estimate_kv_margin_mb(descriptor, active_ctx);
    let required_mb = descriptor.size_mb + extra_model_mb + kv_margin;
    if descriptor.size_mb > 0.0 && (telemetry.vram_free_mb as f64) < required_mb {
        return Err(ArenaError::ThermalThrottled(format!(
            "VRAM livre insuficiente: {} MB livres < {:.0} MB necessários (modelo {:.0} MB + extra {:.0} MB + margem KV {:.0} MB). Abortando antes do spillover PCIe.",
            telemetry.vram_free_mb, required_mb, descriptor.size_mb, extra_model_mb, kv_margin
        )));
    }
    Ok(())
}

/// Retrieves the current process resident working set memory in MB via `souls_inference_runtime`.
pub fn get_current_process_ram_mb() -> f64 {
    souls_inference_runtime::current_process_ram_mb()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_current_process_ram_mb_is_nonzero_on_windows() {
        let ram = get_current_process_ram_mb();
        #[cfg(windows)]
        assert!(ram > 1.0, "expected nonzero working set on Windows, got {ram}");
        #[cfg(not(windows))]
        assert!(ram >= 0.0);
    }

    #[test]
    fn test_vram_pre_gate_blocks_insufficient_free_vram() {
        let mut wd = HardwareWatchdog::new_with_initial_state(52.0, 4_000);
        // Simulate 6144 total, 4800 used -> only 1344 MB free (Nominal by floor, but too small for 3 GB model + KV)
        wd.record_sample(52.0, 4_800, 6_144, 1.0);
        let mut desc = ModelDescriptor::from_file("large_model_4b.gguf");
        desc.size_mb = 2800.0;
        let res = check_hardware_safeguards_for_model(&mut wd, &desc, 0.0, Some(8192), EngineType::LlamaCppCuda);
        assert!(res.is_err(), "expected pre-gate to block model exceeding free VRAM");

        // CPU and Mock engines bypass CUDA VRAM check
        assert!(check_hardware_safeguards_for_model(&mut wd, &desc, 0.0, Some(8192), EngineType::LlamaCppCpu).is_ok());
        assert!(check_hardware_safeguards_for_model(&mut wd, &desc, 0.0, Some(8192), EngineType::Mock).is_ok());
    }
}

