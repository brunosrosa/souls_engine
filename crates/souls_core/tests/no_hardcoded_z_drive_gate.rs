//! Regression gate enforcing `ADR-038` / `AGENTS.md §3`:
//! Production code in cleaned crates must never hardcode `Z:\` or `Z:/` paths.

use std::path::{Path, PathBuf};

/// All 11 canonical workspace crates covered by the zero hardcoded `Z:` gate (`ADR-038`).
const CLEAN_CRATES: &[&str] = &[
    "souls_core",
    "souls_protocol",
    "souls_ast",
    "souls_memory",
    "souls_inference_runtime",
    "souls_model_router",
    "souls_llm_local_arena",
    "souls_llm_cloud_arena",
    "souls_llm_inventory",
    "souls_anthropophagy",
    "souls_server",
];

fn locate_workspace_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for ancestor in manifest_dir.ancestors() {
        let cargo_toml = ancestor.join("Cargo.toml");
        if cargo_toml.exists() {
            if let Ok(txt) = std::fs::read_to_string(&cargo_toml) {
                if txt.contains("[workspace]") {
                    return ancestor.to_path_buf();
                }
            }
        }
    }
    panic!(
        "Failed to locate Cargo workspace root from {}",
        manifest_dir.display()
    );
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// Returns the slice of `line` prior to any line comment `//` outside string literals.
fn strip_trailing_line_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_string = false;
    let mut escaped = false;
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
        } else if b == b'"' {
            in_string = true;
        } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return &line[..i];
        }
        i += 1;
    }

    line
}

#[test]
fn gate_no_hardcoded_z_drive_in_clean_crates_production_code() {
    assert_eq!(
        CLEAN_CRATES.len(),
        11,
        "Gate must cover all 11 canonical crates"
    );
    let ws_root = locate_workspace_root();
    let mut violations = Vec::new();

    for crate_name in CLEAN_CRATES {
        let src_dir = ws_root.join("crates").join(crate_name).join("src");
        assert!(
            src_dir.exists(),
            "Expected crate source directory at {}",
            src_dir.display()
        );

        let mut rs_files = Vec::new();
        collect_rs_files(&src_dir, &mut rs_files);
        rs_files.sort();

        for file_path in rs_files {
            let content = std::fs::read_to_string(&file_path).unwrap_or_else(|e| {
                panic!("Failed to read {}: {e}", file_path.display());
            });

            for (idx, line) in content.lines().enumerate() {
                let trimmed = line.trim();
                if trimmed.starts_with("#[cfg(test)]") {
                    break;
                }
                if trimmed.starts_with("//") {
                    continue;
                }

                let code_part = strip_trailing_line_comment(line);
                let lower = code_part.to_ascii_lowercase();
                if lower.contains("z:\\") || lower.contains("z:/") {
                    let rel = file_path
                        .strip_prefix(&ws_root)
                        .unwrap_or(&file_path)
                        .display()
                        .to_string();
                    violations.push(format!("{}:{}: {}", rel, idx + 1, trimmed));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "Hardcoded Z: drive path(s) found in production code (violates ADR-038):\n{}",
        violations.join("\n")
    );
}
