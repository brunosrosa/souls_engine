//! Zero-copy O(1) GGUF file header metadata parser via virtual memory mapping (memmap2).
//!
//! Complies with ADR-005 and souls_inference_runtime specifications:
//! - Immediate O(1) inspection of architecture family, context window, tensor count, and blocks.
//! - Virtual address mapping without reading entire model weights into RAM.
//! - Strict adherence to unsafe justification policy: `// SAFETY: <racional>`.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use dashmap::DashMap;
use memmap2::Mmap;
use serde::{Deserialize, Serialize};

use crate::error::InferenceError;

/// Canonical upper limit of concurrently mapped GGUF file descriptors / handles.
pub const MAX_MAPPED_HANDLES: usize = 16;

/// GGUF file magic identifier (`GGUF` in ASCII).
pub const GGUF_MAGIC: [u8; 4] = *b"GGUF";

/// Structured metadata information extracted in O(1) from GGUF header.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct GgufMetadataInfo {
    /// Model architecture family (e.g. "qwen2", "llama", "gemma2", "phi3").
    pub architecture: String,
    /// Context window size in tokens.
    pub context_length: u64,
    /// Embedding dimension.
    pub embedding_length: u64,
    /// Number of transformer blocks/layers.
    pub block_count: u64,
    /// Total tensor count in the file.
    pub tensor_count: u64,
    /// GGUF file format version (e.g. 2 or 3).
    pub version: u32,
    /// Total file size in bytes.
    pub file_size_bytes: u64,
    /// Total number of key-value metadata pairs stored in header.
    pub kv_pairs_count: u64,
    /// Tokenizer model name (`tokenizer.ggml.model`).
    #[serde(default)]
    pub tokenizer_model: Option<String>,
    /// Tokenizer pre-tokenizer identifier (`tokenizer.ggml.pre`).
    #[serde(default)]
    pub tokenizer_pre: Option<String>,
    /// Beginning-of-sequence token ID (`tokenizer.ggml.bos_token_id`).
    #[serde(default)]
    pub bos_token_id: Option<u32>,
    /// End-of-sequence token ID (`tokenizer.ggml.eos_token_id`).
    #[serde(default)]
    pub eos_token_id: Option<u32>,
    /// Vocabulary size (`tokenizer.ggml.tokens` len or `<arch>.vocab_size`).
    #[serde(default)]
    pub vocab_size: u32,
    /// Fast structural tokenizer fingerprint computed in O(1) without allocating full vocab.
    #[serde(default)]
    pub vocab_fingerprint: Option<String>,
    /// Hidden-state target layer indices for speculative drafters (`dflash.target_layers` / `eagle.target_layers`).
    #[serde(default)]
    pub target_layers: Vec<u32>,
    /// Whether model embeds native Multi-Token Prediction heads (`nextn_predict_layers > 0` or `mtp.`/`nextn` tensors).
    #[serde(default)]
    pub has_mtp_heads: bool,
    /// Whether model contains Markov transition head (`markov_w1`, distinguishes `draft-dspark` from `draft-dflash`).
    #[serde(default)]
    pub has_markov_head: bool,
}

/// Encapsulates a mapped GGUF file and its parsed metadata with explicit handle lifetime management.
///
/// On Windows NT / ReFS, holding an open memory mapping locks the underlying file descriptor,
/// preventing file operations (rename, overwrite, delete) with OS Error 5 (Access Denied).
/// `GgufMappedReader` allows explicit `unload(&mut self)` to release the OS handle immediately,
/// and guarantees handle release on `Drop`.
pub struct GgufMappedReader {
    mmap: Option<Mmap>,
    pub metadata: GgufMetadataInfo,
    path: std::path::PathBuf,
}

impl GgufMappedReader {
    /// Opens and memory-maps a GGUF file in O(1) time complexity.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, InferenceError> {
        let p = path.as_ref().to_path_buf();
        if !p.exists() {
            return Err(InferenceError::ModelNotFound(p.display().to_string()));
        }

        let file = File::open(&p)?;
        let file_size_bytes = file.metadata()?.len();

        if file_size_bytes < 24 {
            return Err(InferenceError::GgufParseError(
                "File is too small to contain a valid GGUF header".to_string(),
            ));
        }

        // SAFETY: We create a read-only memory map of the local GGUF file.
        // The mapped memory is accessed strictly as immutable slices and will not be modified.
        let mmap = unsafe { Mmap::map(&file)? };
        let metadata = parse_gguf_slice(&mmap, file_size_bytes)?;

        Ok(Self {
            mmap: Some(mmap),
            metadata,
            path: p,
        })
    }

    /// Explicitly unloads and drops the virtual memory map, immediately releasing the ReFS file handle.
    pub fn unload(&mut self) {
        if let Some(mmap) = self.mmap.take() {
            drop(mmap);
            tracing::debug!("Explicitly unloaded GGUF memory map for: {:?}", self.path);
        }
    }

    /// Returns true if the memory map is currently active in virtual memory.
    pub fn is_loaded(&self) -> bool {
        self.mmap.is_some()
    }

    /// Returns a reference to the parsed metadata.
    pub fn metadata(&self) -> &GgufMetadataInfo {
        &self.metadata
    }

    /// Provides access to the mapped byte slice if loaded.
    pub fn as_slice(&self) -> Option<&[u8]> {
        self.mmap.as_deref()
    }

    /// Returns the path of the underlying GGUF model file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for GgufMappedReader {
    fn drop(&mut self) {
        self.unload();
    }
}

impl std::fmt::Debug for GgufMappedReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GgufMappedReader")
            .field("path", &self.path)
            .field("is_loaded", &self.is_loaded())
            .field("metadata", &self.metadata)
            .finish()
    }
}

/// Internal entry in the bounded GGUF handle pool tracking recency.
#[derive(Debug)]
struct PoolEntry {
    reader: Arc<RwLock<GgufMappedReader>>,
    last_accessed: AtomicU64,
}

/// Thread-safe bounded pool of memory-mapped GGUF readers with LRU eviction.
///
/// Prevents Windows NT file descriptor / handle exhaustion (`EMFILE`) by enforcing a strict
/// upper limit (`MAX_MAPPED_HANDLES`) on open `GgufMappedReader` instances.
/// Hot-path lookups for already mapped files are lock-free and execute in O(1).
pub struct BoundedGgufPool {
    capacity: usize,
    entries: DashMap<PathBuf, Arc<PoolEntry>>,
    access_sequence: AtomicU64,
    eviction_lock: Mutex<()>,
}

impl BoundedGgufPool {
    /// Creates a new pool with the default capacity of `MAX_MAPPED_HANDLES` (16).
    pub fn new() -> Self {
        Self::with_capacity(MAX_MAPPED_HANDLES)
    }

    /// Creates a new pool with the specified maximum capacity of mapped handles.
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = if capacity == 0 { 1 } else { capacity };
        Self {
            capacity: cap,
            entries: DashMap::new(),
            access_sequence: AtomicU64::new(1),
            eviction_lock: Mutex::new(()),
        }
    }

    /// Returns a global singleton instance of the bounded pool.
    pub fn global() -> &'static Self {
        static GLOBAL: OnceLock<BoundedGgufPool> = OnceLock::new();
        GLOBAL.get_or_init(BoundedGgufPool::new)
    }

    /// Retrieves or opens a memory-mapped GGUF reader for the given path.
    ///
    /// - If already mapped, updates the LRU access sequence and returns the existing reader in O(1).
    /// - If not mapped and the pool is at capacity, evicts the least recently used reader,
    ///   calling `.unload()` to release the physical NT kernel handle, before mapping the new file.
    pub fn get_or_open(
        &self,
        path: impl AsRef<Path>,
    ) -> Result<Arc<RwLock<GgufMappedReader>>, InferenceError> {
        let key = path.as_ref().to_path_buf();

        // 1. Hot-path: Lock-free O(1) read lookup via sharded DashMap
        if let Some(entry) = self.entries.get(&key) {
            let seq = self.access_sequence.fetch_add(1, Ordering::Relaxed);
            entry.last_accessed.store(seq, Ordering::Relaxed);
            return Ok(Arc::clone(&entry.reader));
        }

        // Validate file exists before acquiring eviction lock to avoid unnecessary evictions
        if !key.exists() {
            return Err(InferenceError::ModelNotFound(key.display().to_string()));
        }

        // 2. Cold-path: Acquire eviction lock to serialize eviction and handle insertion
        let _guard = self.eviction_lock.lock().map_err(|_| {
            InferenceError::GgufParseError("Eviction lock poisoned".to_string())
        })?;

        // Double check if another thread inserted while we were waiting for the eviction lock
        if let Some(entry) = self.entries.get(&key) {
            let seq = self.access_sequence.fetch_add(1, Ordering::Relaxed);
            entry.last_accessed.store(seq, Ordering::Relaxed);
            return Ok(Arc::clone(&entry.reader));
        }

        // 3. Eviction: If at capacity, evict the least recently used reader(s)
        while self.entries.len() >= self.capacity && !self.entries.is_empty() {
            let mut lru_key: Option<PathBuf> = None;
            let mut oldest_seq = u64::MAX;

            for item in self.entries.iter() {
                let seq = item.value().last_accessed.load(Ordering::Relaxed);
                if seq < oldest_seq {
                    oldest_seq = seq;
                    lru_key = Some(item.key().clone());
                }
            }

            if let Some(victim_key) = lru_key {
                if let Some((_, victim_entry)) = self.entries.remove(&victim_key) {
                    // Explicitly unload virtual memory map to release NT kernel handle
                    match victim_entry.reader.write() {
                        Ok(mut writer) => writer.unload(),
                        Err(poisoned) => poisoned.into_inner().unload(),
                    }
                    tracing::info!(
                        victim = ?victim_key,
                        remaining = self.entries.len(),
                        capacity = self.capacity,
                        "BoundedGgufPool evicted and unloaded LRU handle"
                    );
                }
            } else {
                break;
            }
        }

        // 4. Map the new GGUF file
        let reader = GgufMappedReader::open(&key)?;
        let seq = self.access_sequence.fetch_add(1, Ordering::Relaxed);
        let entry = Arc::new(PoolEntry {
            reader: Arc::new(RwLock::new(reader)),
            last_accessed: AtomicU64::new(seq),
        });

        self.entries.insert(key, Arc::clone(&entry));
        Ok(Arc::clone(&entry.reader))
    }

    /// Inspects metadata of a GGUF file through the pool, caching the mapped handle.
    pub fn inspect_metadata(&self, path: impl AsRef<Path>) -> Result<GgufMetadataInfo, InferenceError> {
        let reader = self.get_or_open(path)?;
        let r = reader.read().map_err(|_| {
            InferenceError::GgufParseError("Reader lock poisoned".to_string())
        })?;
        Ok(r.metadata().clone())
    }

    /// Looks up a mapped reader in the pool if already loaded, updating its LRU timestamp.
    pub fn get(&self, path: impl AsRef<Path>) -> Option<Arc<RwLock<GgufMappedReader>>> {
        let key = path.as_ref().to_path_buf();
        if let Some(entry) = self.entries.get(&key) {
            let seq = self.access_sequence.fetch_add(1, Ordering::Relaxed);
            entry.last_accessed.store(seq, Ordering::Relaxed);
            Some(Arc::clone(&entry.reader))
        } else {
            None
        }
    }

    /// Checks if a GGUF model path is currently mapped in the pool without updating recency.
    pub fn contains(&self, path: impl AsRef<Path>) -> bool {
        self.entries.contains_key(path.as_ref())
    }

    /// Returns the number of currently mapped GGUF readers in the pool.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true if the pool contains no mapped readers.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the maximum capacity of mapped handles.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Counts the number of active entries whose memory mapping is currently valid.
    pub fn active_handles(&self) -> usize {
        self.entries
            .iter()
            .filter(|item| {
                if let Ok(guard) = item.value().reader.read() {
                    guard.is_loaded()
                } else {
                    false
                }
            })
            .count()
    }

    /// Explicitly unloads and removes a specific path from the pool.
    pub fn unload(&self, path: impl AsRef<Path>) -> bool {
        let key = path.as_ref().to_path_buf();
        if let Some((_, entry)) = self.entries.remove(&key) {
            match entry.reader.write() {
                Ok(mut r) => r.unload(),
                Err(p) => p.into_inner().unload(),
            }
            true
        } else {
            false
        }
    }

    /// Unloads and evicts all readers from the pool.
    pub fn clear(&self) {
        let _guard = self.eviction_lock.lock();
        for entry in self.entries.iter() {
            match entry.value().reader.write() {
                Ok(mut r) => r.unload(),
                Err(p) => p.into_inner().unload(),
            }
        }
        self.entries.clear();
    }
}

impl Default for BoundedGgufPool {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for BoundedGgufPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BoundedGgufPool")
            .field("capacity", &self.capacity)
            .field("len", &self.entries.len())
            .field("active_handles", &self.active_handles())
            .finish()
    }
}

/// Inspects GGUF metadata in O(1) time complexity via zero-copy read-only mmap.
pub fn inspect_gguf_metadata_o1(path: &Path) -> Result<GgufMetadataInfo, InferenceError> {
    let mut reader = GgufMappedReader::open(path)?;
    let metadata = reader.metadata.clone();
    reader.unload(); // Explicit early unload per Seguro A (ReFS safety)
    Ok(metadata)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn try_read_gguf_string_val(slice: &[u8], cursor: usize) -> Option<(String, usize)> {
    if cursor + 8 > slice.len() {
        return None;
    }
    let s_len = u64::from_le_bytes(slice[cursor..cursor + 8].try_into().ok()?) as usize;
    let start = cursor.checked_add(8)?;
    let end = start.checked_add(s_len)?;
    if end > slice.len() {
        return None;
    }
    let s = std::str::from_utf8(&slice[start..end]).ok()?.to_string();
    Some((s, end))
}

fn try_read_gguf_int_scalar(
    slice: &[u8],
    cursor: usize,
    val_type: u32,
) -> Result<Option<(Option<u64>, usize)>, InferenceError> {
    let need = match val_type {
        0 | 1 => 1,
        2 | 3 => 2,
        4 | 5 => 4,
        10 | 11 => 8,
        _ => return Ok(None),
    };
    if cursor + need > slice.len() {
        return Err(InferenceError::GgufParseError(
            "Unexpected EOF in integer scalar".into(),
        ));
    }
    let val = match val_type {
        0 => Some(slice[cursor] as u64),
        1 => {
            let v = slice[cursor] as i8;
            if v >= 0 { Some(v as u64) } else { None }
        }
        2 => Some(u16::from_le_bytes(slice[cursor..cursor + 2].try_into().unwrap()) as u64),
        3 => {
            let v = i16::from_le_bytes(slice[cursor..cursor + 2].try_into().unwrap());
            if v >= 0 { Some(v as u64) } else { None }
        }
        4 => Some(u32::from_le_bytes(slice[cursor..cursor + 4].try_into().unwrap()) as u64),
        5 => {
            let v = i32::from_le_bytes(slice[cursor..cursor + 4].try_into().unwrap());
            if v >= 0 { Some(v as u64) } else { None }
        }
        10 => Some(u64::from_le_bytes(slice[cursor..cursor + 8].try_into().unwrap())),
        11 => {
            let v = i64::from_le_bytes(slice[cursor..cursor + 8].try_into().unwrap());
            if v >= 0 { Some(v as u64) } else { None }
        }
        _ => unreachable!(),
    };
    Ok(Some((val, cursor + need)))
}

/// Parses the GGUF header from an in-memory byte slice.
pub fn parse_gguf_slice(slice: &[u8], file_size_bytes: u64) -> Result<GgufMetadataInfo, InferenceError> {
    if slice.len() < 24 {
        return Err(InferenceError::GgufParseError(
            "Slice is smaller than minimum GGUF header size (24 bytes)".to_string(),
        ));
    }

    // 1. Magic bytes
    if slice[0..4] != GGUF_MAGIC {
        return Err(InferenceError::GgufParseError(format!(
            "Invalid GGUF magic bytes: expected {:?}, got {:?}",
            GGUF_MAGIC,
            &slice[0..4]
        )));
    }

    // 2. Version (u32, little-endian)
    let version = u32::from_le_bytes(
        slice[4..8]
            .try_into()
            .map_err(|_| InferenceError::GgufParseError("Failed reading version".into()))?,
    );

    if !(1..=4).contains(&version) {
        return Err(InferenceError::GgufParseError(format!(
            "Unsupported GGUF version: {}",
            version
        )));
    }

    // 3. Tensor count (u64, little-endian)
    let tensor_count = u64::from_le_bytes(
        slice[8..16]
            .try_into()
            .map_err(|_| InferenceError::GgufParseError("Failed reading tensor count".into()))?,
    );

    // 4. Metadata KV count (u64, little-endian)
    let kv_pairs_count = u64::from_le_bytes(
        slice[16..24]
            .try_into()
            .map_err(|_| InferenceError::GgufParseError("Failed reading KV count".into()))?,
    );

    let mut cursor = 24usize;
    let mut architecture = String::from("unknown");
    let mut context_length = 4096u64;
    let mut embedding_length = 2048u64;
    let mut block_count = 28u64;
    let mut tokenizer_model: Option<String> = None;
    let mut tokenizer_pre: Option<String> = None;
    let mut bos_token_id: Option<u32> = None;
    let mut eos_token_id: Option<u32> = None;
    let mut kv_vocab_size: Option<u32> = None;
    let mut tokens_arr_len: Option<u32> = None;
    let mut token_sample_hash: Option<String> = None;
    let mut target_layers: Vec<u32> = Vec::new();
    let mut has_mtp_heads = false;
    let mut has_markov_head = false;
    let mut kv_completed = true;

    // 5. Parse KV entries up to the header boundary
    for _ in 0..kv_pairs_count {
        if cursor.checked_add(8).is_none_or(|e| e > slice.len()) {
            kv_completed = false;
            break;
        }

        // Read key length (u64)
        let key_len_u64 = u64::from_le_bytes(
            slice[cursor..cursor + 8]
                .try_into()
                .map_err(|_| InferenceError::GgufParseError("Malformed key length".into()))?,
        );
        let key_len = usize::try_from(key_len_u64).map_err(|_| {
            InferenceError::GgufParseError("GGUF key length exceeds platform address space".into())
        })?;
        cursor += 8;

        let Some(key_end) = cursor.checked_add(key_len) else {
            return Err(InferenceError::GgufParseError("GGUF key length overflow".into()));
        };
        let Some(val_type_end) = key_end.checked_add(4) else {
            return Err(InferenceError::GgufParseError(
                "GGUF key/value header overflow".into(),
            ));
        };
        if val_type_end > slice.len() {
            kv_completed = false;
            break;
        }

        let key_str = std::str::from_utf8(&slice[cursor..key_end])
            .map_err(|e| InferenceError::GgufParseError(format!("Invalid UTF-8 in key: {}", e)))?;
        cursor = key_end;

        // Read value type (u32)
        let val_type = u32::from_le_bytes(
            slice[cursor..cursor + 4]
                .try_into()
                .map_err(|_| InferenceError::GgufParseError("Malformed value type".into()))?,
        );
        cursor += 4;

        // Extract key attributes
        if key_str == "general.architecture" && val_type == 8 {
            if let Some((s, next)) = try_read_gguf_string_val(slice, cursor) {
                architecture = s;
                cursor = next;
                continue;
            }
        } else if key_str == "tokenizer.ggml.model" && val_type == 8 {
            if let Some((s, next)) = try_read_gguf_string_val(slice, cursor) {
                tokenizer_model = Some(s);
                cursor = next;
                continue;
            }
        } else if key_str == "tokenizer.ggml.pre" && val_type == 8 {
            if let Some((s, next)) = try_read_gguf_string_val(slice, cursor) {
                tokenizer_pre = Some(s);
                cursor = next;
                continue;
            }
        } else if key_str == "tokenizer.ggml.bos_token_id" {
            if let Some((opt_v, next)) = try_read_gguf_int_scalar(slice, cursor, val_type)? {
                bos_token_id = opt_v.and_then(|v| u32::try_from(v).ok());
                cursor = next;
                continue;
            }
        } else if key_str == "tokenizer.ggml.eos_token_id" {
            if let Some((opt_v, next)) = try_read_gguf_int_scalar(slice, cursor, val_type)? {
                eos_token_id = opt_v.and_then(|v| u32::try_from(v).ok());
                cursor = next;
                continue;
            }
        } else if key_str.ends_with(".context_length") {
            if let Some((opt_v, next)) = try_read_gguf_int_scalar(slice, cursor, val_type)? {
                if let Some(v) = opt_v {
                    context_length = v;
                }
                cursor = next;
                continue;
            }
        } else if key_str.ends_with(".embedding_length") {
            if let Some((opt_v, next)) = try_read_gguf_int_scalar(slice, cursor, val_type)? {
                if let Some(v) = opt_v {
                    embedding_length = v;
                }
                cursor = next;
                continue;
            }
        } else if key_str.ends_with(".block_count") {
            if let Some((opt_v, next)) = try_read_gguf_int_scalar(slice, cursor, val_type)? {
                if let Some(v) = opt_v {
                    block_count = v;
                }
                cursor = next;
                continue;
            }
        } else if key_str.ends_with(".vocab_size") {
            if let Some((opt_v, next)) = try_read_gguf_int_scalar(slice, cursor, val_type)? {
                kv_vocab_size = opt_v.and_then(|v| u32::try_from(v).ok());
                cursor = next;
                continue;
            }
        } else if key_str.ends_with(".nextn_predict_layers") {
            if let Some((opt_v, next)) = try_read_gguf_int_scalar(slice, cursor, val_type)? {
                if opt_v.unwrap_or(0) > 0 {
                    has_mtp_heads = true;
                }
                cursor = next;
                continue;
            }
        } else if (key_str == "dflash.target_layers"
            || key_str == "eagle.target_layers"
            || key_str.ends_with(".target_layers"))
            && val_type == 9
            && cursor.checked_add(12).is_some_and(|e| e <= slice.len())
        {
            let item_type = u32::from_le_bytes(slice[cursor..cursor + 4].try_into().unwrap_or([0; 4]));
            let arr_len = u64::from_le_bytes(slice[cursor + 4..cursor + 12].try_into().unwrap_or([0; 8])) as usize;
            let mut next = cursor + 12;
            let mut layers = Vec::with_capacity(arr_len.min(64));
            let mut ok = true;
            for _ in 0..arr_len {
                match try_read_gguf_int_scalar(slice, next, item_type)? {
                    Some((Some(v), c)) => {
                        if let Ok(u) = u32::try_from(v) {
                            layers.push(u);
                        }
                        next = c;
                    }
                    Some((None, c)) => {
                        next = c;
                    }
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                target_layers = layers;
                cursor = next;
                continue;
            }
        } else if key_str == "tokenizer.ggml.tokens"
            && val_type == 9
            && cursor.checked_add(12).is_some_and(|e| e <= slice.len())
        {
            let item_type = u32::from_le_bytes(slice[cursor..cursor + 4].try_into().unwrap_or([0; 4]));
            let arr_len = u64::from_le_bytes(slice[cursor + 4..cursor + 12].try_into().unwrap_or([0; 8])) as usize;
            if item_type == 8 {
                tokens_arr_len = Some(u32::try_from(arr_len).unwrap_or(u32::MAX));
                cursor += 12;
                let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
                let tail_start = arr_len.saturating_sub(50);
                for i in 0..arr_len {
                    if cursor + 8 > slice.len() {
                        return Err(InferenceError::GgufParseError("Unexpected EOF in tokens array".into()));
                    }
                    let s_len = u64::from_le_bytes(slice[cursor..cursor + 8].try_into().unwrap_or([0; 8])) as usize;
                    cursor += 8;
                    let end = cursor.checked_add(s_len).ok_or_else(|| {
                        InferenceError::GgufParseError("Token length overflow in tokens array".into())
                    })?;
                    if end > slice.len() {
                        return Err(InferenceError::GgufParseError("Token bytes exceeded slice bounds".into()));
                    }
                    if i < 200 || i >= tail_start {
                        fnv1a_update(&mut hash, &(i as u64).to_le_bytes());
                        fnv1a_update(&mut hash, &(s_len as u64).to_le_bytes());
                        fnv1a_update(&mut hash, &slice[cursor..end]);
                    }
                    cursor = end;
                }
                if arr_len > 0 {
                    token_sample_hash = Some(format!("{hash:016x}"));
                }
                continue;
            }
        }

        // Skip unknown value types cleanly
        cursor = skip_gguf_value(slice, cursor, val_type)?;
    }

    // 6. Inspect tensor table headers (pure metadata, zero weight reads).
    // Synthetic tests often write dummy zero-padding instead of tensor entries, so break cleanly on invalid entries.
    if kv_completed && tensor_count > 0 {
        for _ in 0..tensor_count {
            if cursor + 8 > slice.len() {
                break;
            }
            let name_len = u64::from_le_bytes(slice[cursor..cursor + 8].try_into().unwrap_or([0; 8])) as usize;
            if name_len == 0 || name_len > 512 {
                break;
            }
            let Some(name_end) = cursor.checked_add(8).and_then(|c| c.checked_add(name_len)) else {
                break;
            };
            if name_end + 4 > slice.len() {
                break;
            }
            let Ok(tensor_name) = std::str::from_utf8(&slice[cursor + 8..name_end]) else {
                break;
            };
            let lower_name = tensor_name.to_ascii_lowercase();
            if lower_name.contains("mtp.") || lower_name.contains("nextn") {
                has_mtp_heads = true;
            }
            if lower_name.contains("markov_w1") {
                has_markov_head = true;
            }

            let n_dims = u32::from_le_bytes(slice[name_end..name_end + 4].try_into().unwrap_or([0; 4])) as usize;
            if n_dims > 16 {
                break;
            }
            let Some(next_cursor) = name_end
                .checked_add(4)
                .and_then(|c| n_dims.checked_mul(8).and_then(|d| c.checked_add(d)))
                .and_then(|c| c.checked_add(12))
            else {
                break;
            };
            if next_cursor > slice.len() {
                break;
            }
            cursor = next_cursor;
        }
    }

    let vocab_size = tokens_arr_len.or(kv_vocab_size).unwrap_or(0);
    let vocab_fingerprint = token_sample_hash.map(|sample_hex| {
        format!(
            "{}:{}:{}:{}:{}",
            tokenizer_model.as_deref().unwrap_or("none"),
            bos_token_id
                .map(|v| v.to_string())
                .unwrap_or_else(|| "none".to_string()),
            eos_token_id
                .map(|v| v.to_string())
                .unwrap_or_else(|| "none".to_string()),
            vocab_size,
            sample_hex
        )
    });

    Ok(GgufMetadataInfo {
        architecture,
        context_length,
        embedding_length,
        block_count,
        tensor_count,
        version,
        file_size_bytes,
        kv_pairs_count,
        tokenizer_model,
        tokenizer_pre,
        bos_token_id,
        eos_token_id,
        vocab_size,
        vocab_fingerprint,
        target_layers,
        has_mtp_heads,
        has_markov_head,
    })
}

const MAX_GGUF_ARRAY_DEPTH: usize = 16;

/// Helper to advance cursor past a GGUF value type.
fn skip_gguf_value(slice: &[u8], cursor: usize, val_type: u32) -> Result<usize, InferenceError> {
    skip_gguf_value_with_depth(slice, cursor, val_type, 0)
}

fn skip_gguf_value_with_depth(
    slice: &[u8],
    mut cursor: usize,
    val_type: u32,
    depth: usize,
) -> Result<usize, InferenceError> {
    if depth > MAX_GGUF_ARRAY_DEPTH {
        return Err(InferenceError::GgufParseError(
            "GGUF array nesting depth exceeded".into(),
        ));
    }

    match val_type {
        0 | 1 | 7 => {
            cursor = cursor
                .checked_add(1)
                .ok_or_else(|| InferenceError::GgufParseError("GGUF scalar cursor overflow".into()))?;
        }
        2 | 3 => {
            cursor = cursor
                .checked_add(2)
                .ok_or_else(|| InferenceError::GgufParseError("GGUF scalar cursor overflow".into()))?;
        }
        4..=6 => {
            cursor = cursor
                .checked_add(4)
                .ok_or_else(|| InferenceError::GgufParseError("GGUF scalar cursor overflow".into()))?;
        }
        10..=12 => {
            cursor = cursor
                .checked_add(8)
                .ok_or_else(|| InferenceError::GgufParseError("GGUF scalar cursor overflow".into()))?;
        }
        8 => {
            // string: len (u64) + bytes
            if cursor.checked_add(8).is_none_or(|e| e > slice.len()) {
                return Err(InferenceError::GgufParseError("Unexpected EOF in string value".into()));
            }
            let s_len_u64 = u64::from_le_bytes(slice[cursor..cursor + 8].try_into().unwrap_or([0; 8]));
            let s_len = usize::try_from(s_len_u64)
                .map_err(|_| InferenceError::GgufParseError("GGUF string length overflow".into()))?;
            cursor = cursor
                .checked_add(8)
                .and_then(|c| c.checked_add(s_len))
                .ok_or_else(|| InferenceError::GgufParseError("GGUF string length overflow".into()))?;
        }
        9 => {
            // array: item_type (u32) + len (u64) + items
            if cursor.checked_add(12).is_none_or(|e| e > slice.len()) {
                return Err(InferenceError::GgufParseError("Unexpected EOF in array header".into()));
            }
            let item_type = u32::from_le_bytes(slice[cursor..cursor + 4].try_into().unwrap_or([0; 4]));
            let arr_len_u64 = u64::from_le_bytes(slice[cursor + 4..cursor + 12].try_into().unwrap_or([0; 8]));
            let arr_len = usize::try_from(arr_len_u64)
                .map_err(|_| InferenceError::GgufParseError("GGUF array length overflow".into()))?;
            cursor += 12;

            let fixed_elem_size = match item_type {
                0 | 1 | 7 => Some(1usize),
                2 | 3 => Some(2usize),
                4..=6 => Some(4usize),
                10..=12 => Some(8usize),
                _ => None,
            };
            if let Some(elem_size) = fixed_elem_size {
                let total_bytes = arr_len.checked_mul(elem_size).ok_or_else(|| {
                    InferenceError::GgufParseError("GGUF array byte size overflow".into())
                })?;
                cursor = cursor.checked_add(total_bytes).ok_or_else(|| {
                    InferenceError::GgufParseError("GGUF array cursor overflow".into())
                })?;
            } else {
                for _ in 0..arr_len {
                    cursor = skip_gguf_value_with_depth(slice, cursor, item_type, depth + 1)?;
                }
            }
        }
        _ => {
            return Err(InferenceError::GgufParseError(format!(
                "Unknown GGUF value type: {}",
                val_type
            )));
        }
    }

    if cursor > slice.len() {
        Err(InferenceError::GgufParseError("GGUF value exceeded slice bounds".into()))
    } else {
        Ok(cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_gguf_mmap_o1_parsing() {
        let mut file = NamedTempFile::new().unwrap();

        // Build a synthetic valid GGUF v3 header
        let mut buf = Vec::new();
        // Magic
        buf.extend_from_slice(&GGUF_MAGIC);
        // Version 3
        buf.extend_from_slice(&3u32.to_le_bytes());
        // Tensor count: 120
        buf.extend_from_slice(&120u64.to_le_bytes());
        // KV count: 2
        buf.extend_from_slice(&2u64.to_le_bytes());

        // KV 1: general.architecture (string = "qwen2")
        let key1 = b"general.architecture";
        buf.extend_from_slice(&(key1.len() as u64).to_le_bytes());
        buf.extend_from_slice(key1);
        buf.extend_from_slice(&8u32.to_le_bytes()); // type 8 = string
        let val1 = b"qwen2";
        buf.extend_from_slice(&(val1.len() as u64).to_le_bytes());
        buf.extend_from_slice(val1);

        // KV 2: qwen2.context_length (u32 = 8192)
        let key2 = b"qwen2.context_length";
        buf.extend_from_slice(&(key2.len() as u64).to_le_bytes());
        buf.extend_from_slice(key2);
        buf.extend_from_slice(&4u32.to_le_bytes()); // type 4 = uint32
        buf.extend_from_slice(&8192u32.to_le_bytes());

        // Pad with dummy bytes
        buf.extend_from_slice(&[0u8; 128]);

        file.write_all(&buf).unwrap();

        let info = inspect_gguf_metadata_o1(file.path()).expect("Failed to parse GGUF metadata");

        assert_eq!(info.version, 3);
        assert_eq!(info.architecture, "qwen2");
        assert_eq!(info.context_length, 8192);
        assert_eq!(info.tensor_count, 120);
        assert_eq!(info.kv_pairs_count, 2);
    }

    #[test]
    fn test_gguf_mapped_reader_explicit_unload() {
        let mut file = NamedTempFile::new().unwrap();

        let mut buf = Vec::new();
        buf.extend_from_slice(&GGUF_MAGIC);
        buf.extend_from_slice(&3u32.to_le_bytes());
        buf.extend_from_slice(&10u64.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes()); // 0 KV pairs
        buf.extend_from_slice(&[0u8; 64]);
        file.write_all(&buf).unwrap();

        let mut reader = GgufMappedReader::open(file.path()).expect("Failed to open mapped reader");
        assert!(reader.is_loaded());
        assert_eq!(reader.metadata().version, 3);
        assert_eq!(reader.metadata().tensor_count, 10);

        // Explicitly unload virtual memory map
        reader.unload();
        assert!(!reader.is_loaded());
        assert!(reader.as_slice().is_none());

        // Calling unload multiple times is idempotent
        reader.unload();
        assert!(!reader.is_loaded());
    }

    fn create_synthetic_gguf_file(arch: &str) -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        let mut buf = Vec::new();
        buf.extend_from_slice(&GGUF_MAGIC);
        buf.extend_from_slice(&3u32.to_le_bytes()); // Version 3
        buf.extend_from_slice(&10u64.to_le_bytes()); // 10 tensors
        buf.extend_from_slice(&1u64.to_le_bytes()); // 1 KV pair

        let key = b"general.architecture";
        buf.extend_from_slice(&(key.len() as u64).to_le_bytes());
        buf.extend_from_slice(key);
        buf.extend_from_slice(&8u32.to_le_bytes()); // string
        let val = arch.as_bytes();
        buf.extend_from_slice(&(val.len() as u64).to_le_bytes());
        buf.extend_from_slice(val);
        buf.extend_from_slice(&[0u8; 64]);

        file.write_all(&buf).unwrap();
        file
    }

    #[test]
    fn test_gguf_handle_pool_lru_eviction() {
        let pool = BoundedGgufPool::with_capacity(3);
        assert_eq!(pool.capacity(), 3);
        assert_eq!(pool.len(), 0);

        let f1 = create_synthetic_gguf_file("model-1");
        let f2 = create_synthetic_gguf_file("model-2");
        let f3 = create_synthetic_gguf_file("model-3");
        let f4 = create_synthetic_gguf_file("model-4");

        // 1. Open models 1, 2, 3
        let r1 = pool.get_or_open(f1.path()).expect("Failed to open model 1");
        assert!(r1.read().unwrap().is_loaded());
        assert_eq!(pool.len(), 1);

        let r2 = pool.get_or_open(f2.path()).expect("Failed to open model 2");
        assert!(r2.read().unwrap().is_loaded());
        assert_eq!(pool.len(), 2);

        let r3 = pool.get_or_open(f3.path()).expect("Failed to open model 3");
        assert!(r3.read().unwrap().is_loaded());
        assert_eq!(pool.len(), 3);

        // 2. Re-access model 1: this updates model 1's recency timestamp (making model 2 the oldest)
        let _ = pool.get_or_open(f1.path()).expect("Failed to re-access model 1");

        // 3. Open model 4: capacity 3 reached -> triggers automatic eviction of oldest (model 2)
        let r4 = pool.get_or_open(f4.path()).expect("Failed to open model 4");
        assert!(r4.read().unwrap().is_loaded());
        assert_eq!(pool.len(), 3);

        // Model 2 must have suffered .unload() and removal from pool
        assert!(!r2.read().unwrap().is_loaded(), "Victim model 2 must have suffered .unload()");
        assert!(!pool.contains(f2.path()), "Pool must no longer contain model 2");

        // Models 1, 3, 4 must still be loaded in pool
        assert!(r1.read().unwrap().is_loaded(), "Model 1 must remain loaded");
        assert!(r3.read().unwrap().is_loaded(), "Model 3 must remain loaded");
        assert!(pool.contains(f1.path()));
        assert!(pool.contains(f3.path()));
        assert!(pool.contains(f4.path()));
    }

    #[tokio::test]
    async fn test_file_descriptor_exhaustion_prevention() {
        let pool = Arc::new(BoundedGgufPool::new());
        assert_eq!(pool.capacity(), MAX_MAPPED_HANDLES);

        // Create 32 synthetic GGUF model files (double the MAX_MAPPED_HANDLES = 16 ceiling)
        let temp_files: Vec<_> = (0..32)
            .map(|i| create_synthetic_gguf_file(&format!("subagent-model-{}", i)))
            .collect();
        let paths: Arc<Vec<PathBuf>> = Arc::new(temp_files.iter().map(|f| f.path().to_path_buf()).collect());

        // Spawn 20 concurrent subagents making repeated requests across various models
        let mut tasks = Vec::new();
        for subagent_id in 0..20 {
            let pool_clone = Arc::clone(&pool);
            let paths_clone = Arc::clone(&paths);

            tasks.push(tokio::spawn(async move {
                for round in 0..15 {
                    let target_idx = (subagent_id * 7 + round * 3) % paths_clone.len();
                    let target_path = &paths_clone[target_idx];

                    let reader = pool_clone.get_or_open(target_path).expect("Subagent open failed");
                    {
                        let guard = reader.read().expect("Lock poisoned");
                        assert!(guard.is_loaded());
                        assert_eq!(guard.metadata().version, 3);
                    }

                    // Invariant check: pool size and active handles must NEVER exceed MAX_MAPPED_HANDLES
                    assert!(pool_clone.len() <= MAX_MAPPED_HANDLES);
                    assert!(pool_clone.active_handles() <= MAX_MAPPED_HANDLES);
                }
            }));
        }

        for t in tasks {
            t.await.expect("Concurrent subagent task panicked");
        }

        // Final strict boundary assertions
        assert_eq!(pool.len(), MAX_MAPPED_HANDLES);
        assert_eq!(pool.active_handles(), MAX_MAPPED_HANDLES);
    }

    fn push_gguf_str(buf: &mut Vec<u8>, s: &str) {
        buf.extend_from_slice(&(s.len() as u64).to_le_bytes());
        buf.extend_from_slice(s.as_bytes());
    }

    fn push_gguf_kv_str(buf: &mut Vec<u8>, key: &str, val: &str) {
        push_gguf_str(buf, key);
        buf.extend_from_slice(&8u32.to_le_bytes());
        push_gguf_str(buf, val);
    }

    fn push_gguf_kv_u32(buf: &mut Vec<u8>, key: &str, val: u32) {
        push_gguf_str(buf, key);
        buf.extend_from_slice(&4u32.to_le_bytes());
        buf.extend_from_slice(&val.to_le_bytes());
    }

    fn push_gguf_tensor(buf: &mut Vec<u8>, name: &str, dims: &[u64]) {
        push_gguf_str(buf, name);
        buf.extend_from_slice(&(dims.len() as u32).to_le_bytes());
        for d in dims {
            buf.extend_from_slice(&d.to_le_bytes());
        }
        buf.extend_from_slice(&0u32.to_le_bytes()); // F32
        buf.extend_from_slice(&0u64.to_le_bytes()); // offset
    }

    #[test]
    fn test_gguf_o1_extracts_tokenizer_fingerprint_layers_mtp_and_markov() {
        let build_buf = |mutated_last_token: Option<&str>| {
            let mut buf = Vec::new();
            buf.extend_from_slice(&GGUF_MAGIC);
            buf.extend_from_slice(&3u32.to_le_bytes());
            buf.extend_from_slice(&3u64.to_le_bytes()); // 3 tensors
            buf.extend_from_slice(&10u64.to_le_bytes()); // 10 KV pairs

            push_gguf_kv_str(&mut buf, "general.architecture", "dflash");
            push_gguf_kv_u32(&mut buf, "dflash.embedding_length", 2560);
            push_gguf_kv_u32(&mut buf, "dflash.block_count", 5);
            push_gguf_kv_u32(&mut buf, "dflash.vocab_size", 300);
            push_gguf_kv_u32(&mut buf, "dflash.nextn_predict_layers", 1);
            push_gguf_kv_str(&mut buf, "tokenizer.ggml.model", "gpt2");
            push_gguf_kv_str(&mut buf, "tokenizer.ggml.pre", "spark2_5");
            push_gguf_kv_u32(&mut buf, "tokenizer.ggml.bos_token_id", 0);
            push_gguf_kv_u32(&mut buf, "tokenizer.ggml.eos_token_id", 1);

            // dflash.target_layers = [3, 11, 19, 26, 34]
            push_gguf_str(&mut buf, "dflash.target_layers");
            buf.extend_from_slice(&9u32.to_le_bytes()); // array
            buf.extend_from_slice(&4u32.to_le_bytes()); // uint32 items
            buf.extend_from_slice(&5u64.to_le_bytes()); // len = 5
            for layer in [3u32, 11, 19, 26, 34] {
                buf.extend_from_slice(&layer.to_le_bytes());
            }

            // Note: bump KV count to 11 so tokens is included too
            let kv_pos = 16;
            buf[kv_pos..kv_pos + 8].copy_from_slice(&11u64.to_le_bytes());

            // tokenizer.ggml.tokens (300 items)
            push_gguf_str(&mut buf, "tokenizer.ggml.tokens");
            buf.extend_from_slice(&9u32.to_le_bytes()); // array
            buf.extend_from_slice(&8u32.to_le_bytes()); // string items
            buf.extend_from_slice(&300u64.to_le_bytes());
            for i in 0..300usize {
                if i == 299 {
                    if let Some(tok) = mutated_last_token {
                        push_gguf_str(&mut buf, tok);
                        continue;
                    }
                }
                push_gguf_str(&mut buf, &format!("tok_{i}"));
            }

            // Tensor table entries (no weight bytes needed for metadata test)
            push_gguf_tensor(&mut buf, "blk.0.attn_gate.weight", &[2560, 2560]);
            push_gguf_tensor(&mut buf, "markov_w1.weight", &[2560, 128]);
            push_gguf_tensor(&mut buf, "mtp.0.weight", &[2560, 2560]);
            buf
        };

        let buf_a = build_buf(None);
        let info_a = parse_gguf_slice(&buf_a, buf_a.len() as u64).expect("parse buf_a");
        assert_eq!(info_a.architecture, "dflash");
        assert_eq!(info_a.embedding_length, 2560);
        assert_eq!(info_a.block_count, 5);
        assert_eq!(info_a.vocab_size, 300);
        assert_eq!(info_a.tokenizer_model.as_deref(), Some("gpt2"));
        assert_eq!(info_a.tokenizer_pre.as_deref(), Some("spark2_5"));
        assert_eq!(info_a.bos_token_id, Some(0));
        assert_eq!(info_a.eos_token_id, Some(1));
        assert_eq!(info_a.target_layers, vec![3, 11, 19, 26, 34]);
        assert!(info_a.has_mtp_heads);
        assert!(info_a.has_markov_head);
        assert!(info_a.vocab_fingerprint.is_some());

        let buf_b = build_buf(Some("mutated_tail_tok"));
        let info_b = parse_gguf_slice(&buf_b, buf_b.len() as u64).expect("parse buf_b");
        assert_ne!(
            info_a.vocab_fingerprint, info_b.vocab_fingerprint,
            "Changing a sampled token in tail-50 must alter vocab_fingerprint"
        );
    }

    #[test]
    fn test_gguf_crafted_key_len_overflow_rejected() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&GGUF_MAGIC);
        buf.extend_from_slice(&3u32.to_le_bytes()); // v3
        buf.extend_from_slice(&0u64.to_le_bytes()); // tensors
        buf.extend_from_slice(&1u64.to_le_bytes()); // 1 kv pair
        buf.extend_from_slice(&u64::MAX.to_le_bytes()); // crafted key_len = u64::MAX
        buf.extend_from_slice(&[0u8; 16]);

        let err = parse_gguf_slice(&buf, buf.len() as u64)
            .expect_err("overflowing GGUF key_len must return GgufParseError");
        assert!(matches!(err, InferenceError::GgufParseError(_)));
    }

    #[test]
    fn test_gguf_deeply_nested_array_depth_capped() {
        let mut buf = Vec::new();
        buf.extend_from_slice(&GGUF_MAGIC);
        buf.extend_from_slice(&3u32.to_le_bytes());
        buf.extend_from_slice(&0u64.to_le_bytes());
        buf.extend_from_slice(&1u64.to_le_bytes());
        let key = b"nested.bomb";
        buf.extend_from_slice(&(key.len() as u64).to_le_bytes());
        buf.extend_from_slice(key);
        buf.extend_from_slice(&9u32.to_le_bytes()); // array value
        // 20 nested array-of-array headers (> MAX_GGUF_ARRAY_DEPTH = 16)
        for _ in 0..20 {
            buf.extend_from_slice(&9u32.to_le_bytes()); // item_type = array
            buf.extend_from_slice(&1u64.to_le_bytes()); // len = 1
        }
        buf.extend_from_slice(&4u32.to_le_bytes()); // inner uint32
        buf.extend_from_slice(&0u64.to_le_bytes());

        let err = parse_gguf_slice(&buf, buf.len() as u64)
            .expect_err("deeply nested GGUF array must fail depth guard");
        assert!(matches!(err, InferenceError::GgufParseError(_)));
    }
}
