//! MCP Tool Implementations for Souls Anthropophagy (`v0.9.5`).
//!
//! Exposes 5 canonical Progressive-Disclosure tools (`is_level_0: false`):
//! - `anthropophagy_enqueue`
//! - `anthropophagy_query`
//! - `anthropophagy_get_dossier`
//! - `anthropophagy_run_stage`
//! - `anthropophagy_promote_to_memory`

#![forbid(unsafe_code)]

use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};

use souls_anthropophagy::{normalize_repo_url, parse_raw_urls_text, AnthropophagyError};
use souls_memory::MemoryError;
use souls_protocol::{
    error::McpDomainError, AnthropophagyQueryFilterDto, AnthropophagySolutionDto,
    AnthropophagyViewPreset, BatchRunRequestDto, CategoryMacro, EnqueueRepoItemDto,
    EnqueueResultDto, LicensePolicyStatus, PipelineStatus, RunTargetStage, TerminalClassification,
};

use crate::anthropophagy_hub::{
    check_promotion_eligibility, normalize_and_validate_run_request, normalize_project_name_arg,
};
use crate::state::AppState;

fn mcp_ok(text: impl Into<String>, structured: Value) -> Value {
    json!({
        "content": [{ "type": "text", "text": text.into() }],
        "structuredContent": structured,
        "isError": false
    })
}

fn mcp_err(text: impl Into<String>, code: &str) -> Value {
    let msg = text.into();
    json!({
        "content": [{ "type": "text", "text": msg.clone() }],
        "structuredContent": {
            "status": "error",
            "code": code,
            "error": msg,
        },
        "isError": true
    })
}

const ALLOWED_SORT_BY_FIELDS: &[&str] = &[
    "project_name",
    "batch_id",
    "pipeline_status",
    "stars_count",
    "human_priority",
    "human_decision",
    "score_final",
    "score_overall_fit",
    "score_human_flow_value",
    "score_novelty_delta",
    "score_architectural_priority",
    "score_human_product_priority",
    "score_absorption_readiness",
    "score_operational_priority",
    "score_sustainability_adjusted_fit",
    "analyzed_at",
    "updated_at",
];

fn reject_unknown_keys(
    args: &serde_json::Map<String, Value>,
    allowed: &[&str],
) -> Result<(), McpDomainError> {
    if args.keys().any(|k| !allowed.contains(&k.as_str())) {
        return Err(McpDomainError::InvalidInputParameters);
    }
    Ok(())
}

fn parse_optional_bool(
    args: &serde_json::Map<String, Value>,
    key: &str,
) -> Result<Option<bool>, McpDomainError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(McpDomainError::InvalidInputParameters),
    }
}

fn parse_optional_usize_range(
    args: &serde_json::Map<String, Value>,
    key: &str,
    min: u64,
    max: u64,
) -> Result<Option<usize>, McpDomainError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => {
            let n = v.as_u64().ok_or(McpDomainError::InvalidInputParameters)?;
            if n < min || n > max {
                return Err(McpDomainError::InvalidInputParameters);
            }
            Ok(Some(n as usize))
        }
    }
}

fn parse_optional_str(
    args: &serde_json::Map<String, Value>,
    key: &str,
) -> Result<Option<String>, McpDomainError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.trim().to_string()).filter(|t| !t.is_empty())),
        Some(_) => Err(McpDomainError::InvalidInputParameters),
    }
}

fn parse_optional_string_vec(
    args: &serde_json::Map<String, Value>,
    key: &str,
) -> Result<Option<Vec<String>>, McpDomainError> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(arr)) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                let s = item
                    .as_str()
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
                    .ok_or(McpDomainError::InvalidInputParameters)?;
                out.push(s.to_string());
            }
            Ok(Some(out))
        }
        Some(_) => Err(McpDomainError::InvalidInputParameters),
    }
}

fn parse_optional_enum<T: for<'de> Deserialize<'de>>(
    args: &serde_json::Map<String, Value>,
    key: &str,
) -> Result<Option<T>, McpDomainError> {
    let Some(val) = args.get(key) else {
        return Ok(None);
    };
    if val.is_null() {
        return Ok(None);
    }
    serde_json::from_value::<T>(val.clone())
        .map(Some)
        .map_err(|_| McpDomainError::InvalidInputParameters)
}

fn compact_solution_projection(s: &AnthropophagySolutionDto) -> Value {
    json!({
        "project_name": s.project_name,
        "repo_url": s.repo_url,
        "batch_id": s.batch_id,
        "pipeline_status": s.pipeline_status,
        "human_decision": s.human_decision,
        "human_priority": s.human_priority,
        "spdx_license": s.spdx_license,
        "license_policy_status": s.license_policy_status,
        "stars_count": s.stars_count,
        "analyzed_version": s.analyzed_version,
        "version_drift_detected": s.version_drift_detected,
        "terminal_classification": s.terminal_classification,
        "cannibalization_action": s.cannibalization_action,
        "category_macro": s.category_macro,
        "category_sub": s.category_sub,
        "score_overall_fit": s.score_overall_fit,
        "score_human_flow_value": s.score_human_flow_value,
        "score_novelty_delta": s.score_novelty_delta,
        "score_architectural_priority": s.score_architectural_priority,
        "embargo_status": s.embargo_status,
        "executive_verdict": s.executive_verdict,
        "gold_to_extract": s.gold_to_extract,
    })
}

/// Dispatches any of the `anthropophagy_*` MCP tools. Returns `None` if unrelated.
pub async fn try_dispatch_anthropophagy_tool(
    state: &AppState,
    tool_name: &str,
    args: &serde_json::Map<String, Value>,
    _session_id: Option<&str>,
) -> Option<Result<Value, McpDomainError>> {
    let norm = tool_name.trim().replace('.', "_");
    match norm.as_str() {
        "anthropophagy_enqueue" => Some(handle_enqueue(state, args).await),
        "anthropophagy_query" => Some(handle_query(state, args).await),
        "anthropophagy_get_dossier" => Some(handle_get_dossier(state, args).await),
        "anthropophagy_run_stage" => Some(handle_run_stage(state, args).await),
        "anthropophagy_promote_to_memory" => Some(handle_promote_to_memory(state, args).await),
        _ => None,
    }
}

fn parse_optional_sort_by(
    args: &serde_json::Map<String, Value>,
) -> Result<Option<String>, McpDomainError> {
    let Some(val) = args.get("sort_by") else {
        return Ok(None);
    };
    if val.is_null() {
        return Ok(None);
    }
    let s = val
        .as_str()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or(McpDomainError::InvalidInputParameters)?;
    if !ALLOWED_SORT_BY_FIELDS.contains(&s) {
        return Err(McpDomainError::InvalidInputParameters);
    }
    Ok(Some(s.to_string()))
}

async fn handle_enqueue(
    state: &AppState,
    args: &serde_json::Map<String, Value>,
) -> Result<Value, McpDomainError> {
    reject_unknown_keys(
        args,
        &[
            "urls",
            "raw_urls_text",
            "items",
            "batch_id",
            "user_tags",
            "intake_context_note",
            "auto_radar",
            "auto_triage",
        ],
    )?;

    let batch_id = parse_optional_str(args, "batch_id")?
        .unwrap_or_else(|| format!("mcp_batch_{}", Utc::now().format("%Y%m%d_%H%M")));

    let default_tags = parse_optional_string_vec(args, "user_tags")?.unwrap_or_default();
    let default_note = parse_optional_str(args, "intake_context_note")?;

    let mut all_items: Vec<EnqueueRepoItemDto> =
        if let Some(raw_items) = args.get("items").filter(|v| !v.is_null()) {
            let arr = raw_items
                .as_array()
                .ok_or(McpDomainError::InvalidInputParameters)?;
            for item in arr {
                let obj = item
                    .as_object()
                    .ok_or(McpDomainError::InvalidInputParameters)?;
                reject_unknown_keys(obj, &["repo_url", "user_tags", "intake_context_note"])?;
            }
            serde_json::from_value(raw_items.clone())
                .map_err(|_| McpDomainError::InvalidInputParameters)?
        } else {
            Vec::new()
        };

    if let Some(urls) = parse_optional_string_vec(args, "urls")? {
        for url in urls {
            all_items.push(EnqueueRepoItemDto {
                repo_url: url,
                user_tags: default_tags.clone(),
                intake_context_note: default_note.clone(),
            });
        }
    }

    let mut invalid_entries = Vec::new();
    if let Some(raw_text) = parse_optional_str(args, "raw_urls_text")? {
        let (valid, invalid) = parse_raw_urls_text(&raw_text);
        invalid_entries.extend(invalid);
        for v in valid {
            all_items.push(EnqueueRepoItemDto {
                repo_url: v.repo_url,
                user_tags: default_tags.clone(),
                intake_context_note: default_note.clone(),
            });
        }
    }

    if all_items.is_empty() && invalid_entries.is_empty() {
        return Err(McpDomainError::InvalidInputParameters);
    }

    let mut enqueued_count = 0usize;
    let mut skipped_duplicates = 0usize;
    let mut project_names = Vec::new();

    for item in all_items {
        let canon = match normalize_repo_url(&item.repo_url) {
            Ok(c) => c,
            Err(_) => {
                invalid_entries.push(item.repo_url);
                continue;
            }
        };
        let tags = if item.user_tags.is_empty() {
            &default_tags
        } else {
            &item.user_tags
        };
        let note = item
            .intake_context_note
            .as_deref()
            .or(default_note.as_deref());

        match state
            .anthropophagy
            .store()
            .upsert_repo_intake(&canon.project_name, &canon.repo_url, &batch_id, tags, note)
            .await
        {
            Ok(true) => {
                enqueued_count += 1;
                project_names.push(canon.project_name);
            }
            Ok(false) => {
                skipped_duplicates += 1;
                if !project_names.contains(&canon.project_name) {
                    project_names.push(canon.project_name);
                }
            }
            Err(e) => invalid_entries.push(format!("{}: {e}", item.repo_url)),
        }
    }

    let auto_radar = parse_optional_bool(args, "auto_radar")?.unwrap_or(false);
    let auto_triage = parse_optional_bool(args, "auto_triage")?.unwrap_or(false);

    let mut run_started: Option<Value> = None;
    if (auto_radar || auto_triage) && !project_names.is_empty() {
        let target_stage = if auto_triage {
            RunTargetStage::UpToTriage
        } else {
            RunTargetStage::RadarOnly
        };
        match state
            .anthropophagy
            .start_background_run(BatchRunRequestDto {
                project_names: project_names.clone(),
                batch_id: Some(batch_id.clone()),
                target_stage,
                ..Default::default()
            })
            .await
        {
            Ok((run_id, estimate)) => {
                run_started = Some(json!({
                    "run_id": run_id,
                    "target_stage": target_stage,
                    "estimate": estimate,
                }));
            }
            Err(e) => {
                return Ok(mcp_err(
                    format!("Repositórios enfileirados, mas falha ao disparar estágio inicial: {e}"),
                    "run_start_failed",
                ));
            }
        }
    }

    let summary = EnqueueResultDto {
        enqueued_count,
        skipped_duplicates,
        invalid_entries,
        project_names,
    };

    let mut structured = json!({
        "status": "success",
        "batch_id": batch_id,
        "result": summary,
    });
    if let Some(run_info) = run_started {
        structured["run"] = run_info;
    }

    Ok(mcp_ok(
        format!(
            "Antropofagia: {} enfileirado(s), {} duplicado(s) no lote '{}'.",
            enqueued_count, skipped_duplicates, batch_id
        ),
        structured,
    ))
}

async fn handle_query(
    state: &AppState,
    args: &serde_json::Map<String, Value>,
) -> Result<Value, McpDomainError> {
    reject_unknown_keys(
        args,
        &[
            "view",
            "search_query",
            "batch_id",
            "pipeline_status",
            "category_macro",
            "terminal_classification",
            "license_policy",
            "sort_by",
            "sort_desc",
            "limit",
            "offset",
            "compact",
        ],
    )?;

    let view = parse_optional_enum::<AnthropophagyViewPreset>(args, "view")?.unwrap_or_default();
    let pipeline_status = parse_optional_enum::<PipelineStatus>(args, "pipeline_status")?;
    let category_macro = parse_optional_enum::<CategoryMacro>(args, "category_macro")?;
    let terminal_classification =
        parse_optional_enum::<TerminalClassification>(args, "terminal_classification")?;
    let license_policy = parse_optional_enum::<LicensePolicyStatus>(args, "license_policy")?;

    let limit = parse_optional_usize_range(args, "limit", 1, 200)?.unwrap_or(25);
    let offset = parse_optional_usize_range(args, "offset", 0, 1_000_000)?;
    let sort_by = parse_optional_sort_by(args)?;
    let sort_desc = parse_optional_bool(args, "sort_desc")?.unwrap_or(true);
    let search_query = parse_optional_str(args, "search_query")?;
    let batch_id = parse_optional_str(args, "batch_id")?;

    let filter = AnthropophagyQueryFilterDto {
        view,
        search_query,
        batch_id,
        pipeline_status,
        category_macro,
        terminal_classification,
        license_policy,
        sort_by,
        sort_desc,
        limit: Some(limit),
        offset,
    };

    let compact = parse_optional_bool(args, "compact")?.unwrap_or(true);

    let page = match state.anthropophagy.store().query_solutions(&filter).await {
        Ok(p) => p,
        Err(e) => return Ok(mcp_err(e.to_string(), "query_failed")),
    };

    let items: Vec<Value> = if compact {
        page.items
            .iter()
            .map(compact_solution_projection)
            .collect()
    } else {
        page.items
            .iter()
            .map(|s| serde_json::to_value(s).unwrap_or(Value::Null))
            .collect()
    };

    Ok(mcp_ok(
        format!(
            "Antropofagia: {} item(ns) retornado(s) de {} total ({} pendente(s) de decisão HITL).",
            items.len(),
            page.total_count,
            page.hitl_pending_count
        ),
        json!({
            "total_count": page.total_count,
            "hitl_pending_count": page.hitl_pending_count,
            "compact": compact,
            "items": items,
        }),
    ))
}

async fn handle_get_dossier(
    state: &AppState,
    args: &serde_json::Map<String, Value>,
) -> Result<Value, McpDomainError> {
    reject_unknown_keys(
        args,
        &[
            "project_name",
            "include_blobs",
            "include_essences",
            "include_debate",
            "include_history",
            "include_markdown",
        ],
    )?;

    let raw_project_name = args
        .get("project_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(McpDomainError::InvalidInputParameters)?;
    let project_name = normalize_project_name_arg(raw_project_name);

    let include_blobs = parse_optional_bool(args, "include_blobs")?.unwrap_or(false);
    let include_essences = parse_optional_bool(args, "include_essences")?.unwrap_or(false);
    let include_debate = parse_optional_bool(args, "include_debate")?.unwrap_or(false);
    let include_history = parse_optional_bool(args, "include_history")?.unwrap_or(false);
    let include_markdown = parse_optional_bool(args, "include_markdown")?.unwrap_or(false);

    let cfg = state.anthropophagy.config().clone();
    let weights = tokio::task::spawn_blocking(move || cfg.load_scoring_weights())
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();

    let dossier = match state
        .anthropophagy
        .store()
        .get_dossier(&project_name, &weights)
        .await
    {
        Ok(d) => d,
        Err(AnthropophagyError::NotFound(msg)) => return Ok(mcp_err(msg, "not_found")),
        Err(e) => return Ok(mcp_err(e.to_string(), "dossier_failed")),
    };

    let blob_summaries: Vec<Value> = dossier
        .blobs
        .iter()
        .enumerate()
        .map(|(idx, b)| {
            json!({
                "blob_index": idx + 1,
                "artifact_type": b.artifact_type,
                "byte_size": b.byte_size,
                "quality_score": b.quality.total_score,
                "lei_iv_compliant": b.quality.lei_iv_compliant,
                "sha256": b.sha256,
            })
        })
        .collect();

    let mut structured = json!({
        "solution": dossier.solution,
        "score_breakdown": dossier.score_breakdown,
        "blob_summaries": blob_summaries,
        "blobs_count": dossier.blobs.len(),
        "essences_count": dossier.essences.len(),
        "debate_available": dossier.debate.is_some(),
        "history_count": dossier.history.len(),
        "runs": dossier.runs,
        "justifications": dossier.justifications,
    });

    if include_blobs {
        structured["blobs"] = serde_json::to_value(&dossier.blobs).unwrap_or(Value::Null);
    }
    if include_essences {
        structured["essences"] = serde_json::to_value(&dossier.essences).unwrap_or(Value::Null);
    }
    if include_debate {
        structured["debate"] = serde_json::to_value(&dossier.debate).unwrap_or(Value::Null);
    }
    if include_history {
        structured["history"] = serde_json::to_value(&dossier.history).unwrap_or(Value::Null);
    }
    if include_markdown {
        let md = match state
            .anthropophagy
            .export_dossier_markdown(&project_name)
            .await
        {
            Ok(md) => md,
            Err(AnthropophagyError::NotFound(msg)) => return Ok(mcp_err(msg, "not_found")),
            Err(e) => return Ok(mcp_err(e.to_string(), "export_failed")),
        };
        structured["spec_dossier_markdown"] = Value::String(md);
    }

    Ok(mcp_ok(
        format!(
            "Dossiê '{}': status={}, fit={:.1}/10, {} blob(s), {} essência(s), {} snapshot(s).",
            dossier.solution.project_name,
            dossier.solution.pipeline_status.as_str(),
            dossier.solution.score_overall_fit,
            dossier.blobs.len(),
            dossier.essences.len(),
            dossier.history.len()
        ),
        structured,
    ))
}

async fn handle_run_stage(
    state: &AppState,
    args: &serde_json::Map<String, Value>,
) -> Result<Value, McpDomainError> {
    reject_unknown_keys(
        args,
        &[
            "target_stage",
            "project_names",
            "batch_id",
            "status_filter",
            "all_eligible",
            "max_concurrency",
            "max_batch_cost_usd",
            "estimate_only",
        ],
    )?;

    let target_stage = parse_optional_enum::<RunTargetStage>(args, "target_stage")?
        .ok_or(McpDomainError::InvalidInputParameters)?;
    let status_filter = parse_optional_enum::<PipelineStatus>(args, "status_filter")?;

    let project_names: Vec<String> = parse_optional_string_vec(args, "project_names")?
        .unwrap_or_default()
        .into_iter()
        .map(|s| normalize_project_name_arg(&s))
        .filter(|s| !s.is_empty())
        .collect();

    let batch_id = parse_optional_str(args, "batch_id")?;

    let all_eligible = parse_optional_bool(args, "all_eligible")?.unwrap_or(false);

    if project_names.is_empty() && batch_id.is_none() && status_filter.is_none() && !all_eligible {
        return Ok(mcp_err(
            "Informe ao menos um escopo (project_names, batch_id, status_filter) ou all_eligible=true.",
            "scope_required",
        ));
    }

    let max_concurrency = parse_optional_usize_range(args, "max_concurrency", 1, 8)?;

    let max_batch_cost_usd = match args.get("max_batch_cost_usd") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let cap = v
                .as_f64()
                .filter(|n| n.is_finite() && *n >= 0.0)
                .ok_or(McpDomainError::InvalidInputParameters)?;
            Some(cap)
        }
    };

    let estimate_only = parse_optional_bool(args, "estimate_only")?.unwrap_or(false);

    let req = normalize_and_validate_run_request(BatchRunRequestDto {
        project_names,
        batch_id,
        status_filter,
        target_stage,
        max_concurrency,
        max_batch_cost_usd,
    })
    .map_err(|_| McpDomainError::InvalidInputParameters)?;

    if estimate_only {
        let estimate = match state
            .anthropophagy
            .make_orchestrator()
            .estimate_batch_cost(&req)
            .await
        {
            Ok(est) => est,
            Err(e) => return Ok(mcp_err(e.to_string(), "estimate_failed")),
        };
        return Ok(mcp_ok(
            format!(
                "Estimativa FinOps ({}): {} repo(s) elegível(eis), faixa US$ {:.4}..{:.4}.",
                serde_json::to_string(&target_stage).unwrap_or_default(),
                estimate.repos_matched,
                estimate.estimated_min_cost_usd,
                estimate.estimated_max_cost_usd
            ),
            json!({
                "status": "estimated",
                "target_stage": target_stage,
                "estimate": estimate,
            }),
        ));
    }

    match state.anthropophagy.start_background_run(req).await {
        Ok((run_id, estimate)) => Ok(mcp_ok(
            format!(
                "Execução '{}' iniciada em segundo plano ({} repo(s), teto estimado US$ {:.4}).",
                run_id, estimate.repos_matched, estimate.estimated_max_cost_usd
            ),
            json!({
                "status": "accepted",
                "run_id": run_id,
                "target_stage": target_stage,
                "estimate": estimate,
            }),
        )),
        Err(e) => Ok(mcp_err(e, "run_start_failed")),
    }
}

async fn handle_promote_to_memory(
    state: &AppState,
    args: &serde_json::Map<String, Value>,
) -> Result<Value, McpDomainError> {
    reject_unknown_keys(args, &["project_name", "include_epistemic", "force"])?;

    let raw_project_name = args
        .get("project_name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(McpDomainError::InvalidInputParameters)?;
    let project_name = normalize_project_name_arg(raw_project_name);

    let include_epistemic = parse_optional_bool(args, "include_epistemic")?.unwrap_or(true);
    let force = parse_optional_bool(args, "force")?.unwrap_or(false);

    let cfg = state.anthropophagy.config().clone();
    let weights = tokio::task::spawn_blocking(move || cfg.load_scoring_weights())
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();

    let dossier = match state
        .anthropophagy
        .store()
        .get_dossier(&project_name, &weights)
        .await
    {
        Ok(d) => d,
        Err(AnthropophagyError::NotFound(msg)) => return Ok(mcp_err(msg, "not_found")),
        Err(e) => return Ok(mcp_err(e.to_string(), "dossier_failed")),
    };

    if let Err(msg) = check_promotion_eligibility(&dossier.solution, force) {
        return Ok(mcp_err(msg, "ineligible_for_promotion"));
    }

    let now = Utc::now().timestamp();
    match state
        .memory
        .promote_anthropophagy_to_memory(&dossier.solution, include_epistemic, None, now)
        .await
    {
        Ok(report) => Ok(mcp_ok(
            format!(
                "Solução '{}' promovida ao Hipocampo L2 (organ_id={}, memórias={}, arestas={}).",
                dossier.solution.project_name,
                report.organ_id,
                report.epistemic_memory_id.as_deref().unwrap_or("nenhuma"),
                report.ladybug_edges_created
            ),
            json!({
                "status": "success",
                "report": report,
            }),
        )),
        Err(MemoryError::OntologyViolation { reason, .. }) => {
            Ok(mcp_err(reason, "license_firewall_blocked"))
        }
        Err(e) => Ok(mcp_err(e.to_string(), "promote_failed")),
    }
}
