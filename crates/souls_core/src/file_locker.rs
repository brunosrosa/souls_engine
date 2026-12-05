//! Bare-metal file locking, durable atomic writes, pre-mutation snapshots,
//! and fast delimiter balance validation for `souls_core`.
//!
//! Strictly `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use dashmap::DashMap;

use crate::error::CoreError;

static PATH_LOCKS: OnceLock<DashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>> = OnceLock::new();
static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn unique_nonce() -> String {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}_{}_{}", std::process::id(), seq, nanos)
}

fn strip_windows_verbatim_and_normalize(raw: &str) -> String {
    let mut cleaned = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    };

    #[cfg(windows)]
    {
        cleaned = cleaned.replace('/', r"\");
        let bytes = cleaned.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            let upper = (bytes[0] as char).to_ascii_uppercase();
            cleaned = format!("{upper}:{}", &cleaned[2..]);
        }
    }

    cleaned
}

fn push_lexical_component(out: &mut PathBuf, comp: Component<'_>) {
    match comp {
        Component::Prefix(p) => out.push(p.as_os_str()),
        Component::RootDir => out.push(Component::RootDir.as_os_str()),
        Component::CurDir => {}
        Component::ParentDir => {
            if matches!(out.components().next_back(), Some(Component::Normal(_))) {
                out.pop();
            }
        }
        Component::Normal(seg) => out.push(seg),
    }
}

/// Normalizes a filesystem path into a canonical lock key without external crates.
fn normalize_lock_key(path: &Path) -> PathBuf {
    let resolved = if let Ok(canon) = std::fs::canonicalize(path) {
        canon
    } else {
        let abs = if path.is_absolute() {
            path.to_path_buf()
        } else if let Ok(cwd) = std::env::current_dir() {
            cwd.join(path)
        } else {
            path.to_path_buf()
        };

        let mut base = abs;
        let mut remainder_parts = Vec::new();
        while !base.exists() {
            let Some(name) = base.file_name().map(|n| n.to_os_string()) else {
                break;
            };
            remainder_parts.push(name);
            if !base.pop() {
                break;
            }
        }
        let mut out = std::fs::canonicalize(&base).unwrap_or(base);
        for part in remainder_parts.into_iter().rev() {
            let part_path = PathBuf::from(part);
            for c in part_path.components() {
                push_lexical_component(&mut out, c);
            }
        }
        // Also collapse any explicit lexical `.` / `..` segments in case canonicalize wasn't hit.
        let mut collapsed = PathBuf::new();
        for c in out.components() {
            push_lexical_component(&mut collapsed, c);
        }
        collapsed
    };

    let normalized_str = strip_windows_verbatim_and_normalize(&resolved.to_string_lossy());
    PathBuf::from(normalized_str)
}

/// Acquires or creates an async per-path mutex from the global concurrent lock registry,
/// pruning orphaned entries (`Arc::strong_count == 1`) to keep memory bounded.
pub fn acquire_file_lock(path: &Path) -> Arc<tokio::sync::Mutex<()>> {
    let canonical = normalize_lock_key(path);
    let map = PATH_LOCKS.get_or_init(DashMap::new);
    map.retain(|_k, lock| Arc::strong_count(lock) > 1);
    map.entry(canonical)
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .value()
        .clone()
}

/// Returns the current number of active tracked path entries in the lock registry.
pub fn active_file_lock_count() -> usize {
    PATH_LOCKS.get().map(|m| m.len()).unwrap_or(0)
}

/// Atomically writes arbitrary bytes to `path` by creating `.tmp_<nonce>` in the same
/// parent directory, syncing to disk, and renaming into place inside `spawn_blocking`.
pub async fn atomic_write_bytes(path: &Path, content: &[u8]) -> Result<(), CoreError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let path_buf = path.to_path_buf();
    let content_bytes = content.to_vec();
    let tmp_path = parent.join(format!(".tmp_{}", unique_nonce()));

    let inner = tokio::task::spawn_blocking(move || -> Result<(), std::io::Error> {
        if !parent.exists() {
            std::fs::create_dir_all(&parent)?;
        }
        {
            let mut tmp_file = std::fs::File::create(&tmp_path)?;
            tmp_file.write_all(&content_bytes)?;
            tmp_file.sync_all()?;
        }
        if let Err(rename_err) = std::fs::rename(&tmp_path, &path_buf) {
            if let Err(copy_err) = std::fs::copy(&tmp_path, &path_buf) {
                let _ = std::fs::remove_file(&tmp_path);
                return Err(std::io::Error::new(
                    copy_err.kind(),
                    format!(
                        "atomic_write_bytes: rename failed ({rename_err}) and copy fallback failed ({copy_err})"
                    ),
                ));
            }
            let _ = std::fs::remove_file(&tmp_path);
        }
        Ok(())
    })
    .await
    .map_err(|e| CoreError::TaskJoinError(e.to_string()))?;

    inner.map_err(CoreError::Io)
}

/// Atomically writes UTF-8 text to `path` using [`atomic_write_bytes`].
pub async fn atomic_write_file(path: &Path, content: &str) -> Result<(), CoreError> {
    atomic_write_bytes(path, content.as_bytes()).await
}

/// Serializes concurrent writers via [`acquire_file_lock`] and performs a durable atomic write.
pub async fn atomic_write_file_locked(path: &Path, content: &str) -> Result<(), CoreError> {
    let lock = acquire_file_lock(path);
    let _guard = lock.lock().await;
    atomic_write_file(path, content).await
}

/// Creates a point-in-time snapshot copy next to `target` before destructive edits.
/// Uses an independent file copy so atomic renames over `target` never mutate the snapshot.
pub fn snapsafe_create_snapshot(target: &Path) -> Result<PathBuf, CoreError> {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("anon");
    let snapshot_path = parent.join(format!(".souls_snap_{}_{}", unique_nonce(), file_name));
    std::fs::copy(target, &snapshot_path)?;
    Ok(snapshot_path)
}

/// Restores `target` from a snapshot produced by [`snapsafe_create_snapshot`] and
/// removes the snapshot file upon completion.
pub async fn snapsafe_restore(snapshot: &Path, target: &Path) -> Result<(), CoreError> {
    if !snapshot.exists() {
        return Err(CoreError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("snapshot does not exist: {}", snapshot.display()),
        )));
    }
    let snap_buf = snapshot.to_path_buf();
    let target_buf = target.to_path_buf();
    let res = tokio::task::spawn_blocking(move || -> Result<(), std::io::Error> {
        let parent = target_buf
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let tmp_path = parent.join(format!(".tmp_restore_{}", unique_nonce()));
        {
            let content = std::fs::read(&snap_buf)?;
            let mut tmp_file = std::fs::File::create(&tmp_path)?;
            tmp_file.write_all(&content)?;
            tmp_file.sync_all()?;
        }
        if let Err(rename_err) = std::fs::rename(&tmp_path, &target_buf) {
            if let Err(copy_err) = std::fs::copy(&tmp_path, &target_buf) {
                let _ = std::fs::remove_file(&tmp_path);
                return Err(std::io::Error::new(
                    copy_err.kind(),
                    format!(
                        "snapsafe_restore: rename failed ({rename_err}) and copy fallback failed ({copy_err})"
                    ),
                ));
            }
            let _ = std::fs::remove_file(&tmp_path);
        }
        std::fs::remove_file(&snap_buf)?;
        Ok(())
    })
    .await
    .map_err(|e| CoreError::TaskJoinError(e.to_string()))?;

    res.map_err(CoreError::Io)
}

/// Fast, pure-Rust structural delimiter balance check (`()`, `{}`, `[]`).
///
/// Ignores delimiters inside string literals (`"..."` with `\"` / `\\` escapes),
/// char literals (`'{'`, `'\''`, `'\n'`), line comments (`//...`), and nested block
/// comments (`/* ... */`), without misclassifying Rust lifetimes (`'a`, `'static`).
pub fn validate_balanced_delimiters(source: &str) -> bool {
    let bytes = source.as_bytes();
    let mut i = 0usize;
    let mut stack: Vec<u8> = Vec::new();
    let mut in_string = false;
    let mut block_comment_depth = 0usize;

    while i < bytes.len() {
        let b = bytes[i];

        if block_comment_depth > 0 {
            if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
                block_comment_depth += 1;
                i += 2;
                continue;
            }
            if b == b'*' && bytes.get(i + 1) == Some(&b'/') {
                block_comment_depth -= 1;
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }

        if in_string {
            if b == b'\\' {
                // Skip escaped character so `\"` and `\\` do not end the string prematurely.
                i += 2;
                continue;
            }
            if b == b'"' {
                in_string = false;
            }
            i += 1;
            continue;
        }

        // Line comment `// ...`
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // Block comment `/* ... */`
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            block_comment_depth = 1;
            i += 2;
            continue;
        }

        // String literal `"..."`
        if b == b'"' {
            in_string = true;
            i += 1;
            continue;
        }

        // Single-quoted char literal vs Rust lifetime (`'a`, `'static`, `'_`).
        if b == b'\'' {
            if bytes.get(i + 1) == Some(&b'\\') {
                // Escaped char literal such as `'\''`, `'\\'`, `'\n'`, `'\x7f'`, `'\u{1234}'`.
                let max_scan = (i + 12).min(bytes.len());
                let mut j = i + 2;
                if j < bytes.len() {
                    j += 1;
                }
                while j < max_scan && bytes[j] != b'\'' {
                    if bytes[j] == b'\n' || bytes[j] == b'\r' {
                        break;
                    }
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'\'' {
                    i = j + 1;
                    continue;
                }
            } else if i + 2 < bytes.len() && bytes[i + 1] != b'\'' && bytes[i + 2] == b'\'' {
                i += 3;
                continue;
            }
            i += 1;
            continue;
        }

        match b {
            b'(' | b'{' | b'[' => stack.push(b),
            b')' | b'}' | b']' => {
                let expected = match b {
                    b')' => b'(',
                    b'}' => b'{',
                    _ => b'[',
                };
                if stack.pop() != Some(expected) {
                    return false;
                }
            }
            _ => {}
        }

        i += 1;
    }

    stack.is_empty() && !in_string && block_comment_depth == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_file_lock_canonicalization_and_gc() {
        let dir = tempfile::tempdir().expect("tempdir");
        let direct = dir.path().join("target.txt");
        let dotted = dir.path().join(".").join("sub").join("..").join("target.txt");

        let orphan_path = dir.path().join("orphan_lock.tmp");
        {
            let lock_direct = acquire_file_lock(&direct);
            let lock_dotted = acquire_file_lock(&dotted);
            assert!(
                Arc::ptr_eq(&lock_direct, &lock_dotted),
                "equivalent paths must map to the same mutex"
            );

            let orphan_lock = acquire_file_lock(&orphan_path);
            assert_eq!(Arc::strong_count(&orphan_lock), 2);
            drop(orphan_lock);

            // Acquiring another lock prunes dropped orphan locks (`strong_count == 1`).
            let other = dir.path().join("other_lock.tmp");
            let _hold_other = acquire_file_lock(&other);

            let map = PATH_LOCKS.get().expect("PATH_LOCKS initialized");
            let orphan_key = normalize_lock_key(&orphan_path);
            assert!(
                !map.contains_key(&orphan_key),
                "orphaned lock entry must be pruned on next acquire"
            );
        }
    }

    #[tokio::test]
    async fn test_atomic_write_file_and_locked_concurrency() {
        let dir = tempfile::tempdir().expect("tempdir");
        let nested_file = dir.path().join("nested").join("dir").join("data.txt");

        atomic_write_file(&nested_file, "v1\n")
            .await
            .expect("initial atomic write");
        assert_eq!(
            std::fs::read_to_string(&nested_file).expect("read v1"),
            "v1\n"
        );

        let mut handles = Vec::new();
        for idx in 0..8usize {
            let target = nested_file.clone();
            handles.push(tokio::spawn(async move {
                atomic_write_file_locked(&target, &format!("worker-{idx}\n")).await
            }));
        }
        for h in handles {
            h.await.expect("join").expect("locked atomic write");
        }

        let final_content = std::fs::read_to_string(&nested_file).expect("read final");
        assert!(
            final_content.starts_with("worker-") && final_content.ends_with('\n'),
            "unexpected final content: {final_content:?}"
        );

        let leftovers: Vec<_> = std::fs::read_dir(nested_file.parent().expect("parent"))
            .expect("read_dir")
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with(".tmp_"))
            .collect();
        assert!(leftovers.is_empty(), "no .tmp_* files should remain");
    }

    #[tokio::test]
    async fn test_snapsafe_create_and_restore_roundtrip() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let target = tmp.path().join("fixture.txt");
        let original = b"original content for snapsafe test";
        tokio::fs::write(&target, original)
            .await
            .expect("write original");

        let snapshot = snapsafe_create_snapshot(&target).expect("create snapshot");
        assert!(snapshot.exists(), "snapshot must exist after creation");

        atomic_write_file(&target, "CORRUPTED CONTENT")
            .await
            .expect("overwrite target");

        snapsafe_restore(&snapshot, &target)
            .await
            .expect("restore succeeds");

        let restored = tokio::fs::read(&target).await.expect("read restored");
        assert_eq!(restored, original, "target content must be restored");
        assert!(
            !snapshot.exists(),
            "snapshot must be removed after restore"
        );

        let missing = tmp.path().join("missing.snap");
        assert!(snapsafe_restore(&missing, &target).await.is_err());
    }

    #[test]
    fn test_validate_balanced_delimiters_cases() {
        assert!(validate_balanced_delimiters("fn main() { println!(\"hi\"); }"));
        assert!(!validate_balanced_delimiters("fn main() {"));
        assert!(!validate_balanced_delimiters("fn f(] {}"));
        assert!(!validate_balanced_delimiters(r#"let s = "abc"#));
        assert!(!validate_balanced_delimiters("/* unclosed {"));

        assert!(validate_balanced_delimiters(
            r#"let s = "fn main() { if (x { y }"; let _ = ();"#
        ));
        assert!(validate_balanced_delimiters(
            r#"let s = "say \"hi\""; let esc = "a\\b"; let _ = ();"#
        ));
        assert!(validate_balanced_delimiters(
            r#"let c = '{'; let q = '\''; let _ = ();"#
        ));
        assert!(validate_balanced_delimiters(
            "// {\n/* outer /* { */ } */\nfn foo<'a>(s: &'a str) -> &'static str { let _ = s; \"\" }"
        ));
        assert!(!validate_balanced_delimiters(r#"let s = ""; if (x {"#));
    }
}
