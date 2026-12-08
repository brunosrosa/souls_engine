//! Dev-only Symbiotic UI Studio endpoints (`v0.9.8` Etapa 0).
//!
//! Isolated behind [`is_dev_studio_enabled`]: returns `404 Not Found` on end-user
//! release installations where no repository workspace (`.git` / `Cargo.toml`) is present
//! unless explicitly enabled via `SOULS_DEV_STUDIO=1`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::state::AppState;

const STUDIO_OVERLAY_JS: &str = include_str!("../templates/scripts/studio_overlay.js");
const MAX_STUDIO_SNAPSHOT_BYTES: usize = 512 * 1024;

/// Pure deterministic gate deciding whether the dev-only Studio overlay is active.
#[must_use]
pub fn is_dev_studio_enabled_with(
    env_flag: Option<&str>,
    has_dev_workspace: bool,
    is_debug_build: bool,
) -> bool {
    if let Some(raw) = env_flag {
        match raw.trim().to_ascii_lowercase().as_str() {
            "0" | "false" | "off" | "no" => return false,
            "1" | "true" | "on" | "yes" => return true,
            _ => {}
        }
    }
    is_debug_build || has_dev_workspace
}

/// Checks if the dev-only Symbiotic Studio overlay is enabled in the current process.
#[must_use]
pub fn is_dev_studio_enabled() -> bool {
    let env_flag = std::env::var("SOULS_DEV_STUDIO").ok();
    let ws = souls_core::paths::workspace_root();
    let has_dev_workspace = ws.join(".git").exists() || ws.join("Cargo.toml").exists();
    is_dev_studio_enabled_with(
        env_flag.as_deref(),
        has_dev_workspace,
        cfg!(debug_assertions),
    )
}

fn studio_reviews_dir() -> PathBuf {
    souls_core::paths::data_dir().join("studio_reviews")
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StudioReorderItem {
    pub tab: String,
    pub selector: String,
    pub from_index: usize,
    pub to_index: usize,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StudioTextEditItem {
    pub tab: String,
    pub selector: String,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StudioPinItem {
    pub id: u32,
    pub tab: String,
    pub selector: String,
    pub text_preview: String,
    pub note: String,
    #[serde(default)]
    pub rect: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StudioReviewSnapshot {
    #[serde(default)]
    pub active_tab: String,
    #[serde(default)]
    pub ui_mode: String,
    #[serde(default)]
    pub viewport: Value,
    #[serde(default)]
    pub reorders: Vec<StudioReorderItem>,
    #[serde(default)]
    pub text_edits: Vec<StudioTextEditItem>,
    #[serde(default)]
    pub pins: Vec<StudioPinItem>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub created_at_utc: String,
}

fn write_atomic_json(target: &Path, payload: &str) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create studio_reviews dir: {e}"))?;
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("studio.json");
    let tmp = target.with_file_name(format!(".{file_name}.{stamp}.tmp"));
    fs::write(&tmp, payload.as_bytes())
        .map_err(|e| format!("failed to write temporary studio snapshot: {e}"))?;
    if let Err(err) = fs::rename(&tmp, target) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("failed to commit studio snapshot atomically: {err}"));
    }
    Ok(())
}

/// `GET /api/v1/dev/studio/status`
pub async fn studio_status_handler(State(_state): State<AppState>) -> Response {
    if !is_dev_studio_enabled() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let dir = studio_reviews_dir();
    (
        StatusCode::OK,
        Json(json!({
            "enabled": true,
            "reviews_dir": dir.to_string_lossy(),
        })),
    )
        .into_response()
}

/// `GET /dev/studio.js`
pub async fn studio_js_handler(State(_state): State<AppState>) -> Response {
    if !is_dev_studio_enabled() {
        return StatusCode::NOT_FOUND.into_response();
    }
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/javascript; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        STUDIO_OVERLAY_JS,
    )
        .into_response()
}

/// `POST /api/v1/dev/studio/snapshot`
pub async fn studio_snapshot_post_handler(
    State(_state): State<AppState>,
    body: Bytes,
) -> Response {
    if !is_dev_studio_enabled() {
        return StatusCode::NOT_FOUND.into_response();
    }
    if body.len() > MAX_STUDIO_SNAPSHOT_BYTES {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({
                "status": "error",
                "message": "Snapshot excede o limite máximo de 512 KB."
            })),
        )
            .into_response();
    }

    let snapshot: StudioReviewSnapshot = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "status": "error",
                    "message": format!("JSON inválido no snapshot do Estúdio: {err}")
                })),
            )
                .into_response();
        }
    };

    let serialized = match serde_json::to_string_pretty(&snapshot) {
        Ok(s) => format!("{s}\n"),
        Err(err) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "status": "error",
                    "message": format!("Falha ao serializar snapshot: {err}")
                })),
            )
                .into_response();
        }
    };

    let dir = studio_reviews_dir();
    let latest_path = dir.join("latest.json");
    let epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dated_path = dir.join(format!("review_{epoch}.json"));

    if let Err(err) = write_atomic_json(&latest_path, &serialized) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "status": "error", "message": err })),
        )
            .into_response();
    }
    if let Err(err) = write_atomic_json(&dated_path, &serialized) {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "status": "error", "message": err })),
        )
            .into_response();
    }

    (
        StatusCode::OK,
        Json(json!({
            "status": "saved",
            "latest_path": latest_path.to_string_lossy(),
            "dated_path": dated_path.to_string_lossy(),
            "counts": {
                "reorders": snapshot.reorders.len(),
                "text_edits": snapshot.text_edits.len(),
                "pins": snapshot.pins.len()
            }
        })),
    )
        .into_response()
}

/// `GET /api/v1/dev/studio/latest`
pub async fn studio_latest_get_handler(State(_state): State<AppState>) -> Response {
    if !is_dev_studio_enabled() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let latest_path = studio_reviews_dir().join("latest.json");
    if !latest_path.exists() {
        return (StatusCode::OK, Json(json!({ "status": "empty" }))).into_response();
    }
    match fs::read_to_string(&latest_path) {
        Ok(raw) => match serde_json::from_str::<Value>(&raw) {
            Ok(val) => (
                StatusCode::OK,
                Json(json!({
                    "status": "ok",
                    "latest_path": latest_path.to_string_lossy(),
                    "snapshot": val
                })),
            )
                .into_response(),
            Err(err) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "status": "error", "message": format!("JSON corrompido: {err}") })),
            )
                .into_response(),
        },
        Err(err) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "status": "error", "message": format!("Falha ao ler latest.json: {err}") })),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{to_bytes, Body};
    use axum::http::Request;
    use tower::ServiceExt;

    struct TempTestDir(PathBuf);

    impl TempTestDir {
        fn new(prefix: &str) -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "{prefix}_{}_{}",
                std::process::id(),
                stamp
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_dev_studio_gate_matrix() {
        assert!(!is_dev_studio_enabled_with(Some("0"), true, true));
        assert!(!is_dev_studio_enabled_with(Some("false"), true, true));
        assert!(!is_dev_studio_enabled_with(Some("off"), true, true));

        assert!(is_dev_studio_enabled_with(Some("1"), false, false));
        assert!(is_dev_studio_enabled_with(Some("true"), false, false));

        assert!(!is_dev_studio_enabled_with(None, false, false));
        assert!(is_dev_studio_enabled_with(None, true, false));
        assert!(is_dev_studio_enabled_with(None, false, true));
    }

    #[tokio::test]
    async fn test_dev_studio_routes_disabled_and_snapshot_roundtrip() {
        let prev_studio = std::env::var("SOULS_DEV_STUDIO").ok();
        let prev_data = std::env::var("SOULS_DATA_DIR").ok();

        let tmp = TempTestDir::new("souls_studio_test");
        std::env::set_var("SOULS_DATA_DIR", tmp.path());

        let state = crate::tests::create_test_state().await;
        let app = crate::routes::build_router(state);

        // 1. Explicitly disabled -> all routes return 404 Not Found
        std::env::set_var("SOULS_DEV_STUDIO", "0");
        for (method, uri) in [
            ("GET", "/api/v1/dev/studio/status"),
            ("GET", "/dev/studio.js"),
            ("GET", "/api/v1/dev/studio/latest"),
            ("POST", "/api/v1/dev/studio/snapshot"),
        ] {
            let req = Request::builder()
                .uri(uri)
                .method(method)
                .body(Body::empty())
                .unwrap();
            let resp = app.clone().oneshot(req).await.unwrap();
            assert_eq!(resp.status(), StatusCode::NOT_FOUND, "expected 404 on {method} {uri}");
        }

        // 2. Enabled -> status, js, POST snapshot, GET latest work end-to-end
        std::env::set_var("SOULS_DEV_STUDIO", "1");

        let resp_status = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/dev/studio/status")
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_status.status(), StatusCode::OK);

        let resp_js = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/dev/studio.js")
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_js.status(), StatusCode::OK);
        let js_bytes = to_bytes(resp_js.into_body(), usize::MAX).await.unwrap();
        let js_text = String::from_utf8(js_bytes.to_vec()).unwrap();
        assert!(js_text.contains("SOULS_DEV_STUDIO_OVERLAY"));

        let payload = serde_json::json!({
            "active_tab": "tab-overview",
            "ui_mode": "simple",
            "viewport": { "width": 1440, "height": 900 },
            "reorders": [
                { "tab": "tab-overview", "selector": ".card", "from_index": 0, "to_index": 1, "label": "Card" }
            ],
            "text_edits": [
                { "tab": "tab-overview", "selector": "#hero-brain-model", "before": "Old", "after": "New" }
            ],
            "pins": [
                { "id": 1, "tab": "tab-overview", "selector": "#btn-tab-overview", "text_preview": "Início", "note": "Simplificar" }
            ],
            "notes": "Teste unitário",
            "created_at_utc": "2026-12-08T00:00:00Z"
        });

        let resp_post = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/dev/studio/snapshot")
                    .method("POST")
                    .header("content-type", "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_post.status(), StatusCode::OK);
        let post_bytes = to_bytes(resp_post.into_body(), usize::MAX).await.unwrap();
        let post_json: Value = serde_json::from_slice(&post_bytes).unwrap();
        assert_eq!(post_json["status"], "saved");
        assert_eq!(post_json["counts"]["reorders"], 1);
        assert_eq!(post_json["counts"]["text_edits"], 1);
        assert_eq!(post_json["counts"]["pins"], 1);
        assert!(tmp.path().join("studio_reviews").join("latest.json").exists());

        let resp_latest = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/dev/studio/latest")
                    .method("GET")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_latest.status(), StatusCode::OK);
        let latest_bytes = to_bytes(resp_latest.into_body(), usize::MAX).await.unwrap();
        let latest_json: Value = serde_json::from_slice(&latest_bytes).unwrap();
        assert_eq!(latest_json["status"], "ok");
        assert_eq!(latest_json["snapshot"]["active_tab"], "tab-overview");

        // Restore env
        match prev_studio {
            Some(v) => std::env::set_var("SOULS_DEV_STUDIO", v),
            None => std::env::remove_var("SOULS_DEV_STUDIO"),
        }
        match prev_data {
            Some(v) => std::env::set_var("SOULS_DATA_DIR", v),
            None => std::env::remove_var("SOULS_DATA_DIR"),
        }
    }
}
