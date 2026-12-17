//! Shared helpers for directory HTTP handlers.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use neohub_audit::{AuditLog, AuditResult, NewEvent};
use neohub_directory::DirectoryError;
use neohub_identity::Principal;
use serde::Serialize;
use serde_json::Value;

use crate::{ApiError, AppState};

pub(crate) fn directory_error(error: DirectoryError) -> ApiError {
    match error {
        DirectoryError::Database(error) => {
            tracing::error!(%error, "directory database operation failed");
            ApiError::internal()
        }
        DirectoryError::NotFound => ApiError::not_found(),
        DirectoryError::Conflict(detail) => ApiError::conflict(detail),
        DirectoryError::Validation(errors) => ApiError::validation(errors),
        DirectoryError::PreconditionFailed => ApiError::precondition_failed(),
        DirectoryError::StepUpRequired => ApiError::step_up_required(),
    }
}

pub(crate) fn parse_if_match(headers: &HeaderMap) -> Result<i64, ApiError> {
    let Some(value) = headers.get(header::IF_MATCH) else {
        return Err(ApiError::precondition_required());
    };
    let raw = value
        .to_str()
        .map_err(|_| ApiError::precondition_failed())?
        .trim();
    let raw = raw.strip_prefix("W/").unwrap_or(raw).trim();
    let raw = raw
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(raw);
    raw.parse::<i64>()
        .ok()
        .filter(|revision| *revision > 0)
        .ok_or_else(ApiError::precondition_failed)
}

pub(crate) fn etag(revision: i64) -> String {
    format!("\"{revision}\"")
}

pub(crate) fn json_with_etag<T: Serialize>(
    status: StatusCode,
    body: &T,
    revision: i64,
) -> Response {
    let mut response = (status, Json(body)).into_response();
    if let Ok(value) = HeaderValue::from_str(&etag(revision)) {
        response.headers_mut().insert(header::ETAG, value);
    }
    response
}

pub(crate) fn with_location(mut response: Response, location: &str) -> Response {
    if let Ok(value) = HeaderValue::from_str(location) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    response
}

pub(crate) fn fresh_step_up(principal: &Principal) -> bool {
    if principal.aal < 2 {
        return false;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
        });
    let age = now.saturating_sub(principal.auth_time);
    (0..=15 * 60).contains(&age)
}

pub(crate) async fn record_audit(
    state: &AppState,
    headers: &HeaderMap,
    principal: &Principal,
    action: &str,
    target: Option<&str>,
    metadata: Value,
) {
    let request_id = headers
        .get("x-request-id")
        .and_then(|value| value.to_str().ok());
    let log = AuditLog::new(state.pool().clone());
    if let Err(error) = log
        .record(NewEvent {
            actor: Some(&principal.subject),
            action,
            target,
            result: AuditResult::Allowed,
            request_id,
            metadata,
        })
        .await
    {
        tracing::warn!(%error, action, "cannot write audit event");
    }
}
