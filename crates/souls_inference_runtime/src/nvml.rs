//! Hardware Watchdog and GPU Telemetry via NVML for RTX 2060m (6GB GDDR6).
//!
//! Enforces ADR-004 thermodynamic governance:
//! - EWMA thermal peak prediction (\alpha = 0.35)
//! - 3 Operational Zones: Nominal, Preventive, Critical
//! - Thermodynamic barrier function \Phi(T_GPU, V_free, k)
//! - Graceful fail-soft when NVML is not available (e.g. CI / CPU-only hosts)

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

static NVML_INIT_LOGGED: AtomicBool = AtomicBool::new(false);
static DXGI_WATCHDOG_INIT_LOGGED: AtomicBool = AtomicBool::new(false);

/// Canonical VRAM capacity of the target NVIDIA GeForce RTX 2060m.
pub const RTX_2060M_VRAM_TOTAL_MB: u32 = 6_144;

/// WDDM 3.x reserved memory allowance in MB.
pub const WDDM_RESERVED_MB: u32 = 850;

/// Maximum allowable usable VRAM threshold before risking PCIe spillover.
pub const MAX_USABLE_VRAM_MB: u32 = 5_294;

/// Thermal threshold for Nominal zone (°C).
pub const THERMAL_NOMINAL_MAX_C: f32 = 75.0;

/// Critical thermal threshold triggering immediate GPU shutdown (°C).
pub const THERMAL_CRITICAL_C: f32 = 82.0;

/// Free VRAM threshold for Nominal zone (MB).
pub const VRAM_FREE_NOMINAL_MIN_MB: u32 = 1_400;

/// Critical free VRAM threshold triggering immediate GPU shutdown (MB).
pub const VRAM_FREE_CRITICAL_MB: u32 = 800;

/// Default EWMA smoothing factor (\alpha) as calibrated in ADR-004.
pub const EWMA_ALPHA: f32 = 0.35;

/// Empirical penalty weights for the preventive barrier function.
pub const BARRIER_LAMBDA: f32 = 2.5;
pub const BARRIER_MU: f32 = 1.8;

/// Three operational zones governing GPU model dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperationalZone {
    /// Full clearance for Tier 1 local GPU inference.
    Nominal,
    /// Memory freeze / token ceiling reduction; reroute heavy tasks.
    Preventive,
    /// Immediate GPU halt; abort local inference and fallback to CPU/Cloud.
    Critical,
}

/// Instantaneous GPU telemetry snapshot with EWMA predictions.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GpuTelemetrySnapshot {
    /// Physical GPU name reported by NVML.
    pub gpu_name: String,
    /// Physical CPU name reported by host OS registry.
    pub cpu_name: String,
    /// Instantaneous GPU temperature in Celsius.
    pub gpu_temp_c: f32,
    /// Projected GPU temperature in next 3 seconds based on EWMA rate.
    pub projected_temp_c: f32,
    /// Instantaneous allocated VRAM in Megabytes.
    pub vram_allocated_mb: u32,
    /// Instantaneous free VRAM in Megabytes.
    pub vram_free_mb: u32,
    /// Total VRAM reported by driver in Megabytes.
    pub vram_total_mb: u32,
    /// Fan speed percentage (0..100).
    pub fan_speed_pct: u32,
    /// Real CPU fan speed in RPM (e.g. via ASUS ATKACPI).
    pub cpu_fan_rpm: u32,
    /// Real GPU fan speed in RPM (e.g. via ASUS ATKACPI or NVML).
    pub gpu_fan_rpm: u32,
    /// Power draw in Watts.
    pub power_usage_w: f32,
    /// Temperature derivative EWMA (\Delta T / \Delta t in °C/s).
    pub temp_ewma_rate: f32,
    /// VRAM allocation smoothed via EWMA in MB.
    pub vram_ewma_mb: f32,
    /// Active operational zone determined by physical conditions.
    pub operational_zone: OperationalZone,
    /// Thermodynamic barrier value \Phi for Tier 1.
    pub barrier_phi: f32,
}

/// Canonical alias for GpuTelemetrySnapshot unifying terminology across crates.
pub type HardwareSnapshot = GpuTelemetrySnapshot;

impl GpuTelemetrySnapshot {
    /// Captures the current hardware state via `HardwareWatchdog::new().snapshot()`.
    #[must_use]
    pub fn capture() -> Self {
        HardwareWatchdog::new().snapshot()
    }
}

impl Default for GpuTelemetrySnapshot {
    fn default() -> Self {
        Self {
            gpu_name: "CPU Host Mode (Sem dGPU NVIDIA)".to_string(),
            cpu_name: query_host_cpu_name(),
            gpu_temp_c: 0.0,
            projected_temp_c: 0.0,
            vram_allocated_mb: 0,
            vram_free_mb: 0,
            vram_total_mb: 0,
            fan_speed_pct: 0,
            cpu_fan_rpm: 0,
            gpu_fan_rpm: 0,
            power_usage_w: 0.0,
            temp_ewma_rate: 0.0,
            vram_ewma_mb: 0.0,
            operational_zone: OperationalZone::Nominal,
            barrier_phi: 0.0,
        }
    }
}

/// Returns a simulated snapshot for an NVIDIA GeForce RTX 2060m (6GB GDDR6) under nominal conditions.
/// Exclusively intended for testing and baseline simulation.
#[must_use]
pub fn simulated_rtx2060m_snapshot() -> HardwareSnapshot {
    HardwareSnapshot {
        gpu_name: "NVIDIA GeForce RTX 2060".to_string(),
        cpu_name: query_host_cpu_name(),
        gpu_temp_c: 45.0,
        projected_temp_c: 45.0,
        vram_allocated_mb: 850,
        vram_free_mb: 5_294,
        vram_total_mb: RTX_2060M_VRAM_TOTAL_MB,
        fan_speed_pct: 0,
        cpu_fan_rpm: 0,
        gpu_fan_rpm: 0,
        power_usage_w: 15.0,
        temp_ewma_rate: 0.0,
        vram_ewma_mb: 850.0,
        operational_zone: OperationalZone::Nominal,
        barrier_phi: 0.0,
    }
}

/// Queries the Windows Registry for the exact host CPU brand string.
#[cfg(windows)]
pub fn query_host_cpu_name() -> String {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_LOCAL_MACHINE, KEY_READ,
    };

    let subkey: Vec<u16> = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0\0"
        .encode_utf16()
        .collect();
    let value_name: Vec<u16> = "ProcessorNameString\0".encode_utf16().collect();
    let mut hkey = std::ptr::null_mut();

    // SAFETY: Standard read-only RegOpenKeyExW on HKLM CentralProcessor\0.
    let status = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 || hkey.is_null() {
        return "Intel Core i9".to_string();
    }

    let mut buf = [0u16; 128];
    let mut buf_bytes = (buf.len() * 2) as u32;
    // SAFETY: RegQueryValueExW reads UTF-16 processor brand string into stack buffer `buf`.
    let q_status = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null(),
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut u8,
            &mut buf_bytes,
        )
    };
    // SAFETY: Closes registry handle opened above.
    unsafe {
        RegCloseKey(hkey);
    }

    if q_status == 0 && buf_bytes >= 2 {
        let len = (buf_bytes as usize / 2).saturating_sub(1).min(buf.len());
        let raw = String::from_utf16_lossy(&buf[..len]);
        let trimmed = raw
            .replace("(R)", "")
            .replace("(TM)", "")
            .split('@')
            .next()
            .unwrap_or(&raw)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !trimmed.is_empty() {
            return trimmed;
        }
    }
    "Intel Core i9".to_string()
}

#[cfg(not(windows))]
pub fn query_host_cpu_name() -> String {
    "Host CPU AVX2".to_string()
}

/// Queries host physical RAM capacity `(total_mb, available_mb)` via NT `GlobalMemoryStatusEx`.
#[cfg(windows)]
pub fn query_system_ram_mb() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut mem_status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };

    // SAFETY: `mem_status.dwLength` is initialized to the exact size of `MEMORYSTATUSEX`
    // and `GlobalMemoryStatusEx` writes strictly within that caller-owned struct.
    let ok = unsafe { GlobalMemoryStatusEx(&mut mem_status) };
    if ok != 0 {
        let total = mem_status.ullTotalPhys / (1024 * 1024);
        let avail = mem_status.ullAvailPhys / (1024 * 1024);
        (total, avail)
    } else {
        (32_768, 24_000)
    }
}

/// Fallback host physical RAM query on non-Windows hosts.
#[cfg(not(windows))]
pub fn query_system_ram_mb() -> (u64, u64) {
    (32_768, 24_000)
}

/// Returns the current process resident working set memory in megabytes.
#[cfg(windows)]
pub fn current_process_ram_mb() -> f64 {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        PageFaultCount: 0,
        PeakWorkingSetSize: 0,
        WorkingSetSize: 0,
        QuotaPeakPagedPoolUsage: 0,
        QuotaPagedPoolUsage: 0,
        QuotaPeakNonPagedPoolUsage: 0,
        QuotaNonPagedPoolUsage: 0,
        PagefileUsage: 0,
        PeakPagefileUsage: 0,
    };

    // SAFETY: GetCurrentProcess returns a pseudo-handle to the current process, and `counters`
    // is a properly initialized `PROCESS_MEMORY_COUNTERS` struct of size `counters.cb`.
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters as *mut PROCESS_MEMORY_COUNTERS,
            counters.cb,
        )
    };
    if ok != 0 {
        counters.WorkingSetSize as f64 / (1024.0 * 1024.0)
    } else {
        0.0
    }
}

/// Returns the current process resident working set memory in megabytes.
#[cfg(not(windows))]
pub fn current_process_ram_mb() -> f64 {
    if let Ok(statm) = std::fs::read_to_string("/proc/self/statm") {
        if let Some(rss_pages) = statm.split_whitespace().nth(1).and_then(|s| s.parse::<f64>().ok()) {
            return (rss_pages * 4096.0) / (1024.0 * 1024.0);
        }
    }
    0.0
}

/// Computes elapsed idle seconds from a 64-bit system tick (`GetTickCount64`)
/// and Win32's 32-bit `LASTINPUTINFO::dwTime`, safely handling 49.7-day wraparound.
#[inline]
pub(crate) fn compute_idle_seconds_from_ticks(
    now_tick64_ms: u64,
    last_input_tick32_ms: u32,
) -> u64 {
    let now_lo = (now_tick64_ms & 0xFFFF_FFFF) as u32;
    let elapsed_ms = now_lo.wrapping_sub(last_input_tick32_ms);
    (elapsed_ms / 1_000) as u64
}

/// Converts a `(idle, kernel, user)` OS CPU tick delta into `[0.0, 100.0]` utilization.
///
/// Under Win32 `GetSystemTimes`, `kernel` time ALREADY includes `idle` time, so
/// `total = kernel_delta + user_delta` and `busy = total.saturating_sub(idle_delta)`.
#[must_use]
pub(crate) fn compute_cpu_delta_pct(
    prev: (u64, u64, u64),
    curr: (u64, u64, u64),
) -> f32 {
    let d_idle = curr.0.saturating_sub(prev.0);
    let d_kernel = curr.1.saturating_sub(prev.1);
    let d_user = curr.2.saturating_sub(prev.2);
    let total = d_kernel.saturating_add(d_user);
    if total == 0 {
        return 0.0;
    }
    let busy = total.saturating_sub(d_idle);
    ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
}

#[cfg(windows)]
fn read_host_cpu_ticks() -> Option<(u64, u64, u64)> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetSystemTimes;

    #[inline]
    fn ft_to_u64(ft: FILETIME) -> u64 {
        ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
    }

    let mut idle = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut kernel = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let mut user = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    // SAFETY: Caller passes valid pointers to stack-allocated `FILETIME` structs;
    // `GetSystemTimes` writes 8 bytes into each struct without retaining pointers.
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok != 0 {
        Some((ft_to_u64(idle), ft_to_u64(kernel), ft_to_u64(user)))
    } else {
        None
    }
}

#[cfg(not(windows))]
fn read_host_cpu_ticks() -> Option<(u64, u64, u64)> {
    None
}

/// Real OS host CPU load sampler using Win32 `GetSystemTimes` with EMA smoothing (`alpha = 0.30`).
#[derive(Debug, Clone)]
pub struct HostCpuLoadSampler {
    prev_ticks: Option<(u64, u64, u64)>,
    ema_pct: f32,
    alpha: f32,
}

impl Default for HostCpuLoadSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl HostCpuLoadSampler {
    /// Initializes the sampler and records the baseline CPU counters (`O(1)` syscall).
    #[must_use]
    pub fn new() -> Self {
        Self {
            prev_ticks: read_host_cpu_ticks(),
            ema_pct: 0.0,
            alpha: 0.30,
        }
    }

    /// Samples host CPU utilization since the previous tick and returns `(instant_pct, ema_pct)`.
    pub fn sample(&mut self) -> (f32, f32) {
        let Some(curr) = read_host_cpu_ticks() else {
            return (0.0, self.ema_pct);
        };
        let instant = match self.prev_ticks {
            Some(prev) => compute_cpu_delta_pct(prev, curr),
            None => 0.0,
        };
        self.prev_ticks = Some(curr);
        self.ema_pct = self.alpha * instant + (1.0 - self.alpha) * self.ema_pct;
        (instant, self.ema_pct)
    }

    /// Feeds synthetic ticks for deterministic tests without OS timing nondeterminism.
    pub fn record_ticks_for_test(&mut self, prev: (u64, u64, u64), curr: (u64, u64, u64)) -> (f32, f32) {
        let instant = compute_cpu_delta_pct(prev, curr);
        self.prev_ticks = Some(curr);
        self.ema_pct = self.alpha * instant + (1.0 - self.alpha) * self.ema_pct;
        (instant, self.ema_pct)
    }

    /// Current smoothed EMA percentage `[0.0, 100.0]`.
    #[must_use]
    pub fn ema_pct(&self) -> f32 {
        self.ema_pct
    }
}

/// Returns host user idle time in seconds in O(1) via Win32 `GetLastInputInfo`
/// and `GetTickCount64`, returning `0` on fail-soft error or non-Windows targets.
#[cfg(windows)]
pub fn get_idle_seconds() -> u64 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount64;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut lii = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };

    // SAFETY: `lii` is stack-allocated with `cbSize` initialized to `size_of::<LASTINPUTINFO>() as u32`
    // as required by Win32 `GetLastInputInfo`; pointer is valid and exclusively borrowed.
    let ok = unsafe { GetLastInputInfo(&mut lii as *mut LASTINPUTINFO) };
    if ok != 0 {
        // SAFETY: `GetTickCount64` takes no parameters and has no preconditions.
        let now_ms = unsafe { GetTickCount64() };
        compute_idle_seconds_from_ticks(now_ms, lii.dwTime)
    } else {
        0
    }
}

/// Returns host user idle time in seconds (`0` fallback outside Windows hosts).
#[cfg(not(windows))]
pub fn get_idle_seconds() -> u64 {
    0
}

/// Queries live CPU and GPU fan tachometer RPM via the ASUS ATKACPI kernel driver (`\\.\ATKACPI`)
/// on Windows laptops. Returns `(cpu_fan_rpm, gpu_fan_rpm)`.
#[cfg(windows)]
pub fn query_asus_atkacpi_fans_rpm() -> (u32, u32) {
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    const IOCTL_ASUS_ACPI: u32 = 0x0022240C;
    const DSTS_METHOD_SIGNATURE: u32 = 0x53545344; // 'DSTS'
    const DEVID_CPU_FAN_RPM: u32 = 0x00110013;
    const DEVID_GPU_FAN_RPM: u32 = 0x00110014;

    let path: Vec<u16> = "\\\\.\\ATKACPI\0".encode_utf16().collect();
    // SAFETY: Opening read/write handle to the OEM kernel driver `\\.\ATKACPI` with shared access.
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };

    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return (0, 0);
    }

    let call_dsts = |device_id: u32| -> u32 {
        let mut in_buf = [0u8; 16];
        in_buf[0..4].copy_from_slice(&DSTS_METHOD_SIGNATURE.to_le_bytes());
        in_buf[4..8].copy_from_slice(&8u32.to_le_bytes());
        in_buf[8..12].copy_from_slice(&device_id.to_le_bytes());

        let mut out_buf = [0u8; 16];
        let mut bytes_returned = 0u32;

        // SAFETY: Synchronous DeviceIoControl call to ATKACPI DSTS with 16-byte input/output buffers.
        let ok = unsafe {
            DeviceIoControl(
                handle,
                IOCTL_ASUS_ACPI,
                in_buf.as_ptr() as *const _,
                in_buf.len() as u32,
                out_buf.as_mut_ptr() as *mut _,
                out_buf.len() as u32,
                &mut bytes_returned,
                std::ptr::null_mut(),
            )
        };

        if ok != 0 {
            let raw = u32::from_le_bytes([out_buf[0], out_buf[1], out_buf[2], out_buf[3]]);
            // ASUS DSTS returns 0x000100XX where XX is tachometer speed in hundreds of RPM
            if (raw & 0xFFFF0000) == 0x00010000 {
                (raw & 0xFFFF) * 100
            } else {
                0
            }
        } else {
            0
        }
    };

    let cpu_rpm = call_dsts(DEVID_CPU_FAN_RPM);
    let gpu_rpm = call_dsts(DEVID_GPU_FAN_RPM);

    // SAFETY: Closing valid Win32 handle opened by CreateFileW.
    unsafe {
        CloseHandle(handle);
    }

    (cpu_rpm, gpu_rpm)
}

#[cfg(not(windows))]
pub fn query_asus_atkacpi_fans_rpm() -> (u32, u32) {
    (0, 0)
}

/// Computes the thermodynamic barrier \Phi(T_GPU, V_free, k) according to ADR-004.
///
/// Returns:
/// - 0.0 if k is not a GPU tier or conditions are Nominal.
/// - \lambda * ((1400 - V_free) / 600) + \mu * ((T_GPU - 75) / 7) in Preventive zone.
/// - f32::INFINITY in Critical zone.
pub fn compute_thermodynamic_barrier(gpu_temp_c: f32, vram_free_mb: u32, tier: &str) -> f32 {
    let is_gpu_tier = tier.eq_ignore_ascii_case("tier 1")
        || tier.eq_ignore_ascii_case("tier1")
        || tier.eq_ignore_ascii_case("tier 2")
        || tier.eq_ignore_ascii_case("tier2")
        || tier.eq_ignore_ascii_case("gpu");

    if !is_gpu_tier {
        return 0.0;
    }

    // Critical boundary
    if vram_free_mb <= VRAM_FREE_CRITICAL_MB || gpu_temp_c >= THERMAL_CRITICAL_C {
        return f32::INFINITY;
    }

    // Nominal boundary
    if vram_free_mb > VRAM_FREE_NOMINAL_MIN_MB && gpu_temp_c < THERMAL_NOMINAL_MAX_C {
        return 0.0;
    }

    // Preventive boundary
    let vram_penalty = (1_400.0 - vram_free_mb as f32).max(0.0) / 600.0;
    let temp_penalty = (gpu_temp_c - 75.0).max(0.0) / 7.0;

    BARRIER_LAMBDA * vram_penalty + BARRIER_MU * temp_penalty
}

/// Evaluates the operational zone given temperature, projected temperature, and free VRAM.
pub fn evaluate_operational_zone(
    gpu_temp_c: f32,
    projected_temp_c: f32,
    vram_free_mb: u32,
) -> OperationalZone {
    // Critical: V_free <= 800MB or T_GPU >= 82°C
    if vram_free_mb <= VRAM_FREE_CRITICAL_MB || gpu_temp_c >= THERMAL_CRITICAL_C {
        OperationalZone::Critical
    // Preventive: 800 < V_free <= 1400MB or 75°C <= T_GPU < 82°C or projected to hit >= 82°C in 3s
    } else if vram_free_mb <= VRAM_FREE_NOMINAL_MIN_MB
        || gpu_temp_c >= THERMAL_NOMINAL_MAX_C
        || projected_temp_c >= THERMAL_CRITICAL_C
    {
        OperationalZone::Preventive
    } else {
        OperationalZone::Nominal
    }
}

/// Evaluates operational zone scaling thresholds proportionally to `vram_total_mb`
/// so GPUs of any capacity (or iGPUs) are governed accurately without RTX 2060m constants.
pub fn evaluate_operational_zone_agnostic(
    gpu_temp_c: f32,
    projected_temp_c: f32,
    vram_free_mb: u32,
    vram_total_mb: u32,
) -> OperationalZone {
    if vram_total_mb == 0 {
        return if gpu_temp_c >= THERMAL_CRITICAL_C {
            OperationalZone::Critical
        } else if gpu_temp_c >= THERMAL_NOMINAL_MAX_C || projected_temp_c >= THERMAL_CRITICAL_C {
            OperationalZone::Preventive
        } else {
            OperationalZone::Nominal
        };
    }

    let critical_floor = (vram_total_mb / 8).clamp(400, VRAM_FREE_CRITICAL_MB);
    let nominal_floor = (vram_total_mb / 4).clamp(700, VRAM_FREE_NOMINAL_MIN_MB);

    if vram_free_mb <= critical_floor || gpu_temp_c >= THERMAL_CRITICAL_C {
        OperationalZone::Critical
    } else if vram_free_mb <= nominal_floor
        || gpu_temp_c >= THERMAL_NOMINAL_MAX_C
        || projected_temp_c >= THERMAL_CRITICAL_C
    {
        OperationalZone::Preventive
    } else {
        OperationalZone::Nominal
    }
}

/// Hardware Watchdog managing NVML/DXGI telemetry and EWMA smoothing.
#[derive(Debug)]
pub struct HardwareWatchdog {
    last_temp_c: f32,
    last_sample_time: Instant,
    temp_ewma_rate: f32,
    vram_ewma_mb: f32,
    last_gpu_util_pct: f32,
    current_snapshot: GpuTelemetrySnapshot,
    nvml_available: bool,
    dxgi_gpu_active: bool,
    packed_state: Arc<AtomicU64>,
}

impl HardwareWatchdog {
    /// Creates a new watchdog instance, safely probing NVML and DXGI fallback.
    pub fn new() -> Self {
        let (nvml_available, dxgi_gpu_active, initial_gpu_util_pct, initial_snapshot) =
            Self::probe_universal_safe();
        let packed = Arc::new(AtomicU64::new(Self::pack_state(
            initial_snapshot.vram_allocated_mb,
            initial_snapshot.gpu_temp_c,
            initial_snapshot.operational_zone,
        )));

        Self {
            last_temp_c: initial_snapshot.gpu_temp_c,
            last_sample_time: Instant::now(),
            temp_ewma_rate: 0.0,
            vram_ewma_mb: initial_snapshot.vram_allocated_mb as f32,
            last_gpu_util_pct: initial_gpu_util_pct,
            current_snapshot: initial_snapshot,
            nvml_available,
            dxgi_gpu_active,
            packed_state: packed,
        }
    }

    /// Creates a watchdog with an explicit initial state (ideal for testing and simulation).
    pub fn new_with_initial_state(initial_temp_c: f32, initial_vram_allocated_mb: u32) -> Self {
        let total = RTX_2060M_VRAM_TOTAL_MB;
        let free = total.saturating_sub(initial_vram_allocated_mb);
        let zone = evaluate_operational_zone(initial_temp_c, initial_temp_c, free);
        let barrier = compute_thermodynamic_barrier(initial_temp_c, free, "Tier 1");

        let snapshot = GpuTelemetrySnapshot {
            gpu_name: "NVIDIA GeForce RTX 2060".to_string(),
            cpu_name: query_host_cpu_name(),
            gpu_temp_c: initial_temp_c,
            projected_temp_c: initial_temp_c,
            vram_allocated_mb: initial_vram_allocated_mb,
            vram_free_mb: free,
            vram_total_mb: total,
            fan_speed_pct: 45,
            cpu_fan_rpm: 2100,
            gpu_fan_rpm: 0,
            power_usage_w: 25.0,
            temp_ewma_rate: 0.0,
            vram_ewma_mb: initial_vram_allocated_mb as f32,
            operational_zone: zone,
            barrier_phi: barrier,
        };

        let packed = Arc::new(AtomicU64::new(Self::pack_state(
            initial_vram_allocated_mb,
            initial_temp_c,
            zone,
        )));

        Self {
            last_temp_c: initial_temp_c,
            last_sample_time: Instant::now(),
            temp_ewma_rate: 0.0,
            vram_ewma_mb: initial_vram_allocated_mb as f32,
            last_gpu_util_pct: 0.0,
            current_snapshot: snapshot,
            nvml_available: false,
            dxgi_gpu_active: false,
            packed_state: packed,
        }
    }

    /// Probes NVML first (for NVIDIA thermal/power/VRAM), then falls back to universal DXGI (AMD/Intel).
    fn probe_universal_safe() -> (bool, bool, f32, GpuTelemetrySnapshot) {
        let (nvml_ok, gpu_util_pct, snap) = Self::probe_nvml_safe();
        if nvml_ok {
            return (true, false, gpu_util_pct, snap);
        }
        let gpus = crate::dxgi_probe::enumerate_gpu_adapters();
        let chosen = gpus
            .iter()
            .filter(|g| g.kind == souls_protocol::GpuKind::Dedicated)
            .max_by_key(|g| g.dedicated_vram_mb)
            .or_else(|| {
                gpus.iter()
                    .filter(|g| g.kind == souls_protocol::GpuKind::Integrated)
                    .max_by_key(|g| g.budget_mb.max(g.shared_memory_mb))
            });
        if let Some(gpu) = chosen {
            let total_mb = if gpu.kind == souls_protocol::GpuKind::Dedicated {
                gpu.dedicated_vram_mb as u32
            } else {
                gpu.budget_mb.max(gpu.shared_memory_mb) as u32
            };
            let used_mb = if gpu.kind == souls_protocol::GpuKind::Dedicated {
                gpu.dedicated_used_mb as u32
            } else {
                gpu.shared_used_mb as u32
            };
            let free_mb = total_mb.saturating_sub(used_mb);
            let zone = evaluate_operational_zone_agnostic(45.0, 45.0, free_mb, total_mb);
            if !DXGI_WATCHDOG_INIT_LOGGED.swap(true, Ordering::Relaxed) {
                info!(
                    gpu = %gpu.name,
                    total_mb,
                    free_mb,
                    "DXGI Universal Hardware Watchdog initialized on non-NVML GPU."
                );
            } else {
                debug!(
                    gpu = %gpu.name,
                    total_mb,
                    free_mb,
                    "DXGI Universal Hardware Watchdog initialized on non-NVML GPU."
                );
            }
            return (
                false,
                true,
                0.0,
                GpuTelemetrySnapshot {
                    gpu_name: gpu.name.clone(),
                    cpu_name: query_host_cpu_name(),
                    gpu_temp_c: 0.0,
                    projected_temp_c: 0.0,
                    vram_allocated_mb: used_mb,
                    vram_free_mb: free_mb,
                    vram_total_mb: total_mb,
                    fan_speed_pct: 0,
                    cpu_fan_rpm: 0,
                    gpu_fan_rpm: 0,
                    power_usage_w: 0.0,
                    temp_ewma_rate: 0.0,
                    vram_ewma_mb: used_mb as f32,
                    operational_zone: zone,
                    barrier_phi: 0.0,
                },
            );
        }
        (false, false, 0.0, snap)
    }

    /// Safely attempts to probe NVML without crashing if DLL or device is absent.
    fn probe_nvml_safe() -> (bool, f32, GpuTelemetrySnapshot) {
        // SAFETY: NVML dynamically queries nvml.dll via nvml-wrapper C FFI.
        // We catch errors and fail-soft into synthetic safe metrics.
        match nvml_wrapper::Nvml::init() {
            Ok(nvml) => match nvml.device_by_index(0) {
                Ok(device) => {
                    let gpu_name = device
                        .name()
                        .unwrap_or_else(|_| "NVIDIA GeForce RTX 2060".to_string());
                    let cpu_name = query_host_cpu_name();
                    let temp = device
                        .temperature(nvml_wrapper::enum_wrappers::device::TemperatureSensor::Gpu)
                        .map(|t| t as f32)
                        .unwrap_or(45.0);

                    let mem = device.memory_info().ok();
                    let vram_total_mb = mem
                        .as_ref()
                        .map(|m| (m.total / (1024 * 1024)) as u32)
                        .unwrap_or(0);
                    let vram_free_mb = mem
                        .as_ref()
                        .map(|m| (m.free / (1024 * 1024)) as u32)
                        .unwrap_or(0);
                    let vram_allocated_mb = mem
                        .as_ref()
                        .map(|m| (m.used / (1024 * 1024)) as u32)
                        .unwrap_or(0);

                    let fan = device.fan_speed(0).unwrap_or(0);
                    let (cpu_fan_rpm, gpu_fan_rpm) = query_asus_atkacpi_fans_rpm();
                    let power = device
                        .power_usage()
                        .map(|p| p as f32 / 1000.0)
                        .unwrap_or(15.0);
                    let gpu_util = device
                        .utilization_rates()
                        .map(|u| u.gpu as f32)
                        .unwrap_or(0.0);

                    let (zone, barrier) = if vram_total_mb == 0 {
                        (OperationalZone::Nominal, 0.0)
                    } else {
                        (
                            evaluate_operational_zone(temp, temp, vram_free_mb),
                            compute_thermodynamic_barrier(temp, vram_free_mb, "Tier 1"),
                        )
                    };

                    if !NVML_INIT_LOGGED.swap(true, Ordering::Relaxed) {
                        info!("NVML Hardware Watchdog initialized successfully on dGPU ({gpu_name} / {cpu_name}).");
                    } else {
                        debug!("NVML Hardware Watchdog probed on dGPU ({gpu_name} / {cpu_name}).");
                    }
                    (
                        true,
                        gpu_util,
                        GpuTelemetrySnapshot {
                            gpu_name,
                            cpu_name,
                            gpu_temp_c: temp,
                            projected_temp_c: temp,
                            vram_allocated_mb,
                            vram_free_mb,
                            vram_total_mb,
                            fan_speed_pct: fan,
                            cpu_fan_rpm,
                            gpu_fan_rpm,
                            power_usage_w: power,
                            temp_ewma_rate: 0.0,
                            vram_ewma_mb: vram_allocated_mb as f32,
                            operational_zone: zone,
                            barrier_phi: barrier,
                        },
                    )
                }
                Err(err) => {
                    warn!("NVML device query failed: {}. Entering fail-soft mode.", err);
                    (false, 0.0, GpuTelemetrySnapshot::default())
                }
            },
            Err(err) => {
                warn!(
                    "NVML driver init failed: {}. Host running in CPU/Dev fail-soft mode.",
                    err
                );
                (false, 0.0, GpuTelemetrySnapshot::default())
            }
        }
    }

    /// Manually updates telemetry state with explicit parameters (used for sampling and testing).
    pub fn record_sample(
        &mut self,
        gpu_temp_c: f32,
        vram_allocated_mb: u32,
        vram_total_mb: u32,
        dt_secs: f32,
    ) -> GpuTelemetrySnapshot {
        let dt = if dt_secs > 0.001 { dt_secs } else { 1.0 };
        let delta_t = gpu_temp_c - self.last_temp_c;
        let instant_rate = delta_t / dt;

        // EWMA on thermal rate: EWMA_t = \alpha * (\Delta T / \Delta t) + (1 - \alpha) * EWMA_{t-1}
        self.temp_ewma_rate =
            EWMA_ALPHA * instant_rate + (1.0 - EWMA_ALPHA) * self.temp_ewma_rate;

        // EWMA on VRAM: VRAM_EWMA_t = \alpha * V_t + (1 - \alpha) * VRAM_EWMA_{t-1}
        self.vram_ewma_mb =
            EWMA_ALPHA * (vram_allocated_mb as f32) + (1.0 - EWMA_ALPHA) * self.vram_ewma_mb;

        // Projected temperature in next 3 seconds
        let projected_temp_c = gpu_temp_c + (3.0 * self.temp_ewma_rate);

        let vram_free_mb = vram_total_mb.saturating_sub(vram_allocated_mb);
        let (zone, barrier) = if vram_total_mb == 0 {
            (OperationalZone::Nominal, 0.0)
        } else {
            let z = evaluate_operational_zone_agnostic(
                gpu_temp_c,
                projected_temp_c,
                vram_free_mb,
                vram_total_mb,
            );
            let b = compute_thermodynamic_barrier(gpu_temp_c, vram_free_mb, "Tier 1");
            (z, b)
        };

        self.last_temp_c = gpu_temp_c;
        self.last_sample_time = Instant::now();

        let snapshot = GpuTelemetrySnapshot {
            gpu_name: self.current_snapshot.gpu_name.clone(),
            cpu_name: self.current_snapshot.cpu_name.clone(),
            gpu_temp_c,
            projected_temp_c,
            vram_allocated_mb,
            vram_free_mb,
            vram_total_mb,
            fan_speed_pct: self.current_snapshot.fan_speed_pct,
            cpu_fan_rpm: self.current_snapshot.cpu_fan_rpm,
            gpu_fan_rpm: self.current_snapshot.gpu_fan_rpm,
            power_usage_w: self.current_snapshot.power_usage_w,
            temp_ewma_rate: self.temp_ewma_rate,
            vram_ewma_mb: self.vram_ewma_mb,
            operational_zone: zone,
            barrier_phi: barrier,
        };

        self.current_snapshot = snapshot.clone();

        let packed = Self::pack_state(vram_allocated_mb, gpu_temp_c, zone);
        self.packed_state.store(packed, Ordering::Release);

        snapshot
    }

    /// Performs one sampling tick using live NVML if available, or maintains healthy state.
    pub fn sample_once(&mut self) -> GpuTelemetrySnapshot {
        let (cpu_rpm, gpu_rpm) = query_asus_atkacpi_fans_rpm();
        self.current_snapshot.cpu_fan_rpm = cpu_rpm;
        self.current_snapshot.gpu_fan_rpm = gpu_rpm;

        if self.nvml_available {
            // SAFETY: Safe dynamic FFI query on already validated NVML runtime.
            if let Ok(nvml) = nvml_wrapper::Nvml::init() {
                if let Ok(device) = nvml.device_by_index(0) {
                    if let Ok(name) = device.name() {
                        self.current_snapshot.gpu_name = name;
                    }
                    let temp = device
                        .temperature(nvml_wrapper::enum_wrappers::device::TemperatureSensor::Gpu)
                        .map(|t| t as f32)
                        .unwrap_or(self.last_temp_c);

                    let mem = device.memory_info().ok();
                    let vram_total_mb = mem
                        .as_ref()
                        .map(|m| (m.total / (1024 * 1024)) as u32)
                        .unwrap_or(self.current_snapshot.vram_total_mb);
                    let vram_allocated_mb = mem
                        .as_ref()
                        .map(|m| (m.used / (1024 * 1024)) as u32)
                        .unwrap_or(self.current_snapshot.vram_allocated_mb);

                    self.current_snapshot.fan_speed_pct = device.fan_speed(0).unwrap_or(0);
                    self.current_snapshot.power_usage_w = device
                        .power_usage()
                        .map(|p| p as f32 / 1000.0)
                        .unwrap_or(self.current_snapshot.power_usage_w);
                    if let Ok(util) = device.utilization_rates() {
                        self.last_gpu_util_pct = util.gpu as f32;
                    }

                    let dt = self.last_sample_time.elapsed().as_secs_f32();
                    return self.record_sample(temp, vram_allocated_mb, vram_total_mb, dt);
                }
            }
        }

        if self.dxgi_gpu_active {
            let gpus = crate::dxgi_probe::enumerate_gpu_adapters();
            if let Some(gpu) = gpus
                .iter()
                .find(|g| g.name == self.current_snapshot.gpu_name)
                .or_else(|| gpus.first())
            {
                let total_mb = if gpu.kind == souls_protocol::GpuKind::Dedicated {
                    gpu.dedicated_vram_mb as u32
                } else {
                    gpu.budget_mb.max(gpu.shared_memory_mb) as u32
                };
                let used_mb = if gpu.kind == souls_protocol::GpuKind::Dedicated {
                    gpu.dedicated_used_mb as u32
                } else {
                    gpu.shared_used_mb as u32
                };
                let dt = self.last_sample_time.elapsed().as_secs_f32();
                return self.record_sample(0.0, used_mb, total_mb, dt);
            }
        }

        // Fail-soft mode: maintain last known or default snapshot
        let dt = self.last_sample_time.elapsed().as_secs_f32();
        self.record_sample(
            self.current_snapshot.gpu_temp_c,
            self.current_snapshot.vram_allocated_mb,
            self.current_snapshot.vram_total_mb,
            dt,
        )
    }

    /// Returns the most recent telemetry snapshot.
    pub fn snapshot(&self) -> GpuTelemetrySnapshot {
        self.current_snapshot.clone()
    }

    /// Returns the most recent GPU core utilization percentage `[0.0, 100.0]`.
    #[must_use]
    pub fn gpu_utilization_pct(&self) -> f32 {
        self.last_gpu_util_pct
    }

    /// Checks if Tier 1 local GPU inference is safe to run.
    pub fn is_gpu_safe(&self) -> bool {
        self.current_snapshot.vram_total_mb > 0
            && self.current_snapshot.operational_zone != OperationalZone::Critical
            && !self.current_snapshot.barrier_phi.is_infinite()
    }

    /// Compacts critical metrics into a single atomic u64 for O(1) lock-free querying.
    #[inline]
    fn pack_state(vram_mb: u32, gpu_temp_c: f32, zone: OperationalZone) -> u64 {
        let vram_part = (vram_mb as u64) & 0xFFFFF; // 20 bits
        let temp_part = (((gpu_temp_c * 2.0).clamp(0.0, 1023.0)) as u64) & 0x3FF; // 10 bits
        let zone_part = match zone {
            OperationalZone::Nominal => 0u64,
            OperationalZone::Preventive => 1u64,
            OperationalZone::Critical => 2u64,
        };

        vram_part | (temp_part << 20) | (zone_part << 30)
    }

    /// Retrieves the lock-free shared atomic state handle.
    pub fn shared_state(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.packed_state)
    }
}

impl Default for HardwareWatchdog {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_thermodynamic_barrier_nominal() {
        // Free VRAM > 1400MB and Temp < 75°C -> Barrier is exactly 0.0
        let phi = compute_thermodynamic_barrier(68.0, 2_500, "Tier 1");
        assert_eq!(phi, 0.0);
    }

    #[test]
    fn test_thermodynamic_barrier_preventive() {
        // Free VRAM = 1000MB, Temp = 78°C -> In preventive zone
        let phi = compute_thermodynamic_barrier(78.0, 1_000, "Tier 1");
        assert!(phi > 0.0);
        assert!(!phi.is_infinite());

        // Exact calculation:
        // lambda = 2.5, vram_penalty = (1400 - 1000) / 600 = 400/600 = 0.6666...
        // mu = 1.8, temp_penalty = (78 - 75) / 7 = 3/7 = 0.42857...
        // expected = 2.5 * (400/600) + 1.8 * (3/7) = 1.6666 + 0.7714 = 2.438
        let expected = 2.5 * (400.0 / 600.0) + 1.8 * (3.0 / 7.0);
        assert!((phi - expected).abs() < 0.01);
    }

    #[test]
    fn test_thermodynamic_barrier_critical() {
        // Free VRAM <= 800MB -> Barrier is infinity
        let phi_vram = compute_thermodynamic_barrier(70.0, 800, "Tier 1");
        assert!(phi_vram.is_infinite());

        // Temp >= 82°C -> Barrier is infinity
        let phi_temp = compute_thermodynamic_barrier(82.5, 2_000, "Tier 1");
        assert!(phi_temp.is_infinite());
    }

    #[test]
    fn test_thermodynamic_barrier_non_gpu_tier() {
        // CPU tiers have zero barrier regardless of GPU state
        let phi = compute_thermodynamic_barrier(85.0, 400, "Tier 0");
        assert_eq!(phi, 0.0);

        let phi_cloud = compute_thermodynamic_barrier(88.0, 200, "Tier 3");
        assert_eq!(phi_cloud, 0.0);
    }

    #[test]
    fn test_ewma_vram_and_temperature_prediction() {
        let mut watchdog = HardwareWatchdog::new_with_initial_state(70.0, 2_000);

        // Simulate consecutive 1-second ticks of rising temperature and VRAM usage
        let s1 = watchdog.record_sample(70.0, 2_000, 6_144, 1.0);
        assert_eq!(s1.operational_zone, OperationalZone::Nominal);

        let s2 = watchdog.record_sample(73.0, 3_000, 6_144, 1.0);
        assert!(s2.temp_ewma_rate > 0.0);
        assert!(s2.vram_ewma_mb > 2_000.0);

        let s3 = watchdog.record_sample(76.0, 4_500, 6_144, 1.0);
        // Free VRAM = 6144 - 4500 = 1644, but temp is 76°C >= 75°C -> Preventive
        assert_eq!(s3.operational_zone, OperationalZone::Preventive);

        // Heavy sudden surge: temp reaches 82.5 and free VRAM drops to 644MB <= 800MB -> Critical
        let s4 = watchdog.record_sample(82.5, 5_500, 6_144, 1.0);
        // Free VRAM = 644MB <= 800MB -> Critical
        assert_eq!(s4.operational_zone, OperationalZone::Critical);
        assert!(s4.barrier_phi.is_infinite());
        assert!(!watchdog.is_gpu_safe());
    }

    #[test]
    fn test_fail_soft_when_nvml_unavailable() {
        let mut watchdog = HardwareWatchdog::new();
        // Force fail-soft
        watchdog.nvml_available = false;
        watchdog.dxgi_gpu_active = false;
        watchdog.current_snapshot = GpuTelemetrySnapshot::default();

        let snapshot = watchdog.sample_once();
        assert_eq!(snapshot.gpu_name, "CPU Host Mode (Sem dGPU NVIDIA)");
        assert_eq!(snapshot.vram_total_mb, 0);
        assert_eq!(snapshot.vram_free_mb, 0);
        assert_eq!(snapshot.vram_allocated_mb, 0);
        assert!(!watchdog.is_gpu_safe());
    }

    #[test]
    fn test_simulated_rtx2060m_snapshot() {
        let snapshot = simulated_rtx2060m_snapshot();
        assert_eq!(snapshot.gpu_name, "NVIDIA GeForce RTX 2060");
        assert_eq!(snapshot.vram_total_mb, RTX_2060M_VRAM_TOTAL_MB);
        assert_eq!(snapshot.vram_total_mb, 6_144);
        assert_eq!(snapshot.vram_free_mb, 5_294);
        assert_eq!(snapshot.vram_allocated_mb, 850);
        assert!(snapshot.vram_total_mb >= 5_000);
        assert!(snapshot.vram_free_mb > 0);
    }

    #[test]
    fn test_current_process_ram_mb_returns_positive_working_set() {
        let ram_mb = current_process_ram_mb();
        assert!(ram_mb > 1.0, "expected positive process RAM working set, got {ram_mb}");
    }

    #[test]
    fn test_compute_idle_seconds_handles_normal_and_32bit_rollover() {
        // Normal delta: 25_500ms - 5_000ms = 20s
        assert_eq!(compute_idle_seconds_from_ticks(25_500, 5_000), 20);
        // 32-bit rollover: (u32::MAX -> 0) + 5_000 - (u32::MAX - 2_999) = 8_000ms = 8s
        assert_eq!(
            compute_idle_seconds_from_ticks(5_000, u32::MAX - 2_999),
            8
        );
        // Uptime past 49.7 days (`1u64 << 32`): lower 32 bits match Win32 LASTINPUTINFO::dwTime
        assert_eq!(
            compute_idle_seconds_from_ticks((1u64 << 32) + 12_500, 2_500),
            10
        );
    }

    #[test]
    fn test_get_idle_seconds_smoke_bounded() {
        let idle = get_idle_seconds();
        // 32-bit millisecond wraparound is ~49.71 days (~4_294_967s).
        assert!(
            idle < 4_300_000,
            "idle seconds exceeded 32-bit millisecond domain: {idle}"
        );
    }

    #[test]
    fn test_query_system_ram_mb_returns_consistent_bounds() {
        let (total_mb, avail_mb) = query_system_ram_mb();
        assert!(total_mb > 0, "expected positive total RAM, got {total_mb}");
        assert!(
            avail_mb <= total_mb,
            "available RAM ({avail_mb}) exceeded total ({total_mb})"
        );
    }

    #[test]
    fn test_host_cpu_load_sampler_delta_and_ema() {
        // Win32 FILETIME: kernel ALREADY includes idle.
        // d_idle = 700, d_kernel = 900, d_user = 100 => total = 1000, busy = 300 => 30.0%
        let pct = compute_cpu_delta_pct((1000, 2000, 500), (1700, 2900, 600));
        assert!((pct - 30.0).abs() < 1e-4, "expected 30.0%, got {pct}");

        let mut sampler = HostCpuLoadSampler::new();
        let (inst, ema) = sampler.record_ticks_for_test((1000, 2000, 500), (1700, 2900, 600));
        assert!((inst - 30.0).abs() < 1e-4);
        assert!((ema - 9.0).abs() < 1e-4);
    }
}
