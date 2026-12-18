//! Helpers for directory HTTP integration tests.

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use axum::response::Response;
use http_body_util::BodyExt as _;
use neohub_api::{AppState, router};
use neohub_core::Secret;
use neohub_identity::{IdentityConfig, IdentityOptions, IdentityService};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt as _;
use uuid::Uuid;

pub(crate) const PUBLIC_ISSUER: &str = "http://localhost:8080";

pub(crate) async fn pool() -> PgPool {
    let url = std::env::var("TEST_DATABASE_URL")
        .or_else(|_| std::env::var("NEOHUB_DATABASE_URL"))
        .expect("TEST_DATABASE_URL or NEOHUB_DATABASE_URL");
    PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .expect("connect")
}

pub(crate) fn make_app(pool: &PgPool) -> Router {
    let config = IdentityConfig {
        public_issuer: PUBLIC_ISSUER.to_owned(),
        neoid_issuer: "http://127.0.0.1:1".to_owned(),
        client_id: "neohub".to_owned(),
        client_secret: Secret::new("unused"),
        organization: "homelab".to_owned(),
        cookie_secure: false,
        master_key: Secret::new("0123456789abcdef0123456789abcdef"),
        neoid_ca_cert: Secret::default(),
        allow_loopback_http: true,
    };
    let identity = IdentityService::with_options(pool.clone(), config, IdentityOptions::default())
        .expect("identity service");
    router(AppState::with_identity(pool.clone(), identity))
}

pub(crate) fn unique_slug(prefix: &str) -> String {
    format!("{prefix}-{}", Uuid::now_v7().simple())
}

pub(crate) fn unique_org() -> String {
    Uuid::now_v7().to_string()
}

#[derive(Debug, Clone)]
pub(crate) struct Session {
    pub(crate) cookie_header: String,
    pub(crate) csrf_token: String,
}

fn hash(value: &str) -> Vec<u8> {
    Sha256::digest(value.as_bytes()).to_vec()
}

pub(crate) async fn create_session(
    pool: &PgPool,
    org_id: &str,
    permissions: &[&str],
    aal: i16,
    auth_age_seconds: i64,
) -> Session {
    let token = format!("dir-session-{}", Uuid::now_v7());
    let csrf = format!("dir-csrf-{}", Uuid::now_v7());
    let subject = format!("subject-{}", Uuid::now_v7());
    let id = Uuid::now_v7();
    let permission_values: Vec<String> = permissions
        .iter()
        .map(|value| (*value).to_owned())
        .collect();
    sqlx::query(
        "INSERT INTO hub_sessions
            (id, token_hash, csrf_hash, subject, organization_id, organization_slug,
             permissions, aal, amr, auth_time, nonce, sid, display_name, email,
             access_token_enc, refresh_token_enc, id_token_enc,
             access_expires_at, idle_expires_at, expires_at)
         VALUES
            ($1, $2, $3, $4, $5, 'homelab', $6, $7, ARRAY['pwd'],
             now() - make_interval(secs => $8), 'nonce', 'sid', 'Test User',
             'test@example.test', $9, NULL, $9,
             now() + interval '1 hour', now() + interval '1 hour',
             now() + interval '12 hours')",
    )
    .bind(id)
    .bind(hash(&token))
    .bind(hash(&csrf))
    .bind(&subject)
    .bind(org_id)
    .bind(&permission_values)
    .bind(aal)
    .bind(auth_age_seconds as f64)
    .bind(vec![1_u8, 2, 3])
    .execute(pool)
    .await
    .expect("insert session");
    let _ = subject;
    Session {
        cookie_header: format!("neohub_session={token}; neohub_csrf={csrf}"),
        csrf_token: csrf,
    }
}

pub(crate) async fn manage_session(pool: &PgPool, org_id: &str) -> Session {
    create_session(
        pool,
        org_id,
        &["neohub.app.read", "neohub.app.manage"],
        2,
        60,
    )
    .await
}

pub(crate) async fn read_session(pool: &PgPool, org_id: &str) -> Session {
    create_session(pool, org_id, &["neohub.app.read"], 2, 60).await
}

pub(crate) async fn service_manage_session(pool: &PgPool, org_id: &str) -> Session {
    create_session(
        pool,
        org_id,
        &[
            "neohub.app.read",
            "neohub.app.manage",
            "neohub.service.read",
            "neohub.service.manage",
        ],
        2,
        60,
    )
    .await
}

pub(crate) async fn service_read_session(pool: &PgPool, org_id: &str) -> Session {
    create_session(pool, org_id, &["neohub.service.read"], 2, 60).await
}

pub(crate) async fn send(
    app: &Router,
    method: Method,
    path: &str,
    session: Option<&Session>,
    body: Option<Value>,
    extra_headers: &[(&str, &str)],
) -> Response {
    let mut builder = Request::builder().method(method.clone()).uri(path);
    if let Some(session) = session {
        builder = builder.header(header::COOKIE, &session.cookie_header);
        if method != Method::GET && method != Method::HEAD {
            builder = builder
                .header(header::ORIGIN, PUBLIC_ISSUER)
                .header("x-csrf-token", &session.csrf_token);
        }
    }
    for (name, value) in extra_headers {
        builder = builder.header(*name, *value);
    }
    let body = match body {
        Some(value) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(serde_json::to_vec(&value).expect("json"))
        }
        None => Body::empty(),
    };
    app.clone()
        .oneshot(builder.body(body).expect("request"))
        .await
        .expect("response")
}

pub(crate) async fn json_response(response: Response) -> (StatusCode, HeaderMap, Value) {
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, headers, value)
}

pub(crate) fn etag(headers: &HeaderMap) -> String {
    headers
        .get(header::ETAG)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_owned()
}

pub(crate) fn app_payload(slug: &str) -> Value {
    json!({
        "slug": slug,
        "name": "Test Application",
        "summary": "Application summary",
        "description_md": "Long description",
        "homepage_url": "https://app.example.test",
        "docs_url": "https://docs.example.test",
        "icon_url": "https://app.example.test/icon.svg",
        "status": "available",
        "neoid_application_slug": "neohub",
        "distribution_package": "test.application",
        "labels": ["backend", "ops", "backend"]
    })
}

pub(crate) async fn audit_count(pool: &PgPool, action: &str, target: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE action = $1 AND target = $2")
        .bind(action)
        .bind(target)
        .fetch_one(pool)
        .await
        .expect("audit count")
}
