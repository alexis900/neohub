//! Applications CRUD, ETag, validation, audit and OpenAPI contract tests.

use axum::http::{Method, StatusCode, header};
use neohub_api::openapi_document;
use serde_json::{Value, json};

use crate::support::{
    app_payload, audit_count, etag, json_response, make_app, manage_session, pool, send,
    unique_org, unique_slug,
};

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn applications_crud_etag_validation_audit_and_openapi() {
    let pool = pool().await;
    let app = make_app(&pool);
    let org = unique_org();
    let session = manage_session(&pool, &org).await;
    let slug = unique_slug("app");

    let mut create_body = app_payload(&slug);
    create_body["owner_organization_id"] = json!("untrusted-org");
    let response = send(
        &app,
        Method::POST,
        "/v1/applications",
        Some(&session),
        Some(create_body),
        &[],
    )
    .await;
    let (status, headers, body) = json_response(response).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(etag(&headers), "\"1\"");
    assert_eq!(body["owner_organization_id"], org);
    assert_eq!(body["status"], "available");
    assert_eq!(body["installed"], false);
    assert_eq!(body["labels"], json!(["backend", "ops"]));
    let id = body["id"].as_str().expect("id").to_owned();
    assert_eq!(
        headers
            .get(header::LOCATION)
            .and_then(|value| value.to_str().ok()),
        Some(format!("/v1/applications/{id}").as_str())
    );
    assert_eq!(
        audit_count(&pool, "directory.application.created", &id).await,
        1
    );

    let response = send(
        &app,
        Method::GET,
        &format!("/v1/applications/{id}"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (status, headers, body) = json_response(response).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(etag(&headers), "\"1\"");
    assert_eq!(body["releases"], json!([]));
    assert_eq!(body["installations"], json!([]));

    let response = send(
        &app,
        Method::PUT,
        &format!("/v1/applications/{id}"),
        Some(&session),
        Some(json!({"name": "No precondition"})),
        &[],
    )
    .await;
    let (status, _, body) = json_response(response).await;
    assert_eq!(status, StatusCode::PRECONDITION_REQUIRED, "{body}");
    assert_eq!(body["type"], "urn:neohub:precondition-required");

    let response = send(
        &app,
        Method::PUT,
        &format!("/v1/applications/{id}"),
        Some(&session),
        Some(json!({"name": "Stale"})),
        &[("if-match", "\"999\"")],
    )
    .await;
    let (status, _, body) = json_response(response).await;
    assert_eq!(status, StatusCode::PRECONDITION_FAILED, "{body}");
    assert_eq!(body["type"], "urn:neohub:precondition-failed");

    let response = send(
        &app,
        Method::PUT,
        &format!("/v1/applications/{id}"),
        Some(&session),
        Some(json!({"name": "Renamed Application"})),
        &[("if-match", "\"1\"")],
    )
    .await;
    let (status, headers, body) = json_response(response).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(etag(&headers), "\"2\"");
    assert_eq!(body["name"], "Renamed Application");

    let response = send(
        &app,
        Method::PUT,
        &format!("/v1/applications/{id}"),
        Some(&session),
        Some(json!({"slug": "changed-slug"})),
        &[("if-match", "\"2\"")],
    )
    .await;
    let (status, _, body) = json_response(response).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["type"], "urn:neohub:validation");
    assert_eq!(body["errors"][0]["field"], "slug");

    let response = send(
        &app,
        Method::POST,
        "/v1/applications",
        Some(&session),
        Some(json!({
            "slug": "Bad Slug",
            "name": "Bad",
            "status": "installed",
            "homepage_url": "ftp://example.test",
            "labels": ["Bad Label"]
        })),
        &[],
    )
    .await;
    let (status, _, body) = json_response(response).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["errors"][0]["field"], "slug");

    second_application_for_pagination(&app, &session).await;

    let response = send(
        &app,
        Method::GET,
        "/v1/applications?q=Renamed&status=available&label=backend",
        Some(&session),
        None,
        &[],
    )
    .await;
    let (status, _, body) = json_response(response).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["items"].as_array().expect("items").len(), 1);
    assert_eq!(body["items"][0]["id"], id);

    let response = send(
        &app,
        Method::GET,
        "/v1/applications?limit=1",
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page) = json_response(response).await;
    assert_eq!(page["items"].as_array().expect("page").len(), 1);
    let cursor = page["next_cursor"].as_str().expect("cursor").to_owned();
    let (_, _, page_two) = json_response(
        send(
            &app,
            Method::GET,
            &format!("/v1/applications?limit=1&cursor={cursor}"),
            Some(&session),
            None,
            &[],
        )
        .await,
    )
    .await;
    assert_eq!(page_two["items"].as_array().expect("page").len(), 1);

    let response = send(
        &app,
        Method::DELETE,
        &format!("/v1/applications/{id}"),
        Some(&session),
        None,
        &[],
    )
    .await;
    assert_eq!(response.status(), StatusCode::PRECONDITION_REQUIRED);
    let response = send(
        &app,
        Method::DELETE,
        &format!("/v1/applications/{id}"),
        Some(&session),
        None,
        &[("if-match", "\"1\"")],
    )
    .await;
    assert_eq!(response.status(), StatusCode::PRECONDITION_FAILED);
    let response = send(
        &app,
        Method::DELETE,
        &format!("/v1/applications/{id}"),
        Some(&session),
        None,
        &[("if-match", "\"2\"")],
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        audit_count(&pool, "directory.application.updated", &id).await,
        1
    );
    assert_eq!(
        audit_count(&pool, "directory.application.deleted", &id).await,
        1
    );
    let (status, _, _) = json_response(
        send(
            &app,
            Method::GET,
            &format!("/v1/applications/{id}"),
            Some(&session),
            None,
            &[],
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let openapi = openapi_document();
    assert_eq!(
        openapi["paths"]["/v1/applications"]["post"]["responses"]["201"]["description"],
        "Application created"
    );
    for code in ["200", "401", "403", "404", "412", "422", "428"] {
        assert!(
            openapi["paths"]["/v1/applications/{id}"]["put"]["responses"][code].is_object(),
            "missing PUT response {code}"
        );
    }
    for code in ["204", "401", "403", "404", "409", "412", "428"] {
        assert!(
            openapi["paths"]["/v1/applications/{id}"]["delete"]["responses"][code].is_object(),
            "missing DELETE response {code}"
        );
    }
    assert!(openapi["paths"]["/v1/installations"]["post"]["responses"]["422"].is_object());
}

async fn second_application_for_pagination(app: &axum::Router, session: &crate::support::Session) {
    let payload: Value = app_payload(&unique_slug("second"));
    let response = send(
        app,
        Method::POST,
        "/v1/applications",
        Some(session),
        Some(payload),
        &[],
    )
    .await;
    let (status, _, body) = json_response(response).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
}
