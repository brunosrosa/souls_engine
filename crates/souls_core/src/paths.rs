#![forbid(unsafe_code)]
//! Canonical path resolution for the Souls Engine (`ADR-038`).
//!
//! Single source of truth for locating the canonical data directory, configuration,
//! databases, logs, models, local inference runtime, Google vault, and workspace root
//! across Windows 11, Linux, and macOS without hardcoding development drive letters.

use std::path::{Path, PathBuf};

/// Walks ancestors from `start` upward until finding a repository/workspace root
/// marked by `.git` or a `Cargo.toml` declaring `[workspace]`.
pub(crate) fn find_dev_repo_root_from(start: &Path) -> Option<PathBuf> {
    for ancestor in start.ancestors() {
        if ancestor.join(".git").exists() {
            return Some(ancestor.to_path_buf());
        }
        let cargo_toml = ancestor.join("Cargo.toml");
        if cargo_toml.exists() {
            if let Ok(txt) = std::fs::read_to_string(&cargo_toml) {
                if txt.contains("[workspace]") {
                    return Some(ancestor.to_path_buf());
                }
            }
        }
    }
    None
}

/// Pure, deterministic resolver for the canonical data directory.
///
/// Resolution order (`ADR-038`):
/// 1. Explicit `SOULS_DATA_DIR` environment override (`env_data_dir`).
/// 2. Development workspace `.souls_data` directory when present under `dev_repo_root`.
/// 3. OS-specific standard local application data directory (`platform_local_dir`):
///    - Windows: `<LOCALAPPDATA>\SoulsEngine\data`
///    - Linux: `<XDG_DATA_HOME>/souls_engine`
///    - macOS: `<HOME/Library/Application Support>/SoulsEngine`
/// 4. Safe emergency fallback under `dev_repo_root` or current working directory.
pub(crate) fn resolve_data_dir_with(
    env_data_dir: Option<&str>,
    dev_repo_root: Option<&Path>,
    platform_local_dir: Option<&str>,
) -> PathBuf {
    if let Some(raw) = env_data_dir {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    if let Some(root) = dev_repo_root {
        let dev_data = root.join(".souls_data");
        if dev_data.exists() {
            return dev_data;
        }
    }

    if let Some(local) = platform_local_dir {
        let trimmed = local.trim();
        if !trimmed.is_empty() {
            #[cfg(windows)]
            {
                return PathBuf::from(trimmed).join("SoulsEngine").join("data");
            }
            #[cfg(target_os = "linux")]
            {
                return PathBuf::from(trimmed).join("souls_engine");
            }
            #[cfg(target_os = "macos")]
            {
                return PathBuf::from(trimmed).join("SoulsEngine");
            }
            #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
            {
                return PathBuf::from(trimmed).join("souls_engine");
            }
        }
    }

    if let Some(root) = dev_repo_root {
        return root.join(".souls_data");
    }

    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".souls_data")
}

fn detect_dev_repo_root() -> Option<PathBuf> {
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(found) = find_dev_repo_root_from(&cwd) {
            return Some(found);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if let Some(found) = find_dev_repo_root_from(parent) {
                return Some(found);
            }
        }
    }
    None
}

fn platform_local_data_base() -> Option<String> {
    #[cfg(windows)]
    {
        std::env::var("LOCALAPPDATA").ok().or_else(|| {
            std::env::var("USERPROFILE").ok().map(|p| {
                PathBuf::from(p)
                    .join("AppData")
                    .join("Local")
                    .to_string_lossy()
                    .to_string()
            })
        })
    }
    #[cfg(target_os = "linux")]
    {
        std::env::var("XDG_DATA_HOME").ok().or_else(|| {
            std::env::var("HOME").ok().map(|h| {
                PathBuf::from(h)
                    .join(".local")
                    .join("share")
                    .to_string_lossy()
                    .to_string()
            })
        })
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var("HOME").ok().map(|h| {
            PathBuf::from(h)
                .join("Library")
                .join("Application Support")
                .to_string_lossy()
                .to_string()
        })
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        std::env::var("XDG_DATA_HOME")
            .ok()
            .or_else(|| std::env::var("HOME").ok())
    }
}

/// Resolves the canonical Souls Engine data directory.
pub fn data_dir() -> PathBuf {
    let env_data = std::env::var("SOULS_DATA_DIR").ok();
    let dev_root = detect_dev_repo_root();
    let local_base = platform_local_data_base();
    resolve_data_dir_with(
        env_data.as_deref(),
        dev_root.as_deref(),
        local_base.as_deref(),
    )
}

/// Canonical configuration directory (`<data_dir>/config`).
pub fn config_dir() -> PathBuf {
    data_dir().join("config")
}

/// Canonical `souls_config.toml` file path (`<data_dir>/config/souls_config.toml`).
pub fn config_path() -> PathBuf {
    config_dir().join("souls_config.toml")
}

/// Canonical database directory (`<data_dir>/db`).
pub fn db_dir() -> PathBuf {
    data_dir().join("db")
}

/// Canonical primary memory database path (`<data_dir>/db/souls_memory.db`).
pub fn memory_db_path() -> PathBuf {
    db_dir().join("souls_memory.db")
}

/// Canonical anthropophagy database path (`<data_dir>/db/souls_anthropophagy.db`).
pub fn anthropophagy_db_path() -> PathBuf {
    db_dir().join("souls_anthropophagy.db")
}

/// Canonical logs directory (`<data_dir>/logs`).
pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}

/// Canonical raw log file path (`<data_dir>/logs/souls_raw.log`).
pub fn default_log_file_path() -> PathBuf {
    logs_dir().join("souls_raw.log")
}

/// Canonical local models directory (`SOULS_MODELS_DIR` override or `<data_dir>/models`).
pub fn models_dir() -> PathBuf {
    if let Ok(env_models) = std::env::var("SOULS_MODELS_DIR") {
        let trimmed = env_models.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    data_dir().join("models")
}

/// Canonical local inference runtime binaries directory (`<data_dir>/runtime`).
pub fn runtime_dir() -> PathBuf {
    data_dir().join("runtime")
}

/// Canonical Google bridge data directory (`SOULS_GOOGLE_DATA_DIR` override or `<data_dir>/google`).
pub fn google_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("SOULS_GOOGLE_DATA_DIR") {
        let trimmed = dir.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    data_dir().join("google")
}

/// Canonical Google session vault path (`<data_dir>/google_sessions.vault`).
pub fn google_vault_path() -> PathBuf {
    data_dir().join("google_sessions.vault")
}

/// Canonical transient spool/scratch directory (`<data_dir>/spool`).
pub fn spool_dir() -> PathBuf {
    data_dir().join("spool")
}

fn read_workspace_root_from_toml(cfg_path: &Path) -> Option<PathBuf> {
    if !cfg_path.exists() {
        return None;
    }
    let content = std::fs::read_to_string(cfg_path).ok()?;
    let mut current_section: Option<String> = None;
    let mut top_level_candidate: Option<PathBuf> = None;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let sec = line[1..line.len() - 1].trim().to_ascii_lowercase();
            current_section = Some(sec);
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == "root" {
                let val_no_comment = v.split('#').next().unwrap_or(v).trim();
                let raw_val = val_no_comment.trim_matches('"').trim_matches('\'').trim();
                if !raw_val.is_empty() {
                    if current_section.as_deref() == Some("workspace") {
                        return Some(PathBuf::from(raw_val));
                    }
                    if current_section.is_none() && top_level_candidate.is_none() {
                        top_level_candidate = Some(PathBuf::from(raw_val));
                    }
                }
            }
        }
    }

    top_level_candidate
}

fn legacy_local_config_path() -> Option<PathBuf> {
    platform_local_data_base().map(|base| {
        #[cfg(windows)]
        {
            PathBuf::from(base)
                .join("SoulsEngine")
                .join("config")
                .join("souls_config.toml")
        }
        #[cfg(not(windows))]
        {
            PathBuf::from(base)
                .join("souls_engine")
                .join("config")
                .join("souls_config.toml")
        }
    })
}

/// Resolves the active workspace root directory.
///
/// Resolution order:
/// 1. `SOULS_WORKSPACE_ROOT` environment variable.
/// 2. `[workspace] root` (or top-level `root`) in `config_path()` or legacy config path.
/// 3. Repository/workspace ancestor from `current_dir()` (or `cwd` containing `Cargo.toml`).
/// 4. Repository/workspace ancestor from `current_exe()`.
/// 5. Agnostic fallback to `data_dir()`.
pub fn workspace_root() -> PathBuf {
    if let Ok(env_root) = std::env::var("SOULS_WORKSPACE_ROOT") {
        let trimmed = env_root.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    if let Some(root) = read_workspace_root_from_toml(&config_path()) {
        return root;
    }
    if let Some(legacy_cfg) = legacy_local_config_path() {
        if let Some(root) = read_workspace_root_from_toml(&legacy_cfg) {
            return root;
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        if let Some(found) = find_dev_repo_root_from(&cwd) {
            return found;
        }
        if cwd.join("Cargo.toml").exists() {
            return cwd;
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            if let Some(found) = find_dev_repo_root_from(parent) {
                return found;
            }
        }
    }

    data_dir()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_data_dir_env_override_wins() {
        let dev_tmp = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(dev_tmp.path().join(".souls_data")).expect("create .souls_data");

        let resolved = resolve_data_dir_with(
            Some("  C:\\SoulsTest  "),
            Some(dev_tmp.path()),
            Some("C:\\Users\\Alice\\AppData\\Local"),
        );
        assert_eq!(resolved, PathBuf::from("C:\\SoulsTest"));
    }

    #[test]
    fn test_resolve_data_dir_dev_repo_detected_when_souls_data_exists() {
        let dev_tmp = tempfile::tempdir().expect("tempdir");
        let expected = dev_tmp.path().join(".souls_data");
        std::fs::create_dir_all(&expected).expect("create .souls_data");

        let resolved = resolve_data_dir_with(
            Some("   "),
            Some(dev_tmp.path()),
            Some("C:\\Users\\Alice\\AppData\\Local"),
        );
        assert_eq!(resolved, expected);
    }

    #[test]
    fn test_resolve_data_dir_falls_back_to_local_appdata_data() {
        let dev_tmp = tempfile::tempdir().expect("tempdir");
        // No .souls_data inside dev_tmp: simulates installed binary outside dev checkout.
        let resolved = resolve_data_dir_with(
            None,
            Some(dev_tmp.path()),
            Some("C:\\Users\\Alice\\AppData\\Local"),
        );

        #[cfg(windows)]
        assert_eq!(
            resolved,
            PathBuf::from("C:\\Users\\Alice\\AppData\\Local")
                .join("SoulsEngine")
                .join("data")
        );
        #[cfg(target_os = "linux")]
        assert_eq!(
            resolved,
            PathBuf::from("C:\\Users\\Alice\\AppData\\Local").join("souls_engine")
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            resolved,
            PathBuf::from("C:\\Users\\Alice\\AppData\\Local").join("SoulsEngine")
        );
    }

    #[test]
    fn test_subpaths_are_anchored_under_data_dir() {
        let base = data_dir();
        assert_eq!(config_dir(), base.join("config"));
        assert_eq!(config_path(), base.join("config").join("souls_config.toml"));
        assert_eq!(db_dir(), base.join("db"));
        assert_eq!(memory_db_path(), base.join("db").join("souls_memory.db"));
        assert_eq!(
            anthropophagy_db_path(),
            base.join("db").join("souls_anthropophagy.db")
        );
        assert_eq!(logs_dir(), base.join("logs"));
        assert_eq!(
            default_log_file_path(),
            base.join("logs").join("souls_raw.log")
        );
        assert_eq!(runtime_dir(), base.join("runtime"));
        assert_eq!(spool_dir(), base.join("spool"));
        assert_eq!(google_vault_path(), base.join("google_sessions.vault"));
    }

    #[test]
    fn test_find_dev_repo_root_from_nested_crate_dir() {
        let root_tmp = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            root_tmp.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/demo\"]\n",
        )
        .expect("write Cargo.toml");
        let nested = root_tmp.path().join("crates").join("demo").join("src");
        std::fs::create_dir_all(&nested).expect("mkdir nested");

        let found = find_dev_repo_root_from(&nested).expect("should locate workspace root");
        assert_eq!(found, root_tmp.path());
    }

    #[test]
    fn test_read_workspace_root_from_toml_section_priority() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let cfg = tmp.path().join("souls_config.toml");
        std::fs::write(
            &cfg,
            "[general]\nname = \"test\"\n[workspace]\nroot = \"C:\\\\Work\\\\Souls\"\n",
        )
        .expect("write toml");

        let parsed = read_workspace_root_from_toml(&cfg).expect("should parse workspace root");
        assert_eq!(parsed, PathBuf::from("C:\\Work\\Souls"));
    }
}
