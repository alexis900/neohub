//! Test harness helpers built on the mock provider.

use axum::Router;
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::Response;
use http_body_util::BodyExt as _;
use neohub_api::AppState;
use neohub_core::Secret;
use neohub_identity::{IdentityConfig, IdentityOptions, IdentityService};
use serde_json::Value;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt as _;

use super::mock::{CLIENT_ID, CLIENT_SECRET, MockOp, ORGANIZATION};

pub(crate) async fn pool() -> PgPool {
    let url = std::env::var("TEST_DATABASE_URL")
        .or_else(|_| std::env::var("NEOHUB_DATABASE_URL"))
        .expect("TEST_DATABASE_URL or NEOHUB_DATABASE_URL must point to migrated PostgreSQL");
    PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .expect("connect test database")
}

pub(crate) fn identity_state(
    pool: &PgPool,
    issuer: &str,
    public_issuer: &str,
    secure: bool,
    options: IdentityOptions,
) -> AppState {
    let config = IdentityConfig {
        public_issuer: public_issuer.to_owned(),
        neoid_issuer: issuer.to_owned(),
        client_id: CLIENT_ID.to_owned(),
        client_secret: Secret::new(CLIENT_SECRET),
        organization: ORGANIZATION.to_owned(),
        cookie_secure: secure,
        master_key: Secret::new("0123456789abcdef0123456789abcdef"),
        neoid_ca_cert: Secret::default(),
        allow_loopback_http: true,
    };
    let identity =
        IdentityService::with_options(pool.clone(), config, options).expect("identity service");
    AppState::with_identity(pool.clone(), identity)
}

pub(crate) fn default_options() -> IdentityOptions {
    IdentityOptions::default()
}

pub(crate) async fn send(app: &Router, request: Request<axum::body::Body>) -> Response {
    app.clone()
        .oneshot(request)
        .await
        .expect("response from app")
}

pub(crate) async fn body_bytes(response: Response) -> (StatusCode, HeaderMap, Vec<u8>) {
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (status, headers, bytes.to_vec())
}

pub(crate) async fn body_json(response: Response) -> (StatusCode, HeaderMap, Value) {
    let (status, headers, bytes) = body_bytes(response).await;
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, headers, value)
}

pub(crate) fn header_string(headers: &HeaderMap, name: header::HeaderName) -> String {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_owned()
}

pub(crate) struct LoginFlow {
    pub(crate) session_pair: String,
    pub(crate) csrf_token: String,
    pub(crate) cookie_header: String,
    pub(crate) set_cookies: Vec<String>,
    pub(crate) return_to: String,
}

pub(crate) fn collect_login(response: Response) -> LoginFlow {
    let status = response.status();
    let headers = response.headers().clone();
    assert_eq!(status, StatusCode::SEE_OTHER, "callback must redirect");
    let return_to = header_string(&headers, header::LOCATION);
    let set_cookies: Vec<String> = headers
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok().map(str::to_owned))
        .collect();
    let session_raw = set_cookies
        .iter()
        .find(|value| {
            value.starts_with("neohub_session=") || value.starts_with("__Host-neohub_session=")
        })
        .expect("session cookie");
    let csrf_raw = set_cookies
        .iter()
        .find(|value| value.starts_with("neohub_csrf=") || value.starts_with("__Host-neohub_csrf="))
        .expect("csrf cookie");
    let session_pair = session_raw
        .split(';')
        .next()
        .expect("session pair")
        .to_owned();
    let csrf_pair = csrf_raw.split(';').next().expect("csrf pair").to_owned();
    let csrf_token = csrf_pair.split_once('=').expect("csrf value").1.to_owned();
    let cookie_header = format!("{session_pair}; {csrf_pair}");
    LoginFlow {
        session_pair,
        csrf_token,
        cookie_header,
        set_cookies,
        return_to,
    }
}

pub(crate) async fn start_login(app: &Router, query: &str) -> String {
    let response = send(
        app,
        Request::get(format!("/v1/auth/login{query}"))
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    let status = response.status();
    let location = header_string(response.headers(), header::LOCATION);
    assert_eq!(
        status,
        StatusCode::SEE_OTHER,
        "login must redirect: {location}"
    );
    location
}

pub(crate) async fn perform_login(
    app: &Router,
    op: &MockOp,
    op_issuer: &str,
    public_issuer: &str,
) -> LoginFlow {
    let location = start_login(app, "?return_to=%2Fapps").await;
    let redirect_uri = format!("{public_issuer}/v1/auth/callback");
    let (code, state) = op.authorize(&location, op_issuer, &redirect_uri);
    let response = send(
        app,
        Request::get(format!("/v1/auth/callback?code={code}&state={state}"))
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await;
    collect_login(response)
}

pub(crate) async fn login_to(
    app: &Router,
    op: &MockOp,
    location: &str,
    issuer: &str,
    public: &str,
) -> Response {
    let redirect_uri = format!("{public}/v1/auth/callback");
    let (code, state) = op.authorize(location, issuer, &redirect_uri);
    send(
        app,
        Request::get(format!("/v1/auth/callback?code={code}&state={state}"))
            .body(axum::body::Body::empty())
            .expect("request"),
    )
    .await
}

pub(crate) fn session_request(cookie: &str, path: &str) -> Request<axum::body::Body> {
    Request::get(path)
        .header(header::COOKIE, cookie)
        .body(axum::body::Body::empty())
        .expect("request")
}
