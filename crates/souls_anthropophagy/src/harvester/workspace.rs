//! Ephemeral workspace allocation confined strictly to `.souls_data/anthropophagy_workspaces/`.
//!
//! Never touches `%TEMP%` or `%APPDATA%` (`AGENTS.md` §1.4) and cleans up deterministically on Drop.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::error::AnthropophagyError;
use crate::harvester::process::run_bounded_command;

/// Ephemeral workspace directory with RAII cleanup.
pub struct EphemeralWorkspace {
    path: PathBuf,
    auto_cleanup: bool,
}

impl EphemeralWorkspace {
    /// Allocates a unique workspace directory under `workspaces_root`.
    pub fn allocate(workspaces_root: &Path, slug: &str) -> Result<Self, AnthropophagyError> {
        std::fs::create_dir_all(workspaces_root)?;
        let safe_slug: String = slug
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir_name = format!("{safe_slug}_{nanos}");
        let path = workspaces_root.join(dir_name);
        std::fs::create_dir_all(&path)?;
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

    /// Performs a shallow blobless clone into this workspace and returns the short HEAD SHA.
    pub async fn clone_shallow(
        &self,
        repo_url: &str,
        timeout: Duration,
    ) -> Result<String, AnthropophagyError> {
        let target = self.path.to_string_lossy().to_string();
        let blobless_args = vec![
            "clone".to_string(),
            "--depth".to_string(),
            "1".to_string(),
            "--filter=blob:none".to_string(),
            "--single-branch".to_string(),
            repo_url.to_string(),
            target.clone(),
        ];

        let out = run_bounded_command(Path::new("git"), &blobless_args, None, timeout, false).await?;
        if out.timed_out || out.status_code != Some(0) {
            // Clean partial dir before fallback clone (e.g., local file:// remote rejecting --filter)
            remove_dir_contents(&self.path);
            let fallback_args = vec![
                "clone".to_string(),
                "--depth".to_string(),
                "1".to_string(),
                repo_url.to_string(),
                target,
            ];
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
            "--short".to_string(),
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
}

impl Drop for EphemeralWorkspace {
    fn drop(&mut self) {
        if !self.auto_cleanup || !self.path.exists() {
            return;
        }
        for _ in 0..3 {
            if remove_dir_all_force_writable(&self.path).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(40));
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
