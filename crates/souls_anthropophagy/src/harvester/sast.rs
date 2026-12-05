//! Pure static SAST analysis for `blob_06_unsafe_hotspots` and `blob_08_health_report`.
//!
//! Executes bundled static analyzers (`opengrep`, `biome`, `ruff`, `oxlint`) via bounded
//! `SubprocessGuard`-style processes (`Stdio::null()`, `SCRUB_ENV`, timeout) plus a deterministic
//! in-process Rust scanner. Never executes `cargo clippy` or target repository code.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;
use souls_protocol::SidecarHealthDto;

use crate::error::AnthropophagyError;
use crate::harvester::detect::{ScannedRepo, StackKind};
use crate::harvester::process::{run_bounded_command, strip_unc_prefix};

const SIDECAR_NAMES: [&str; 4] = ["opengrep", "biome", "ruff", "oxlint"];
const MAX_SAST_BLOB_BYTES: usize = 120 * 1024;
const MAX_NATIVE_SCAN_FILE_BYTES: u64 = 512 * 1024;

/// Canonical noise/vendor/test/minified exclusions applied to Opengrep static scans.
pub const SEMGREP_SCAN_EXCLUDES: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "vendor",
    "libs",
    "public/libs",
    "tests",
    "__tests__",
    "test",
    "spec",
    "specs",
    "mock",
    "mocks",
    "__mocks__",
    "fixture",
    "fixtures",
    "__fixtures__",
    "snapshot",
    "snapshots",
    "__snapshots__",
    "sample",
    "samples",
    "example",
    "examples",
    "playground",
    "playgrounds",
    "benchmark",
    "bench",
    "benches",
    "benchmarking",
    "generated",
    "test_support",
    "e2e",
    "testutil",
    "docs",
    "documentation",
    "*.generated.*",
    "*.min.js",
    "*.iife.js",
    "*.umd.js",
    "*.min.cjs",
    "*.min.mjs",
    "*.bundle.js",
    "*.pack.js",
    "*.vendor.js",
    "*.spec.*",
    "*.test.*",
    "*test.go",
    "*test.rs",
];

/// Collects all applicable Semgrep/Opengrep security rule files and directories for the detected stacks.
///
/// Includes `blob_06_security.yml`, custom Souls packs (`soda-golden-patterns.yaml`,
/// `soda-toxic-transmutation.yaml`), cross-cutting rules (`generic`, `trailofbits-community`),
/// and stack-specific packs under `semgrep/rules/official-semgrep-rules/`. Never includes `_manifest.json`.
#[must_use]
pub fn collect_security_rule_configs(assets_root: &Path, stacks: &[StackKind]) -> Vec<PathBuf> {
    let semgrep_dir = assets_root.join("semgrep");
    let rules_dir = semgrep_dir.join("rules");
    let official_dir = rules_dir.join("official-semgrep-rules");
    let mut configs = Vec::new();
    let mut seen = HashSet::new();

    let mut push_unique = |p: PathBuf, expect_dir: bool| {
        let valid = if expect_dir { p.is_dir() } else { p.is_file() };
        if valid && seen.insert(p.clone()) {
            configs.push(p);
        }
    };

    push_unique(semgrep_dir.join("blob_06_security.yml"), false);
    push_unique(rules_dir.join("soda-golden-patterns.yaml"), false);
    push_unique(rules_dir.join("soda-toxic-transmutation.yaml"), false);
    push_unique(official_dir.join("generic"), true);
    push_unique(rules_dir.join("trailofbits-community"), true);

    if stacks.is_empty() {
        for sub in ["rust", "python", "javascript", "typescript", "go", "c"] {
            push_unique(official_dir.join(sub), true);
        }
        push_unique(rules_dir.join("local"), true);
    } else {
        for stack in stacks {
            match stack {
                StackKind::Rust => push_unique(official_dir.join("rust"), true),
                StackKind::Python => push_unique(official_dir.join("python"), true),
                StackKind::NodeJs => {
                    push_unique(official_dir.join("javascript"), true);
                    push_unique(official_dir.join("typescript"), true);
                }
                StackKind::Go => push_unique(official_dir.join("go"), true),
                StackKind::CCpp => push_unique(official_dir.join("c"), true),
                StackKind::Elixir => push_unique(rules_dir.join("local"), true),
                StackKind::Jvm | StackKind::DotNet => {}
            }
        }
    }

    configs
}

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

/// Probes the 4 static SAST sidecars (`opengrep`, `biome`, `ruff`, `oxlint`) with `--version` concurrently.
pub async fn check_sidecars_health(assets_root: Option<&Path>) -> Vec<SidecarHealthDto> {
    let root = resolve_assets_root(assets_root);
    let mut handles = Vec::with_capacity(SIDECAR_NAMES.len());

    for name in SIDECAR_NAMES {
        let root_c = root.clone();
        handles.push(tokio::spawn(async move {
            let Some(bin_path) = resolve_sidecar_binary(&root_c, name) else {
                return SidecarHealthDto {
                    name: name.to_string(),
                    available: false,
                    resolved_path: None,
                    version_banner: None,
                };
            };

            let args = vec!["--version".to_string()];
            let probe =
                run_bounded_command(&bin_path, &args, None, Duration::from_secs(15), true).await;
            match probe {
                Ok(out) if !out.timed_out && out.status_code == Some(0) => {
                    let banner = out
                        .stdout
                        .lines()
                        .next()
                        .or_else(|| out.stderr.lines().next())
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty());
                    SidecarHealthDto {
                        name: name.to_string(),
                        available: true,
                        resolved_path: Some(bin_path.to_string_lossy().to_string()),
                        version_banner: banner,
                    }
                }
                _ => SidecarHealthDto {
                    name: name.to_string(),
                    available: false,
                    resolved_path: Some(bin_path.to_string_lossy().to_string()),
                    version_banner: None,
                },
            }
        }));
    }

    let mut results = Vec::with_capacity(SIDECAR_NAMES.len());
    for (idx, h) in handles.into_iter().enumerate() {
        match h.await {
            Ok(dto) => results.push(dto),
            Err(_) => results.push(SidecarHealthDto {
                name: SIDECAR_NAMES[idx].to_string(),
                available: false,
                resolved_path: None,
                version_banner: None,
            }),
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

    // 1. Complementary deterministic pure-Rust static scan offloaded to blocking pool
    let repo_for_native = repo.clone();
    let (native_sec, native_health) = tokio::task::spawn_blocking(move || {
        let mut sec = Vec::new();
        let mut health = Vec::new();
        scan_native_static_patterns(&repo_for_native, &mut sec, &mut health);
        (sec, health)
    })
    .await
    .map_err(|e| AnthropophagyError::Subprocess(format!("Native SAST scan join error: {e}")))?;
    security_lines.extend(native_sec);
    health_lines.extend(native_health);

    // 2. Opengrep (Semgrep YAML rules + custom & official rule packs) if bundled binary & configs exist
    let clean_repo_root = strip_unc_prefix(&repo.root);
    let clean_repo_str = clean_repo_root.to_string_lossy().to_string();
    if let Some(opengrep_bin) = resolve_sidecar_binary(&root, "opengrep") {
        let sec_yml = root.join("semgrep").join("blob_06_security.yml");
        let sec_configs = collect_security_rule_configs(&root, &repo.stacks);
        if !sec_yml.is_file() && strict_fail_closed {
            return Err(AnthropophagyError::Subprocess(format!(
                "Missing required Semgrep rule file: {}",
                sec_yml.display()
            )));
        }
        if !sec_configs.is_empty() {
            let findings = run_opengrep_configs(
                &opengrep_bin,
                &sec_configs,
                &clean_repo_root,
                timeout,
                strict_fail_closed,
                true,
            )
            .await?;
            security_lines.extend(findings);
        }

        let health_yml = root.join("semgrep").join("blob_08_health.yml");
        if health_yml.is_file() {
            let findings = run_opengrep_configs(
                &opengrep_bin,
                &[health_yml],
                &clean_repo_root,
                timeout,
                strict_fail_closed,
                false,
            )
            .await?;
            health_lines.extend(findings);
        } else if strict_fail_closed {
            return Err(AnthropophagyError::Subprocess(format!(
                "Missing required Semgrep rule file: {}",
                health_yml.display()
            )));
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
                clean_repo_str.clone(),
            ];
            match run_bounded_command(&oxlint_bin, &args, None, timeout, true).await {
                Ok(out) if !out.timed_out => {
                    parse_oxlint_json(&out.stdout, &clean_repo_root, &mut health_lines);
                }
                Ok(_) => tracing::warn!("oxlint timed out during static harvest"),
                Err(e) => tracing::warn!("oxlint invocation failed: {e}"),
            }
        }
        if let Some(biome_bin) = resolve_sidecar_binary(&root, "biome") {
            let args = vec![
                "lint".to_string(),
                "--reporter=json".to_string(),
                clean_repo_str.clone(),
            ];
            match run_bounded_command(&biome_bin, &args, None, timeout, true).await {
                Ok(out) if !out.timed_out => {
                    parse_biome_json(&out.stdout, &clean_repo_root, &mut health_lines);
                }
                Ok(_) => tracing::warn!("biome timed out during static harvest"),
                Err(e) => tracing::warn!("biome invocation failed: {e}"),
            }
        }
    }

    if repo.stacks.contains(&StackKind::Python) {
        if let Some(ruff_bin) = resolve_sidecar_binary(&root, "ruff") {
            let args = vec![
                "check".to_string(),
                "--output-format".to_string(),
                "json".to_string(),
                clean_repo_str,
            ];
            match run_bounded_command(&ruff_bin, &args, None, timeout, true).await {
                Ok(out) if !out.timed_out => {
                    parse_ruff_json(&out.stdout, &clean_repo_root, &mut health_lines);
                }
                Ok(_) => tracing::warn!("ruff timed out during static harvest"),
                Err(e) => tracing::warn!("ruff invocation failed: {e}"),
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

async fn run_opengrep_configs(
    bin: &Path,
    configs: &[PathBuf],
    repo_root: &Path,
    timeout: Duration,
    strict_fail_closed: bool,
    is_security: bool,
) -> Result<Vec<String>, AnthropophagyError> {
    if configs.is_empty() {
        return Ok(Vec::new());
    }

    let mut args = vec!["scan".to_string()];
    for cfg in configs {
        args.push("--config".to_string());
        args.push(strip_unc_prefix(cfg).to_string_lossy().to_string());
    }
    args.push("--json".to_string());
    args.push("--jobs".to_string());
    args.push("1".to_string());
    args.push("--disable-version-check".to_string());
    args.push("--allow-rule-timeout-control".to_string());
    args.push("--exclude-minified-files".to_string());
    args.push("--force-exclude".to_string());
    args.push("--quiet".to_string());
    if is_security {
        args.push("--taint-intrafile".to_string());
    }
    for pattern in SEMGREP_SCAN_EXCLUDES {
        args.push(format!("--exclude={pattern}"));
    }
    let clean_root = strip_unc_prefix(repo_root);
    args.push(clean_root.to_string_lossy().to_string());

    let out = run_bounded_command(bin, &args, None, timeout, true).await?;
    if out.timed_out {
        if strict_fail_closed {
            return Err(AnthropophagyError::Subprocess(format!(
                "opengrep timed out running {} config(s)",
                configs.len()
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

    let val = match serde_json::from_str::<Value>(trimmed) {
        Ok(v) => v,
        Err(e) => {
            if strict_fail_closed {
                return Err(AnthropophagyError::Subprocess(format!(
                    "opengrep returned invalid JSON: {e}"
                )));
            }
            tracing::warn!("opengrep returned invalid JSON: {e}");
            return Ok(Vec::new());
        }
    };
    let mut seen = HashSet::new();
    let mut lines = Vec::new();
    if let Some(results) = val.get("results").and_then(|r| r.as_array()) {
        for item in results.iter().take(200) {
            let path = item.get("path").and_then(|v| v.as_str()).unwrap_or("unknown");
            let rel = normalize_rel_path(path, &clean_root);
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
            let formatted = format!("- [{severity}] [opengrep] {rel}::L{line} ({check_id}): {msg}");
            if seen.insert(formatted.clone()) {
                lines.push(formatted);
            }
        }
    }
    Ok(lines)
}

fn normalize_rel_path(raw_path: &str, repo_root: &Path) -> String {
    let clean_raw = raw_path.replace('\\', "/");
    let root_norm = repo_root.to_string_lossy().replace('\\', "/");
    let root_trimmed = root_norm.trim_end_matches('/');
    if !root_trimmed.is_empty() {
        let with_slash = format!("{root_trimmed}/");
        if clean_raw.len() >= with_slash.len()
            && clean_raw[..with_slash.len()].eq_ignore_ascii_case(&with_slash)
        {
            return clean_raw[with_slash.len()..].to_string();
        }
    }
    Path::new(raw_path)
        .strip_prefix(repo_root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or(clean_raw)
}

fn parse_oxlint_json(stdout: &str, repo_root: &Path, out_lines: &mut Vec<String>) {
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
        let raw_file = item
            .get("filename")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let file = normalize_rel_path(raw_file, repo_root);
        let line = item
            .get("labels")
            .and_then(Value::as_array)
            .and_then(|lbls| lbls.first())
            .and_then(|lbl| lbl.get("span"))
            .and_then(|sp| sp.get("line"))
            .and_then(Value::as_u64)
            .or_else(|| item.get("line").and_then(Value::as_u64))
            .unwrap_or(1);
        let msg = item
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .replace('\n', " ");
        let code = item
            .get("code")
            .and_then(|v| v.as_str())
            .unwrap_or("oxlint");
        out_lines.push(format!("- [WARNING] [oxlint] {file}::L{line} ({code}): {msg}"));
    }
}

fn parse_ruff_json(stdout: &str, repo_root: &Path, out_lines: &mut Vec<String>) {
    let Ok(arr) = serde_json::from_str::<Vec<Value>>(stdout.trim()) else {
        return;
    };
    for item in arr.iter().take(120) {
        let raw_file = item
            .get("filename")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let file = normalize_rel_path(raw_file, repo_root);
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

fn parse_biome_json(stdout: &str, repo_root: &Path, out_lines: &mut Vec<String>) {
    let Ok(val) = serde_json::from_str::<Value>(stdout.trim()) else {
        return;
    };
    let Some(arr) = val.get("diagnostics").and_then(|d| d.as_array()) else {
        return;
    };
    for item in arr.iter().take(120) {
        let raw_file = item
            .get("location")
            .and_then(|l| l.get("path"))
            .and_then(|p| p.get("file").or(Some(p)))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let file = normalize_rel_path(raw_file, repo_root);
        let line = item
            .get("location")
            .and_then(|l| l.get("span"))
            .and_then(|sp| sp.get("start"))
            .and_then(|st| st.get("line"))
            .and_then(Value::as_u64)
            .or_else(|| {
                item.get("location")
                    .and_then(|l| l.get("line"))
                    .and_then(Value::as_u64)
            })
            .unwrap_or(1);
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
        out_lines.push(format!("- [WARNING] [biome] {file}::L{line} ({code}): {msg}"));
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
            if security_lines.len() < 150
                && (trimmed.contains("unsafe {") || trimmed.contains("unsafe fn "))
            {
                security_lines.push(format!(
                    "- [WARNING] [native_ast] {}::L{line_no} (unsafe-block): Unsafe block/fn requires SAFETY review",
                    f.rel_path
                ));
            }
            if security_lines.len() < 150
                && (trimmed.contains("eval(")
                    || trimmed.contains("exec(")
                    || trimmed.contains("child_process")
                    || trimmed.contains("subprocess.Popen("))
            {
                security_lines.push(format!(
                    "- [ERROR] [native_ast] {}::L{line_no} (dynamic-exec): Dynamic command/code execution sink",
                    f.rel_path
                ));
            }
            if health_lines.len() < 150
                && f.extension == "rs"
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
