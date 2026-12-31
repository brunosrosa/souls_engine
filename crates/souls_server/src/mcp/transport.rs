//! # Axum MCP Dual-Mount Transport (`souls_server::mcp::transport`)
//!
//! Exposes both modern Streamable HTTP (`/mcp` endpoint) and legacy HTTP+SSE (`/sse` & `/messages`).

use std::collections::HashMap;
use std::convert::Infallible;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Json, Response};
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tracing::{debug, info, warn};

use crate::mcp::dispatcher::dispatch_jsonrpc;
use crate::mcp::session::MCP_KEEP_ALIVE_INTERVAL;
use crate::state::AppState;

/// Explicit request body ceiling applied to `/mcp` and `/messages` (4 MiB).
pub const MCP_MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
/// Maximum permitted length for `Mcp-Session-Id` header or `sessionId` query parameter.
pub const MCP_MAX_SESSION_ID_LEN: usize = 128;
/// Maximum number of query parameters accepted on legacy `/messages`.
const MCP_MAX_QUERY_PARAMS: usize = 8;

/// Validates an MCP session identifier fail-closed against length and unsafe characters.
pub fn validate_mcp_session_id(raw: &str, from_header: bool) -> Result<(), (StatusCode, &'static str)> {
    if raw.len() > MCP_MAX_SESSION_ID_LEN {
        let code = if from_header {
            StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE
        } else {
            StatusCode::BAD_REQUEST
        };
        return Err((code, "MCP session ID exceeds maximum allowed length"));
    }
    if raw.is_empty()
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "Invalid MCP session ID format (allowed: ASCII alphanumeric, '-', '_')",
        ));
    }
    Ok(())
}

fn extract_optional_header_session_id(
    headers: &HeaderMap,
) -> Result<Option<String>, (StatusCode, &'static str)> {
    let Some(value) = headers.get("Mcp-Session-Id") else {
        return Ok(None);
    };
    let s = value.to_str().map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            "Mcp-Session-Id header must be valid ASCII/UTF-8",
        )
    })?;
    validate_mcp_session_id(s, true)?;
    Ok(Some(s.to_string()))
}

/// POST /mcp — Modern Streamable HTTP JSON-RPC handler (MCP 2025-03-26+).
pub async fn mcp_post_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<Value>,
) -> Response {
    let _guard = state.acquire_connection();

    let session_id = match extract_optional_header_session_id(&headers) {
        Ok(id) => id,
        Err((status, msg)) => return (status, Json(json!({ "error": msg }))).into_response(),
    };

    debug!("Streamable HTTP POST /mcp received (session: {session_id:?})");

    if let Some(resp) = dispatch_jsonrpc(&state, payload, session_id.as_deref()).await {
        (StatusCode::OK, Json(resp)).into_response()
    } else {
        (StatusCode::ACCEPTED, Json(json!({}))).into_response()
    }
}

/// GET /mcp — Modern Streamable HTTP SSE stream handler.
pub async fn mcp_get_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    let guard = state.acquire_connection();

    let session_id = match extract_optional_header_session_id(&headers) {
        Ok(id) => id,
        Err((status, msg)) => return (status, Json(json!({ "error": msg }))).into_response(),
    };

    let (tx, rx) = mpsc::channel::<Event>(128);

    let session = if let Some(ref id) = session_id {
        if let Some(existing) = state.mcp_sessions.get_session(id).await {
            existing
        } else {
            state.mcp_sessions.create_session(tx).await
        }
    } else {
        state.mcp_sessions.create_session(tx).await
    };

    info!("Streamable HTTP GET /mcp connected for session: {}", session.session_id);

    let (out_tx, out_rx) = mpsc::channel::<Result<Event, Infallible>>(128);
    let mut shutdown_rx = state.subscribe_shutdown();
    tokio::spawn(async move {
        let _guard = guard;
        let mut rx = rx;
        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => break,
                maybe_ev = rx.recv() => {
                    match maybe_ev {
                        Some(ev) => {
                            if out_tx.send(Ok(ev)).await.is_err() {
                                break;
                            }
                        }
                        None => break,
                    }
                }
            }
        }
    });

    Sse::new(ReceiverStream::new(out_rx))
        .keep_alive(
            KeepAlive::new()
                .interval(MCP_KEEP_ALIVE_INTERVAL)
                .text("keepalive"),
        )
        .into_response()
}

/// GET /sse — Legacy MCP HTTP+SSE stream initiation (MCP 2024-11-05).
pub async fn sse_legacy_handler(
    State(state): State<AppState>,
) -> Response {
    let guard = state.acquire_connection();

    let (tx, rx) = mpsc::channel::<Event>(128);
    let session = state.mcp_sessions.create_session(tx.clone()).await;
    let sess_id = session.session_id.clone();

    info!("Legacy MCP GET /sse connected; assigned session: {sess_id}");

    // Emit initial endpoint handshake event as mandated by MCP 2024-11-05
    let endpoint_url = format!("/messages?sessionId={sess_id}");
    let initial_event = Event::default().event("endpoint").data(endpoint_url);

    let _ = tx.send(initial_event).await;

    let (out_tx, out_rx) = mpsc::channel::<Result<Event, Infallible>>(128);
    let mut shutdown_rx = state.subscribe_shutdown();
    tokio::spawn(async move {
        let _guard = guard;
        let mut rx = rx;
        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => break,
                maybe_ev = rx.recv() => {
                    match maybe_ev {
                        Some(ev) => {
                            if out_tx.send(Ok(ev)).await.is_err() {
                                break;
                            }
                        }
                        None => break,
                    }
                }
            }
        }
    });

    Sse::new(ReceiverStream::new(out_rx))
        .keep_alive(
            KeepAlive::new()
                .interval(MCP_KEEP_ALIVE_INTERVAL)
                .text("keepalive"),
        )
        .into_response()
}

/// POST /messages — Legacy MCP HTTP+SSE message receiver (MCP 2024-11-05).
pub async fn messages_legacy_handler(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
    Json(payload): Json<Value>,
) -> Response {
    let _guard = state.acquire_connection();

    if params.len() > MCP_MAX_QUERY_PARAMS {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "Too many query parameters" })),
        )
            .into_response();
    }

    let session_id = match params.get("sessionId") {
        Some(s) => {
            if let Err((status, msg)) = validate_mcp_session_id(s, false) {
                return (status, Json(json!({ "error": msg }))).into_response();
            }
            s.clone()
        }
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "Missing sessionId query parameter" })),
            )
                .into_response();
        }
    };

    debug!("Legacy POST /messages received for session: {session_id}");

    // Verify session exists
    let session = match state.mcp_sessions.get_session(&session_id).await {
        Some(s) => s,
        None => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({ "error": format!("Session not found: {session_id}") })),
            )
                .into_response();
        }
    };

    // Dispatch JSON-RPC
    let response_opt = dispatch_jsonrpc(&state, payload, Some(&session_id)).await;

    if let Some(resp) = response_opt {
        let resp_str = serde_json::to_string(&resp).unwrap_or_default();
        let event = Event::default().event("message").data(resp_str);

        if let Err(e) = session.tx.send(event).await {
            warn!("Failed to deliver message to SSE stream for {session_id}: {e}");
        }
    }

    (StatusCode::ACCEPTED, "Accepted").into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn test_validate_mcp_session_id_accepts_valid_and_rejects_malformed() {
        assert!(validate_mcp_session_id("mcp-1a2b3c-1", true).is_ok());
        assert!(validate_mcp_session_id("sess_OK-09", false).is_ok());
        assert!(validate_mcp_session_id(&"a".repeat(MCP_MAX_SESSION_ID_LEN), true).is_ok());

        let too_long = "a".repeat(MCP_MAX_SESSION_ID_LEN + 1);
        assert_eq!(
            validate_mcp_session_id(&too_long, true).unwrap_err().0,
            StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE
        );
        assert_eq!(
            validate_mcp_session_id(&too_long, false).unwrap_err().0,
            StatusCode::BAD_REQUEST
        );

        for bad in ["", "bad id", "../escape", "abc;drop", "id\r\nheader"] {
            assert_eq!(
                validate_mcp_session_id(bad, true).unwrap_err().0,
                StatusCode::BAD_REQUEST,
                "expected 400 for {bad:?}"
            );
        }
    }

    #[test]
    fn test_extract_optional_header_session_id_rejects_non_utf8_and_oversized() {
        let empty = HeaderMap::new();
        assert_eq!(extract_optional_header_session_id(&empty).unwrap(), None);

        let mut ok_headers = HeaderMap::new();
        ok_headers.insert("Mcp-Session-Id", HeaderValue::from_static("mcp-abc-1"));
        assert_eq!(
            extract_optional_header_session_id(&ok_headers).unwrap(),
            Some("mcp-abc-1".to_string())
        );

        let mut bad_bytes = HeaderMap::new();
        bad_bytes.insert(
            "Mcp-Session-Id",
            HeaderValue::from_bytes(&[0xFF, 0xFE]).expect("header bytes"),
        );
        assert_eq!(
            extract_optional_header_session_id(&bad_bytes)
                .unwrap_err()
                .0,
            StatusCode::BAD_REQUEST
        );

        let mut oversized = HeaderMap::new();
        let long_val = "x".repeat(MCP_MAX_SESSION_ID_LEN + 1);
        oversized.insert(
            "Mcp-Session-Id",
            HeaderValue::from_str(&long_val).expect("ascii header"),
        );
        assert_eq!(
            extract_optional_header_session_id(&oversized)
                .unwrap_err()
                .0,
            StatusCode::REQUEST_HEADER_FIELDS_TOO_LARGE
        );
    }
}
