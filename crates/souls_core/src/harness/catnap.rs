//! # The Cognitive Catnap Protocol (`souls_core::harness::catnap`)
//!
//! Replaces brittle overnight-only batch jobs with opportunistic micro-consolidation slices
//! triggered during natural user idle breaks (`>= 180s`, GPU `< 50°C`, `0` active requests).
//! Guarantees `< 1 ms` atomic preemption on any incoming user/daemon activity, isolated backoff
//! per slice kind, Quiet Hours governance (`AGENTS.md` §9.5), and SHA-256 `runmark.fingerprint`
//! cache invalidation (Harness² Issue #44 / PR #162).

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};
use souls_protocol::{
    CatnapConfigDto, CatnapStateDto, HarnessComponentSlot, CATNAP_SLICE_ANTHROPOPHAGY_DRIFT,
};

fn current_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Computes a deterministic SHA-256 `runmark.fingerprint` binding task inputs, pinned `c1` SHA-256,
/// and target component slot so evaluations are invalidated automatically when state changes.
#[must_use]
pub fn compute_runmark_fingerprint(
    inputs: &str,
    constitutional_sha256: &str,
    slot: HarnessComponentSlot,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(slot.as_code().as_bytes());
    hasher.update(b"|");
    hasher.update(constitutional_sha256.trim().as_bytes());
    hasher.update(b"|");
    hasher.update(inputs.trim().as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Evaluates whether `hour` (`0..=23`) falls inside the configured Quiet Hours window.
#[must_use]
pub fn is_within_quiet_hours(config: &CatnapConfigDto, hour: u8) -> bool {
    if !config.quiet_hours_enabled {
        return false;
    }
    let start = config.quiet_hours_start_hour % 24;
    let end = config.quiet_hours_end_hour % 24;
    if start == end {
        return false;
    }
    if start < end {
        hour >= start && hour < end
    } else {
        hour >= start || hour < end
    }
}

/// Thermal hysteresis band (°C) above `max_gpu_temp_c` before aborting an already-running slice.
pub const CATNAP_HYSTERESIS_BAND_C: f32 = 5.0;
/// Safe ceiling (°C) for `0 MB VRAM` lightweight CPU/SQLite maintenance slices (below `72°C` Preventive zone).
pub const CATNAP_LIGHT_SLICE_MAX_TEMP_C: f32 = 68.0;

const ROUND_ROBIN_SLICES: &[&str] = &[
    "shadow_probe_ppc",
    "ladybug_reconcile",
    "obsidian_wiki_sync",
    "langevin_micro_batch",
    "diary_distillation",
    "ralph_crystallize",
    CATNAP_SLICE_ANTHROPOPHAGY_DRIFT,
];

/// Returns `true` for purely CPU/SQLite/RAM slices that allocate `0 MB` GPU VRAM.
#[must_use]
pub fn is_lightweight_zero_vram_slice(slice_kind: &str) -> bool {
    matches!(
        slice_kind.trim().to_ascii_lowercase().as_str(),
        "ladybug_reconcile"
            | "obsidian_wiki_sync"
            | "langevin_micro_batch"
            | "diary_distillation"
            | CATNAP_SLICE_ANTHROPOPHAGY_DRIFT
    )
}

/// Thread-safe scheduler monitor and `< 1 ms` preemption guard for Cognitive Catnaps.
#[derive(Debug)]
pub struct CatnapMonitor {
    boot_instant: Instant,
    last_activity_mono_ns: AtomicU64,
    synthetic_idle_ns: AtomicU64,
    last_preempt_signal_ns: AtomicU64,
    preempt_flag: Arc<AtomicBool>,
    preempt_notify: Arc<tokio::sync::Notify>,
    last_preemption_latency_bits: AtomicU64,
    active_utc_day: AtomicU64,
    slice_running: AtomicBool,
    active_slice_is_light: AtomicBool,
    slices_completed_today: AtomicU64,
    spent_today_micro_usd: AtomicU64,
    next_rr_index: AtomicU64,
    state_label: RwLock<String>,
    last_cursor_checkpoint: RwLock<String>,
    pending_failed_trajectories: AtomicU64,
    backoff_by_kind: RwLock<BTreeMap<String, (u32, u64)>>,
    config: RwLock<CatnapConfigDto>,
}

impl Default for CatnapMonitor {
    fn default() -> Self {
        Self::new(CatnapConfigDto::default())
    }
}

impl CatnapMonitor {
    /// Creates a new `CatnapMonitor` with initial configuration.
    #[must_use]
    pub fn new(config: CatnapConfigDto) -> Self {
        let boot_instant = Instant::now();
        Self {
            boot_instant,
            last_activity_mono_ns: AtomicU64::new(0),
            synthetic_idle_ns: AtomicU64::new(0),
            last_preempt_signal_ns: AtomicU64::new(0),
            preempt_flag: Arc::new(AtomicBool::new(false)),
            preempt_notify: Arc::new(tokio::sync::Notify::new()),
            last_preemption_latency_bits: AtomicU64::new(0.0_f64.to_bits()),
            active_utc_day: AtomicU64::new(current_epoch_secs() / 86_400),
            slice_running: AtomicBool::new(false),
            active_slice_is_light: AtomicBool::new(false),
            slices_completed_today: AtomicU64::new(0),
            spent_today_micro_usd: AtomicU64::new(0),
            next_rr_index: AtomicU64::new(0),
            state_label: RwLock::new("standby".to_string()),
            last_cursor_checkpoint: RwLock::new("cursor_init".to_string()),
            pending_failed_trajectories: AtomicU64::new(0),
            backoff_by_kind: RwLock::new(BTreeMap::new()),
            config: RwLock::new(config),
        }
    }

    /// Resets daily counters when UTC midnight passes so continuous daemon runs stay accurate.
    pub fn ensure_utc_day_current(&self) {
        self.rollover_utc_day_at(current_epoch_secs() / 86_400);
    }

    /// Applies deterministic UTC-day rollover for a given day index (`epoch_secs / 86_400`).
    pub fn rollover_utc_day_at(&self, utc_day_index: u64) {
        let prev = self.active_utc_day.load(Ordering::Acquire);
        if utc_day_index != prev
            && self
                .active_utc_day
                .compare_exchange(prev, utc_day_index, Ordering::SeqCst, Ordering::Acquire)
                .is_ok()
        {
            self.slices_completed_today.store(0, Ordering::Release);
            self.spent_today_micro_usd.store(0, Ordering::Release);
        }
    }

    /// Hydrates today's completed slice count and USD spend from `catnap_consolidation_ledger` on cold boot.
    pub fn hydrate_today_stats(&self, slices_completed: u64, spent_usd: f64) {
        self.active_utc_day
            .store(current_epoch_secs() / 86_400, Ordering::Release);
        self.slices_completed_today
            .store(slices_completed, Ordering::Release);
        let safe_usd = if spent_usd.is_finite() && spent_usd > 0.0 {
            spent_usd
        } else {
            0.0
        };
        let micro = (safe_usd * 1_000_000.0).round() as u64;
        self.spent_today_micro_usd.store(micro, Ordering::Release);
    }

    /// Returns `true` while a Catnap micro-slice is actively executing.
    #[must_use]
    pub fn is_slice_running(&self) -> bool {
        self.slice_running.load(Ordering::Acquire)
    }

    /// Returns the shared cooperative preemption handle (`< 1 ms` abort check for long slices).
    #[must_use]
    pub fn preempt_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.preempt_flag)
    }

    /// Returns a shared async notifier awakened immediately (`< 1 ms`) by `notify_activity()`.
    #[must_use]
    pub fn preempt_notify(&self) -> Arc<tokio::sync::Notify> {
        Arc::clone(&self.preempt_notify)
    }

    /// Clears active slice execution flag when a slice exits without completing (skipped/preempted/error).
    pub fn finish_slice_idle(&self) {
        self.slice_running.store(false, Ordering::SeqCst);
        self.active_slice_is_light.store(false, Ordering::Release);
    }

    /// Invoked in `0 ns` by `AppState::acquire_connection()` or user input events.
    /// Signals immediate cooperative preemption (`< 1 ms`) to any running micro-slice.
    #[inline]
    pub fn notify_activity(&self) {
        let now_ns = self.boot_instant.elapsed().as_nanos().max(1) as u64;
        self.last_activity_mono_ns.store(now_ns, Ordering::Release);
        self.synthetic_idle_ns.store(0, Ordering::Release);
        self.last_preempt_signal_ns.store(now_ns, Ordering::Release);
        self.preempt_flag.store(true, Ordering::SeqCst);
        self.preempt_notify.notify_waiters();
    }

    /// Marks the start of a micro-slice, clearing the preemption flag before entering work.
    pub fn begin_slice(&self, cursor_checkpoint: &str) {
        self.preempt_flag.store(false, Ordering::SeqCst);
        self.last_preempt_signal_ns.store(0, Ordering::Release);
        self.active_slice_is_light
            .store(is_lightweight_zero_vram_slice(cursor_checkpoint), Ordering::Release);
        self.slice_running.store(true, Ordering::SeqCst);
        if let Ok(mut st) = self.state_label.write() {
            *st = "catnapping".to_string();
        }
        if let Ok(mut cur) = self.last_cursor_checkpoint.write() {
            *cur = cursor_checkpoint.to_string();
        }
    }

    /// Polls the atomic preemption flag inside a catnap slice. Returns `true` if aborted.
    #[inline]
    pub fn check_preempted(&self) -> bool {
        if self.preempt_flag.load(Ordering::Acquire) {
            let now_ns = self.boot_instant.elapsed().as_nanos() as u64;
            let sig_ns = self.last_preempt_signal_ns.load(Ordering::Acquire);
            let elapsed_ms = if sig_ns > 0 && now_ns >= sig_ns {
                ((now_ns - sig_ns) as f64) / 1_000_000.0
            } else {
                0.0
            };
            self.last_preemption_latency_bits
                .store(elapsed_ms.to_bits(), Ordering::Relaxed);
            self.slice_running.store(false, Ordering::SeqCst);
            self.active_slice_is_light.store(false, Ordering::Release);
            if let Ok(mut st) = self.state_label.write() {
                *st = "preempted".to_string();
            }
            return true;
        }
        false
    }

    /// Records completion of a micro-slice and updates daily FinOps accounting.
    pub fn record_slice_completed(&self, cursor_checkpoint: &str, cost_usd: f64) {
        self.ensure_utc_day_current();
        self.slice_running.store(false, Ordering::SeqCst);
        self.active_slice_is_light.store(false, Ordering::Release);
        self.slices_completed_today.fetch_add(1, Ordering::Relaxed);
        let safe_usd = if cost_usd.is_finite() && cost_usd > 0.0 {
            cost_usd
        } else {
            0.0
        };
        let micro = (safe_usd * 1_000_000.0).round() as u64;
        self.spent_today_micro_usd
            .fetch_add(micro, Ordering::Relaxed);
        if let Ok(mut st) = self.state_label.write() {
            *st = "completed".to_string();
        }
        if let Ok(mut cur) = self.last_cursor_checkpoint.write() {
            *cur = cursor_checkpoint.to_string();
        }
    }

    /// Sets the number of pending failed trajectories queued for Shadow Probing.
    pub fn set_pending_failed_trajectories(&self, count: usize) {
        self.pending_failed_trajectories
            .store(count as u64, Ordering::Relaxed);
    }

    /// Records isolated backoff for a specific `slice_kind` (never freezing other monitors).
    pub fn record_slice_failure(&self, slice_kind: &str) {
        let now = current_epoch_secs();
        if let Ok(mut map) = self.backoff_by_kind.write() {
            let entry = map.entry(slice_kind.to_string()).or_insert((0, 0));
            entry.0 = entry.0.saturating_add(1).min(6);
            let wait_secs = 60u64 * (1u64 << (entry.0 - 1));
            entry.1 = now.saturating_add(wait_secs);
        }
    }

    /// Clears isolated backoff for a `slice_kind` after a clean execution.
    pub fn reset_slice_backoff(&self, slice_kind: &str) {
        if let Ok(mut map) = self.backoff_by_kind.write() {
            map.remove(slice_kind);
        }
    }

    /// Returns `true` if `slice_kind` is currently cooling down in isolated backoff.
    #[must_use]
    pub fn is_slice_in_backoff(&self, slice_kind: &str) -> bool {
        let now = current_epoch_secs();
        self.backoff_by_kind
            .read()
            .ok()
            .and_then(|map| map.get(slice_kind).map(|(_, until)| now < *until))
            .unwrap_or(false)
    }

    /// Sets a synthetic idle timestamp (used in tests and simulation harnesses).
    pub fn set_idle_elapsed_secs_for_test(&self, idle_secs: u64) {
        let now_ns = self.boot_instant.elapsed().as_nanos() as u64;
        self.last_activity_mono_ns.store(now_ns, Ordering::Release);
        self.synthetic_idle_ns
            .store(idle_secs.saturating_mul(1_000_000_000), Ordering::Release);
        self.preempt_flag.store(false, Ordering::SeqCst);
    }

    /// Updates `CatnapConfigDto` safely, guarding against `NaN`/`Inf` floats.
    pub fn update_config(&self, next: CatnapConfigDto) -> CatnapConfigDto {
        let defaults = CatnapConfigDto::default();
        let max_gpu = if next.max_gpu_temp_c.is_finite() {
            next.max_gpu_temp_c.clamp(40.0, 80.0)
        } else {
            defaults.max_gpu_temp_c
        };
        let max_cpu = if next.max_cpu_load_pct.is_finite() {
            next.max_cpu_load_pct.clamp(5.0, 80.0)
        } else {
            defaults.max_cpu_load_pct
        };
        let max_budget = if next.max_daily_budget_usd.is_finite() {
            next.max_daily_budget_usd.clamp(0.0, 20.0)
        } else {
            defaults.max_daily_budget_usd
        };
        let sanitized = CatnapConfigDto {
            enabled: next.enabled,
            min_idle_secs: next.min_idle_secs.clamp(30, 3600),
            max_gpu_temp_c: max_gpu,
            max_cpu_load_pct: max_cpu,
            max_daily_budget_usd: max_budget,
            allow_free_cloud_improver: next.allow_free_cloud_improver,
            quiet_hours_enabled: next.quiet_hours_enabled,
            quiet_hours_start_hour: next.quiet_hours_start_hour % 24,
            quiet_hours_end_hour: next.quiet_hours_end_hour % 24,
        };
        if let Ok(mut cfg) = self.config.write() {
            *cfg = sanitized.clone();
        }
        sanitized
    }

    /// Returns current configuration snapshot.
    #[must_use]
    pub fn get_config(&self) -> CatnapConfigDto {
        self.config
            .read()
            .map(|c| c.clone())
            .unwrap_or_default()
    }

    /// Cycles deterministically through the 7 canonical Catnap slice kinds (round-robin).
    pub fn next_round_robin_slice_kind(&self) -> &'static str {
        let idx = self.next_rr_index.fetch_add(1, Ordering::Relaxed) as usize;
        ROUND_ROBIN_SLICES[idx % ROUND_ROBIN_SLICES.len()]
    }

    /// Computes effective idle seconds as `daemon_idle.min(host_idle)` when OS host idle is provided.
    #[must_use]
    pub fn effective_idle_elapsed_secs(&self, host_idle_secs: Option<u64>) -> u64 {
        let daemon_idle = self.idle_elapsed_secs();
        match host_idle_secs {
            Some(host_idle) => daemon_idle.min(host_idle),
            None => daemon_idle,
        }
    }

    /// Evaluates idle, thermal, concurrency, FinOps budget, and Quiet Hours gates cleanly,
    /// clamping daemon idle with optional OS host input idle seconds (`daemon_idle.min(host_idle)`),
    /// and allowing `0 MB VRAM` lightweight maintenance slices up to `68.0°C` (`< 72°C` Preventive).
    #[must_use]
    pub fn evaluate_gate_for_slice_with_host_idle(
        &self,
        active_conns: usize,
        gpu_temp_c: f32,
        cpu_load_pct: f32,
        current_hour: u8,
        slice_kind: Option<&str>,
        host_idle_secs: Option<u64>,
    ) -> (bool, String) {
        self.ensure_utc_day_current();
        let cfg = self.get_config();
        if !cfg.enabled {
            return (false, "Cochilos inteligentes desativados pelo operador.".to_string());
        }
        if active_conns > 0 {
            return (
                false,
                format!("{} requisição(ões) ativa(s) em atendimento.", active_conns),
            );
        }
        let idle_secs = self.effective_idle_elapsed_secs(host_idle_secs);
        if idle_secs < cfg.min_idle_secs {
            return (
                false,
                format!(
                    "Ociosidade atual ({idle_secs}s) abaixo do mínimo ({}s).",
                    cfg.min_idle_secs
                ),
            );
        }

        let is_light = slice_kind.map(is_lightweight_zero_vram_slice).unwrap_or(false);
        let effective_max_gpu = if is_light {
            cfg.max_gpu_temp_c.clamp(CATNAP_LIGHT_SLICE_MAX_TEMP_C, 71.0)
        } else {
            cfg.max_gpu_temp_c
        };

        if !gpu_temp_c.is_finite() || gpu_temp_c > effective_max_gpu {
            return (
                false,
                format!(
                    "GPU a {gpu_temp_c:.1}°C acima do limite térmico de cochilo ({effective_max_gpu:.1}°C)."
                ),
            );
        }
        if !cpu_load_pct.is_finite() || cpu_load_pct > cfg.max_cpu_load_pct {
            return (
                false,
                format!(
                    "CPU em {cpu_load_pct:.1}% acima do limite de ociosidade ({:.1}%).",
                    cfg.max_cpu_load_pct
                ),
            );
        }

        let spent = self.spent_today_usd();
        let budget_exhausted = if cfg.max_daily_budget_usd > 0.0 {
            spent >= cfg.max_daily_budget_usd - 1e-9
        } else {
            spent > 0.0
        };
        if budget_exhausted {
            return (
                false,
                format!(
                    "Teto financeiro diário (${:.2}) atingido.",
                    cfg.max_daily_budget_usd
                ),
            );
        }

        let quiet = is_within_quiet_hours(&cfg, current_hour);
        if quiet {
            return (
                true,
                "Liberado em modo silencioso (Quiet Hours ativo — zero notificações)."
                    .to_string(),
            );
        }
        (
            true,
            "Liberado: host ocioso, temperatura nominal e orçamento preservado.".to_string(),
        )
    }

    /// Evaluates idle, thermal, concurrency, FinOps budget, and Quiet Hours gates cleanly,
    /// allowing `0 MB VRAM` lightweight maintenance slices up to `68.0°C` (`< 72°C` Preventive).
    #[must_use]
    pub fn evaluate_gate_for_slice(
        &self,
        active_conns: usize,
        gpu_temp_c: f32,
        cpu_load_pct: f32,
        current_hour: u8,
        slice_kind: Option<&str>,
    ) -> (bool, String) {
        self.evaluate_gate_for_slice_with_host_idle(
            active_conns,
            gpu_temp_c,
            cpu_load_pct,
            current_hour,
            slice_kind,
            None,
        )
    }

    /// Evaluates standard gates (`slice_kind = None`).
    #[must_use]
    pub fn evaluate_gate(
        &self,
        active_conns: usize,
        gpu_temp_c: f32,
        cpu_load_pct: f32,
        current_hour: u8,
    ) -> (bool, String) {
        self.evaluate_gate_for_slice(active_conns, gpu_temp_c, cpu_load_pct, current_hour, None)
    }

    /// Hysteresis check for an already-running slice (`max_gpu_temp_c + 5.0°C`, capped below `72.0°C`).
    /// Rejects non-finite (`NaN`/`Inf`) temperatures immediately.
    #[must_use]
    pub fn check_thermal_abort_in_flight(&self, current_gpu_temp_c: f32) -> bool {
        let base_max = if self.active_slice_is_light.load(Ordering::Acquire) {
            self.get_config().max_gpu_temp_c.clamp(CATNAP_LIGHT_SLICE_MAX_TEMP_C, 71.0)
        } else {
            self.get_config().max_gpu_temp_c
        };
        let abort_threshold = (base_max + CATNAP_HYSTERESIS_BAND_C).min(72.0);
        if !current_gpu_temp_c.is_finite() || current_gpu_temp_c > abort_threshold {
            if let Ok(mut st) = self.state_label.write() {
                *st = "preempted_thermal".to_string();
            }
            return true;
        }
        false
    }

    /// Seconds elapsed since last recorded user/daemon activity (monotonic clock).
    #[must_use]
    pub fn idle_elapsed_secs(&self) -> u64 {
        let now_ns = self.boot_instant.elapsed().as_nanos() as u64;
        let last_ns = self.last_activity_mono_ns.load(Ordering::Acquire);
        let synthetic_ns = self.synthetic_idle_ns.load(Ordering::Acquire);
        now_ns
            .saturating_sub(last_ns)
            .saturating_add(synthetic_ns)
            / 1_000_000_000
    }

    /// Dollars spent today on shadow probing.
    #[must_use]
    pub fn spent_today_usd(&self) -> f64 {
        self.ensure_utc_day_current();
        (self.spent_today_micro_usd.load(Ordering::Relaxed) as f64) / 1_000_000.0
    }

    /// Produces a full `CatnapStateDto` telemetry snapshot clamping idle by optional OS host idle.
    #[must_use]
    pub fn snapshot_state_with_host_idle(&self, host_idle_secs: Option<u64>) -> CatnapStateDto {
        self.ensure_utc_day_current();
        let state = self
            .state_label
            .read()
            .map(|s| s.clone())
            .unwrap_or_else(|_| "standby".to_string());
        let cursor = self
            .last_cursor_checkpoint
            .read()
            .map(|c| c.clone())
            .unwrap_or_else(|_| "cursor_init".to_string());
        let preempt_ms = f64::from_bits(self.last_preemption_latency_bits.load(Ordering::Relaxed));

        CatnapStateDto {
            state,
            idle_elapsed_secs: self.effective_idle_elapsed_secs(host_idle_secs),
            last_preemption_latency_ms: preempt_ms,
            slices_completed_today: self.slices_completed_today.load(Ordering::Relaxed),
            spent_today_usd: self.spent_today_usd(),
            last_cursor_checkpoint: cursor,
            pending_failed_trajectories: self
                .pending_failed_trajectories
                .load(Ordering::Relaxed) as usize,
            config: self.get_config(),
        }
    }

    /// Produces a full `CatnapStateDto` telemetry snapshot.
    #[must_use]
    pub fn snapshot_state(&self) -> CatnapStateDto {
        self.snapshot_state_with_host_idle(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_catnap_host_idle_overrides_stale_daemon_idle() {
        let monitor = CatnapMonitor::new(CatnapConfigDto {
            enabled: true,
            min_idle_secs: 180,
            max_gpu_temp_c: 60.0,
            max_cpu_load_pct: 50.0,
            max_daily_budget_usd: 2.0,
            allow_free_cloud_improver: false,
            quiet_hours_enabled: false,
            quiet_hours_start_hour: 0,
            quiet_hours_end_hour: 0,
        });
        monitor.set_idle_elapsed_secs_for_test(300);

        assert_eq!(monitor.effective_idle_elapsed_secs(None), 300);
        assert_eq!(monitor.effective_idle_elapsed_secs(Some(15)), 15);
        assert_eq!(monitor.effective_idle_elapsed_secs(Some(900)), 300);

        let (allowed_no_host, _) =
            monitor.evaluate_gate_for_slice_with_host_idle(0, 42.0, 10.0, 12, None, None);
        assert!(allowed_no_host);

        let (allowed_with_host, reason) =
            monitor.evaluate_gate_for_slice_with_host_idle(0, 42.0, 10.0, 12, None, Some(15));
        assert!(!allowed_with_host);
        assert!(reason.contains("15s"));

        let snap = monitor.snapshot_state_with_host_idle(Some(15));
        assert_eq!(snap.idle_elapsed_secs, 15);
    }

    #[test]
    fn test_catnap_nan_and_budget_exhaustion_guards() {
        let monitor = CatnapMonitor::new(CatnapConfigDto {
            enabled: true,
            min_idle_secs: 30,
            max_gpu_temp_c: 60.0,
            max_cpu_load_pct: 50.0,
            max_daily_budget_usd: 1.0,
            allow_free_cloud_improver: false,
            quiet_hours_enabled: false,
            quiet_hours_start_hour: 0,
            quiet_hours_end_hour: 0,
        });
        monitor.set_idle_elapsed_secs_for_test(120);

        // NaN thermal / CPU sensor readings must fail closed
        assert!(!monitor.evaluate_gate(0, f32::NAN, 10.0, 12).0);
        assert!(!monitor.evaluate_gate(0, 45.0, f32::NAN, 12).0);
        assert!(monitor.check_thermal_abort_in_flight(f32::NAN));

        // NaN config update falls back cleanly
        let sanitized = monitor.update_config(CatnapConfigDto {
            max_gpu_temp_c: f32::NAN,
            max_cpu_load_pct: f32::INFINITY,
            max_daily_budget_usd: f64::NAN,
            ..monitor.get_config()
        });
        assert!(sanitized.max_gpu_temp_c.is_finite());
        assert!(sanitized.max_cpu_load_pct.is_finite());
        assert!(sanitized.max_daily_budget_usd.is_finite());

        // Exact daily budget exhaustion blocks next paid run; NaN cost doesn't corrupt spend
        monitor.update_config(CatnapConfigDto {
            enabled: true,
            min_idle_secs: 30,
            max_gpu_temp_c: 60.0,
            max_cpu_load_pct: 50.0,
            max_daily_budget_usd: 1.0,
            allow_free_cloud_improver: false,
            quiet_hours_enabled: false,
            quiet_hours_start_hour: 0,
            quiet_hours_end_hour: 0,
        });
        monitor.record_slice_completed("c1", f64::NAN);
        assert_eq!(monitor.spent_today_usd(), 0.0);
        monitor.record_slice_completed("c2", 1.0);
        assert!(!monitor.evaluate_gate(0, 45.0, 10.0, 12).0);
    }
}
