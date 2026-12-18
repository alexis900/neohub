//! HTTP surface: health, readiness, metrics, authentication and problem+json.

#![recursion_limit = "256"]

mod auth;
mod directory;
mod openapi;
mod services;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use axum::extract::{FromRequestParts, State};
use axum::http::request::Parts;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use neohub_directory::FieldError;
use neohub_identity::{IdentityService, Principal};
use serde::Serialize;
use sqlx::PgPool;

pub use auth::with_permission;
pub use openapi::openapi_document;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::timeout::TimeoutLayer;
use uuid::Uuid;

const REQUEST_ID: &str = "x-request-id";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Shared application state.
#[derive(Clone)]
pub struct AppState {
    pool: PgPool,
    metrics: Arc<Metrics>,
    started: Instant,
    identity: Option<IdentityService>,
}

impl AppState {
    /// Builds the state from a database pool without identity routes enabled.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self {
            pool,
            metrics: Arc::new(Metrics::default()),
            started: Instant::now(),
            identity: None,
        }
    }

    /// Builds the state with the identity service enabled.
    #[must_use]
    pub fn with_identity(pool: PgPool, identity: IdentityService) -> Self {
        Self {
            pool,
            metrics: Arc::new(Metrics::default()),
            started: Instant::now(),
            identity: Some(identity),
        }
    }

    /// Database pool.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Identity service, when configured.
    #[must_use]
    pub fn identity(&self) -> Option<&IdentityService> {
        self.identity.as_ref()
    }
}

/// Authenticated caller extracted from request extensions inserted by a guard.
///
/// A route without an authorization guard has no extension and fails closed.
#[derive(Debug, Clone)]
pub struct CurrentPrincipal(pub Principal);

impl<S> FromRequestParts<S> for CurrentPrincipal
where
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<Principal>()
            .cloned()
            .map(Self)
            .ok_or_else(ApiError::unauthenticated)
    }
}

/// Process counters exposed on `/metrics`.
#[derive(Debug, Default)]
pub struct Metrics {
    requests: AtomicU64,
    errors: AtomicU64,
}

impl Metrics {
    fn record(&self, status: StatusCode) {
        self.requests.fetch_add(1, Ordering::Relaxed);
        if status.is_client_error() || status.is_server_error() {
            self.errors.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// RFC 9457 problem payload.
#[derive(Debug, Serialize)]
pub struct Problem {
    #[serde(rename = "type")]
    kind: &'static str,
    title: &'static str,
    status: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    instance: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    required_permission: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    errors: Vec<FieldError>,
}

/// API error that renders as `application/problem+json`.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    kind: &'static str,
    title: &'static str,
    detail: Option<&'static str>,
    required_permission: Option<&'static str>,
    errors: Vec<FieldError>,
}

impl ApiError {
    /// Resource not found.
    #[must_use]
    pub const fn not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            kind: "urn:neohub:not-found",
            title: "Not found",
            detail: None,
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Authentication is required.
    #[must_use]
    pub const fn unauthenticated() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            kind: "urn:neohub:unauthenticated",
            title: "Authentication required",
            detail: None,
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Session expired or was revoked.
    #[must_use]
    pub const fn session_expired() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            kind: "urn:neohub:session-expired",
            title: "Session expired",
            detail: Some("Sign in again to continue."),
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Authentication callback failed.
    #[must_use]
    pub const fn authentication_failed() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            kind: "urn:neohub:authentication-failed",
            title: "Authentication failed",
            detail: None,
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Invalid login state or callback query.
    #[must_use]
    pub const fn invalid_login_state() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            kind: "urn:neohub:invalid-state",
            title: "Invalid login state",
            detail: None,
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// CSRF validation failed.
    #[must_use]
    pub const fn csrf_failed() -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            kind: "urn:neohub:csrf",
            title: "Request verification failed",
            detail: None,
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Missing permission.
    #[must_use]
    pub const fn forbidden(required_permission: &'static str) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            kind: "urn:neohub:forbidden",
            title: "Forbidden",
            detail: None,
            required_permission: Some(required_permission),
            errors: Vec::new(),
        }
    }

    /// Identity provider is unavailable.
    #[must_use]
    pub const fn identity_unavailable() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            kind: "urn:neohub:identity-unavailable",
            title: "Identity provider unavailable",
            detail: None,
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Request payload failed field validation.
    #[must_use]
    pub fn validation(errors: Vec<FieldError>) -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            kind: "urn:neohub:validation",
            title: "Invalid request",
            detail: Some("Some fields are invalid."),
            required_permission: None,
            errors,
        }
    }

    /// Conflict with existing state or dependencies.
    #[must_use]
    pub const fn conflict(detail: &'static str) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            kind: "urn:neohub:conflict",
            title: "Conflict",
            detail: Some(detail),
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Optimistic concurrency precondition failed.
    #[must_use]
    pub const fn precondition_failed() -> Self {
        Self {
            status: StatusCode::PRECONDITION_FAILED,
            kind: "urn:neohub:precondition-failed",
            title: "Precondition failed",
            detail: Some("If-Match does not match the current ETag."),
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Required `If-Match` header is missing.
    #[must_use]
    pub const fn precondition_required() -> Self {
        Self {
            status: StatusCode::PRECONDITION_REQUIRED,
            kind: "urn:neohub:precondition-required",
            title: "Precondition required",
            detail: Some("If-Match header is required."),
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Sensitive operation requires fresh step-up authentication.
    #[must_use]
    pub const fn step_up_required() -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            kind: "urn:neohub:step-up-required",
            title: "Step-up required",
            detail: Some("Reauthenticate with aal 2 to perform this operation."),
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Service cannot serve traffic yet.
    #[must_use]
    pub const fn unavailable() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            kind: "urn:neohub:unavailable",
            title: "Service unavailable",
            detail: Some("The database is not ready."),
            required_permission: None,
            errors: Vec::new(),
        }
    }

    /// Unexpected failure.
    #[must_use]
    pub const fn internal() -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            kind: "urn:neohub:internal",
            title: "Internal error",
            detail: None,
            required_permission: None,
            errors: Vec::new(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let problem = Problem {
            kind: self.kind,
            title: self.title,
            status: self.status.as_u16(),
            detail: self.detail,
            instance: None,
            required_permission: self.required_permission,
            errors: self.errors,
        };
        let mut response = (self.status, Json(problem)).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}

/// Builds the HTTP router.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/readyz", get(ready))
        .route("/metrics", get(metrics))
        .route("/openapi.json", get(openapi))
        .route("/v1/auth/login", get(auth::login))
        .route("/v1/auth/callback", get(auth::callback))
        .route("/v1/auth/session", get(auth::session))
        .route("/v1/auth/logout", post(auth::logout))
        .merge(directory::routes(&state))
        .merge(services::routes(&state))
        .fallback(not_found)
        .layer(middleware::from_fn_with_state(
            state.clone(),
            count_requests,
        ))
        .layer(middleware::from_fn(request_id))
        .layer(middleware::from_fn(problem_responses))
        .layer(middleware::from_fn(security_headers))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(CatchPanicLayer::new())
        .layer(RequestBodyLimitLayer::new(1024 * 1024))
        .with_state(state)
}

async fn health() -> &'static str {
    "ok"
}

async fn ready(State(state): State<AppState>) -> Response {
    let probe = async {
        sqlx::query_scalar::<_, i32>("SELECT 1")
            .fetch_one(state.pool())
            .await?;
        let failed: i64 =
            sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations WHERE success = false")
                .fetch_one(state.pool())
                .await?;
        if failed > 0 {
            return Err(sqlx::Error::Protocol("failed migrations".into()));
        }
        Ok::<(), sqlx::Error>(())
    };
    match tokio::time::timeout(Duration::from_secs(2), probe).await {
        Ok(Ok(())) => (StatusCode::OK, "ready").into_response(),
        _ => ApiError::unavailable().into_response(),
    }
}

async fn metrics(State(state): State<AppState>) -> Response {
    let body = format!(
        "neohub_requests_total {}\nneohub_errors_total {}\nneohub_uptime_seconds {}\n",
        state.metrics.requests.load(Ordering::Relaxed),
        state.metrics.errors.load(Ordering::Relaxed),
        state.started.elapsed().as_secs()
    );
    ([(header::CONTENT_TYPE, "text/plain; version=0.0.4")], body).into_response()
}

async fn openapi() -> Json<serde_json::Value> {
    Json(openapi_document())
}

async fn not_found() -> ApiError {
    ApiError::not_found()
}

async fn request_id(mut request: axum::extract::Request, next: Next) -> Response {
    let id = request
        .headers()
        .get(REQUEST_ID)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
        .unwrap_or_else(|| Uuid::now_v7().to_string());
    if let Ok(value) = HeaderValue::from_str(&id) {
        request.headers_mut().insert(REQUEST_ID, value.clone());
        let mut response = next.run(request).await;
        response.headers_mut().insert(REQUEST_ID, value);
        return response;
    }
    next.run(request).await
}

async fn count_requests(
    State(state): State<AppState>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    let response = next.run(request).await;
    state.metrics.record(response.status());
    response
}

async fn security_headers(request: axum::extract::Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        "content-security-policy",
        HeaderValue::from_static(
            "default-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'",
        ),
    );
    response
}

async fn problem_responses(request: axum::extract::Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let status = response.status();
    if !(status.is_client_error() || status.is_server_error()) {
        return response;
    }
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let is_problem = content_type.starts_with("application/problem+json");
    let is_html_page = content_type.starts_with("text/html");
    if is_problem || is_html_page {
        return response;
    }
    let (kind, title) = match status {
        StatusCode::REQUEST_TIMEOUT => ("urn:neohub:timeout", "Request timeout"),
        StatusCode::PAYLOAD_TOO_LARGE => ("urn:neohub:payload-too-large", "Payload too large"),
        StatusCode::METHOD_NOT_ALLOWED => ("urn:neohub:method-not-allowed", "Method not allowed"),
        _ if status.is_server_error() => ("urn:neohub:internal", "Internal error"),
        _ => ("urn:neohub:invalid-request", "Invalid request"),
    };
    let problem = Problem {
        kind,
        title,
        status: status.as_u16(),
        detail: None,
        instance: None,
        required_permission: None,
        errors: Vec::new(),
    };
    let body = serde_json::to_vec(&problem).unwrap_or_default();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    if let Ok(length) = HeaderValue::from_str(&body.len().to_string()) {
        headers.insert(header::CONTENT_LENGTH, length);
    }
    *response.body_mut() = axum::body::Body::from(body);
    response
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt as _;

    use super::{AppState, router};

    fn state() -> AppState {
        let pool = PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_millis(50))
            .connect_lazy("postgres://neohub:neohub@127.0.0.1:1/neohub")
            .expect("lazy pool");
        AppState::new(pool)
    }

    #[tokio::test]
    async fn health_is_alive() {
        let response = router(state())
            .oneshot(
                Request::get("/healthz")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn unknown_routes_are_problem_json() {
        let response = router(state())
            .oneshot(Request::get("/nope").body(Body::empty()).expect("request"))
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("application/problem+json")
        );
    }

    #[tokio::test]
    async fn every_response_has_a_request_id() {
        let response = router(state())
            .oneshot(
                Request::get("/healthz")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert!(response.headers().contains_key("x-request-id"));
    }

    #[tokio::test]
    async fn readiness_fails_closed_without_a_database() {
        let response = router(state())
            .oneshot(
                Request::get("/readyz")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
}
