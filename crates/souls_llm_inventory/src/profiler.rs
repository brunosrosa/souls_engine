//! Dynamic and agnostic hardware profiling for local LLM viability.
//!
//! Evaluates host resources (GPU VRAM, System RAM, CPU threads and AVX extensions)
//! without hardcoded GPU constraints, classifying models into OptimalVram, PartialCpuOffload,
//! or IncompatibleSpillover.

use serde::{Deserialize, Serialize};
use souls_protocol::{
    ComputeBackend, DiskSpaceInfoDto, GpuAdapterInfoDto, GpuKind, HardwareTier,
    HardwareTierPolicyDto, NpuInfoDto,
};
use tracing::info;

/// Complete diagnostic snapshot of the host hardware.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HardwareDiagnostic {
    pub has_dedicated_gpu: bool,
    pub gpu_name: String,
    pub cpu_name: String,
    pub vram_total_mb: u64,
    pub vram_free_mb: u64,
    pub vram_safe_usable_mb: u64,
    pub host_ram_total_mb: u64,
    pub host_ram_available_mb: u64,
    pub host_ram_safe_usable_mb: u64,
    pub cpu_cores_physical: usize,
    pub cpu_cores_logical: usize,
    pub has_avx2: bool,
    pub has_avx512: bool,
}

impl Default for HardwareDiagnostic {
    fn default() -> Self {
        Self {
            has_dedicated_gpu: false,
            gpu_name: "CPU Host".to_string(),
            cpu_name: "CPU Host".to_string(),
            vram_total_mb: 0,
            vram_free_mb: 0,
            vram_safe_usable_mb: 0,
            host_ram_total_mb: 16_384,
            host_ram_available_mb: 12_288,
            host_ram_safe_usable_mb: 9_216,
            cpu_cores_physical: 8,
            cpu_cores_logical: 16,
            has_avx2: true,
            has_avx512: false,
        }
    }
}

/// Extended Universal Silicon 2.0 diagnostic snapshot (`v0.9.7` / `ADR-038`).
///
/// Flattens `legacy` (`HardwareDiagnostic`) so JSON responses preserve full backward
/// compatibility with existing consumers while exposing multi-GPU, shared memory,
/// NPU, disk capacity, and `HardwareTier` policy fields.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct HardwareDiagnosticV2 {
    #[serde(flatten)]
    pub legacy: HardwareDiagnostic,
    pub gpus: Vec<GpuAdapterInfoDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_gpu: Option<GpuAdapterInfoDto>,
    pub shared_memory_mb: u64,
    pub npu: NpuInfoDto,
    pub disk: DiskSpaceInfoDto,
    pub hardware_tier: HardwareTier,
    pub tier_policy: HardwareTierPolicyDto,
    pub recommended_backend: ComputeBackend,
}
/// Classification of physical model viability on the detected hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HardwareFit {
    /// 100% of weights and KV-cache fit in dedicated GPU VRAM (maximum speed: 35-70+ tok/s).
    OptimalVram,
    /// Model exceeds dedicated VRAM but fits in System RAM via CPU AVX2 (~10-25 tok/s).
    PartialCpuOffload,
    /// Model exceeds total safe memory; danger of OOM or disk swap thrashing (< 2 tok/s).
    IncompatibleSpillover,
}

fn query_system_ram_mb() -> (u64, u64) {
    souls_inference_runtime::query_system_ram_mb()
}

static CPU_BRAND_CACHE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Detects the host CPU brand string via Windows Registry with safe fallbacks and caching.
///
/// Query order:
/// 1. Windows Registry: `HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0\ProcessorNameString` via safe `reg` command.
/// 2. Host environment variable: `PROCESSOR_IDENTIFIER`.
/// 3. Synthetic architecture description: `Host CPU (XC/YT • AVX2)`.
pub fn detect_cpu_brand_string(
    cores_phys: usize,
    cores_log: usize,
    has_avx2: bool,
    has_avx512: bool,
) -> String {
    CPU_BRAND_CACHE
        .get_or_init(|| {
            #[cfg(windows)]
            {
                use std::io::Read;
                use std::os::windows::process::CommandExt;
                use std::process::Stdio;
                use std::time::{Duration, Instant};

                let mut cmd = std::process::Command::new("reg");
                cmd.args([
                    "query",
                    r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0",
                    "/v",
                    "ProcessorNameString",
                ]);
                cmd.stdin(Stdio::null());
                cmd.stdout(Stdio::piped());
                cmd.stderr(Stdio::null());
                cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW

                if let Ok(mut child) = cmd.spawn() {
                    let stdout_handle = child.stdout.take().map(|mut out| {
                        std::thread::spawn(move || {
                            let mut text = String::new();
                            let _ = out.read_to_string(&mut text);
                            text
                        })
                    });

                    let deadline = Duration::from_secs(3);
                    let started = Instant::now();
                    let mut exit_success = false;
                    loop {
                        match child.try_wait() {
                            Ok(Some(status)) => {
                                exit_success = status.success();
                                break;
                            }
                            Ok(None) => {
                                if started.elapsed() >= deadline {
                                    let _ = child.kill();
                                    let _ = child.wait();
                                    break;
                                }
                                std::thread::sleep(Duration::from_millis(20));
                            }
                            Err(_) => {
                                let _ = child.kill();
                                let _ = child.wait();
                                break;
                            }
                        }
                    }

                    let text = stdout_handle
                        .and_then(|h| h.join().ok())
                        .unwrap_or_default();
                    if exit_success {
                        for line in text.lines() {
                            if let Some(pos) = line.find("REG_SZ") {
                                let raw = line[pos + 6..].trim();
                                let cleaned = raw
                                    .replace("(R)", "")
                                    .replace("(TM)", "")
                                    .split('@')
                                    .next()
                                    .unwrap_or(raw)
                                    .split_whitespace()
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                if !cleaned.is_empty() {
                                    return cleaned;
                                }
                            }
                        }
                    }
                }
            }

            if let Ok(ident) = std::env::var("PROCESSOR_IDENTIFIER") {
                let trimmed = ident.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }

            let ext = if has_avx512 {
                "AVX-512"
            } else if has_avx2 {
                "AVX2"
            } else {
                "x64"
            };
            format!("Host CPU ({}C/{}T • {})", cores_phys, cores_log, ext)
        })
        .clone()
}

/// Probes the host system and builds an agnostic hardware diagnostic.
pub fn probe_hardware() -> HardwareDiagnostic {
    probe_hardware_v2().legacy
}

/// Probes the full Universal Silicon 2.0 hardware diagnostic ("Raio-X do PC").
pub fn probe_hardware_v2() -> HardwareDiagnosticV2 {
    let (host_ram_total_mb, host_ram_available_mb) = query_system_ram_mb();
    // Reserve at least 3.0 GB for OS, background services and IDE
    let host_ram_safe_usable_mb = host_ram_available_mb.saturating_sub(3_072);

    let cpu_cores_logical = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(16)
        .max(1);
    let cpu_cores_physical = (cpu_cores_logical / 2).max(1);

    #[cfg(target_arch = "x86_64")]
    let has_avx2 = std::is_x86_feature_detected!("avx2");
    #[cfg(not(target_arch = "x86_64"))]
    let has_avx2 = false;

    #[cfg(target_arch = "x86_64")]
    let has_avx512 = std::is_x86_feature_detected!("avx512f");
    #[cfg(not(target_arch = "x86_64"))]
    let has_avx512 = false;

    // Enumerate all physical GPUs via DXGI + Registry fallback, NPU, and disk free capacity
    let mut gpus = souls_inference_runtime::enumerate_gpu_adapters();
    let watchdog = souls_inference_runtime::HardwareWatchdog::new();
    let snap = watchdog.snapshot();

    // Enrich NVIDIA primary adapter with live NVML telemetry when DXGI matched or was empty
    if snap.vram_total_mb > 0 && gpus.is_empty() {
        gpus.push(GpuAdapterInfoDto {
            name: snap.gpu_name.clone(),
            vendor: souls_protocol::GpuVendor::Nvidia,
            vendor_id: 0x10DE,
            device_id: 0,
            kind: GpuKind::Dedicated,
            dedicated_vram_mb: snap.vram_total_mb as u64,
            shared_memory_mb: 0,
            dedicated_used_mb: snap.vram_allocated_mb as u64,
            shared_used_mb: 0,
            budget_mb: snap.vram_total_mb as u64,
            luid_low: 0,
            luid_high: 0,
            recommended_backend: ComputeBackend::Cuda,
            detection_source: "nvml".to_string(),
        });
    }

    let primary_gpu = gpus
        .iter()
        .filter(|g| g.kind == GpuKind::Dedicated)
        .max_by_key(|g| g.dedicated_vram_mb)
        .or_else(|| {
            gpus.iter()
                .filter(|g| g.kind == GpuKind::Integrated)
                .max_by_key(|g| g.budget_mb.max(g.shared_memory_mb))
        })
        .cloned();

    let npu = souls_inference_runtime::detect_npu_info();
    let disk = souls_inference_runtime::query_disk_space_info(&souls_inference_runtime::runtime_dir());
    let tier_policy = souls_inference_runtime::classify_hardware_tier(
        &gpus,
        host_ram_total_mb,
        has_avx2,
        disk.free_bytes,
    );

    let has_dedicated_gpu = primary_gpu
        .as_ref()
        .is_some_and(|g| g.kind == GpuKind::Dedicated && g.dedicated_vram_mb > 0);
    let shared_memory_mb = primary_gpu
        .as_ref()
        .map(|g| g.shared_memory_mb)
        .unwrap_or(0);

    let (gpu_name, vram_total_mb, vram_free_mb, vram_safe_usable_mb) = if has_dedicated_gpu {
        let p = primary_gpu.as_ref().expect("checked dedicated gpu");
        let total = if snap.vram_total_mb > 0 && p.vendor == souls_protocol::GpuVendor::Nvidia {
            snap.vram_total_mb as u64
        } else {
            p.dedicated_vram_mb
        };
        let free = if snap.vram_total_mb > 0 && p.vendor == souls_protocol::GpuVendor::Nvidia {
            snap.vram_free_mb as u64
        } else {
            p.budget_mb
                .min(total)
                .saturating_sub(p.dedicated_used_mb)
        };
        let reserved = 850.max((total as f64 * 0.12) as u64);
        let safe = total.saturating_sub(reserved);
        (p.name.clone(), total, free, safe)
    } else if let Some(igpu) = primary_gpu.as_ref().filter(|g| g.kind == GpuKind::Integrated) {
        (igpu.name.clone(), 0, 0, 0)
    } else {
        ("CPU Host Mode (Sem GPU Dedicada)".to_string(), 0, 0, 0)
    };

    let cpu_name = detect_cpu_brand_string(
        cpu_cores_physical,
        cpu_cores_logical,
        has_avx2,
        has_avx512,
    );

    info!(
        gpu = %gpu_name,
        cpu = %cpu_name,
        tier = ?tier_policy.tier,
        backend = %tier_policy.recommended_backend,
        vram_total = vram_total_mb,
        vram_safe = vram_safe_usable_mb,
        shared_mem = shared_memory_mb,
        host_ram_total = host_ram_total_mb,
        disk_free_gb = disk.free_gb,
        npu_detected = npu.detected,
        "Universal hardware probe 2.0 completed"
    );

    let legacy = HardwareDiagnostic {
        has_dedicated_gpu,
        gpu_name,
        cpu_name,
        vram_total_mb,
        vram_free_mb,
        vram_safe_usable_mb,
        host_ram_total_mb,
        host_ram_available_mb,
        host_ram_safe_usable_mb,
        cpu_cores_physical,
        cpu_cores_logical,
        has_avx2,
        has_avx512,
    };

    HardwareDiagnosticV2 {
        legacy,
        gpus,
        primary_gpu,
        shared_memory_mb,
        npu,
        disk,
        hardware_tier: tier_policy.tier,
        recommended_backend: tier_policy.recommended_backend,
        tier_policy,
    }
}

/// Estimates KV-Cache memory consumption in Megabytes.
pub fn estimate_kv_cache_mb(parameter_count: u64, context_length: u32) -> u64 {
    let param_billions = (parameter_count as f64 / 1_000_000_000.0).max(0.1);
    // Asymmetric KV-cache (FP16 Key + Q4_0 Value) ~= 6.5 MB per 1000 tokens per Billion parameters (with GQA)
    let factor_per_1k = 6.5 * param_billions;
    let tokens_k = context_length as f64 / 1000.0;
    let kv_mb = (factor_per_1k * tokens_k).round() as u64;
    kv_mb.max(32)
}

/// Evaluates hardware fit for a given model size and context length.
pub fn evaluate_model_fit(
    diag: &HardwareDiagnostic,
    model_size_bytes: u64,
    context_length: u32,
    parameter_count: u64,
) -> HardwareFit {
    let model_size_mb = model_size_bytes / (1024 * 1024);
    let kv_cache_mb = estimate_kv_cache_mb(parameter_count, context_length);
    // CUDA runtime / Driver workspace buffer margin (~300 MB)
    let total_required_mb = model_size_mb + kv_cache_mb + 300;

    if diag.has_dedicated_gpu && total_required_mb <= diag.vram_safe_usable_mb {
        HardwareFit::OptimalVram
    } else if total_required_mb <= diag.host_ram_safe_usable_mb {
        HardwareFit::PartialCpuOffload
    } else {
        HardwareFit::IncompatibleSpillover
    }
}

/// Projects generation throughput (tokens/sec) based on model size and hardware fit.
pub fn estimate_throughput_tps(
    fit: HardwareFit,
    parameter_count: u64,
    has_avx2: bool,
) -> f32 {
    let params_b = parameter_count as f64 / 1_000_000_000.0;

    match fit {
        HardwareFit::OptimalVram => {
            if params_b <= 0.25 {
                180.0
            } else if params_b <= 0.6 {
                125.0
            } else if params_b <= 1.8 {
                85.0
            } else if params_b <= 3.2 {
                52.0
            } else if params_b <= 4.5 {
                42.0
            } else if params_b <= 8.5 {
                28.0
            } else {
                16.0
            }
        }
        HardwareFit::PartialCpuOffload => {
            let base_speed = if params_b <= 0.25 {
                120.0
            } else if params_b <= 0.6 {
                75.0
            } else if params_b <= 1.8 {
                38.0
            } else if params_b <= 3.2 {
                24.0
            } else if params_b <= 4.5 {
                20.0
            } else if params_b <= 8.5 {
                9.5
            } else {
                4.0
            };
            if has_avx2 {
                base_speed
            } else {
                base_speed * 0.45
            }
        }
        HardwareFit::IncompatibleSpillover => 1.2,
    }
}

/// Estimates variant-level throughput (tokens/sec) from physical GGUF weight size and memory bandwidth.
///
/// Differentiates quantization sizes (e.g. `Q4_K_M` vs `Q5_K_M` vs `Q8_0`) on the detected
/// dGPU or host CPU/RAM memory hierarchy.
pub fn estimate_variant_throughput_tps(
    diag: &HardwareDiagnostic,
    fit: HardwareFit,
    size_bytes: u64,
    parameter_count: u64,
) -> f32 {
    if size_bytes == 0 {
        return estimate_throughput_tps(fit, parameter_count, diag.has_avx2);
    }

    let size_gb = (size_bytes as f64 / 1_073_741_824.0).max(0.08);
    let raw_tps = match fit {
        HardwareFit::OptimalVram => {
            let gpu_upper = diag.gpu_name.to_ascii_uppercase();
            let effective_bw = if gpu_upper.contains("RTX 50") || gpu_upper.contains("BLACKWELL") {
                520.0
            } else if gpu_upper.contains("RTX 40") || gpu_upper.contains("ADA") || gpu_upper.contains("RX 7900") {
                380.0
            } else if gpu_upper.contains("RTX 30") || gpu_upper.contains("AMPERE") || gpu_upper.contains("RX 7") || gpu_upper.contains("ARC A7") {
                320.0
            } else if gpu_upper.contains("RADEON") || gpu_upper.contains("ARC") {
                230.0
            } else {
                // RTX 20 / Turing and general dedicated GPUs
                245.0
            };
            ((effective_bw / (size_gb + 0.35)) * 0.42).clamp(18.0, 195.0)
        }
        HardwareFit::PartialCpuOffload => {
            let cpu_bw = if diag.has_avx512 {
                18.0
            } else if diag.has_avx2 {
                13.5
            } else {
                6.5
            };
            (cpu_bw / (size_gb + 0.5)).clamp(3.0, 95.0)
        }
        HardwareFit::IncompatibleSpillover => 1.2,
    };

    ((raw_tps * 10.0).round() / 10.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kv_cache_estimation() {
        let kv_7b_8k = estimate_kv_cache_mb(7_000_000_000, 8192);
        assert!((200..=400).contains(&kv_7b_8k));

        let kv_135m_4k = estimate_kv_cache_mb(135_000_000, 4096);
        assert!(kv_135m_4k >= 32);
    }

    #[test]
    fn test_hardware_fit_evaluation() {
        let diag = HardwareDiagnostic {
            has_dedicated_gpu: true,
            gpu_name: "RTX Test".to_string(),
            cpu_name: "Test CPU".to_string(),
            vram_total_mb: 6144,
            vram_free_mb: 5000,
            vram_safe_usable_mb: 5294,
            host_ram_total_mb: 32768,
            host_ram_available_mb: 24000,
            host_ram_safe_usable_mb: 20000,
            cpu_cores_physical: 8,
            cpu_cores_logical: 16,
            has_avx2: true,
            has_avx512: false,
        };

        // 3.8 GB Q4_K_M model with 8k context should fit in 5.2GB VRAM
        let size_3_8gb = 3_800 * 1024 * 1024;
        let fit = evaluate_model_fit(&diag, size_3_8gb, 8192, 7_000_000_000);
        assert_eq!(fit, HardwareFit::OptimalVram);

        // 8.5 GB Q8_0 model exceeds 5.2GB VRAM, but fits in 20GB Host RAM
        let size_8_5gb = 8_500 * 1024 * 1024;
        let fit_large = evaluate_model_fit(&diag, size_8_5gb, 8192, 7_000_000_000);
        assert_eq!(fit_large, HardwareFit::PartialCpuOffload);

        // 25 GB model exceeds both VRAM and safe Host RAM
        let size_25gb = 25_000 * 1024 * 1024;
        let fit_oversized = evaluate_model_fit(&diag, size_25gb, 32768, 32_000_000_000);
        assert_eq!(fit_oversized, HardwareFit::IncompatibleSpillover);
    }

    #[test]
    fn test_detect_cpu_brand_string() {
        let brand = detect_cpu_brand_string(8, 16, true, false);
        assert!(!brand.is_empty(), "CPU brand string should not be empty");
        assert!(!brand.contains("(R)"), "CPU brand should strip (R)");
        assert!(!brand.contains("(TM)"), "CPU brand should strip (TM)");
    }

    #[test]
    fn test_probe_hardware() {
        let diag = probe_hardware();
        println!(
            "PROBED HARDWARE: cpu_name='{}', gpu_name='{}'",
            diag.cpu_name, diag.gpu_name
        );
        assert!(diag.host_ram_total_mb > 0);
        assert!(diag.cpu_cores_logical > 0);
        assert!(!diag.cpu_name.is_empty(), "CPU name must be populated");
        assert_ne!(diag.cpu_name, "None");
        assert!(!diag.gpu_name.is_empty(), "GPU name must be populated");
        // Verify real GPU name is preserved instead of the discarded string "NVIDIA GeForce Dedicated"
        assert_ne!(
            diag.gpu_name, "NVIDIA GeForce Dedicated",
            "Must preserve real GPU name instead of discarded static placeholder"
        );
    }

    #[test]
    fn test_probe_hardware_v2_populates_universal_fields() {
        let v2 = probe_hardware_v2();
        assert!(v2.disk.total_bytes > 0);
        assert!(v2.tier_policy.safe_memory_ceiling_mb > 0);
        #[cfg(windows)]
        assert!(!v2.gpus.is_empty(), "expected DXGI adapters in HardwareDiagnosticV2");
    }

    #[test]
    fn test_variant_throughput_differentiates_quant_sizes() {
        let diag_rtx2060 = HardwareDiagnostic {
            has_dedicated_gpu: true,
            gpu_name: "NVIDIA GeForce RTX 2060".to_string(),
            cpu_name: "Intel Core i9".to_string(),
            vram_total_mb: 6144,
            vram_free_mb: 5000,
            vram_safe_usable_mb: 5294,
            host_ram_total_mb: 32768,
            host_ram_available_mb: 24000,
            host_ram_safe_usable_mb: 20000,
            cpu_cores_physical: 8,
            cpu_cores_logical: 16,
            has_avx2: true,
            has_avx512: false,
        };

        let q4_bytes = 2650 * 1024 * 1024;
        let q5_bytes = 3100 * 1024 * 1024;
        let tps_q4 = estimate_variant_throughput_tps(&diag_rtx2060, HardwareFit::OptimalVram, q4_bytes, 4_000_000_000);
        let tps_q5 = estimate_variant_throughput_tps(&diag_rtx2060, HardwareFit::OptimalVram, q5_bytes, 4_000_000_000);

        assert!(tps_q4 > tps_q5, "Q4_K_M ({}) should project higher TPS than Q5_K_M ({})", tps_q4, tps_q5);
        assert!((34.0..=45.0).contains(&tps_q4), "4B Q4 TPS {} out of expected RTX 2060 range", tps_q4);

        let small_360m_bytes = 225 * 1024 * 1024;
        let tps_360m = estimate_variant_throughput_tps(&diag_rtx2060, HardwareFit::OptimalVram, small_360m_bytes, 360_000_000);
        assert!(tps_360m >= 150.0, "360M TPS {} should reflect featherweight speed", tps_360m);

        let tps_cpu = estimate_variant_throughput_tps(&diag_rtx2060, HardwareFit::PartialCpuOffload, q4_bytes, 4_000_000_000);
        assert!(tps_cpu < tps_q4 && tps_cpu >= 3.0);
    }
}
