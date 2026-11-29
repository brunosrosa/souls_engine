//! Pure static SAST analysis for `blob_06_unsafe_hotspots` and `blob_08_health_report`.
//!
//! Executes bundled static analyzers (`opengrep`, `biome`, `ruff`, `oxlint`) via bounded
//! `SubprocessGuard`-style processes (`Stdio::null()`, `SCRUB_ENV`, timeout) plus a deterministic
//! in-process Rust scanner. Never executes `cargo clippy` or target repository code.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use souls_protocol::SidecarHealthDto;

use crate::error::AnthropophagyError;
use crate::harvester::detect::{ScannedRepo, StackKind};
use crate::harvester::process::run_bounded_command;

const SIDECAR_NAMES: [&str; 4] = ["opengrep", "biome", "ruff", "oxlint"];
const MAX_SAST_BLOB_BYTES: usize = 120 * 1024;
const MAX_NATIVE_SCAN_FILE_BYTES: u64 = 512 * 1024;

/// Resolves the root folder containing `bin/` and `semgrep/` across dev and installed environments.
pub fn resolve_assets_root(explicit: Option<&Path>) -> PathBuf {
    if let Some(p) = explicit {
        if p.exists() {
            return p.to_path_buf();
        }
    }
    if let Some(env_dir) = std::env::var_os("SOULS_ANTHROPOPHAGY_ASSETS_DIR") {
        let p = PathBuf::from(env_dir);
        if p.exists() {
            return p;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let sub = exe_dir.join("anthropophagy");
            if sub.join("bin").exists() {
                return sub;
            }
            if exe_dir.join("bin").exists() {
                return exe_dir.to_path_buf();
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn resolve_sidecar_binary(assets_root: &Path, name: &str) -> Option<PathBuf> {
    let bin_dir = assets_root.join("bin");
    let candidates = [
        bin_dir.join(format!("{name}-x86_64-pc-windows-msvc.exe")),
        bin_dir.join(format!("{name}.exe")),
        bin_dir.join(name),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

/// Probes the 4 static SAST sidecars (`opengrep`, `biome`, `ruff`, `oxlint`) with `--version`.
pub async fn check_sidecars_health(assets_root: Option<&Path>) -> Vec<SidecarHealthDto> {
    let root = resolve_assets_root(assets_root);
    let mut results = Vec::with_capacity(SIDECAR_NAMES.len());

    for name in SIDECAR_NAMES {
        let Some(bin_path) = resolve_sidecar_binary(&root, name) else {
            results.push(SidecarHealthDto {
                name: name.to_string(),
                available: false,
                resolved_path: None,
                version_banner: None,
            });
            continue;
        };

        let args = vec!["--version".to_string()];
        let probe = run_bounded_command(&bin_path, &args, None, Duration::from_secs(5), true).await;
        match probe {
            Ok(out) if !out.timed_out && out.status_code == Some(0) => {
                let banner = out
                    .stdout
                    .lines()
                    .next()
                    .or_else(|| out.stderr.lines().next())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                results.push(SidecarHealthDto {
                    name: name.to_string(),
                    available: true,
                    resolved_path: Some(bin_path.to_string_lossy().to_string()),
                    version_banner: banner,
                });
            }
            _ => {
                results.push(SidecarHealthDto {
                    name: name.to_string(),
                    available: false,
                    resolved_path: Some(bin_path.to_string_lossy().to_string()),
                    version_banner: None,
                });
            }
        }
    }

    results
}

/// Executes static SAST analysis producing `(blob_06_unsafe_hotspots, blob_08_health_report)`.
pub async fn run_static_sast(
    repo: &ScannedRepo,
    assets_root: Option<&Path>,
    timeout: Duration,
    strict_fail_closed: bool,
) -> Result<(String, String), AnthropophagyError> {
    let root = resolve_assets_root(assets_root);
    let mut security_lines = Vec::new();
    let mut health_lines = Vec::new();

    // 1. Complementary deterministic pure-Rust static scan
    scan_native_static_patterns(repo, &mut security_lines, &mut health_lines);

    // 2. Opengrep (Semgrep YAML rules) if bundled binary & configs exist
    if let Some(opengrep_bin) = resolve_sidecar_binary(&root, "opengrep") {
        let sec_yml = root.join("semgrep").join("blob_06_security.yml");
        if sec_yml.is_file() {
            let findings = run_opengrep_config(
                &opengrep_bin,
                &sec_yml,
                &repo.root,
                timeout,
                strict_fail_closed,
            )
            .await?;
            security_lines.extend(findings);
        }

        let health_yml = root.join("semgrep").join("blob_08_health.yml");
        if health_yml.is_file() {
            let findings = run_opengrep_config(
                &opengrep_bin,
                &health_yml,
                &repo.root,
                timeout,
                strict_fail_closed,
            )
            .await?;
            health_lines.extend(findings);
        }
    } else if strict_fail_closed {
        return Err(AnthropophagyError::Subprocess(
            "Required static SAST sidecar `opengrep` not found".to_string(),
        ));
    }

    // 3. Language-specific static linters (NodeJs -> oxlint + biome, Python -> ruff)
    if repo.stacks.contains(&StackKind::NodeJs) {
        if let Some(oxlint_bin) = resolve_sidecar_binary(&root, "oxlint") {
            let args = vec![
                "--format".to_string(),
                "json".to_string(),
                repo.root.to_string_lossy().to_string(),
            ];
            if let Ok(out) = run_bounded_command(&oxlint_bin, &args, None, timeout, true).await {
                if !out.timed_out {
                    parse_oxlint_json(&out.stdout, &mut health_lines);
                }
            }
        }
        if let Some(biome_bin) = resolve_sidecar_binary(&root, "biome") {
            let args = vec![
                "lint".to_string(),
                "--reporter=json".to_string(),
                repo.root.to_string_lossy().to_string(),
            ];
            if let Ok(out) = run_bounded_command(&biome_bin, &args, None, timeout, true).await {
                if !out.timed_out {
                    parse_biome_json(&out.stdout, &mut health_lines);
                }
            }
        }
    }

    if repo.stacks.contains(&StackKind::Python) {
        if let Some(ruff_bin) = resolve_sidecar_binary(&root, "ruff") {
            let args = vec![
                "check".to_string(),
                "--output-format".to_string(),
                "json".to_string(),
                repo.root.to_string_lossy().to_string(),
            ];
            if let Ok(out) = run_bounded_command(&ruff_bin, &args, None, timeout, true).await {
                if !out.timed_out {
                    parse_ruff_json(&out.stdout, &mut health_lines);
                }
            }
        }
    }

    let domain_tag = if repo.stack_names.is_empty() {
        "generic".to_string()
    } else {
        repo.stack_names.join("+")
    };

    let raw_blob_06 = if security_lines.is_empty() {
        format!("[DOMAIN: {domain_tag}]\nsummary: hotspots=0\nNo critical unsafe or injection hotspots detected statically.\n")
    } else {
        format!(
            "[DOMAIN: {domain_tag}]\nsummary: hotspots={}\n{}\n",
            security_lines.len(),
            security_lines.join("\n")
        )
    };

    let raw_blob_08 = if health_lines.is_empty() {
        format!("[DOMAIN: {domain_tag}]\nsummary: findings=0\nSem divida tecnica detectada.\n")
    } else {
        format!(
            "[DOMAIN: {domain_tag}]\nsummary: findings={}\n{}\n",
            health_lines.len(),
            health_lines.join("\n")
        )
    };

    Ok((
        truncate_sast_utf8(&raw_blob_06, MAX_SAST_BLOB_BYTES),
        truncate_sast_utf8(&raw_blob_08, MAX_SAST_BLOB_BYTES),
    ))
}

fn truncate_sast_utf8(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n... [TRUNCATED AT CAP]\n", &input[..end])
}

async fn run_opengrep_config(
    bin: &Path,
    config_yml: &Path,
    repo_root: &Path,
    timeout: Duration,
    strict_fail_closed: bool,
) -> Result<Vec<String>, AnthropophagyError> {
    let args = vec![
        "scan".to_string(),
        "--config".to_string(),
        config_yml.to_string_lossy().to_string(),
        "--json".to_string(),
        "--no-git-ignore".to_string(),
        "--quiet".to_string(),
        repo_root.to_string_lossy().to_string(),
    ];
    let out = run_bounded_command(bin, &args, None, timeout, true).await?;
    if out.timed_out {
        if strict_fail_closed {
            return Err(AnthropophagyError::Subprocess(format!(
                "opengrep timed out running {}",
                config_yml.display()
            )));
        }
        return Ok(Vec::new());
    }

    let trimmed = out.stdout.trim();
    if trimmed.is_empty() {
        if strict_fail_closed && out.status_code.unwrap_or(0) >= 2 {
            return Err(AnthropophagyError::Subprocess(format!(
                "opengrep failed (code={:?}): {}",
                out.status_code,
                out.stderr.trim()
            )));
        }
        return Ok(Vec::new());
    }

    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return Ok(Vec::new());
    };
    let mut lines = Vec::new();
    if let Some(results) = val.get("results").and_then(|r| r.as_array()) {
        for item in results.iter().take(200) {
            let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("unknown");
            let rel = Path::new(path)
                .strip_prefix(repo_root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| path.replace('\\', "/"));
            let line = item
                .get("start")
                .and_then(|s| s.get("line"))
                .and_then(|v| v.as_u64())
                .unwrap_or(1);
            let check_id = item
                .get("check_id")
                .and_then(|v| v.as_str())
                .unwrap_or("opengrep.rule");
            let severity = item
                .get("extra")
                .and_then(|e| e.get("severity"))
                .and_then(|v| v.as_str())
                .unwrap_or("WARNING");
            let msg = item
                .get("extra")
                .and_then(|e| e.get("message"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .replace('\n', " ");
            lines.push(format!(
                "- [{severity}] [opengrep] {rel}::L{line} ({check_id}): {msg}"
            ));
        }
    }
    Ok(lines)
}

fn parse_oxlint_json(stdout: &str, out_lines: &mut Vec<String>) {
    let Ok(val) = serde_json::from_str::<Value>(stdout.trim()) else {
        return;
    };
    let diagnostics = val
        .get("diagnostics")
        .and_then(|d| d.as_array())
        .or_else(|| val.as_array());
    let Some(arr) = diagnostics else {
        return;
    };
    for item in arr.iter().take(120) {
        let file = item
            .get("filename")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let msg = item
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .replace('\n', " ");
        let code = item
            .get("code")
            .and_then(|v| v.as_str())
            .unwrap_or("oxlint");
        out_lines.push(format!("- [WARNING] [oxlint] {file}::L1 ({code}): {msg}"));
    }
}

fn parse_ruff_json(stdout: &str, out_lines: &mut Vec<String>) {
    let Ok(arr) = serde_json::from_str::<Vec<Value>>(stdout.trim()) else {
        return;
    };
    for item in arr.iter().take(120) {
        let file = item
            .get("filename")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let line = item
            .get("location")
            .and_then(|l| l.get("row"))
            .and_then(|v| v.as_u64())
            .unwrap_or(1);
        let code = item.get("code").and_then(|v| v.as_str()).unwrap_or("ruff");
        let msg = item
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .replace('\n', " ");
        out_lines.push(format!("- [WARNING] [ruff] {file}::L{line} ({code}): {msg}"));
    }
}

fn parse_biome_json(stdout: &str, out_lines: &mut Vec<String>) {
    let Ok(val) = serde_json::from_str::<Value>(stdout.trim()) else {
        return;
    };
    let Some(arr) = val.get("diagnostics").and_then(|d| d.as_array()) else {
        return;
    };
    for item in arr.iter().take(120) {
        let file = item
            .get("location")
            .and_then(|l| l.get("path"))
            .and_then(|p| p.get("file").or(Some(p)))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let code = item
            .get("category")
            .and_then(|v| v.as_str())
            .unwrap_or("biome");
        let msg = item
            .get("description")
            .or_else(|| item.get("message"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .replace('\n', " ");
        out_lines.push(format!("- [WARNING] [biome] {file}::L1 ({code}): {msg}"));
    }
}

fn scan_native_static_patterns(
    repo: &ScannedRepo,
    security_lines: &mut Vec<String>,
    health_lines: &mut Vec<String>,
) {
    for f in &repo.clean_files {
        if f.byte_size > MAX_NATIVE_SCAN_FILE_BYTES {
            continue;
        }
        if !matches!(
            f.extension.as_str(),
            "rs" | "py" | "ts" | "tsx" | "js" | "jsx" | "go" | "c" | "cpp"
        ) {
            continue;
        }
        let Ok(bytes) = std::fs::read(&f.abs_path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        for (idx, line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = line.trim();
            if trimmed.starts_with("//") || trimmed.starts_with('#') {
                continue;
            }
            if trimmed.contains("unsafe {") || trimmed.contains("unsafe fn ") {
                security_lines.push(format!(
                    "- [WARNING] [native_ast] {}::L{line_no} (unsafe-block): Unsafe block/fn requires SAFETY review",
                    f.rel_path
                ));
            }
            if trimmed.contains("eval(")
                || trimmed.contains("exec(")
                || trimmed.contains("child_process")
                || trimmed.contains("subprocess.Popen(")
            {
                security_lines.push(format!(
                    "- [ERROR] [native_ast] {}::L{line_no} (dynamic-exec): Dynamic command/code execution sink",
                    f.rel_path
                ));
            }
            if f.extension == "rs"
                && !f.rel_path.contains("test")
                && (trimmed.contains(".unwrap()") || trimmed.contains("panic!("))
            {
                health_lines.push(format!(
                    "- [INFO] [native_ast] {}::L{line_no} (panic-surface): Non-test unwrap/panic call",
                    f.rel_path
                ));
            }
            if security_lines.len() >= 150 && health_lines.len() >= 150 {
                return;
            }
        }
    }
}
