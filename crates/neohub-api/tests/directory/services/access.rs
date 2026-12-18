//! Services and instances permission and cross-organization denial tests.

use axum::http::{Method, StatusCode};

use super::{
    create_app, create_installation, create_instance, create_service, instance_payload,
    service_payload,
};
use crate::support::{
    create_session, json_response, make_app, pool, send, service_manage_session,
    service_read_session, unique_org,
};

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn services_and_instances_deny_foreign_organization_and_missing_permission() {
    let pool = pool().await;
    let app = make_app(&pool);
    let org = unique_org();
    let other_org = unique_org();
    let session = service_manage_session(&pool, &org).await;
    let foreign_session = service_manage_session(&pool, &other_org).await;
    let read_only = service_read_session(&pool, &org).await;
    let app_only = create_session(&pool, &org, &["neohub.app.read"], 2, 60).await;
    let application_id = create_app(&app, &session).await;
    let installation = create_installation(
        &app,
        &session,
        &application_id,
        "homelab",
        "https://app.example.test",
    )
    .await;
    let foreign_application = create_app(&app, &foreign_session).await;
    let foreign_installation = create_installation(
        &app,
        &foreign_session,
        &foreign_application,
        "homelab",
        "https://foreign.example.test",
    )
    .await;
    let (service_id, _, _) = create_service(
        &app,
        &session,
        service_payload(&application_id, "api", "api", &["health"]),
    )
    .await;

    let foreign_create = send(
        &app,
        Method::POST,
        "/v1/services",
        Some(&foreign_session),
        Some(service_payload(&application_id, "api", "api", &["health"])),
        &[],
    )
    .await;
    assert_eq!(foreign_create.status(), StatusCode::NOT_FOUND);
    let foreign_get = send(
        &app,
        Method::GET,
        &format!("/v1/services/{service_id}"),
        Some(&foreign_session),
        None,
        &[],
    )
    .await;
    assert_eq!(foreign_get.status(), StatusCode::NOT_FOUND);
    let foreign_instance = create_instance(
        &app,
        &session,
        instance_payload(
            &service_id,
            &foreign_installation,
            "https://app.example.test/api",
        ),
    )
    .await;
    assert_eq!(foreign_instance.0, StatusCode::NOT_FOUND);
    let foreign_list = send(
        &app,
        Method::GET,
        "/v1/services",
        Some(&foreign_session),
        None,
        &[],
    )
    .await;
    let (_, _, page) = json_response(foreign_list).await;
    assert_eq!(page["items"].as_array().expect("items").len(), 0);

    let missing_permission = send(
        &app,
        Method::GET,
        "/v1/services",
        Some(&app_only),
        None,
        &[],
    )
    .await;
    let (status, _, body) = json_response(missing_permission).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["type"], "urn:neohub:forbidden");
    assert_eq!(body["required_permission"], "neohub.service.read");

    let read = send(
        &app,
        Method::GET,
        "/v1/services",
        Some(&read_only),
        None,
        &[],
    )
    .await;
    assert_eq!(read.status(), StatusCode::OK);
    let read_create = send(
        &app,
        Method::POST,
        "/v1/services",
        Some(&read_only),
        Some(service_payload(&application_id, "web", "web", &[])),
        &[],
    )
    .await;
    let (status, _, body) = json_response(read_create).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["required_permission"], "neohub.service.manage");

    let instance = create_instance(
        &app,
        &session,
        instance_payload(&service_id, &installation, "https://app.example.test/api"),
    )
    .await;
    assert_eq!(instance.0, StatusCode::CREATED);
    let installation_delete = send(
        &app,
        Method::DELETE,
        &format!("/v1/installations/{installation}"),
        Some(&session),
        None,
        &[("if-match", "\"1\"")],
    )
    .await;
    assert_eq!(installation_delete.status(), StatusCode::CONFLICT);
}
