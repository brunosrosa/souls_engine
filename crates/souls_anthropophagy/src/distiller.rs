//! Stage 4a: FinOps Blob Distillation (Green/Yellow/Red zones) and 3-Package Assembly.
//!
//! Fixes the legacy `blob_01`/`blob_02` name mismatch so all 10 non-canon blobs receive
//! specialized prompts, while keeping `blob_10_souls_canon_context` intact for prefix caching.

use std::collections::HashMap;

use chrono::Utc;
use souls_protocol::{
    AnthropophagyLlmRequest, AnthropophagyStage, EssenceArtifactDto, PipelineStatus,
    PromptOverridesDto, StageModelBindingDto, StageModelSlot,
};

use crate::error::AnthropophagyError;
use crate::ports::{AnthropophagyLlmPort, StageUsageTotals};
use crate::prompts::distiller_system_prompt;
use crate::store::AnthropophagyStore;

/// Blobs <= 1,800 estimated tokens pass through at $0.00 cost.
pub const GREEN_MAX_TOKENS: usize = 1_800;
/// Blobs between 1,801 and 8,000 estimated tokens undergo single-shot Yellow distillation.
pub const YELLOW_MAX_TOKENS: usize = 8_000;
/// Red zone chunk size (~4.5k tokens) with overlap to preserve context across splits.
pub const RED_CHUNK_CHARS: usize = 18_000;
pub const RED_OVERLAP_CHARS: usize = 600;
const MAX_RED_CHUNKS: usize = 6;

/// Outcome metrics for Stage 4a Distillation & Packaging.
#[derive(Debug, Clone, PartialEq)]
pub struct DistillationOutcome {
    pub essences_count: usize,
    pub packages_assembled: usize,
    pub usage: StageUsageTotals,
}

fn estimate_tokens(text: &str) -> usize {
    (text.len() / 4).max(1)
}

fn essence_name_for_blob(artifact_type: &str) -> String {
    artifact_type.replacen("blob_", "_essence_", 1)
}

fn split_chunks_utf8_safe(text: &str, chunk_bytes: usize, overlap_bytes: usize) -> Vec<String> {
    if text.len() <= chunk_bytes {
        return vec![text.to_string()];
    }
    let mut chunks = Vec::new();
    let mut start = 0usize;
    while start < text.len() {
        let mut end = (start + chunk_bytes).min(text.len());
        while end > start && !text.is_char_boundary(end) {
            end -= 1;
        }
        if end == start {
            break;
        }
        chunks.push(text[start..end].to_string());
        if end >= text.len() {
            break;
        }
        let mut next_start = end.saturating_sub(overlap_bytes);
        while next_start < text.len() && !text.is_char_boundary(next_start) {
            next_start += 1;
        }
        if next_start <= start {
            next_start = end;
        }
        start = next_start;
    }
    chunks
}

/// Executes Stage 4a distillation across the 10 raw blobs and builds Packages A, B, and C.
pub async fn run_distillation_for_repo(
    store: &AnthropophagyStore,
    llm: &dyn AnthropophagyLlmPort,
    binding: &StageModelBindingDto,
    overrides: &PromptOverridesDto,
    project_name: &str,
) -> Result<DistillationOutcome, AnthropophagyError> {
    run_distillation_for_repo_with_options(store, llm, binding, overrides, project_name, false).await
}

/// Executes Stage 4a distillation with optional `force_refresh` to invalidate cached essences.
pub async fn run_distillation_for_repo_with_options(
    store: &AnthropophagyStore,
    llm: &dyn AnthropophagyLlmPort,
    binding: &StageModelBindingDto,
    overrides: &PromptOverridesDto,
    project_name: &str,
    force_refresh: bool,
) -> Result<DistillationOutcome, AnthropophagyError> {
    store
        .update_repo_status(project_name, PipelineStatus::Distilling, None, None, false)
        .await?;

    match run_distillation_inner(store, llm, binding, overrides, project_name, force_refresh).await {
        Ok(out) => Ok(out),
        Err(err) => {
            let _ = store
                .update_repo_status(
                    project_name,
                    PipelineStatus::StageError,
                    None,
                    Some(&err.to_string()),
                    false,
                )
                .await;
            Err(err)
        }
    }
}

async fn run_distillation_inner(
    store: &AnthropophagyStore,
    llm: &dyn AnthropophagyLlmPort,
    binding: &StageModelBindingDto,
    overrides: &PromptOverridesDto,
    project_name: &str,
    force_refresh: bool,
) -> Result<DistillationOutcome, AnthropophagyError> {
    let blobs = store.list_blobs(project_name).await?;
    if blobs.is_empty() {
        return Err(AnthropophagyError::NotFound(format!(
            "No harvested blobs found for '{project_name}'. Run Harvester first."
        )));
    }

    let canon_blob = blobs
        .iter()
        .find(|b| b.artifact_type == "blob_10_souls_canon_context")
        .map(|b| b.payload_text.clone())
        .unwrap_or_default();

    let (repo_kind, intake_note) = store.get_repo_distill_context(project_name).await?;
    let existing_essences: HashMap<String, EssenceArtifactDto> = store
        .list_essences(project_name)
        .await?
        .into_iter()
        .map(|e| (e.essence_name.clone(), e))
        .collect();

    let mut usage = StageUsageTotals::default();
    let mut essences_map: HashMap<String, String> = HashMap::new();
    let now = Utc::now().timestamp();

    for blob in &blobs {
        if blob.artifact_type == "blob_10_souls_canon_context" {
            continue;
        }
        let tokens = estimate_tokens(&blob.payload_text);
        let essence_name = essence_name_for_blob(&blob.artifact_type);

        if !force_refresh {
            if let Some(prev_ess) = existing_essences.get(&essence_name) {
                if prev_ess.distilled_at >= blob.extracted_at
                    && !prev_ess.payload_essence.trim().is_empty()
                {
                    essences_map
                        .insert(blob.artifact_type.clone(), prev_ess.payload_essence.clone());
                    continue;
                }
            }
        }

        let (routing_zone, model_used, payload_essence) = if tokens <= GREEN_MAX_TOKENS {
            ("green".to_string(), "passthrough".to_string(), blob.payload_text.clone())
        } else if tokens <= YELLOW_MAX_TOKENS {
            let sys = distiller_system_prompt(&blob.artifact_type, overrides);
            let req = AnthropophagyLlmRequest {
                slot: StageModelSlot::Distiller,
                system_prompt: sys,
                cached_context: if canon_blob.is_empty() {
                    None
                } else {
                    Some(canon_blob.clone())
                },
                user_prompt: format!("Repository: {project_name}\n\n{}", blob.payload_text),
                json_schema: None,
                json_mode: false,
                binding: binding.clone(),
            };
            let resp = llm.complete(req).await?;
            usage.add_response(&resp);
            ("yellow".to_string(), resp.model_used, resp.content)
        } else {
            let mut chunks =
                split_chunks_utf8_safe(&blob.payload_text, RED_CHUNK_CHARS, RED_OVERLAP_CHARS);
            let truncated_red = chunks.len() > MAX_RED_CHUNKS;
            chunks.truncate(MAX_RED_CHUNKS);
            let total_chunks = chunks.len();
            let sys = distiller_system_prompt(&blob.artifact_type, overrides);
            let mut combined = Vec::with_capacity(total_chunks);
            let mut last_model = String::new();
            for (idx, chunk) in chunks.into_iter().enumerate() {
                let req = AnthropophagyLlmRequest {
                    slot: StageModelSlot::Distiller,
                    system_prompt: sys.clone(),
                    cached_context: if canon_blob.is_empty() {
                        None
                    } else {
                        Some(canon_blob.clone())
                    },
                    user_prompt: format!(
                        "Repository: {project_name} (Chunk {}/{})\n\n{chunk}",
                        idx + 1,
                        total_chunks
                    ),
                    json_schema: None,
                    json_mode: false,
                    binding: binding.clone(),
                };
                let resp = llm.complete(req).await?;
                usage.add_response(&resp);
                last_model = resp.model_used;
                combined.push(format!("### Segment {}\n{}", idx + 1, resp.content.trim()));
            }
            if truncated_red {
                combined.push(format!(
                    "_Nota: conteúdo longo limitado a {MAX_RED_CHUNKS} segmentos principais._"
                ));
            }
            ("red".to_string(), last_model, combined.join("\n\n"))
        };

        let essence_tokens = estimate_tokens(&payload_essence);
        let essence_dto = EssenceArtifactDto {
            repo_id: project_name.to_string(),
            essence_name: essence_name.clone(),
            routing_zone,
            token_count: essence_tokens,
            model_used,
            payload_essence: payload_essence.clone(),
            distilled_at: now,
        };
        store.upsert_essence(&essence_dto).await?;
        essences_map.insert(blob.artifact_type.clone(), payload_essence);
    }

    let note_section = intake_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|n| format!("=== OPERATOR INTAKE CONTEXT NOTE ===\n{n}\n\n"))
        .unwrap_or_default();

    let get_ess = |key: &str| -> &str {
        essences_map
            .get(key)
            .map(String::as_str)
            .unwrap_or("[not available]")
    };

    let package_a = format!(
        "repo_kind: {:?}\n{note_section}=== ESSENCE 01: README & PROMISE ===\n{}\n\n=== ESSENCE 03: TEST INTENT ===\n{}\n\n=== ESSENCE 11: UX CONTRACTS ===\n{}\n",
        repo_kind,
        get_ess("blob_01_promessa_readme"),
        get_ess("blob_03_test_intent"),
        get_ess("blob_11_ux_contracts"),
    );

    let package_b = format!(
        "repo_kind: {:?}\n{note_section}=== ESSENCE 04: AST OUTLINE ===\n{}\n\n=== ESSENCE 05: ARCHITECTURE MAP ===\n{}\n",
        repo_kind,
        get_ess("blob_04_repo_outline"),
        get_ess("blob_05_architecture_map"),
    );

    let package_c = format!(
        "repo_kind: {:?}\n{note_section}=== ESSENCE 02: DEPENDENCY MANIFEST ===\n{}\n\n=== ESSENCE 06: UNSAFE HOTSPOTS ===\n{}\n\n=== ESSENCE 07: OPS BLUEPRINT ===\n{}\n\n=== ESSENCE 08: HEALTH REPORT ===\n{}\n\n=== ESSENCE 09: COMMUNITY META ===\n{}\n",
        repo_kind,
        get_ess("blob_02_dependency_manifest"),
        get_ess("blob_06_unsafe_hotspots"),
        get_ess("blob_07_ops_blueprint"),
        get_ess("blob_08_health_report"),
        get_ess("blob_09_community_meta"),
    );

    store
        .upsert_package(project_name, "A", repo_kind, estimate_tokens(&package_a), &package_a)
        .await?;
    store
        .upsert_package(project_name, "B", repo_kind, estimate_tokens(&package_b), &package_b)
        .await?;
    store
        .upsert_package(project_name, "C", repo_kind, estimate_tokens(&package_c), &package_c)
        .await?;

    store
        .update_repo_status(
            project_name,
            PipelineStatus::Harvested,
            Some(AnthropophagyStage::Distillation),
            None,
            false,
        )
        .await?;

    Ok(DistillationOutcome {
        essences_count: essences_map.len(),
        packages_assembled: 3,
        usage,
    })
}
