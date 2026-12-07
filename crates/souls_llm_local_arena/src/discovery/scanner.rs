//! File system scanner for discovered local models across standard directories.

use std::path::{Path, PathBuf};
use tracing::{debug, info};
use crate::domain::model::ModelDescriptor;

/// Standard model search directories on the host machine.
pub fn default_model_directories() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        // 1. Unified Canonical silicon repository (Priority 1)
        let unified_models = PathBuf::from(&user_profile).join("llm_local_models");
        if unified_models.exists() {
            dirs.push(unified_models);
        }

        // 2. LMStudio primary models cache
        let lm_studio = PathBuf::from(&user_profile).join(".lmstudio").join("models");
        if lm_studio.exists() {
            dirs.push(lm_studio);
        }
    }

    // 3. Canonical Souls models folder
    let canonical_models = souls_core::paths::models_dir();
    if canonical_models.exists() {
        dirs.push(canonical_models);
    }

    // Deduplicate directories
    let mut unique_dirs = Vec::new();
    for d in dirs {
        let canonical = d.canonicalize().unwrap_or_else(|_| d.clone());
        if !unique_dirs.iter().any(|existing: &PathBuf| {
            existing.canonicalize().unwrap_or_else(|_| existing.clone()) == canonical
        }) {
            unique_dirs.push(d);
        }
    }

    unique_dirs
}

/// Classifies whether a local `.gguf`/`.onnx` file is a non-generative utility/encoder (`A5`).
/// Keeps VLM generative models (e.g. `Qwen2.5-VL`, `SmolVLM2`) in the main Arena pool
/// while separating encoders (`embed`, `bge-`, `e5-`), rerankers, projectors (`mmproj`),
/// audio utilities (`whisper`, `tts`), and translation utilities (`hy-mt`).
#[must_use]
pub fn is_arena_utility_artifact(path: &Path) -> bool {
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let parent_name = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    for segment in [&file_name, &parent_name] {
        if segment.contains("mmproj")
            || segment.contains("-vision.gguf")
            || segment.contains("hy-mt")
            || segment.contains("hy_mt")
            || segment.contains("multilingual-e5")
        {
            return true;
        }
        if segment
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|tok| {
                matches!(
                    tok,
                    "embed"
                        | "embedding"
                        | "embeddings"
                        | "rerank"
                        | "reranker"
                        | "whisper"
                        | "kokoro"
                        | "piper"
                        | "tts"
                        | "bge"
                        | "nomic"
                        | "minilm"
                )
            })
        {
            return true;
        }
    }
    false
}

/// Recursively scans specified directories for generative `.gguf` and `.onnx` models
/// (excluding utility encoders/rerankers/projectors per `A5`).
pub fn scan_local_models<P: AsRef<Path>>(search_paths: &[P]) -> Vec<ModelDescriptor> {
    scan_models_filtered(search_paths, false)
}

/// Recursively scans specified directories exclusively for utility/encoder models (`A5`).
pub fn scan_utility_models<P: AsRef<Path>>(search_paths: &[P]) -> Vec<ModelDescriptor> {
    scan_models_filtered(search_paths, true)
}

fn scan_models_filtered<P: AsRef<Path>>(search_paths: &[P], only_utilities: bool) -> Vec<ModelDescriptor> {
    let mut descriptors = Vec::new();

    for p in search_paths {
        let root = p.as_ref();
        if !root.exists() {
            continue;
        }
        info!("Scanning directory for local models (utility={}): {:?}", only_utilities, root);
        scan_dir_recursive(root, 0, only_utilities, &mut descriptors);
    }

    // Deduplicate by canonical file path
    let mut unique_descriptors = Vec::new();
    let mut seen_paths = std::collections::HashSet::new();

    for desc in descriptors {
        let canonical_str = desc.file_path.canonicalize()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| desc.file_path.to_string_lossy().to_string());

        if seen_paths.insert(canonical_str) {
            unique_descriptors.push(desc);
        }
    }

    debug!("Total models discovered on host (utility={}): {}", only_utilities, unique_descriptors.len());
    unique_descriptors
}

fn scan_dir_recursive(
    dir: &Path,
    depth: usize,
    only_utilities: bool,
    acc: &mut Vec<ModelDescriptor>,
) {
    const MAX_SCAN_DEPTH: usize = 10;
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if depth < MAX_SCAN_DEPTH {
                scan_dir_recursive(&path, depth + 1, only_utilities, acc);
            }
        } else if meta.is_file() {
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            if ext == "gguf" || ext == "onnx" {
                let filename = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                let is_projector = filename.contains("mmproj") || filename.contains("-vision.gguf");
                if is_projector {
                    continue;
                }
                let is_utility = is_arena_utility_artifact(&path);
                if only_utilities != is_utility {
                    continue;
                }
                let mut desc = ModelDescriptor::from_file(&path);
                crate::discovery::metadata::enrich_with_gguf_metadata(&mut desc);

                // If model_manifest.json exists in the same directory, read authoritative metadata
                let parent = path.parent().unwrap_or(Path::new(""));
                let manifest_path = parent.join("model_manifest.json");
                if manifest_path.exists() {
                    if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                            if let Some(m_id) = val.get("model_id").and_then(|v| v.as_str()) {
                                desc.model_id = m_id.to_string();
                            }
                            if let Some(tier_str) = val.get("tier").and_then(|v| v.as_str()) {
                                if let Some(t) = crate::domain::model::ModelTier::parse(tier_str) {
                                    desc.tier = t;
                                }
                            }
                            if let Some(params) = val.get("parameters").and_then(|v| v.as_str()) {
                                desc.parameters = params.to_string();
                            }
                            if let Some(quant) = val.get("quantization").and_then(|v| v.as_str()) {
                                desc.quant = quant.to_string();
                            }
                            if let Some(has_vis) = val.get("has_mmproj").and_then(|v| v.as_bool()) {
                                desc.has_mmproj = has_vis;
                                if has_vis {
                                    if let Some(mm_name) = val.get("mmproj_filename").and_then(|v| v.as_str()) {
                                        desc.mmproj_path = Some(parent.join(mm_name));
                                    }
                                }
                            }
                            if let Some(drafter_for) = val.get("drafter_for").and_then(|v| v.as_str()) {
                                desc.manifest_drafter_for = Some(drafter_for.to_string());
                            }
                            if let Some(spec_type) = val.get("spec_type").and_then(|v| v.as_str()) {
                                desc.manifest_spec_type = Some(spec_type.to_string());
                            }
                        }
                    }
                } else {
                    // Fallback: Check if matching mmproj sidecar exists in the same directory
                    if let Ok(siblings) = std::fs::read_dir(parent) {
                        for sib in siblings.flatten() {
                            let sib_name = sib.file_name().to_string_lossy().to_lowercase();
                            if sib_name.contains("mmproj") && sib.path().is_file() {
                                desc.has_mmproj = true;
                                desc.mmproj_path = Some(sib.path());
                                break;
                            }
                        }
                    }
                }

                acc.push(desc);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_a5_scanner_separates_utilities_from_generative_and_vlm_models() {
        let dir = tempdir().expect("tempdir");
        std::fs::write(dir.path().join("Qwen3-Embedding-0.6B-Q8_0.gguf"), b"GGUF").unwrap();
        std::fs::write(dir.path().join("Hy-MT2-7B-Q4_K_M.gguf"), b"GGUF").unwrap();
        std::fs::write(dir.path().join("Qwen2.5-VL-3B-Instruct-Q4_K_M.gguf"), b"GGUF").unwrap();
        std::fs::write(dir.path().join("Qwen3-4B-Q4_K_M.gguf"), b"GGUF").unwrap();

        let generative = scan_local_models(&[dir.path()]);
        assert_eq!(generative.len(), 2);
        assert!(generative.iter().any(|m| m.model_id.contains("qwen2-5-vl") || m.file_path.to_string_lossy().contains("VL")));
        assert!(generative.iter().any(|m| m.file_path.to_string_lossy().contains("Qwen3-4B")));

        let utilities = scan_utility_models(&[dir.path()]);
        assert_eq!(utilities.len(), 2);
        assert!(utilities.iter().any(|m| m.file_path.to_string_lossy().contains("Embedding")));
        assert!(utilities.iter().any(|m| m.file_path.to_string_lossy().contains("Hy-MT2")));
    }
}

