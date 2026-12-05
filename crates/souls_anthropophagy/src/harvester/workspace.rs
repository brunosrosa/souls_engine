//! Ephemeral workspace allocation confined strictly to `.souls_data/anthropophagy_workspaces/`.
//!
//! Never touches `%TEMP%` or `%APPDATA%` (`AGENTS.md` §1.4) and cleans up deterministically on Drop.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::error::AnthropophagyError;
use crate::harvester::process::run_bounded_command;

static WS_ALLOC_SEQ: AtomicU64 = AtomicU64::new(1);

/// Ephemeral workspace directory with RAII cleanup.
pub struct EphemeralWorkspace {
    path: PathBuf,
    auto_cleanup: bool,
}

pub(crate) fn validate_clone_url(url: &str, allow_local: bool) -> Result<(), AnthropophagyError> {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return Err(AnthropophagyError::Validation(
            "Invalid repository URL for git clone".to_string(),
        ));
    }
    if allow_local {
        return Ok(());
    }
    let lower = trimmed.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return Err(AnthropophagyError::Validation(
            "Only https:// or http:// repository URLs are allowed for cloning".to_string(),
        ));
    }
    Ok(())
}

impl EphemeralWorkspace {
    /// Allocates a unique workspace directory under `workspaces_root`.
    pub fn allocate(workspaces_root: &Path, slug: &str) -> Result<Self, AnthropophagyError> {
        std::fs::create_dir_all(workspaces_root)?;
        let safe_slug: String = slug
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .take(16)
            .collect();
        let short_slug = safe_slug.trim_matches('_');
        let prefix = if short_slug.is_empty() {
            "repo"
        } else {
            short_slug
        };
        let pid = std::process::id();
        let seq = WS_ALLOC_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir_name = format!("{prefix}_{pid}_{seq}");
        let path = workspaces_root.join(dir_name);
        std::fs::create_dir(&path)?;
        Ok(Self {
            path,
            auto_cleanup: true,
        })
    }

    /// Wraps an existing read-only directory without removing it on Drop.
    pub fn from_existing_read_only(path: PathBuf) -> Self {
        Self {
            path,
            auto_cleanup: false,
        }
    }

    /// Returns the filesystem path of the workspace.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Performs a shallow blobless clone into this workspace and returns the 10-char HEAD SHA.
    pub async fn clone_shallow(
        &self,
        repo_url: &str,
        timeout: Duration,
    ) -> Result<String, AnthropophagyError> {
        let trimmed_url = repo_url.trim();
        let allow_local = cfg!(test)
            || std::env::var("SOULS_ANTHRO_ALLOW_LOCAL_CLONE").is_ok_and(|v| v == "1");
        validate_clone_url(trimmed_url, allow_local)?;

        let target = self.path.to_string_lossy().to_string();
        let mut blobless_args = vec![
            "-c".to_string(),
            "protocol.ext.allow=never".to_string(),
            "-c".to_string(),
            "core.symlinks=false".to_string(),
            "-c".to_string(),
            "core.fsmonitor=false".to_string(),
            "-c".to_string(),
            "core.hooksPath=NUL".to_string(),
        ];
        if !allow_local {
            blobless_args.push("-c".to_string());
            blobless_args.push("protocol.file.allow=never".to_string());
        }
        blobless_args.extend([
            "clone".to_string(),
            "--depth".to_string(),
            "1".to_string(),
            "--filter=blob:none".to_string(),
            "--single-branch".to_string(),
            "--".to_string(),
            trimmed_url.to_string(),
            target.clone(),
        ]);

        let out = run_bounded_command(Path::new("git"), &blobless_args, None, timeout, false).await?;
        if out.timed_out || out.status_code != Some(0) {
            // Clean partial dir before fallback clone (e.g., local file:// remote rejecting --filter)
            remove_dir_contents(&self.path);
            let mut fallback_args = vec![
                "-c".to_string(),
                "protocol.ext.allow=never".to_string(),
                "-c".to_string(),
                "core.symlinks=false".to_string(),
                "-c".to_string(),
                "core.fsmonitor=false".to_string(),
                "-c".to_string(),
                "core.hooksPath=NUL".to_string(),
            ];
            if !allow_local {
                fallback_args.push("-c".to_string());
                fallback_args.push("protocol.file.allow=never".to_string());
            }
            fallback_args.extend([
                "clone".to_string(),
                "--depth".to_string(),
                "1".to_string(),
                "--".to_string(),
                trimmed_url.to_string(),
                target,
            ]);
            let fb = run_bounded_command(Path::new("git"), &fallback_args, None, timeout, false)
                .await?;
            if fb.timed_out || fb.status_code != Some(0) {
                return Err(AnthropophagyError::Subprocess(format!(
                    "git clone failed (timed_out={}, code={:?}): {}",
                    fb.timed_out,
                    fb.status_code,
                    fb.stderr.trim()
                )));
            }
        }

        let rev_args = vec![
            "rev-parse".to_string(),
            "--short=10".to_string(),
            "HEAD".to_string(),
        ];
        let rev = run_bounded_command(
            Path::new("git"),
            &rev_args,
            Some(&self.path),
            Duration::from_secs(10),
            false,
        )
        .await?;

        Ok(rev.stdout.trim().to_string())
    }

    /// Asynchronously cleans up the ephemeral workspace on a blocking thread with backoff.
    pub async fn cleanup(mut self) {
        if !self.auto_cleanup {
            return;
        }
        self.auto_cleanup = false;
        let path = self.path.clone();
        let _ = tokio::task::spawn_blocking(move || {
            cleanup_with_retries(&path, &[50, 100, 200]);
        })
        .await;
    }
}

fn cleanup_with_retries(path: &Path, backoffs_ms: &[u64]) {
    if !path.exists() {
        return;
    }
    if remove_dir_all_force_writable(path).is_ok() {
        return;
    }
    for ms in backoffs_ms {
        std::thread::sleep(Duration::from_millis(*ms));
        if remove_dir_all_force_writable(path).is_ok() {
            return;
        }
    }
    tracing::warn!(
        "Failed to fully remove ephemeral Anthropophagy workspace '{}' after retries",
        path.display()
    );
}

impl Drop for EphemeralWorkspace {
    fn drop(&mut self) {
        if !self.auto_cleanup || !self.path.exists() {
            return;
        }
        if remove_dir_all_force_writable(&self.path).is_err() {
            let path = self.path.clone();
            std::thread::spawn(move || cleanup_with_retries(&path, &[40, 120]));
        }
    }
}

// Clearing Windows READONLY bit solely so ephemeral directories scheduled for immediate deletion
// (e.g. `.git/objects/pack/*.idx`) can be removed without AccessDenied.
#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly_before_delete(path: &Path, meta: &std::fs::Metadata) {
    let mut perms = meta.permissions();
    if perms.readonly() {
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(path, perms);
    }
}

/// Removes a directory recursively, clearing Windows `READONLY` bits (e.g. `.git/objects/pack/*`)
/// without following symlinks when `std::fs::remove_dir_all` hits permission errors.
pub fn remove_dir_all_force_writable(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    if std::fs::remove_dir_all(path).is_ok() {
        return Ok(());
    }

    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if let Ok(meta) = std::fs::symlink_metadata(&dir) {
            if meta.file_type().is_symlink() {
                let _ = std::fs::remove_file(&dir);
                continue;
            }
            clear_readonly_before_delete(&dir, &meta);
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let Ok(meta) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                let _ = std::fs::remove_file(&p);
                continue;
            }
            clear_readonly_before_delete(&p, &meta);
            if meta.is_dir() {
                stack.push(p);
            }
        }
    }
    std::fs::remove_dir_all(path)
}

fn remove_dir_contents(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let is_dir = std::fs::symlink_metadata(&p)
                .map(|m| m.is_dir() && !m.file_type().is_symlink())
                .unwrap_or(false);
            if is_dir {
                let _ = remove_dir_all_force_writable(&p);
            } else {
                if let Ok(meta) = std::fs::symlink_metadata(&p) {
                    clear_readonly_before_delete(&p, &meta);
                }
                let _ = std::fs::remove_file(&p);
            }
        }
    }
}

/// Removes orphaned temporary workspace directories left behind by prior crashes.
pub fn cleanup_orphaned_workspaces(workspaces_root: &Path) -> usize {
    if !workspaces_root.exists() {
        return 0;
    }
    let mut removed = 0usize;
    if let Ok(entries) = std::fs::read_dir(workspaces_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            let is_real_dir = std::fs::symlink_metadata(&path)
                .map(|m| m.is_dir() && !m.file_type().is_symlink())
                .unwrap_or(false);
            if is_real_dir && remove_dir_all_force_writable(&path).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_clone_url_rejects_local_file_and_flags() {
        assert!(validate_clone_url("file:///C:/secret", false).is_err());
        assert!(validate_clone_url(r"C:\repo", false).is_err());
        assert!(validate_clone_url("-u=evil", false).is_err());
        assert!(validate_clone_url("ext::sh -c calc", false).is_err());
        assert!(validate_clone_url("https://github.com/org/repo", false).is_ok());
        assert!(validate_clone_url("file:///Z:/tmp/repo", true).is_ok());
    }
}
