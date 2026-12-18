//! Service CRUD HTTP handlers.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use neohub_services::{NewService, ServiceFilter, ServicesService, UpdateService};
use uuid::Uuid;

use super::support::services_error;
use crate::directory::support::{json_with_etag, parse_if_match, record_audit, with_location};
use crate::{ApiError, AppState, CurrentPrincipal};

/// Lists services with application, kind, environment and text filters.
pub(crate) async fn list_services(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Query(filter): Query<ServiceFilter>,
) -> Result<Response, ApiError> {
    let service = ServicesService::new(state.pool().clone());
    let page = service
        .list_services(&principal.organization_id, &filter)
        .await
        .map_err(services_error)?;
    Ok(Json(page).into_response())
}

/// Creates a service under an application owned by the session organization.
pub(crate) async fn create_service(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    headers: HeaderMap,
    Json(input): Json<NewService>,
) -> Result<Response, ApiError> {
    let service = ServicesService::new(state.pool().clone());
    let created = service
        .create_service(&principal.organization_id, &input)
        .await
        .map_err(services_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "services.service.created",
        Some(&created.id.to_string()),
        serde_json::json!({
            "application_id": created.application_id.to_string(),
            "key": created.key
        }),
    )
    .await;
    let response = json_with_etag(StatusCode::CREATED, &created, created.revision);
    Ok(with_location(
        response,
        &format!("/v1/services/{}", created.id),
    ))
}

/// Returns one service.
pub(crate) async fn get_service(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let service = ServicesService::new(state.pool().clone());
    let found = service
        .get_service(&principal.organization_id, id)
        .await
        .map_err(services_error)?;
    Ok(json_with_etag(StatusCode::OK, &found, found.revision))
}

/// Updates a service with `If-Match` optimistic concurrency.
pub(crate) async fn update_service(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<UpdateService>,
) -> Result<Response, ApiError> {
    let expected = parse_if_match(&headers)?;
    let service = ServicesService::new(state.pool().clone());
    let updated = service
        .update_service(&principal.organization_id, id, expected, &input)
        .await
        .map_err(services_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "services.service.updated",
        Some(&id.to_string()),
        serde_json::json!({ "key": updated.key, "kind": updated.kind }),
    )
    .await;
    Ok(json_with_etag(StatusCode::OK, &updated, updated.revision))
}

/// Deletes a service and cascades to its instances.
pub(crate) async fn delete_service(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let expected = parse_if_match(&headers)?;
    let service = ServicesService::new(state.pool().clone());
    service
        .delete_service(&principal.organization_id, id, expected)
        .await
        .map_err(services_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "services.service.deleted",
        Some(&id.to_string()),
        serde_json::json!({ "organization_id": principal.organization_id }),
    )
    .await;
    Ok(StatusCode::NO_CONTENT.into_response())
}
