//! Releases, installations, pagination, derived state and step-up tests.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::support::{
    app_payload, audit_count, create_session, etag, json_response, make_app, manage_session, pool,
    send, unique_org, unique_slug,
};

async fn create_app(
    app: &axum::Router,
    session: &crate::support::Session,
    slug: &str,
) -> (String, String) {
    let response = send(
        app,
        Method::POST,
        "/v1/applications",
        Some(session),
        Some(app_payload(slug)),
        &[],
    )
    .await;
    let (status, headers, body) = json_response(response).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    (body["id"].as_str().expect("id").to_owned(), etag(&headers))
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn releases_installations_filters_derived_state_and_step_up() {
    let pool = pool().await;
    let app = make_app(&pool);
    let org = unique_org();
    let session = manage_session(&pool, &org).await;
    let (app_id, app_etag) = create_app(&app, &session, &unique_slug("installable")).await;

    let response = send(
        &app,
        Method::POST,
        &format!("/v1/applications/{app_id}/releases"),
        Some(&session),
        Some(json!({
            "version": "1.0.0",
            "released_at": "2026-12-17T10:00:00Z",
            "notes_url": "https://docs.example.test/notes"
        })),
        &[],
    )
    .await;
    let (status, _, release) = json_response(response).await;
    assert_eq!(status, StatusCode::CREATED, "{release}");
    assert_eq!(release["version"], "1.0.0");
    assert_eq!(release["channel"], "stable");
    let release_id = release["id"].as_str().expect("release id");
    assert_eq!(
        audit_count(&pool, "directory.release.created", release_id).await,
        1
    );

    let duplicate = send(
        &app,
        Method::POST,
        &format!("/v1/applications/{app_id}/releases"),
        Some(&session),
        Some(json!({"version": "1.0.0"})),
        &[],
    )
    .await;
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);

    let invalid_release = send(
        &app,
        Method::POST,
        &format!("/v1/applications/{app_id}/releases"),
        Some(&session),
        Some(json!({"version": "2.0.0", "released_at": "not-a-date"})),
        &[],
    )
    .await;
    let (status, _, body) = json_response(invalid_release).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["errors"][0]["field"], "released_at");

    let response = send(
        &app,
        Method::GET,
        &format!("/v1/applications/{app_id}/releases"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (status, _, page) = json_response(response).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["items"].as_array().expect("releases").len(), 1);

    let missing_env = send(
        &app,
        Method::POST,
        "/v1/installations",
        Some(&session),
        Some(json!({
            "application_id": app_id,
            "environment_id": uuid::Uuid::now_v7(),
            "base_url": "https://app.example.test"
        })),
        &[],
    )
    .await;
    let (status, _, body) = json_response(missing_env).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["errors"][0]["field"], "environment_id");

    let response = send(
        &app,
        Method::POST,
        "/v1/installations",
        Some(&session),
        Some(json!({
            "application_id": app_id,
            "environment": "homelab",
            "base_url": "https://app.example.test",
            "installed_version": "1.0.0"
        })),
        &[],
    )
    .await;
    let (status, headers, first) = json_response(response).await;
    assert_eq!(status, StatusCode::CREATED, "{first}");
    assert_eq!(etag(&headers), "\"1\"");
    assert_eq!(first["environment_key"], "homelab");
    assert_eq!(first["environment_name"], "Homelab");
    assert_eq!(first["status"], "active");
    let first_id = first["id"].as_str().expect("id").to_owned();
    assert_eq!(
        audit_count(&pool, "directory.installation.created", &first_id).await,
        1
    );

    let response = send(
        &app,
        Method::POST,
        "/v1/installations",
        Some(&session),
        Some(json!({
            "application_id": app_id,
            "environment": "laboratory",
            "base_url": "https://lab.example.test",
            "status": "retired",
            "installed_version": "0.9.0"
        })),
        &[],
    )
    .await;
    let (status, _, second) = json_response(response).await;
    assert_eq!(status, StatusCode::CREATED, "{second}");
    let second_id = second["id"].as_str().expect("id").to_owned();
    assert_eq!(
        audit_count(&pool, "directory.installation.created", &second_id).await,
        1
    );

    let response = send(
        &app,
        Method::GET,
        &format!("/v1/applications/{app_id}"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (status, _, detail) = json_response(response).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(detail["status"], "installed");
    assert_eq!(detail["installed"], true);
    assert_eq!(detail["installations"].as_array().expect("inst").len(), 2);

    let homelab_only = send(
        &app,
        Method::GET,
        "/v1/installations?environment=homelab",
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page) = json_response(homelab_only).await;
    assert_eq!(page["items"].as_array().expect("items").len(), 1);
    assert_eq!(page["items"][0]["environment_key"], "homelab");

    let retired_only = send(
        &app,
        Method::GET,
        "/v1/installations?status=retired",
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page) = json_response(retired_only).await;
    assert_eq!(page["items"].as_array().expect("items").len(), 1);
    assert_eq!(page["items"][0]["id"], second_id);

    let first_page = send(
        &app,
        Method::GET,
        &format!("/v1/installations?application_id={app_id}&limit=1"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page) = json_response(first_page).await;
    let cursor = page["next_cursor"].as_str().expect("cursor").to_owned();
    let next_page = send(
        &app,
        Method::GET,
        &format!("/v1/installations?application_id={app_id}&limit=1&cursor={cursor}"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page_two) = json_response(next_page).await;
    assert_eq!(page_two["items"].as_array().expect("items").len(), 1);
    assert_ne!(page["items"][0]["id"], page_two["items"][0]["id"]);

    let stale = send(
        &app,
        Method::PUT,
        &format!("/v1/installations/{first_id}"),
        Some(&session),
        Some(json!({"status": "retired"})),
        &[("if-match", "\"99\"")],
    )
    .await;
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);
    let retired = send(
        &app,
        Method::PUT,
        &format!("/v1/installations/{first_id}"),
        Some(&session),
        Some(json!({"status": "retired"})),
        &[("if-match", "\"1\"")],
    )
    .await;
    let (status, headers, body) = json_response(retired).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(etag(&headers), "\"2\"");
    assert_eq!(body["status"], "retired");
    assert_eq!(
        audit_count(&pool, "directory.installation.updated", &first_id).await,
        1
    );

    let (_, _, detail) = json_response(
        send(
            &app,
            Method::GET,
            &format!("/v1/applications/{app_id}"),
            Some(&session),
            None,
            &[],
        )
        .await,
    )
    .await;
    assert_eq!(detail["status"], "available");
    assert_eq!(detail["installed"], false);

    let low_aal = create_session(
        &pool,
        &org,
        &["neohub.app.read", "neohub.app.manage"],
        1,
        30,
    )
    .await;
    let step_up = send(
        &app,
        Method::DELETE,
        &format!("/v1/applications/{app_id}"),
        Some(&low_aal),
        None,
        &[("if-match", app_etag.as_str())],
    )
    .await;
    let (status, _, body) = json_response(step_up).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["type"], "urn:neohub:step-up-required");

    let blocked_delete = send(
        &app,
        Method::DELETE,
        &format!("/v1/applications/{app_id}"),
        Some(&session),
        None,
        &[("if-match", app_etag.as_str())],
    )
    .await;
    let (status, _, body) = json_response(blocked_delete).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["detail"], "application has installations");

    let environment_key = unique_slug("env");
    let created_env = send(
        &app,
        Method::POST,
        "/v1/environments",
        Some(&session),
        Some(json!({"key": environment_key, "name": "New Environment"})),
        &[],
    )
    .await;
    let (status, env_headers, env) = json_response(created_env).await;
    assert_eq!(status, StatusCode::CREATED, "{env}");
    let env_id = env["id"].as_str().expect("env id").to_owned();
    assert_eq!(
        audit_count(&pool, "directory.environment.created", &env_id).await,
        1
    );
    let env_etag = etag(&env_headers);
    let updated_env = send(
        &app,
        Method::PUT,
        &format!("/v1/environments/{env_id}"),
        Some(&session),
        Some(json!({"name": "Renamed Environment"})),
        &[("if-match", env_etag.as_str())],
    )
    .await;
    let (status, env_headers, _) = json_response(updated_env).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        audit_count(&pool, "directory.environment.updated", &env_id).await,
        1
    );
    let env_etag_two = etag(&env_headers);

    for installation_id in [&first_id, &second_id] {
        let (_, headers, current) = json_response(
            send(
                &app,
                Method::GET,
                &format!("/v1/installations/{installation_id}"),
                Some(&session),
                None,
                &[],
            )
            .await,
        )
        .await;
        let response = send(
            &app,
            Method::DELETE,
            &format!("/v1/installations/{installation_id}"),
            Some(&session),
            None,
            &[("if-match", etag(&headers).as_str())],
        )
        .await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT, "{current}");
        assert_eq!(
            audit_count(&pool, "directory.installation.deleted", installation_id).await,
            1
        );
    }

    let delete_env = send(
        &app,
        Method::DELETE,
        &format!("/v1/environments/{env_id}"),
        Some(&session),
        None,
        &[("if-match", env_etag_two.as_str())],
    )
    .await;
    assert_eq!(delete_env.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        audit_count(&pool, "directory.environment.deleted", &env_id).await,
        1
    );

    let delete_app = send(
        &app,
        Method::DELETE,
        &format!("/v1/applications/{app_id}"),
        Some(&session),
        None,
        &[("if-match", app_etag.as_str())],
    )
    .await;
    assert_eq!(delete_app.status(), StatusCode::NO_CONTENT);

    let response = send(
        &app,
        Method::GET,
        &format!("/v1/applications/{app_id}"),
        Some(&session),
        None,
        &[],
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
