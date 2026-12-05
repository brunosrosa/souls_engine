//! Pure static extractors for Harvester blobs 01, 02, 03, 04 (via `souls_ast`), 05, 07, 09, 11.
//!
//! All extractors operate deterministically with UTF-8 boundary-safe truncation and LF line endings.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::json;
use souls_ast::dehydrate_outline;

use crate::harvester::detect::{ScannedFile, ScannedRepo, StackKind};
use crate::radar::GitHubRadarSnapshot;

fn read_text_lf(file: &ScannedFile) -> Option<String> {
    let bytes = std::fs::read(&file.abs_path).ok()?;
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    Some(text)
}

fn push_bounded_utf8(out: &mut String, chunk: &str, max_bytes: usize) -> bool {
    if out.len() >= max_bytes {
        return false;
    }
    let remaining = max_bytes - out.len();
    if chunk.len() <= remaining {
        out.push_str(chunk);
        return true;
    }
    let mut end = remaining;
    while end > 0 && !chunk.is_char_boundary(end) {
        end -= 1;
    }
    out.push_str(&chunk[..end]);
    out.push_str("\n... [TRUNCATED AT CAP]\n");
    false
}

/// `blob_01_promessa_readme`: README and primary documentation files (cap 80 KB).
pub fn extract_blob_01_readme(repo: &ScannedRepo) -> String {
    const CAP: usize = 80 * 1024;
    let mut out = String::new();
    let mut candidates: Vec<&ScannedFile> = repo
        .clean_files
        .iter()
        .filter(|f| {
            let lower = f.rel_path.to_ascii_lowercase();
            lower.starts_with("readme")
                || lower.ends_with("/readme.md")
                || lower == "architecture.md"
                || lower == "design.md"
                || lower.starts_with("docs/readme")
        })
        .collect();
    candidates.sort_by_key(|f| (f.rel_path.matches('/').count(), f.rel_path.len()));

    for f in candidates {
        let Some(text) = read_text_lf(f) else {
            continue;
        };
        let section = format!("=== FILE: {} ===\n{}\n\n", f.rel_path, text.trim());
        if !push_bounded_utf8(&mut out, &section, CAP) {
            break;
        }
    }

    if out.trim().is_empty() {
        format!(
            "# Repository `{}`\n\nNo README or primary markdown documentation found among {} clean files.\n",
            repo.root.display(),
            repo.clean_files.len()
        )
    } else {
        out
    }
}

/// `blob_02_dependency_manifest`: Dependency manifests and license files + inferred SPDX hint.
pub fn extract_blob_02_manifests(repo: &ScannedRepo) -> (String, Option<String>) {
    const CAP: usize = 120 * 1024;
    let mut out = String::new();
    let mut inferred_spdx: Option<String> = None;

    let manifest_names = [
        "cargo.toml",
        "package.json",
        "pyproject.toml",
        "requirements.txt",
        "go.mod",
        "mix.exs",
        "cmakelists.txt",
        "license",
        "license.md",
        "license.txt",
        "copying",
    ];

    for f in &repo.clean_files {
        let fname = f
            .rel_path
            .rsplit('/')
            .next()
            .unwrap_or(&f.rel_path)
            .to_ascii_lowercase();
        let is_manifest = manifest_names.iter().any(|m| fname == *m)
            || fname.ends_with(".csproj")
            || fname.ends_with(".gemspec");
        if !is_manifest {
            continue;
        }
        let Some(text) = read_text_lf(f) else {
            continue;
        };
        if inferred_spdx.is_none() {
            inferred_spdx = infer_spdx_from_manifest(&fname, &text);
        }
        let section = format!("=== MANIFEST: {} ===\n{}\n\n", f.rel_path, text.trim());
        if !push_bounded_utf8(&mut out, &section, CAP) {
            break;
        }
    }

    if out.trim().is_empty() {
        out = format!(
            "[package]\nname = \"unknown\"\n# Detected stacks: {:?}\n",
            repo.stack_names
        );
    }

    (out, inferred_spdx)
}

fn infer_spdx_from_manifest(fname: &str, text: &str) -> Option<String> {
    if fname == "cargo.toml" || fname == "pyproject.toml" {
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("license") {
                if let Some((_, val)) = rest.split_once('=') {
                    let cleaned = val.trim().trim_matches(['"', '\'']).trim();
                    if !cleaned.is_empty() {
                        return Some(cleaned.to_string());
                    }
                }
            }
        }
    } else if fname == "package.json" {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
            if let Some(lic) = v.get("license").and_then(|x| x.as_str()) {
                if !lic.trim().is_empty() {
                    return Some(lic.trim().to_string());
                }
            }
        }
    } else if fname.starts_with("license") || fname.starts_with("copying") {
        let head: String = text.chars().take(600).collect();
        let head_upper = head.to_ascii_uppercase();
        if head_upper.contains("MIT LICENSE")
            || head_upper.contains("PERMISSION IS HEREBY GRANTED, FREE OF CHARGE")
        {
            return Some("MIT".to_string());
        }
        if head_upper.contains("APACHE LICENSE") && head_upper.contains("VERSION 2.0") {
            return Some("Apache-2.0".to_string());
        }
        if head_upper.contains("GNU AFFERO GENERAL PUBLIC LICENSE") {
            return Some("AGPL-3.0".to_string());
        }
        if head_upper.contains("GNU GENERAL PUBLIC LICENSE") {
            return Some("GPL-3.0".to_string());
        }
    }
    None
}

/// `blob_03_test_intent`: Static test discovery across test suites without executing runners (cap 150 KB).
pub fn extract_blob_03_test_intent(repo: &ScannedRepo) -> String {
    const CAP: usize = 150 * 1024;
    static TEST_RE: OnceLock<Option<Regex>> = OnceLock::new();
    let Some(re) = TEST_RE
        .get_or_init(|| {
            Regex::new(
                r"(?m)^(?:\s*#\[(?:tokio::)?test\]|\s*(?:pub\s+)?(?:async\s+)?fn\s+test_\w+|\s*(?:async\s+)?def\s+test_\w+|\s*(?:describe|it|test)\s*\(|\s*func\s+Test\w+)",
            )
            .ok()
        })
        .as_ref()
    else {
        return String::new();
    };

    let mut out = String::new();
    for f in &repo.clean_files {
        let lower = f.rel_path.to_ascii_lowercase();
        let in_noise_dir = lower.starts_with("docs/")
            || lower.contains("/docs/")
            || lower.starts_with("examples/")
            || lower.contains("/examples/")
            || lower.starts_with("mocks/")
            || lower.contains("/mocks/")
            || lower.starts_with("__mocks__/")
            || lower.contains("/__mocks__/")
            || lower.starts_with("fixtures/")
            || lower.contains("/fixtures/")
            || lower.starts_with("__fixtures__/")
            || lower.contains("/__fixtures__/")
            || lower.starts_with("e2e/")
            || lower.contains("/e2e/")
            || lower.starts_with("snapshots/")
            || lower.contains("/snapshots/")
            || lower.starts_with("__snapshots__/")
            || lower.contains("/__snapshots__/")
            || lower.starts_with("vendor/")
            || lower.contains("/vendor/")
            || lower.starts_with("node_modules/")
            || lower.contains("/node_modules/");
        if in_noise_dir {
            continue;
        }
        let looks_like_test = lower.contains("test")
            || lower.contains("spec")
            || matches!(f.extension.as_str(), "rs" | "py" | "ts" | "tsx" | "js" | "go");
        if !looks_like_test {
            continue;
        }
        let Some(text) = read_text_lf(f) else {
            continue;
        };

        let mut file_hits = Vec::new();
        let lines: Vec<&str> = text.lines().collect();
        for (idx, line) in lines.iter().enumerate() {
            if re.is_match(line) {
                let mut snippet = line.trim().to_string();
                if snippet.starts_with("#[") {
                    if let Some(next_line) = lines.get(idx + 1) {
                        snippet.push(' ');
                        snippet.push_str(next_line.trim());
                    }
                }
                file_hits.push(format!("L{}: {}", idx + 1, snippet));
            }
        }
        if !file_hits.is_empty() {
            let section = format!("=== TESTS: {} ===\n{}\n\n", f.rel_path, file_hits.join("\n"));
            if !push_bounded_utf8(&mut out, &section, CAP) {
                break;
            }
        }
    }

    if out.trim().is_empty() {
        "// No explicit test declarations discovered statically.\n".to_string()
    } else {
        out
    }
}

/// `blob_04_repo_outline`: Dehydrated AST signatures via `souls_ast::dehydrate_outline` (cap 250 KB).
pub fn extract_blob_04_repo_outline(repo: &ScannedRepo) -> String {
    const CAP: usize = 250 * 1024;
    let mut out = String::new();

    for f in &repo.clean_files {
        let Some(lang) = ast_lang_for_ext(&f.extension) else {
            continue;
        };
        let Some(text) = read_text_lf(f) else {
            continue;
        };
        let outline = dehydrate_outline(&text, lang, false);
        let body = if outline.outline_text.trim().is_empty() {
            fallback_signature_lines(&text)
        } else {
            outline.outline_text
        };
        if body.trim().is_empty() {
            continue;
        }
        let section = format!(
            "=== FILE: {} (lang={}, saved={:.1}%) ===\n{}\n\n",
            f.rel_path,
            lang,
            outline.saved_tokens_pct,
            body.trim()
        );
        if !push_bounded_utf8(&mut out, &section, CAP) {
            break;
        }
    }

    if out.trim().is_empty() {
        "// No parseable source code outlines extracted.\n".to_string()
    } else {
        out
    }
}

fn ast_lang_for_ext(ext: &str) -> Option<&'static str> {
    match ext {
        "rs" => Some("rust"),
        "py" => Some("python"),
        "ts" | "tsx" => Some("typescript"),
        "js" | "jsx" | "mjs" | "cjs" => Some("javascript"),
        "go" => Some("go"),
        _ => None,
    }
}

fn fallback_signature_lines(text: &str) -> String {
    text.lines()
        .filter(|l| {
            let t = l.trim();
            t.starts_with("pub ")
                || t.starts_with("fn ")
                || t.starts_with("struct ")
                || t.starts_with("enum ")
                || t.starts_with("trait ")
                || t.starts_with("class ")
                || t.starts_with("def ")
                || t.starts_with("export ")
                || t.starts_with("interface ")
                || t.starts_with("func ")
                || t.starts_with("type ")
        })
        .take(60)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `blob_05_architecture_map`: Directory tree, module import graph, and `repo_kind` (cap 120 KB).
pub fn extract_blob_05_architecture_map(repo: &ScannedRepo) -> String {
    const CAP: usize = 120 * 1024;
    let mut out = format!(
        "# Architecture Map\nrepo_kind: {:?}\nstacks: {:?}\ntotal_files_seen: {}\nclean_files: {}\n\n## Directory & File Tree\n",
        repo.repo_kind,
        repo.stack_names,
        repo.total_files_seen,
        repo.clean_files.len()
    );

    for f in repo.clean_files.iter().take(400) {
        let line = format!("- {} ({} B)\n", f.rel_path, f.byte_size);
        if !push_bounded_utf8(&mut out, &line, CAP) {
            return out;
        }
    }

    let _ = push_bounded_utf8(&mut out, "\n## Cross-Module Imports & Edges\n", CAP);
    for f in &repo.clean_files {
        if ast_lang_for_ext(&f.extension).is_none() {
            continue;
        }
        let Some(text) = read_text_lf(f) else {
            continue;
        };
        let imports: Vec<String> = text
            .lines()
            .map(str::trim)
            .filter(|l| {
                l.starts_with("use ")
                    || l.starts_with("mod ")
                    || l.starts_with("import ")
                    || l.starts_with("from ")
                    || l.contains("require(")
            })
            .take(25)
            .map(|l| format!("{} -> {}", f.rel_path, l))
            .collect();
        if !imports.is_empty() {
            let chunk = format!("{}\n", imports.join("\n"));
            if !push_bounded_utf8(&mut out, &chunk, CAP) {
                break;
            }
        }
    }

    out
}

/// `blob_07_ops_blueprint`: Dockerfiles, CI workflows, Makefiles, and deployment configs (cap 80 KB).
pub fn extract_blob_07_ops_blueprint(repo: &ScannedRepo) -> String {
    const CAP: usize = 80 * 1024;
    let mut out = String::new();

    for f in &repo.clean_files {
        let lower = f.rel_path.to_ascii_lowercase();
        let is_ops = lower.contains("dockerfile")
            || lower.contains("docker-compose")
            || lower.contains(".github/workflows/")
            || lower == "makefile"
            || lower == "justfile"
            || lower.ends_with(".yml") && lower.contains("ci");
        if !is_ops {
            continue;
        }
        let Some(text) = read_text_lf(f) else {
            continue;
        };
        let section = format!("=== OPS: {} ===\n{}\n\n", f.rel_path, text.trim());
        if !push_bounded_utf8(&mut out, &section, CAP) {
            break;
        }
    }

    if out.trim().is_empty() {
        "# No Dockerfile, CI workflow, or Makefile ops blueprints detected.\n".to_string()
    } else {
        out
    }
}

/// `blob_09_community_meta`: Validated JSON community & health telemetry.
pub fn extract_blob_09_community_meta(
    project_name: &str,
    repo_url: &str,
    radar: Option<&GitHubRadarSnapshot>,
) -> String {
    let payload = if let Some(r) = radar {
        json!({
            "project_name": project_name,
            "html_url": repo_url,
            "stargazers_count": r.stars_count,
            "forks_count": r.forks_count,
            "open_issues_count": r.open_issues_count,
            "spdx_license": r.spdx_license,
            "default_branch": r.default_branch,
            "latest_online_version": r.latest_online_version,
            "archived": r.archived,
            "pushed_at": r.pushed_at,
            "description": r.description,
        })
    } else {
        json!({
            "project_name": project_name,
            "html_url": repo_url,
            "stargazers_count": 0,
            "forks_count": 0,
            "open_issues_count": 0,
            "spdx_license": "",
            "default_branch": "main",
            "archived": false,
            "pushed_at": ""
        })
    };
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}

/// `blob_11_ux_contracts`: Frontend component props/events or `"backend_only_blob"` (cap 120 KB).
pub fn extract_blob_11_ux_contracts(repo: &ScannedRepo) -> String {
    const CAP: usize = 120 * 1024;
    let has_frontend = repo.stacks.contains(&StackKind::NodeJs)
        || repo.clean_files.iter().any(|f| {
            matches!(
                f.extension.as_str(),
                "tsx" | "jsx" | "svelte" | "vue" | "html" | "css"
            )
        });

    if !has_frontend {
        return "backend_only_blob".to_string();
    }

    let mut out = String::new();
    let mut seen_lines = BTreeSet::new();
    for f in &repo.clean_files {
        if !matches!(
            f.extension.as_str(),
            "tsx" | "jsx" | "ts" | "svelte" | "vue"
        ) {
            continue;
        }
        let Some(text) = read_text_lf(f) else {
            continue;
        };
        let mut hits = Vec::new();
        for line in text.lines() {
            let t = line.trim();
            if (t.contains("Props")
                || t.contains("defineProps")
                || t.contains("defineEmits")
                || t.starts_with("export function ")
                || t.starts_with("export const ")
                || t.starts_with("interface ")
                || t.contains("$props"))
                && seen_lines.insert(format!("{}:{t}", f.rel_path))
            {
                hits.push(t.to_string());
            }
        }
        if !hits.is_empty() {
            let section = format!("=== UX: {} ===\n{}\n\n", f.rel_path, hits.join("\n"));
            if !push_bounded_utf8(&mut out, &section, CAP) {
                break;
            }
        }
    }

    if out.trim().is_empty() {
        "backend_only_blob".to_string()
    } else {
        out
    }
}
