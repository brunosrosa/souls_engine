//! Stage 4b: Parallel 3-Lens Dialectical Swarm (`tokio::join!`) with graceful partial degradation.

use chrono::Utc;
use serde_json::json;
use souls_protocol::{
    AnthropophagyLlmRequest, AnthropophagyLlmResponse, AnthropophagyStage, PipelineStatus,
    PromptOverridesDto, StageModelBindingDto, StageModelMatrixDto, StageModelSlot, SwarmDebateDto,
};

use crate::error::AnthropophagyError;
use crate::ports::{extract_json_object, AnthropophagyLlmPort, StageUsageTotals};
use crate::prompts::lens_prompts_for_repo_kind;
use crate::store::AnthropophagyStore;

/// Executes all 3 Swarm lenses in parallel (`ProductUX`, `Architecture`, `Operations`).
///
/// Tolerates 1 or 2 individual lens failures by recording structured error payloads (`phase_status = "partial"`),
/// aborting only if all 3 lenses fail simultaneously.
pub async fn run_swarm_for_repo(
    store: &AnthropophagyStore,
    llm: &dyn AnthropophagyLlmPort,
    matrix: &StageModelMatrixDto,
    overrides: &PromptOverridesDto,
    project_name: &str,
) -> Result<(SwarmDebateDto, StageUsageTotals), AnthropophagyError> {
    store
        .update_repo_status(
            project_name,
            PipelineStatus::SwarmDebating,
            None,
            None,
            false,
        )
        .await?;

    match run_swarm_inner(store, llm, matrix, overrides, project_name).await {
        Ok(res) => Ok(res),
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

async fn run_swarm_inner(
    store: &AnthropophagyStore,
    llm: &dyn AnthropophagyLlmPort,
    matrix: &StageModelMatrixDto,
    overrides: &PromptOverridesDto,
    project_name: &str,
) -> Result<(SwarmDebateDto, StageUsageTotals), AnthropophagyError> {
    let blobs = store.list_blobs(project_name).await?;
    let canon_blob = blobs
        .into_iter()
        .find(|b| b.artifact_type == "blob_10_souls_canon_context")
        .map(|b| b.payload_text)
        .filter(|s| !s.trim().is_empty());

    let opt_pkg_a = store.get_package(project_name, "A").await?;
    let opt_pkg_b = store.get_package(project_name, "B").await?;
    let opt_pkg_c = store.get_package(project_name, "C").await?;
    if opt_pkg_a.is_none() && opt_pkg_b.is_none() && opt_pkg_c.is_none() {
        return Err(AnthropophagyError::NotFound(format!(
            "No distilled packages (A/B/C) found for '{project_name}'. Run Distillation first."
        )));
    }
    let pkg_a = opt_pkg_a.unwrap_or_else(|| "[Package A missing]".to_string());
    let pkg_b = opt_pkg_b.unwrap_or_else(|| "[Package B missing]".to_string());
    let pkg_c = opt_pkg_c.unwrap_or_else(|| "[Package C missing]".to_string());

    let (repo_kind, intake_note) = store.get_repo_distill_context(project_name).await?;

    let binding_a = matrix
        .binding_for(StageModelSlot::LensProductUx)
        .cloned()
        .unwrap_or_else(|| default_lens_binding(StageModelSlot::LensProductUx));
    let binding_b = matrix
        .binding_for(StageModelSlot::LensArchitecture)
        .cloned()
        .unwrap_or_else(|| default_lens_binding(StageModelSlot::LensArchitecture));
    let binding_c = matrix
        .binding_for(StageModelSlot::LensOperations)
        .cloned()
        .unwrap_or_else(|| default_lens_binding(StageModelSlot::LensOperations));

    let (sys_a, usr_a) = lens_prompts_for_repo_kind(
        "product_ux",
        overrides,
        project_name,
        repo_kind,
        intake_note.as_deref(),
        &pkg_a,
    );
    let (sys_b, usr_b) = lens_prompts_for_repo_kind(
        "architecture",
        overrides,
        project_name,
        repo_kind,
        intake_note.as_deref(),
        &pkg_b,
    );
    let (sys_c, usr_c) = lens_prompts_for_repo_kind(
        "operations",
        overrides,
        project_name,
        repo_kind,
        intake_note.as_deref(),
        &pkg_c,
    );

    let req_a = AnthropophagyLlmRequest {
        slot: StageModelSlot::LensProductUx,
        system_prompt: sys_a,
        cached_context: canon_blob.clone(),
        user_prompt: usr_a,
        json_schema: None,
        json_mode: true,
        binding: binding_a,
    };
    let req_b = AnthropophagyLlmRequest {
        slot: StageModelSlot::LensArchitecture,
        system_prompt: sys_b,
        cached_context: canon_blob.clone(),
        user_prompt: usr_b,
        json_schema: None,
        json_mode: true,
        binding: binding_b,
    };
    let req_c = AnthropophagyLlmRequest {
        slot: StageModelSlot::LensOperations,
        system_prompt: sys_c,
        cached_context: canon_blob,
        user_prompt: usr_c,
        json_schema: None,
        json_mode: true,
        binding: binding_c,
    };

    let (res_a, res_b, res_c) = tokio::join!(
        llm.complete(req_a),
        llm.complete(req_b),
        llm.complete(req_c)
    );

    let mut usage = StageUsageTotals::default();
    let mut ok_count = 0usize;

    let (lens_a_json, model_a) = unpack_lens_result(res_a, &mut usage, &mut ok_count);
    let (lens_b_json, model_b) = unpack_lens_result(res_b, &mut usage, &mut ok_count);
    let (lens_c_json, model_c) = unpack_lens_result(res_c, &mut usage, &mut ok_count);

    if ok_count == 0 {
        return Err(AnthropophagyError::Llm(format!(
            "All 3 Swarm lenses failed for '{project_name}': A={lens_a_json}; B={lens_b_json}; C={lens_c_json}"
        )));
    }

    let phase_status = if ok_count == 3 { "ok" } else { "partial" };
    let models_used_json = json!({
        "lens_a": model_a,
        "lens_b": model_b,
        "lens_c": model_c,
    })
    .to_string();

    let debate = SwarmDebateDto {
        repo_id: project_name.to_string(),
        lens_a_json,
        lens_b_json,
        lens_c_json,
        models_used_json,
        phase_status: phase_status.to_string(),
        updated_at: Utc::now().timestamp(),
    };

    store.upsert_debate(&debate).await?;
    store
        .update_repo_status(
            project_name,
            PipelineStatus::Harvested,
            Some(AnthropophagyStage::SwarmDebate),
            None,
            false,
        )
        .await?;

    Ok((debate, usage))
}

fn unpack_lens_result(
    res: Result<AnthropophagyLlmResponse, AnthropophagyError>,
    usage: &mut StageUsageTotals,
    ok_count: &mut usize,
) -> (String, String) {
    match res {
        Ok(resp) => {
            usage.add_response(&resp);
            let trimmed = resp.content.trim();
            if trimmed.is_empty() {
                return (
                    json!({ "error": "Empty LLM lens response" }).to_string(),
                    "failed".to_string(),
                );
            }
            let normalized = match extract_json_object(trimmed) {
                Ok(val) => val.to_string(),
                Err(_) => json!({ "lens_summary": trimmed }).to_string(),
            };
            *ok_count += 1;
            (normalized, resp.model_used)
        }
        Err(e) => (
            json!({ "error": e.to_string() }).to_string(),
            "failed".to_string(),
        ),
    }
}

fn default_lens_binding(slot: StageModelSlot) -> StageModelBindingDto {
    StageModelMatrixDto::default()
        .binding_for(slot)
        .cloned()
        .unwrap_or(StageModelBindingDto {
            slot,
            mode: souls_protocol::StageExecutionMode::AutoPareto,
            provider_id: None,
            model_id: None,
            fallback_models: Vec::new(),
            temperature: 0.0,
            max_tokens: 4_096,
            timeout_secs: 180,
        })
}
