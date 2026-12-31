//! Universal Windows 11 Hardware Probe (`v0.9.7` / `ADR-038`).
//!
//! Enumerates all GPUs (NVIDIA, AMD, Intel dedicated & integrated) via native DXGI
//! (`LoadLibraryW("dxgi.dll")` + minimal COM ABI vtable using `windows-sys = "0.61"`),
//! with Windows Registry fallback, informative NPU detection, disk space probing via
//! `GetDiskFreeSpaceExW`, and pure `HardwareTier` classification.

use std::path::Path;

use souls_protocol::{
    ComputeBackend, DiskSpaceInfoDto, GpuAdapterInfoDto, GpuKind, GpuVendor, HardwareTier,
    HardwareTierPolicyDto, NpuInfoDto,
};

const BYTES_PER_MB: u64 = 1024 * 1024;
const BYTES_PER_GB: f64 = 1024.0 * 1024.0 * 1024.0;
const MIN_SPEC_RAM_MB: u64 = 15_360; // Allows 16 GB nominal minus firmware/iGPU carveout
const MIN_SPEC_DISK_BYTES: u64 = 15 * 1024 * 1024 * 1024;
const MOE_HYBRID_MIN_RAM_MB: u64 = 24_576;

/// Classifies a GPU adapter as Dedicated vs Integrated using VRAM and vendor/name heuristics.
#[must_use]
pub fn classify_gpu_kind(name: &str, vendor: GpuVendor, dedicated_vram_mb: u64, shared_memory_mb: u64) -> GpuKind {
    let lower = name.to_ascii_lowercase();
    if lower.contains("microsoft basic render") || lower.contains("vmware") || lower.contains("hyper-v") {
        return GpuKind::Virtual;
    }
    if dedicated_vram_mb >= 1024 {
        return GpuKind::Dedicated;
    }
    if dedicated_vram_mb >= 512
        && matches!(vendor, GpuVendor::Nvidia | GpuVendor::Amd)
        && !lower.contains("radeon(tm) graphics")
        && !lower.contains("vega")
        && !lower.contains("uhd")
        && !lower.contains("iris")
    {
        return GpuKind::Dedicated;
    }
    if shared_memory_mb >= 2048 || lower.contains("uhd") || lower.contains("iris") || lower.contains("radeon(tm) graphics") || lower.contains("vega") {
        return GpuKind::Integrated;
    }
    if dedicated_vram_mb > 0 {
        GpuKind::Dedicated
    } else {
        GpuKind::Unknown
    }
}

/// Recommends the best local compute backend for a single adapter.
#[must_use]
pub fn recommend_backend_for_adapter(
    vendor: GpuVendor,
    kind: GpuKind,
    dedicated_vram_mb: u64,
    shared_memory_mb: u64,
    budget_mb: u64,
) -> ComputeBackend {
    match kind {
        GpuKind::Dedicated => match vendor {
            GpuVendor::Nvidia => ComputeBackend::Cuda,
            GpuVendor::Amd | GpuVendor::Intel | GpuVendor::Unknown => {
                if dedicated_vram_mb >= 2048 {
                    ComputeBackend::Vulkan
                } else {
                    ComputeBackend::CpuAvx2
                }
            }
        },
        GpuKind::Integrated => {
            let effective = budget_mb.max(shared_memory_mb);
            if effective >= 4096 {
                ComputeBackend::Vulkan
            } else {
                ComputeBackend::CpuAvx2
            }
        }
        GpuKind::Virtual | GpuKind::Unknown => ComputeBackend::CpuAvx2,
    }
}

/// Pure classifier deriving the canonical `HardwareTier` and inference policy from host resources.
#[must_use]
pub fn classify_hardware_tier(
    gpus: &[GpuAdapterInfoDto],
    host_ram_total_mb: u64,
    has_avx2: bool,
    disk_free_bytes: u64,
) -> HardwareTierPolicyDto {
    let meets_minimum_spec =
        host_ram_total_mb >= MIN_SPEC_RAM_MB && has_avx2 && disk_free_bytes >= MIN_SPEC_DISK_BYTES;
    let supports_moe_hybrid_offload = host_ram_total_mb >= MOE_HYBRID_MIN_RAM_MB;

    let minimum_spec_warning_ptbr = if meets_minimum_spec {
        None
    } else {
        let mut reasons = Vec::new();
        if host_ram_total_mb < MIN_SPEC_RAM_MB {
            reasons.push(format!(
                "memória RAM ({:.1} GB) abaixo do recomendado (16 GB)",
                host_ram_total_mb as f64 / 1024.0
            ));
        }
        if !has_avx2 {
            reasons.push("processador sem instruções AVX2".to_string());
        }
        if disk_free_bytes < MIN_SPEC_DISK_BYTES {
            reasons.push(format!(
                "espaço livre em disco ({:.1} GB) abaixo de 15 GB",
                disk_free_bytes as f64 / BYTES_PER_GB
            ));
        }
        Some(format!(
            "Seu computador está abaixo do mínimo ideal ({}). O modo Ultraleve (modelos 0.5B–1.7B) ou modelos na nuvem continuam funcionando.",
            reasons.join("; ")
        ))
    };

    let best_dedicated = gpus
        .iter()
        .filter(|g| g.kind == GpuKind::Dedicated)
        .max_by_key(|g| g.dedicated_vram_mb);

    if let Some(dgpu) = best_dedicated {
        let total = dgpu.dedicated_vram_mb;
        let wddm_reserve = 850.max((total as f64 * 0.12) as u64);
        let usable = total.saturating_sub(wddm_reserve);
        let backend = dgpu.recommended_backend;

        if usable >= 14_336 {
            return HardwareTierPolicyDto {
                tier: HardwareTier::DedicatedHigh,
                tier_label_ptbr: "GPU Dedicada Topo de Linha (16 GB+)".to_string(),
                recommended_backend: backend,
                recommended_quant: "Q5_K_M / Q4_K_M".to_string(),
                default_ngl: 99,
                max_context_tokens: 32_768,
                safe_memory_ceiling_mb: usable,
                meets_minimum_spec,
                minimum_spec_warning_ptbr,
                supports_moe_hybrid_offload,
                human_summary_ptbr: format!(
                    "Sua placa {} ({:.1} GB VRAM úteis) roda modelos de 14B+ com folga e contexto longo.",
                    dgpu.name,
                    usable as f64 / 1024.0
                ),
            };
        }
        if usable >= 7_168 {
            return HardwareTierPolicyDto {
                tier: HardwareTier::DedicatedMid,
                tier_label_ptbr: "GPU Dedicada Intermediária (8–12 GB)".to_string(),
                recommended_backend: backend,
                recommended_quant: "Q4_K_M".to_string(),
                default_ngl: 99,
                max_context_tokens: 24_576,
                safe_memory_ceiling_mb: usable,
                meets_minimum_spec,
                minimum_spec_warning_ptbr,
                supports_moe_hybrid_offload,
                human_summary_ptbr: format!(
                    "Sua placa {} ({:.1} GB VRAM úteis) roda modelos de 7B–8B com alta fluidez.",
                    dgpu.name,
                    usable as f64 / 1024.0
                ),
            };
        }
        if usable >= 3_584 {
            return HardwareTierPolicyDto {
                tier: HardwareTier::DedicatedEntry,
                tier_label_ptbr: "GPU Dedicada de Entrada (4–6 GB)".to_string(),
                recommended_backend: backend,
                recommended_quant: "Q4_K_M".to_string(),
                default_ngl: 99,
                max_context_tokens: 16_384,
                safe_memory_ceiling_mb: usable,
                meets_minimum_spec,
                minimum_spec_warning_ptbr,
                supports_moe_hybrid_offload,
                human_summary_ptbr: format!(
                    "Sua placa {} ({:.1} GB VRAM úteis) é ideal para modelos rápidos de 3B–4B em PT-BR.",
                    dgpu.name,
                    usable as f64 / 1024.0
                ),
            };
        }
    }

    let best_igpu = gpus
        .iter()
        .filter(|g| g.kind == GpuKind::Integrated)
        .max_by_key(|g| g.budget_mb.max(g.shared_memory_mb));

    if let Some(igpu) = best_igpu {
        let shared = igpu.budget_mb.max(igpu.shared_memory_mb);
        if shared >= 4096 && host_ram_total_mb >= MIN_SPEC_RAM_MB {
            let safe_ceiling = (shared.min(host_ram_total_mb / 2)).saturating_sub(512);
            return HardwareTierPolicyDto {
                tier: HardwareTier::IntegratedGpu,
                tier_label_ptbr: "GPU Integrada / Memória Compartilhada (Vulkan)".to_string(),
                recommended_backend: ComputeBackend::Vulkan,
                recommended_quant: "Q4_K_M".to_string(),
                default_ngl: 24,
                max_context_tokens: 8_192,
                safe_memory_ceiling_mb: safe_ceiling,
                meets_minimum_spec,
                minimum_spec_warning_ptbr,
                supports_moe_hybrid_offload,
                human_summary_ptbr: format!(
                    "Sua placa integrada {} usa até {:.1} GB de memória compartilhada via Vulkan para acelerar respostas locais.",
                    igpu.name,
                    safe_ceiling as f64 / 1024.0
                ),
            };
        }
    }

    let cpu_backend = if has_avx2 {
        ComputeBackend::CpuAvx2
    } else {
        ComputeBackend::CpuScalar
    };
    let cpu_safe_ceiling = host_ram_total_mb.saturating_sub(4_096).max(2_048);
    let max_ctx = if meets_minimum_spec { 8_192 } else { 4_096 };
    let label = if meets_minimum_spec {
        "Modo Processador (CPU 16 GB+)".to_string()
    } else {
        "Modo Ultraleve (CPU < 16 GB)".to_string()
    };
    let summary = if meets_minimum_spec {
        format!(
            "Execução 100% no processador com {:.1} GB de RAM total e aceleração AVX2.",
            host_ram_total_mb as f64 / 1024.0
        )
    } else {
        "Modo compacto otimizado para hardware enxuto (modelos 0.5B–1.7B locais ou nuvem).".to_string()
    };

    HardwareTierPolicyDto {
        tier: HardwareTier::CpuOnly,
        tier_label_ptbr: label,
        recommended_backend: cpu_backend,
        recommended_quant: "Q4_K_M".to_string(),
        default_ngl: 0,
        max_context_tokens: max_ctx,
        safe_memory_ceiling_mb: cpu_safe_ceiling,
        meets_minimum_spec,
        minimum_spec_warning_ptbr,
        supports_moe_hybrid_offload,
        human_summary_ptbr: summary,
    }
}

/// Enumerates physical GPU adapters via native Windows DXGI (`dxgi.dll`) with Registry fallback.
#[cfg(windows)]
pub fn enumerate_gpu_adapters() -> Vec<GpuAdapterInfoDto> {
    let dxgi_gpus = enumerate_gpu_adapters_dxgi();
    if !dxgi_gpus.is_empty() {
        return dxgi_gpus;
    }
    enumerate_gpu_adapters_registry()
}

#[cfg(not(windows))]
pub fn enumerate_gpu_adapters() -> Vec<GpuAdapterInfoDto> {
    Vec::new()
}

#[cfg(windows)]
fn enumerate_gpu_adapters_dxgi() -> Vec<GpuAdapterInfoDto> {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Luid {
        low_part: u32,
        high_part: i32,
    }

    #[repr(C)]
    struct DxgiAdapterDesc1 {
        description: [u16; 128],
        vendor_id: u32,
        device_id: u32,
        sub_sys_id: u32,
        revision: u32,
        dedicated_video_memory: usize,
        dedicated_system_memory: usize,
        shared_system_memory: usize,
        adapter_luid: Luid,
        flags: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct DxgiQueryVideoMemoryInfo {
        budget: u64,
        current_usage: u64,
        available_for_reservation: u64,
        current_reservation: u64,
    }

    #[repr(C)]
    struct IUnknownVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
    }

    #[repr(C)]
    struct IDXGIFactory1Vtbl {
        unknown: IUnknownVtbl,
        _set_private_data: *const c_void,
        _set_private_data_interface: *const c_void,
        _get_private_data: *const c_void,
        _get_parent: *const c_void,
        _enum_adapters: *const c_void,
        _make_window_association: *const c_void,
        _get_window_association: *const c_void,
        _create_swap_chain: *const c_void,
        _create_software_adapter: *const c_void,
        enum_adapters1: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32,
        _is_current: *const c_void,
    }

    #[repr(C)]
    struct IDXGIAdapter1Vtbl {
        unknown: IUnknownVtbl,
        _set_private_data: *const c_void,
        _set_private_data_interface: *const c_void,
        _get_private_data: *const c_void,
        _get_parent: *const c_void,
        _enum_outputs: *const c_void,
        _get_desc: *const c_void,
        _check_interface_support: *const c_void,
        get_desc1: unsafe extern "system" fn(*mut c_void, *mut DxgiAdapterDesc1) -> i32,
    }

    #[repr(C)]
    struct IDXGIAdapter3Vtbl {
        adapter1: IDXGIAdapter1Vtbl,
        _get_desc2: *const c_void,
        _reg_teardown: *const c_void,
        _unreg_teardown: *const c_void,
        query_video_memory_info:
            unsafe extern "system" fn(*mut c_void, u32, u32, *mut DxgiQueryVideoMemoryInfo) -> i32,
    }

    struct DllGuard(HMODULE);
    impl Drop for DllGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is a valid HMODULE loaded via `LoadLibraryW("dxgi.dll")`.
                unsafe { FreeLibrary(self.0) };
            }
        }
    }

    struct ComPtr(*mut c_void);
    impl Drop for ComPtr {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Every COM interface starts with `IUnknownVtbl` whose slot 2 is `Release`.
                unsafe {
                    let vtbl = *(self.0 as *const *const IUnknownVtbl);
                    ((*vtbl).release)(self.0);
                }
            }
        }
    }

    const IID_IDXGI_FACTORY1: Guid = Guid {
        data1: 0x770aae78,
        data2: 0xf26f,
        data3: 0x4dba,
        data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
    };
    const IID_IDXGI_ADAPTER3: Guid = Guid {
        data1: 0x645967a4,
        data2: 0x1392,
        data3: 0x4310,
        data4: [0xa7, 0x98, 0x80, 0x53, 0xce, 0x3e, 0x93, 0xfd],
    };
    const DXGI_ADAPTER_FLAG_SOFTWARE: u32 = 2;

    let dll_name: Vec<u16> = "dxgi.dll\0".encode_utf16().collect();
    // SAFETY: Loading standard Windows system DLL `dxgi.dll`.
    let module = unsafe { LoadLibraryW(dll_name.as_ptr()) };
    if module.is_null() {
        return Vec::new();
    }
    let _dll = DllGuard(module);

    // SAFETY: Resolving `CreateDXGIFactory1` exported by `dxgi.dll`.
    let proc = unsafe { GetProcAddress(module, c"CreateDXGIFactory1".as_ptr().cast()) };
    let Some(proc_fn) = proc else {
        return Vec::new();
    };
    type CreateFactory1Fn = unsafe extern "system" fn(*const Guid, *mut *mut c_void) -> i32;
    // SAFETY: `CreateDXGIFactory1` matches the standard DXGI 1.1 ABI signature.
    let create_factory: CreateFactory1Fn = unsafe { std::mem::transmute(proc_fn) };

    let mut factory_raw: *mut c_void = std::ptr::null_mut();
    // SAFETY: Creating `IDXGIFactory1` with a valid out-pointer.
    let hr = unsafe { create_factory(&IID_IDXGI_FACTORY1, &mut factory_raw) };
    if hr < 0 || factory_raw.is_null() {
        return Vec::new();
    }
    let factory = ComPtr(factory_raw);

    let mut adapters = Vec::new();
    for idx in 0..16u32 {
        let mut adapter_raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: Calling `IDXGIFactory1::EnumAdapters1` on a valid factory COM object.
        let enum_hr = unsafe {
            let vtbl = *(factory.0 as *const *const IDXGIFactory1Vtbl);
            ((*vtbl).enum_adapters1)(factory.0, idx, &mut adapter_raw)
        };
        if enum_hr < 0 || adapter_raw.is_null() {
            break;
        }
        let adapter = ComPtr(adapter_raw);

        // SAFETY: `DxgiAdapterDesc1` is a `#[repr(C)]` plain-old-data COM struct (integers and
        // UTF-16 array); all-zero bits form a valid initial value before `GetDesc1` writes it.
        let mut desc: DxgiAdapterDesc1 = unsafe { std::mem::zeroed() };
        // SAFETY: Calling `IDXGIAdapter1::GetDesc1` with a zero-initialized `DxgiAdapterDesc1`.
        let desc_hr = unsafe {
            let vtbl = *(adapter.0 as *const *const IDXGIAdapter1Vtbl);
            ((*vtbl).get_desc1)(adapter.0, &mut desc)
        };
        if desc_hr < 0 {
            continue;
        }

        if (desc.flags & DXGI_ADAPTER_FLAG_SOFTWARE) != 0 || desc.vendor_id == 0x1414 {
            continue;
        }

        let end_utf16 = desc
            .description
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(desc.description.len());
        let name = String::from_utf16_lossy(&desc.description[..end_utf16])
            .trim()
            .to_string();
        let vendor = GpuVendor::from_vendor_id(desc.vendor_id);
        let dedicated_vram_mb = (desc.dedicated_video_memory as u64) / BYTES_PER_MB;
        let shared_memory_mb = (desc.shared_system_memory as u64) / BYTES_PER_MB;

        let mut dedicated_used_mb = 0u64;
        let mut shared_used_mb = 0u64;
        let mut budget_mb = dedicated_vram_mb;

        let mut adapter3_raw: *mut c_void = std::ptr::null_mut();
        // SAFETY: Querying optional `IDXGIAdapter3` interface for WDDM 2.0+ video memory budget.
        let qi_hr = unsafe {
            let vtbl = *(adapter.0 as *const *const IUnknownVtbl);
            ((*vtbl).query_interface)(adapter.0, &IID_IDXGI_ADAPTER3, &mut adapter3_raw)
        };
        if qi_hr >= 0 && !adapter3_raw.is_null() {
            let adapter3 = ComPtr(adapter3_raw);
            let mut local_info = DxgiQueryVideoMemoryInfo::default();
            let mut nonlocal_info = DxgiQueryVideoMemoryInfo::default();
            // SAFETY: Calling `IDXGIAdapter3::QueryVideoMemoryInfo` for Local (0) and NonLocal (1).
            unsafe {
                let vtbl = *(adapter3.0 as *const *const IDXGIAdapter3Vtbl);
                if ((*vtbl).query_video_memory_info)(adapter3.0, 0, 0, &mut local_info) >= 0 {
                    dedicated_used_mb = local_info.current_usage / BYTES_PER_MB;
                    if local_info.budget > 0 {
                        budget_mb = local_info.budget / BYTES_PER_MB;
                    }
                }
                if ((*vtbl).query_video_memory_info)(adapter3.0, 0, 1, &mut nonlocal_info) >= 0 {
                    shared_used_mb = nonlocal_info.current_usage / BYTES_PER_MB;
                    if dedicated_vram_mb < 1024 && nonlocal_info.budget > 0 {
                        budget_mb = nonlocal_info.budget / BYTES_PER_MB;
                    }
                }
            }
        }

        let kind = classify_gpu_kind(&name, vendor, dedicated_vram_mb, shared_memory_mb);
        let recommended_backend =
            recommend_backend_for_adapter(vendor, kind, dedicated_vram_mb, shared_memory_mb, budget_mb);

        adapters.push(GpuAdapterInfoDto {
            name,
            vendor,
            vendor_id: desc.vendor_id,
            device_id: desc.device_id,
            kind,
            dedicated_vram_mb,
            shared_memory_mb,
            dedicated_used_mb,
            shared_used_mb,
            budget_mb,
            luid_low: desc.adapter_luid.low_part,
            luid_high: desc.adapter_luid.high_part,
            recommended_backend,
            detection_source: "dxgi".to_string(),
        });
    }

    adapters
}

#[cfg(windows)]
fn enumerate_gpu_adapters_registry() -> Vec<GpuAdapterInfoDto> {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_LOCAL_MACHINE, KEY_READ, REG_BINARY,
        REG_DWORD, REG_QWORD, REG_SZ,
    };

    let mut out = Vec::new();
    for idx in 0..8u32 {
        let subkey = format!(
            "SYSTEM\\CurrentControlSet\\Control\\Class\\{{4d36e968-e325-11ce-bfc1-08002be10318}}\\{idx:04}\0"
        );
        let subkey_w: Vec<u16> = subkey.encode_utf16().collect();
        let mut hkey = std::ptr::null_mut();
        // SAFETY: Reading standard Windows display class Registry subkey read-only.
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                subkey_w.as_ptr(),
                0,
                KEY_READ,
                &mut hkey,
            )
        };
        if status != 0 || hkey.is_null() {
            continue;
        }

        let desc_name = read_reg_sz(hkey, "DriverDesc");
        let Some(name) = desc_name.filter(|s| !s.is_empty()) else {
            // SAFETY: Closing opened Registry handle.
            unsafe { RegCloseKey(hkey) };
            continue;
        };
        let provider = read_reg_sz(hkey, "ProviderName").unwrap_or_default();
        let mem_qword = read_reg_qword_or_mem(hkey, "HardwareInformation.qwMemorySize");
        let mem_dword = if mem_qword == 0 {
            read_reg_qword_or_mem(hkey, "HardwareInformation.MemorySize")
        } else {
            mem_qword
        };

        // SAFETY: Closing opened Registry handle.
        unsafe { RegCloseKey(hkey) };

        let lower = format!("{name} {provider}").to_ascii_lowercase();
        let (vendor, vendor_id) = if lower.contains("nvidia") || lower.contains("geforce") {
            (GpuVendor::Nvidia, 0x10DE)
        } else if lower.contains("amd") || lower.contains("radeon") {
            (GpuVendor::Amd, 0x1002)
        } else if lower.contains("intel") {
            (GpuVendor::Intel, 0x8086)
        } else {
            (GpuVendor::Unknown, 0)
        };

        // Note: Intel UHD reports 1024 MB synthetic `MemorySize` in Registry; never treat as dedicated.
        let raw_mb = mem_dword / BYTES_PER_MB;
        let is_igpu_name =
            lower.contains("uhd") || lower.contains("iris") || lower.contains("radeon(tm) graphics");
        let (dedicated_vram_mb, shared_memory_mb) = if is_igpu_name || mem_qword == 0 {
            (0, raw_mb.max(4096))
        } else {
            (raw_mb, 0)
        };

        let kind = classify_gpu_kind(&name, vendor, dedicated_vram_mb, shared_memory_mb);
        let recommended_backend = recommend_backend_for_adapter(
            vendor,
            kind,
            dedicated_vram_mb,
            shared_memory_mb,
            dedicated_vram_mb.max(shared_memory_mb),
        );

        out.push(GpuAdapterInfoDto {
            name,
            vendor,
            vendor_id,
            device_id: 0,
            kind,
            dedicated_vram_mb,
            shared_memory_mb,
            dedicated_used_mb: 0,
            shared_used_mb: 0,
            budget_mb: dedicated_vram_mb.max(shared_memory_mb),
            luid_low: 0,
            luid_high: 0,
            recommended_backend,
            detection_source: "registry".to_string(),
        });
    }

    fn read_reg_sz(hkey: windows_sys::Win32::System::Registry::HKEY, value_name: &str) -> Option<String> {
        let val_w: Vec<u16> = format!("{value_name}\0").encode_utf16().collect();
        let mut kind = 0u32;
        let mut buf = vec![0u16; 256];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: Querying fixed-size UTF-16 buffer from open Registry key.
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                val_w.as_ptr(),
                std::ptr::null_mut(),
                &mut kind,
                buf.as_mut_ptr() as *mut u8,
                &mut size,
            )
        };
        if rc == 0 && kind == REG_SZ {
            let chars = (size as usize / 2).min(buf.len());
            let trimmed = String::from_utf16_lossy(&buf[..chars])
                .trim_end_matches('\0')
                .trim()
                .to_string();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
        None
    }

    fn read_reg_qword_or_mem(hkey: windows_sys::Win32::System::Registry::HKEY, value_name: &str) -> u64 {
        let val_w: Vec<u16> = format!("{value_name}\0").encode_utf16().collect();
        let mut kind = 0u32;
        let mut buf = [0u8; 8];
        let mut size = buf.len() as u32;
        // SAFETY: Querying 4/8-byte integer or binary size from open Registry key.
        let rc = unsafe {
            RegQueryValueExW(
                hkey,
                val_w.as_ptr(),
                std::ptr::null_mut(),
                &mut kind,
                buf.as_mut_ptr(),
                &mut size,
            )
        };
        if rc != 0 {
            return 0;
        }
        if kind == REG_QWORD && size >= 8 {
            u64::from_le_bytes(buf)
        } else if (kind == REG_DWORD || kind == REG_BINARY) && size >= 4 {
            u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as u64
        } else {
            0
        }
    }

    out
}

/// Informative NPU detection via Windows Device Class Registry (v1.0 display only).
#[cfg(windows)]
pub fn detect_npu_info() -> NpuInfoDto {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ,
    };

    // Windows 11 NeuralProcessors & ComputeAccelerator device classes
    const NPU_CLASS_GUIDS: [&str; 2] = [
        "{f01a9d53-02c8-4c16-9b79-3c7007f93973}",
        "{a906b99c-61d1-4a7e-9b63-6e4c17a7a3e8}",
    ];

    for guid in NPU_CLASS_GUIDS {
        for idx in 0..4u32 {
            let subkey = format!("SYSTEM\\CurrentControlSet\\Control\\Class\\{guid}\\{idx:04}\0");
            let subkey_w: Vec<u16> = subkey.encode_utf16().collect();
            let mut hkey = std::ptr::null_mut();
            // SAFETY: Read-only probe of Windows Neural/ComputeAccelerator Registry class.
            let rc = unsafe {
                RegOpenKeyExW(
                    HKEY_LOCAL_MACHINE,
                    subkey_w.as_ptr(),
                    0,
                    KEY_READ,
                    &mut hkey,
                )
            };
            if rc != 0 || hkey.is_null() {
                continue;
            }
            let val_w: Vec<u16> = "DriverDesc\0".encode_utf16().collect();
            let mut kind = 0u32;
            let mut buf = vec![0u16; 256];
            let mut size = (buf.len() * 2) as u32;
            // SAFETY: Querying `DriverDesc` from valid open Registry handle.
            let qrc = unsafe {
                RegQueryValueExW(
                    hkey,
                    val_w.as_ptr(),
                    std::ptr::null_mut(),
                    &mut kind,
                    buf.as_mut_ptr() as *mut u8,
                    &mut size,
                )
            };
            // SAFETY: Closing opened Registry handle.
            unsafe { RegCloseKey(hkey) };

            if qrc == 0 && kind == REG_SZ {
                let chars = (size as usize / 2).min(buf.len());
                let name = String::from_utf16_lossy(&buf[..chars])
                    .trim_end_matches('\0')
                    .trim()
                    .to_string();
                if !name.is_empty() {
                    let lower = name.to_ascii_lowercase();
                    let vendor = if lower.contains("intel") {
                        Some("Intel".to_string())
                    } else if lower.contains("amd") {
                        Some("AMD".to_string())
                    } else if lower.contains("qualcomm") || lower.contains("hexagon") {
                        Some("Qualcomm".to_string())
                    } else {
                        None
                    };
                    return NpuInfoDto {
                        detected: true,
                        name: Some(name),
                        vendor,
                        status_note: "NPU detectada (aceleração dedicada planejada para v1.1+)."
                            .to_string(),
                    };
                }
            }
        }
    }

    NpuInfoDto::default()
}

#[cfg(not(windows))]
pub fn detect_npu_info() -> NpuInfoDto {
    NpuInfoDto::default()
}

/// Queries free and total disk capacity on the volume holding `path`.
#[cfg(windows)]
pub fn query_disk_space_info(path: &Path) -> DiskSpaceInfoDto {
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let probe_path = if path.exists() {
        path.to_path_buf()
    } else {
        path.ancestors()
            .find(|p| p.exists())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| path.to_path_buf()))
    };

    let wide: Vec<u16> = probe_path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let mut free_avail = 0u64;
    let mut total_bytes = 0u64;
    let mut total_free = 0u64;

    // SAFETY: `wide` is null-terminated UTF-16 and output pointers are stack-allocated `u64`s.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_avail,
            &mut total_bytes,
            &mut total_free,
        )
    };
    if ok == 0 {
        return DiskSpaceInfoDto {
            target_path_label: probe_path.to_string_lossy().to_string(),
            ..Default::default()
        };
    }

    let free_gb = ((free_avail as f64 / BYTES_PER_GB) * 10.0).round() / 10.0;
    DiskSpaceInfoDto {
        target_path_label: probe_path.to_string_lossy().to_string(),
        free_bytes: free_avail,
        total_bytes,
        free_gb,
        meets_minimum_15gb: free_avail >= MIN_SPEC_DISK_BYTES,
    }
}

#[cfg(not(windows))]
pub fn query_disk_space_info(path: &Path) -> DiskSpaceInfoDto {
    DiskSpaceInfoDto {
        target_path_label: path.to_string_lossy().to_string(),
        free_bytes: 32 * 1024 * 1024 * 1024,
        total_bytes: 256 * 1024 * 1024 * 1024,
        free_gb: 32.0,
        meets_minimum_15gb: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_gpu(name: &str, vendor: GpuVendor, kind: GpuKind, ded_mb: u64, shared_mb: u64) -> GpuAdapterInfoDto {
        GpuAdapterInfoDto {
            name: name.to_string(),
            vendor,
            vendor_id: match vendor {
                GpuVendor::Nvidia => 0x10DE,
                GpuVendor::Amd => 0x1002,
                GpuVendor::Intel => 0x8086,
                GpuVendor::Unknown => 0,
            },
            device_id: 1,
            kind,
            dedicated_vram_mb: ded_mb,
            shared_memory_mb: shared_mb,
            dedicated_used_mb: 0,
            shared_used_mb: 0,
            budget_mb: ded_mb.max(shared_mb),
            luid_low: 1,
            luid_high: 0,
            recommended_backend: recommend_backend_for_adapter(
                vendor,
                kind,
                ded_mb,
                shared_mb,
                ded_mb.max(shared_mb),
            ),
            detection_source: "test".to_string(),
        }
    }

    #[test]
    fn test_dxgi_real_host_enumeration_and_disk_probe() {
        let gpus = enumerate_gpu_adapters();
        #[cfg(windows)]
        {
            assert!(!gpus.is_empty(), "expected at least 1 DXGI GPU adapter on Windows host");
            for g in &gpus {
                assert_ne!(g.kind, GpuKind::Virtual);
                if g.name.contains("UHD Graphics") {
                    assert_eq!(g.kind, GpuKind::Integrated, "Intel UHD must never be Dedicated");
                }
            }
        }
        let disk = query_disk_space_info(&souls_core::paths::data_dir());
        assert!(disk.total_bytes > 0);
    }

    #[test]
    fn test_classify_hardware_tier_all_five_bands_plus_below_min_spec() {
        let ok_disk = 40 * 1024 * 1024 * 1024;

        let cpu_low = classify_hardware_tier(&[], 8_192, true, ok_disk);
        assert_eq!(cpu_low.tier, HardwareTier::CpuOnly);
        assert!(!cpu_low.meets_minimum_spec);
        assert!(cpu_low.minimum_spec_warning_ptbr.is_some());

        let cpu_ok = classify_hardware_tier(&[], 16_384, true, ok_disk);
        assert_eq!(cpu_ok.tier, HardwareTier::CpuOnly);
        assert!(cpu_ok.meets_minimum_spec);
        assert_eq!(cpu_ok.recommended_backend, ComputeBackend::CpuAvx2);

        let igpu = classify_hardware_tier(
            &[mk_gpu("AMD Radeon(TM) Graphics", GpuVendor::Amd, GpuKind::Integrated, 512, 8_192)],
            16_384,
            true,
            ok_disk,
        );
        assert_eq!(igpu.tier, HardwareTier::IntegratedGpu);
        assert_eq!(igpu.recommended_backend, ComputeBackend::Vulkan);

        let entry = classify_hardware_tier(
            &[mk_gpu("NVIDIA GeForce RTX 2060", GpuVendor::Nvidia, GpuKind::Dedicated, 6_144, 16_384)],
            32_768,
            true,
            ok_disk,
        );
        assert_eq!(entry.tier, HardwareTier::DedicatedEntry);
        assert_eq!(entry.recommended_backend, ComputeBackend::Cuda);
        assert!(entry.supports_moe_hybrid_offload);

        let mid = classify_hardware_tier(
            &[mk_gpu("AMD Radeon RX 7700 XT", GpuVendor::Amd, GpuKind::Dedicated, 12_288, 16_384)],
            32_768,
            true,
            ok_disk,
        );
        assert_eq!(mid.tier, HardwareTier::DedicatedMid);
        assert_eq!(mid.recommended_backend, ComputeBackend::Vulkan);

        let high = classify_hardware_tier(
            &[mk_gpu("NVIDIA GeForce RTX 4090", GpuVendor::Nvidia, GpuKind::Dedicated, 24_576, 16_384)],
            65_536,
            true,
            ok_disk,
        );
        assert_eq!(high.tier, HardwareTier::DedicatedHigh);
        assert_eq!(high.recommended_backend, ComputeBackend::Cuda);
        assert_eq!(high.max_context_tokens, 32_768);
    }
}
