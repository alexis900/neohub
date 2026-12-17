//! Installation HTTP handlers.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use neohub_directory::{DirectoryService, InstallationFilter, NewInstallation, UpdateInstallation};
use uuid::Uuid;

use super::support::{
    directory_error, json_with_etag, parse_if_match, record_audit, with_location,
};
use crate::{ApiError, AppState, CurrentPrincipal};

/// Lists installations with filters and cursor pagination.
pub(crate) async fn list(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Query(filter): Query<InstallationFilter>,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let page = service
        .list_installations(&principal.organization_id, &filter)
        .await
        .map_err(directory_error)?;
    Ok(Json(page).into_response())
}

/// Creates an installation for an application in an environment.
pub(crate) async fn create(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    headers: HeaderMap,
    Json(input): Json<NewInstallation>,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let installation = service
        .create_installation(&principal.organization_id, &input)
        .await
        .map_err(directory_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "directory.installation.created",
        Some(&installation.id.to_string()),
        serde_json::json!({
            "application_id": installation.application_id.to_string(),
            "environment_key": installation.environment_key
        }),
    )
    .await;
    let response = json_with_etag(StatusCode::CREATED, &installation, installation.revision);
    Ok(with_location(
        response,
        &format!("/v1/installations/{}", installation.id),
    ))
}

/// Returns one installation.
pub(crate) async fn get(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let installation = service
        .get_installation(&principal.organization_id, id)
        .await
        .map_err(directory_error)?;
    Ok(json_with_etag(
        StatusCode::OK,
        &installation,
        installation.revision,
    ))
}

/// Updates an installation.
pub(crate) async fn update(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<UpdateInstallation>,
) -> Result<Response, ApiError> {
    let expected = parse_if_match(&headers)?;
    let service = DirectoryService::new(state.pool().clone());
    let installation = service
        .update_installation(&principal.organization_id, id, expected, &input)
        .await
        .map_err(directory_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "directory.installation.updated",
        Some(&id.to_string()),
        serde_json::json!({"status": installation.status}),
    )
    .await;
    Ok(json_with_etag(
        StatusCode::OK,
        &installation,
        installation.revision,
    ))
}

/// Deletes an installation.
pub(crate) async fn delete(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let expected = parse_if_match(&headers)?;
    let service = DirectoryService::new(state.pool().clone());
    service
        .delete_installation(&principal.organization_id, id, expected)
        .await
        .map_err(directory_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "directory.installation.deleted",
        Some(&id.to_string()),
        serde_json::json!({}),
    )
    .await;
    Ok(StatusCode::NO_CONTENT.into_response())
}
