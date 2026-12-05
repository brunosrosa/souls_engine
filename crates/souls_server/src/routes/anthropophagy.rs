//! REST and SSE endpoints for the Souls Anthropophagy (`v0.9.5`) 7th Dashboard Pillar.

#![forbid(unsafe_code)]

use std::convert::Infallible;

use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Json};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use souls_anthropophagy::{
    compile_living_canon, normalize_repo_url, parse_legacy_csv, parse_legacy_json,
    parse_raw_urls_text, AnthropophagyError,
};
use souls_core::google_bridge::GoogleWorkspaceClient;
use souls_memory::MemoryError;
use souls_protocol::{
    AnthropophagyQueryFilterDto, AnthropophagySseEvent, AnthropophagyViewPreset,
    BatchHumanDecisionDto, BatchRunRequestDto, EnqueueRepoItemDto, EnqueueRequestDto,
    EnqueueResultDto, HumanDecisionUpdateDto, ImportLegacyRequestDto, ImportResultDto,
    PromptOverridesDto, RunTargetStage, ScoringWeightsDto, StageExecutionMode,
    StageModelMatrixDto, StagePreset, StrategicFocusConfigDto,
};

use crate::anthropophagy_hub::{
    check_promotion_eligibility, normalize_and_validate_run_request, normalize_project_name_arg,
    resolve_github_token, validate_agentic_cli_provider,
};
use crate::state::AppState;

async fn run_blocking_cfg<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| format!("Falha interna ao acessar configuração em disco: {e}"))
}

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

fn parse_optional_param<T: for<'de> Deserialize<'de>>(
    field: &str,
    raw: Option<String>,
) -> Result<Option<T>, String> {
    let Some(cleaned) = raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    serde_json::from_value::<T>(Value::String(cleaned.clone()))
        .map(Some)
        .map_err(|_| format!("Parâmetro de filtro inválido para '{field}': '{cleaned}'"))
}

impl SolutionsQueryParams {
    fn into_filter(self) -> Result<AnthropophagyQueryFilterDto, String> {
        Ok(AnthropophagyQueryFilterDto {
            view: parse_optional_param("view", self.view)?
                .unwrap_or(AnthropophagyViewPreset::All),
            search_query: self.search_query.or(self.q),
            batch_id: self.batch_id,
            pipeline_status: parse_optional_param("pipeline_status", self.pipeline_status)?,
            category_macro: parse_optional_param("category_macro", self.category_macro)?,
            terminal_classification: parse_optional_param(
                "terminal_classification",
                self.terminal_classification,
            )?,
            license_policy: parse_optional_param("license_policy", self.license_policy)?,
            sort_by: self.sort_by,
            sort_desc: self.sort_desc.unwrap_or(true),
            limit: self.limit,
            offset: self.offset,
        })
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
pub struct SidecarsHealthQueryParams {
    #[serde(default)]
    pub refresh: Option<bool>,
}

#[derive(Debug, Deserialize, Default)]
pub struct ExportQueryParams {
    pub format: Option<String>,
    pub project_name: Option<String>,
    pub view: Option<String>,
    pub batch_id: Option<String>,
    pub search_query: Option<String>,
    pub q: Option<String>,
    pub license_policy: Option<String>,
    pub sort_by: Option<String>,
    pub sort_desc: Option<bool>,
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
    #[serde(default)]
    pub force: Option<bool>,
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
            overview.github_rate_limit = state.anthropophagy.github_rate_limit().await;
            overview.sidecars = state.anthropophagy.get_sidecars_health(false).await;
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
    let filter = match params.into_filter() {
        Ok(f) => f,
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg),
    };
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
    let project_name = normalize_project_name_arg(&params.project_name);
    if project_name.is_empty() {
        return json_error(StatusCode::BAD_REQUEST, "project_name é obrigatório.");
    }
    let cfg = state.anthropophagy.config().clone();
    let weights = run_blocking_cfg(move || cfg.load_scoring_weights())
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();
    match state
        .anthropophagy
        .store()
        .get_dossier(&project_name, &weights)
        .await
    {
        Ok(dossier) => (StatusCode::OK, Json(json!(dossier))),
        Err(AnthropophagyError::NotFound(m)) => json_error(StatusCode::NOT_FOUND, m),
        Err(AnthropophagyError::Validation(m)) => json_error(StatusCode::CONFLICT, m),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// GET /api/v1/anthropophagy/solution/:owner/:repo
pub async fn solution_path_handler(
    State(state): State<AppState>,
    AxumPath((owner, repo)): AxumPath<(String, String)>,
) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let raw = format!("{}/{}", owner.trim(), repo.trim());
    let project_name = normalize_project_name_arg(&raw);
    let cfg = state.anthropophagy.config().clone();
    let weights = run_blocking_cfg(move || cfg.load_scoring_weights())
        .await
        .ok()
        .and_then(|r| r.ok())
        .unwrap_or_default();
    match state
        .anthropophagy
        .store()
        .get_dossier(&project_name, &weights)
        .await
    {
        Ok(dossier) => (StatusCode::OK, Json(json!(dossier))),
        Err(AnthropophagyError::NotFound(m)) => json_error(StatusCode::NOT_FOUND, m),
        Err(AnthropophagyError::Validation(m)) => json_error(StatusCode::CONFLICT, m),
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
    let guard = state.acquire_passive_connection();
    let mut rx = state.anthropophagy.subscribe();
    let mut shutdown_rx = state.subscribe_shutdown();
    let (tx, out_rx) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(64);
    tokio::spawn(async move {
        let _guard = guard;
        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => break,
                res = rx.recv() => {
                    match res {
                        Ok(ev) => {
                            let data = serde_json::to_string(&ev).unwrap_or_default();
                            if tx.send(Ok(Event::default().data(data))).await.is_err() {
                                break;
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                            let resync = AnthropophagySseEvent::StreamResyncRequired { skipped };
                            let data = serde_json::to_string(&resync).unwrap_or_default();
                            if tx.send(Ok(Event::default().data(data))).await.is_err() {
                                break;
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        }
    });
    Sse::new(tokio_stream::wrappers::ReceiverStream::new(out_rx)).keep_alive(KeepAlive::new())
}

/// GET /api/v1/anthropophagy/config/models
pub async fn get_models_config_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let cfg = state.anthropophagy.config().clone();
    match run_blocking_cfg(move || cfg.load_stage_models()).await {
        Ok(Ok(cfg)) => (StatusCode::OK, Json(json!(cfg))),
        Ok(Err(e)) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

/// GET /api/v1/anthropophagy/config/weights
pub async fn get_weights_config_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let cfg = state.anthropophagy.config().clone();
    match run_blocking_cfg(move || cfg.load_scoring_weights()).await {
        Ok(Ok(w)) => (StatusCode::OK, Json(json!(w))),
        Ok(Err(e)) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

/// GET /api/v1/anthropophagy/config/canon
pub async fn get_canon_config_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let cfg = state.anthropophagy.config().clone();
    let ws_root = state.anthropophagy.workspace_root().to_path_buf();
    match run_blocking_cfg(move || {
        let focus = cfg.load_strategic_focus()?;
        let preview = compile_living_canon(Some(&ws_root), &focus);
        Ok::<_, AnthropophagyError>((focus, preview))
    })
    .await
    {
        Ok(Ok((focus, preview))) => (
            StatusCode::OK,
            Json(json!({
                "focus": focus,
                "preview": preview,
            })),
        ),
        Ok(Err(e)) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

/// GET /api/v1/anthropophagy/config/prompts
pub async fn get_prompts_config_handler(State(state): State<AppState>) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let cfg = state.anthropophagy.config().clone();
    match run_blocking_cfg(move || cfg.load_prompt_overrides()).await {
        Ok(Ok(ov)) => (StatusCode::OK, Json(json!(ov))),
        Ok(Err(e)) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

/// GET /api/v1/anthropophagy/health/sidecars
pub async fn sidecars_health_handler(
    State(state): State<AppState>,
    Query(params): Query<SidecarsHealthQueryParams>,
) -> impl IntoResponse {
    let _guard = state.acquire_passive_connection();
    let refresh = params.refresh.unwrap_or(false);
    let sidecars = state.anthropophagy.get_sidecars_health(refresh).await;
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

fn sanitize_download_slug(raw: &str) -> String {
    let slug: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = slug.trim_matches('_');
    if trimmed.is_empty() {
        "dossier".to_string()
    } else {
        trimmed.to_string()
    }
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
        let Some(raw_proj) = params
            .project_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return json_error(
                StatusCode::BAD_REQUEST,
                "project_name é obrigatório para exportação em Markdown.",
            )
            .into_response();
        };
        let norm_proj = normalize_project_name_arg(raw_proj);
        return match state.anthropophagy.export_dossier_markdown(&norm_proj).await {
            Ok(md) => {
                let filename = format!("spec_dossier_{}.md", sanitize_download_slug(&norm_proj));
                let disp = format!("attachment; filename=\"{filename}\"");
                (
                    StatusCode::OK,
                    [
                        (header::CONTENT_TYPE, "text/markdown; charset=utf-8".to_string()),
                        (header::CONTENT_DISPOSITION, disp),
                    ],
                    md,
                )
                    .into_response()
            }
            Err(AnthropophagyError::NotFound(m)) => {
                json_error(StatusCode::NOT_FOUND, m).into_response()
            }
            Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
        };
    }

    let view = match parse_optional_param("view", params.view) {
        Ok(v) => v.unwrap_or(AnthropophagyViewPreset::All),
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg).into_response(),
    };
    let license_policy = match parse_optional_param("license_policy", params.license_policy) {
        Ok(v) => v,
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg).into_response(),
    };

    let filter = AnthropophagyQueryFilterDto {
        view,
        search_query: params.search_query.or(params.q),
        batch_id: params.batch_id,
        license_policy,
        sort_by: params.sort_by,
        sort_desc: params.sort_desc.unwrap_or(true),
        limit: Some(500),
        ..Default::default()
    };

    if fmt == "csv" {
        return match state.anthropophagy.export_solutions_csv(filter).await {
            Ok(csv) => (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
                    (
                        header::CONTENT_DISPOSITION,
                        "attachment; filename=\"souls_anthropophagy.csv\"",
                    ),
                ],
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

    let mut run_id: Option<String> = None;
    let mut run_error: Option<String> = None;
    if (req.auto_radar || req.auto_triage) && !project_names.is_empty() {
        let target_stage = if req.auto_triage {
            RunTargetStage::UpToTriage
        } else {
            RunTargetStage::RadarOnly
        };
        match state
            .anthropophagy
            .start_background_run(BatchRunRequestDto {
                project_names: project_names.clone(),
                batch_id: Some(batch_id),
                target_stage,
                ..Default::default()
            })
            .await
        {
            Ok((id, _)) => run_id = Some(id),
            Err(e) => run_error = Some(e),
        }
    }

    let mut body = json!(EnqueueResultDto {
        enqueued_count,
        skipped_duplicates,
        invalid_entries,
        project_names,
    });
    if let Some(obj) = body.as_object_mut() {
        if let Some(id) = run_id {
            obj.insert("run_id".to_string(), Value::String(id));
        }
        if let Some(err) = run_error {
            obj.insert("run_error".to_string(), Value::String(err));
        }
    }

    (StatusCode::OK, Json(body))
}

fn extract_spreadsheet_id(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(pos) = trimmed.find("/spreadsheets/d/") {
        let rest = &trimmed[pos + "/spreadsheets/d/".len()..];
        let id = rest.split(['/', '?', '#']).next().unwrap_or("").trim();
        if !id.is_empty() {
            return id.to_string();
        }
    }
    trimmed.to_string()
}

fn parse_google_sheet_rows(rows: Vec<Vec<String>>) -> Vec<EnqueueRepoItemDto> {
    if rows.is_empty() {
        return Vec::new();
    }
    let first_lower: Vec<String> = rows[0]
        .iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();
    let header_url_col = first_lower.iter().position(|h| {
        matches!(
            h.as_str(),
            "repo_url" | "url" | "github" | "repository" | "repo" | "project_name" | "link"
        )
    });
    let (start_idx, url_col, tags_col, note_col) = if let Some(u_idx) = header_url_col {
        let t_idx = first_lower
            .iter()
            .position(|h| matches!(h.as_str(), "tags" | "user_tags" | "tag"));
        let n_idx = first_lower.iter().position(|h| {
            matches!(
                h.as_str(),
                "note" | "notes" | "intake_context_note" | "context" | "reason" | "motivo"
            )
        });
        (1usize, u_idx, t_idx, n_idx)
    } else {
        (0usize, 0usize, Some(1usize), Some(2usize))
    };

    let mut out = Vec::new();
    for row in rows.into_iter().skip(start_idx) {
        let Some(raw_url) = row
            .get(url_col)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let user_tags = tags_col
            .and_then(|i| row.get(i))
            .map(|t| {
                t.split([',', ';', '|', ' '])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let intake_context_note = note_col
            .and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        out.push(EnqueueRepoItemDto {
            repo_url: raw_url.to_string(),
            user_tags,
            intake_context_note,
        });
    }
    out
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
            let Some(raw_sheet) = req
                .spreadsheet_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    "spreadsheet_id (ID ou URL da planilha) é obrigatório para importar do Google Sheets.",
                );
            };
            let sheet_id = extract_spreadsheet_id(raw_sheet);
            let range = req
                .sheet_range
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("A1:Z500");

            let access_token = match state
                .google_hub
                .get_valid_access_token(req.account_id.as_deref())
                .await
            {
                Ok(tok) => tok,
                Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg),
            };

            let ws = GoogleWorkspaceClient::new();
            let rows = match ws.read_range(&access_token, &sheet_id, range).await {
                Ok(r) => r,
                Err(e) => {
                    return json_error(
                        StatusCode::BAD_GATEWAY,
                        format!("Falha ao ler Google Sheet '{sheet_id}': {e}"),
                    )
                }
            };
            parse_google_sheet_rows(rows)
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
    let req = match normalize_and_validate_run_request(req) {
        Ok(r) => r,
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg),
    };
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
    let req = match normalize_and_validate_run_request(req) {
        Ok(r) => r,
        Err(msg) => return json_error(StatusCode::BAD_REQUEST, msg),
    };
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
    Json(mut update): Json<HumanDecisionUpdateDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    update.project_name = normalize_project_name_arg(&update.project_name);
    if update.project_name.is_empty() {
        return json_error(StatusCode::BAD_REQUEST, "project_name é obrigatório.");
    }
    match state.anthropophagy.store().set_human_decision(&update).await {
        Ok(new_status) => {
            state
                .anthropophagy
                .emit_event(AnthropophagySseEvent::DecisionUpdated {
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
        Err(AnthropophagyError::NotFound(m)) => json_error(StatusCode::NOT_FOUND, m),
        Err(AnthropophagyError::Validation(m)) => json_error(StatusCode::CONFLICT, m),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// POST /api/v1/anthropophagy/decision/batch
pub async fn batch_decision_handler(
    State(state): State<AppState>,
    Json(mut batch): Json<BatchHumanDecisionDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    batch.project_names = batch
        .project_names
        .into_iter()
        .map(|p| normalize_project_name_arg(&p))
        .filter(|p| !p.is_empty())
        .collect();
    if batch.project_names.is_empty() {
        return json_error(
            StatusCode::BAD_REQUEST,
            "Informe ao menos um repositório em project_names.",
        );
    }

    let names_for_events = batch.project_names.clone();
    let decision = batch.decision;
    match state
        .anthropophagy
        .store()
        .batch_set_human_decision(&batch)
        .await
    {
        Ok(updated_count) => {
            if updated_count > 0 {
                let default_weights = ScoringWeightsDto::default();
                for proj in names_for_events {
                    if let Ok(dossier) = state
                        .anthropophagy
                        .store()
                        .get_dossier(&proj, &default_weights)
                        .await
                    {
                        state.anthropophagy.emit_event(
                            AnthropophagySseEvent::DecisionUpdated {
                                project_name: proj,
                                decision,
                                new_status: dossier.solution.pipeline_status,
                            },
                        );
                    }
                }
            }
            (
                StatusCode::OK,
                Json(json!({
                    "status": "success",
                    "updated_count": updated_count,
                    "decision": decision,
                })),
            )
        }
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// POST /api/v1/anthropophagy/promote
pub async fn promote_handler(
    State(state): State<AppState>,
    Json(req): Json<PromoteRequestPayload>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let project_name = normalize_project_name_arg(&req.project_name);
    if project_name.is_empty() {
        return json_error(StatusCode::BAD_REQUEST, "project_name é obrigatório.");
    }
    let cfg = state.anthropophagy.config().clone();
    let weights = run_blocking_cfg(move || cfg.load_scoring_weights())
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
        Err(AnthropophagyError::NotFound(m)) => return json_error(StatusCode::NOT_FOUND, m),
        Err(e) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };

    let force = req.force.unwrap_or(false);
    if let Err(msg) = check_promotion_eligibility(&dossier.solution, force) {
        return json_error(StatusCode::CONFLICT, msg);
    }

    let now = Utc::now().timestamp();
    let include_epistemic = req.include_epistemic.unwrap_or(true);
    match state
        .memory
        .promote_anthropophagy_to_memory(&dossier.solution, include_epistemic, None, now)
        .await
    {
        Ok(report) => (
            StatusCode::OK,
            Json(json!({ "status": "success", "report": report })),
        ),
        Err(MemoryError::OntologyViolation { reason, .. }) => {
            json_error(StatusCode::CONFLICT, reason)
        }
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

fn validate_stage_matrix_cli_providers(matrix: &StageModelMatrixDto) -> Result<(), String> {
    for binding in &matrix.bindings {
        if binding.mode == StageExecutionMode::AgenticCli {
            validate_agentic_cli_provider(binding.provider_id.as_deref())
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// POST /api/v1/anthropophagy/config/models
pub async fn post_models_config_handler(
    State(state): State<AppState>,
    Json(payload): Json<ModelsConfigUpdatePayload>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let cfg = state.anthropophagy.config().clone();
    if let Some(preset) = payload.preset {
        return match run_blocking_cfg(move || cfg.apply_stage_preset(preset)).await {
            Ok(Ok(matrix)) => (StatusCode::OK, Json(json!(matrix))),
            Ok(Err(e)) => json_error(StatusCode::BAD_REQUEST, e.to_string()),
            Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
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

    if let Err(msg) = validate_stage_matrix_cli_providers(&matrix) {
        return json_error(StatusCode::BAD_REQUEST, msg);
    }

    let matrix_save = matrix.clone();
    match run_blocking_cfg(move || cfg.save_stage_models(&matrix_save)).await {
        Ok(Ok(())) => (StatusCode::OK, Json(json!(matrix))),
        Ok(Err(e)) => json_error(StatusCode::BAD_REQUEST, e.to_string()),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

/// POST /api/v1/anthropophagy/config/weights
pub async fn post_weights_config_handler(
    State(state): State<AppState>,
    Json(weights): Json<ScoringWeightsDto>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let cfg = state.anthropophagy.config().clone();
    let w_save = weights.clone();
    match run_blocking_cfg(move || cfg.save_scoring_weights(&w_save)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return json_error(StatusCode::BAD_REQUEST, e.to_string()),
        Err(e) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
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
    let cfg = state.anthropophagy.config().clone();
    let ws_root = state.anthropophagy.workspace_root().to_path_buf();
    let f_save = focus.clone();
    match run_blocking_cfg(move || {
        cfg.save_strategic_focus(&f_save)?;
        let saved = cfg.load_strategic_focus().unwrap_or(f_save);
        let preview = compile_living_canon(Some(&ws_root), &saved);
        Ok::<_, AnthropophagyError>((saved, preview))
    })
    .await
    {
        Ok(Ok((saved, preview))) => (
            StatusCode::OK,
            Json(json!({
                "status": "success",
                "focus": saved,
                "preview": preview,
            })),
        ),
        Ok(Err(e)) => json_error(StatusCode::BAD_REQUEST, e.to_string()),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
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
    let cfg = state.anthropophagy.config().clone();
    if body.reset == Some(true) {
        return match run_blocking_cfg(move || cfg.reset_prompt_overrides()).await {
            Ok(Ok(reset)) => (StatusCode::OK, Json(json!(reset))),
            Ok(Err(e)) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
            Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
        };
    }

    let ov = body.overrides.clone();
    match run_blocking_cfg(move || {
        cfg.save_prompt_overrides(&ov)?;
        let saved = cfg.load_prompt_overrides().unwrap_or(ov);
        Ok::<_, AnthropophagyError>(saved)
    })
    .await
    {
        Ok(Ok(saved)) => (StatusCode::OK, Json(json!(saved))),
        Ok(Err(e)) => json_error(StatusCode::BAD_REQUEST, e.to_string()),
        Err(e) => json_error(StatusCode::INTERNAL_SERVER_ERROR, e),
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
