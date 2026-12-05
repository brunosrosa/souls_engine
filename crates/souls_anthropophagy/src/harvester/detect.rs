//! Stack detection and universal repository file pruning (`scan_repository`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use souls_protocol::RepoKind;

use crate::error::AnthropophagyError;

const MAX_CLEAN_FILES: usize = 5_000;
const MAX_FILE_SIZE_BYTES: u64 = 1_048_576;

const PRUNED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    "vendor",
    ".venv",
    "venv",
    "__pycache__",
    ".next",
    ".nuxt",
    "coverage",
    ".turbo",
    ".cache",
];

/// Layer A — relative path signals identifying skill / prompt collections.
pub const SKILL_SIGNAL_REL: &[&str] = &["skill", "prompt"];
/// Layer A — markdown body signals identifying AI skill / prompt libraries.
pub const SKILL_SIGNAL_CONTENT: &[&str] = &[
    "skills for ai",
    "coding agents",
    "agent skills",
    "prompt library",
];
/// Layer B — weighted scoring rules for SkillLibrary relevance signals.
pub const SCORE_RULES: &[(&str, &str, i32)] = &[
    ("rel", "readme", 5),
    ("rel", "skill", 3),
    ("rel", "prompt", 3),
    ("content", "problems_and_diagnostics", 10),
];

const _: () = {
    const fn const_str_eq(a: &str, b: &str) -> bool {
        let a_bytes = a.as_bytes();
        let b_bytes = b.as_bytes();
        if a_bytes.len() != b_bytes.len() {
            return false;
        }
        let mut i = 0;
        while i < a_bytes.len() {
            if a_bytes[i] != b_bytes[i] {
                return false;
            }
            i += 1;
        }
        true
    }

    const fn has_overlap() -> bool {
        let mut i = 0;
        while i < SKILL_SIGNAL_REL.len() {
            let kw_a = SKILL_SIGNAL_REL[i];
            let mut j = 0;
            while j < SCORE_RULES.len() {
                let (_, kw_b, _) = SCORE_RULES[j];
                if const_str_eq(kw_a, kw_b) {
                    return true;
                }
                j += 1;
            }
            i += 1;
        }
        false
    }

    assert!(
        has_overlap(),
        "SKILL_SIGNAL_REL and SCORE_RULES must share at least one keyword"
    );
};

const LOCK_FILES: &[&str] = &[
    "Cargo.lock",
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "poetry.lock",
    "uv.lock",
    "go.sum",
];

/// Primary language / runtime ecosystems detected in a repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StackKind {
    Rust,
    Python,
    NodeJs,
    Go,
    CCpp,
    Elixir,
    Jvm,
    DotNet,
}

impl StackKind {
    /// Returns the human-readable canonical stack label.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Python => "Python",
            Self::NodeJs => "NodeJS",
            Self::Go => "Go",
            Self::CCpp => "C/C++",
            Self::Elixir => "Elixir",
            Self::Jvm => "JVM",
            Self::DotNet => ".NET",
        }
    }
}

/// Clean file entry retained after universal pruning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedFile {
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub extension: String,
    pub byte_size: u64,
}

/// Summary of repository scan, detected stacks, and classification (`CodeRepo` / `SkillLibrary` / `ContentRepo`).
#[derive(Debug, Clone)]
pub struct ScannedRepo {
    pub root: PathBuf,
    pub stacks: Vec<StackKind>,
    pub stack_names: Vec<String>,
    pub repo_kind: RepoKind,
    pub clean_files: Vec<ScannedFile>,
    pub total_files_seen: usize,
}

/// Walks `root` iteratively in pure Rust, pruning noisy directories/locks and detecting stacks.
pub fn scan_repository(root: &Path) -> Result<ScannedRepo, AnthropophagyError> {
    if !root.exists() {
        return Err(AnthropophagyError::NotFound(format!(
            "Repository directory does not exist: {}",
            root.display()
        )));
    }

    let mut stack_dirs = vec![root.to_path_buf()];
    let mut clean_files = Vec::new();
    let mut total_files_seen = 0usize;
    let mut stack_scores: HashMap<StackKind, usize> = HashMap::new();
    let mut skill_md_count = 0usize;
    let mut skill_path_md_count = 0usize;
    let mut has_skill_content_signal = false;
    let mut md_content_bytes_scanned = 0usize;
    let mut doc_files_count = 0usize;
    let mut code_files_count = 0usize;

    while let Some(dir) = stack_dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        children.sort();

        for path in children {
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();

            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }

            if meta.is_dir() {
                if PRUNED_DIRS.iter().any(|p| p.eq_ignore_ascii_case(file_name)) {
                    continue;
                }
                stack_dirs.push(path);
                continue;
            }

            if !meta.is_file() {
                continue;
            }
            total_files_seen += 1;

            if LOCK_FILES.iter().any(|l| l.eq_ignore_ascii_case(file_name)) {
                continue;
            }

            let byte_size = meta.len();
            if byte_size > MAX_FILE_SIZE_BYTES {
                continue;
            }

            let rel_path = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let extension = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();

            if is_binary_extension(&extension) {
                continue;
            }

            // Root manifest detection (+100 points)
            let is_top_level = !rel_path.contains('/');
            let boost = if is_top_level { 100 } else { 15 };
            match file_name {
                "Cargo.toml" => *stack_scores.entry(StackKind::Rust).or_default() += boost,
                "pyproject.toml" | "requirements.txt" | "setup.py" => {
                    *stack_scores.entry(StackKind::Python).or_default() += boost
                }
                "package.json" | "tsconfig.json" => {
                    *stack_scores.entry(StackKind::NodeJs).or_default() += boost
                }
                "go.mod" => *stack_scores.entry(StackKind::Go).or_default() += boost,
                "CMakeLists.txt" | "meson.build" => {
                    *stack_scores.entry(StackKind::CCpp).or_default() += boost
                }
                "mix.exs" => *stack_scores.entry(StackKind::Elixir).or_default() += boost,
                "pom.xml" | "build.gradle" | "build.gradle.kts" => {
                    *stack_scores.entry(StackKind::Jvm).or_default() += boost
                }
                _ if file_name.ends_with(".csproj") || file_name.ends_with(".sln") => {
                    *stack_scores.entry(StackKind::DotNet).or_default() += boost
                }
                _ => {}
            }

            if file_name.eq_ignore_ascii_case("SKILL.md") {
                skill_md_count += 1;
            }
            if matches!(extension.as_str(), "md" | "mdx") {
                let lower_rel = rel_path.to_ascii_lowercase();
                if SKILL_SIGNAL_REL.iter().any(|kw| lower_rel.contains(kw)) {
                    skill_path_md_count += 1;
                }
                if !has_skill_content_signal && md_content_bytes_scanned < 32 * 1024 {
                    if let Ok(raw) = std::fs::read(&path) {
                        let slice_len = raw.len().min(8 * 1024);
                        md_content_bytes_scanned += slice_len;
                        let snippet = String::from_utf8_lossy(&raw[..slice_len]).to_ascii_lowercase();
                        if SKILL_SIGNAL_CONTENT.iter().any(|kw| snippet.contains(kw)) {
                            has_skill_content_signal = true;
                        }
                    }
                }
            }

            match extension.as_str() {
                "rs" => {
                    *stack_scores.entry(StackKind::Rust).or_default() += 2;
                    code_files_count += 1;
                }
                "py" => {
                    *stack_scores.entry(StackKind::Python).or_default() += 2;
                    code_files_count += 1;
                }
                "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "svelte" | "vue" => {
                    *stack_scores.entry(StackKind::NodeJs).or_default() += 2;
                    code_files_count += 1;
                }
                "go" => {
                    *stack_scores.entry(StackKind::Go).or_default() += 2;
                    code_files_count += 1;
                }
                "c" | "cc" | "cpp" | "cxx" | "h" | "hpp" => {
                    *stack_scores.entry(StackKind::CCpp).or_default() += 2;
                    code_files_count += 1;
                }
                "ex" | "exs" => {
                    *stack_scores.entry(StackKind::Elixir).or_default() += 2;
                    code_files_count += 1;
                }
                "java" | "kt" | "scala" => {
                    *stack_scores.entry(StackKind::Jvm).or_default() += 2;
                    code_files_count += 1;
                }
                "cs" | "fs" => {
                    *stack_scores.entry(StackKind::DotNet).or_default() += 2;
                    code_files_count += 1;
                }
                "md" | "mdx" | "txt" | "rst" => {
                    doc_files_count += 1;
                }
                _ => {}
            }

            if clean_files.len() < MAX_CLEAN_FILES {
                clean_files.push(ScannedFile {
                    rel_path,
                    abs_path: path,
                    extension,
                    byte_size,
                });
            }
        }
    }

    clean_files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));

    let mut ranked_stacks: Vec<(StackKind, usize)> = stack_scores
        .into_iter()
        .filter(|(_, score)| *score >= 4)
        .collect();
    ranked_stacks.sort_by_key(|a| std::cmp::Reverse(a.1));

    let mut seen_stacks = HashSet::new();
    let mut stacks = Vec::new();
    let mut stack_names = Vec::new();
    for (s, _) in ranked_stacks {
        if seen_stacks.insert(s) {
            stack_names.push(s.as_str().to_string());
            stacks.push(s);
        }
    }

    let is_skill_library = (skill_md_count >= 2 && code_files_count <= skill_md_count * 2)
        || (code_files_count <= 2
            && doc_files_count >= 2
            && (skill_path_md_count >= 2 || has_skill_content_signal));

    let repo_kind = if is_skill_library {
        RepoKind::SkillLibrary
    } else if code_files_count == 0 && doc_files_count > 0 {
        RepoKind::ContentRepo
    } else if clean_files.is_empty() {
        RepoKind::Unknown
    } else {
        RepoKind::CodeRepo
    };

    Ok(ScannedRepo {
        root: root.to_path_buf(),
        stacks,
        stack_names,
        repo_kind,
        clean_files,
        total_files_seen,
    })
}

fn is_binary_extension(ext: &str) -> bool {
    matches!(
        ext,
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "ico"
            | "svg"
            | "woff"
            | "woff2"
            | "ttf"
            | "eot"
            | "exe"
            | "dll"
            | "so"
            | "dylib"
            | "a"
            | "lib"
            | "pdb"
            | "wasm"
            | "zip"
            | "tar"
            | "gz"
            | "7z"
            | "pdf"
            | "mp3"
            | "mp4"
            | "wav"
            | "gguf"
            | "onnx"
            | "bin"
    )
}
