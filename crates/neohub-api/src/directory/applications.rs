//! Application directory HTTP handlers.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use neohub_directory::{ApplicationFilter, DirectoryService, NewApplication, UpdateApplication};
use uuid::Uuid;

use super::support::{
    directory_error, fresh_step_up, json_with_etag, parse_if_match, record_audit, with_location,
};
use crate::{ApiError, AppState, CurrentPrincipal};

/// Lists applications with search, status/label filters and cursor pagination.
pub(crate) async fn list(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Query(filter): Query<ApplicationFilter>,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let page = service
        .list_applications(&principal.organization_id, &filter)
        .await
        .map_err(directory_error)?;
    Ok(Json(page).into_response())
}

/// Registers a new application owned by the session organization.
pub(crate) async fn create(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    headers: HeaderMap,
    Json(input): Json<NewApplication>,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let application = service
        .create_application(&principal.organization_id, &input)
        .await
        .map_err(directory_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "directory.application.created",
        Some(&application.id.to_string()),
        serde_json::json!({
            "slug": application.slug,
            "organization_id": principal.organization_id
        }),
    )
    .await;
    let response = json_with_etag(StatusCode::CREATED, &application, application.revision);
    Ok(with_location(
        response,
        &format!("/v1/applications/{}", application.id),
    ))
}

/// Returns one application with its releases and installations.
pub(crate) async fn get(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let service = DirectoryService::new(state.pool().clone());
    let detail = service
        .get_application_detail(&principal.organization_id, id)
        .await
        .map_err(directory_error)?;
    Ok(json_with_etag(
        StatusCode::OK,
        &detail,
        detail.application.revision,
    ))
}

/// Updates an application; slug changes are rejected with 422 and stale
/// `If-Match` values with 412.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn update(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<UpdateApplication>,
) -> Result<Response, ApiError> {
    let expected = parse_if_match(&headers)?;
    let service = DirectoryService::new(state.pool().clone());
    let application = service
        .update_application(&principal.organization_id, id, expected, &input)
        .await
        .map_err(directory_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "directory.application.updated",
        Some(&id.to_string()),
        serde_json::json!({ "slug": application.slug }),
    )
    .await;
    Ok(json_with_etag(
        StatusCode::OK,
        &application,
        application.revision,
    ))
}

/// Deletes an application. With installations it requires fresh step-up and
/// still fails with a clear conflict to protect installation references.
pub(crate) async fn delete(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let expected = parse_if_match(&headers)?;
    let service = DirectoryService::new(state.pool().clone());
    service
        .delete_application(
            &principal.organization_id,
            id,
            expected,
            fresh_step_up(&principal),
        )
        .await
        .map_err(directory_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "directory.application.deleted",
        Some(&id.to_string()),
        serde_json::json!({"organization_id": principal.organization_id}),
    )
    .await;
    Ok(StatusCode::NO_CONTENT.into_response())
}
