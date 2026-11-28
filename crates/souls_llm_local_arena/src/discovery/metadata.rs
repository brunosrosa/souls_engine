//! Zero-copy metadata inspection for discovered models using souls_inference_runtime.

use std::path::Path;
use souls_inference_runtime::inspect_gguf_metadata_o1;
use crate::domain::model::ModelDescriptor;

/// Enhances descriptor with zero-copy GGUF header inspection.
pub fn enrich_with_gguf_metadata(desc: &mut ModelDescriptor) {
    let ext = desc.file_path.extension().and_then(|s| s.to_str()).unwrap_or("");
    if ext.to_lowercase() != "gguf" {
        return;
    }

    if let Ok(meta) = inspect_gguf_metadata_o1(&desc.file_path) {
        if meta.context_length > 0 {
            desc.ctx_max = meta.context_length as u32;
        }
        if !meta.architecture.is_empty() && meta.architecture != "unknown" {
            if desc.parameters == "Unknown" {
                desc.parameters = format!("{}-arch", meta.architecture);
            }
            desc.architecture = Some(meta.architecture.clone());
        }
        desc.embedding_length = meta.embedding_length;
        desc.block_count = meta.block_count;
        desc.tokenizer_model = meta.tokenizer_model;
        desc.tokenizer_pre = meta.tokenizer_pre;
        desc.bos_token_id = meta.bos_token_id;
        desc.eos_token_id = meta.eos_token_id;
        desc.vocab_size = meta.vocab_size;
        desc.vocab_fingerprint = meta.vocab_fingerprint;
        desc.target_layers = meta.target_layers;
        desc.has_mtp_heads = meta.has_mtp_heads;
        desc.has_markov_head = meta.has_markov_head;

        if matches!(
            desc.architecture
                .as_deref()
                .map(|a| a.to_ascii_lowercase())
                .as_deref(),
            Some("dflash" | "eagle")
        ) {
            desc.tier = crate::domain::model::ModelTier::Tier4Drafter;
        }
    }
}

/// Helper function to inspect any arbitrary file on disk.
pub fn inspect_model_file<P: AsRef<Path>>(path: P) -> Option<ModelDescriptor> {
    let p = path.as_ref();
    if !p.exists() || !p.is_file() {
        return None;
    }
    let mut desc = ModelDescriptor::from_file(p);
    enrich_with_gguf_metadata(&mut desc);
    Some(desc)
}
