//! Services and instances CRUD, filters, audit and OpenAPI coverage.

use axum::http::{Method, StatusCode};
use serde_json::json;

use super::{
    create_app, create_installation, create_instance, create_service, instance_payload,
    service_payload,
};
use crate::support::{
    audit_count, etag, json_response, make_app, pool, send, service_manage_session, unique_org,
};

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn services_and_instances_crud_filters_audit_and_openapi() {
    let pool = pool().await;
    let app = make_app(&pool);
    let org = unique_org();
    let session = service_manage_session(&pool, &org).await;
    let application_id = create_app(&app, &session).await;
    let other_application_id = create_app(&app, &session).await;
    let homelab = create_installation(
        &app,
        &session,
        &application_id,
        "homelab",
        "https://app.example.test",
    )
    .await;
    let laboratory = create_installation(
        &app,
        &session,
        &application_id,
        "laboratory",
        "https://lab.example.test",
    )
    .await;
    let other_installation = create_installation(
        &app,
        &session,
        &other_application_id,
        "homelab",
        "https://other.example.test",
    )
    .await;

    let invalid_capability = send(
        &app,
        Method::POST,
        "/v1/services",
        Some(&session),
        Some(service_payload(
            &application_id,
            "bad",
            "api",
            &["health", "telemetry"],
        )),
        &[],
    )
    .await;
    let (status, _, body) = json_response(invalid_capability).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["errors"][0]["field"], "capabilities");

    let invalid_kind = send(
        &app,
        Method::POST,
        "/v1/services",
        Some(&session),
        Some(service_payload(
            &application_id,
            "bad-kind",
            "database",
            &[],
        )),
        &[],
    )
    .await;
    let (status, _, body) = json_response(invalid_kind).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["errors"][0]["field"], "kind");

    let (api_id, api_etag, _) = create_service(
        &app,
        &session,
        service_payload(
            &application_id,
            "api",
            "api",
            &["health", "meta", "openapi"],
        ),
    )
    .await;
    assert_eq!(api_etag, "\"1\"");
    assert_eq!(
        audit_count(&pool, "services.service.created", &api_id).await,
        1
    );
    let duplicate = send(
        &app,
        Method::POST,
        "/v1/services",
        Some(&session),
        Some(service_payload(&application_id, "api", "api", &[])),
        &[],
    )
    .await;
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);
    let (web_id, _, _) = create_service(
        &app,
        &session,
        service_payload(&application_id, "web", "web", &["health"]),
    )
    .await;

    let invalid_url = create_instance(
        &app,
        &session,
        instance_payload(&api_id, &homelab, "https://app.example.test/?x=1"),
    )
    .await;
    assert_eq!(invalid_url.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(invalid_url.2["errors"][0]["field"], "base_url");

    let wrong_application = create_instance(
        &app,
        &session,
        instance_payload(&api_id, &other_installation, "https://app.example.test/api"),
    )
    .await;
    assert_eq!(wrong_application.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(wrong_application.2["errors"][0]["field"], "installation_id");

    let api_homelab = create_instance(
        &app,
        &session,
        instance_payload(&api_id, &homelab, "https://app.example.test/api"),
    )
    .await;
    assert_eq!(api_homelab.0, StatusCode::CREATED, "{}", api_homelab.2);
    assert_eq!(api_homelab.1, "\"1\"");
    let api_homelab_id = api_homelab.2["id"].as_str().expect("id").to_owned();
    assert_eq!(
        audit_count(&pool, "services.instance.created", &api_homelab_id).await,
        1
    );
    let web_homelab = create_instance(
        &app,
        &session,
        instance_payload(&web_id, &homelab, "https://app.example.test/"),
    )
    .await;
    assert_eq!(web_homelab.0, StatusCode::CREATED);
    let mut retired_payload = instance_payload(&web_id, &laboratory, "https://lab.example.test/");
    retired_payload["status"] = json!("retired");
    let web_laboratory = create_instance(&app, &session, retired_payload).await;
    assert_eq!(web_laboratory.0, StatusCode::CREATED);
    let web_laboratory_id = web_laboratory.2["id"].as_str().expect("id").to_owned();

    let by_application = send(
        &app,
        Method::GET,
        &format!("/v1/services?application_id={application_id}"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (status, _, page) = json_response(by_application).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["items"].as_array().expect("services").len(), 2);

    let by_kind = send(
        &app,
        Method::GET,
        "/v1/services?kind=api",
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page) = json_response(by_kind).await;
    assert_eq!(page["items"].as_array().expect("services").len(), 1);
    assert_eq!(page["items"][0]["id"], api_id);

    let by_environment = send(
        &app,
        Method::GET,
        "/v1/services?environment=laboratory",
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page) = json_response(by_environment).await;
    assert_eq!(page["items"].as_array().expect("services").len(), 1);
    assert_eq!(page["items"][0]["id"], web_id);

    let invalid_filter = send(
        &app,
        Method::GET,
        "/v1/services?kind=database",
        Some(&session),
        None,
        &[],
    )
    .await;
    let (status, _, body) = json_response(invalid_filter).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["errors"][0]["field"], "kind");

    let instances = send(
        &app,
        Method::GET,
        &format!("/v1/instances?application_id={application_id}"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (status, _, page) = json_response(instances).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["items"].as_array().expect("instances").len(), 3);

    let retired = send(
        &app,
        Method::GET,
        "/v1/instances?status=retired",
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page) = json_response(retired).await;
    assert_eq!(page["items"].as_array().expect("instances").len(), 1);
    assert_eq!(page["items"][0]["id"], web_laboratory_id);

    let filtered = send(
        &app,
        Method::GET,
        "/v1/instances?kind=api&environment=homelab",
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page) = json_response(filtered).await;
    assert_eq!(page["items"].as_array().expect("instances").len(), 1);
    assert_eq!(page["items"][0]["id"], api_homelab_id);

    let page_one = send(
        &app,
        Method::GET,
        &format!("/v1/instances?service_id={web_id}&limit=1"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, first) = json_response(page_one).await;
    let cursor = first["next_cursor"].as_str().expect("cursor").to_owned();
    let page_two = send(
        &app,
        Method::GET,
        &format!("/v1/instances?service_id={web_id}&limit=1&cursor={cursor}"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, second) = json_response(page_two).await;
    assert_eq!(second["items"].as_array().expect("items").len(), 1);
    assert_ne!(first["items"][0]["id"], second["items"][0]["id"]);

    let missing_if_match = send(
        &app,
        Method::PUT,
        &format!("/v1/services/{api_id}"),
        Some(&session),
        Some(json!({"name": "API"})),
        &[],
    )
    .await;
    assert_eq!(missing_if_match.status(), StatusCode::PRECONDITION_REQUIRED);
    let stale = send(
        &app,
        Method::PUT,
        &format!("/v1/services/{api_id}"),
        Some(&session),
        Some(json!({"name": "API"})),
        &[("if-match", "\"9\"")],
    )
    .await;
    assert_eq!(stale.status(), StatusCode::PRECONDITION_FAILED);
    let updated = send(
        &app,
        Method::PUT,
        &format!("/v1/services/{api_id}"),
        Some(&session),
        Some(json!({"capabilities": ["catalog"], "name": "API"})),
        &[("if-match", "\"1\"")],
    )
    .await;
    let (status, headers, body) = json_response(updated).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(etag(&headers), "\"2\"");
    assert_eq!(body["capabilities"], json!(["catalog"]));
    assert_eq!(
        audit_count(&pool, "services.service.updated", &api_id).await,
        1
    );

    let updated_instance = send(
        &app,
        Method::PUT,
        &format!("/v1/instances/{api_homelab_id}"),
        Some(&session),
        Some(json!({"status": "retired"})),
        &[("if-match", "\"1\"")],
    )
    .await;
    let (status, headers, body) = json_response(updated_instance).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(etag(&headers), "\"2\"");
    assert_eq!(body["status"], "retired");
    assert_eq!(
        audit_count(&pool, "services.instance.updated", &api_homelab_id).await,
        1
    );

    let deleted_instance = send(
        &app,
        Method::DELETE,
        &format!("/v1/instances/{web_laboratory_id}"),
        Some(&session),
        None,
        &[("if-match", "\"1\"")],
    )
    .await;
    assert_eq!(deleted_instance.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        audit_count(&pool, "services.instance.deleted", &web_laboratory_id).await,
        1
    );

    let deleted_service = send(
        &app,
        Method::DELETE,
        &format!("/v1/services/{web_id}"),
        Some(&session),
        None,
        &[("if-match", "\"1\"")],
    )
    .await;
    assert_eq!(deleted_service.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        audit_count(&pool, "services.service.deleted", &web_id).await,
        1
    );
    let gone = send(
        &app,
        Method::GET,
        &format!("/v1/services/{web_id}"),
        Some(&session),
        None,
        &[],
    )
    .await;
    assert_eq!(gone.status(), StatusCode::NOT_FOUND);

    let openapi = neohub_api::openapi_document();
    for path in [
        "/v1/services",
        "/v1/services/{id}",
        "/v1/instances",
        "/v1/instances/{id}",
    ] {
        assert!(openapi["paths"][path].is_object(), "missing path {path}");
    }
    for code in ["200", "401", "403", "404", "412", "422", "428"] {
        assert!(
            openapi["paths"]["/v1/services/{id}"]["put"]["responses"][code].is_object(),
            "missing PUT service response {code}"
        );
    }
}
