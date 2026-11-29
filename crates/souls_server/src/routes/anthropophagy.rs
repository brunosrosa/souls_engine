//! REST and SSE endpoints for the Souls Anthropophagy (`v0.9.5`) 7th Dashboard Pillar.

use std::convert::Infallible;

use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Json};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use souls_anthropophagy::{
    check_sidecars_health, compile_living_canon, normalize_repo_url, parse_legacy_csv,
    parse_legacy_json, parse_raw_urls_text,
};
use souls_core::google_bridge::GoogleWorkspaceClient;
use souls_protocol::{
    AnthropophagyQueryFilterDto, AnthropophagyViewPreset, BatchHumanDecisionDto,
    BatchRunRequestDto, CategoryMacro, EnqueueRepoItemDto, EnqueueRequestDto, EnqueueResultDto,
    HumanDecisionUpdateDto, ImportLegacyRequestDto, ImportResultDto, LicensePolicyStatus,
    PipelineStatus, PromptOverridesDto, RunTargetStage, ScoringWeightsDto, StageModelMatrixDto,
    StagePreset, StrategicFocusConfigDto, TerminalClassification,
};
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;

use crate::anthropophagy_hub::resolve_github_token;
use crate::state::AppState;

fn json_error(status: StatusCode, msg: impl Into<String>) -> (StatusCode, Json<Value>) {
    (
        status,
        Json(json!({
            "status": "error",
            "message": msg.into(),
        })),
    )
}

#[derive(Debug, Deserialize, Default)]
pub struct SolutionsQueryParams {
    pub view: Option<String>,
    pub search_query: Option<String>,
    pub q: Option<String>,
    pub batch_id: Option<String>,
    pub pipeline_status: Option<String>,
    pub category_macro: Option<String>,
    pub terminal_classification: Option<String>,
    pub license_policy: Option<String>,
    pub sort_by: Option<String>,
    pub sort_desc: Option<bool>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

impl SolutionsQueryParams {
    fn into_filter(self) -> AnthropophagyQueryFilterDto {
        let parse_enum = |raw: Option<String>| -> Option<Value> {
            raw.map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .map(Value::String)
        };
        AnthropophagyQueryFilterDto {
            view: parse_enum(self.view)
                .and_then(|v| serde_json::from_value::<AnthropophagyViewPreset>(v).ok())
                .unwrap_or(AnthropophagyViewPreset::All),
            search_query: self.search_query.or(self.q),
            batch_id: self.batch_id,
            pipeline_status: parse_enum(self.pipeline_status)
                .and_then(|v| serde_json::from_value::<PipelineStatus>(v).ok()),
            category_macro: parse_enum(self.category_macro)
                .and_then(|v| serde_json::from_value::<CategoryMacro>(v).ok()),
            terminal_classification: parse_enum(self.terminal_classification)
                .and_then(|v| serde_json::from_value::<TerminalClassification>(v).ok()),
            license_policy: parse_enum(self.license_policy)
                .and_then(|v| serde_json::from_value::<LicensePolicyStatus>(v).ok()),
            sort_by: self.sort_by,
            sort_desc: self.sort_desc.unwrap_or(true),
            limit: self.limit,
            offset: self.offset,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct DossierQueryParams {
    pub project_name: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct RunsQueryParams {
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize, Default)]
pub struct ExportQueryParams {
    pub format: Option<String>,
    pub project_name: Option<String>,
    pub view: Option<String>,
    pub batch_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ModelsConfigUpdatePayload {
    #[serde(default)]
    pub preset: Option<StagePreset>,
    #[serde(default)]
    pub matrix: Option<StageModelMatrixDto>,
    #[serde(flatten)]
    pub raw_matrix: Option<Value>,
}

#[derive(Debug, Deserialize)]
pub struct PromoteRequestPayload {
    pub project_name: String,
    #[serde(default)]
    pub include_epistemic: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct RunStartedResponse {
    pub status: &'static str,
    pub run_id: String,
    pub estimate: souls_protocol::BatchCostEstimateDto,
}

// =============================================================================
// PASSIVE READ & SSE ENDPOINTS (`acquire_passive_connection`)
// =============================================================================

/// GET /api/v1/anthropophagy/overview
pub async fn overview_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    match state.anthropophagy.store().get_overview_metrics().await {
        Ok(mut overview) => {
            let active = state.anthropophagy.active_run_ids().await.len();
            if active > overview.active_runs_count {
                overview.active_runs_count = active;
            }
            overview.github_rate_limit.token_configured = resolve_github_token().is_some();
            overview.sidecars = check_sidecars_health(state.anthropophagy.harvester().config().assets_root.as_deref()).await;
            (StatusCode::OK, Json(json!(overview)))
        }
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// GET /api/v1/anthropophagy/solutions
pub async fn solutions_handler(
    State(state): State<AppState>,
    Query(params): Query<SolutionsQueryParams>,
) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let filter = params.into_filter();
    match state.anthropophagy.store().query_solutions(&filter).await {
        Ok(page) => (StatusCode::OK, Json(json!(page))),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// GET /api/v1/anthropophagy/dossier?project_name=owner/repo
pub async fn dossier_query_handler(
    State(state): State<AppState>,
    Query(params): Query<DossierQueryParams>,
) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let weights = state
        .anthropophagy
        .config()
        .load_scoring_weights()
        .unwrap_or_default();
    match state
        .anthropophagy
        .store()
        .get_dossier(params.project_name.trim(), &weights)
        .await
    {
        Ok(dossier) => (StatusCode::OK, Json(json!(dossier))),
        Err(souls_anthropophagy::AnthropophagyError::NotFound(m)) => {
            json_error(StatusCode::NOT_FOUND, m)
        }
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// GET /api/v1/anthropophagy/solution/:owner/:repo
pub async fn solution_path_handler(
    State(state): State<AppState>,
    AxumPath((owner, repo)): AxumPath<(String, String)>,
) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let project_name = format!("{}/{}", owner.trim().to_ascii_lowercase(), repo.trim().to_ascii_lowercase());
    let weights = state
        .anthropophagy
        .config()
        .load_scoring_weights()
        .unwrap_or_default();
    match state
        .anthropophagy
        .store()
        .get_dossier(&project_name, &weights)
        .await
    {
        Ok(dossier) => (StatusCode::OK, Json(json!(dossier))),
        Err(souls_anthropophagy::AnthropophagyError::NotFound(m)) => {
            json_error(StatusCode::NOT_FOUND, m)
        }
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// GET /api/v1/anthropophagy/runs
pub async fn runs_handler(
    State(state): State<AppState>,
    Query(params): Query<RunsQueryParams>,
) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let limit = params.limit.unwrap_or(40).clamp(1, 200);
    match state.anthropophagy.store().list_recent_runs(limit).await {
        Ok(runs) => {
            let active_ids = state.anthropophagy.active_run_ids().await;
            (
                StatusCode::OK,
                Json(json!({
                    "runs": runs,
                    "active_run_ids": active_ids,
                })),
            )
        }
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// GET /api/v1/anthropophagy/stream
pub async fn stream_handler(
    State(state): State<AppState>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let _guard = state.acquire_passive_connection();
    let rx = state.anthropophagy.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|res| match res {
        Ok(ev) => {
            let data = serde_json::to_string(&ev).unwrap_or_default();
            Some(Ok(Event::default().data(data)))
        }
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(KeepAlive::new())
}

/// GET /api/v1/anthropophagy/config/models
pub async fn get_models_config_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    match state.anthropophagy.config().load_stage_models() {
        Ok(cfg) => (StatusCode::OK, Json(json!(cfg))),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// GET /api/v1/anthropophagy/config/weights
pub async fn get_weights_config_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    match state.anthropophagy.config().load_scoring_weights() {
        Ok(w) => (StatusCode::OK, Json(json!(w))),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// GET /api/v1/anthropophagy/config/canon
pub async fn get_canon_config_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    match state.anthropophagy.config().load_strategic_focus() {
        Ok(focus) => {
            let preview = compile_living_canon(
                Some(state.anthropophagy.workspace_root()),
                &focus,
            );
            (
                StatusCode::OK,
                Json(json!({
                    "focus": focus,
                    "preview": preview,
                })),
            )
        }
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// GET /api/v1/anthropophagy/config/prompts
pub async fn get_prompts_config_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    match state.anthropophagy.config().load_prompt_overrides() {
        Ok(ov) => (StatusCode::OK, Json(json!(ov))),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// GET /api/v1/anthropophagy/health/sidecars
pub async fn sidecars_health_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let assets_root = state.anthropophagy.harvester().config().assets_root.as_deref();
    let sidecars = check_sidecars_health(assets_root).await;
    let blob_quality = state
        .anthropophagy
        .store()
        .get_blob_quality_summary()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|(artifact_type, avg_score, count)| {
            json!({
                "artifact_type": artifact_type,
                "avg_score": avg_score,
                "count": count,
            })
        })
        .collect::<Vec<_>>();
    (
        StatusCode::OK,
        Json(json!({
            "sidecars": sidecars,
            "blob_quality": blob_quality,
            "github_token_configured": resolve_github_token().is_some(),
        })),
    )
}

/// GET /api/v1/anthropophagy/export
pub async fn export_handler(
    State(state): State<AppState>,
    Query(params): Query<ExportQueryParams>,
) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let fmt = params
        .format
        .as_deref()
        .unwrap_or("json")
        .trim()
        .to_ascii_lowercase();

    if fmt == "markdown" || fmt == "md" {
        if let Some(proj) = params.project_name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            return match state.anthropophagy.export_dossier_markdown(proj).await {
                Ok(md) => (
                    StatusCode::OK,
                    [(header::CONTENT_TYPE, "text/markdown; charset=utf-8")],
                    md,
                )
                    .into_response(),
                Err(e) => json_error(StatusCode::NOT_FOUND, e).into_response(),
            };
        }
    }

    let filter = AnthropophagyQueryFilterDto {
        view: params
            .view
            .as_deref()
            .and_then(|v| serde_json::from_value::<AnthropophagyViewPreset>(Value::String(v.to_string())).ok())
            .unwrap_or(AnthropophagyViewPreset::All),
        batch_id: params.batch_id,
        limit: Some(500),
        ..Default::default()
    };

    if fmt == "csv" {
        return match state.anthropophagy.export_solutions_csv(filter).await {
            Ok(csv) => (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "text/csv; charset=utf-8")],
                csv,
            )
                .into_response(),
            Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e).into_response(),
        };
    }

    match state.anthropophagy.store().query_solutions(&filter).await {
        Ok(page) => (StatusCode::OK, Json(json!(page))).into_response(),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

// =============================================================================
// ACTIVE MUTATION & RUN ENDPOINTS (`acquire_connection`)
// =============================================================================

/// POST /api/v1/anthropophagy/enqueue
pub async fn enqueue_handler(
    State(state): State<AppState>,
    Json(req): Json<EnqueueRequestDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let batch_id = if req.batch_id.trim().is_empty() {
        format!("batch_{}", Utc::now().format("%Y%m%d_%H%M"))
    } else {
        req.batch_id.trim().to_string()
    };

    let mut all_items = req.items.clone();
    let mut invalid_entries = Vec::new();
    if let Some(raw) = req.raw_urls_text.as_deref() {
        let (valid, invalid) = parse_raw_urls_text(raw);
        invalid_entries.extend(invalid);
        for v in valid {
            all_items.push(EnqueueRepoItemDto {
                repo_url: v.repo_url,
                user_tags: Vec::new(),
                intake_context_note: None,
            });
        }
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
        match state
            .anthropophagy
            .store()
            .upsert_repo_intake(
                &canon.project_name,
                &canon.repo_url,
                &batch_id,
                &item.user_tags,
                item.intake_context_note.as_deref(),
            )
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

    if (req.auto_radar || req.auto_triage) && !project_names.is_empty() {
        let target_stage = if req.auto_triage {
            RunTargetStage::UpToTriage
        } else {
            RunTargetStage::RadarOnly
        };
        let _ = state
            .anthropophagy
            .start_background_run(BatchRunRequestDto {
                project_names: project_names.clone(),
                batch_id: Some(batch_id),
                target_stage,
                ..Default::default()
            })
            .await;
    }

    (
        StatusCode::OK,
        Json(json!(EnqueueResultDto {
            enqueued_count,
            skipped_duplicates,
            invalid_entries,
            project_names,
        })),
    )
}

/// POST /api/v1/anthropophagy/import
pub async fn import_handler(
    State(state): State<AppState>,
    Json(req): Json<ImportLegacyRequestDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let batch_id = req
        .batch_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("legacy_import")
        .to_string();

    let kind = req.source_kind.trim().to_ascii_lowercase();
    let mut errors = Vec::new();
    let items: Vec<EnqueueRepoItemDto> = match kind.as_str() {
        "csv" => parse_legacy_csv(req.payload_text.as_deref().unwrap_or("")),
        "json" => match parse_legacy_json(req.payload_text.as_deref().unwrap_or("[]")) {
            Ok(list) => list,
            Err(e) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
        },
        "google_sheet" | "sheets" => {
            let Some(sheet_id) = req.spreadsheet_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
                return json_error(StatusCode::BAD_REQUEST, "spreadsheet_id é obrigatório para importar do Google Sheets.");
            };
            let range = req
                .sheet_range
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("A1:Z500");
            let account = state
                .google_hub
                .resolve_account(req.account_id.as_deref())
                .await;
            let token = account
                .as_ref()
                .and_then(|a| a.oauth_access_token.as_deref())
                .map(str::trim)
                .filter(|t| !t.is_empty());
            let Some(access_token) = token else {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    "Nenhuma conta Google conectada com OAuth ativo. Conecte na aba Google & NLM ou importe via CSV/JSON.",
                );
            };
            let ws = GoogleWorkspaceClient::new();
            let rows = match ws.read_range(access_token, sheet_id, range).await {
                Ok(r) => r,
                Err(e) => {
                    return json_error(
                        StatusCode::BAD_GATEWAY,
                        format!("Falha ao ler Google Sheet '{sheet_id}': {e}"),
                    )
                }
            };
            let csv_text = rows
                .into_iter()
                .map(|row| {
                    row.into_iter()
                        .map(|c| format!("\"{}\"", c.replace('"', "\"\"")))
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .collect::<Vec<_>>()
                .join("\n");
            parse_legacy_csv(&csv_text)
        }
        other => {
            return json_error(
                StatusCode::BAD_REQUEST,
                format!("Unsupported import source_kind '{other}' (expected csv, json, or google_sheet)"),
            )
        }
    };

    let mut imported_count = 0usize;
    let mut updated_count = 0usize;
    let mut skipped_count = 0usize;

    for item in items {
        let Ok(canon) = normalize_repo_url(&item.repo_url) else {
            skipped_count += 1;
            errors.push(format!("URL inválida ignorada: {}", item.repo_url));
            continue;
        };
        match state
            .anthropophagy
            .store()
            .upsert_repo_intake(
                &canon.project_name,
                &canon.repo_url,
                &batch_id,
                &item.user_tags,
                item.intake_context_note.as_deref(),
            )
            .await
        {
            Ok(true) => imported_count += 1,
            Ok(false) => updated_count += 1,
            Err(e) => {
                skipped_count += 1;
                errors.push(format!("{}: {e}", canon.project_name));
            }
        }
    }

    (
        StatusCode::OK,
        Json(json!(ImportResultDto {
            imported_count,
            updated_count,
            skipped_count,
            errors,
        })),
    )
}

/// POST /api/v1/anthropophagy/run/estimate
pub async fn estimate_run_handler(
    State(state): State<AppState>,
    Json(req): Json<BatchRunRequestDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let orch = state.anthropophagy.make_orchestrator();
    match orch.estimate_batch_cost(&req).await {
        Ok(est) => (StatusCode::OK, Json(json!(est))),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// POST /api/v1/anthropophagy/run
pub async fn start_run_handler(
    State(state): State<AppState>,
    Json(req): Json<BatchRunRequestDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    match state.anthropophagy.start_background_run(req).await {
        Ok((run_id, estimate)) => (
            StatusCode::ACCEPTED,
            Json(json!(RunStartedResponse {
                status: "accepted",
                run_id,
                estimate,
            })),
        ),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

/// POST /api/v1/anthropophagy/run/:run_id/cancel
pub async fn cancel_run_handler(
    State(state): State<AppState>,
    AxumPath(run_id): AxumPath<String>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let signalled = state.anthropophagy.cancel_run(run_id.trim()).await;
    (
        StatusCode::OK,
        Json(json!({
            "status": if signalled { "cancelling" } else { "not_running" },
            "run_id": run_id,
            "signalled": signalled,
        })),
    )
}

/// POST /api/v1/anthropophagy/decision
pub async fn set_decision_handler(
    State(state): State<AppState>,
    Json(update): Json<HumanDecisionUpdateDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    match state.anthropophagy.store().set_human_decision(&update).await {
        Ok(new_status) => {
            state
                .anthropophagy
                .emit_event(souls_protocol::AnthropophagySseEvent::DecisionUpdated {
                    project_name: update.project_name.clone(),
                    decision: update.decision,
                    new_status,
                });
            (
                StatusCode::OK,
                Json(json!({
                    "status": "success",
                    "project_name": update.project_name,
                    "decision": update.decision,
                    "new_status": new_status,
                })),
            )
        }
        Err(souls_anthropophagy::AnthropophagyError::NotFound(m)) => {
            json_error(StatusCode::NOT_FOUND, m)
        }
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// POST /api/v1/anthropophagy/decision/batch
pub async fn batch_decision_handler(
    State(state): State<AppState>,
    Json(batch): Json<BatchHumanDecisionDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    match state
        .anthropophagy
        .store()
        .batch_set_human_decision(&batch)
        .await
    {
        Ok(updated_count) => (
            StatusCode::OK,
            Json(json!({
                "status": "success",
                "updated_count": updated_count,
                "decision": batch.decision,
            })),
        ),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// POST /api/v1/anthropophagy/promote
pub async fn promote_handler(
    State(state): State<AppState>,
    Json(req): Json<PromoteRequestPayload>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let weights = state
        .anthropophagy
        .config()
        .load_scoring_weights()
        .unwrap_or_default();
    let dossier = match state
        .anthropophagy
        .store()
        .get_dossier(req.project_name.trim(), &weights)
        .await
    {
        Ok(d) => d,
        Err(souls_anthropophagy::AnthropophagyError::NotFound(m)) => {
            return json_error(StatusCode::NOT_FOUND, m)
        }
        Err(e) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };

    let now = Utc::now().timestamp();
    let include_epistemic = req.include_epistemic.unwrap_or(true);
    match state
        .memory
        .promote_anthropophagy_to_memory(&dossier.solution, include_epistemic, None, now)
        .await
    {
        Ok(report) => (StatusCode::OK, Json(json!({ "status": "success", "report": report }))),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// POST /api/v1/anthropophagy/config/models
pub async fn post_models_config_handler(
    State(state): State<AppState>,
    Json(payload): Json<ModelsConfigUpdatePayload>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    if let Some(preset) = payload.preset {
        return match state.anthropophagy.config().apply_stage_preset(preset) {
            Ok(matrix) => (StatusCode::OK, Json(json!(matrix))),
            Err(e) => json_error(StatusCode::BAD_REQUEST, e.to_string()),
        };
    }

    let matrix_res = if let Some(m) = payload.matrix {
        Ok(m)
    } else if let Some(raw) = payload.raw_matrix {
        serde_json::from_value::<StageModelMatrixDto>(raw)
            .map_err(|e| format!("Invalid StageModelMatrixDto payload: {e}"))
    } else {
        Err("Provide either `preset` or a StageModelMatrixDto object".to_string())
    };

    let matrix = match matrix_res {
        Ok(m) => m,
        Err(e) => return json_error(StatusCode::BAD_REQUEST, e),
    };

    match state.anthropophagy.config().save_stage_models(&matrix) {
        Ok(()) => (StatusCode::OK, Json(json!(matrix))),
        Err(e) => json_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

/// POST /api/v1/anthropophagy/config/weights
pub async fn post_weights_config_handler(
    State(state): State<AppState>,
    Json(weights): Json<ScoringWeightsDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    if let Err(e) = state.anthropophagy.config().save_scoring_weights(&weights) {
        return json_error(StatusCode::BAD_REQUEST, e.to_string());
    }
    match state
        .anthropophagy
        .store()
        .recalculate_all_derived_scores(&weights)
        .await
    {
        Ok(recalculated_count) => (
            StatusCode::OK,
            Json(json!({
                "status": "success",
                "weights": weights,
                "recalculated_count": recalculated_count,
            })),
        ),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// POST /api/v1/anthropophagy/config/canon
pub async fn post_canon_config_handler(
    State(state): State<AppState>,
    Json(focus): Json<StrategicFocusConfigDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    if let Err(e) = state.anthropophagy.config().save_strategic_focus(&focus) {
        return json_error(StatusCode::BAD_REQUEST, e.to_string());
    }
    let saved = state
        .anthropophagy
        .config()
        .load_strategic_focus()
        .unwrap_or(focus);
    let preview = compile_living_canon(Some(state.anthropophagy.workspace_root()), &saved);
    (
        StatusCode::OK,
        Json(json!({
            "status": "success",
            "focus": saved,
            "preview": preview,
        })),
    )
}

#[derive(Debug, Deserialize)]
pub struct PromptsUpdateBody {
    #[serde(default)]
    pub reset: Option<bool>,
    #[serde(flatten)]
    pub overrides: PromptOverridesDto,
}

/// POST /api/v1/anthropophagy/config/prompts
pub async fn post_prompts_config_handler(
    State(state): State<AppState>,
    Json(body): Json<PromptsUpdateBody>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    if body.reset == Some(true) {
        return match state.anthropophagy.config().reset_prompt_overrides() {
            Ok(reset) => (StatusCode::OK, Json(json!(reset))),
            Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        };
    }

    match state
        .anthropophagy
        .config()
        .save_prompt_overrides(&body.overrides)
    {
        Ok(()) => {
            let saved = state
                .anthropophagy
                .config()
                .load_prompt_overrides()
                .unwrap_or(body.overrides);
            (StatusCode::OK, Json(json!(saved)))
        }
        Err(e) => json_error(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

/// POST /api/v1/anthropophagy/maintenance/purge-blobs
pub async fn purge_blobs_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    match state
        .anthropophagy
        .store()
        .purge_rejected_raw_blobs()
        .await
    {
        Ok(deleted_blobs) => (
            StatusCode::OK,
            Json(json!({
                "status": "success",
                "deleted_blobs": deleted_blobs,
            })),
        ),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}
