//! Contract-v1 validation for NeoHub H7 against a simulated NeoServer.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use neohub_core::Secret;
use neohub_neoserver_validation::{ActivityConsumer, ActivityEntry};
use neosdk::SdkError;
use serde_json::{Value, json};

const TOKEN: &str = "delegated-token";

#[derive(Clone, Default)]
struct MockState {
    ack_attempts: Arc<Mutex<u32>>,
    last_headers: Arc<Mutex<BTreeMap<String, String>>>,
}

fn capture(headers: &HeaderMap, state: &MockState) {
    let map = headers
        .iter()
        .filter_map(|(name, value)| {
            value
                .to_str()
                .ok()
                .map(|value| (name.as_str().to_ascii_lowercase(), value.to_owned()))
        })
        .collect();
    *state.last_headers.lock().expect("headers") = map;
}

fn authorized(headers: &HeaderMap) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        == Some(format!("Bearer {TOKEN}").as_str())
}

fn versioned(status: StatusCode, body: Value) -> Response {
    (
        status,
        [
            ("content-type", "application/json"),
            ("x-neoserver-api-version", "v1"),
        ],
        Json(body).to_string(),
    )
        .into_response()
}

async fn capabilities(State(state): State<MockState>, headers: HeaderMap) -> Response {
    capture(&headers, &state);
    if !authorized(&headers) {
        return problem(401, "urn:test:unauthorized");
    }
    versioned(
        StatusCode::OK,
        json!({
            "api_version": "v1",
            "supported_versions": ["v1"],
            "capabilities": [{"name": "activity", "version": 1}],
            "limits": {"default_page_size": 25, "max_page_size": 100}
        }),
    )
}

async fn activity(
    State(state): State<MockState>,
    headers: HeaderMap,
    uri: axum::http::Uri,
) -> Response {
    capture(&headers, &state);
    if !authorized(&headers) {
        return problem(401, "urn:test:unauthorized");
    }
    let query = uri.query().unwrap_or_default();
    let body = if query.contains("cursor=cursor-2") {
        json!({
            "items": [{"id": "activity-2", "action": "application.updated", "target": "app-2"}],
            "next_cursor": null
        })
    } else {
        json!({
            "items": [{"id": "activity-1", "action": "application.created", "target": "app-1"}],
            "next_cursor": "cursor-2"
        })
    };
    let mut response = versioned(StatusCode::OK, body);
    response
        .headers_mut()
        .insert(header::ETAG, "\"activity-1\"".parse().expect("etag"));
    response
}

async fn acknowledge(
    State(state): State<MockState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Json(_body): Json<Value>,
) -> Response {
    capture(&headers, &state);
    if !authorized(&headers) {
        return problem(401, "urn:test:unauthorized");
    }
    let if_match = headers
        .get(header::IF_MATCH)
        .and_then(|value| value.to_str().ok());
    if if_match != Some("\"activity-1\"") {
        return problem(412, "urn:test:precondition-failed");
    }
    if headers.get("idempotency-key").is_none() {
        return problem(400, "urn:test:idempotency-required");
    }
    let mut attempts = state.ack_attempts.lock().expect("attempts");
    *attempts += 1;
    if *attempts == 1 {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::RETRY_AFTER, "0")],
            "try again",
        )
            .into_response();
    }
    let mut response = versioned(StatusCode::OK, json!({"id": id, "acknowledged": true}));
    response
        .headers_mut()
        .insert(header::ETAG, "\"activity-2\"".parse().expect("etag"));
    response
}

fn problem(status: u16, kind: &str) -> Response {
    (
        StatusCode::from_u16(status).expect("status"),
        [("content-type", "application/problem+json")],
        json!({
            "type": kind,
            "title": "Request failed",
            "status": status
        })
        .to_string(),
    )
        .into_response()
}

async fn start() -> (MockState, String) {
    let state = MockState::default();
    let app = Router::new()
        .route("/api/capabilities", get(capabilities))
        .route("/api/h7/activity", get(activity))
        .route("/api/h7/activity/{id}/ack", post(acknowledge))
        .with_state(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let address = listener.local_addr().expect("address");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    (state, format!("http://{address}/api"))
}

#[tokio::test]
async fn neohub_h7_consumes_activity_cursor_etag_and_idempotent_retry() {
    let (state, base_url) = start().await;
    let consumer = ActivityConsumer::new(&base_url, &Secret::new(TOKEN), true).expect("consumer");

    let first = consumer
        .fetch_activity(None, 1)
        .await
        .expect("first activity page");
    assert_eq!(
        first.items,
        vec![ActivityEntry {
            id: "activity-1".to_owned(),
            action: "application.created".to_owned(),
            target: Some("app-1".to_owned())
        }]
    );
    let cursor = first.next_cursor.expect("next cursor");

    let second = consumer
        .fetch_activity(Some(cursor), 1)
        .await
        .expect("second activity page");
    assert_eq!(second.items[0].id, "activity-2");
    assert!(!second.has_next());
    assert_eq!(
        state
            .last_headers
            .lock()
            .expect("headers")
            .get("x-neoserver-api-version")
            .map(String::as_str),
        Some("v1")
    );

    consumer
        .acknowledge_activity("activity-1", "\"activity-1\"", "ack-1")
        .await
        .expect("idempotent retry after 503");
    assert_eq!(*state.ack_attempts.lock().expect("attempts"), 2);
    let headers = state.last_headers.lock().expect("headers").clone();
    assert_eq!(
        headers.get("idempotency-key").map(String::as_str),
        Some("ack-1")
    );
    assert_eq!(
        headers.get("if-match").map(String::as_str),
        Some("\"activity-1\"")
    );

    let error = consumer
        .acknowledge_activity("activity-1", "\"stale\"", "ack-2")
        .await
        .expect_err("stale etag");
    match error {
        SdkError::Api(problem) => {
            assert_eq!(problem.status, 412);
            assert_eq!(problem.kind, "urn:test:precondition-failed");
        }
        other => panic!("unexpected error: {other:?}"),
    }
}
