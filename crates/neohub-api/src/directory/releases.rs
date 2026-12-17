//! Application release HTTP handlers.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use neohub_directory::{DirectoryService, NewRelease, Page};
use uuid::Uuid;

use super::support::{directory_error, record_audit};
use crate::{ApiError, AppState, CurrentPrincipal};

/// Lists releases of an application.
pub(crate) async fn list(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let releases = service
        .list_releases(&principal.organization_id, id)
        .await
        .map_err(directory_error)?;
    Ok(Json(Page {
        items: releases,
        next_cursor: None,
    })
    .into_response())
}

/// Registers a release for an application.
pub(crate) async fn create(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<NewRelease>,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let release = service
        .create_release(&principal.organization_id, id, &input)
        .await
        .map_err(directory_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "directory.release.created",
        Some(&release.id.to_string()),
        serde_json::json!({
            "application_id": id.to_string(),
            "version": release.version,
            "channel": release.channel
        }),
    )
    .await;
    Ok((StatusCode::CREATED, Json(release)).into_response())
}
