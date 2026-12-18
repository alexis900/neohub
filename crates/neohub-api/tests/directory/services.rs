//! Services and instances API integration tests.

mod access;
mod concurrency;
mod crud;

use axum::Router;
use axum::http::StatusCode;
use serde_json::{Value, json};

use crate::support::{Session, app_payload, etag, json_response, send, unique_slug};

pub(super) async fn create_app(app: &Router, session: &Session) -> String {
    let response = send(
        app,
        axum::http::Method::POST,
        "/v1/applications",
        Some(session),
        Some(app_payload(&unique_slug("svc-app"))),
        &[],
    )
    .await;
    let (status, _, body) = json_response(response).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_str().expect("application id").to_owned()
}

pub(super) async fn create_installation(
    app: &Router,
    session: &Session,
    application_id: &str,
    environment: &str,
    base_url: &str,
) -> String {
    let response = send(
        app,
        axum::http::Method::POST,
        "/v1/installations",
        Some(session),
        Some(json!({
            "application_id": application_id,
            "environment": environment,
            "base_url": base_url
        })),
        &[],
    )
    .await;
    let (status, _, body) = json_response(response).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    body["id"].as_str().expect("installation id").to_owned()
}

pub(super) fn service_payload(
    application_id: &str,
    key: &str,
    kind: &str,
    capabilities: &[&str],
) -> Value {
    json!({
        "application_id": application_id,
        "key": key,
        "kind": kind,
        "name": format!("Service {key}"),
        "description": "Service description",
        "capabilities": capabilities
    })
}

pub(super) async fn create_service(
    app: &Router,
    session: &Session,
    payload: Value,
) -> (String, String, String) {
    let response = send(
        app,
        axum::http::Method::POST,
        "/v1/services",
        Some(session),
        Some(payload),
        &[],
    )
    .await;
    let (status, headers, body) = json_response(response).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    (
        body["id"].as_str().expect("service id").to_owned(),
        etag(&headers),
        body["key"].as_str().expect("key").to_owned(),
    )
}

pub(super) fn instance_payload(service_id: &str, installation_id: &str, base_url: &str) -> Value {
    json!({
        "service_id": service_id,
        "installation_id": installation_id,
        "base_url": base_url,
        "version_detected": "1.0.0",
        "labels": ["backend"]
    })
}

pub(super) async fn create_instance(
    app: &Router,
    session: &Session,
    payload: Value,
) -> (StatusCode, String, Value) {
    let response = send(
        app,
        axum::http::Method::POST,
        "/v1/instances",
        Some(session),
        Some(payload),
        &[],
    )
    .await;
    let (status, headers, body) = json_response(response).await;
    (status, etag(&headers), body)
}
