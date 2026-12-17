//! Directory permission, authentication and cross-organization tests.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::support::{
    app_payload, audit_count, json_response, make_app, manage_session, pool, read_session, send,
    unique_org, unique_slug,
};

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn permission_guard_authentication_and_cross_org_scope() {
    let pool = pool().await;
    let app = make_app(&pool);
    let org_a = unique_org();
    let org_b = unique_org();
    let manager = manage_session(&pool, &org_a).await;
    let reader = read_session(&pool, &org_a).await;
    let other = manage_session(&pool, &org_b).await;

    let response = send(&app, Method::GET, "/v1/applications", None, None, &[]).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let denied = send(
        &app,
        Method::POST,
        "/v1/applications",
        Some(&reader),
        Some(app_payload(&unique_slug("denied"))),
        &[],
    )
    .await;
    let (status, _, body) = json_response(denied).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["type"], "urn:neohub:forbidden");
    assert_eq!(body["required_permission"], "neohub.app.manage");
    assert!(
        audit_count(&pool, "auth.permission.denied", "/v1/applications").await >= 1,
        "permission denial must be audited"
    );

    let created = send(
        &app,
        Method::POST,
        "/v1/applications",
        Some(&manager),
        Some(app_payload(&unique_slug("owned"))),
        &[],
    )
    .await;
    let (status, headers, body) = json_response(created).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = body["id"].as_str().expect("id").to_owned();
    let current_etag = headers
        .get(axum::http::header::ETAG)
        .and_then(|value| value.to_str().ok())
        .expect("etag")
        .to_owned();

    let read = send(
        &app,
        Method::GET,
        &format!("/v1/applications/{id}"),
        Some(&reader),
        None,
        &[],
    )
    .await;
    assert_eq!(read.status(), StatusCode::OK);

    let foreign_read = send(
        &app,
        Method::GET,
        &format!("/v1/applications/{id}"),
        Some(&other),
        None,
        &[],
    )
    .await;
    let (status, _, body) = json_response(foreign_read).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["type"], "urn:neohub:not-found");

    let foreign_update = send(
        &app,
        Method::PUT,
        &format!("/v1/applications/{id}"),
        Some(&other),
        Some(json!({"name": "Hijacked"})),
        &[("if-match", current_etag.as_str())],
    )
    .await;
    assert_eq!(foreign_update.status(), StatusCode::NOT_FOUND);

    let foreign_delete = send(
        &app,
        Method::DELETE,
        &format!("/v1/applications/{id}"),
        Some(&other),
        None,
        &[("if-match", current_etag.as_str())],
    )
    .await;
    assert_eq!(foreign_delete.status(), StatusCode::NOT_FOUND);

    let foreign_list = send(
        &app,
        Method::GET,
        "/v1/applications",
        Some(&other),
        None,
        &[],
    )
    .await;
    let (_, _, list) = json_response(foreign_list).await;
    assert!(list["items"].as_array().expect("items").is_empty());

    let foreign_installation = send(
        &app,
        Method::POST,
        "/v1/installations",
        Some(&other),
        Some(json!({
            "application_id": id,
            "environment": "homelab",
            "base_url": "https://foreign.example.test"
        })),
        &[],
    )
    .await;
    assert_eq!(foreign_installation.status(), StatusCode::NOT_FOUND);
}
