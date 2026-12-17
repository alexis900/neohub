//! Environment HTTP handlers.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use neohub_directory::{DirectoryService, NewEnvironment, Page, UpdateEnvironment};
use uuid::Uuid;

use super::support::{
    directory_error, json_with_etag, parse_if_match, record_audit, with_location,
};
use crate::{ApiError, AppState, CurrentPrincipal};

/// Lists environments.
pub(crate) async fn list(
    State(state): State<AppState>,
    _principal: CurrentPrincipal,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let environments = service.list_environments().await.map_err(directory_error)?;
    Ok(Json(Page {
        items: environments,
        next_cursor: None,
    })
    .into_response())
}

/// Returns one environment.
pub(crate) async fn get(
    State(state): State<AppState>,
    _principal: CurrentPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let environment = service.get_environment(id).await.map_err(directory_error)?;
    Ok(json_with_etag(
        StatusCode::OK,
        &environment,
        environment.revision,
    ))
}

/// Creates an environment.
pub(crate) async fn create(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    headers: HeaderMap,
    Json(input): Json<NewEnvironment>,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let environment = service
        .create_environment(&input)
        .await
        .map_err(directory_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "directory.environment.created",
        Some(&environment.id.to_string()),
        serde_json::json!({"key": environment.key}),
    )
    .await;
    let response = json_with_etag(StatusCode::CREATED, &environment, environment.revision);
    Ok(with_location(
        response,
        &format!("/v1/environments/{}", environment.id),
    ))
}

/// Updates an environment.
pub(crate) async fn update(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<UpdateEnvironment>,
) -> Result<Response, ApiError> {
    let expected = parse_if_match(&headers)?;
    let service = DirectoryService::new(state.pool().clone());
    let environment = service
        .update_environment(id, expected, &input)
        .await
        .map_err(directory_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "directory.environment.updated",
        Some(&id.to_string()),
        serde_json::json!({"key": environment.key}),
    )
    .await;
    Ok(json_with_etag(
        StatusCode::OK,
        &environment,
        environment.revision,
    ))
}

/// Deletes an unused environment.
pub(crate) async fn delete(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let expected = parse_if_match(&headers)?;
    let service = DirectoryService::new(state.pool().clone());
    service
        .delete_environment(id, expected)
        .await
        .map_err(directory_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "directory.environment.deleted",
        Some(&id.to_string()),
        serde_json::json!({}),
    )
    .await;
    Ok(StatusCode::NO_CONTENT.into_response())
}
