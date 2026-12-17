//! Identity orchestration result and error types.

use uuid::Uuid;

use crate::permissions::Principal;

/// Identity flow failure.
#[derive(Debug, thiserror::Error)]
pub enum IdentityError {
    /// Invalid relying party configuration.
    #[error("invalid identity configuration: {0}")]
    Config(String),
    /// Cryptographic operation failed.
    #[error("cryptographic operation failed")]
    Crypto,
    /// The login state is unknown, reused or expired.
    #[error("invalid or expired login state")]
    InvalidState,
    /// The identity returned by NeoID was inconsistent or not allowed.
    #[error("identity could not be accepted")]
    InvalidIdentity,
    /// The provider returned an unexpected response or could not be reached.
    #[error("identity provider unavailable")]
    ProviderUnavailable,
    /// No valid session cookie was presented.
    #[error("not authenticated")]
    Unauthenticated,
    /// The session expired, was revoked or was invalidated by revalidation.
    #[error("session expired or revoked")]
    SessionExpired,
    /// Unexpected internal identity failure.
    #[error("internal identity error")]
    Internal,
    /// Database operation failed.
    #[error("database error")]
    Database(#[from] sqlx::Error),
}

/// Redirect produced when starting a login.
#[derive(Debug, Clone)]
pub struct LoginStart {
    /// Authorization URL to send the browser to.
    pub redirect_url: String,
}

/// Result of a successful OIDC callback.
#[derive(Debug, Clone)]
pub struct LoginResult {
    /// Opaque session token to set in the session cookie.
    pub session_token: String,
    /// CSRF token to set in the double-submit cookie.
    pub csrf_token: String,
    /// Validated internal path to return to after login.
    pub return_to: String,
    /// Authenticated principal.
    pub principal: Principal,
}

/// Active session loaded for a request.
#[derive(Debug, Clone)]
pub struct ValidatedSession {
    /// Session row identifier.
    pub id: Uuid,
    /// Authenticated principal.
    pub principal: Principal,
    /// SHA-256 of the CSRF token bound to the session.
    pub csrf_hash: [u8; 32],
    /// Display name for the account menu.
    pub display_name: Option<String>,
    /// Email for the account menu.
    pub email: Option<String>,
}

/// Result of logging out.
#[derive(Debug, Clone)]
pub struct LogoutResult {
    /// RP-initiated logout URL, when an ID token was available.
    pub redirect_url: Option<String>,
}

/// Rows removed by the expired session cleanup job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CleanupReport {
    /// Expired or revoked sessions deleted.
    pub sessions: u64,
    /// Expired login requests deleted.
    pub login_requests: u64,
}
