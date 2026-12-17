//! Authentication routes, cookies, CSRF and the permission guard.

use axum::extract::{Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::Router;
use axum::{Json, middleware};
use neohub_audit::{AuditLog, AuditResult, NewEvent};
use neohub_identity::{
    CSRF_HEADER, IdentityError, IdentityService, Principal, ValidatedSession, cookie_value,
};
use serde::{Deserialize, Serialize};

use crate::{ApiError, AppState};

const NO_STORE: &str = "no-store";

/// Query accepted by `GET /v1/auth/login`.
#[derive(Debug, Deserialize)]
pub struct LoginQuery {
    /// Optional internal path to return to after login.
    pub return_to: Option<String>,
}

/// Query accepted by `GET /v1/auth/callback`.
#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    /// Authorization code.
    pub code: Option<String>,
    /// Opaque state echoed by NeoID.
    pub state: Option<String>,
    /// OAuth error code.
    pub error: Option<String>,
}

/// Organization shown in the session response.
#[derive(Debug, Serialize)]
pub struct OrganizationView {
    /// Organization identifier from the session.
    pub id: String,
    /// Organization slug from the session.
    pub slug: String,
}

/// Safe session representation returned to the browser.
#[derive(Debug, Serialize)]
pub struct SessionResponse {
    /// Subject identifier from NeoID.
    pub subject: String,
    /// Display name.
    pub name: Option<String>,
    /// Email address.
    pub email: Option<String>,
    /// Organization scope from the session.
    pub organization: OrganizationView,
    /// Effective permissions.
    pub permissions: Vec<String>,
    /// Authentication assurance level.
    pub aal: i16,
    /// Authentication methods.
    pub amr: Vec<String>,
    /// Original authentication timestamp.
    pub auth_time: i64,
    /// CSRF token for the double-submit header.
    pub csrf_token: Option<String>,
}

/// Logout response for clients that request JSON.
#[derive(Debug, Serialize)]
pub struct LogoutResponse {
    /// RP-initiated logout URL, when an ID token was available.
    pub logout_url: Option<String>,
}

/// Starts the OIDC authorization code flow with PKCE.
pub async fn login(State(state): State<AppState>, Query(query): Query<LoginQuery>) -> Response {
    let Some(identity) = state.identity() else {
        return ApiError::identity_unavailable().into_response();
    };
    match identity.begin_login(query.return_to.as_deref()).await {
        Ok(start) => {
            let mut response = Redirect::to(&start.redirect_url).into_response();
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
            response
        }
        Err(error) => identity_error(error).into_response(),
    }
}

/// Completes the OIDC callback and establishes an opaque session.
pub async fn callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<CallbackQuery>,
) -> Response {
    let Some(identity) = state.identity() else {
        return ApiError::identity_unavailable().into_response();
    };
    if let Some(error) = query.error.as_deref() {
        if error == "access_denied" {
            return denied_page();
        }
        return ApiError::invalid_login_state().into_response();
    }
    let (Some(code), Some(state_value)) = (query.code.as_deref(), query.state.as_deref()) else {
        return ApiError::invalid_login_state().into_response();
    };
    let result = match identity.complete_login(code, state_value).await {
        Ok(result) => result,
        Err(error) => return identity_error(error).into_response(),
    };
    record_audit(
        &state,
        &headers,
        Some(&result.principal.subject),
        "auth.login",
        Some(&result.principal.organization_slug),
        AuditResult::Allowed,
        serde_json::json!({"organization_id": result.principal.organization_id}),
    )
    .await;
    let session_cookie = match identity.session_cookie_header(&result.session_token) {
        Ok(cookie) => cookie,
        Err(error) => return identity_error(error).into_response(),
    };
    let csrf_cookie = match identity.csrf_cookie_header(&result.csrf_token) {
        Ok(cookie) => cookie,
        Err(error) => return identity_error(error).into_response(),
    };
    let mut response = Redirect::to(&result.return_to).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
    append_cookie(headers, &session_cookie);
    append_cookie(headers, &csrf_cookie);
    response
}

/// Returns the safe session view, including the CSRF token for the SPA.
pub async fn session(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(identity) = state.identity() else {
        return ApiError::identity_unavailable().into_response();
    };
    let Some(token) = session_cookie(identity, &headers) else {
        return ApiError::unauthenticated().into_response();
    };
    let validated = match identity.load_session(token).await {
        Ok(session) => session,
        Err(error) => return identity_error(error).into_response(),
    };
    let cookie_header = headers
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let csrf_token = cookie_value(cookie_header, identity.csrf_cookie_name()).map(str::to_owned);
    let body = SessionResponse {
        subject: validated.principal.subject.clone(),
        name: validated.display_name,
        email: validated.email,
        organization: OrganizationView {
            id: validated.principal.organization_id,
            slug: validated.principal.organization_slug,
        },
        permissions: validated.principal.permissions,
        aal: validated.principal.aal,
        amr: validated.principal.amr,
        auth_time: validated.principal.auth_time,
        csrf_token,
    };
    let mut response = Json(body).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
    response
}

/// Revokes the refresh token at NeoID, revokes the local session and starts
/// RP-initiated logout.
pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(identity) = state.identity() else {
        return ApiError::identity_unavailable().into_response();
    };
    let Some(token) = session_cookie(identity, &headers) else {
        return ApiError::unauthenticated().into_response();
    };
    let validated = match identity.load_session(token).await {
        Ok(session) => session,
        Err(error) => return identity_error(error).into_response(),
    };
    if let Err(error) = verify_mutation(identity, &validated, &headers) {
        record_audit(
            &state,
            &headers,
            Some(&validated.principal.subject),
            "auth.logout.denied",
            None,
            AuditResult::Denied,
            serde_json::json!({"reason": "csrf"}),
        )
        .await;
        return error.into_response();
    }
    let result = match identity.logout(token).await {
        Ok(result) => result,
        Err(error) => return identity_error(error).into_response(),
    };
    record_audit(
        &state,
        &headers,
        Some(&validated.principal.subject),
        "auth.logout",
        Some(&validated.principal.organization_slug),
        AuditResult::Allowed,
        serde_json::json!({}),
    )
    .await;
    let wants_json = headers
        .get(header::ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| {
            value.split(',').any(|entry| {
                entry
                    .split(';')
                    .next()
                    .is_some_and(|media| media.trim().eq_ignore_ascii_case("application/json"))
            })
        });
    let mut response = if wants_json {
        Json(LogoutResponse {
            logout_url: result.redirect_url,
        })
        .into_response()
    } else {
        match result.redirect_url {
            Some(url) => Redirect::to(&url).into_response(),
            None => StatusCode::NO_CONTENT.into_response(),
        }
    };
    let response_headers = response.headers_mut();
    response_headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
    append_cookie(response_headers, &identity.clear_session_cookie_header());
    append_cookie(response_headers, &identity.clear_csrf_cookie_header());
    response
}

/// Wraps a router with authentication, CSRF and a required permission guard.
///
/// Every route under `routes` requires a valid session, a matching `Origin`
/// and double-submit CSRF token on unsafe methods, and the exact permission.
pub fn with_permission(
    state: AppState,
    permission: &'static str,
    routes: Router<AppState>,
) -> Router<AppState> {
    routes.route_layer(middleware::from_fn_with_state(
        (state, permission),
        permission_guard,
    ))
}

pub(crate) async fn permission_guard(
    State((state, permission)): State<(AppState, &'static str)>,
    mut request: Request,
    next: Next,
) -> Response {
    let Some(identity) = state.identity() else {
        return ApiError::identity_unavailable().into_response();
    };
    let Some(token) = session_cookie(identity, request.headers()) else {
        return ApiError::unauthenticated().into_response();
    };
    let validated = match identity.load_session(token).await {
        Ok(session) => session,
        Err(error) => return identity_error(error).into_response(),
    };
    if is_mutation(request.method())
        && let Err(error) = verify_mutation(identity, &validated, request.headers())
    {
        record_audit(
            &state,
            request.headers(),
            Some(&validated.principal.subject),
            "auth.csrf.denied",
            Some(request.uri().path()),
            AuditResult::Denied,
            serde_json::json!({"reason": "csrf"}),
        )
        .await;
        return error.into_response();
    }
    if !validated.principal.has_permission(permission) {
        record_audit(
            &state,
            request.headers(),
            Some(&validated.principal.subject),
            "auth.permission.denied",
            Some(request.uri().path()),
            AuditResult::Denied,
            serde_json::json!({
                "required_permission": permission,
                "organization_id": validated.principal.organization_id
            }),
        )
        .await;
        return ApiError::forbidden(permission).into_response();
    }
    request
        .extensions_mut()
        .insert::<Principal>(validated.principal);
    next.run(request).await
}

fn session_cookie<'a>(identity: &IdentityService, headers: &'a HeaderMap) -> Option<&'a str> {
    let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
    cookie_value(cookie_header, identity.session_cookie_name())
}

fn verify_mutation(
    identity: &IdentityService,
    session: &ValidatedSession,
    headers: &HeaderMap,
) -> Result<(), ApiError> {
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if !identity.verify_origin(origin) {
        return Err(ApiError::csrf_failed());
    }
    let cookie_header = headers
        .get(header::COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let csrf_cookie = cookie_value(cookie_header, identity.csrf_cookie_name()).unwrap_or("");
    let csrf_header = headers
        .get(CSRF_HEADER)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if !identity.verify_csrf(session, csrf_cookie, csrf_header) {
        return Err(ApiError::csrf_failed());
    }
    Ok(())
}

fn is_mutation(method: &Method) -> bool {
    !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

fn identity_error(error: IdentityError) -> ApiError {
    match error {
        IdentityError::Unauthenticated => ApiError::unauthenticated(),
        IdentityError::SessionExpired => ApiError::session_expired(),
        IdentityError::InvalidState => ApiError::invalid_login_state(),
        IdentityError::InvalidIdentity => ApiError::authentication_failed(),
        IdentityError::ProviderUnavailable => ApiError::identity_unavailable(),
        IdentityError::Config(_)
        | IdentityError::Crypto
        | IdentityError::Internal
        | IdentityError::Database(_) => {
            tracing::error!(%error, "identity operation failed");
            ApiError::internal()
        }
    }
}

fn append_cookie(headers: &mut HeaderMap, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        headers.append(header::SET_COOKIE, value);
    }
}

fn denied_page() -> Response {
    let body = "<!doctype html><html lang=\"es\"><head><meta charset=\"utf-8\">\
<title>Acceso denegado</title></head><body><h1>Acceso denegado</h1>\
<p>NeoID no ha autorizado el acceso de tu cuenta a NeoHub según la política \
de roles de la aplicación.</p></body></html>";
    let mut response = (StatusCode::FORBIDDEN, body).into_response();
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
    response
}

async fn record_audit(
    state: &AppState,
    headers: &HeaderMap,
    actor: Option<&str>,
    action: &str,
    target: Option<&str>,
    result: AuditResult,
    metadata: serde_json::Value,
) {
    let request_id = headers
        .get("x-request-id")
        .and_then(|value| value.to_str().ok());
    let log = AuditLog::new(state.pool().clone());
    if let Err(error) = log
        .record(NewEvent {
            actor,
            action,
            target,
            result,
            request_id,
            metadata,
        })
        .await
    {
        tracing::warn!(%error, action, "cannot write audit event");
    }
}
