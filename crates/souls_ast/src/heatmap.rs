//! Commit Heatmap via gitoxide (gix).
//!
//! Stateless and zero database I/O. Computes Frecency using Langevin Exponential Decay:
//! F(a) = \sum Changes * e^{-\lambda \Delta t}

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::AstError;

/// Maximum number of active Gitoxide repositories retained in RAM simultaneously.
pub const MAX_CACHED_REPOSITORIES: usize = 8;

static REPO_CACHE: OnceLock<RwLock<HashMap<PathBuf, (Instant, gix::ThreadSafeRepository)>>> =
    OnceLock::new();

/// Returns the current number of cached repositories in the bounded cache.
pub fn cached_repo_count() -> usize {
    REPO_CACHE
        .get()
        .and_then(|c| c.read().ok())
        .map(|m| m.len())
        .unwrap_or(0)
}

/// Retains or retrieves a cached `gix::ThreadSafeRepository` for the given repository path,
/// strictly bounded at a maximum of 8 entries with LRU (least recently accessed Instant) eviction.
pub fn get_or_retain_repo(repo_path: &Path) -> Result<gix::Repository, AstError> {
    let canonical = repo_path.canonicalize().unwrap_or_else(|_| repo_path.to_path_buf());
    let cache = REPO_CACHE.get_or_init(|| RwLock::new(HashMap::new()));

    let mut writer = cache
        .write()
        .map_err(|e| AstError::GitError(format!("repo cache write lock poisoned: {e}")))?;

    if let Some((instant, sync_repo)) = writer.get_mut(&canonical) {
        *instant = Instant::now();
        return Ok(sync_repo.to_thread_local());
    }

    // Enforce hard bound of 8 repositories: evict least recently used entry if at capacity
    if writer.len() >= MAX_CACHED_REPOSITORIES {
        if let Some(lru_key) = writer
            .iter()
            .min_by_key(|(_, (instant, _))| *instant)
            .map(|(k, _)| k.clone())
        {
            writer.remove(&lru_key);
        }
    }

    let repo = match gix::open(&canonical) {
        Ok(r) => r,
        Err(_) => gix::open(repo_path).map_err(|e| AstError::GitError(format!("open repo failed: {e}")))?,
    };
    let sync_repo = repo.into_sync();
    let thread_local = sync_repo.to_thread_local();
    writer.insert(canonical, (Instant::now(), sync_repo));
    Ok(thread_local)
}

/// Canonical decay constant if half_life is not provided (~1h55min half-life).
pub const DEFAULT_LAMBDA: f64 = 0.0001;

/// Maximum frecency score cap to prevent overflow in massive repositories.
pub const MAX_SCORE: f64 = 1000.0;

/// Individual file thermal entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileHeatEntry {
    /// Normalized relative path of the file.
    pub file_path: String,
    /// Computed frecency thermal score.
    pub frecency_score: f64,
    /// Total number of commits/changes modifying this file within the window.
    pub commit_count: u32,
    /// Unix timestamp (epoch seconds) of the most recent modification.
    pub last_commit_epoch: i64,
}

/// Computes lambda from half-life in days: \lambda = ln(2) / (half_life_days * 86400)
#[inline]
pub fn lambda_from_half_life_days(half_life_days: f64) -> f64 {
    if half_life_days <= 0.0 {
        DEFAULT_LAMBDA
    } else {
        std::f64::consts::LN_2 / (half_life_days * 86400.0)
    }
}

/// Calculates Langevin exponential decay score for a sequence of change epochs:
/// F = \sum e^{-\lambda \Delta t}
#[inline]
pub fn compute_langevin_frecency(changes: &[(u32, i64)], now: i64, lambda: f64) -> f64 {
    let mut sum: f64 = 0.0;
    for &(count, epoch) in changes {
        let dt = (now - epoch).max(0) as f64;
        sum += (count as f64) * (-lambda * dt).exp();
    }
    sum.min(MAX_SCORE)
}

/// Inspects local Git repository using `gix` and calculates Frecency heatmap.
/// Reuses retained `gix::ThreadSafeRepository` across invocations to avoid repeated open overhead.
pub fn calculate_repo_frecency(
    repo_path: &Path,
    time_window_days: u32,
    half_life_days: f64,
) -> Result<Vec<FileHeatEntry>, AstError> {
    let repo = get_or_retain_repo(repo_path)?;
    calculate_repo_frecency_from_repo(&repo, time_window_days, half_life_days)
}

/// Calculates Frecency heatmap directly from an open or retained `gix::Repository`.
pub fn calculate_repo_frecency_from_repo(
    repo: &gix::Repository,
    time_window_days: u32,
    half_life_days: f64,
) -> Result<Vec<FileHeatEntry>, AstError> {

    let head_commit = match repo.head_commit() {
        Ok(commit) => commit,
        Err(_) => return Ok(Vec::new()),
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;

    let lambda = lambda_from_half_life_days(half_life_days);
    let window_secs = if time_window_days > 0 {
        Some((time_window_days as i64) * 86400)
    } else {
        None
    };

    let mut file_changes: HashMap<String, Vec<(u32, i64)>> = HashMap::new();

    let revwalk = repo
        .rev_walk([head_commit.id()])
        .all()
        .map_err(|e| AstError::GitError(format!("rev_walk failed: {e}")))?;

    const MAX_COMMITS_SCANNED: usize = 2_000;
    for commit_info in revwalk.take(MAX_COMMITS_SCANNED) {
        let commit_info = commit_info.map_err(|e| AstError::GitError(format!("rev_walk item error: {e}")))?;
        let commit_obj = commit_info
            .object()
            .map_err(|e| AstError::GitError(format!("read commit object failed: {e}")))?;
        let time = commit_obj
            .time()
            .map_err(|e| AstError::GitError(format!("read commit time failed: {e}")))?;
        let commit_epoch = time.seconds;

        if let Some(max_age) = window_secs {
            if now - commit_epoch > max_age {
                continue;
            }
        }

        let current_tree = commit_obj
            .tree()
            .map_err(|e| AstError::GitError(format!("read tree failed: {e}")))?;

        let parent_tree = if let Some(parent_id) = commit_obj.parent_ids().next() {
            if let Ok(parent_obj) = repo.find_object(parent_id) {
                if let Ok(parent_commit) = parent_obj.try_into_commit() {
                    parent_commit.tree().ok()
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };

        let mut changed_files = Vec::new();
        if let Some(ref parent) = parent_tree {
            if let Ok(mut changes) = current_tree.changes() {
                changes.options(|o| {
                    o.track_path().track_rewrites(None);
                });
                let mut changes_collector = |change: gix::object::tree::diff::Change| {
                    let path = change.location().to_string();
                    changed_files.push(path);
                    Ok::<_, gix::Error>(gix::object::tree::diff::Action::Continue(()))
                };
                let _ = changes.for_each_to_obtain_tree(parent, &mut changes_collector);
            }
        } else {
            // Initial commit: all blobs in tree
            for entry in current_tree.iter().flatten() {
                if entry.mode().is_blob() {
                    let path = entry.filename().to_string();
                    changed_files.push(path);
                }
            }
        }

        for path in changed_files {
            let normalized = path.replace('\\', "/");
            file_changes
                .entry(normalized)
                .or_default()
                .push((1, commit_epoch));
        }
    }

    let mut results: Vec<FileHeatEntry> = file_changes
        .into_iter()
        .map(|(path, changes)| {
            let score = compute_langevin_frecency(&changes, now, lambda);
            let count = changes.len() as u32;
            let last_epoch = changes.iter().map(|(_, t)| *t).max().unwrap_or(now);
            FileHeatEntry {
                file_path: path,
                frecency_score: score,
                commit_count: count,
                last_commit_epoch: last_epoch,
            }
        })
        .collect();

    results.sort_by(|a, b| {
        b.frecency_score
            .partial_cmp(&a.frecency_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.file_path.cmp(&b.file_path))
    });

    Ok(results)
}

/// Individual entry in the blast radius dependency graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlastRadiusEntry {
    pub file_path: String,
    pub distance: usize,
    pub reason: String,
}

/// Blast radius analysis result for a given set of target files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlastRadiusResult {
    pub root_files: Vec<String>,
    pub affected_files: Vec<BlastRadiusEntry>,
    pub total_impacted: usize,
}

fn normalize_rel_key(rel: &str) -> String {
    let cleaned = rel.replace('\\', "/");
    let trimmed = cleaned.trim_start_matches("./");
    #[cfg(windows)]
    {
        trimmed.to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        trimmed.to_string()
    }
}

/// Analyzes reverse blast radius impact of changes in target_files across repo_path via multi-hop BFS.
pub fn calculate_blast_radius(
    repo_path: &Path,
    target_files: &[&str],
    max_depth: usize,
) -> Result<BlastRadiusResult, AstError> {
    let mut affected = Vec::new();
    let mut visited = std::collections::HashSet::new();
    let mut queue = std::collections::VecDeque::new();

    let roots: Vec<String> = target_files.iter().map(|s| s.to_string()).collect();
    for r in &roots {
        let key = normalize_rel_key(r);
        if visited.insert(key.clone()) {
            queue.push_back((r.replace('\\', "/"), 0usize));
        }
    }

    let depth_limit = if max_depth == 0 { 3 } else { max_depth.min(10) };

    if repo_path.exists() && !queue.is_empty() {
        let candidates: Vec<(String, String, String)> = walkdir_heuristic(repo_path)
            .into_iter()
            .filter_map(|candidate| {
                let rel = candidate
                    .strip_prefix(repo_path)
                    .unwrap_or(&candidate)
                    .to_string_lossy()
                    .replace('\\', "/");
                let key = normalize_rel_key(&rel);
                let content = std::fs::read_to_string(&candidate).ok()?;
                Some((rel, key, content))
            })
            .collect();

        while let Some((current_file, dist)) = queue.pop_front() {
            if dist >= depth_limit || affected.len() >= 50 {
                continue;
            }
            let stem = Path::new(&current_file)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if stem.is_empty() {
                continue;
            }

            let pat_mod = format!("mod {stem};");
            let pat_use_mod = format!("use {stem}::");
            let pat_use_crate = format!("use crate::{stem}");
            let pat_py = format!("from {stem} import");
            let pat_js = format!("require('{stem}')");

            for (rel, key, content) in &candidates {
                if visited.contains(key) {
                    continue;
                }
                if content.contains(&pat_mod)
                    || content.contains(&pat_use_mod)
                    || content.contains(&pat_use_crate)
                    || content.contains(&pat_py)
                    || content.contains(&pat_js)
                {
                    visited.insert(key.clone());
                    let next_dist = dist + 1;
                    affected.push(BlastRadiusEntry {
                        file_path: rel.clone(),
                        distance: next_dist,
                        reason: format!("imports module '{stem}'"),
                    });
                    queue.push_back((rel.clone(), next_dist));
                    if affected.len() >= 50 {
                        break;
                    }
                }
            }
        }
    }

    let total = affected.len();
    Ok(BlastRadiusResult {
        root_files: roots,
        affected_files: affected,
        total_impacted: total,
    })
}

fn walkdir_heuristic(root: &Path) -> Vec<PathBuf> {
    const MAX_WALK_DEPTH: usize = 32;
    const MAX_WALK_FILES: usize = 10_000;

    let mut files = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];

    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_WALK_DEPTH || files.len() >= MAX_WALK_FILES {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.starts_with('.') && name != "target" && name != "node_modules" {
                    stack.push((path, depth + 1));
                }
            } else if meta.is_file() {
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(ext.as_str(), "rs" | "py" | "ts" | "js" | "go") {
                    files.push(path);
                    if files.len() >= MAX_WALK_FILES {
                        break;
                    }
                }
            }
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lambda_derivation_from_half_life() {
        let half_life_days = 7.0;
        let lambda = lambda_from_half_life_days(half_life_days);
        assert!(lambda > 0.0);
        // Half life check: at dt = 7 days (7 * 86400s), score should be 0.5
        let dt = 7.0 * 86400.0;
        let decayed = (-lambda * dt).exp();
        assert!((decayed - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_compute_langevin_frecency_decay() {
        let now = 1_000_000i64;
        let lambda = 0.0001;

        // Recent modification (dt = 0)
        let recent = vec![(1, now)];
        let score_recent = compute_langevin_frecency(&recent, now, lambda);
        assert!((score_recent - 1.0).abs() < 1e-6);

        // Old modification (dt = 6931 seconds -> approx half life)
        let old = vec![(1, now - 6931)];
        let score_old = compute_langevin_frecency(&old, now, lambda);
        assert!((score_old - 0.5).abs() < 0.01);

        // Multiple changes accumulation
        let multiple = vec![(1, now), (1, now - 100), (2, now - 200)];
        let score_multiple = compute_langevin_frecency(&multiple, now, lambda);
        assert!(score_multiple > 3.0);
    }

    #[test]
    fn test_synthetic_gix_repo_frecency_calculation() {
        let temp_dir = tempfile::tempdir().expect("create temp dir");
        let repo = gix::init(temp_dir.path()).expect("init git repo");

        // Write blob for file A
        let blob_a = repo.write_blob(b"fn compute_a() {}").expect("write blob a");
        let blob_b = repo.write_blob(b"fn compute_b() {}").expect("write blob b");

        let mut tree1 = gix::objs::Tree::empty();
        tree1.entries.push(gix::objs::tree::Entry {
            mode: gix::objs::tree::EntryKind::Blob.into(),
            filename: "file_a.rs".into(),
            oid: blob_a.detach(),
        });
        tree1.entries.push(gix::objs::tree::Entry {
            mode: gix::objs::tree::EntryKind::Blob.into(),
            filename: "file_b.rs".into(),
            oid: blob_b.detach(),
        });
        let tree1_id = repo.write_object(&tree1).expect("write tree1");

        let now_str = format!(
            "{} +0000",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        );
        let sig = gix::actor::SignatureRef {
            name: "Souls BareMetal".into(),
            email: "engineer@souls.engine".into(),
            time: &now_str,
        };

        let no_parents: [gix::ObjectId; 0] = [];
        let commit1 = repo
            .commit_as(sig, sig, "HEAD", "Commit 1: add file_a and file_b", tree1_id, no_parents)
            .expect("create commit 1");

        // Commit 2: modify file_a
        let blob_a2 = repo.write_blob(b"fn compute_a_v2() {}").expect("write blob a2");
        let mut tree2 = gix::objs::Tree::empty();
        tree2.entries.push(gix::objs::tree::Entry {
            mode: gix::objs::tree::EntryKind::Blob.into(),
            filename: "file_a.rs".into(),
            oid: blob_a2.detach(),
        });
        tree2.entries.push(gix::objs::tree::Entry {
            mode: gix::objs::tree::EntryKind::Blob.into(),
            filename: "file_b.rs".into(),
            oid: blob_b.detach(),
        });
        let tree2_id = repo.write_object(&tree2).expect("write tree2");

        let _commit2 = repo
            .commit_as(sig, sig, "HEAD", "Commit 2: modify file_a", tree2_id, [commit1.detach()])
            .expect("create commit 2");

        let heatmap = calculate_repo_frecency(temp_dir.path(), 30, 7.0)
            .expect("calculate_repo_frecency should succeed");

        assert!(!heatmap.is_empty(), "heatmap must contain entries");
        assert_eq!(heatmap.len(), 2, "expected 2 tracked files");

        // file_a.rs was changed in both commits, file_b.rs only in the first
        let entry_a = heatmap.iter().find(|e| e.file_path == "file_a.rs").expect("file_a in heatmap");
        let entry_b = heatmap.iter().find(|e| e.file_path == "file_b.rs").expect("file_b in heatmap");

        assert_eq!(entry_a.commit_count, 2);
        assert_eq!(entry_b.commit_count, 1);
        assert!(entry_a.frecency_score > entry_b.frecency_score, "file_a must have higher frecency score");
    }

    #[test]
    fn test_repo_retention_reused() {
        let temp_dir = tempfile::tempdir().expect("create temp dir");
        let repo = gix::init(temp_dir.path()).expect("init git repo");
        let blob = repo.write_blob(b"pub fn retained() {}").expect("write blob");
        let mut tree = gix::objs::Tree::empty();
        tree.entries.push(gix::objs::tree::Entry {
            mode: gix::objs::tree::EntryKind::Blob.into(),
            filename: "lib.rs".into(),
            oid: blob.detach(),
        });
        let tree_id = repo.write_object(&tree).expect("write tree");
        let now_str = format!(
            "{} +0000",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        );
        let sig = gix::actor::SignatureRef {
            name: "Souls BareMetal".into(),
            email: "engineer@souls.engine".into(),
            time: &now_str,
        };
        let no_parents: [gix::ObjectId; 0] = [];
        let _ = repo
            .commit_as(sig, sig, "HEAD", "Initial commit", tree_id, no_parents)
            .expect("commit");

        // First access caches the ThreadSafeRepository
        let repo1 = get_or_retain_repo(temp_dir.path()).expect("get_or_retain_repo 1");
        // Second access reuses the cached ThreadSafeRepository
        let repo2 = get_or_retain_repo(temp_dir.path()).expect("get_or_retain_repo 2");

        let heat1 = calculate_repo_frecency_from_repo(&repo1, 30, 7.0).expect("frecency 1");
        let heat2 = calculate_repo_frecency_from_repo(&repo2, 30, 7.0).expect("frecency 2");

        assert_eq!(heat1.len(), 1);
        assert_eq!(heat2.len(), 1);
        assert_eq!(heat1[0].file_path, "lib.rs");
        assert_eq!(heat2[0].file_path, "lib.rs");
    }

    #[test]
    fn test_bounded_repo_cache_lru_eviction() {
        let mut temp_dirs = Vec::new();
        // Insert 12 distinct repositories
        for i in 0..12 {
            let temp_dir = tempfile::tempdir().expect("create temp dir");
            let repo = gix::init(temp_dir.path()).expect("init git repo");
            let blob = repo
                .write_blob(format!("fn repo_{i}() {{}}").as_bytes())
                .expect("write blob");
            let mut tree = gix::objs::Tree::empty();
            tree.entries.push(gix::objs::tree::Entry {
                mode: gix::objs::tree::EntryKind::Blob.into(),
                filename: format!("file_{i}.rs").into(),
                oid: blob.detach(),
            });
            let tree_id = repo.write_object(&tree).expect("write tree");
            let now_str = format!(
                "{} +0000",
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
            );
            let sig = gix::actor::SignatureRef {
                name: "Souls BareMetal".into(),
                email: "engineer@souls.engine".into(),
                time: &now_str,
            };
            let no_parents: [gix::ObjectId; 0] = [];
            let _ = repo
                .commit_as(sig, sig, "HEAD", "Initial commit", tree_id, no_parents)
                .expect("commit");

            let _ = get_or_retain_repo(temp_dir.path()).expect("get_or_retain_repo");
            temp_dirs.push(temp_dir);
        }

        // Validate that the cache size is strictly bounded to at most MAX_CACHED_REPOSITORIES (8)
        assert_eq!(
            cached_repo_count(),
            MAX_CACHED_REPOSITORIES,
            "Bounded cache must be capped strictly at 8 connections despite 12 insertions"
        );
    }

    #[test]
    fn test_calculate_blast_radius_heuristic() {
        let temp_dir = tempfile::tempdir().expect("create temp dir");
        let dir_path = temp_dir.path();

        let mod_a = dir_path.join("module_a.rs");
        let mod_b = dir_path.join("module_b.rs");

        std::fs::write(&mod_a, "pub fn core_math() -> u32 { 42 }").expect("write a");
        std::fs::write(&mod_b, "mod module_a;\nuse module_a::core_math;\npub fn run() { core_math(); }").expect("write b");

        let res = calculate_blast_radius(dir_path, &["module_a.rs"], 2).expect("calculate_blast_radius");
        assert_eq!(res.root_files.len(), 1);
        assert_eq!(res.total_impacted, 1);
        assert_eq!(res.affected_files[0].file_path, "module_b.rs");
    }

    #[test]
    fn test_calculate_blast_radius_multi_hop_bfs() {
        let temp_dir = tempfile::tempdir().expect("create temp dir");
        let dir_path = temp_dir.path();

        std::fs::write(dir_path.join("a.rs"), "pub fn core() {}").expect("write a");
        std::fs::write(dir_path.join("b.rs"), "use crate::a;\npub fn mid() {}").expect("write b");
        std::fs::write(dir_path.join("c.rs"), "use crate::b;\npub fn top() {}").expect("write c");

        let depth1 = calculate_blast_radius(dir_path, &["a.rs"], 1).expect("depth 1");
        assert_eq!(depth1.total_impacted, 1);
        assert_eq!(depth1.affected_files[0].file_path, "b.rs");
        assert_eq!(depth1.affected_files[0].distance, 1);

        let depth2 = calculate_blast_radius(dir_path, &["a.rs"], 2).expect("depth 2");
        assert_eq!(depth2.total_impacted, 2);
        let b_entry = depth2.affected_files.iter().find(|e| e.file_path == "b.rs").unwrap();
        let c_entry = depth2.affected_files.iter().find(|e| e.file_path == "c.rs").unwrap();
        assert_eq!(b_entry.distance, 1);
        assert_eq!(c_entry.distance, 2);
    }
}

