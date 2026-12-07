//! Host Resource Governor & Backpressure Queue (`v0.9.7+1`).
//!
//! Coordinates background loops (`Catnap`, `Google Proactive Pulse`, `Wiki Sync`)
//! against real sustained CPU load, GPU utilization/thermals, and RAM headroom so
//! Souls Engine avoids competing with user foreground workloads.

use std::collections::HashMap;
use std::sync::RwLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use souls_protocol::{
    DeferredTaskSummaryDto, HostPressureState, ResourceGovernorSnapshotDto,
};

/// Resource intensity class for background work evaluated by `HostResourceGovernor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackgroundWorkClass {
    /// Very fast read/check operations (`< 50ms`, `0 MB VRAM`).
    Lightweight,
    /// Periodic network/disk scans (`Google Pulse`, `Wiki Sync`).
    Standard,
    /// Heavy background maintenance (`Catnap` local SLM/synthesis slices).
    Heavy,
}

/// Threshold configuration governing host pressure classification and drain hysteresis.
#[derive(Debug, Clone, PartialEq)]
pub struct ResourceGovernorConfig {
    pub heavy_cpu_ema_pct: f32,
    pub quiet_cpu_ema_pct: f32,
    pub heavy_gpu_util_pct: f32,
    pub quiet_gpu_util_pct: f32,
    pub heavy_gpu_temp_c: f32,
    pub quiet_gpu_temp_c: f32,
    pub min_free_ram_pct_heavy: f32,
    pub min_free_ram_pct_quiet: f32,
    pub quiet_hysteresis_secs: u64,
}

impl Default for ResourceGovernorConfig {
    fn default() -> Self {
        Self {
            heavy_cpu_ema_pct: 45.0,
            quiet_cpu_ema_pct: 25.0,
            heavy_gpu_util_pct: 60.0,
            quiet_gpu_util_pct: 35.0,
            heavy_gpu_temp_c: 74.0,
            quiet_gpu_temp_c: 68.0,
            min_free_ram_pct_heavy: 12.0,
            min_free_ram_pct_quiet: 20.0,
            quiet_hysteresis_secs: 20,
        }
    }
}

#[derive(Debug, Clone)]
struct DeferredEntry {
    task_key: String,
    priority: u8,
    defer_count: u32,
    reason_pt: String,
    deferred_since_epoch: i64,
}

#[derive(Debug)]
struct GovernorInner {
    config: ResourceGovernorConfig,
    pressure_state: HostPressureState,
    host_cpu_load_pct: f32,
    host_cpu_ema_pct: f32,
    gpu_util_pct: f32,
    gpu_temp_c: f32,
    ram_free_pct: f32,
    ram_available_mb: u64,
    ram_total_mb: u64,
    quiet_since: Option<Instant>,
    reason_pt: String,
    deferred: HashMap<String, DeferredEntry>,
}

fn current_epoch_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(1_700_000_000)
}

/// Thread-safe governor that tracks host resource pressure and coalesces deferred work.
#[derive(Debug)]
pub struct HostResourceGovernor {
    inner: RwLock<GovernorInner>,
}

impl Default for HostResourceGovernor {
    fn default() -> Self {
        Self::new(ResourceGovernorConfig::default())
    }
}

impl HostResourceGovernor {
    /// Creates a new `HostResourceGovernor` assuming an initially quiet host.
    #[must_use]
    pub fn new(config: ResourceGovernorConfig) -> Self {
        Self {
            inner: RwLock::new(GovernorInner {
                config,
                pressure_state: HostPressureState::Quiet,
                host_cpu_load_pct: 0.0,
                host_cpu_ema_pct: 0.0,
                gpu_util_pct: 0.0,
                gpu_temp_c: 0.0,
                ram_free_pct: 100.0,
                ram_available_mb: 0,
                ram_total_mb: 0,
                quiet_since: Some(Instant::now()),
                reason_pt: "Sistema ocioso e liberado para tarefas em segundo plano.".to_string(),
                deferred: HashMap::new(),
            }),
        }
    }

    /// Updates governor state from current host CPU, GPU, thermal, RAM, and connection telemetry.
    #[allow(clippy::too_many_arguments)]
    pub fn record_telemetry(
        &self,
        cpu_instant_pct: f32,
        cpu_ema_pct: f32,
        gpu_util_pct: f32,
        gpu_temp_c: f32,
        ram_avail_mb: u64,
        ram_total_mb: u64,
        active_conns: usize,
    ) {
        self.record_telemetry_at(
            cpu_instant_pct,
            cpu_ema_pct,
            gpu_util_pct,
            gpu_temp_c,
            ram_avail_mb,
            ram_total_mb,
            active_conns,
            Instant::now(),
        );
    }

    /// Deterministic variant of `record_telemetry` accepting a caller-supplied `Instant`.
    #[allow(clippy::too_many_arguments)]
    pub fn record_telemetry_at(
        &self,
        cpu_instant_pct: f32,
        cpu_ema_pct: f32,
        gpu_util_pct: f32,
        gpu_temp_c: f32,
        ram_avail_mb: u64,
        ram_total_mb: u64,
        active_conns: usize,
        now: Instant,
    ) {
        let safe_cpu_inst = if cpu_instant_pct.is_finite() {
            cpu_instant_pct.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let safe_cpu_ema = if cpu_ema_pct.is_finite() {
            cpu_ema_pct.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let safe_gpu_util = if gpu_util_pct.is_finite() {
            gpu_util_pct.clamp(0.0, 100.0)
        } else {
            0.0
        };
        let safe_gpu_temp = if gpu_temp_c.is_finite() {
            gpu_temp_c.max(0.0)
        } else {
            0.0
        };
        let ram_free_pct = if ram_total_mb > 0 {
            ((ram_avail_mb as f32) / (ram_total_mb as f32) * 100.0).clamp(0.0, 100.0)
        } else {
            100.0
        };

        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        let cfg = guard.config.clone();

        let heavy_reasons: Vec<String> = [
            (safe_cpu_ema >= cfg.heavy_cpu_ema_pct)
                .then(|| format!("CPU sustentada em {safe_cpu_ema:.1}%")),
            (safe_gpu_util >= cfg.heavy_gpu_util_pct)
                .then(|| format!("GPU em {safe_gpu_util:.0}%")),
            (safe_gpu_temp >= cfg.heavy_gpu_temp_c)
                .then(|| format!("Temperatura GPU em {safe_gpu_temp:.1}°C")),
            (ram_total_mb > 0 && ram_free_pct < cfg.min_free_ram_pct_heavy)
                .then(|| format!("RAM livre em {ram_free_pct:.1}%")),
        ]
        .into_iter()
        .flatten()
        .collect();

        let is_quiet = heavy_reasons.is_empty()
            && active_conns == 0
            && safe_cpu_ema < cfg.quiet_cpu_ema_pct
            && safe_gpu_util < cfg.quiet_gpu_util_pct
            && (safe_gpu_temp == 0.0 || safe_gpu_temp < cfg.quiet_gpu_temp_c)
            && (ram_total_mb == 0 || ram_free_pct >= cfg.min_free_ram_pct_quiet);

        let (next_state, reason_pt) = if !heavy_reasons.is_empty() {
            (
                HostPressureState::HeavyLoad,
                format!("Carga elevada no PC ({}).", heavy_reasons.join(", ")),
            )
        } else if is_quiet {
            (
                HostPressureState::Quiet,
                "PC ocioso abaixo dos limites de CPU, GPU e RAM.".to_string(),
            )
        } else {
            let reason = if active_conns > 0 {
                format!("Uso interativo ativo ({active_conns} conexão(ões) em curso).")
            } else {
                format!(
                    "Uso moderado (CPU EMA {safe_cpu_ema:.1}%, GPU {safe_gpu_util:.0}%)."
                )
            };
            (HostPressureState::Active, reason)
        };

        if next_state == HostPressureState::Quiet {
            if guard.quiet_since.is_none() {
                guard.quiet_since = Some(now);
            }
        } else {
            guard.quiet_since = None;
        }

        guard.pressure_state = next_state;
        guard.host_cpu_load_pct = safe_cpu_inst;
        guard.host_cpu_ema_pct = safe_cpu_ema;
        guard.gpu_util_pct = safe_gpu_util;
        guard.gpu_temp_c = safe_gpu_temp;
        guard.ram_free_pct = ram_free_pct;
        guard.ram_available_mb = ram_avail_mb;
        guard.ram_total_mb = ram_total_mb;
        guard.reason_pt = reason_pt;
    }

    fn quiet_streak_secs_at(guard: &GovernorInner, now: Instant) -> u64 {
        match (guard.pressure_state, guard.quiet_since) {
            (HostPressureState::Quiet, Some(since)) => now.saturating_duration_since(since).as_secs(),
            _ => 0,
        }
    }

    /// Evaluates whether background work of `class` should execute immediately or be deferred.
    pub fn evaluate_work(&self, class: BackgroundWorkClass) -> Result<(), String> {
        self.evaluate_work_at(class, Instant::now())
    }

    /// Deterministic `evaluate_work` accepting a caller-supplied `Instant`.
    pub fn evaluate_work_at(&self, class: BackgroundWorkClass, now: Instant) -> Result<(), String> {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        match guard.pressure_state {
            HostPressureState::HeavyLoad => {
                let critical_lightweight = class == BackgroundWorkClass::Lightweight
                    && ((guard.ram_total_mb > 0 && guard.ram_free_pct < 10.0)
                        || guard.gpu_temp_c >= 80.0);
                if class == BackgroundWorkClass::Lightweight && !critical_lightweight {
                    Ok(())
                } else {
                    Err(format!(
                        "Represado pelo governador de recursos: {}",
                        guard.reason_pt
                    ))
                }
            }
            HostPressureState::Active => {
                if class == BackgroundWorkClass::Lightweight {
                    Ok(())
                } else {
                    Err(format!(
                        "Aguardando ociosidade para tarefa em segundo plano: {}",
                        guard.reason_pt
                    ))
                }
            }
            HostPressureState::Quiet => {
                if class == BackgroundWorkClass::Lightweight {
                    return Ok(());
                }
                let streak = Self::quiet_streak_secs_at(&guard, now);
                if streak >= guard.config.quiet_hysteresis_secs {
                    Ok(())
                } else {
                    Err(format!(
                        "Estabilizando janela silenciosa ({streak}s / {}s).",
                        guard.config.quiet_hysteresis_secs
                    ))
                }
            }
        }
    }

    /// Records a deferred task key, coalescing duplicates and retaining the highest priority.
    pub fn defer_task(&self, task_key: &str, priority: u8, reason_pt: &str) {
        let key = task_key.trim();
        if key.is_empty() {
            return;
        }
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        let now_epoch = current_epoch_secs();
        match guard.deferred.get_mut(key) {
            Some(existing) => {
                existing.defer_count = existing.defer_count.saturating_add(1);
                existing.priority = existing.priority.max(priority);
                existing.reason_pt = reason_pt.to_string();
            }
            None => {
                guard.deferred.insert(
                    key.to_string(),
                    DeferredEntry {
                        task_key: key.to_string(),
                        priority,
                        defer_count: 1,
                        reason_pt: reason_pt.to_string(),
                        deferred_since_epoch: now_epoch,
                    },
                );
            }
        }
    }

    /// Pops at most one highest-priority deferred task key when the host has stabilized in `Quiet`.
    pub fn take_next_deferred_if_ready(&self) -> Option<String> {
        self.take_next_deferred_if_ready_at(Instant::now())
    }

    /// Deterministic `take_next_deferred_if_ready` accepting a caller-supplied `Instant`.
    pub fn take_next_deferred_if_ready_at(&self, now: Instant) -> Option<String> {
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        let streak = Self::quiet_streak_secs_at(&guard, now);
        if guard.pressure_state != HostPressureState::Quiet
            || streak < guard.config.quiet_hysteresis_secs
        {
            return None;
        }
        let best_key = guard
            .deferred
            .values()
            .max_by_key(|e| (e.priority, std::cmp::Reverse(e.deferred_since_epoch)))
            .map(|e| e.task_key.clone())?;
        guard.deferred.remove(&best_key);
        Some(best_key)
    }

    /// Clears a task key from the deferred queue after normal execution.
    pub fn clear_deferred(&self, task_key: &str) -> bool {
        let mut guard = self.inner.write().unwrap_or_else(|e| e.into_inner());
        guard.deferred.remove(task_key.trim()).is_some()
    }

    /// Returns the live snapshot for telemetry and dashboard endpoints.
    #[must_use]
    pub fn snapshot(&self) -> ResourceGovernorSnapshotDto {
        self.snapshot_at(Instant::now())
    }

    /// Deterministic snapshot using caller-supplied `Instant`.
    #[must_use]
    pub fn snapshot_at(&self, now: Instant) -> ResourceGovernorSnapshotDto {
        let guard = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let mut deferred_tasks: Vec<DeferredTaskSummaryDto> = guard
            .deferred
            .values()
            .map(|e| DeferredTaskSummaryDto {
                task_key: e.task_key.clone(),
                priority: e.priority,
                defer_count: e.defer_count,
                reason_pt: e.reason_pt.clone(),
                deferred_since_epoch: e.deferred_since_epoch,
            })
            .collect();
        deferred_tasks.sort_by_key(|d| std::cmp::Reverse(d.priority));

        ResourceGovernorSnapshotDto {
            pressure_state: guard.pressure_state,
            host_cpu_load_pct: guard.host_cpu_load_pct,
            host_cpu_ema_pct: guard.host_cpu_ema_pct,
            gpu_util_pct: guard.gpu_util_pct,
            gpu_temp_c: guard.gpu_temp_c,
            ram_free_pct: guard.ram_free_pct,
            ram_available_mb: guard.ram_available_mb,
            ram_total_mb: guard.ram_total_mb,
            quiet_streak_secs: Self::quiet_streak_secs_at(&guard, now),
            hysteresis_secs: guard.config.quiet_hysteresis_secs,
            deferred_tasks,
            reason_pt: guard.reason_pt.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_heavy_load_coalesces_defers_and_drains_one_per_tick_after_hysteresis() {
        let cfg = ResourceGovernorConfig {
            quiet_hysteresis_secs: 20,
            ..Default::default()
        };
        let gov = HostResourceGovernor::new(cfg);
        let t0 = Instant::now();

        // Heavy sustained CPU -> HeavyLoad
        gov.record_telemetry_at(72.0, 58.0, 20.0, 55.0, 16_000, 32_768, 0, t0);
        let snap_heavy = gov.snapshot_at(t0);
        assert_eq!(snap_heavy.pressure_state, HostPressureState::HeavyLoad);
        assert_eq!(snap_heavy.quiet_streak_secs, 0);

        assert!(gov.evaluate_work_at(BackgroundWorkClass::Lightweight, t0).is_ok());
        assert!(gov.evaluate_work_at(BackgroundWorkClass::Standard, t0).is_err());
        assert!(gov.evaluate_work_at(BackgroundWorkClass::Heavy, t0).is_err());

        // Coalesce 10 repeated defers on same key + one lower-priority key
        for _ in 0..10 {
            gov.defer_task("google_proactive_pulse", 8, "CPU em 58%");
        }
        gov.defer_task("catnap_micro_slice", 3, "CPU em 58%");

        let snap_q = gov.snapshot_at(t0);
        assert_eq!(snap_q.deferred_tasks.len(), 2);
        assert_eq!(snap_q.deferred_tasks[0].task_key, "google_proactive_pulse");
        assert_eq!(snap_q.deferred_tasks[0].defer_count, 10);

        // Transitions to Quiet at t1, but hysteresis (20s) is not yet met
        let t1 = t0 + Duration::from_secs(5);
        gov.record_telemetry_at(8.0, 12.0, 5.0, 48.0, 20_000, 32_768, 0, t1);
        assert_eq!(gov.snapshot_at(t1).pressure_state, HostPressureState::Quiet);
        assert!(gov.evaluate_work_at(BackgroundWorkClass::Heavy, t1 + Duration::from_secs(10)).is_err());
        assert!(gov.take_next_deferred_if_ready_at(t1 + Duration::from_secs(10)).is_none());

        // Once quiet >= 20s, drains strictly 1 task at a time in priority order
        let t_ready = t1 + Duration::from_secs(21);
        assert!(gov.evaluate_work_at(BackgroundWorkClass::Heavy, t_ready).is_ok());
        assert_eq!(
            gov.take_next_deferred_if_ready_at(t_ready).as_deref(),
            Some("google_proactive_pulse")
        );
        assert_eq!(
            gov.take_next_deferred_if_ready_at(t_ready).as_deref(),
            Some("catnap_micro_slice")
        );
        assert!(gov.take_next_deferred_if_ready_at(t_ready).is_none());
    }

    #[test]
    fn test_interactive_connections_yield_active_and_block_heavy_work() {
        let gov = HostResourceGovernor::default();
        let t0 = Instant::now();
        gov.record_telemetry_at(10.0, 10.0, 5.0, 45.0, 20_000, 32_768, 2, t0);
        assert_eq!(gov.snapshot_at(t0).pressure_state, HostPressureState::Active);
        assert!(gov.evaluate_work_at(BackgroundWorkClass::Lightweight, t0).is_ok());
        assert!(gov.evaluate_work_at(BackgroundWorkClass::Standard, t0).is_err());
        assert!(gov.evaluate_work_at(BackgroundWorkClass::Heavy, t0).is_err());
    }
}
