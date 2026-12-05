//! Harness subroutines for execution containment and hardware surveillance.

pub mod nvml_guard;
pub mod worker;

pub use nvml_guard::{
    check_hardware_safeguards, check_hardware_safeguards_for_model, default_wddm_usable_vram_mb,
    estimate_kv_margin_mb, get_current_process_ram_mb, resolve_wddm_usable_vram_mb,
    BASE_KV_MARGIN_MB, CRITICAL_VRAM_FREE_FLOOR_MB, SAFE_WDDM_VRAM_CEILING_MB,
    THERMAL_ABORT_THRESHOLD_C,
};
pub use worker::dispatch_safe_worker;
