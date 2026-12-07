//! Linear PII Redactor and Reversible Pseudonymization Customs (`v0.9.7`).
//!
//! Provides:
//! 1. `PiiRedactor`: fast linear redaction of technical secrets/paths (`__SOULS_PII_<id>__`).
//! 2. `ReversiblePseudonymizer` & `PseudonymSessionStore`: coherent, mathematically
//!    validated pseudonymization (`[TITULAR]`, `[CPF_1]`, `[CNPJ_1]`, `[CONTA_1]`,
//!    `[BANCO_1]`, `[PESSOA_1]`, etc.) in RAM with TTL for outbound paid cloud calls.
//!
//! Conforms to CRATES_SPECIFICATION.md Section 2.2 and ADR-038.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use souls_protocol::{PseudonymEntityKind, PseudonymReplacementDto, PseudonymizeResponseDto};

/// Canonical patterns recognized for PII detection.
pub const CANONICAL_PII_PATTERNS: &[&str] = &[
    "Bearer ",
    "bearer ",
    "api_key:",
    "api-key:",
    "apikey:",
    "token:",
    "secret:",
    "password:",
    "API_KEY=",
    "TOKEN=",
    "C:\\Users\\",
    "C:\\Program Files\\",
    "D:\\",
    "/home/",
    "/root/",
    "/etc/passwd",
    "/var/log/",
    ".ssh/id_rsa",
    ".aws/credentials",
    ".env",
];

/// Redactor engine managing reversible tokens.
#[derive(Clone)]
pub struct PiiRedactor {
    token_store: Arc<RwLock<HashMap<u64, String>>>,
    enabled: bool,
}

impl PiiRedactor {
    /// Creates a new redactor with the specified enablement status.
    /// By default, PII redaction is disabled unless explicitly activated.
    #[must_use]
    pub fn new(enabled: bool) -> Self {
        Self {
            token_store: Arc::new(RwLock::new(HashMap::new())),
            enabled,
        }
    }

    /// Checks if redaction is currently active.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Sets the active redaction status.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Redacts raw input bytes.
    ///
    /// Fail-soft: if disabled or invalid UTF-8, returns the original input unchanged.
    pub fn redact(&self, body: &[u8]) -> Vec<u8> {
        if !self.enabled {
            return body.to_vec();
        }

        let text = match std::str::from_utf8(body) {
            Ok(s) => s,
            Err(_) => return body.to_vec(),
        };

        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        let bytes = text.as_bytes();
        let len = bytes.len();

        while i < len {
            if let Some((pattern_len, is_prefix)) = match_pattern_at(&text[i..]) {
                let start = i;
                let mut end = if is_prefix {
                    expand_match_boundary(text, start, start + pattern_len)
                } else {
                    start + pattern_len
                };
                while end < len && !text.is_char_boundary(end) {
                    end += 1;
                }

                let original = &text[start..end];
                let token_id = hash_pii_token(original);
                let token = format!("__SOULS_PII_{:016x}__", token_id);

                if let Ok(mut store) = self.token_store.write() {
                    store.entry(token_id).or_insert_with(|| original.to_string());
                }

                out.push_str(&token);
                i = end;
            } else {
                // Advance to next char boundary safely
                let next_char = text[i..].chars().next().map_or(1, |c| c.len_utf8());
                out.push_str(&text[i..i + next_char]);
                i += next_char;
            }
        }

        out.into_bytes()
    }

    /// Reverses an opaque token back to its original value if present in the token store.
    #[must_use]
    pub fn reverse(&self, token: &str) -> Option<String> {
        let id_str = token
            .strip_prefix("__SOULS_PII_")?
            .strip_suffix("__")?;
        let id = u64::from_str_radix(id_str, 16).ok()?;

        let store = self.token_store.read().ok()?;
        store.get(&id).cloned()
    }

    /// Replaces all `__SOULS_PII_<id>__` tokens in the provided text with their original values.
    #[must_use]
    pub fn unredact_text(&self, text: &str) -> String {
        let store = match self.token_store.read() {
            Ok(s) => s,
            Err(_) => return text.to_string(),
        };

        let mut result = text.to_string();
        for (id, original) in store.iter() {
            let token = format!("__SOULS_PII_{:016x}__", id);
            result = result.replace(&token, original);
        }
        result
    }

    /// Number of distinct tokens currently tracked in memory.
    #[must_use]
    pub fn token_count(&self) -> usize {
        self.token_store.read().map(|m| m.len()).unwrap_or(0)
    }
}

impl Default for PiiRedactor {
    fn default() -> Self {
        Self::new(false)
    }
}

/// Matches any canonical pattern at the prefix of slice.
/// Returns (matched_length, needs_expansion_flag).
fn match_pattern_at(slice: &str) -> Option<(usize, bool)> {
    let slice_bytes = slice.as_bytes();
    for &pattern in CANONICAL_PII_PATTERNS {
        let pat_bytes = pattern.as_bytes();
        if slice_bytes.len() >= pat_bytes.len()
            && slice_bytes[..pat_bytes.len()].eq_ignore_ascii_case(pat_bytes)
        {
            // If it ends with separator or whitespace, it's a prefix to expand
            let ends_with_sep = pattern.ends_with(' ')
                || pattern.ends_with(':')
                || pattern.ends_with('=')
                || pattern.ends_with('\\')
                || pattern.ends_with('/');
            return Some((pattern.len(), ends_with_sep));
        }
    }
    None
}

/// Expands match boundary to capture associated value (tokens, paths, keys).
fn expand_match_boundary(text: &str, _start: usize, end: usize) -> usize {
    let bytes = text.as_bytes();
    let len = bytes.len();
    if end >= len {
        return end;
    }

    let mut i = end;
    // Consume optional whitespace
    while i < len && (bytes[i] == b' ' || bytes[i] == b'\t') {
        i += 1;
    }

    // Read characters until terminal delimiter (space, quotes, comma, closing braces, newline)
    while i < len {
        let c = bytes[i];
        if c == b' ' || c == b'"' || c == b'\'' || c == b',' || c == b'\n' || c == b'\r' || c == b'}' || c == b']' {
            break;
        }
        i += 1;
    }

    i
}

/// FNV-1a 64-bit hash for deterministic token identifiers.
fn hash_pii_token(s: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut hasher);
    hasher.finish()
}

// ============================================================================
// Reversible Pseudonymization Customs (v0.9.7 / 3-Level Privacy Policy)
// ============================================================================

static PSEUDO_SESSION_SEQ: AtomicU64 = AtomicU64::new(1);

const DEFAULT_SESSION_TTL_SECS: u64 = 1800;

/// Public catalog of generic financial institutions (zero personal data).
const PUBLIC_FINANCIAL_INSTITUTIONS: &[&str] = &[
    "caixa economica federal",
    "caixa econômica federal",
    "interactive brokers",
    "banco do brasil",
    "xp investimentos",
    "caixa econômica",
    "caixa economica",
    "clear corretora",
    "charles schwab",
    "mercado pago",
    "nu pagamentos",
    "itau unibanco",
    "itaú unibanco",
    "corretora rico",
    "btg pactual",
    "banco inter",
    "banco safra",
    "santander",
    "pagseguro",
    "bradesco",
    "banrisul",
    "c6 bank",
    "pagbank",
    "sicredi",
    "sicoob",
    "nubank",
    "picpay",
    "revolut",
    "avenue",
    "nomad",
    "itaú",
    "itau",
];

/// Configuration for the reversible pseudonymization customs.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PseudonymizerConfig {
    #[serde(default)]
    pub owner_names: Vec<String>,
    #[serde(default)]
    pub extra_people: Vec<String>,
    #[serde(default)]
    pub extra_institutions: Vec<String>,
    #[serde(default)]
    pub mask_monetary_values: bool,
    #[serde(default = "default_session_ttl_secs")]
    pub session_ttl_secs: u64,
}

fn default_session_ttl_secs() -> u64 {
    DEFAULT_SESSION_TTL_SECS
}

impl Default for PseudonymizerConfig {
    fn default() -> Self {
        Self {
            owner_names: Vec::new(),
            extra_people: Vec::new(),
            extra_institutions: Vec::new(),
            mask_monetary_values: false,
            session_ttl_secs: DEFAULT_SESSION_TTL_SECS,
        }
    }
}

/// Loads user-configured local privacy aliases from `<config_dir>/privacy_aliases.json`.
/// Fail-soft: returns default empty aliases if absent or malformed.
#[must_use]
pub fn load_local_privacy_aliases(config_dir: &Path) -> PseudonymizerConfig {
    let path = config_dir.join("privacy_aliases.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return PseudonymizerConfig::default();
    };
    serde_json::from_str::<PseudonymizerConfig>(&raw).unwrap_or_default()
}

/// Validates a Brazilian CPF number (11 digits, rejects repeated digits, checks 2 mod-11 digits).
#[must_use]
pub fn is_valid_cpf(raw: &str) -> bool {
    let digits: Vec<u8> = raw
        .bytes()
        .filter(|b| b.is_ascii_digit())
        .map(|b| b - b'0')
        .collect();
    if digits.len() != 11 {
        return false;
    }
    if digits.iter().all(|&d| d == digits[0]) {
        return false;
    }
    let sum1: u32 = digits[..9]
        .iter()
        .enumerate()
        .map(|(i, &d)| (d as u32) * (10 - i as u32))
        .sum();
    let rem1 = (sum1 * 10) % 11;
    let dv1 = if rem1 == 10 { 0 } else { rem1 as u8 };
    if dv1 != digits[9] {
        return false;
    }

    let sum2: u32 = digits[..10]
        .iter()
        .enumerate()
        .map(|(i, &d)| (d as u32) * (11 - i as u32))
        .sum();
    let rem2 = (sum2 * 10) % 11;
    let dv2 = if rem2 == 10 { 0 } else { rem2 as u8 };
    dv2 == digits[10]
}

/// Validates a Brazilian CNPJ number (14 digits, rejects repeated digits, checks 2 mod-11 digits).
#[must_use]
pub fn is_valid_cnpj(raw: &str) -> bool {
    let digits: Vec<u8> = raw
        .bytes()
        .filter(|b| b.is_ascii_digit())
        .map(|b| b - b'0')
        .collect();
    if digits.len() != 14 {
        return false;
    }
    if digits.iter().all(|&d| d == digits[0]) {
        return false;
    }
    const W1: [u32; 12] = [5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];
    const W2: [u32; 13] = [6, 5, 4, 3, 2, 9, 8, 7, 6, 5, 4, 3, 2];

    let sum1: u32 = digits[..12]
        .iter()
        .zip(W1.iter())
        .map(|(&d, &w)| (d as u32) * w)
        .sum();
    let rem1 = sum1 % 11;
    let dv1 = if rem1 < 2 { 0 } else { (11 - rem1) as u8 };
    if dv1 != digits[12] {
        return false;
    }

    let sum2: u32 = digits[..13]
        .iter()
        .zip(W2.iter())
        .map(|(&d, &w)| (d as u32) * w)
        .sum();
    let rem2 = sum2 % 11;
    let dv2 = if rem2 < 2 { 0 } else { (11 - rem2) as u8 };
    dv2 == digits[13]
}

/// Validates a credit/debit card number using the Luhn checksum (13..=19 digits).
#[must_use]
pub fn is_valid_luhn(raw: &str) -> bool {
    let digits: Vec<u8> = raw
        .bytes()
        .filter(|b| b.is_ascii_digit())
        .map(|b| b - b'0')
        .collect();
    if !(13..=19).contains(&digits.len()) {
        return false;
    }
    if digits.iter().all(|&d| d == digits[0]) {
        return false;
    }
    let mut sum = 0u32;
    let mut double = false;
    for &d in digits.iter().rev() {
        let mut val = d as u32;
        if double {
            val *= 2;
            if val > 9 {
                val -= 9;
            }
        }
        sum += val;
        double = !double;
    }
    sum.is_multiple_of(10)
}

#[derive(Debug, Clone)]
struct SpanMatch {
    start: usize,
    end: usize,
    priority: u8,
    kind: PseudonymEntityKind,
    canonical_key: String,
}

/// Stateful per-session pseudonymizer mapping sensitive entities to coherent reversible tags.
#[derive(Debug, Clone, Default)]
pub struct ReversiblePseudonymizer {
    canonical_to_tag: HashMap<(PseudonymEntityKind, String), String>,
    tag_to_original: HashMap<String, String>,
    tag_kinds: HashMap<String, PseudonymEntityKind>,
    counters: HashMap<PseudonymEntityKind, usize>,
}

impl ReversiblePseudonymizer {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Assigns or reuses a coherent semantic tag for `(kind, canonical_key, raw_original)`.
    fn assign_tag(
        &mut self,
        kind: PseudonymEntityKind,
        canonical_key: String,
        raw_original: &str,
    ) -> String {
        let map_key = (kind, canonical_key);
        if let Some(existing) = self.canonical_to_tag.get(&map_key) {
            return existing.clone();
        }

        let tag = if kind == PseudonymEntityKind::Owner {
            "[TITULAR]".to_string()
        } else {
            let count = self.counters.entry(kind).or_insert(0);
            *count += 1;
            let prefix = match kind {
                PseudonymEntityKind::Owner => "TITULAR",
                PseudonymEntityKind::Cpf => "CPF",
                PseudonymEntityKind::Cnpj => "CNPJ",
                PseudonymEntityKind::BankAccount => "CONTA",
                PseudonymEntityKind::CreditCard => "CARTAO",
                PseudonymEntityKind::PixKey => "PIX",
                PseudonymEntityKind::Bank => "BANCO",
                PseudonymEntityKind::Person => "PESSOA",
                PseudonymEntityKind::Email => "EMAIL",
                PseudonymEntityKind::Phone => "TELEFONE",
                PseudonymEntityKind::Secret => "SEGREDO",
                PseudonymEntityKind::LocalPath => "CAMINHO",
                PseudonymEntityKind::MonetaryValue => "VALOR",
            };
            format!("[{prefix}_{count}]")
        };

        self.canonical_to_tag.insert(map_key, tag.clone());
        self.tag_to_original
            .entry(tag.clone())
            .or_insert_with(|| raw_original.to_string());
        self.tag_kinds.insert(tag.clone(), kind);
        tag
    }

    /// Pseudonymizes `text` into coherent tags without storing original values in `PseudonymReplacementDto`.
    pub fn pseudonymize_text(
        &mut self,
        text: &str,
        session_id: &str,
        config: &PseudonymizerConfig,
        dry_run: bool,
    ) -> PseudonymizeResponseDto {
        let mut candidates = collect_all_candidates(text, config);
        // Sort by start ascending, then higher priority, then longer span
        candidates.sort_by(|a, b| {
            a.start
                .cmp(&b.start)
                .then_with(|| b.priority.cmp(&a.priority))
                .then_with(|| (b.end - b.start).cmp(&(a.end - a.start)))
        });

        let mut selected: Vec<SpanMatch> = Vec::new();
        let mut cursor_end = 0usize;
        for cand in candidates {
            if cand.start >= cursor_end && cand.end > cand.start {
                cursor_end = cand.end;
                selected.push(cand);
            }
        }

        let mut out = String::with_capacity(text.len());
        let mut pos = 0usize;
        let mut tag_counts: BTreeMap<String, (PseudonymEntityKind, usize)> = BTreeMap::new();
        let mut total_redactions = 0usize;

        for m in selected {
            if m.start > pos {
                out.push_str(&text[pos..m.start]);
            }
            let original = &text[m.start..m.end];
            let tag = self.assign_tag(m.kind, m.canonical_key, original);
            out.push_str(&tag);
            let entry = tag_counts.entry(tag).or_insert((m.kind, 0));
            entry.1 += 1;
            total_redactions += 1;
            pos = m.end;
        }
        if pos < text.len() {
            out.push_str(&text[pos..]);
        }

        let replacements = tag_counts
            .into_iter()
            .map(|(tag, (kind, occurrences))| PseudonymReplacementDto {
                tag,
                kind,
                occurrences,
            })
            .collect();

        PseudonymizeResponseDto {
            session_id: session_id.to_string(),
            sanitized_text: out,
            replacements,
            total_redactions,
            ttl_secs: config.session_ttl_secs.max(60),
            dry_run,
        }
    }

    /// Rehydrates coherent tags (`[CPF_1]`, `[TITULAR]`, and bracketless variants like `CPF_1`
    /// on strict token boundaries) back to the original values stored in RAM.
    #[must_use]
    pub fn rehydrate(&self, text: &str) -> String {
        if self.tag_to_original.is_empty() || text.is_empty() {
            return text.to_string();
        }

        let mut pairs: Vec<(&String, &String)> = self.tag_to_original.iter().collect();
        pairs.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

        let mut out = text.to_string();
        for (tag, original) in &pairs {
            if out.contains(tag.as_str()) {
                out = out.replace(tag.as_str(), original.as_str());
            }
        }

        // Tolerate bracketless fallback (e.g. `CPF_1` without `[...]`) on strict identifier boundaries
        for (tag, original) in &pairs {
            if let Some(bare) = tag.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                out = replace_bare_tag_word_boundary(&out, bare, original);
            }
        }

        out
    }

    #[must_use]
    pub fn tag_count(&self) -> usize {
        self.tag_to_original.len()
    }
}

fn replace_bare_tag_word_boundary(text: &str, bare_tag: &str, replacement: &str) -> String {
    if !text.contains(bare_tag) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    let bytes = text.as_bytes();
    while let Some(rel) = text[i..].find(bare_tag) {
        let start = i + rel;
        let end = start + bare_tag.len();
        let left_ok = start == 0 || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
        let right_ok = end == bytes.len() || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
        if left_ok && right_ok {
            out.push_str(&text[i..start]);
            out.push_str(replacement);
            i = end;
        } else {
            out.push_str(&text[i..end]);
            i = end;
        }
    }
    out.push_str(&text[i..]);
    out
}

#[derive(Debug, Clone)]
struct StoredSession {
    pseudonymizer: ReversiblePseudonymizer,
    last_accessed: Instant,
    ttl_secs: u64,
}

/// Thread-safe, RAM-only session store with TTL expiration for reversible pseudonymization.
#[derive(Clone, Default)]
pub struct PseudonymSessionStore {
    sessions: Arc<RwLock<HashMap<String, StoredSession>>>,
}

impl std::fmt::Debug for PseudonymSessionStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let count = self.sessions.read().map(|s| s.len()).unwrap_or(0);
        f.debug_struct("PseudonymSessionStore")
            .field("active_sessions", &count)
            .finish()
    }
}

impl PseudonymSessionStore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn next_session_id() -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let seq = PSEUDO_SESSION_SEQ.fetch_add(1, Ordering::Relaxed);
        format!("ps-{nanos:x}-{seq:x}")
    }

    /// Pseudonymizes `text` inside an existing or new RAM session (or previews without persisting when `dry_run = true`).
    pub fn pseudonymize(
        &self,
        session_id: Option<&str>,
        text: &str,
        config: &PseudonymizerConfig,
        dry_run: bool,
    ) -> PseudonymizeResponseDto {
        self.evict_expired();
        let ttl_secs = config.session_ttl_secs.max(60);

        if dry_run {
            let mut preview = session_id
                .and_then(|sid| {
                    self.sessions
                        .read()
                        .ok()
                        .and_then(|map| map.get(sid).map(|s| s.pseudonymizer.clone()))
                })
                .unwrap_or_default();
            let sid = session_id
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("dry-run")
                .to_string();
            return preview.pseudonymize_text(text, &sid, config, true);
        }

        let sid = session_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(Self::next_session_id);

        if let Ok(mut guard) = self.sessions.write() {
            let entry = guard.entry(sid.clone()).or_insert_with(|| StoredSession {
                pseudonymizer: ReversiblePseudonymizer::new(),
                last_accessed: Instant::now(),
                ttl_secs,
            });
            entry.last_accessed = Instant::now();
            entry.ttl_secs = ttl_secs;
            return entry.pseudonymizer.pseudonymize_text(text, &sid, config, false);
        }

        let mut fallback = ReversiblePseudonymizer::new();
        fallback.pseudonymize_text(text, &sid, config, false)
    }

    /// Rehydrates `text` using the RAM mapping for `session_id`, returning `None` if expired or missing.
    #[must_use]
    pub fn rehydrate(&self, session_id: &str, text: &str) -> Option<String> {
        self.evict_expired();
        let mut guard = self.sessions.write().ok()?;
        let entry = guard.get_mut(session_id)?;
        if entry.last_accessed.elapsed() >= Duration::from_secs(entry.ttl_secs) {
            guard.remove(session_id);
            return None;
        }
        entry.last_accessed = Instant::now();
        Some(entry.pseudonymizer.rehydrate(text))
    }

    /// Removes a session immediately from RAM.
    pub fn purge_session(&self, session_id: &str) -> bool {
        self.sessions
            .write()
            .map(|mut guard| guard.remove(session_id).is_some())
            .unwrap_or(false)
    }

    /// Evicts all expired sessions from RAM, returning how many were purged.
    pub fn evict_expired(&self) -> usize {
        let Ok(mut guard) = self.sessions.write() else {
            return 0;
        };
        let before = guard.len();
        guard.retain(|_, v| v.last_accessed.elapsed() < Duration::from_secs(v.ttl_secs));
        before.saturating_sub(guard.len())
    }

    #[must_use]
    pub fn active_session_count(&self) -> usize {
        self.sessions.read().map(|s| s.len()).unwrap_or(0)
    }
}

fn is_word_boundary_char(ch: char) -> bool {
    !(ch.is_alphanumeric() || ch == '_')
}

fn collect_phrase_matches(
    text: &str,
    phrases: &[&str],
    kind: PseudonymEntityKind,
    priority: u8,
    canonical_override: Option<&str>,
    out: &mut Vec<SpanMatch>,
) {
    if phrases.is_empty() || text.is_empty() {
        return;
    }
    let needle_chars_len = |s: &str| s.chars().count();
    for &raw_phrase in phrases {
        let trimmed = raw_phrase.trim();
        if trimmed.len() < 2 {
            continue;
        }
        let needle = trimmed.to_lowercase();
        let nchars = needle_chars_len(&needle);
        for (start, _) in text.char_indices() {
            let Some((end, _)) = text[start..].char_indices().nth(nchars)
                .map(|(off, ch)| (start + off, ch))
                .or_else(|| {
                    if text[start..].chars().count() == nchars {
                        Some((text.len(), '\0'))
                    } else {
                        None
                    }
                })
            else {
                continue;
            };
            if text[start..end].to_lowercase() != needle {
                continue;
            }
            let left_ok = text[..start]
                .chars()
                .next_back()
                .is_none_or(is_word_boundary_char);
            let right_ok = text[end..]
                .chars()
                .next()
                .is_none_or(is_word_boundary_char);
            if left_ok && right_ok {
                let canonical = canonical_override
                    .map(ToOwned::to_owned)
                    .unwrap_or_else(|| needle.clone());
                out.push(SpanMatch {
                    start,
                    end,
                    priority,
                    kind,
                    canonical_key: canonical,
                });
            }
        }
    }
}

fn collect_all_candidates(text: &str, config: &PseudonymizerConfig) -> Vec<SpanMatch> {
    let mut matches = Vec::new();

    // 1. User-configured Owner & People aliases (zero personal data hardcoded)
    let owner_refs: Vec<&str> = config.owner_names.iter().map(String::as_str).collect();
    collect_phrase_matches(
        text,
        &owner_refs,
        PseudonymEntityKind::Owner,
        100,
        Some("owner"),
        &mut matches,
    );

    let people_refs: Vec<&str> = config.extra_people.iter().map(String::as_str).collect();
    collect_phrase_matches(
        text,
        &people_refs,
        PseudonymEntityKind::Person,
        95,
        None,
        &mut matches,
    );

    // 2. Technical secrets & local paths
    collect_secret_and_path_matches(text, &mut matches);

    // 3. Validated CPF, CNPJ, Credit Cards & UUID PIX keys
    collect_numeric_id_matches(text, &mut matches);

    // 4. Bank Agency / Account pairs (`Agência 1234 / Conta 56789-0`)
    collect_bank_account_matches(text, &mut matches);

    // 5. Emails (excluding versioned packages like `mcp-remote@0.1.38`) & BR Phones
    collect_email_matches(text, &mut matches);
    collect_phone_matches(text, &mut matches);

    // 6. Financial Institutions
    let mut inst_refs: Vec<&str> = PUBLIC_FINANCIAL_INSTITUTIONS.to_vec();
    for extra in &config.extra_institutions {
        inst_refs.push(extra.as_str());
    }
    collect_phrase_matches(
        text,
        &inst_refs,
        PseudonymEntityKind::Bank,
        65,
        None,
        &mut matches,
    );

    // 7. Monetary values (opt-in only)
    if config.mask_monetary_values {
        collect_monetary_matches(text, &mut matches);
    }

    matches
}

fn collect_secret_and_path_matches(text: &str, out: &mut Vec<SpanMatch>) {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        if let Some((pat_len, is_prefix)) = match_pattern_at(&text[i..]) {
            let start = i;
            let mut end = if is_prefix {
                expand_match_boundary(text, start, start + pat_len)
            } else {
                start + pat_len
            };
            while end < len && !text.is_char_boundary(end) {
                end += 1;
            }
            let slice = &text[start..end];
            let lower = slice.to_ascii_lowercase();
            let is_path = lower.starts_with("c:\\")
                || lower.starts_with("d:\\")
                || lower.starts_with("/home/")
                || lower.starts_with("/root/")
                || lower.starts_with("/etc/")
                || lower.starts_with("/var/");
            out.push(SpanMatch {
                start,
                end,
                priority: 90,
                kind: if is_path {
                    PseudonymEntityKind::LocalPath
                } else {
                    PseudonymEntityKind::Secret
                },
                canonical_key: slice.to_string(),
            });
            i = end.max(i + 1);
            continue;
        }
        // Detect standalone sk-... / ghp_... / AIza... tokens
        let rem = &text[i..];
        let left_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if left_ok
            && (rem.starts_with("sk-")
                || rem.starts_with("ghp_")
                || rem.starts_with("AIza"))
        {
            let mut end = i;
            while end < len
                && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_' || bytes[end] == b'-')
            {
                end += 1;
            }
            if end - i >= 16 {
                out.push(SpanMatch {
                    start: i,
                    end,
                    priority: 90,
                    kind: PseudonymEntityKind::Secret,
                    canonical_key: text[i..end].to_string(),
                });
                i = end;
                continue;
            }
        }
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
}

fn collect_numeric_id_matches(text: &str, out: &mut Vec<SpanMatch>) {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        // UUID PIX key: 8-4-4-4-12 hex
        if i + 36 <= len
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
            && bytes[i + 8] == b'-'
            && bytes[i + 13] == b'-'
            && bytes[i + 18] == b'-'
            && bytes[i + 23] == b'-'
            && (i + 36 == len || !bytes[i + 36].is_ascii_alphanumeric())
        {
            let candidate = &text[i..i + 36];
            let is_uuid = candidate
                .bytes()
                .enumerate()
                .all(|(idx, b)| match idx {
                    8 | 13 | 18 | 23 => b == b'-',
                    _ => b.is_ascii_hexdigit(),
                });
            if is_uuid {
                out.push(SpanMatch {
                    start: i,
                    end: i + 36,
                    priority: 85,
                    kind: PseudonymEntityKind::PixKey,
                    canonical_key: candidate.to_ascii_lowercase(),
                });
                i += 36;
                continue;
            }
        }

        if bytes[i].is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            // Formatted CNPJ: XX.XXX.XXX/XXXX-XX (18 chars)
            if i + 18 <= len
                && bytes[i + 2] == b'.'
                && bytes[i + 6] == b'.'
                && bytes[i + 10] == b'/'
                && bytes[i + 15] == b'-'
                && (i + 18 == len || !bytes[i + 18].is_ascii_alphanumeric())
            {
                let cand = &text[i..i + 18];
                if is_valid_cnpj(cand) {
                    let digits: String = cand.chars().filter(char::is_ascii_digit).collect();
                    out.push(SpanMatch {
                        start: i,
                        end: i + 18,
                        priority: 88,
                        kind: PseudonymEntityKind::Cnpj,
                        canonical_key: digits,
                    });
                    i += 18;
                    continue;
                }
            }

            // Formatted CPF: XXX.XXX.XXX-XX (14 chars)
            if i + 14 <= len
                && bytes[i + 3] == b'.'
                && bytes[i + 7] == b'.'
                && bytes[i + 11] == b'-'
                && (i + 14 == len || !bytes[i + 14].is_ascii_alphanumeric())
            {
                let cand = &text[i..i + 14];
                if is_valid_cpf(cand) {
                    let digits: String = cand.chars().filter(char::is_ascii_digit).collect();
                    out.push(SpanMatch {
                        start: i,
                        end: i + 14,
                        priority: 88,
                        kind: PseudonymEntityKind::Cpf,
                        canonical_key: digits,
                    });
                    i += 14;
                    continue;
                }
            }

            // Contiguous digit run (11 = CPF, 14 = CNPJ, 13..=19 = Luhn card)
            let mut end_contig = i;
            while end_contig < len && bytes[end_contig].is_ascii_digit() {
                end_contig += 1;
            }
            let right_contig_ok = end_contig == len || !bytes[end_contig].is_ascii_alphanumeric();
            if right_contig_ok {
                let dlen = end_contig - i;
                let cand = &text[i..end_contig];
                if dlen == 11 && is_valid_cpf(cand) {
                    out.push(SpanMatch {
                        start: i,
                        end: end_contig,
                        priority: 86,
                        kind: PseudonymEntityKind::Cpf,
                        canonical_key: cand.to_string(),
                    });
                    i = end_contig;
                    continue;
                } else if dlen == 14 && is_valid_cnpj(cand) {
                    out.push(SpanMatch {
                        start: i,
                        end: end_contig,
                        priority: 86,
                        kind: PseudonymEntityKind::Cnpj,
                        canonical_key: cand.to_string(),
                    });
                    i = end_contig;
                    continue;
                } else if (13..=19).contains(&dlen) && is_valid_luhn(cand) {
                    out.push(SpanMatch {
                        start: i,
                        end: end_contig,
                        priority: 84,
                        kind: PseudonymEntityKind::CreditCard,
                        canonical_key: cand.to_string(),
                    });
                    i = end_contig;
                    continue;
                }
            }

            // Grouped card number with spaces or dashes (e.g. 4111 1111 1111 1111)
            let mut end_grp = i;
            let mut digits_only = String::new();
            let mut valid_groups = true;
            while end_grp < len {
                let b = bytes[end_grp];
                if b.is_ascii_digit() {
                    digits_only.push(b as char);
                    end_grp += 1;
                } else if (b == b' ' || b == b'-')
                    && end_grp + 1 < len
                    && bytes[end_grp + 1].is_ascii_digit()
                {
                    end_grp += 1;
                } else {
                    if b.is_ascii_alphabetic() {
                        valid_groups = false;
                    }
                    break;
                }
            }
            if valid_groups
                && end_grp > end_contig
                && (13..=19).contains(&digits_only.len())
                && is_valid_luhn(&digits_only)
            {
                out.push(SpanMatch {
                    start: i,
                    end: end_grp,
                    priority: 84,
                    kind: PseudonymEntityKind::CreditCard,
                    canonical_key: digits_only,
                });
                i = end_grp;
                continue;
            }
        }

        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
}

fn collect_bank_account_matches(text: &str, out: &mut Vec<SpanMatch>) {
    let lower = text.to_lowercase();
    let prefixes = [
        "agencia ", "agência ", "ag. ", "ag ", "conta ", "c/c ", "cc ",
    ];
    for pat in prefixes {
        let mut search_from = 0usize;
        while let Some(rel) = lower[search_from..].find(pat) {
            let start = search_from + rel;
            if text.is_char_boundary(start) {
                let left_ok = text[..start]
                    .chars()
                    .next_back()
                    .is_none_or(is_word_boundary_char);
                if left_ok {
                    let after = start + pat.len();
                    if let Some(end) = scan_agency_account_tail(text, after) {
                        let raw = &text[start..end];
                        let norm: String = raw
                            .chars()
                            .filter(|c| c.is_ascii_alphanumeric())
                            .collect::<String>()
                            .to_ascii_lowercase();
                        out.push(SpanMatch {
                            start,
                            end,
                            priority: 82,
                            kind: PseudonymEntityKind::BankAccount,
                            canonical_key: norm,
                        });
                    }
                }
            }
            search_from = start + pat.len();
        }
    }
}

fn scan_agency_account_tail(text: &str, mut pos: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    // Require at least 3 digits in the first account/agency number
    let mut digits_found = 0usize;
    while pos < len && (bytes[pos].is_ascii_digit() || bytes[pos] == b'-' || bytes[pos] == b'.') {
        if bytes[pos].is_ascii_digit() {
            digits_found += 1;
        }
        pos += 1;
    }
    if digits_found < 3 {
        return None;
    }

    // Optionally continue across `/ conta XXXX-X` or `cc XXXX-X`
    let tail_lower = text[pos..].to_lowercase();
    for connector in [" / conta ", " conta ", "/conta ", " / cc ", " cc ", " c/c ", "/"] {
        if tail_lower.starts_with(connector) {
            let mut next = pos + connector.len();
            while next < len && bytes[next] == b' ' {
                next += 1;
            }
            let mut acct_digits = 0usize;
            while next < len
                && (bytes[next].is_ascii_digit()
                    || bytes[next] == b'-'
                    || bytes[next] == b'x'
                    || bytes[next] == b'X')
            {
                if bytes[next].is_ascii_digit() {
                    acct_digits += 1;
                }
                next += 1;
            }
            if acct_digits >= 3 {
                return Some(next);
            }
        }
    }

    // Single standalone `conta XXXX-X` only if it contains a check-digit hyphen or >= 5 digits
    let fragment = &text[..pos];
    if digits_found >= 5 || fragment.ends_with(|c: char| c.is_ascii_digit()) && digits_found >= 4 {
        return Some(pos);
    }
    None
}

fn collect_email_matches(text: &str, out: &mut Vec<SpanMatch>) {
    let bytes = text.as_bytes();
    let len = bytes.len();
    for (at_idx, &b) in bytes.iter().enumerate() {
        if b != b'@' {
            continue;
        }
        let mut start = at_idx;
        while start > 0 {
            let c = bytes[start - 1];
            if c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'%' | b'+' | b'-') {
                start -= 1;
            } else {
                break;
            }
        }
        let mut end = at_idx + 1;
        while end < len {
            let c = bytes[end];
            if c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-') {
                end += 1;
            } else {
                break;
            }
        }
        if start == at_idx || end <= at_idx + 3 {
            continue;
        }
        let domain = &text[at_idx + 1..end];
        // Reject npm/cargo version specs like `mcp-remote@0.1.38`
        if domain.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            continue;
        }
        if !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') {
            continue;
        }
        let tld = domain.rsplit('.').next().unwrap_or("");
        if tld.len() < 2 || !tld.bytes().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        let email = &text[start..end];
        out.push(SpanMatch {
            start,
            end,
            priority: 80,
            kind: PseudonymEntityKind::Email,
            canonical_key: email.to_ascii_lowercase(),
        });
    }
}

fn collect_phone_matches(text: &str, out: &mut Vec<SpanMatch>) {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        let starts_phone = (bytes[i] == b'+' && i + 4 < len && &bytes[i + 1..i + 3] == b"55")
            || (bytes[i] == b'('
                && i + 4 < len
                && bytes[i + 1].is_ascii_digit()
                && bytes[i + 2].is_ascii_digit()
                && bytes[i + 3] == b')');
        if starts_phone {
            let mut end = i + 1;
            let mut digits = String::new();
            let mut has_separator = false;
            while end < len {
                let c = bytes[end];
                if c.is_ascii_digit() {
                    digits.push(c as char);
                    end += 1;
                } else if matches!(c, b' ' | b'-' | b'(' | b')') {
                    if c == b'-' || c == b')' {
                        has_separator = true;
                    }
                    end += 1;
                } else {
                    break;
                }
            }
            while end > i && bytes[end - 1] == b' ' {
                end -= 1;
            }
            let valid_len = if bytes[i] == b'+' {
                (12..=13).contains(&digits.len())
            } else {
                (10..=11).contains(&digits.len())
            };
            if valid_len && has_separator {
                out.push(SpanMatch {
                    start: i,
                    end,
                    priority: 75,
                    kind: PseudonymEntityKind::Phone,
                    canonical_key: digits,
                });
                i = end;
                continue;
            }
        }
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
}

fn collect_monetary_matches(text: &str, out: &mut Vec<SpanMatch>) {
    for prefix in ["R$", "US$"] {
        let mut search_from = 0usize;
        while let Some(rel) = text[search_from..].find(prefix) {
            let start = search_from + rel;
            let mut end = start + prefix.len();
            let bytes = text.as_bytes();
            while end < bytes.len() && bytes[end] == b' ' {
                end += 1;
            }
            let num_start = end;
            let mut has_digit = false;
            while end < bytes.len()
                && (bytes[end].is_ascii_digit() || bytes[end] == b'.' || bytes[end] == b',')
            {
                if bytes[end].is_ascii_digit() {
                    has_digit = true;
                }
                end += 1;
            }
            if has_digit && end > num_start {
                while end > num_start && (bytes[end - 1] == b'.' || bytes[end - 1] == b',') {
                    end -= 1;
                }
                out.push(SpanMatch {
                    start,
                    end,
                    priority: 50,
                    kind: PseudonymEntityKind::MonetaryValue,
                    canonical_key: text[start..end].to_string(),
                });
            }
            search_from = start + prefix.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_disabled_returns_input_unchanged() {
        let r = PiiRedactor::new(false);
        let body = br#"{"api_key": "sk-abc123def456ghi789jkl"}"#;
        let out = r.redact(body);
        assert_eq!(out, body, "Disabled redactor must return unmodified body");
    }

    #[test]
    fn test_enabled_redacts_bearer_token() {
        let mut r = PiiRedactor::new(false);
        r.set_enabled(true);
        let body = br#"{"auth": "Bearer abc123def456ghi789jklmno"}"#;
        let out = r.redact(body);
        let out_str = std::str::from_utf8(&out).unwrap();

        assert!(out_str.contains("__SOULS_PII_"));
        assert!(!out_str.contains("abc123def456ghi789jklmno"));

        // Reverse check via 30-char token (__SOULS_PII_ [12] + hash [16] + __ [2])
        let token_start = out_str.find("__SOULS_PII_").unwrap();
        let token = &out_str[token_start..token_start + 30];
        let reversed = r.reverse(token);
        assert!(reversed.is_some());
        assert!(reversed.unwrap().contains("abc123def456ghi789jklmno"));

        // Full unredact_text roundtrip
        let rehydrated = r.unredact_text(out_str);
        assert!(rehydrated.contains("Bearer abc123def456ghi789jklmno"));
    }

    #[test]
    fn test_enabled_redacts_windows_path() {
        let r = PiiRedactor::new(true);
        let body = b"{\"path\": \"C:\\Users\\alice\\Documents\\secret.txt\"}";
        let out = r.redact(body);
        let out_str = std::str::from_utf8(&out).unwrap();

        assert!(out_str.contains("__SOULS_PII_"));
        assert!(!out_str.contains("secret.txt"));
    }

    #[test]
    fn test_token_idempotency() {
        let r = PiiRedactor::new(true);
        let body1 = br#"Bearer token123"#;
        let body2 = br#"Bearer token123"#;

        let out1 = r.redact(body1);
        let out2 = r.redact(body2);

        assert_eq!(out1, out2);
        assert_eq!(r.token_count(), 1);
    }

    #[test]
    fn test_cpf_cnpj_luhn_mathematical_validators() {
        assert!(is_valid_cpf("52998224725"));
        assert!(is_valid_cpf("529.982.247-25"));
        assert!(!is_valid_cpf("111.111.111-11"));
        assert!(!is_valid_cpf("529.982.247-26"));
        assert!(!is_valid_cpf("123"));

        assert!(is_valid_cnpj("11.222.333/0001-81"));
        assert!(is_valid_cnpj("11222333000181"));
        assert!(!is_valid_cnpj("00.000.000/0000-00"));
        assert!(!is_valid_cnpj("11.222.333/0001-82"));

        assert!(is_valid_luhn("4532015112830366"));
        assert!(is_valid_luhn("4532-0151-1283-0366"));
        assert!(!is_valid_luhn("4532-0151-1283-0367"));
    }

    #[test]
    fn test_reversible_pseudonymizer_coherent_tags_and_rehydrate() {
        let store = PseudonymSessionStore::new();
        let cfg = PseudonymizerConfig {
            owner_names: vec!["Alice Silva".to_string()],
            extra_people: vec!["Carlos Souza".to_string()],
            extra_institutions: vec!["Corretora Horizonte".to_string()],
            mask_monetary_values: false,
            session_ttl_secs: 1800,
        };
        let input = "Alice Silva (CPF 529.982.247-25, email alice@example.com) transferiu R$ 1.250,00 do Banco do Brasil agência 1234 / conta 56789-0 para Carlos Souza usando mcp-remote@0.1.38. Repetindo CPF 52998224725 e Alice Silva.";
        let res = store.pseudonymize(None, input, &cfg, false);

        assert!(!res.dry_run);
        assert!(res.sanitized_text.contains("[TITULAR]"));
        assert!(res.sanitized_text.contains("[CPF_1]"));
        assert!(!res.sanitized_text.contains("[CPF_2]"), "same CPF in two formats must share tag");
        assert!(res.sanitized_text.contains("[EMAIL_1]"));
        assert!(res.sanitized_text.contains("[BANCO_1]"));
        assert!(res.sanitized_text.contains("[CONTA_1]"));
        assert!(res.sanitized_text.contains("[PESSOA_1]"));
        assert!(res.sanitized_text.contains("R$ 1.250,00"), "monetary value preserved by default");
        assert!(res.sanitized_text.contains("mcp-remote@0.1.38"), "npm spec must not false-positive");
        assert!(!res.sanitized_text.contains("529.982.247-25"));
        assert!(!res.sanitized_text.contains("52998224725"));
        assert!(!res.sanitized_text.contains("alice@example.com"));

        // Rehydrate both bracketed and bracketless tag responses from cloud LLM
        let llm_reply = "Resumo para [TITULAR]: o [CPF_1] e BANCO_1 (CONTA_1) foram processados com PESSOA_1.";
        let restored = store.rehydrate(&res.session_id, llm_reply).expect("session active");
        assert!(restored.contains("Alice Silva"));
        assert!(restored.contains("529.982.247-25"));
        assert!(restored.contains("Banco do Brasil"));
        assert!(restored.contains("Carlos Souza"));
    }

    #[test]
    fn test_pseudonymizer_dry_run_monetary_opt_in_and_purge() {
        let store = PseudonymSessionStore::new();
        let cfg = PseudonymizerConfig {
            mask_monetary_values: true,
            ..Default::default()
        };
        let dry = store.pseudonymize(
            None,
            "Saldo R$ 2.500,00 com CNPJ 11.222.333/0001-81 e tel (11) 98765-4321.",
            &cfg,
            true,
        );
        assert!(dry.dry_run);
        assert!(dry.sanitized_text.contains("[VALOR_1]"));
        assert!(dry.sanitized_text.contains("[CNPJ_1]"));
        assert!(dry.sanitized_text.contains("[TELEFONE_1]"));
        assert_eq!(store.active_session_count(), 0);

        let real = store.pseudonymize(None, "CNPJ 11.222.333/0001-81", &cfg, false);
        assert_eq!(store.active_session_count(), 1);
        assert!(store.purge_session(&real.session_id));
        assert_eq!(store.active_session_count(), 0);
        assert!(store.rehydrate(&real.session_id, "[CNPJ_1]").is_none());
    }
}
