//! Deterministic, zero-VRAM incremental ingestion from Obsidian curated `wiki/`
//! notes into Hipocampo L3 (`ladybug_nodes`, `ladybug_edges`, `epistemic_memories` + FTS5).
//!
//! Governance invariants (`SCHEMA.md` / `wiki/SCHEMA.md` & `AGENTS.md`):
//! - Reads **only** `<vault>/wiki/{entities,concepts,syntheses,daily,summaries,queries,comparisons}/*.md` (1 level).
//! - **Never** reads or writes `raw/`, `staging/`, `_schema/`, `.obsidian/`, `wiki/audit/`, `wiki/archive/`, `.trash/`.
//! - Preserves `EpistemicPartition::Stable` immutability (wiki notes map to `EVOLVING`).
//! - Supports `< 1 ms` cooperative preemption via `AtomicBool` and SHA-256 idempotency.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;

use crate::error::MemoryError;
use crate::evolve::is_residue_ladybug_node;
use crate::ladybug::{OntologicalEdge, OntologicalNode};
use crate::snapshot::sha256_hex;
use crate::sqlite::{delete_epistemic_memory, get_epistemic_memory, upsert_epistemic_memory};
use crate::{EpistemicMemoryRecord, EpistemicPartition, SoulsMemoryStore};

const ALLOWED_WIKI_SUBDIRS: [&str; 7] = [
    "entities",
    "concepts",
    "syntheses",
    "daily",
    "summaries",
    "queries",
    "comparisons",
];
const INFRA_FILE_STEMS: [&str; 12] = [
    "entities",
    "concepts",
    "syntheses",
    "daily",
    "summaries",
    "queries",
    "comparisons",
    "index",
    "log",
    "state",
    "schema",
    "handoffs",
];

/// Controls incremental behavior and Catnap micro-batch bounds for `wiki/ -> L3` sync.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WikiSyncOptions {
    /// Re-ingests matching notes even when file SHA-256 matches `ladybug_nodes.metadata_json`.
    pub force_full: bool,
    /// Maximum number of new/updated notes to ingest in one pass (`0` treated as `25`).
    pub max_notes: usize,
}

impl Default for WikiSyncOptions {
    fn default() -> Self {
        Self {
            force_full: false,
            max_notes: 500,
        }
    }
}

/// Summary report returned after an Obsidian `wiki/ -> L3` synchronization run.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WikiSyncReport {
    pub vault_path: String,
    pub wiki_dir_found: bool,
    pub notes_scanned: usize,
    pub notes_ingested: usize,
    pub notes_unchanged: usize,
    pub notes_skipped: usize,
    #[serde(default)]
    pub notes_pruned: usize,
    pub edges_upserted: usize,
    pub memories_upserted: usize,
    pub preempted: bool,
    pub duration_ms: f64,
    pub cursor_note: Option<String>,
}

#[derive(Debug, Clone)]
struct ParsedWikiNote {
    subdir: String,
    stem: String,
    rel_posix: String,
    node_id: String,
    sha256: String,
    title: String,
    doc_type: String,
    tags: Vec<String>,
    temporal_status: Option<String>,
    privacy_tier: String,
    summary: String,
    raw_sources_count: usize,
    source_hint: Option<String>,
    curated_by: Option<String>,
    human_locked: bool,
    aliases: Vec<String>,
    sources: Vec<String>,
    data_only_provenance: bool,
    links: Vec<(String, String)>, // (target_key, relationship)
}

#[derive(Debug, Default)]
struct FrontmatterFields {
    doc_type: Option<String>,
    tags: Vec<String>,
    temporal_status: Option<String>,
    privacy: Option<String>,
    source_hint: Option<String>,
    curated_by: Option<String>,
    aliases: Vec<String>,
    sources: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveYamlList {
    None,
    Tags,
    Aliases,
    Sources,
}

fn parse_inline_yaml_list(val: &str, strip_hash: bool) -> Vec<String> {
    let inner = val.trim_start_matches('[').trim_end_matches(']');
    let mut out = Vec::new();
    for part in inner.split(',') {
        let mut item = part
            .trim()
            .trim_matches(|c| matches!(c, '"' | '\''))
            .trim();
        if strip_hash {
            item = item.trim_start_matches('#');
        }
        if !item.is_empty() {
            out.push(item.to_string());
        }
    }
    out
}

fn should_skip_filename(file_name: &str, subdir: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    if !lower.ends_with(".md")
        || lower.starts_with('.')
        || lower.contains(".pre_")
        || lower.contains(".bak")
    {
        return true;
    }
    let stem = lower.trim_end_matches(".md");
    stem == subdir.to_ascii_lowercase() || INFRA_FILE_STEMS.contains(&stem)
}

fn parse_frontmatter_and_body(text: &str) -> (FrontmatterFields, &str) {
    let mut fields = FrontmatterFields::default();
    if !text.starts_with("---\n") {
        return (fields, text);
    }
    let rest = &text[4..];
    let Some(end_idx) = rest.find("\n---") else {
        return (fields, text);
    };
    let yaml_block = &rest[..end_idx];
    let after = &rest[end_idx + 4..];
    let body = after.strip_prefix('\n').unwrap_or(after);

    let mut active_list = ActiveYamlList::None;
    for raw_line in yaml_block.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if active_list != ActiveYamlList::None
            && (raw_line.starts_with(' ') || raw_line.starts_with('\t') || trimmed.starts_with('-'))
        {
            if let Some(item) = trimmed.strip_prefix('-') {
                let mut clean = item.trim().trim_matches(|c| matches!(c, '"' | '\'')).trim();
                if active_list == ActiveYamlList::Tags {
                    clean = clean.trim_start_matches('#');
                }
                if !clean.is_empty() {
                    match active_list {
                        ActiveYamlList::Tags => fields.tags.push(clean.to_string()),
                        ActiveYamlList::Aliases => fields.aliases.push(clean.to_string()),
                        ActiveYamlList::Sources => fields.sources.push(clean.to_string()),
                        ActiveYamlList::None => {}
                    }
                }
            }
            continue;
        }
        active_list = ActiveYamlList::None;

        let Some((k, v)) = trimmed.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim().trim_matches(|c| matches!(c, '"' | '\'')).trim();
        match key.as_str() {
            "type" => {
                if !val.is_empty() {
                    fields.doc_type = Some(val.to_string());
                }
            }
            "temporal_status" => {
                if !val.is_empty() {
                    fields.temporal_status = Some(val.to_string());
                }
            }
            "status" => {
                if !val.is_empty() && fields.temporal_status.is_none() {
                    fields.temporal_status = Some(val.to_string());
                }
            }
            "curated_by" => {
                if !val.is_empty() {
                    fields.curated_by = Some(val.to_string());
                }
            }
            "privacy" | "privacy_tier" => {
                if !val.is_empty() {
                    fields.privacy = Some(val.to_string());
                }
            }
            "source_hint" | "source" | "provenance" => {
                if !val.is_empty() {
                    fields.source_hint = Some(val.to_string());
                }
            }
            "tags" => {
                if val.is_empty() {
                    active_list = ActiveYamlList::Tags;
                } else {
                    fields.tags.extend(parse_inline_yaml_list(val, true));
                }
            }
            "aliases" => {
                if val.is_empty() {
                    active_list = ActiveYamlList::Aliases;
                } else {
                    fields.aliases.extend(parse_inline_yaml_list(val, false));
                }
            }
            "sources" => {
                if val.is_empty() {
                    active_list = ActiveYamlList::Sources;
                } else {
                    fields.sources.extend(parse_inline_yaml_list(val, false));
                }
            }
            _ => {}
        }
    }

    (fields, body)
}

fn infer_title(body: &str, stem: &str) -> String {
    for line in body.lines() {
        let t = line.trim();
        if let Some(h) = t.strip_prefix("# ") {
            let clean = h.trim();
            if !clean.is_empty() {
                return clean.chars().take(120).collect();
            }
        }
    }
    stem.replace(['_', '-'], " ")
}

fn build_compact_summary(body: &str) -> String {
    let mut parts = Vec::new();
    let mut total_chars = 0usize;
    for line in body.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("---") {
            continue;
        }
        let cleaned = t.trim_start_matches('#').trim();
        if cleaned.is_empty() {
            continue;
        }
        parts.push(cleaned);
        total_chars += cleaned.chars().count() + 1;
        if total_chars >= 480 {
            break;
        }
    }
    let joined = parts.join(" ");
    let mut out: String = joined.chars().take(480).collect();
    if joined.chars().count() > 480 {
        out.push_str("...");
    }
    out
}

fn normalize_wiki_target_key(raw_target: &str) -> String {
    let no_alias = raw_target.split('|').next().unwrap_or(raw_target);
    let no_anchor = no_alias.split('#').next().unwrap_or(no_alias);
    let clean = no_anchor
        .trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .trim_end_matches(".md")
        .to_ascii_lowercase();
    let without_wiki_prefix = clean.strip_prefix("wiki/").unwrap_or(&clean);
    if let Some((_, stem)) = without_wiki_prefix.rsplit_once('/') {
        stem.to_string()
    } else {
        without_wiki_prefix.to_string()
    }
}

fn infer_edge_relationship(line_lower: &str) -> &'static str {
    if line_lower.contains("depends_on")
        || line_lower.contains("depende")
        || line_lower.contains("requer")
        || line_lower.contains("prerequisite")
    {
        "depends_on"
    } else if line_lower.contains("implements") || line_lower.contains("implementa") {
        "implements"
    } else if line_lower.contains("conflicts_with")
        || line_lower.contains("conflita")
        || line_lower.contains("substitui")
        || line_lower.contains("supersede")
    {
        "conflicts_with"
    } else {
        "relates_to"
    }
}

fn extract_wikilinks(body: &str) -> (usize, Vec<(String, String)>) {
    let mut raw_count = 0usize;
    let mut links = Vec::new();
    let mut seen = HashSet::new();

    for line in body.lines() {
        let mut offset = 0usize;
        while let Some(rel_start) = line[offset..].find("[[") {
            let abs_start = offset + rel_start;
            let after_open = &line[abs_start + 2..];
            let Some(rel_end) = after_open.find("]]") else {
                break;
            };
            let inside = after_open[..rel_end].trim();
            // Inspect local context preceding this specific [[wikilink]] on the line.
            let ctx_start = line[..abs_start]
                .char_indices()
                .rev()
                .nth(48)
                .map(|(idx, _)| idx)
                .unwrap_or(0);
            let local_ctx = line[ctx_start..abs_start].to_ascii_lowercase();
            let rel = infer_edge_relationship(&local_ctx);
            offset = abs_start + 2 + rel_end + 2;

            if inside.is_empty() {
                continue;
            }
            let target_part = inside.split('|').next().unwrap_or(inside).trim();
            let norm_path = target_part.replace('\\', "/").to_ascii_lowercase();
            if norm_path.starts_with("raw/") || norm_path.starts_with("staging/") {
                raw_count += 1;
                continue;
            }
            let key = normalize_wiki_target_key(target_part);
            if !key.is_empty() && seen.insert((key.clone(), rel)) {
                links.push((key, rel.to_string()));
            }
        }
    }

    (raw_count, links)
}

fn default_node_type_for_subdir(subdir: &str, frontmatter_type: Option<&str>) -> String {
    if let Some(ft) = frontmatter_type {
        let trimmed = ft.trim();
        if !trimmed.is_empty() {
            return format!("wiki_{}", trimmed.to_ascii_lowercase());
        }
    }
    let singular = match subdir {
        "entities" => "entity",
        "concepts" => "concept",
        "syntheses" => "synthesis",
        "daily" => "daily",
        "summaries" => "summary",
        "queries" => "query",
        "comparisons" => "comparison",
        other => other,
    };
    format!("wiki_{singular}")
}

fn classify_privacy_tier(stem: &str, frontmatter_privacy: Option<&str>) -> String {
    if let Some(p) = frontmatter_privacy {
        let up = p.trim().to_ascii_uppercase();
        if up.contains("LOCAL")
            || up.contains("STRICT")
            || up.contains("SENSITIV")
            || up.contains("CONFIDENTIAL")
            || up.contains("PRIVATE")
        {
            return "LOCAL_ONLY".to_string();
        }
    }
    let stem_lower = stem.to_ascii_lowercase();
    if stem_lower.contains("financas")
        || stem_lower.contains("finance")
        || stem_lower.contains("saude")
        || stem_lower.contains("health")
        || stem_lower.contains("medical")
        || stem_lower.contains("medico")
        || stem_lower.contains("imposto")
        || stem_lower.contains("tax")
        || stem_lower.contains("pessoal_sensivel")
        || stem_lower.contains("private")
    {
        "LOCAL_ONLY".to_string()
    } else {
        "STANDARD".to_string()
    }
}

fn parse_wiki_note(subdir: &str, path: &Path, raw_bytes: &[u8]) -> ParsedWikiNote {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("note")
        .to_string();
    let rel_posix = format!("wiki/{subdir}/{stem}.md");
    let node_id = format!("wiki:{subdir}:{stem}");
    let normalized = String::from_utf8_lossy(raw_bytes).replace("\r\n", "\n");
    let sha256 = sha256_hex(&normalized);
    let (fm, body) = parse_frontmatter_and_body(&normalized);

    let title = infer_title(body, &stem);
    let doc_type = default_node_type_for_subdir(subdir, fm.doc_type.as_deref());
    let summary = build_compact_summary(body);
    let (raw_sources_count, links) = extract_wikilinks(body);
    let privacy_tier = classify_privacy_tier(&stem, fm.privacy.as_deref());
    let human_locked = fm
        .curated_by
        .as_deref()
        .is_some_and(|c| c.eq_ignore_ascii_case("human"))
        || body.contains("<!-- human-lock -->");
    let has_raw_frontmatter_source = fm.sources.iter().any(|s| {
        let norm = s.replace('\\', "/").to_ascii_lowercase();
        norm.starts_with("raw/")
            || norm.contains("/raw/")
            || norm.starts_with("staging/")
            || norm.contains("/staging/")
    });
    let data_only_provenance = raw_sources_count > 0
        || has_raw_frontmatter_source
        || fm.source_hint.as_deref().is_some_and(|hint| {
            let norm = hint.replace('\\', "/").to_ascii_lowercase();
            norm.starts_with("raw/")
                || norm.contains("/raw/")
                || norm.starts_with("staging/")
                || norm.contains("/staging/")
        });

    ParsedWikiNote {
        subdir: subdir.to_string(),
        stem,
        rel_posix,
        node_id,
        sha256,
        title,
        doc_type,
        tags: fm.tags,
        temporal_status: fm.temporal_status,
        privacy_tier,
        summary,
        raw_sources_count,
        source_hint: fm.source_hint,
        curated_by: fm.curated_by,
        human_locked,
        aliases: fm.aliases,
        sources: fm.sources,
        data_only_provenance,
        links,
    }
}

/// Deterministically ingests curated Markdown notes under `<vault_root>/wiki/{entities,concepts,summaries,queries}`
/// into Hipocampo L3 (`ladybug_nodes`, `ladybug_edges`, and `epistemic_memories` + FTS5).
pub async fn sync_obsidian_wiki_to_l3(
    store: &SoulsMemoryStore,
    vault_root: &Path,
    options: WikiSyncOptions,
    preempt_flag: Option<&AtomicBool>,
) -> Result<WikiSyncReport, MemoryError> {
    let started = Instant::now();
    let mut report = WikiSyncReport {
        vault_path: vault_root.display().to_string(),
        ..Default::default()
    };

    let wiki_dir = vault_root.join("wiki");
    if !wiki_dir.is_dir() {
        report.duration_ms = started.elapsed().as_secs_f64() * 1000.0;
        return Ok(report);
    }
    report.wiki_dir_found = true;

    let max_notes = if options.max_notes == 0 {
        25
    } else {
        options.max_notes
    };

    // 1. Collect immediate .md candidates inside the 4 curated subdirectories (strictly non-recursive).
    let mut candidates: Vec<(String, std::path::PathBuf)> = Vec::new();
    for subdir in ALLOWED_WIKI_SUBDIRS {
        let dir = wiki_dir.join(subdir);
        if !dir.is_dir() {
            continue;
        }
        let canon_dir = std::fs::canonicalize(&dir).ok();
        let mut paths_in_subdir = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    // Symlink / escape guard: ensure canonical target stays strictly inside wiki/<subdir>.
                    if let (Some(ref c_dir), Ok(c_file)) = (&canon_dir, std::fs::canonicalize(&p)) {
                        if !c_file.starts_with(c_dir) {
                            report.notes_skipped += 1;
                            continue;
                        }
                    }
                    let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    if !should_skip_filename(fname, subdir) {
                        paths_in_subdir.push(p);
                    } else if fname.to_ascii_lowercase().ends_with(".md") {
                        report.notes_skipped += 1;
                    }
                }
            }
        }
        paths_in_subdir.sort();
        for p in paths_in_subdir {
            candidates.push((subdir.to_string(), p));
        }
    }

    let pool = store.pool();

    // 2. Load existing wiki:* nodes to enable SHA-256 incremental skips and cross-batch edge resolution.
    let existing_rows = sqlx::query(
        "SELECT id, canonical_name, metadata_json FROM ladybug_nodes WHERE id LIKE 'wiki:%'",
    )
    .fetch_all(&*pool)
    .await?;

    let mut existing_hashes: HashMap<String, String> = HashMap::with_capacity(existing_rows.len());
    let mut existing_wiki_ids: Vec<String> = Vec::with_capacity(existing_rows.len());
    let mut stem_to_node_id: BTreeMap<String, String> = BTreeMap::new();
    let mut active_graph_ids: HashSet<String> = HashSet::with_capacity(existing_rows.len());

    for row in existing_rows {
        let id: String = row.get(0);
        let canonical_name: String = row.get(1);
        let meta_str: String = row.get(2);
        existing_wiki_ids.push(id.clone());
        active_graph_ids.insert(id.clone());
        stem_to_node_id.insert(canonical_name.to_ascii_lowercase(), id.clone());
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&meta_str) {
            if let Some(sha) = val.get("sha256").and_then(|v| v.as_str()) {
                existing_hashes.insert(id, sha.to_string());
            }
        }
    }

    // Ensure all already-present file stems are indexed for wikilink resolution.
    for (subdir, path) in &candidates {
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            let key = stem.to_ascii_lowercase();
            let node_id = format!("wiki:{subdir}:{stem}");
            stem_to_node_id.entry(key).or_insert(node_id);
        }
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let mut parsed_for_edges: Vec<ParsedWikiNote> = Vec::new();
    let mut current_vault_node_ids: HashSet<String> = HashSet::new();
    let mut truncated_by_max_notes = false;

    // 3. Pass 1: Incremental node + epistemic_memories ingestion with < 1 ms preemption check.
    for (subdir, path) in candidates {
        if preempt_flag.is_some_and(|flag| flag.load(Ordering::Acquire)) {
            report.preempted = true;
            break;
        }
        report.notes_scanned += 1;

        let Ok(raw_bytes) = std::fs::read(&path) else {
            report.notes_skipped += 1;
            continue;
        };
        let parsed = parse_wiki_note(&subdir, &path, &raw_bytes);
        if is_residue_ladybug_node(&parsed.doc_type, &parsed.stem) {
            report.notes_skipped += 1;
            continue;
        }
        current_vault_node_ids.insert(parsed.node_id.clone());

        if !options.force_full
            && existing_hashes
                .get(&parsed.node_id)
                .is_some_and(|prev| prev == &parsed.sha256)
        {
            report.notes_unchanged += 1;
            stem_to_node_id.insert(parsed.stem.to_ascii_lowercase(), parsed.node_id.clone());
            active_graph_ids.insert(parsed.node_id.clone());
            parsed_for_edges.push(parsed);
            continue;
        }

        if report.notes_ingested >= max_notes {
            truncated_by_max_notes = true;
            continue;
        }

        let metadata_json = json!({
            "source": "obsidian_wiki",
            "rel_path": parsed.rel_posix,
            "sha256": parsed.sha256,
            "title": parsed.title,
            "doc_type": parsed.doc_type,
            "tags": parsed.tags,
            "temporal_status": parsed.temporal_status,
            "privacy_tier": parsed.privacy_tier,
            "raw_sources_count": parsed.raw_sources_count,
            "source_hint": parsed.source_hint,
            "curated_by": parsed.curated_by,
            "human_locked": parsed.human_locked,
            "aliases": parsed.aliases,
            "sources": parsed.sources,
            "data_only_provenance": parsed.data_only_provenance,
            "wiki_links_count": parsed.links.len(),
        })
        .to_string();

        store
            .ladybug()
            .insert_node(
                &pool,
                OntologicalNode {
                    id: parsed.node_id.clone(),
                    node_type: parsed.doc_type.clone(),
                    canonical_name: parsed.stem.clone(),
                    metadata_json,
                    banned_patterns: Vec::new(),
                },
                now,
            )
            .await?;

        let mem_id = format!("wiki_mem:{}:{}", parsed.subdir, parsed.stem);
        let existing_mem = get_epistemic_memory(&pool, &mem_id).await?;
        let is_stable = existing_mem
            .as_ref()
            .is_some_and(|m| m.partition == EpistemicPartition::Stable);

        if !is_stable {
            let tags_label = if parsed.tags.is_empty() {
                "sem-tags".to_string()
            } else {
                parsed.tags.join(", ")
            };
            let content = if parsed.summary.is_empty() {
                format!("[{}] ({}) | tags: {}", parsed.title, parsed.rel_posix, tags_label)
            } else {
                format!(
                    "[{}] ({}) | tags: {} | {}",
                    parsed.title, parsed.rel_posix, tags_label, parsed.summary
                )
            };
            let salience = match parsed.subdir.as_str() {
                "entities" | "concepts" => 0.72,
                _ => 0.62,
            };
            let sha_prefix: String = parsed.sha256.chars().take(16).collect();
            let rec = EpistemicMemoryRecord {
                id: mem_id,
                session_id: "obsidian_wiki_sync".to_string(),
                category: format!("wiki_{}", parsed.subdir),
                content,
                partition: EpistemicPartition::Evolving,
                salience,
                access_count: existing_mem.as_ref().map(|m| m.access_count).unwrap_or(0),
                source_ref: Some(format!("{}#sha256:{}", parsed.rel_posix, sha_prefix)),
                created_at: existing_mem.as_ref().map(|m| m.created_at).unwrap_or(now),
                last_accessed_at: existing_mem
                    .as_ref()
                    .map(|m| m.last_accessed_at)
                    .unwrap_or(now),
                updated_at: now,
            };
            upsert_epistemic_memory(&pool, &rec).await?;
            report.memories_upserted += 1;
        }

        report.notes_ingested += 1;
        report.cursor_note = Some(parsed.rel_posix.clone());
        stem_to_node_id.insert(parsed.stem.to_ascii_lowercase(), parsed.node_id.clone());
        active_graph_ids.insert(parsed.node_id.clone());
        parsed_for_edges.push(parsed);
    }

    // 4. Pass 2: Deterministic typed wikilink edges between nodes present in LadybugDB.
    if !report.preempted {
        for note in &parsed_for_edges {
            if preempt_flag.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                report.preempted = true;
                break;
            }
            if note.links.is_empty() || !active_graph_ids.contains(&note.node_id) {
                continue;
            }
            let existing_neighbors = store.ladybug().get_neighbors(&note.node_id).await;
            for (target_key, relationship) in &note.links {
                let Some(dst_id) = stem_to_node_id.get(target_key) else {
                    continue;
                };
                if dst_id == &note.node_id || !active_graph_ids.contains(dst_id) {
                    continue;
                }
                let already_present = existing_neighbors
                    .iter()
                    .any(|e| &e.target_id == dst_id && &e.relationship == relationship);
                if already_present {
                    continue;
                }
                if store
                    .ladybug()
                    .insert_edge(
                        &pool,
                        OntologicalEdge {
                            source_id: note.node_id.clone(),
                            target_id: dst_id.clone(),
                            relationship: relationship.clone(),
                            weight: 0.9,
                        },
                        now,
                    )
                    .await
                    .is_ok()
                {
                    report.edges_upserted += 1;
                }
            }
        }
    }

    // 5. Pass 3: Safe pruning of EVOLVING wiki notes deleted/moved out of curated wiki/ on full pass.
    if !report.preempted && !truncated_by_max_notes {
        for stale_node_id in existing_wiki_ids {
            if preempt_flag.is_some_and(|flag| flag.load(Ordering::Acquire)) {
                report.preempted = true;
                break;
            }
            if current_vault_node_ids.contains(&stale_node_id) {
                continue;
            }
            let mem_id = stale_node_id.replacen("wiki:", "wiki_mem:", 1);
            let existing_mem = get_epistemic_memory(&pool, &mem_id).await?;
            if existing_mem
                .as_ref()
                .is_some_and(|m| m.partition == EpistemicPartition::Stable)
            {
                // Preserve EpistemicPartition::Stable immutability even if file left wiki/.
                continue;
            }
            if existing_mem.is_some() {
                delete_epistemic_memory(&pool, &mem_id).await?;
            }
            store.ladybug().delete_node(&pool, &stale_node_id).await?;
            report.notes_pruned += 1;
        }
    }

    report.duration_ms = started.elapsed().as_secs_f64() * 1000.0;
    Ok(report)
}
