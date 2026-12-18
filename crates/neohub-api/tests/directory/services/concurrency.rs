//! Concurrent service creation and cursor stability tests.

use axum::http::{Method, StatusCode};

use super::{create_app, create_service, service_payload};
use crate::support::{json_response, make_app, pool, send, service_manage_session, unique_org};

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn concurrent_creates_keep_stable_cursor_order_and_unique_keys() {
    let pool = pool().await;
    let app = make_app(&pool);
    let org = unique_org();
    let session = service_manage_session(&pool, &org).await;
    let application_id = create_app(&app, &session).await;

    let payload = service_payload(&application_id, "same-key", "api", &["health"]);
    let (first, second) = tokio::join!(
        send(
            &app,
            Method::POST,
            "/v1/services",
            Some(&session),
            Some(payload.clone()),
            &[]
        ),
        send(
            &app,
            Method::POST,
            "/v1/services",
            Some(&session),
            Some(payload),
            &[]
        )
    );
    let mut statuses = [first.status(), second.status()];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::CONFLICT]);

    let (key_a, _, _) = create_service(
        &app,
        &session,
        service_payload(&application_id, "a-service", "api", &[]),
    )
    .await;
    let (key_b, _, _) = create_service(
        &app,
        &session,
        service_payload(&application_id, "b-service", "web", &[]),
    )
    .await;

    let first_page = send(
        &app,
        Method::GET,
        &format!("/v1/services?application_id={application_id}&limit=1"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page_one) = json_response(first_page).await;
    let first_id = page_one["items"][0]["id"].as_str().expect("id").to_owned();
    let cursor = page_one["next_cursor"].as_str().expect("cursor").to_owned();

    // A new concurrent insert after the page cursor must not disturb the next page.
    let (key_c, _, _) = create_service(
        &app,
        &session,
        service_payload(&application_id, "c-service", "worker", &[]),
    )
    .await;
    let next = send(
        &app,
        Method::GET,
        &format!("/v1/services?application_id={application_id}&limit=10&cursor={cursor}"),
        Some(&session),
        None,
        &[],
    )
    .await;
    let (_, _, page_two) = json_response(next).await;
    let ids: Vec<String> = page_two["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|item| item["id"].as_str().expect("id").to_owned())
        .collect();
    assert_eq!(ids.len(), 2);
    assert!(!ids.contains(&first_id));
    assert!(ids.contains(&key_a) || first_id == key_a);
    assert!(ids.contains(&key_b) || first_id == key_b);
    assert!(!ids.contains(&key_c));
    for id in &ids {
        assert!(id.as_str() < cursor.as_str(), "cursor order must be stable");
    }
}
