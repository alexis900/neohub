//! Service instance CRUD HTTP handlers.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use neohub_services::{InstanceFilter, NewServiceInstance, ServicesService, UpdateServiceInstance};
use uuid::Uuid;

use super::support::services_error;
use crate::directory::support::{json_with_etag, parse_if_match, record_audit, with_location};
use crate::{ApiError, AppState, CurrentPrincipal};

/// Lists service instances with application, service, kind, environment and status filters.
pub(crate) async fn list(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Query(filter): Query<InstanceFilter>,
) -> Result<Response, ApiError> {
    let service = ServicesService::new(state.pool().clone());
    let page = service
        .list_instances(&principal.organization_id, &filter)
        .await
        .map_err(services_error)?;
    Ok(Json(page).into_response())
}

/// Creates an instance for a service in an installation of the same application.
pub(crate) async fn create(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    headers: HeaderMap,
    Json(input): Json<NewServiceInstance>,
) -> Result<Response, ApiError> {
    let service = ServicesService::new(state.pool().clone());
    let created = service
        .create_instance(&principal.organization_id, &input)
        .await
        .map_err(services_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "services.instance.created",
        Some(&created.id.to_string()),
        serde_json::json!({
            "service_id": created.service_id.to_string(),
            "installation_id": created.installation_id.to_string()
        }),
    )
    .await;
    let response = json_with_etag(StatusCode::CREATED, &created, created.revision);
    Ok(with_location(
        response,
        &format!("/v1/instances/{}", created.id),
    ))
}

/// Returns one service instance.
pub(crate) async fn get(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let service = ServicesService::new(state.pool().clone());
    let found = service
        .get_instance(&principal.organization_id, id)
        .await
        .map_err(services_error)?;
    Ok(json_with_etag(StatusCode::OK, &found, found.revision))
}

/// Updates a service instance with `If-Match` optimistic concurrency.
pub(crate) async fn update(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<UpdateServiceInstance>,
) -> Result<Response, ApiError> {
    let expected = parse_if_match(&headers)?;
    let service = ServicesService::new(state.pool().clone());
    let updated = service
        .update_instance(&principal.organization_id, id, expected, &input)
        .await
        .map_err(services_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "services.instance.updated",
        Some(&id.to_string()),
        serde_json::json!({
            "status": updated.status,
            "installation_id": updated.installation_id.to_string()
        }),
    )
    .await;
    Ok(json_with_etag(StatusCode::OK, &updated, updated.revision))
}

/// Deletes a service instance.
pub(crate) async fn delete(
    State(state): State<AppState>,
    CurrentPrincipal(principal): CurrentPrincipal,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let expected = parse_if_match(&headers)?;
    let service = ServicesService::new(state.pool().clone());
    service
        .delete_instance(&principal.organization_id, id, expected)
        .await
        .map_err(services_error)?;
    record_audit(
        &state,
        &headers,
        &principal,
        "services.instance.deleted",
        Some(&id.to_string()),
        serde_json::json!({}),
    )
    .await;
    Ok(StatusCode::NO_CONTENT.into_response())
}
