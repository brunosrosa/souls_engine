//! Bridge between Souls Engine's LLM Wiki (`souls_core::llm_wiki`),
//! L3 hippocampus (`souls_memory::wiki_sync`), and Hermes Agent's official `llm-wiki` skill.
//!
//! Security & Privacy Guarantees:
//! - Reads and updates only the `WIKI_PATH` key inside `<HERMES_HOME>/.env`.
//! - NEVER logs or returns `.env` contents or API keys in HTTP responses.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use souls_core::llm_wiki::{provision_llm_wiki, LlmWikiProvisionReport};

/// Diagnostic snapshot of the user's LLM Wiki and Hermes integration status.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct LlmWikiStatus {
    pub target_path: String,
    pub initialized: bool,
    pub hermes_home_found: bool,
    pub hermes_env_wiki_path_matches: bool,
    pub hermes_llm_wiki_skill_installed: bool,
    pub hermes_llm_wiki_skill_available: bool,
    pub hwiki_installed: bool,
    pub hwiki_path_diverges: bool,
}

/// Request payload for `POST /api/v1/llm-wiki/provision`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct LlmWikiProvisionRequest {
    pub target_path: Option<String>,
    pub owner_label: Option<String>,
    pub link_hermes: Option<bool>,
    pub enable_hermes_skill: Option<bool>,
    pub unify_hwiki: Option<bool>,
    pub save_config: Option<bool>,
}

/// Response payload returned after provisioning/linking an LLM Wiki workspace.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmWikiLinkResult {
    pub report: LlmWikiProvisionReport,
    pub hermes_env_updated: bool,
    pub hermes_skill_installed_now: bool,
    pub hwiki_unified_now: bool,
    pub config_saved: bool,
    pub status: LlmWikiStatus,
}

fn normalize_path_for_compare(raw: &str) -> String {
    raw.trim()
        .trim_matches(|c| matches!(c, '"' | '\''))
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_ascii_lowercase()
}

fn format_posix_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Inserts or updates `WIKI_PATH=...` in a dotenv file using forward slashes
/// (safe for `python-dotenv` on Windows), preserving all comments, secrets, and LF line endings.
pub fn upsert_dotenv_wiki_path(env_content: &str, wiki_path: &Path) -> String {
    let normalized = env_content.replace("\r\n", "\n");
    let formatted_path = format_posix_path(wiki_path);
    let target_line = format!("WIKI_PATH={formatted_path}");

    let mut replaced = false;
    let mut out_lines: Vec<String> = Vec::new();
    for line in normalized.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with('#') {
            if let Some(after) = trimmed.strip_prefix("WIKI_PATH") {
                if after.trim_start().starts_with('=') {
                    if !replaced {
                        out_lines.push(target_line.clone());
                        replaced = true;
                    }
                    continue;
                }
            }
        }
        out_lines.push(line.to_string());
    }

    if !replaced {
        out_lines.push(target_line);
    }

    let mut joined = out_lines.join("\n");
    if !joined.is_empty() {
        joined.push('\n');
    }
    joined
}

/// Updates `[obsidian].vault_path` inside `souls_config.toml` without clobbering other settings.
pub fn upsert_obsidian_vault_path_in_toml(toml_str: &str, vault_path: &Path) -> String {
    let normalized = toml_str.replace("\r\n", "\n");
    let escaped = vault_path.to_string_lossy().replace('\\', r"\\");
    let kv_line = format!(r#"vault_path = "{escaped}""#);

    let mut out_lines: Vec<String> = Vec::new();
    let mut in_obsidian = false;
    let mut saw_obsidian = false;
    let mut updated_vault_path = false;

    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && !trimmed.starts_with("[[") {
            if in_obsidian && !updated_vault_path {
                out_lines.push(kv_line.clone());
                updated_vault_path = true;
            }
            in_obsidian = trimmed == "[obsidian]";
            if in_obsidian {
                saw_obsidian = true;
            }
            out_lines.push(line.to_string());
            continue;
        }

        if in_obsidian && !trimmed.starts_with('#') {
            if let Some((k, _)) = trimmed.split_once('=') {
                if k.trim() == "vault_path" {
                    if !updated_vault_path {
                        out_lines.push(kv_line.clone());
                        updated_vault_path = true;
                    }
                    continue;
                }
            }
        }

        out_lines.push(line.to_string());
    }

    if in_obsidian && !updated_vault_path {
        out_lines.push(kv_line.clone());
    }

    if !saw_obsidian {
        if !out_lines.is_empty() && !out_lines.last().is_some_and(|l| l.is_empty()) {
            out_lines.push(String::new());
        }
        out_lines.push("[obsidian]".to_string());
        out_lines.push(kv_line);
    }

    let mut joined = out_lines.join("\n");
    if !joined.is_empty() {
        joined.push('\n');
    }
    joined
}

fn read_dotenv_wiki_path(env_path: &Path) -> Option<String> {
    let content = fs::read_to_string(env_path).ok()?;
    for line in content.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            continue;
        }
        if let Some(after) = trimmed.strip_prefix("WIKI_PATH") {
            if let Some(val) = after.trim_start().strip_prefix('=') {
                let clean = val.trim().trim_matches(|c| matches!(c, '"' | '\'')).trim();
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

fn copy_dir_recursive_no_overwrite(src: &Path, dst: &Path) -> Result<bool, String> {
    if !src.is_dir() {
        return Ok(false);
    }
    fs::create_dir_all(dst).map_err(|e| format!("Falha ao criar pasta de skill Hermes: {e}"))?;
    let mut copied_any = false;
    let entries = fs::read_dir(src).map_err(|e| format!("Falha ao ler skill Hermes: {e}"))?;
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == "__pycache__" || name_str.ends_with(".pyc") {
            continue;
        }
        let target = dst.join(&name);
        if p.is_dir() {
            if copy_dir_recursive_no_overwrite(&p, &target)? {
                copied_any = true;
            }
        } else if p.is_file() && !target.exists() {
            fs::copy(&p, &target)
                .map_err(|e| format!("Falha ao copiar arquivo da skill Hermes: {e}"))?;
            copied_any = true;
        }
    }
    Ok(copied_any)
}

/// Inspects the current LLM Wiki folder and Hermes Agent integration state.
pub fn inspect_llm_wiki_status(
    configured_vault: Option<&Path>,
    hermes_home: Option<&Path>,
) -> LlmWikiStatus {
    let target = configured_vault
        .map(Path::to_path_buf)
        .unwrap_or_else(souls_core::paths::user_llm_wiki_dir);
    let initialized = target.join("SCHEMA.md").is_file()
        && target.join("index.md").is_file()
        && target.join("_schema").join("bases").is_dir();

    let Some(h_home) = hermes_home.filter(|p| p.is_dir()) else {
        return LlmWikiStatus {
            target_path: target.to_string_lossy().to_string(),
            initialized,
            ..Default::default()
        };
    };

    let target_norm = normalize_path_for_compare(&target.to_string_lossy());
    let hermes_env_wiki_path_matches = read_dotenv_wiki_path(&h_home.join(".env"))
        .is_some_and(|v| normalize_path_for_compare(&v) == target_norm);

    let skill_installed = h_home
        .join("skills")
        .join("research")
        .join("llm-wiki")
        .join("SKILL.md")
        .is_file();
    let skill_available = h_home
        .join("hermes-agent")
        .join("optional-skills")
        .join("research")
        .join("llm-wiki")
        .join("SKILL.md")
        .is_file();

    let hwiki_json = h_home.join("hwiki.json");
    let hwiki_plugin_dir = h_home.join("plugins").join("hwiki");
    let hwiki_installed = hwiki_json.is_file() || hwiki_plugin_dir.is_dir();
    let hwiki_path_diverges = if hwiki_json.is_file() {
        fs::read_to_string(&hwiki_json)
            .ok()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
            .and_then(|val| {
                val.get("wiki_path")
                    .and_then(|v| v.as_str())
                    .map(|s| normalize_path_for_compare(s) != target_norm)
            })
            .unwrap_or(false)
    } else {
        false
    };

    LlmWikiStatus {
        target_path: target.to_string_lossy().to_string(),
        initialized,
        hermes_home_found: true,
        hermes_env_wiki_path_matches,
        hermes_llm_wiki_skill_installed: skill_installed,
        hermes_llm_wiki_skill_available: skill_available,
        hwiki_installed,
        hwiki_path_diverges,
    }
}

/// Provisions the LLM Wiki structure idempotently, optionally links `WIKI_PATH`
/// and enables Hermes's official `llm-wiki` skill, unifies `hwiki.json` if requested,
/// and persists `[obsidian].vault_path` in `souls_config.toml`.
pub fn provision_and_link_llm_wiki(
    configured_vault: Option<&Path>,
    config_file: Option<&Path>,
    default_config_template: &str,
    hermes_home: Option<&Path>,
    req: LlmWikiProvisionRequest,
) -> Result<LlmWikiLinkResult, String> {
    let target_dir = req
        .target_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| configured_vault.map(Path::to_path_buf))
        .unwrap_or_else(souls_core::paths::user_llm_wiki_dir);

    let report = provision_llm_wiki(&target_dir, req.owner_label.as_deref())
        .map_err(|e| format!("Falha ao preparar pasta LLM Wiki: {e}"))?;

    let mut hermes_env_updated = false;
    let mut hermes_skill_installed_now = false;
    let mut hwiki_unified_now = false;

    if let Some(h_home) = hermes_home.filter(|p| p.is_dir()) {
        if req.link_hermes.unwrap_or(true) {
            let env_path = h_home.join(".env");
            let current_env = if env_path.is_file() {
                fs::read_to_string(&env_path)
                    .map_err(|e| format!("Falha ao ler .env do Hermes: {e}"))?
            } else {
                String::new()
            };
            let updated_env = upsert_dotenv_wiki_path(&current_env, &target_dir);
            if updated_env != current_env.replace("\r\n", "\n") || !env_path.exists() {
                fs::write(&env_path, updated_env.as_bytes())
                    .map_err(|e| format!("Falha ao gravar WIKI_PATH no .env do Hermes: {e}"))?;
                hermes_env_updated = true;
            }
        }

        if req.enable_hermes_skill.unwrap_or(true) {
            let installed_dir = h_home.join("skills").join("research").join("llm-wiki");
            if !installed_dir.join("SKILL.md").is_file() {
                let optional_src = h_home
                    .join("hermes-agent")
                    .join("optional-skills")
                    .join("research")
                    .join("llm-wiki");
                if optional_src.join("SKILL.md").is_file() {
                    hermes_skill_installed_now =
                        copy_dir_recursive_no_overwrite(&optional_src, &installed_dir)?;
                }
            }
        }

        if req.unify_hwiki.unwrap_or(false) {
            let hwiki_json = h_home.join("hwiki.json");
            if hwiki_json.is_file() {
                let raw = fs::read_to_string(&hwiki_json)
                    .map_err(|e| format!("Falha ao ler hwiki.json: {e}"))?;
                if let Ok(mut parsed) = serde_json::from_str::<serde_json::Value>(&raw) {
                    if let Some(obj) = parsed.as_object_mut() {
                        obj.insert(
                            "wiki_path".to_string(),
                            serde_json::Value::String(format_posix_path(&target_dir)),
                        );
                        let mut serialized = serde_json::to_string_pretty(&parsed)
                            .map_err(|e| format!("Falha ao serializar hwiki.json: {e}"))?;
                        serialized.push('\n');
                        fs::write(&hwiki_json, serialized.as_bytes())
                            .map_err(|e| format!("Falha ao atualizar hwiki.json: {e}"))?;
                        hwiki_unified_now = true;
                    }
                }
            }
        }
    }

    let mut config_saved = false;
    if req.save_config.unwrap_or(true) {
        if let Some(cfg_path) = config_file {
            if let Some(parent) = cfg_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let base_toml = if cfg_path.is_file() {
                fs::read_to_string(cfg_path).unwrap_or_else(|_| default_config_template.to_string())
            } else {
                default_config_template.to_string()
            };
            let next_toml = upsert_obsidian_vault_path_in_toml(&base_toml, &target_dir);
            if next_toml != base_toml.replace("\r\n", "\n") || !cfg_path.exists() {
                fs::write(cfg_path, next_toml.as_bytes())
                    .map_err(|e| format!("Falha ao salvar souls_config.toml: {e}"))?;
                config_saved = true;
            }
        }
    }

    let status = inspect_llm_wiki_status(Some(&target_dir), hermes_home);
    Ok(LlmWikiLinkResult {
        report,
        hermes_env_updated,
        hermes_skill_installed_now,
        hwiki_unified_now,
        config_saved,
        status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(prefix: &str) -> Self {
            let unique = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let path = std::env::temp_dir().join(format!("souls_llm_wiki_bridge_{prefix}_{unique}"));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp test dir");
            Self { path }
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn test_upsert_dotenv_wiki_path_preserves_secrets_and_updates_without_duplicate() {
        let initial = "# Hermes secrets\nOPENAI_API_KEY=sk-secret-123\nWIKI_PATH=C:\\Old\\Path\nNOUS_TOKEN=abc\n";
        let updated = upsert_dotenv_wiki_path(
            initial,
            Path::new("C:\\Users\\Alice\\Documents\\Souls Engine\\LLM Wiki"),
        );
        assert!(updated.contains("OPENAI_API_KEY=sk-secret-123"));
        assert!(updated.contains("NOUS_TOKEN=abc"));
        assert!(updated.contains("WIKI_PATH=C:/Users/Alice/Documents/Souls Engine/LLM Wiki"));
        assert!(!updated.contains("C:\\Old\\Path"));
        assert!(!updated.contains("\r\n"));
        assert_eq!(updated.matches("WIKI_PATH=").count(), 1);

        let fresh = upsert_dotenv_wiki_path(
            "GEMINI_KEY=xyz\n",
            Path::new("D:/Wiki/Personal"),
        );
        assert!(fresh.contains("GEMINI_KEY=xyz\nWIKI_PATH=D:/Wiki/Personal\n"));
    }

    #[test]
    fn test_upsert_obsidian_vault_path_in_toml_updates_in_place() {
        let toml = "[general]\nname = \"Souls\"\n[obsidian]\nvault_path = \"C:\\\\Old\"\ncurator_batch_size = 5\n";
        let updated = upsert_obsidian_vault_path_in_toml(
            toml,
            Path::new("C:\\Users\\Alice\\Documents\\Souls Engine\\LLM Wiki"),
        );
        assert!(updated.contains(r#"vault_path = "C:\\Users\\Alice\\Documents\\Souls Engine\\LLM Wiki""#));
        assert!(updated.contains("curator_batch_size = 5"));
        assert_eq!(updated.matches("vault_path =").count(), 1);
    }

    #[test]
    fn test_provision_and_link_llm_wiki_end_to_end_in_tempdir() {
        let tmp = TempDirGuard::new("e2e");
        let wiki_dir = tmp.path.join("Docs").join("Souls Engine").join("LLM Wiki");
        let hermes_home = tmp.path.join("hermes_home");
        let cfg_file = tmp.path.join("data").join("config").join("souls_config.toml");

        fs::create_dir_all(
            hermes_home
                .join("hermes-agent")
                .join("optional-skills")
                .join("research")
                .join("llm-wiki"),
        )
        .unwrap();
        fs::write(
            hermes_home
                .join("hermes-agent")
                .join("optional-skills")
                .join("research")
                .join("llm-wiki")
                .join("SKILL.md"),
            "---\nname: llm-wiki\n---\n",
        )
        .unwrap();
        fs::write(hermes_home.join(".env"), "TOP_SECRET_KEY=do_not_leak\n").unwrap();
        fs::write(
            hermes_home.join("hwiki.json"),
            "{\n  \"wiki_path\": \"C:/divergent/path\"\n}\n",
        )
        .unwrap();

        let res = provision_and_link_llm_wiki(
            None,
            Some(&cfg_file),
            "[general]\nname = \"Souls\"\n",
            Some(&hermes_home),
            LlmWikiProvisionRequest {
                target_path: Some(wiki_dir.to_string_lossy().to_string()),
                owner_label: Some("Usuario Teste".to_string()),
                link_hermes: Some(true),
                enable_hermes_skill: Some(true),
                unify_hwiki: Some(true),
                save_config: Some(true),
            },
        )
        .expect("provision_and_link should succeed");

        assert!(res.hermes_env_updated);
        assert!(res.hermes_skill_installed_now);
        assert!(res.hwiki_unified_now);
        assert!(res.config_saved);
        assert!(res.status.initialized);
        assert!(res.status.hermes_env_wiki_path_matches);
        assert!(res.status.hermes_llm_wiki_skill_installed);
        assert!(!res.status.hwiki_path_diverges);

        assert!(wiki_dir.join("SCHEMA.md").is_file());
        assert!(wiki_dir.join("_schema").join("bases").join("conhecimento.base").is_file());
        assert!(hermes_home
            .join("skills")
            .join("research")
            .join("llm-wiki")
            .join("SKILL.md")
            .is_file());

        // Secrets stay in .env untouched and never appear in the returned result JSON
        let env_after = fs::read_to_string(hermes_home.join(".env")).unwrap();
        assert!(env_after.contains("TOP_SECRET_KEY=do_not_leak"));
        let serialized_res = serde_json::to_string(&res).unwrap();
        assert!(!serialized_res.contains("do_not_leak"));
    }
}
