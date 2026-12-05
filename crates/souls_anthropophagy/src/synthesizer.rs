//! Stage 5: Resumable 5-Block SGR Synthesizer with anti-homogenization guard,
//! Block 3x4 cross-check, and deterministic Block 5 derived scoring.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};

use chrono::Utc;
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};
use souls_protocol::{
    compute_derived_scores, AnthropophagyLlmRequest, AnthropophagySolutionDto, AnthropophagyStage,
    Block3JustificationDto, BurdenLevel, CannibalizationAction, CategoryMacro,
    DegradationBehavior, DisciplineDependency, FitLevel4, LicensePolicyStatus, PipelineStatus,
    PromptOverridesDto, RiskLevel4, Scale5, ScoringWeightsDto, StageExecutionMode,
    StageModelBindingDto, StageModelMatrixDto, StageModelSlot, TemporalStability,
    TerminalClassification,
};

use crate::error::AnthropophagyError;
use crate::ports::{extract_json_object, AnthropophagyLlmPort, StageUsageTotals};
use crate::prompts::synthesizer_block_prompts;
use crate::store::AnthropophagyStore;

const MAX_ATTEMPTS_PER_BLOCK: usize = 3;

/// Detects lazy homogenization in Block 3 (e.g., >= 12/16 axes defaulting to `medium`/`acceptable`/`unknown`,
/// or insufficient discriminating justifications).
pub fn is_block3_homogenized(
    sol: &AnthropophagySolutionDto,
    justifications: &Map<String, Value>,
) -> bool {
    let mut neutral_count = 0usize;
    if matches!(sol.temporal_stability, TemporalStability::Unknown) {
        neutral_count += 1;
    }
    for fit in [
        sol.bare_metal_fit,
        sol.extractability_level,
        sol.runtime_sovereignty_fit,
        sol.local_first_fit,
        sol.operability_level,
    ] {
        if matches!(fit, FitLevel4::Medium | FitLevel4::Unknown) {
            neutral_count += 1;
        }
    }
    for burden in [
        sol.adoptability_friction,
        sol.maintenance_evolution_burden,
    ] {
        if matches!(burden, BurdenLevel::Medium | BurdenLevel::Unknown) {
            neutral_count += 1;
        }
    }
    for scale in [
        sol.sustainability_level,
        sol.observability_recoverability,
        sol.imperfection_tolerance,
    ] {
        if matches!(scale, Scale5::Medium | Scale5::Unknown) {
            neutral_count += 1;
        }
    }
    if matches!(
        sol.degradation_behavior,
        DegradationBehavior::Acceptable | DegradationBehavior::Unknown
    ) {
        neutral_count += 1;
    }
    if matches!(
        sol.discipline_dependency,
        DisciplineDependency::Medium | DisciplineDependency::Unknown
    ) {
        neutral_count += 1;
    }
    for risk in [
        sol.entropy_lockin_risk,
        sol.design_misuse_risk,
        sol.ethics_regulatory_risk,
    ] {
        if matches!(risk, RiskLevel4::Medium | RiskLevel4::Unknown) {
            neutral_count += 1;
        }
    }

    let mut distinct_justifications = HashSet::new();
    for val in justifications.values() {
        if let Some(s) = val.as_str() {
            let trimmed = s.trim();
            if trimmed.len() >= 15 {
                distinct_justifications.insert(trimmed.to_ascii_lowercase());
            }
        }
    }

    neutral_count >= 12 || distinct_justifications.len() < 6
}

/// Optional cooperative cancellation and per-stage budget cap passed from the orchestrator.
#[derive(Debug, Clone, Copy, Default)]
pub struct SynthesizerControl<'a> {
    pub cancel_flag: Option<&'a AtomicBool>,
    pub remaining_budget_usd: Option<f64>,
}

fn check_synth_control(
    control: SynthesizerControl<'_>,
    usage: &StageUsageTotals,
) -> Result<(), AnthropophagyError> {
    if control
        .cancel_flag
        .is_some_and(|flag| flag.load(Ordering::SeqCst))
    {
        return Err(AnthropophagyError::Cancelled);
    }
    if let Some(cap) = control.remaining_budget_usd {
        if cap > 0.0 && usage.cost_usd >= cap {
            return Err(AnthropophagyError::BudgetExceeded {
                spent_usd: usage.cost_usd,
                max_budget_usd: cap,
            });
        }
    }
    Ok(())
}

fn enforce_block5_license_firewall(sol: &mut AnthropophagySolutionDto) {
    if !sol.license_policy_status.blocks_code_absorption() {
        return;
    }

    if sol.terminal_classification.is_code_absorption() {
        sol.terminal_classification = TerminalClassification::AbsorbConcept;
    }
    if sol.cannibalization_action.is_code_absorption() {
        sol.cannibalization_action = CannibalizationAction::Concept;
    }

    let lower_rl = sol.red_line_constraint.to_ascii_lowercase();
    let has_license_notice = lower_rl.contains("copyleft")
        || lower_rl.contains("restrit")
        || lower_rl.contains("propriet")
        || lower_rl.contains("desconhecid")
        || lower_rl.contains("licen");
    if !has_license_notice {
        let suffix = match sol.license_policy_status {
            LicensePolicyStatus::CopyleftViral => {
                "PROIBIDO copiar código por licença copyleft viral (estudo clean-room apenas)."
            }
            LicensePolicyStatus::Restrictive => {
                "PROIBIDO copiar código por licença restritiva/proprietária (estudo clean-room apenas)."
            }
            LicensePolicyStatus::Unknown => {
                "PROIBIDO copiar código por licença desconhecida/ausente (estudo clean-room apenas)."
            }
            LicensePolicyStatus::Permissive => return,
        };
        if sol.red_line_constraint.trim().is_empty() {
            sol.red_line_constraint = format!("NUNCA FAZER {suffix}");
        } else {
            sol.red_line_constraint = format!("{} | {suffix}", sol.red_line_constraint.trim());
        }
    }
}

/// Runs resumable 5-block SGR synthesis for `project_name`, persisting checkpoints after each block.
pub async fn run_synthesizer_for_repo(
    store: &AnthropophagyStore,
    llm: &dyn AnthropophagyLlmPort,
    matrix: &StageModelMatrixDto,
    weights: &ScoringWeightsDto,
    overrides: &PromptOverridesDto,
    project_name: &str,
) -> Result<(AnthropophagySolutionDto, StageUsageTotals), AnthropophagyError> {
    run_synthesizer_for_repo_cancellable(
        store,
        llm,
        matrix,
        weights,
        overrides,
        project_name,
        SynthesizerControl::default(),
    )
    .await
}

/// Runs resumable 5-block SGR synthesis while checking cancellation and FinOps budget between blocks.
pub async fn run_synthesizer_for_repo_cancellable(
    store: &AnthropophagyStore,
    llm: &dyn AnthropophagyLlmPort,
    matrix: &StageModelMatrixDto,
    weights: &ScoringWeightsDto,
    overrides: &PromptOverridesDto,
    project_name: &str,
    control: SynthesizerControl<'_>,
) -> Result<(AnthropophagySolutionDto, StageUsageTotals), AnthropophagyError> {
    store
        .update_repo_status(
            project_name,
            PipelineStatus::Synthesizing,
            None,
            None,
            false,
        )
        .await?;

    match run_synthesizer_inner(store, llm, matrix, weights, overrides, project_name, control).await
    {
        Ok(ok) => Ok(ok),
        Err(err @ (AnthropophagyError::Cancelled | AnthropophagyError::BudgetExceeded { .. })) => {
            let _ = store
                .update_repo_status(
                    project_name,
                    PipelineStatus::Harvested,
                    None,
                    Some(&err.to_string()),
                    false,
                )
                .await;
            Err(err)
        }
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

async fn run_synthesizer_inner(
    store: &AnthropophagyStore,
    llm: &dyn AnthropophagyLlmPort,
    matrix: &StageModelMatrixDto,
    weights: &ScoringWeightsDto,
    overrides: &PromptOverridesDto,
    project_name: &str,
    control: SynthesizerControl<'_>,
) -> Result<(AnthropophagySolutionDto, StageUsageTotals), AnthropophagyError> {
    let dossier = store.get_dossier(project_name, weights).await?;
    let mut sol = dossier.solution;
    let Some(debate) = dossier.debate.as_ref() else {
        return Err(AnthropophagyError::Validation(format!(
            "Missing Stage 4b Swarm debate for '{project_name}'. Run Swarm before Synthesis."
        )));
    };
    let canon_blob = dossier
        .blobs
        .iter()
        .find(|b| b.artifact_type == "blob_10_souls_canon_context")
        .map(|b| b.payload_text.clone())
        .filter(|s| !s.trim().is_empty());

    let narrative_binding = matrix
        .binding_for(StageModelSlot::SynthesizerNarrative)
        .cloned()
        .unwrap_or_else(|| default_synth_binding(StageModelSlot::SynthesizerNarrative));
    let block3_binding = matrix
        .binding_for(StageModelSlot::SynthesizerEnumsBlock3)
        .cloned()
        .unwrap_or_else(|| default_synth_binding(StageModelSlot::SynthesizerEnumsBlock3));

    let base_context = json!({
        "project_name": sol.project_name,
        "repo_url": sol.repo_url,
        "analyzed_version": sol.analyzed_version,
        "spdx_license": sol.spdx_license,
        "stack_base": sol.stack_base,
        "intake_context_note": sol.intake_context_note,
        "user_tags": sol.user_tags,
        "lens_a_product_ux_raw": debate.lens_a_json,
        "lens_b_architecture_raw": debate.lens_b_json,
        "lens_c_operations_raw": debate.lens_c_json,
    });

    let mut usage = StageUsageTotals::default();

    // --- Block 1 ---
    if sol.sgr_checkpoint_block < 1 {
        check_synth_control(control, &usage)?;
        let ctx_str = serde_json::to_string_pretty(&base_context)?;
        let obj = call_sgr_block(
            llm,
            &narrative_binding,
            canon_blob.as_deref(),
            "1",
            overrides,
            &ctx_str,
            &mut usage,
            validate_block_1,
        )
        .await?;
        apply_block_1(&mut sol, &obj);
        sol.sgr_checkpoint_block = 1;
        store.upsert_solution(&sol).await?;
    }

    // --- Block 2A ---
    if sol.sgr_checkpoint_block < 2 {
        check_synth_control(control, &usage)?;
        let ctx = json!({
            "project_name": sol.project_name,
            "base": base_context,
            "executive_verdict": sol.executive_verdict,
            "existing_engine_overlap": sol.existing_engine_overlap,
        });
        let obj = call_sgr_block(
            llm,
            &narrative_binding,
            canon_blob.as_deref(),
            "2a",
            overrides,
            &serde_json::to_string_pretty(&ctx)?,
            &mut usage,
            validate_block_2a,
        )
        .await?;
        apply_block_2a(&mut sol, &obj);
        sol.sgr_checkpoint_block = 2;
        store.upsert_solution(&sol).await?;
    }

    // --- Block 2B ---
    if sol.sgr_checkpoint_block < 3 {
        check_synth_control(control, &usage)?;
        let ctx = json!({
            "project_name": sol.project_name,
            "base": base_context,
            "gold_to_extract": sol.gold_to_extract,
            "transplantable_core": sol.transplantable_core,
        });
        let obj = call_sgr_block(
            llm,
            &narrative_binding,
            canon_blob.as_deref(),
            "2b",
            overrides,
            &serde_json::to_string_pretty(&ctx)?,
            &mut usage,
            validate_block_2b,
        )
        .await?;
        apply_block_2b(&mut sol, &obj);
        sol.sgr_checkpoint_block = 3;
        store.upsert_solution(&sol).await?;
    }

    // --- Block 3 (16 Orthogonal Axes + Anti-Homogenization Fallback) ---
    let mut block3_still_homogenized = false;
    if sol.sgr_checkpoint_block < 4 {
        check_synth_control(control, &usage)?;
        let b3_ctx = json!({
            "project_name": sol.project_name,
            "spdx_license": sol.spdx_license,
            "stack_base": sol.stack_base,
            "executive_verdict": sol.executive_verdict,
            "existing_engine_overlap": sol.existing_engine_overlap,
            "gold_to_extract": sol.gold_to_extract,
            "primary_risk": sol.primary_risk,
            "detected_toxic_deps": sol.detected_toxic_deps,
        });
        let b3_ctx_str = serde_json::to_string_pretty(&b3_ctx)?;
        let (just_map, homogenized) = run_block3_with_anti_homog(
            llm,
            &block3_binding,
            canon_blob.as_deref(),
            overrides,
            &b3_ctx_str,
            &mut sol,
            &mut usage,
        )
        .await?;
        block3_still_homogenized = homogenized;

        store
            .upsert_justifications(&Block3JustificationDto {
                project_name: sol.project_name.clone(),
                block_name: "block_3".to_string(),
                justifications_json: Value::Object(just_map).to_string(),
                created_at: Utc::now().timestamp(),
            })
            .await?;

        sol.sgr_checkpoint_block = 4;
        store.upsert_solution(&sol).await?;
    } else if sol.sgr_checkpoint_block == 4 {
        if let Some(b3_just) = dossier
            .justifications
            .iter()
            .find(|j| j.block_name == "block_3")
        {
            if let Ok(Value::Object(just_map)) =
                serde_json::from_str::<Value>(&b3_just.justifications_json)
            {
                block3_still_homogenized = is_block3_homogenized(&sol, &just_map);
            }
        }
    }

    // --- Block 4 (11 Base Scores + Block 3x4 Cross-Check) ---
    if sol.sgr_checkpoint_block < 5 {
        check_synth_control(control, &usage)?;
        let b4_ctx = json!({
            "project_name": sol.project_name,
            "executive_verdict": sol.executive_verdict,
            "existing_engine_overlap": sol.existing_engine_overlap,
            "terminal_classification": sol.terminal_classification,
            "bare_metal_fit": sol.bare_metal_fit,
            "extractability_level": sol.extractability_level,
            "entropy_lockin_risk": sol.entropy_lockin_risk,
            "primary_risk": sol.primary_risk,
        });
        let b4_obj = call_sgr_block(
            llm,
            &narrative_binding,
            canon_blob.as_deref(),
            "4",
            overrides,
            &serde_json::to_string_pretty(&b4_ctx)?,
            &mut usage,
            validate_block_4,
        )
        .await?;
        apply_block_4(&mut sol, &b4_obj);

        // Cross-check Block 3 vs Block 4 strong signals
        if block3_still_homogenized && has_strong_block4_signals(&sol) {
            check_synth_control(control, &usage)?;
            if let Some(fb_model) = block3_binding.fallback_models.first() {
                let mut fb_binding = block3_binding.clone();
                if fb_model.contains('/') {
                    fb_binding.mode = StageExecutionMode::ExplicitCloud;
                    fb_binding.provider_id = None;
                }
                fb_binding.model_id = Some(fb_model.clone());
                let cross_ctx = json!({
                    "project_name": sol.project_name,
                    "cross_check_warning": "Block 4 assigned strong scores (<=2 or >=8), yet Block 3 axes were overly neutral. Re-evaluate Block 3 decisively.",
                    "scores_block4": sol.base_scores(),
                    "executive_verdict": sol.executive_verdict,
                });
                if let Ok(obj) = call_sgr_block(
                    llm,
                    &fb_binding,
                    canon_blob.as_deref(),
                    "3",
                    overrides,
                    &serde_json::to_string_pretty(&cross_ctx)?,
                    &mut usage,
                    validate_block_3,
                )
                .await
                {
                    let just_map = apply_block_3(&mut sol, &obj);
                    store
                        .upsert_justifications(&Block3JustificationDto {
                            project_name: sol.project_name.clone(),
                            block_name: "block_3".to_string(),
                            justifications_json: Value::Object(just_map).to_string(),
                            created_at: Utc::now().timestamp(),
                        })
                        .await?;
                }
            }
        }
    }

    // --- Block 5 (Deterministic Scoring, SPDX Firewall, Validity & Embargo) ---
    enforce_block5_license_firewall(&mut sol);

    let now = Utc::now().timestamp();
    let derived = compute_derived_scores(&sol.base_scores(), weights);
    sol.apply_derived_scores(&derived);
    sol.valid_from = now;
    sol.valid_to = if matches!(sol.temporal_stability, TemporalStability::Stable) {
        None
    } else {
        Some(now + 180 * 86_400)
    };
    sol.engine_signature = "souls_anthropophagy_v0.9.5".to_string();
    sol.sgr_checkpoint_block = 5;
    sol.analyzed_at = Some(now);
    sol.pipeline_status = PipelineStatus::ReadyForHitlDecision;
    sol.last_completed_stage = Some(AnthropophagyStage::Synthesis);
    sol.last_error = None;

    store.upsert_solution(&sol).await?;

    Ok((sol, usage))
}

async fn run_block3_with_anti_homog(
    llm: &dyn AnthropophagyLlmPort,
    binding: &StageModelBindingDto,
    canon_blob: Option<&str>,
    overrides: &PromptOverridesDto,
    context_str: &str,
    sol: &mut AnthropophagySolutionDto,
    usage: &mut StageUsageTotals,
) -> Result<(Map<String, Value>, bool), AnthropophagyError> {
    let mut candidate_bindings = vec![binding.clone()];
    for fb in &binding.fallback_models {
        let mut alt = binding.clone();
        if fb.contains('/') {
            alt.mode = StageExecutionMode::ExplicitCloud;
            alt.provider_id = None;
        }
        alt.model_id = Some(fb.clone());
        candidate_bindings.push(alt);
    }

    let mut last_just = Map::new();
    for (idx, cand) in candidate_bindings.iter().enumerate() {
        let effective_ctx = if idx == 0 {
            context_str.to_string()
        } else {
            format!("{context_str}\n\nANTI_HOMOGENIZATION_ALERT: Previous pass defaulted too many axes to medium/neutral. Differentiate explicitly with concrete justifications.")
        };
        let obj = call_sgr_block(
            llm,
            cand,
            canon_blob,
            "3",
            overrides,
            &effective_ctx,
            usage,
            validate_block_3,
        )
        .await?;
        let just_map = apply_block_3(sol, &obj);
        last_just = just_map.clone();
        if !is_block3_homogenized(sol, &just_map) {
            return Ok((last_just, false));
        }
    }

    Ok((last_just, true))
}

#[allow(clippy::too_many_arguments)]
async fn call_sgr_block<F>(
    llm: &dyn AnthropophagyLlmPort,
    binding: &StageModelBindingDto,
    canon_blob: Option<&str>,
    block_key: &str,
    overrides: &PromptOverridesDto,
    context_json: &str,
    usage: &mut StageUsageTotals,
    validator: F,
) -> Result<Map<String, Value>, AnthropophagyError>
where
    F: Fn(&Map<String, Value>) -> Result<(), String>,
{
    let mut prev_error: Option<String> = None;

    for attempt in 1..=MAX_ATTEMPTS_PER_BLOCK {
        let (sys, usr) = synthesizer_block_prompts(
            block_key,
            overrides,
            context_json,
            prev_error.as_deref(),
        );
        let req = AnthropophagyLlmRequest {
            slot: binding.slot,
            system_prompt: sys,
            cached_context: canon_blob.map(str::to_string),
            user_prompt: usr,
            json_schema: None,
            json_mode: true,
            binding: binding.clone(),
        };

        let resp = match llm.complete(req).await {
            Ok(r) => r,
            Err(e) => {
                if attempt == MAX_ATTEMPTS_PER_BLOCK {
                    return Err(e);
                }
                prev_error = Some(e.to_string());
                continue;
            }
        };
        usage.add_response(&resp);

        match extract_json_object(&resp.content) {
            Ok(Value::Object(map)) => match validator(&map) {
                Ok(()) => return Ok(map),
                Err(val_err) => {
                    if attempt == MAX_ATTEMPTS_PER_BLOCK {
                        return Err(AnthropophagyError::Validation(format!(
                            "SGR Block {block_key} validation failed: {val_err}"
                        )));
                    }
                    prev_error = Some(val_err);
                }
            },
            Ok(_) => {
                prev_error = Some("Expected top-level JSON object".to_string());
            }
            Err(parse_err) => {
                if attempt == MAX_ATTEMPTS_PER_BLOCK {
                    return Err(parse_err);
                }
                prev_error = Some(parse_err.to_string());
            }
        }
    }

    Err(AnthropophagyError::Llm(format!(
        "SGR Block {block_key} exhausted attempts"
    )))
}

fn validate_block_1(obj: &Map<String, Value>) -> Result<(), String> {
    for req in ["executive_verdict", "swarm_synthesis", "primary_risk"] {
        if get_str(obj, req).is_empty() {
            return Err(format!("Missing non-empty string field '{req}'"));
        }
    }
    Ok(())
}

fn validate_block_2a(obj: &Map<String, Value>) -> Result<(), String> {
    for req in ["gold_to_extract", "transplantable_core"] {
        if get_str(obj, req).is_empty() {
            return Err(format!("Missing non-empty string field '{req}'"));
        }
    }
    Ok(())
}

fn validate_block_2b(obj: &Map<String, Value>) -> Result<(), String> {
    if !obj.contains_key("must_components_architecture") && !obj.contains_key("do_not_absorb") {
        return Err("Missing Block 2B component arrays".to_string());
    }
    Ok(())
}

fn validate_block_3(obj: &Map<String, Value>) -> Result<(), String> {
    let term: TerminalClassification = parse_enum_lossy(obj, "terminal_classification");
    if matches!(term, TerminalClassification::Unknown) {
        return Err("Missing or invalid Block 3 enum 'terminal_classification'".to_string());
    }
    let act: CannibalizationAction = parse_enum_lossy(obj, "cannibalization_action");
    if matches!(act, CannibalizationAction::Unknown) {
        return Err("Missing or invalid Block 3 enum 'cannibalization_action'".to_string());
    }
    let macro_cat: CategoryMacro = parse_enum_lossy(obj, "category_macro");
    if matches!(macro_cat, CategoryMacro::Unknown) {
        return Err("Missing or invalid Block 3 enum 'category_macro'".to_string());
    }
    Ok(())
}

fn validate_block_4(obj: &Map<String, Value>) -> Result<(), String> {
    for req in [
        "score_human_flow_value",
        "score_novelty_delta",
        "score_philosophical_fit",
        "score_bare_metal_fit",
        "score_architectural_extractability",
        "score_operability",
        "score_runtime_sovereignty",
        "score_model_logic_value",
        "score_ethics_safety",
        "score_creep_risk",
        "score_intrinsic_risk",
    ] {
        let Some(raw) = obj.get(req) else {
            return Err(format!("Missing Block 4 integer score '{req}'"));
        };
        if parse_score_value_0_10(raw).is_none() {
            return Err(format!(
                "Block 4 score '{req}' must be numeric in 0..=10"
            ));
        }
    }
    Ok(())
}

fn apply_block_1(sol: &mut AnthropophagySolutionDto, obj: &Map<String, Value>) {
    let assign_if_nonempty = |target: &mut String, key: &str| {
        let v = get_str(obj, key);
        if !v.is_empty() {
            *target = v;
        }
    };
    assign_if_nonempty(&mut sol.declared_description, "declared_description");
    assign_if_nonempty(&mut sol.original_proposal_summary, "original_proposal_summary");
    assign_if_nonempty(&mut sol.lens_a_product_ux, "lens_a_product_ux");
    assign_if_nonempty(&mut sol.lens_b_architecture, "lens_b_architecture");
    assign_if_nonempty(&mut sol.lens_c_operations, "lens_c_operations");
    assign_if_nonempty(&mut sol.swarm_synthesis, "swarm_synthesis");
    assign_if_nonempty(&mut sol.existing_engine_overlap, "existing_engine_overlap");
    assign_if_nonempty(&mut sol.decision_rationale, "decision_rationale");
    assign_if_nonempty(&mut sol.executive_verdict, "executive_verdict");
    assign_if_nonempty(&mut sol.primary_risk, "primary_risk");
    assign_if_nonempty(&mut sol.red_line_constraint, "red_line_constraint");
    if !sol.red_line_constraint.is_empty()
        && !sol
            .red_line_constraint
            .to_ascii_uppercase()
            .starts_with("NUNCA FAZER")
    {
        sol.red_line_constraint = format!("NUNCA FAZER {}", sol.red_line_constraint);
    }
    assign_if_nonempty(&mut sol.observations, "observations");
    assign_if_nonempty(&mut sol.where_ai_should_not_enter, "where_ai_should_not_enter");
    if !sol.where_ai_should_not_enter.is_empty()
        && !sol
            .where_ai_should_not_enter
            .to_ascii_uppercase()
            .starts_with("PROIBIDO")
    {
        sol.where_ai_should_not_enter = format!("PROIBIDO {}", sol.where_ai_should_not_enter);
    }
}

fn apply_block_2a(sol: &mut AnthropophagySolutionDto, obj: &Map<String, Value>) {
    let bullets = get_str_vec(obj, "optimistic_cannibalization_bullets");
    if !bullets.is_empty() {
        sol.optimistic_cannibalization_bullets = bullets;
    }
    sol.gold_to_extract = get_str(obj, "gold_to_extract");
    sol.deep_pattern = get_str(obj, "deep_pattern");
    sol.transplantable_core = get_str(obj, "transplantable_core");
    sol.logic_math_heuristic = get_str(obj, "logic_math_heuristic");
    sol.real_structural_problem = get_str(obj, "real_structural_problem");
    sol.technical_nuance = get_str(obj, "technical_nuance");
    sol.integration_exact_role = get_str(obj, "integration_exact_role");
}

fn apply_block_2b(sol: &mut AnthropophagySolutionDto, obj: &Map<String, Value>) {
    sol.must_components_product_ux = get_str_vec(obj, "must_components_product_ux");
    sol.must_components_architecture = get_str_vec(obj, "must_components_architecture");
    sol.must_components_operations = get_str_vec(obj, "must_components_operations");
    sol.detected_toxic_deps = get_str_vec(obj, "detected_toxic_deps");
    sol.do_not_absorb = get_str_vec(obj, "do_not_absorb");
}

fn apply_block_3(
    sol: &mut AnthropophagySolutionDto,
    obj: &Map<String, Value>,
) -> Map<String, Value> {
    sol.terminal_classification = parse_enum_lossy(obj, "terminal_classification");
    sol.cannibalization_action = parse_enum_lossy(obj, "cannibalization_action");
    sol.category_macro = parse_enum_lossy(obj, "category_macro");
    let sub = get_str(obj, "category_sub");
    if !sub.is_empty() {
        sol.category_sub = sub;
    }
    sol.extraction_horizon = parse_enum_lossy(obj, "extraction_horizon");
    sol.integration_type = parse_enum_lossy(obj, "integration_type");
    sol.capability_nature_primary = parse_enum_lossy(obj, "capability_nature_primary");
    sol.architectural_topology = parse_enum_lossy(obj, "architectural_topology");
    sol.landing_vectors = parse_enum_vec(obj, "landing_vectors");
    sol.target_crates = parse_enum_vec(obj, "target_crates");

    sol.temporal_stability = parse_enum_lossy(obj, "temporal_stability");
    sol.bare_metal_fit = parse_enum_lossy(obj, "bare_metal_fit");
    sol.extractability_level = parse_enum_lossy(obj, "extractability_level");
    sol.runtime_sovereignty_fit = parse_enum_lossy(obj, "runtime_sovereignty_fit");
    sol.local_first_fit = parse_enum_lossy(obj, "local_first_fit");
    sol.operability_level = parse_enum_lossy(obj, "operability_level");
    sol.adoptability_friction = parse_enum_lossy(obj, "adoptability_friction");
    sol.sustainability_level = parse_enum_lossy(obj, "sustainability_level");
    sol.maintenance_evolution_burden = parse_enum_lossy(obj, "maintenance_evolution_burden");
    sol.observability_recoverability = parse_enum_lossy(obj, "observability_recoverability");
    sol.degradation_behavior = parse_enum_lossy(obj, "degradation_behavior");
    sol.imperfection_tolerance = parse_enum_lossy(obj, "imperfection_tolerance");
    sol.discipline_dependency = parse_enum_lossy(obj, "discipline_dependency");
    sol.entropy_lockin_risk = parse_enum_lossy(obj, "entropy_lockin_risk");
    sol.design_misuse_risk = parse_enum_lossy(obj, "design_misuse_risk");
    sol.ethics_regulatory_risk = parse_enum_lossy(obj, "ethics_regulatory_risk");

    obj.get("justifications")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn apply_block_4(sol: &mut AnthropophagySolutionDto, obj: &Map<String, Value>) {
    sol.score_human_flow_value = get_score_u8(obj, "score_human_flow_value");
    sol.score_novelty_delta = get_score_u8(obj, "score_novelty_delta");
    sol.score_philosophical_fit = get_score_u8(obj, "score_philosophical_fit");
    sol.score_bare_metal_fit = get_score_u8(obj, "score_bare_metal_fit");
    sol.score_architectural_extractability =
        get_score_u8(obj, "score_architectural_extractability");
    sol.score_operability = get_score_u8(obj, "score_operability");
    sol.score_runtime_sovereignty = get_score_u8(obj, "score_runtime_sovereignty");
    sol.score_model_logic_value = get_score_u8(obj, "score_model_logic_value");
    sol.score_ethics_safety = get_score_u8(obj, "score_ethics_safety");
    sol.score_creep_risk = get_score_u8(obj, "score_creep_risk");
    sol.score_intrinsic_risk = get_score_u8(obj, "score_intrinsic_risk");
}

fn has_strong_block4_signals(sol: &AnthropophagySolutionDto) -> bool {
    let all = [
        sol.score_human_flow_value,
        sol.score_novelty_delta,
        sol.score_philosophical_fit,
        sol.score_bare_metal_fit,
        sol.score_architectural_extractability,
        sol.score_operability,
        sol.score_runtime_sovereignty,
        sol.score_model_logic_value,
        sol.score_ethics_safety,
        sol.score_creep_risk,
        sol.score_intrinsic_risk,
    ];
    all.iter().filter(|&&v| v <= 2 || v >= 8).count() >= 2
}

fn get_str(obj: &Map<String, Value>, key: &str) -> String {
    obj.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn get_str_vec(obj: &Map<String, Value>, key: &str) -> Vec<String> {
    obj.get(key)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .take(8)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_score_value_0_10(v: &Value) -> Option<u8> {
    if let Some(u) = v.as_u64() {
        return Some(u.min(10) as u8);
    }
    if let Some(i) = v.as_i64() {
        return Some(i.clamp(0, 10) as u8);
    }
    if let Some(f) = v.as_f64().filter(|f| f.is_finite()) {
        return Some(f.round().clamp(0.0, 10.0) as u8);
    }
    if let Some(s) = v.as_str() {
        if let Ok(f) = s.trim().parse::<f64>() {
            if f.is_finite() {
                return Some(f.round().clamp(0.0, 10.0) as u8);
            }
        }
    }
    None
}

fn get_score_u8(obj: &Map<String, Value>, key: &str) -> u8 {
    obj.get(key)
        .and_then(parse_score_value_0_10)
        .unwrap_or(0)
}

fn parse_enum_lossy<T: DeserializeOwned + Default>(obj: &Map<String, Value>, key: &str) -> T {
    let Some(val) = obj.get(key) else {
        return T::default();
    };
    if let Ok(parsed) = serde_json::from_value::<T>(val.clone()) {
        return parsed;
    }
    if let Some(s) = val.as_str() {
        let lower = s.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        if let Ok(parsed) = serde_json::from_value::<T>(Value::String(lower)) {
            return parsed;
        }
        let upper = s.trim().to_ascii_uppercase().replace([' ', '-'], "_");
        if let Ok(parsed) = serde_json::from_value::<T>(Value::String(upper)) {
            return parsed;
        }
    }
    T::default()
}

fn parse_enum_vec<T: DeserializeOwned + PartialEq>(obj: &Map<String, Value>, key: &str) -> Vec<T> {
    let Some(arr) = obj.get(key).and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in arr {
        let parsed_opt = serde_json::from_value::<T>(item.clone()).ok().or_else(|| {
            item.as_str().and_then(|s| {
                let lower = s.trim().to_ascii_lowercase().replace([' ', '-'], "_");
                serde_json::from_value::<T>(Value::String(lower)).ok()
            })
        });
        if let Some(parsed) = parsed_opt {
            if !out.contains(&parsed) {
                out.push(parsed);
            }
        }
    }
    out
}

fn default_synth_binding(slot: StageModelSlot) -> StageModelBindingDto {
    StageModelMatrixDto::default()
        .binding_for(slot)
        .cloned()
        .unwrap_or(StageModelBindingDto {
            slot,
            mode: StageExecutionMode::AutoPareto,
            provider_id: None,
            model_id: None,
            fallback_models: Vec::new(),
            temperature: 0.0,
            max_tokens: 4_096,
            timeout_secs: 240,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block5_license_firewall_fails_closed_for_unknown() {
        let mut sol = AnthropophagySolutionDto {
            project_name: "acme/no-license".to_string(),
            license_policy_status: LicensePolicyStatus::Unknown,
            terminal_classification: TerminalClassification::AbsorbPartially,
            cannibalization_action: CannibalizationAction::RustCrateModule,
            ..Default::default()
        };

        enforce_block5_license_firewall(&mut sol);

        assert_eq!(sol.terminal_classification, TerminalClassification::AbsorbConcept);
        assert_eq!(sol.cannibalization_action, CannibalizationAction::Concept);
        assert!(sol.red_line_constraint.to_ascii_lowercase().contains("licen"));
    }
}
