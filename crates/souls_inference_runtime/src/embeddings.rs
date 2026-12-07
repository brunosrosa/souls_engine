//! Pluggable Local Embedding Engine (`A10` / `v0.9.7`).
//!
//! Runs local GGUF embedding encoders (such as `Qwen3-Embedding-0.6B-Q8_0.gguf`
//! or `multilingual-e5-small`) strictly on Host CPU (`-ngl 0`, 0 MB VRAM) via a
//! lazy, auto-unloaded `llama-server --embedding` subprocess protected by
//! `WindowsJobGuard` and `Stdio::null()`.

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
use crate::inference::{resolve_llama_server_binary, resolve_llamacpp_binary_for_backend};
use crate::warm_server::{probe_local_llama_server_health, strip_windows_unc_prefix};

const DEFAULT_EMBED_PORT: u16 = 8081;
const DEFAULT_EMBED_IDLE_TIMEOUT_SECS: u64 = 120;
const DEFAULT_EMBED_DIMENSION: usize = 384;
const DEFAULT_EMBED_STARTUP_TIMEOUT_SECS: u64 = 45;
const STDERR_RING_CAP: usize = 32;

/// Pluggable local embedding provider abstraction (`ADR-035 D1`).
pub trait LocalEmbeddingProvider: Send + Sync {
    fn encoder_id(&self) -> &str;
    fn dimension(&self) -> usize;
    fn embed_texts(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, InferenceError>;
}

/// Truncates a Matryoshka (MRL) embedding vector to `target_dim` and applies L2 normalization.
pub fn truncate_mrl_and_l2_normalize(
    raw: &[f32],
    target_dim: usize,
) -> Result<Vec<f32>, InferenceError> {
    if target_dim == 0 {
        return Err(InferenceError::LlamaCppError(
            "Embedding target dimension must be greater than zero".to_string(),
        ));
    }
    if raw.len() < target_dim {
        return Err(InferenceError::LlamaCppError(format!(
            "Embedding vector length {} is smaller than requested MRL dimension {}",
            raw.len(),
            target_dim
        )));
    }
    let slice = &raw[..target_dim];
    let mut sq_sum = 0.0f64;
    for &v in slice {
        if !v.is_finite() {
            return Err(InferenceError::LlamaCppError(
                "Embedding vector contains non-finite value".to_string(),
            ));
        }
        sq_sum += (v as f64) * (v as f64);
    }
    let norm = sq_sum.sqrt();
    if norm <= 1e-12 {
        return Err(InferenceError::LlamaCppError(
            "Embedding vector has zero L2 norm".to_string(),
        ));
    }
    Ok(slice.iter().map(|&v| ((v as f64) / norm) as f32).collect())
}

/// Configuration for `ManagedEmbeddingServer`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingServerConfig {
    pub host: String,
    pub port: u16,
    pub idle_timeout_secs: u64,
    pub target_dimension: usize,
    pub max_threads: u32,
    pub startup_timeout_secs: u64,
    pub pooling: String,
}

impl Default for EmbeddingServerConfig {
    fn default() -> Self {
        let port = std::env::var("SOULS_EMBED_SERVER_PORT")
            .ok()
            .and_then(|v| v.trim().parse::<u16>().ok())
            .filter(|&p| p > 0)
            .unwrap_or(DEFAULT_EMBED_PORT);

        let idle_timeout_secs = std::env::var("SOULS_EMBED_IDLE_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&s| s >= 10)
            .unwrap_or(DEFAULT_EMBED_IDLE_TIMEOUT_SECS);

        let logical = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(8);
        let max_threads = (logical / 4).clamp(1, 4);

        Self {
            host: "127.0.0.1".to_string(),
            port,
            idle_timeout_secs,
            target_dimension: DEFAULT_EMBED_DIMENSION,
            max_threads,
            startup_timeout_secs: DEFAULT_EMBED_STARTUP_TIMEOUT_SECS,
            pooling: "last".to_string(),
        }
    }
}

/// Discovers a local GGUF embedding encoder in the canonical models directories.
#[must_use]
pub fn discover_local_embedding_model() -> Option<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(explicit) = std::env::var("SOULS_EMBEDDING_MODEL_PATH") {
        let p = PathBuf::from(explicit.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(custom_dir) = std::env::var("SOULS_LOCAL_MODELS_DIR") {
        roots.push(PathBuf::from(custom_dir));
    }
    roots.push(souls_core::paths::models_dir());
    roots.push(souls_core::paths::recommended_user_models_dir());
    if let Ok(local_appdata) = std::env::var("LOCALAPPDATA") {
        let trim = local_appdata.trim();
        if !trim.is_empty() {
            roots.push(
                PathBuf::from(trim)
                    .join("SoulsEngine")
                    .join("data")
                    .join("models"),
            );
        }
    }

    let mut candidates = Vec::new();
    for root in roots {
        if !root.exists() {
            continue;
        }
        collect_ggufs_bounded(&root, 4, &mut candidates);
    }

    candidates.retain(|p| {
        let lower = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        (lower.contains("embed") || lower.contains("bge") || lower.contains("e5-"))
            && !lower.contains("mmproj")
    });

    // Prefer Qwen3-Embedding first, then multilingual-e5, then bge/others
    candidates.sort_by_key(|p| {
        let lower = p.to_string_lossy().to_ascii_lowercase();
        let rank = if lower.contains("qwen3-embedding") {
            0
        } else if lower.contains("multilingual-e5") {
            1
        } else {
            2
        };
        (rank, lower)
    });

    candidates.into_iter().next()
}

fn collect_ggufs_bounded(dir: &Path, max_depth: usize, out: &mut Vec<PathBuf>) {
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((cur, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&cur) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("gguf"))
            {
                out.push(p);
            } else if meta.is_dir() && depth < max_depth {
                stack.push((p, depth + 1));
            }
        }
    }
}

struct EmbedServerInner {
    child: Option<Child>,
    job_guard: Option<souls_core::subprocess_guard::WindowsJobGuard>,
    active_model_path: Option<PathBuf>,
    active_pooling: Option<String>,
    last_used: Instant,
    stderr_tail: Arc<Mutex<VecDeque<String>>>,
}

impl EmbedServerInner {
    fn new() -> Self {
        Self {
            child: None,
            job_guard: None,
            active_model_path: None,
            active_pooling: None,
            last_used: Instant::now(),
            stderr_tail: Arc::new(Mutex::new(VecDeque::with_capacity(STDERR_RING_CAP))),
        }
    }

    fn kill_and_reap(&mut self, reason: &str) -> bool {
        let Some(mut child) = self.child.take() else {
            self.job_guard = None;
            self.active_model_path = None;
            self.active_pooling = None;
            return false;
        };
        let pid = child.id();
        let _ = child.kill();
        let _ = child.wait();
        self.job_guard = None;
        self.active_model_path = None;
        self.active_pooling = None;
        info!("Evicted managed embedding server (pid={pid}, reason={reason}).");
        true
    }

    fn collect_stderr_tail(&self) -> String {
        self.stderr_tail
            .lock()
            .map(|q| q.iter().cloned().collect::<Vec<_>>().join(" | "))
            .unwrap_or_default()
    }
}

impl Drop for EmbedServerInner {
    fn drop(&mut self) {
        let _ = self.kill_and_reap("runtime_drop");
    }
}

/// Lazy, CPU-only (`-ngl 0`, 0 MB VRAM) `llama-server --embedding` lifecycle manager.
pub struct ManagedEmbeddingServer {
    inner: Arc<tokio::sync::Mutex<EmbedServerInner>>,
    config: EmbeddingServerConfig,
}

impl ManagedEmbeddingServer {
    #[must_use]
    pub fn new(config: EmbeddingServerConfig) -> Self {
        Self {
            inner: Arc::new(tokio::sync::Mutex::new(EmbedServerInner::new())),
            config,
        }
    }

    #[must_use]
    pub fn endpoint(&self) -> String {
        format!("http://{}:{}", self.config.host, self.config.port)
    }

    #[must_use]
    pub fn target_dimension(&self) -> usize {
        self.config.target_dimension
    }

    /// Ensures the lazy CPU embedding server is running for `model_path` (0 MB VRAM).
    pub async fn ensure_ready(
        &self,
        model_path: &Path,
        pooling_override: Option<&str>,
    ) -> Result<String, InferenceError> {
        let canonical_target =
            std::fs::canonicalize(model_path).unwrap_or_else(|_| model_path.to_path_buf());
        let pooling = pooling_override
            .unwrap_or(&self.config.pooling)
            .trim()
            .to_string();
        let host = self.config.host.clone();
        let port = self.config.port;

        let mut guard = self.inner.lock().await;
        if let Some(child) = guard.child.as_mut() {
            match child.try_wait() {
                Ok(None) => {
                    let same_model = guard
                        .active_model_path
                        .as_ref()
                        .is_some_and(|p| p == &canonical_target);
                    let same_pooling = guard
                        .active_pooling
                        .as_ref()
                        .is_some_and(|p| p == &pooling);
                    if same_model && same_pooling {
                        let h = host.clone();
                        let healthy = tokio::task::spawn_blocking(move || {
                            probe_local_llama_server_health(&h, port)
                        })
                        .await
                        .unwrap_or(false);
                        if healthy {
                            guard.last_used = Instant::now();
                            return Ok(self.endpoint());
                        }
                    }
                    guard.kill_and_reap("embedding_model_switch");
                }
                Ok(Some(_)) | Err(_) => {
                    guard.kill_and_reap("embedding_child_exited");
                }
            }
        }

        let server_bin = resolve_llamacpp_binary_for_backend(
            "llama-server",
            Some(souls_protocol::ComputeBackend::CpuAvx2),
        )
        .or_else(resolve_llama_server_binary)
        .ok_or_else(|| {
            InferenceError::LlamaCppError(
                "llama-server binary not found for local embedding server".to_string(),
            )
        })?;

        let clean_model = strip_windows_unc_prefix(&canonical_target);
        let args = vec![
            "--model".to_string(),
            clean_model,
            "--embedding".to_string(),
            "--pooling".to_string(),
            pooling.clone(),
            "--host".to_string(),
            host.clone(),
            "--port".to_string(),
            port.to_string(),
            "--n-gpu-layers".to_string(),
            "0".to_string(),
            "--ctx-size".to_string(),
            "2048".to_string(),
            "--threads".to_string(),
            self.config.max_threads.to_string(),
        ];

        let mut cmd = Command::new(&server_bin);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }

        let mut child = cmd.spawn().map_err(|e| {
            InferenceError::LlamaCppError(format!(
                "Failed to spawn CPU embedding llama-server: {e}"
            ))
        })?;

        let job_guard = souls_core::subprocess_guard::WindowsJobGuard::new().ok();
        if let Some(ref jg) = job_guard {
            if let Err(e) = jg.assign_std_child(&child) {
                warn!("WindowsJobGuard unavailable for embedding server: {e}");
            }
        }

        if let Some(stderr) = child.stderr.take() {
            let tail = Arc::clone(&guard.stderr_tail);
            if let Ok(mut q) = tail.lock() {
                q.clear();
            }
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(mut q) = tail.lock() {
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
        guard.active_pooling = Some(pooling);
        guard.last_used = Instant::now();

        let deadline = Instant::now() + Duration::from_secs(self.config.startup_timeout_secs);
        loop {
            if Instant::now() >= deadline {
                let tail = guard.collect_stderr_tail();
                guard.kill_and_reap("embedding_startup_timeout");
                return Err(InferenceError::LlamaCppError(format!(
                    "CPU embedding llama-server did not become healthy within {}s (stderr: {})",
                    self.config.startup_timeout_secs, tail
                )));
            }

            if let Some(c) = guard.child.as_mut() {
                if let Ok(Some(status)) = c.try_wait() {
                    let tail = guard.collect_stderr_tail();
                    guard.kill_and_reap("embedding_exited_during_boot");
                    return Err(InferenceError::LlamaCppError(format!(
                        "CPU embedding llama-server exited early ({status}): {tail}"
                    )));
                }
            }

            let h = host.clone();
            let ok = tokio::task::spawn_blocking(move || probe_local_llama_server_health(&h, port))
                .await
                .unwrap_or(false);
            if ok {
                guard.last_used = Instant::now();
                info!(
                    endpoint = %self.endpoint(),
                    threads = self.config.max_threads,
                    "Managed CPU embedding server ready (0 MB VRAM)"
                );
                return Ok(self.endpoint());
            }

            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Formats query/document text according to empirical A10 model prefixing rules.
    ///
    /// - `Qwen3-Embedding` queries receive the retrieval `Instruct:` wrapper validated
    ///   in A10 (`nDCG@10 = 0.9414`); documents pass raw.
    /// - `E5` models receive `"query: "` vs `"passage: "`.
    /// - Other encoders receive unmodified text.
    #[must_use]
    pub fn format_embedding_input(model_path: &Path, text: &str, is_query: bool) -> String {
        let lower = model_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if lower.contains("qwen3") && lower.contains("embed") {
            if is_query {
                format!(
                    "Instruct: Given a personal memory or technical documentation search query, retrieve relevant passages that answer the query.\nQuery: {text}"
                )
            } else {
                text.to_string()
            }
        } else if lower.contains("e5-") || lower.contains("multilingual-e5") {
            if is_query {
                format!("query: {text}")
            } else {
                format!("passage: {text}")
            }
        } else {
            text.to_string()
        }
    }

    /// Generates an L2-normalized MRL embedding vector using the discovered local GGUF encoder.
    pub async fn embed_single(&self, text: &str) -> Result<Vec<f32>, InferenceError> {
        let model_path = discover_local_embedding_model().ok_or_else(|| {
            InferenceError::LlamaCppError(
                "No local GGUF embedding model discovered".to_string(),
            )
        })?;
        let pooling = infer_pooling_for_model(&model_path);
        let vecs = self
            .embed_batch_with_model(
                &model_path,
                Some(pooling),
                &[text.to_string()],
                self.config.target_dimension,
            )
            .await?;
        vecs.into_iter().next().ok_or_else(|| {
            InferenceError::LlamaCppError("Empty embedding response".to_string())
        })
    }

    /// Generates an L2-normalized MRL query vector with model-appropriate prefixing (`A10`).
    pub async fn embed_query(&self, query: &str) -> Result<Vec<f32>, InferenceError> {
        let model_path = discover_local_embedding_model().ok_or_else(|| {
            InferenceError::LlamaCppError(
                "No local GGUF embedding model discovered".to_string(),
            )
        })?;
        let pooling = infer_pooling_for_model(&model_path);
        let formatted = Self::format_embedding_input(&model_path, query, true);
        let vecs = self
            .embed_batch_with_model(
                &model_path,
                Some(pooling),
                &[formatted],
                self.config.target_dimension,
            )
            .await?;
        vecs.into_iter().next().ok_or_else(|| {
            InferenceError::LlamaCppError("Empty embedding response".to_string())
        })
    }

    /// Generates an L2-normalized MRL document vector with model-appropriate prefixing (`A10`).
    pub async fn embed_document(&self, document: &str) -> Result<Vec<f32>, InferenceError> {
        let model_path = discover_local_embedding_model().ok_or_else(|| {
            InferenceError::LlamaCppError(
                "No local GGUF embedding model discovered".to_string(),
            )
        })?;
        let pooling = infer_pooling_for_model(&model_path);
        let formatted = Self::format_embedding_input(&model_path, document, false);
        let vecs = self
            .embed_batch_with_model(
                &model_path,
                Some(pooling),
                &[formatted],
                self.config.target_dimension,
            )
            .await?;
        vecs.into_iter().next().ok_or_else(|| {
            InferenceError::LlamaCppError("Empty embedding response".to_string())
        })
    }

    /// Generates L2-normalized MRL embeddings for a batch of texts against `model_path`.
    pub async fn embed_batch_with_model(
        &self,
        model_path: &Path,
        pooling_override: Option<&str>,
        inputs: &[String],
        target_dim: usize,
    ) -> Result<Vec<Vec<f32>>, InferenceError> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        self.ensure_ready(model_path, pooling_override).await?;

        let host = self.config.host.clone();
        let port = self.config.port;
        let payload = serde_json::json!({
            "input": inputs
        })
        .to_string();

        let raw_vectors = tokio::task::spawn_blocking(move || {
            post_loopback_embeddings(&host, port, &payload)
        })
        .await
        .map_err(|e| InferenceError::LlamaCppError(format!("Embedding task join error: {e}")))??;

        if let Ok(mut guard) = self.inner.try_lock() {
            guard.last_used = Instant::now();
        }

        let mut normalized = Vec::with_capacity(raw_vectors.len());
        for raw in raw_vectors {
            normalized.push(truncate_mrl_and_l2_normalize(&raw, target_dim)?);
        }
        Ok(normalized)
    }

    /// Reaps the child process when idle longer than `idle_timeout_secs`.
    pub async fn reap_if_idle(&self) -> bool {
        let mut guard = self.inner.lock().await;
        if guard.child.is_some()
            && guard.last_used.elapsed() >= Duration::from_secs(self.config.idle_timeout_secs)
        {
            return guard.kill_and_reap("idle_timeout");
        }
        false
    }

    /// Immediately terminates the managed embedding server.
    pub async fn evict(&self, reason: &str) -> bool {
        let mut guard = self.inner.lock().await;
        guard.kill_and_reap(reason)
    }
}

impl Default for ManagedEmbeddingServer {
    fn default() -> Self {
        Self::new(EmbeddingServerConfig::default())
    }
}

#[must_use]
pub fn infer_pooling_for_model(model_path: &Path) -> &'static str {
    let lower = model_path.to_string_lossy().to_ascii_lowercase();
    if lower.contains("qwen3") {
        "last"
    } else {
        "mean"
    }
}

fn post_loopback_embeddings(
    host: &str,
    port: u16,
    json_body: &str,
) -> Result<Vec<Vec<f32>>, InferenceError> {
    let addr: SocketAddr = format!("{host}:{port}").parse().map_err(|e| {
        InferenceError::LlamaCppError(format!("Invalid loopback address {host}:{port}: {e}"))
    })?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(5)).map_err(|e| {
        InferenceError::LlamaCppError(format!("Connect to embedding server failed: {e}"))
    })?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));

    let req = format!(
        "POST /v1/embeddings HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        json_body.len(),
        json_body
    );
    stream.write_all(req.as_bytes()).map_err(|e| {
        InferenceError::LlamaCppError(format!("Failed writing embedding request: {e}"))
    })?;

    let mut raw_resp = Vec::new();
    stream.read_to_end(&mut raw_resp).map_err(|e| {
        InferenceError::LlamaCppError(format!("Failed reading embedding response: {e}"))
    })?;

    let resp_str = String::from_utf8_lossy(&raw_resp);
    let (headers, body) = resp_str.split_once("\r\n\r\n").ok_or_else(|| {
        InferenceError::LlamaCppError("Malformed HTTP response from embedding server".to_string())
    })?;

    let status_line = headers.lines().next().unwrap_or_default();
    if !status_line.contains("200") {
        return Err(InferenceError::LlamaCppError(format!(
            "Embedding server returned {status_line}: {body}"
        )));
    }

    let decoded_body = if headers.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        decode_http_chunked(body).unwrap_or_else(|| body.trim().to_string())
    } else {
        body.trim().to_string()
    };

    let parsed: serde_json::Value = serde_json::from_str(&decoded_body).map_err(|e| {
        InferenceError::LlamaCppError(format!("Failed parsing embedding JSON: {e}"))
    })?;

    let data = parsed
        .get("data")
        .and_then(|v| v.as_array())
        .ok_or_else(|| InferenceError::LlamaCppError("Missing 'data' array in embeddings JSON".to_string()))?;

    let mut indexed: Vec<(usize, Vec<f32>)> = Vec::with_capacity(data.len());
    for (fallback_idx, item) in data.iter().enumerate() {
        let idx = item
            .get("index")
            .and_then(|v| v.as_u64())
            .map(|n| n as usize)
            .unwrap_or(fallback_idx);
        let emb_arr = item
            .get("embedding")
            .and_then(|v| v.as_array())
            .ok_or_else(|| InferenceError::LlamaCppError("Missing 'embedding' array".to_string()))?;
        let vec_f32: Vec<f32> = emb_arr
            .iter()
            .filter_map(|v| v.as_f64().map(|f| f as f32))
            .collect();
        indexed.push((idx, vec_f32));
    }
    indexed.sort_by_key(|(idx, _)| *idx);
    Ok(indexed.into_iter().map(|(_, v)| v).collect())
}

fn decode_http_chunked(body: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = body;
    loop {
        let (size_line, after_line) = rest.split_once("\r\n")?;
        let hex_part = size_line.split(';').next()?.trim();
        let size = usize::from_str_radix(hex_part, 16).ok()?;
        if size == 0 {
            break;
        }
        if after_line.len() < size + 2 {
            return None;
        }
        out.push_str(&after_line[..size]);
        rest = &after_line[size + 2..];
    }
    Some(out)
}

/// Convenience wrapper forwarding to `ManagedEmbeddingServer::format_embedding_input`.
#[must_use]
pub fn format_embedding_input(model_path: &Path, text: &str, is_query: bool) -> String {
    ManagedEmbeddingServer::format_embedding_input(model_path, text, is_query)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_truncate_mrl_and_l2_normalize_produces_unit_384d_vector() {
        let raw: Vec<f32> = (1..=1024).map(|i| (i as f32) * 0.01).collect();
        let out = truncate_mrl_and_l2_normalize(&raw, 384).expect("MRL truncation");
        assert_eq!(out.len(), 384);
        let norm_sq: f64 = out.iter().map(|&v| (v as f64) * (v as f64)).sum();
        assert!((norm_sq.sqrt() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn test_truncate_mrl_rejects_short_or_zero_vectors() {
        let short = vec![1.0f32; 128];
        assert!(truncate_mrl_and_l2_normalize(&short, 384).is_err());

        let zeros = vec![0.0f32; 512];
        assert!(truncate_mrl_and_l2_normalize(&zeros, 384).is_err());
    }

    #[test]
    fn test_format_embedding_input_applies_a10_prefixes() {
        let qwen_path = Path::new("Qwen3-Embedding-0.6B-Q8_0.gguf");
        let q = ManagedEmbeddingServer::format_embedding_input(qwen_path, "teste", true);
        let d = ManagedEmbeddingServer::format_embedding_input(qwen_path, "documento", false);
        assert!(q.starts_with("Instruct:"));
        assert!(q.ends_with("Query: teste"));
        assert_eq!(d, "documento");

        let e5_path = Path::new("multilingual-e5-small-q8_0.gguf");
        assert_eq!(
            ManagedEmbeddingServer::format_embedding_input(e5_path, "oi", true),
            "query: oi"
        );
        assert_eq!(
            ManagedEmbeddingServer::format_embedding_input(e5_path, "nota", false),
            "passage: nota"
        );
    }
}
