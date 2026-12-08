//! Thread-safe shared application state and RAII connection tracking for `souls_server`.
//!
//! Enforces:
//! - Clean, immutable references on the hot-path (no state Mutex for GGUF handles;
//!   lifetime managed by `InferenceRuntime`).
//! - RAII `ConnectionGuard` guaranteeing zero leakage of active connection counters.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use souls_core::PseudonymSessionStore;
use souls_inference_runtime::{InferenceRuntime, ManagedEmbeddingServer};
use souls_llm_cloud_arena::CloudArenaCoordinator;
use souls_memory::SoulsMemoryStore;
use souls_model_router::ParetoBanditRouter;
use souls_protocol::McpGovernanceOverridesDto;

/// RAII Guard that increments active connection count on creation
/// and atomically decrements it on drop, preventing leaks on early returns or panics.
#[derive(Debug)]
pub struct ConnectionGuard {
    counter: Arc<AtomicUsize>,
}

impl ConnectionGuard {
    /// Creates a new guard and increments the active connection counter.
    pub fn new(counter: Arc<AtomicUsize>) -> Self {
        counter.fetch_add(1, Ordering::SeqCst);
        Self { counter }
    }
}

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.counter.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Zero-overhead RAII marker for passive observability endpoints (`/health`, `/telemetry`,
/// `/harness/overview`, `/harness/cues`) that must neither count as active load nor
/// reset Catnap idle time.
#[derive(Debug)]
pub struct PassiveConnectionGuard;

/// Thread-safe, atomically persisted store for MCP Governance overrides
/// (`disabled_tools` and `domain_overrides`).
#[derive(Debug)]
pub struct McpGovernanceStore {
    path: PathBuf,
    state: std::sync::RwLock<McpGovernanceOverridesDto>,
}

impl McpGovernanceStore {
    /// Opens or initializes an `McpGovernanceStore` at `path`.
    pub fn open(path: PathBuf) -> Self {
        let initial = std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<McpGovernanceOverridesDto>(&raw).ok())
            .map(Self::normalize_dto)
            .unwrap_or_default();
        Self {
            path,
            state: std::sync::RwLock::new(initial),
        }
    }

    /// Normalizes tool identifiers, removes blanks/duplicates, and keeps deterministic ordering.
    fn normalize_dto(mut dto: McpGovernanceOverridesDto) -> McpGovernanceOverridesDto {
        let deduped: BTreeSet<String> = dto
            .disabled_tools
            .into_iter()
            .map(|t| crate::mcp::dispatcher::normalize_tool_name(t.trim()).to_string())
            .filter(|t| !t.is_empty())
            .collect();
        dto.disabled_tools = deduped.into_iter().collect();

        dto.domain_overrides = dto
            .domain_overrides
            .into_iter()
            .filter_map(|(k, v)| {
                let kt = k.trim().to_string();
                let vt = v.trim().to_string();
                if kt.is_empty() || vt.is_empty() {
                    None
                } else {
                    Some((kt, vt))
                }
            })
            .collect();
        dto
    }

    /// Returns a cloned snapshot of the current MCP governance policy.
    pub fn snapshot(&self) -> McpGovernanceOverridesDto {
        self.state
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Checks whether a canonical tool name is currently disabled.
    pub fn is_tool_disabled(&self, canonical_tool: &str) -> bool {
        let norm = crate::mcp::dispatcher::normalize_tool_name(canonical_tool.trim());
        let guard = self.state.read().unwrap_or_else(|e| e.into_inner());
        guard.disabled_tools.iter().any(|t| t == norm)
    }

    /// Updates and atomically persists the governance overrides to disk.
    pub fn update(&self, next: McpGovernanceOverridesDto) -> Result<McpGovernanceOverridesDto, String> {
        let normalized = Self::normalize_dto(next);
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create MCP governance directory: {e}"))?;
        }
        let encoded = serde_json::to_string_pretty(&normalized)
            .map_err(|e| format!("Failed to serialize MCP governance overrides: {e}"))?;
        let tmp_path = self.path.with_extension(format!(
            "tmp.{}.json",
            std::process::id()
        ));
        std::fs::write(&tmp_path, format!("{encoded}\n"))
            .map_err(|e| format!("Failed to write temp MCP governance file: {e}"))?;
        if self.path.exists() {
            let _ = std::fs::remove_file(&self.path);
        }
        if let Err(err) = std::fs::rename(&tmp_path, &self.path) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(format!("Failed to persist MCP governance file: {err}"));
        }

        let mut guard = self.state.write().unwrap_or_else(|e| e.into_inner());
        *guard = normalized.clone();
        Ok(normalized)
    }
}

/// Thread-safe immutable application state shared across Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub memory: Arc<SoulsMemoryStore>,
    pub runtime: Arc<InferenceRuntime>,
    pub router: Arc<ParetoBanditRouter>,
    pub cloud_arena: Arc<CloudArenaCoordinator>,
    pub mcp_sessions: Arc<crate::mcp::McpSessionManager>,
    pub mcp_governance: Arc<McpGovernanceStore>,
    pub inventory_downloader: Arc<souls_llm_inventory::DownloadManager>,
    pub hf_client: Arc<souls_llm_inventory::HuggingFaceClient>,
    pub local_arena: Arc<tokio::sync::Mutex<souls_llm_local_arena::ArenaRunner>>,
    pub research: Arc<crate::research_hub::ResearchIndex>,
    pub google_hub: Arc<crate::google_hub::GoogleHubService>,
    pub evolutive_harness: Arc<crate::routes::harness::EvolutiveHarnessService>,
    pub anthropophagy: Arc<crate::anthropophagy_hub::AnthropophagyService>,
    pub pseudonym_store: Arc<PseudonymSessionStore>,
    pub embedding_server: Arc<ManagedEmbeddingServer>,
    pub resource_governor: Arc<souls_core::HostResourceGovernor>,
    telemetry_slow_cache: Arc<tokio::sync::RwLock<Option<(Instant, serde_json::Value)>>>,
    state_ro_pool: Arc<tokio::sync::RwLock<Option<(PathBuf, sqlx::SqlitePool)>>>,
    vault_ro_pool: Arc<tokio::sync::RwLock<Option<(PathBuf, sqlx::SqlitePool)>>>,
    shutdown_tx: Arc<tokio::sync::watch::Sender<bool>>,
    shutdown_rx: tokio::sync::watch::Receiver<bool>,
    active_connections: Arc<AtomicUsize>,
    start_time: Instant,
    telemetry_tx: tokio::sync::broadcast::Sender<String>,
    telemetry_last_json: Arc<std::sync::RwLock<Option<String>>>,
    telemetry_collector_started: Arc<AtomicBool>,
}

impl AppState {
    /// Constructs a new AppState with provided engine components.
    pub fn new(
        memory: Arc<SoulsMemoryStore>,
        runtime: Arc<InferenceRuntime>,
        router: Arc<ParetoBanditRouter>,
        cloud_arena: Arc<CloudArenaCoordinator>,
        anthropophagy: Arc<crate::anthropophagy_hub::AnthropophagyService>,
    ) -> Self {
        let gov_path = crate::resolve_data_dir()
            .join("config")
            .join("mcp_governance.json");
        let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let (telemetry_tx, _) = tokio::sync::broadcast::channel(32);
        Self {
            memory,
            runtime,
            router,
            cloud_arena,
            mcp_sessions: Arc::new(crate::mcp::McpSessionManager::new()),
            mcp_governance: Arc::new(McpGovernanceStore::open(gov_path)),
            inventory_downloader: Arc::new(souls_llm_inventory::DownloadManager::new()),
            hf_client: Arc::new(souls_llm_inventory::HuggingFaceClient::new()),
            local_arena: Arc::new(tokio::sync::Mutex::new(souls_llm_local_arena::ArenaRunner::new())),
            research: Arc::new(crate::research_hub::ResearchIndex::new(crate::research_hub::ResearchRoots::from_system())),
            google_hub: Arc::new(crate::google_hub::GoogleHubService::from_system()),
            evolutive_harness: Arc::new(crate::routes::harness::EvolutiveHarnessService::from_system()),
            anthropophagy,
            pseudonym_store: Arc::new(PseudonymSessionStore::new()),
            embedding_server: Arc::new(ManagedEmbeddingServer::default()),
            resource_governor: Arc::new(souls_core::HostResourceGovernor::default()),
            telemetry_slow_cache: Arc::new(tokio::sync::RwLock::new(None)),
            state_ro_pool: Arc::new(tokio::sync::RwLock::new(None)),
            vault_ro_pool: Arc::new(tokio::sync::RwLock::new(None)),
            shutdown_tx: Arc::new(shutdown_tx),
            shutdown_rx,
            active_connections: Arc::new(AtomicUsize::new(0)),
            start_time: Instant::now(),
            telemetry_tx,
            telemetry_last_json: Arc::new(std::sync::RwLock::new(None)),
            telemetry_collector_started: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Overrides the `McpGovernanceStore` file path for isolated unit/integration tests.
    pub fn with_mcp_governance_path(mut self, path: PathBuf) -> Self {
        self.mcp_governance = Arc::new(McpGovernanceStore::open(path));
        self
    }

    /// Returns a cloned watch receiver notified when daemon shutdown starts.
    pub fn subscribe_shutdown(&self) -> tokio::sync::watch::Receiver<bool> {
        self.shutdown_rx.clone()
    }

    /// Signals all cooperative background loops and SSE streams to exit cleanly.
    pub fn trigger_shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
    }

    /// Returns a cached read-only SQLite pool for `heuristic_vault.db`.
    pub async fn get_vault_ro_pool(&self, vault_path: &Path) -> Result<sqlx::SqlitePool, String> {
        {
            let guard = self.vault_ro_pool.read().await;
            if let Some((cached_path, pool)) = guard.as_ref() {
                if cached_path == vault_path && !pool.is_closed() {
                    return Ok(pool.clone());
                }
            }
        }
        let conn_str = format!(
            "sqlite://{}?mode=ro",
            vault_path.to_string_lossy().replace('\\', "/")
        );
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(2)
            .connect(&conn_str)
            .await
            .map_err(|e| e.to_string())?;
        let mut guard = self.vault_ro_pool.write().await;
        if let Some((cached_path, existing)) = guard.as_ref() {
            if cached_path == vault_path && !existing.is_closed() {
                pool.close().await;
                return Ok(existing.clone());
            }
        }
        *guard = Some((vault_path.to_path_buf(), pool.clone()));
        Ok(pool)
    }

    /// Closes the cached read-only vault SQLite pool during graceful shutdown.
    pub async fn close_vault_ro_pool(&self) {
        let taken_state = {
            let mut guard = self.state_ro_pool.write().await;
            guard.take()
        };
        if let Some((_, pool)) = taken_state {
            pool.close().await;
        }
        let taken = {
            let mut guard = self.vault_ro_pool.write().await;
            guard.take()
        };
        if let Some((_, pool)) = taken {
            pool.close().await;
        }
    }

    /// Overrides the `AnthropophagyService` instance for isolated unit/integration tests.
    pub fn with_anthropophagy(
        mut self,
        anthropophagy: Arc<crate::anthropophagy_hub::AnthropophagyService>,
    ) -> Self {
        self.anthropophagy = anthropophagy;
        self
    }

    /// Overrides the `GoogleHubService` instance for isolated unit/integration tests.
    pub fn with_google_hub(mut self, google_hub: Arc<crate::google_hub::GoogleHubService>) -> Self {
        self.google_hub = google_hub;
        self
    }

    /// Overrides the `EvolutiveHarnessService` instance for isolated unit/integration tests.
    pub fn with_evolutive_harness(
        mut self,
        evolutive_harness: Arc<crate::routes::harness::EvolutiveHarnessService>,
    ) -> Self {
        self.evolutive_harness = evolutive_harness;
        self
    }

    /// Acquires an RAII connection guard incrementing active connections AND signaling
    /// real user/agent work activity (`< 1 ms` Catnap preemption).
    #[inline]
    pub fn acquire_connection(&self) -> ConnectionGuard {
        self.evolutive_harness.notify_activity();
        ConnectionGuard::new(Arc::clone(&self.active_connections))
    }

    /// Acquires a passive observability marker guard (health/telemetry polling)
    /// WITHOUT incrementing `active_connections`, resetting Catnap idle time, or causing preemption.
    #[inline]
    pub fn acquire_passive_connection(&self) -> PassiveConnectionGuard {
        PassiveConnectionGuard
    }

    /// Returns the current number of active HTTP connections.
    #[inline]
    pub fn active_connections(&self) -> usize {
        self.active_connections.load(Ordering::SeqCst)
    }

    /// Returns the uptime of the server in seconds.
    #[inline]
    pub fn uptime_secs(&self) -> u64 {
        self.start_time.elapsed().as_secs()
    }

    /// Subscribes to the shared Whisper-Quiet telemetry broadcast channel.
    /// Returns `(receiver, cached_last_json, should_spawn_central_collector)`.
    pub fn subscribe_telemetry(
        &self,
    ) -> (
        tokio::sync::broadcast::Receiver<String>,
        Option<String>,
        bool,
    ) {
        let rx = self.telemetry_tx.subscribe();
        let cached = self
            .telemetry_last_json
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let should_spawn = self
            .telemetry_collector_started
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok();
        (rx, cached, should_spawn)
    }

    /// Caches and broadcasts a serialized telemetry snapshot to all active SSE subscribers.
    pub fn publish_telemetry_snapshot(&self, payload: String) {
        {
            let mut guard = self
                .telemetry_last_json
                .write()
                .unwrap_or_else(|e| e.into_inner());
            *guard = Some(payload.clone());
        }
        let _ = self.telemetry_tx.send(payload);
    }

    /// Returns cached slow telemetry aggregates if younger than `ttl`.
    pub async fn get_cached_telemetry_slow(
        &self,
        ttl: std::time::Duration,
    ) -> Option<serde_json::Value> {
        let guard = self.telemetry_slow_cache.read().await;
        guard
            .as_ref()
            .filter(|(at, _)| at.elapsed() < ttl)
            .map(|(_, v)| v.clone())
    }

    /// Stores slow telemetry aggregates in the TTL cache.
    pub async fn set_cached_telemetry_slow(&self, val: serde_json::Value) {
        *self.telemetry_slow_cache.write().await = Some((Instant::now(), val));
    }

    /// Invalidates slow telemetry cache (after mutations of models/profiles/config).
    pub async fn invalidate_telemetry_cache(&self) {
        *self.telemetry_slow_cache.write().await = None;
    }

    /// Returns a cached read-only SQLite pool for `souls_state.db`.
    pub async fn get_state_ro_pool(&self, db_path: &Path) -> Result<sqlx::SqlitePool, String> {
        {
            let guard = self.state_ro_pool.read().await;
            if let Some((p, pool)) = guard.as_ref() {
                if p == db_path && !pool.is_closed() {
                    return Ok(pool.clone());
                }
            }
        }
        let conn_str = format!(
            "sqlite://{}?mode=ro",
            db_path.to_string_lossy().replace('\\', "/")
        );
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect(&conn_str)
            .await
            .map_err(|e| e.to_string())?;
        *self.state_ro_pool.write().await = Some((db_path.to_path_buf(), pool.clone()));
        Ok(pool)
    }

    /// Returns the number of currently active SSE telemetry subscribers (0 triggers Whisper-Quiet idle).
    #[inline]
    pub fn telemetry_subscriber_count(&self) -> usize {
        self.telemetry_tx.receiver_count()
    }
}
