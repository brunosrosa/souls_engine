//! Reversible Pseudonymization Customs endpoints (`/api/v1/privacy/*`).
//!
//! Protects sensitive Portuguese/Brazilian personal, banking, and secret entities
//! in volatile RAM sessions before text is dispatched to paid economical cloud APIs.

use axum::{
    extract::{Path as AxumPath, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use serde_json::json;

use crate::state::AppState;

/// Request payload for `POST /api/v1/privacy/pseudonymize`.
#[derive(Debug, Deserialize)]
pub struct PseudonymizeRequest {
    pub text: String,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub owner_names: Vec<String>,
    #[serde(default)]
    pub extra_people: Vec<String>,
    #[serde(default)]
    pub extra_institutions: Vec<String>,
    #[serde(default)]
    pub mask_monetary_values: Option<bool>,
}

/// Request payload for `POST /api/v1/privacy/rehydrate`.
#[derive(Debug, Deserialize)]
pub struct RehydrateRequest {
    pub session_id: String,
    pub text: String,
}

/// `POST /api/v1/privacy/pseudonymize`
pub async fn pseudonymize_handler(
    State(state): State<AppState>,
    Json(req): Json<PseudonymizeRequest>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let mut cfg = souls_core::load_local_privacy_aliases(&souls_core::paths::config_dir());

    for name in req.owner_names {
        if !name.trim().is_empty() && !cfg.owner_names.iter().any(|x| x.eq_ignore_ascii_case(&name))
        {
            cfg.owner_names.push(name);
        }
    }
    for person in req.extra_people {
        if !person.trim().is_empty()
            && !cfg.extra_people.iter().any(|x| x.eq_ignore_ascii_case(&person))
        {
            cfg.extra_people.push(person);
        }
    }
    for inst in req.extra_institutions {
        if !inst.trim().is_empty()
            && !cfg
                .extra_institutions
                .iter()
                .any(|x| x.eq_ignore_ascii_case(&inst))
        {
            cfg.extra_institutions.push(inst);
        }
    }
    if let Some(mask) = req.mask_monetary_values {
        cfg.mask_monetary_values = mask;
    }

    let dto = state.pseudonym_store.pseudonymize(
        req.session_id.as_deref(),
        &req.text,
        &cfg,
        req.dry_run,
    );
    (StatusCode::OK, Json(dto))
}

/// `POST /api/v1/privacy/rehydrate`
pub async fn rehydrate_handler(
    State(state): State<AppState>,
    Json(req): Json<RehydrateRequest>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    match state.pseudonym_store.rehydrate(&req.session_id, &req.text) {
        Some(restored) => (
            StatusCode::OK,
            Json(json!({
                "status": "success",
                "session_id": req.session_id,
                "text": restored,
            })),
        ),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "status": "not_found",
                "session_id": req.session_id,
                "message": "Privacy session unknown or expired.",
            })),
        ),
    }
}

/// `DELETE /api/v1/privacy/session/:id`
pub async fn purge_session_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    let _guard = state.acquire_connection();
    let purged = state.pseudonym_store.purge_session(&id);
    (
        StatusCode::OK,
        Json(json!({
            "status": "success",
            "session_id": id,
            "purged": purged,
        })),
    )
}
