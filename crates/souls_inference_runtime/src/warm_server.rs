//! Managed Warm `llama-server` lifecycle (`--jinja`, NVML/WDDM governance, idle auto-unload).
//!
//! Ensures at most ONE `llama-server` child process holds RTX 2060m VRAM at a time,
//! automatically falls back to CPU AVX2 (`-ngl 0`) under thermal or VRAM pressure,
//! prevents Windows 4 KB pipe deadlocks (`Stdio::null()` + bounded stderr drain thread),
//! and reaps idle processes after `idle_timeout_secs` (default: 300s).

#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tracing::{info, warn};

use crate::error::InferenceError;
use crate::inference::{resolve_llama_server_binary, KvCacheType};
use crate::nvml::{HardwareSnapshot, HardwareWatchdog, OperationalZone};

const DEFAULT_WARM_PORT: u16 = 8080;
const DEFAULT_IDLE_TIMEOUT_SECS: u64 = 300;
const DEFAULT_PARALLEL_SLOTS: u32 = 2;
const DEFAULT_STARTUP_TIMEOUT_SECS: u64 = 45;
const MAX_LOCAL_GPU_CTX: u32 = 16_384;
const MAX_CPU_FALLBACK_CTX: u32 = 8_192;
const KV_AND_RUNTIME_OVERHEAD_MB: u32 = 450;
const STDERR_RING_CAP: usize = 32;

/// Parses a KV cache quantization label (`f16`, `q8_0`, `q4_0`).
#[must_use]
pub fn parse_kv_cache_type(raw: &str) -> Option<KvCacheType> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "f16" | "fp16" => Some(KvCacheType::F16),
        "q8_0" | "q8" => Some(KvCacheType::Q8_0),
        "q4_0" | "q4" => Some(KvCacheType::Q4_0),
        _ => None,
    }
}

/// Configuration for `ManagedLlamaServer`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WarmServerConfig {
    pub host: String,
    pub port: u16,
    pub idle_timeout_secs: u64,
    pub parallel_slots: u32,
    pub startup_timeout_secs: u64,
    #[serde(default)]
    pub kv_type_k: Option<KvCacheType>,
    #[serde(default)]
    pub kv_type_v: Option<KvCacheType>,
    #[serde(default)]
    pub gpu_layers_override: Option<u32>,
}

impl Default for WarmServerConfig {
    fn default() -> Self {
        let port = std::env::var("SOULS_LLAMA_SERVER_PORT")
            .or_else(|_| std::env::var("LLAMA_ARG_PORT"))
            .ok()
            .and_then(|v| v.trim().parse::<u16>().ok())
            .filter(|&p| p > 0)
            .unwrap_or(DEFAULT_WARM_PORT);

        let idle_timeout_secs = std::env::var("SOULS_WARM_IDLE_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&s| s >= 10)
            .unwrap_or(DEFAULT_IDLE_TIMEOUT_SECS);

        let kv_type_k = std::env::var("SOULS_LLAMA_KV_TYPE_K")
            .ok()
            .and_then(|v| parse_kv_cache_type(&v));
        let kv_type_v = std::env::var("SOULS_LLAMA_KV_TYPE_V")
            .ok()
            .and_then(|v| parse_kv_cache_type(&v));
        let gpu_layers_override = std::env::var("SOULS_LLAMA_GPU_LAYERS")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok());

        Self {
            host: "127.0.0.1".to_string(),
            port,
            idle_timeout_secs,
            parallel_slots: DEFAULT_PARALLEL_SLOTS,
            startup_timeout_secs: DEFAULT_STARTUP_TIMEOUT_SECS,
            kv_type_k,
            kv_type_v,
            gpu_layers_override,
        }
    }
}

impl WarmServerConfig {
    /// Returns the base HTTP endpoint URL (`http://127.0.0.1:<port>`).
    #[must_use]
    pub fn endpoint(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }
}

/// Live status snapshot of the managed warm `llama-server`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WarmServerStatus {
    pub running: bool,
    pub endpoint: String,
    pub active_model_path: Option<String>,
    pub active_model_slug: Option<String>,
    pub gpu_layers: u32,
    pub context_size: u32,
    pub cpu_fallback_active: bool,
    pub idle_secs: u64,
}

/// Pure launch plan computed from GGUF footprint and real-time NVML hardware snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WarmServerLaunchPlan {
    pub model_path: PathBuf,
    pub host: String,
    pub port: u16,
    pub context_size: u32,
    pub parallel_slots: u32,
    pub gpu_layers: u32,
    pub cpu_fallback_active: bool,
    pub estimated_vram_mb: u32,
    pub args: Vec<String>,
}

/// Strips the Windows extended-length UNC prefix (`\\?\`) from a canonicalized path.
#[must_use]
pub fn strip_windows_unc_prefix(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

/// Computes a hardware-aware launch plan (`--jinja`, WDDM ceiling, thermal/VRAM CPU fallback).
#[must_use]
pub fn compute_warm_server_plan(
    model_path: &Path,
    snap: &HardwareSnapshot,
    requested_ctx: Option<u32>,
    port: u16,
    parallel_slots: u32,
) -> WarmServerLaunchPlan {
    compute_warm_server_plan_with_alias(model_path, None, snap, requested_ctx, port, parallel_slots)
}

/// Computes a hardware-aware launch plan with an optional clean `--alias` model identifier.
#[must_use]
pub fn compute_warm_server_plan_with_alias(
    model_path: &Path,
    model_alias: Option<&str>,
    snap: &HardwareSnapshot,
    requested_ctx: Option<u32>,
    port: u16,
    parallel_slots: u32,
) -> WarmServerLaunchPlan {
    let cfg = WarmServerConfig {
        port,
        parallel_slots,
        ..Default::default()
    };
    compute_warm_server_plan_with_config(model_path, model_alias, snap, requested_ctx, &cfg)
}

/// Computes a hardware-aware launch plan honoring explicit `WarmServerConfig` options
/// (including `--cache-type-k`, `--cache-type-v` for A7, and adaptive `--n-gpu-layers`).
#[must_use]
pub fn compute_warm_server_plan_with_config(
    model_path: &Path,
    model_alias: Option<&str>,
    snap: &HardwareSnapshot,
    requested_ctx: Option<u32>,
    config: &WarmServerConfig,
) -> WarmServerLaunchPlan {
    let clean_model_path = strip_windows_unc_prefix(model_path);
    let gguf_mb = std::fs::metadata(model_path)
        .map(|m| (m.len() / (1024 * 1024)) as u32)
        .unwrap_or(0);
    let estimated_vram_mb = gguf_mb.saturating_add(KV_AND_RUNTIME_OVERHEAD_MB);

    let cpu_fallback_active = config.gpu_layers_override == Some(0)
        || snap.vram_total_mb == 0
        || snap.operational_zone != OperationalZone::Nominal
        || snap.gpu_temp_c >= 75.0
        || snap.vram_free_mb < estimated_vram_mb;

    let slots = config.parallel_slots.max(1);
    let tokens_per_mb: u32 = match (config.kv_type_k, config.kv_type_v) {
        (Some(KvCacheType::Q4_0), Some(KvCacheType::Q4_0)) => 128,
        (Some(KvCacheType::Q8_0), Some(KvCacheType::Q8_0)) => 86,
        (Some(KvCacheType::F16) | None, Some(KvCacheType::Q4_0)) => 72,
        _ => 48,
    };

    let (gpu_layers, context_size) = if cpu_fallback_active {
        (0, requested_ctx.unwrap_or(MAX_CPU_FALLBACK_CTX).clamp(512, MAX_CPU_FALLBACK_CTX))
    } else {
        let headroom_mb = snap
            .vram_free_mb
            .saturating_sub(gguf_mb.saturating_add(KV_AND_RUNTIME_OVERHEAD_MB));
        let vram_derived_max = if headroom_mb > 0 {
            headroom_mb.saturating_mul(tokens_per_mb) / slots
        } else {
            MAX_LOCAL_GPU_CTX.min(8_192)
        };
        let cap = vram_derived_max.clamp(512, 131_072);
        let default_target = MAX_LOCAL_GPU_CTX.min(cap);
        let target = requested_ctx
            .unwrap_or(default_target)
            .clamp(512, cap);
        (config.gpu_layers_override.unwrap_or(99), target)
    };

    let cache_reuse: u32 = std::env::var("SOULS_LLAMA_CACHE_REUSE")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(256);

    let host = config.host.clone();
    let mut args = vec![
        "--model".to_string(),
        clean_model_path,
        "--host".to_string(),
        host.clone(),
        "--port".to_string(),
        config.port.to_string(),
        "--jinja".to_string(),
        "--ctx-size".to_string(),
        context_size.to_string(),
        "--parallel".to_string(),
        slots.to_string(),
        "--n-gpu-layers".to_string(),
        gpu_layers.to_string(),
        "--flash-attn".to_string(),
        "auto".to_string(),
        "--cache-prompt".to_string(),
    ];
    // Apply empirical A7 rule: on GPUs with <= 6.5 GB VRAM at >= 8k context,
    // default both KV cache tensors to q8_0 unless caller explicitly overrode them.
    let (eff_kv_k, eff_kv_v) = if config.kv_type_k.is_none()
        && config.kv_type_v.is_none()
        && !cpu_fallback_active
        && context_size >= 8_192
        && snap.vram_total_mb > 0
        && snap.vram_total_mb <= 6_500
    {
        (Some(KvCacheType::Q8_0), Some(KvCacheType::Q8_0))
    } else {
        (config.kv_type_k, config.kv_type_v)
    };

    if let Some(tk) = eff_kv_k {
        args.push("--cache-type-k".to_string());
        args.push(tk.as_str().to_string());
    }
    if let Some(tv) = eff_kv_v {
        args.push("--cache-type-v".to_string());
        args.push(tv.as_str().to_string());
    }
    if cache_reuse > 0 {
        args.push("--cache-reuse".to_string());
        args.push(cache_reuse.to_string());
    }
    if let Some(alias) = model_alias.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--alias".to_string());
        args.push(alias.to_string());
    }

    WarmServerLaunchPlan {
        model_path: model_path.to_path_buf(),
        host,
        port: config.port,
        context_size,
        parallel_slots: slots,
        gpu_layers,
        cpu_fallback_active,
        estimated_vram_mb,
        args,
    }
}

/// Performs a fast synchronous TCP/HTTP `/health` probe on `host:port`.
#[must_use]
pub fn probe_local_llama_server_health(host: &str, port: u16) -> bool {
    let addr_str = format!("{host}:{port}");
    let Ok(addr) = addr_str.parse::<SocketAddr>() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(250)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(350)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));

    let req = format!("GET /health HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }
    let mut buf = [0u8; 256];
    match stream.read(&mut buf) {
        Ok(n) if n > 0 => {
            let head = String::from_utf8_lossy(&buf[..n]);
            head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200")
        }
        _ => false,
    }
}

struct WarmServerInner {
    child: Option<Child>,
    job_guard: Option<souls_core::subprocess_guard::WindowsJobGuard>,
    active_model_path: Option<PathBuf>,
    active_model_slug: Option<String>,
    active_kv_signature: Option<String>,
    gpu_layers: u32,
    context_size: u32,
    cpu_fallback_active: bool,
    last_used: Instant,
    stderr_tail: Arc<Mutex<VecDeque<String>>>,
}

impl WarmServerInner {
    fn new() -> Self {
        Self {
            child: None,
            job_guard: None,
            active_model_path: None,
            active_model_slug: None,
            active_kv_signature: None,
            gpu_layers: 0,
            context_size: 0,
            cpu_fallback_active: false,
            last_used: Instant::now(),
            stderr_tail: Arc::new(Mutex::new(VecDeque::with_capacity(STDERR_RING_CAP))),
        }
    }

    fn kill_and_reap(&mut self, reason: &str) -> bool {
        let Some(mut child) = self.child.take() else {
            self.job_guard = None;
            self.active_model_path = None;
            self.active_model_slug = None;
            self.active_kv_signature = None;
            return false;
        };
        let pid = child.id();
        let _ = child.kill();
        let _ = child.wait();
        self.job_guard = None;
        self.active_model_path = None;
        self.active_model_slug = None;
        self.active_kv_signature = None;
        self.gpu_layers = 0;
        self.context_size = 0;
        self.cpu_fallback_active = false;
        info!("Evicted managed llama-server (pid={pid}, reason={reason}).");
        true
    }

    fn collect_stderr_tail(&self) -> String {
        self.stderr_tail
            .lock()
            .map(|q| q.iter().cloned().collect::<Vec<_>>().join(" | "))
            .unwrap_or_default()
    }
}

impl Drop for WarmServerInner {
    fn drop(&mut self) {
        let _ = self.kill_and_reap("runtime_drop");
    }
}

/// Thread-safe manager for a single on-demand warm `llama-server --jinja` process.
pub struct ManagedLlamaServer {
    inner: Arc<tokio::sync::Mutex<WarmServerInner>>,
    watchdog: Arc<Mutex<HardwareWatchdog>>,
    config: WarmServerConfig,
}

impl ManagedLlamaServer {
    /// Creates a new `ManagedLlamaServer` sharing the runtime's NVML `HardwareWatchdog`.
    #[must_use]
    pub fn new(watchdog: Arc<Mutex<HardwareWatchdog>>, config: WarmServerConfig) -> Self {
        Self {
            inner: Arc::new(tokio::sync::Mutex::new(WarmServerInner::new())),
            watchdog,
            config,
        }
    }

    /// Returns configured HTTP endpoint (`http://127.0.0.1:<port>`).
    #[must_use]
    pub fn endpoint(&self) -> String {
        self.config.endpoint()
    }

    /// Ensures a warm `llama-server --jinja` serving `model_path` is ready on `self.endpoint()`.
    ///
    /// - Reuses an already-running healthy upstream `llama-server` when appropriate.
    /// - Evicts any managed child running a different model before launching the new one.
    /// - Automatically falls back to `-ngl 0` (CPU AVX2) under NVML thermal or VRAM pressure.
    pub async fn ensure_model_ready(
        &self,
        model_path: &Path,
        model_slug: &str,
        requested_ctx: Option<u32>,
    ) -> Result<WarmServerStatus, InferenceError> {
        self.ensure_model_ready_with_kv(
            model_path,
            model_slug,
            requested_ctx,
            self.config.kv_type_k,
            self.config.kv_type_v,
        )
        .await
    }

    /// Ensures a warm `llama-server --jinja` serving `model_path` with explicit KV cache types.
    pub async fn ensure_model_ready_with_kv(
        &self,
        model_path: &Path,
        model_slug: &str,
        requested_ctx: Option<u32>,
        kv_type_k: Option<KvCacheType>,
        kv_type_v: Option<KvCacheType>,
    ) -> Result<WarmServerStatus, InferenceError> {
        let canonical_target = std::fs::canonicalize(model_path).unwrap_or_else(|_| model_path.to_path_buf());
        let host = self.config.host.clone();
        let port = self.config.port;

        let mut effective_cfg = self.config.clone();
        effective_cfg.kv_type_k = kv_type_k;
        effective_cfg.kv_type_v = kv_type_v;
        let requested_kv_sig = format!(
            "{}:{}",
            kv_type_k.map_or("auto", |k| k.as_str()),
            kv_type_v.map_or("auto", |v| v.as_str())
        );

        let mut guard = self.inner.lock().await;

        // 1. Check if our own managed child is alive and serving the exact same model + KV sig
        if let Some(child) = guard.child.as_mut() {
            match child.try_wait() {
                Ok(None) => {
                    let same_model = guard
                        .active_model_path
                        .as_ref()
                        .is_some_and(|p| p == &canonical_target);
                    let same_kv = guard
                        .active_kv_signature
                        .as_deref()
                        .is_some_and(|sig| sig == requested_kv_sig);
                    if same_model && same_kv {
                        let h = host.clone();
                        let healthy = tokio::task::spawn_blocking(move || probe_local_llama_server_health(&h, port))
                            .await
                            .unwrap_or(false);
                        if healthy {
                            guard.last_used = Instant::now();
                            return Ok(self.snapshot_from_guard(&guard, true));
                        }
                    }
                    // Different model or unhealthy child -> evict strictly before starting new one
                    guard.kill_and_reap("model_switch_or_unhealthy");
                }
                Ok(Some(_)) | Err(_) => {
                    guard.kill_and_reap("child_exited");
                }
            }
        } else {
            // No managed child: check if user/external llama-server is already healthy on port
            let h = host.clone();
            let external_healthy = tokio::task::spawn_blocking(move || probe_local_llama_server_health(&h, port))
                .await
                .unwrap_or(false);
            if external_healthy {
                guard.last_used = Instant::now();
                return Ok(WarmServerStatus {
                    running: true,
                    endpoint: self.config.endpoint(),
                    active_model_path: Some(canonical_target.to_string_lossy().to_string()),
                    active_model_slug: Some(model_slug.to_string()),
                    gpu_layers: 99,
                    context_size: requested_ctx.unwrap_or(MAX_LOCAL_GPU_CTX),
                    cpu_fallback_active: false,
                    idle_secs: 0,
                });
            }
        }

        // 2. Locate llama-server.exe
        let server_bin = resolve_llama_server_binary().ok_or_else(|| {
            InferenceError::LlamaCppError("llama-server binary not found on host".to_string())
        })?;

        // 3. Capture NVML/DXGI snapshot and compute WDDM-safe plan
        let snap = {
            let wd = self.watchdog.lock().map_err(|_| {
                InferenceError::OnnxError("Watchdog lock poisoned".to_string())
            })?;
            wd.snapshot()
        };
        let plan = compute_warm_server_plan_with_config(
            &canonical_target,
            Some(model_slug),
            &snap,
            requested_ctx,
            &effective_cfg,
        );

        if plan.cpu_fallback_active {
            warn!(
                "Warm llama-server switching '{}' to CPU AVX2 (-ngl 0) due to NVML/WDDM guard (zone={:?}, temp={:.1}°C, free_vram={}MB, needed={}MB).",
                model_slug, snap.operational_zone, snap.gpu_temp_c, snap.vram_free_mb, plan.estimated_vram_mb
            );
        }

        // 4. Spawn bounded child process (Stdio::null() stdin/stdout + drained stderr ring buffer)
        let mut cmd = Command::new(&server_bin);
        cmd.args(&plan.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| {
            InferenceError::LlamaCppError(format!(
                "Failed to spawn llama-server ({}): {e}",
                server_bin.display()
            ))
        })?;
        let job_guard = souls_core::subprocess_guard::WindowsJobGuard::new().ok();
        if let Some(ref jg) = job_guard {
            let _ = jg.assign_std_child(&child);
        }

        let stderr_tail = Arc::new(Mutex::new(VecDeque::with_capacity(STDERR_RING_CAP)));
        if let Some(stderr) = child.stderr.take() {
            let ring = Arc::clone(&stderr_tail);
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(mut q) = ring.lock() {
                        if q.len() >= STDERR_RING_CAP {
                            q.pop_front();
                        }
                        q.push_back(line);
                    }
                }
            });
        }

        guard.child = Some(child);
        guard.job_guard = job_guard;
        guard.active_model_path = Some(canonical_target);
        guard.active_model_slug = Some(model_slug.to_string());
        guard.active_kv_signature = Some(requested_kv_sig);
        guard.gpu_layers = plan.gpu_layers;
        guard.context_size = plan.context_size;
        guard.cpu_fallback_active = plan.cpu_fallback_active;
        guard.stderr_tail = stderr_tail;
        guard.last_used = Instant::now();

        // 5. Readiness loop checking child.try_wait() + HTTP /health
        let deadline = Instant::now() + Duration::from_secs(self.config.startup_timeout_secs);
        loop {
            if let Some(child_ref) = guard.child.as_mut() {
                match child_ref.try_wait() {
                    Ok(Some(status)) => {
                        let diag = guard.collect_stderr_tail();
                        guard.kill_and_reap("early_exit");
                        return Err(InferenceError::LlamaCppError(format!(
                            "llama-server exited early ({status}): {diag}"
                        )));
                    }
                    Err(e) => {
                        guard.kill_and_reap("try_wait_error");
                        return Err(InferenceError::LlamaCppError(format!(
                            "llama-server wait error: {e}"
                        )));
                    }
                    Ok(None) => {}
                }
            }

            let h = host.clone();
            let ready = tokio::task::spawn_blocking(move || probe_local_llama_server_health(&h, port))
                .await
                .unwrap_or(false);
            if ready {
                guard.last_used = Instant::now();
                info!(
                    "Warm llama-server ready on {} (model='{}', ngl={}, ctx={}).",
                    self.config.endpoint(),
                    model_slug,
                    plan.gpu_layers,
                    plan.context_size
                );
                return Ok(self.snapshot_from_guard(&guard, true));
            }

            if Instant::now() >= deadline {
                let diag = guard.collect_stderr_tail();
                guard.kill_and_reap("startup_timeout");
                return Err(InferenceError::LlamaCppError(format!(
                    "llama-server startup timed out after {}s: {diag}",
                    self.config.startup_timeout_secs
                )));
            }

            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }

    /// Evicts any running managed `llama-server` process immediately.
    pub async fn evict(&self, reason: &str) -> bool {
        let mut guard = self.inner.lock().await;
        guard.kill_and_reap(reason)
    }

    /// Evicts the managed `llama-server` if it has been idle longer than `idle_timeout_secs`.
    pub async fn reap_if_idle(&self) -> bool {
        let mut guard = self.inner.lock().await;
        if guard.child.is_some()
            && guard.last_used.elapsed() >= Duration::from_secs(self.config.idle_timeout_secs)
        {
            return guard.kill_and_reap("idle_timeout");
        }
        false
    }

    /// Returns the current status of the managed warm server.
    pub async fn status(&self) -> WarmServerStatus {
        let mut guard = self.inner.lock().await;
        let running = match guard.child.as_mut() {
            Some(c) => match c.try_wait() {
                Ok(None) => true,
                _ => {
                    guard.kill_and_reap("reaped_on_status");
                    false
                }
            },
            None => false,
        };
        self.snapshot_from_guard(&guard, running)
    }

    fn snapshot_from_guard(&self, guard: &WarmServerInner, running: bool) -> WarmServerStatus {
        WarmServerStatus {
            running,
            endpoint: self.config.endpoint(),
            active_model_path: guard
                .active_model_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            active_model_slug: guard.active_model_slug.clone(),
            gpu_layers: guard.gpu_layers,
            context_size: guard.context_size,
            cpu_fallback_active: guard.cpu_fallback_active,
            idle_secs: if running {
                guard.last_used.elapsed().as_secs()
            } else {
                0
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nvml::simulated_rtx2060m_snapshot;

    #[test]
    fn test_compute_warm_server_plan_nominal_uses_gpu_and_jinja() {
        let mut snap = simulated_rtx2060m_snapshot();
        snap.gpu_temp_c = 48.0;
        snap.vram_free_mb = 4_600;
        snap.operational_zone = OperationalZone::Nominal;
        let plan = compute_warm_server_plan(
            Path::new("Z:/models/qwen3.5-4b.gguf"),
            &snap,
            None,
            8080,
            2,
        );
        assert!(!plan.cpu_fallback_active);
        assert_eq!(plan.gpu_layers, 99);
        assert_eq!(plan.context_size, MAX_LOCAL_GPU_CTX);
        assert!(plan.args.contains(&"--jinja".to_string()));
        assert!(plan.args.contains(&"--n-gpu-layers".to_string()));
        assert!(plan.args.contains(&"99".to_string()));
        assert!(plan.args.contains(&"--cache-prompt".to_string()));
        assert!(plan.args.contains(&"--cache-reuse".to_string()));

        let plan_alias = compute_warm_server_plan_with_alias(
            Path::new(r"\\?\Z:\models\qwen3.5-4b.gguf"),
            Some("qwen3-5-4b-agentic-coder-v4-i1-q4-k-s"),
            &snap,
            None,
            8080,
            2,
        );
        assert!(plan_alias.args.contains(&r"Z:\models\qwen3.5-4b.gguf".to_string()));
        assert!(!plan_alias.args.iter().any(|a| a.starts_with(r"\\?\")));
        assert!(plan_alias.args.contains(&"--alias".to_string()));
        assert!(plan_alias.args.contains(&"qwen3-5-4b-agentic-coder-v4-i1-q4-k-s".to_string()));
    }

    #[test]
    fn test_compute_warm_server_plan_pressure_falls_back_to_cpu_avx2() {
        // Thermal Preventive / High temp
        let mut hot_snap = simulated_rtx2060m_snapshot();
        hot_snap.gpu_temp_c = 77.0;
        hot_snap.vram_free_mb = 4_600;
        hot_snap.operational_zone = OperationalZone::Preventive;
        let plan_hot = compute_warm_server_plan(
            Path::new("Z:/models/qwen3.5-4b.gguf"),
            &hot_snap,
            Some(16_384),
            8080,
            2,
        );
        assert!(plan_hot.cpu_fallback_active);
        assert_eq!(plan_hot.gpu_layers, 0);
        assert_eq!(plan_hot.context_size, MAX_CPU_FALLBACK_CTX);

        // Critical low free VRAM
        let mut low_vram_snap = simulated_rtx2060m_snapshot();
        low_vram_snap.gpu_temp_c = 50.0;
        low_vram_snap.vram_free_mb = 300;
        low_vram_snap.operational_zone = OperationalZone::Critical;
        let plan_vram = compute_warm_server_plan(
            Path::new("Z:/models/qwen3.5-4b.gguf"),
            &low_vram_snap,
            None,
            8080,
            2,
        );
        assert!(plan_vram.cpu_fallback_active);
        assert_eq!(plan_vram.gpu_layers, 0);
    }

    #[tokio::test]
    async fn test_managed_llama_server_idle_and_evict_noop_when_stopped() {
        let wd = Arc::new(Mutex::new(HardwareWatchdog::new()));
        let srv = ManagedLlamaServer::new(wd, WarmServerConfig::default());
        assert!(!srv.reap_if_idle().await);
        assert!(!srv.evict("test").await);
        let st = srv.status().await;
        assert!(!st.running);
        assert_eq!(st.idle_secs, 0);
    }

    #[test]
    fn test_compute_warm_server_plan_clamps_requested_ctx_to_safe_vram_headroom() {
        let mut snap = simulated_rtx2060m_snapshot();
        snap.gpu_temp_c = 45.0;
        // 650 MB free: > 450 MB overhead so GPU active, ~200 MB headroom for KV + runtime
        snap.vram_free_mb = 650;
        snap.operational_zone = OperationalZone::Nominal;
        let plan = compute_warm_server_plan(
            Path::new("Z:/models/missing_placeholder.gguf"),
            &snap,
            Some(131_072),
            8080,
            2,
        );
        assert!(plan.context_size <= 16_384, "expected tight VRAM headroom clamp <= 16384, got {}", plan.context_size);
    }

    #[test]
    fn test_compute_warm_server_plan_emits_kv_cache_flags_and_gpu_layers_override() {
        let mut snap = simulated_rtx2060m_snapshot();
        snap.gpu_temp_c = 45.0;
        snap.vram_free_mb = 4_600;
        snap.operational_zone = OperationalZone::Nominal;

        let cfg = WarmServerConfig {
            kv_type_k: Some(KvCacheType::Q8_0),
            kv_type_v: Some(KvCacheType::Q8_0),
            gpu_layers_override: Some(24),
            ..Default::default()
        };

        let plan = compute_warm_server_plan_with_config(
            Path::new("Z:/models/missing_placeholder.gguf"),
            Some("test-model"),
            &snap,
            Some(8_192),
            &cfg,
        );
        assert_eq!(plan.gpu_layers, 24);
        assert!(plan.args.windows(2).any(|w| w == ["--cache-type-k", "q8_0"]));
        assert!(plan.args.windows(2).any(|w| w == ["--cache-type-v", "q8_0"]));

        // Auto A7 rule: without explicit overrides on 6GB dGPU >= 8k ctx, defaults to q8_0/q8_0
        let auto_plan = compute_warm_server_plan_with_config(
            Path::new("Z:/models/missing_placeholder.gguf"),
            Some("test-model"),
            &snap,
            Some(16_384),
            &WarmServerConfig::default(),
        );
        assert!(auto_plan.args.windows(2).any(|w| w == ["--cache-type-k", "q8_0"]));
        assert!(auto_plan.args.windows(2).any(|w| w == ["--cache-type-v", "q8_0"]));
    }
}
