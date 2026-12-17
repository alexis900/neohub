//! Login, session, callback and cookie integration tests.

use std::collections::HashMap;

use axum::http::{Request, StatusCode, header};
use neohub_api::router;
use url::Url;

use crate::support::*;

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn full_login_session_logout_flow() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));

    let flow = {
        let location = start_login(&app, "?return_to=%2Fapps").await;
        let redirect_uri = format!("{PUBLIC_ISSUER}/v1/auth/callback");
        let (code, state) = op.authorize(&location, &issuer, &redirect_uri);
        let response = send(
            &app,
            Request::get(format!("/v1/auth/callback?code={code}&state={state}"))
                .body(axum::body::Body::empty())
                .expect("request"),
        )
        .await;
        collect_login(response)
    };
    assert_eq!(flow.return_to, "/apps");
    let session_raw = flow
        .set_cookies
        .iter()
        .find(|value| value.starts_with("neohub_session="))
        .expect("session set-cookie");
    assert!(session_raw.contains("HttpOnly"));
    assert!(session_raw.contains("SameSite=Lax"));
    assert!(session_raw.contains("Path=/"));
    let csrf_raw = flow
        .set_cookies
        .iter()
        .find(|value| value.starts_with("neohub_csrf="))
        .expect("csrf set-cookie");
    assert!(!csrf_raw.contains("HttpOnly"));
    let session_value = flow.session_pair.split_once('=').expect("session value").1;
    assert_eq!(session_value.len(), 43);
    assert!(!session_value.contains('.'));
    let access_token = op.last_access();
    let refresh_token = op.last_refresh();
    assert!(!session_raw.contains(&access_token));
    assert!(!csrf_raw.contains(&access_token));

    let subject = op.lock().identity.subject.clone();
    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["subject"], subject);
    assert_eq!(body["organization"]["slug"], ORGANIZATION);
    assert_eq!(body["organization"]["id"], ORG_ID);
    assert_eq!(body["aal"], 2);
    assert_eq!(body["csrf_token"], flow.csrf_token);
    let session_text = serde_json::to_string(&body).expect("json");
    assert!(!session_text.contains(&access_token));
    assert!(!session_text.contains(&refresh_token));
    assert!(!session_text.contains("eyJ"));

    // Mutation without Origin or CSRF header is rejected.
    let logout_without_origin = Request::post("/v1/auth/logout")
        .header(header::COOKIE, &flow.cookie_header)
        .body(axum::body::Body::empty())
        .expect("request");
    let (status, _, body) = body_json(send(&app, logout_without_origin).await).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["type"], "urn:neohub:csrf");

    let logout_without_token = Request::post("/v1/auth/logout")
        .header(header::COOKIE, &flow.cookie_header)
        .header(header::ORIGIN, PUBLIC_ISSUER)
        .body(axum::body::Body::empty())
        .expect("request");
    let (status, _, _) = body_json(send(&app, logout_without_token).await).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Session still valid after rejected CSRF attempts.
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let logout = Request::post("/v1/auth/logout")
        .header(header::COOKIE, &flow.cookie_header)
        .header(header::ORIGIN, PUBLIC_ISSUER)
        .header("x-csrf-token", &flow.csrf_token)
        .body(axum::body::Body::empty())
        .expect("request");
    let (status, headers, _) = body_bytes(send(&app, logout).await).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    let location = header_string(&headers, header::LOCATION);
    assert!(location.starts_with(&format!("{issuer}/oauth2/logout?")));
    let logout_url = Url::parse(&location).expect("logout url");
    let params: HashMap<String, String> = logout_url.query_pairs().into_owned().collect();
    assert!(
        params
            .get("id_token_hint")
            .is_some_and(|value| !value.is_empty())
    );
    assert_eq!(
        params.get("post_logout_redirect_uri").map(String::as_str),
        Some("http://localhost:8080/")
    );
    assert!(
        op.revoke_requests()
            .iter()
            .any(|token| token == &refresh_token)
    );
    let cleared: Vec<String> = headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect();
    assert!(
        cleared
            .iter()
            .any(|value| value.starts_with("neohub_session=") && value.contains("Max-Age=0"))
    );
    assert!(
        cleared
            .iter()
            .any(|value| value.starts_with("neohub_csrf=") && value.contains("Max-Age=0"))
    );

    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:session-expired");
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn json_logout_returns_end_session_url_and_clears_cookies() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
    let logout = Request::post("/v1/auth/logout")
        .header(header::COOKIE, &flow.cookie_header)
        .header(header::ORIGIN, PUBLIC_ISSUER)
        .header("x-csrf-token", &flow.csrf_token)
        .header(header::ACCEPT, "application/json")
        .body(axum::body::Body::empty())
        .expect("request");
    let (status, headers, body) = body_json(send(&app, logout).await).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(header_string(&headers, header::CACHE_CONTROL), "no-store");
    let location = body["logout_url"].as_str().expect("logout url");
    assert!(location.starts_with(&format!("{issuer}/oauth2/logout?")));
    let logout_url = Url::parse(location).expect("logout url");
    let params: HashMap<String, String> = logout_url.query_pairs().into_owned().collect();
    assert!(
        params
            .get("id_token_hint")
            .is_some_and(|value| !value.is_empty())
    );
    assert_eq!(
        params.get("post_logout_redirect_uri").map(String::as_str),
        Some("http://localhost:8080/")
    );
    let cleared: Vec<String> = headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect();
    assert!(
        cleared
            .iter()
            .any(|value| value.starts_with("neohub_session=") && value.contains("Max-Age=0"))
    );
    assert!(
        cleared
            .iter()
            .any(|value| value.starts_with("neohub_csrf=") && value.contains("Max-Age=0"))
    );
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn state_is_single_use_and_open_redirects_are_rejected() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));

    let missing = send(
        &app,
        Request::get("/v1/auth/callback")
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    let (status, _, body) = body_json(missing).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["type"], "urn:neohub:invalid-state");

    let unknown = send(
        &app,
        Request::get("/v1/auth/callback?code=code-x&state=unknown")
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    assert_eq!(unknown.status(), StatusCode::BAD_REQUEST);

    let location = start_login(&app, "?return_to=https%3A%2F%2Fevil.example").await;
    let redirect_uri = format!("{PUBLIC_ISSUER}/v1/auth/callback");
    let (code, state) = op.authorize(&location, &issuer, &redirect_uri);
    let callback_uri = format!("/v1/auth/callback?code={code}&state={state}");
    let first = send(
        &app,
        Request::get(&callback_uri)
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    let flow = collect_login(first);
    assert_eq!(flow.return_to, "/");
    let replay = send(
        &app,
        Request::get(&callback_uri)
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    let (status, _, body) = body_json(replay).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["type"], "urn:neohub:invalid-state");

    let denied = send(
        &app,
        Request::get("/v1/auth/callback?error=access_denied")
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    let (status, headers, bytes) = body_bytes(denied).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(header_string(&headers, header::CONTENT_TYPE).starts_with("text/html"));
    let html = String::from_utf8(bytes).expect("html");
    assert!(html.contains("Acceso denegado"));
    assert!(html.contains("política"));
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn token_exchange_failures_do_not_leak_details() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));
    op.set_reject_exchange(true);
    let location = start_login(&app, "").await;
    let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
    let (status, _, body) = body_json(response).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:authentication-failed");
    let text = serde_json::to_string(&body).expect("json");
    assert!(!text.contains("invalid_grant"));
    assert!(!text.contains("verifier"));
    assert!(!text.contains("code_verifier"));
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn production_cookies_use_host_prefix_and_secure() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let public = "https://hub.example.test";
    let app = router(identity_state(
        &pool,
        &issuer,
        public,
        true,
        default_options(),
    ));
    let flow = perform_login(&app, &op, &issuer, public).await;
    let session_cookie = flow
        .set_cookies
        .iter()
        .find(|value| value.starts_with("__Host-neohub_session="))
        .expect("host session cookie");
    assert!(session_cookie.contains("Secure"));
    assert!(session_cookie.contains("HttpOnly"));
    assert!(!session_cookie.contains("Domain="));
    let csrf_cookie = flow
        .set_cookies
        .iter()
        .find(|value| value.starts_with("__Host-neohub_csrf="))
        .expect("host csrf cookie");
    assert!(csrf_cookie.contains("Secure"));
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}
