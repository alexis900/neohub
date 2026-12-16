//! Login, opaque sessions, CSRF and revalidation flows.

use std::time::Duration;

use neohub_core::{Config, Secret};
use sqlx::{PgPool, Row as _};
use url::Url;
use uuid::Uuid;

use crate::crypto::{Crypto, constant_time_eq, random_token, sha256};
use crate::oidc::{OidcClient, OidcError, pkce_challenge, unix_now};
use crate::permissions::Principal;

/// Relying party configuration derived from [`Config`].
#[derive(Debug, Clone)]
pub struct IdentityConfig {
    /// Public NeoHub issuer, used to build redirect and post-logout URIs.
    pub public_issuer: String,
    /// NeoID issuer URL.
    pub neoid_issuer: String,
    /// OAuth client identifier.
    pub client_id: String,
    /// OAuth client secret.
    pub client_secret: Secret,
    /// Organization slug requested from NeoID.
    pub organization: String,
    /// Whether cookies carry the `Secure` attribute and `__Host-` prefix.
    pub cookie_secure: bool,
    /// Master key used to encrypt tokens at rest.
    pub master_key: Secret,
}

impl IdentityConfig {
    /// Builds the identity configuration from the application configuration.
    #[must_use]
    pub fn from_config(config: &Config) -> Self {
        Self {
            public_issuer: config.issuer.clone(),
            neoid_issuer: config.neoid.issuer.clone(),
            client_id: config.neoid.client_id.clone(),
            client_secret: config.neoid.client_secret.clone(),
            organization: config.neoid.organization.clone(),
            cookie_secure: config.security.cookie_secure,
            master_key: config.master_key.clone(),
        }
    }
}

/// Tunable lifetimes and intervals.
#[derive(Debug, Clone)]
pub struct IdentityOptions {
    /// Minimum delay between UserInfo revalidations.
    pub revalidate_after: Duration,
    /// Authorization request lifetime.
    pub login_ttl: Duration,
    /// Sliding idle timeout.
    pub idle_timeout: Duration,
    /// Absolute session lifetime.
    pub absolute_timeout: Duration,
    /// Refresh the access token when it expires within this window.
    pub refresh_skew: Duration,
    /// HTTP timeout for calls to NeoID.
    pub http_timeout: Duration,
}

impl Default for IdentityOptions {
    fn default() -> Self {
        Self {
            revalidate_after: Duration::from_secs(45),
            login_ttl: Duration::from_secs(600),
            idle_timeout: Duration::from_secs(30 * 60),
            absolute_timeout: Duration::from_secs(12 * 60 * 60),
            refresh_skew: Duration::from_secs(60),
            http_timeout: Duration::from_secs(5),
        }
    }
}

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

/// Identity service: OIDC login, sessions, CSRF and UserInfo revalidation.
#[derive(Clone)]
pub struct IdentityService {
    pool: PgPool,
    config: IdentityConfig,
    options: IdentityOptions,
    oidc: OidcClient,
    crypto: Crypto,
    origin: String,
}

impl std::fmt::Debug for IdentityService {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IdentityService")
            .field("config", &self.config)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl IdentityService {
    /// Builds the identity service with default lifetimes.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError::Config`] or [`IdentityError::Crypto`] when the
    /// configuration is not usable.
    pub fn new(pool: PgPool, config: IdentityConfig) -> Result<Self, IdentityError> {
        Self::with_options(pool, config, IdentityOptions::default())
    }

    /// Builds the identity service with explicit options.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError::Config`] or [`IdentityError::Crypto`] when the
    /// configuration is not usable.
    pub fn with_options(
        pool: PgPool,
        config: IdentityConfig,
        options: IdentityOptions,
    ) -> Result<Self, IdentityError> {
        let public = Url::parse(&config.public_issuer)
            .map_err(|_| IdentityError::Config("public issuer must be a URL".to_owned()))?;
        let origin = public.origin().ascii_serialization();
        let oidc = OidcClient::new(
            &config.neoid_issuer,
            &config.client_id,
            config.client_secret.clone(),
            options.http_timeout,
        )
        .map_err(|_| IdentityError::Config("NeoID issuer must be a URL".to_owned()))?;
        let crypto = Crypto::new(config.master_key.expose().as_bytes())
            .map_err(|_| IdentityError::Crypto)?;
        Ok(Self {
            pool,
            config,
            options,
            oidc,
            crypto,
            origin,
        })
    }

    /// Cookie name for the opaque session.
    #[must_use]
    pub fn session_cookie_name(&self) -> &'static str {
        if self.config.cookie_secure {
            "__Host-neohub_session"
        } else {
            "neohub_session"
        }
    }

    /// Cookie name for the double-submit CSRF token.
    #[must_use]
    pub fn csrf_cookie_name(&self) -> &'static str {
        if self.config.cookie_secure {
            "__Host-neohub_csrf"
        } else {
            "neohub_csrf"
        }
    }

    /// Whether the session cookie must carry `Secure`.
    #[must_use]
    pub fn cookies_secure(&self) -> bool {
        self.config.cookie_secure
    }

    /// Exact redirect URI registered in NeoID.
    #[must_use]
    pub fn redirect_uri(&self) -> String {
        format!(
            "{}/v1/auth/callback",
            self.config.public_issuer.trim_end_matches('/')
        )
    }

    /// Post-logout URI registered in NeoID.
    #[must_use]
    pub fn post_logout_uri(&self) -> String {
        format!("{}/", self.config.public_issuer.trim_end_matches('/'))
    }

    /// Checks an `Origin` header against the public issuer origin.
    #[must_use]
    pub fn verify_origin(&self, origin: &str) -> bool {
        !origin.is_empty() && origin == self.origin
    }

    /// Validates a double-submit CSRF token bound to the session.
    #[must_use]
    pub fn verify_csrf(
        &self,
        session: &ValidatedSession,
        cookie_token: &str,
        header_token: &str,
    ) -> bool {
        if cookie_token.is_empty() || header_token.is_empty() || cookie_token != header_token {
            return false;
        }
        constant_time_eq(&session.csrf_hash, &sha256(header_token.as_bytes()))
    }

    /// Creates a single-use login request and returns the authorization URL.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError::Database`] when the login request cannot be stored.
    pub async fn begin_login(&self, return_to: Option<&str>) -> Result<LoginStart, IdentityError> {
        let id = Uuid::now_v7();
        let state = random_token();
        let nonce = random_token();
        let verifier = random_token();
        let challenge = pkce_challenge(&verifier);
        let safe_return = sanitize_return_to(return_to);
        let verifier_enc = self
            .crypto
            .encrypt(id.as_bytes(), verifier.as_bytes())
            .map_err(|_| IdentityError::Crypto)?;
        sqlx::query("DELETE FROM login_requests WHERE expires_at <= now()")
            .execute(&self.pool)
            .await?;
        sqlx::query(
            "INSERT INTO login_requests
                (id, state, nonce, pkce_verifier_enc, return_to, expires_at)
             VALUES ($1, $2, $3, $4, $5, now() + make_interval(secs => $6))",
        )
        .bind(id)
        .bind(&state)
        .bind(&nonce)
        .bind(&verifier_enc)
        .bind(&safe_return)
        .bind(self.options.login_ttl.as_secs_f64())
        .execute(&self.pool)
        .await?;
        let redirect_url = self
            .oidc
            .authorize_url(
                &self.redirect_uri(),
                &state,
                &nonce,
                &challenge,
                &self.config.organization,
            )
            .map_err(|_| IdentityError::Config("cannot build authorization URL".to_owned()))?;
        Ok(LoginStart { redirect_url })
    }

    /// Completes the callback: consumes state, exchanges code, validates the ID
    /// token, checks UserInfo and creates the opaque session.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError::InvalidState`], [`IdentityError::InvalidIdentity`],
    /// [`IdentityError::ProviderUnavailable`], [`IdentityError::Crypto`] or a
    /// database error.
    pub async fn complete_login(
        &self,
        code: &str,
        state: &str,
    ) -> Result<LoginResult, IdentityError> {
        let row = sqlx::query(
            "DELETE FROM login_requests
              WHERE state = $1 AND expires_at > now()
          RETURNING id, nonce, pkce_verifier_enc, return_to",
        )
        .bind(state)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(IdentityError::InvalidState)?;
        let request_id: Uuid = row.try_get("id")?;
        let nonce: String = row.try_get("nonce")?;
        let verifier_enc: Vec<u8> = row.try_get("pkce_verifier_enc")?;
        let return_to: Option<String> = row.try_get("return_to")?;
        let verifier = self
            .crypto
            .decrypt(request_id.as_bytes(), &verifier_enc)
            .map_err(|_| IdentityError::InvalidState)?;
        let verifier = String::from_utf8(verifier).map_err(|_| IdentityError::InvalidState)?;

        let tokens = self
            .oidc
            .exchange_code(code, &self.redirect_uri(), &verifier)
            .await
            .map_err(map_oidc_error)?;
        let id_token = tokens
            .id_token
            .clone()
            .ok_or(IdentityError::InvalidIdentity)?;
        let claims = self
            .oidc
            .validate_id_token(&id_token, &nonce, true)
            .await
            .map_err(map_oidc_error)?;
        let info = self
            .oidc
            .userinfo(&tokens.access_token)
            .await
            .map_err(map_oidc_error)?;
        if info.sub != claims.sub
            || info.org != self.config.organization
            || claims.org != info.org
            || claims.org_id != info.org_id
        {
            return Err(IdentityError::InvalidIdentity);
        }
        if tokens.expires_in <= 0 {
            return Err(IdentityError::InvalidIdentity);
        }

        let session_id = Uuid::now_v7();
        let session_token = random_token();
        let csrf_token = random_token();
        let token_hash = sha256(session_token.as_bytes());
        let csrf_hash = sha256(csrf_token.as_bytes());
        let access_enc = self
            .crypto
            .encrypt(session_id.as_bytes(), tokens.access_token.as_bytes())
            .map_err(|_| IdentityError::Crypto)?;
        let refresh_enc = tokens
            .refresh_token
            .as_deref()
            .map(|token| self.crypto.encrypt(session_id.as_bytes(), token.as_bytes()))
            .transpose()
            .map_err(|_| IdentityError::Crypto)?;
        let id_enc = self
            .crypto
            .encrypt(session_id.as_bytes(), id_token.as_bytes())
            .map_err(|_| IdentityError::Crypto)?;
        let auth_time =
            i64::try_from(claims.auth_time).map_err(|_| IdentityError::InvalidIdentity)?;
        let display_name = info.name.or(claims.name);
        let email = info.email.or(claims.email);
        sqlx::query(
            "INSERT INTO hub_sessions
                (id, token_hash, csrf_hash, subject, organization_id, organization_slug,
                 permissions, aal, amr, auth_time, nonce, sid, display_name, email,
                 access_token_enc, refresh_token_enc, id_token_enc,
                 access_expires_at, idle_expires_at, expires_at)
             VALUES
                ($1, $2, $3, $4, $5, $6, $7, $8, $9, to_timestamp($10), $11, $12, $13, $14,
                 $15, $16, $17,
                 now() + make_interval(secs => $18),
                 now() + make_interval(secs => $19),
                 now() + make_interval(secs => $20))",
        )
        .bind(session_id)
        .bind(token_hash.as_slice())
        .bind(csrf_hash.as_slice())
        .bind(&claims.sub)
        .bind(&info.org_id)
        .bind(&info.org)
        .bind(&info.permissions)
        .bind(claims.aal)
        .bind(&claims.amr)
        .bind(auth_time)
        .bind(&nonce)
        .bind(&claims.sid)
        .bind(&display_name)
        .bind(&email)
        .bind(&access_enc)
        .bind(&refresh_enc)
        .bind(&id_enc)
        .bind(tokens.expires_in as f64)
        .bind(self.options.idle_timeout.as_secs_f64())
        .bind(self.options.absolute_timeout.as_secs_f64())
        .execute(&self.pool)
        .await?;

        let principal = Principal {
            subject: claims.sub,
            organization_id: info.org_id,
            organization_slug: info.org,
            permissions: info.permissions,
            aal: claims.aal,
            amr: claims.amr,
            auth_time,
        };
        Ok(LoginResult {
            session_token,
            csrf_token,
            return_to: return_to.unwrap_or_else(|| "/".to_owned()),
            principal,
        })
    }

    /// Loads and validates a session, revalidating with UserInfo when due and
    /// rotating the refresh token when the access token is close to expiry.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError::Unauthenticated`] when the cookie is unknown,
    /// [`IdentityError::SessionExpired`] when the session is expired, revoked or
    /// rejected by NeoID, [`IdentityError::ProviderUnavailable`] when UserInfo
    /// cannot be reached, and database errors.
    pub async fn load_session(&self, token: &str) -> Result<ValidatedSession, IdentityError> {
        let hash = sha256(token.as_bytes());
        let row = sqlx::query(
            "SELECT id, subject, organization_id, organization_slug, permissions, aal, amr,
                    EXTRACT(EPOCH FROM auth_time)::bigint AS auth_time,
                    nonce, sid, display_name, email, csrf_hash,
                    access_token_enc, refresh_token_enc, id_token_enc,
                    revoked_at IS NOT NULL AS revoked,
                    idle_expires_at <= now() AS idle_expired,
                    expires_at <= now() AS expired,
                    revalidated_at < now() - make_interval(secs => $2) AS needs_revalidate,
                    access_expires_at <= now() + make_interval(secs => $3) AS needs_refresh
               FROM hub_sessions
              WHERE token_hash = $1",
        )
        .bind(hash.as_slice())
        .bind(self.options.revalidate_after.as_secs_f64())
        .bind(self.options.refresh_skew.as_secs_f64())
        .fetch_optional(&self.pool)
        .await?
        .ok_or(IdentityError::Unauthenticated)?;

        let id: Uuid = row.try_get("id")?;
        if row.try_get::<bool, _>("revoked")?
            || row.try_get::<bool, _>("idle_expired")?
            || row.try_get::<bool, _>("expired")?
        {
            return Err(IdentityError::SessionExpired);
        }
        let subject: String = row.try_get("subject")?;
        let organization_id: String = row.try_get("organization_id")?;
        let organization_slug: String = row.try_get("organization_slug")?;
        let mut permissions: Vec<String> = row.try_get("permissions")?;
        let mut aal: i16 = row.try_get("aal")?;
        let mut amr: Vec<String> = row.try_get("amr")?;
        let mut auth_time: i64 = row.try_get("auth_time")?;
        let nonce: String = row.try_get("nonce")?;
        let mut sid: Option<String> = row.try_get("sid")?;
        let mut display_name: Option<String> = row.try_get("display_name")?;
        let mut email: Option<String> = row.try_get("email")?;
        let csrf_hash_vec: Vec<u8> = row.try_get("csrf_hash")?;
        let csrf_hash: [u8; 32] = csrf_hash_vec
            .try_into()
            .map_err(|_| IdentityError::Crypto)?;
        let mut access_enc: Vec<u8> = row.try_get("access_token_enc")?;
        let mut refresh_enc: Option<Vec<u8>> = row.try_get("refresh_token_enc")?;
        let mut id_enc: Vec<u8> = row.try_get("id_token_enc")?;
        let needs_revalidate: bool = row.try_get("needs_revalidate")?;
        let needs_refresh: bool = row.try_get("needs_refresh")?;

        let mut token_changed = false;
        let mut access_ttl = 0_i64;
        let mut current_access: Option<String> = None;

        if needs_refresh {
            let Some(encrypted_refresh) = refresh_enc.as_deref() else {
                self.revoke_session(id).await?;
                return Err(IdentityError::SessionExpired);
            };
            let refresh = match self.crypto.decrypt(id.as_bytes(), encrypted_refresh) {
                Ok(bytes) => String::from_utf8(bytes).map_err(|_| IdentityError::Crypto)?,
                Err(_) => {
                    self.revoke_session(id).await?;
                    return Err(IdentityError::SessionExpired);
                }
            };
            let tokens = match self.oidc.refresh(&refresh).await {
                Ok(tokens) => tokens,
                Err(_) => {
                    self.revoke_session(id).await?;
                    return Err(IdentityError::SessionExpired);
                }
            };
            if tokens.expires_in <= 0 {
                self.revoke_session(id).await?;
                return Err(IdentityError::SessionExpired);
            }
            access_enc = self
                .crypto
                .encrypt(id.as_bytes(), tokens.access_token.as_bytes())
                .map_err(|_| IdentityError::Crypto)?;
            if let Some(rotated) = tokens.refresh_token.as_deref() {
                refresh_enc = Some(
                    self.crypto
                        .encrypt(id.as_bytes(), rotated.as_bytes())
                        .map_err(|_| IdentityError::Crypto)?,
                );
            }
            if let Some(new_id_token) = tokens.id_token.as_deref() {
                let claims = match self
                    .oidc
                    .validate_id_token(new_id_token, &nonce, false)
                    .await
                {
                    Ok(claims) => claims,
                    Err(_) => {
                        self.revoke_session(id).await?;
                        return Err(IdentityError::SessionExpired);
                    }
                };
                if claims.sub != subject {
                    self.revoke_session(id).await?;
                    return Err(IdentityError::SessionExpired);
                }
                id_enc = self
                    .crypto
                    .encrypt(id.as_bytes(), new_id_token.as_bytes())
                    .map_err(|_| IdentityError::Crypto)?;
                aal = claims.aal;
                amr = claims.amr;
                auth_time =
                    i64::try_from(claims.auth_time).map_err(|_| IdentityError::InvalidIdentity)?;
                sid = Some(claims.sid);
                display_name = claims.name.or(display_name);
                email = claims.email.or(email);
            }
            current_access = Some(tokens.access_token);
            access_ttl = tokens.expires_in;
            token_changed = true;
        }

        if needs_revalidate || token_changed {
            let access = match current_access {
                Some(access) => access,
                None => {
                    let bytes = self
                        .crypto
                        .decrypt(id.as_bytes(), &access_enc)
                        .map_err(|_| IdentityError::Crypto)?;
                    String::from_utf8(bytes).map_err(|_| IdentityError::Crypto)?
                }
            };
            match self.oidc.userinfo(&access).await {
                Ok(info) => {
                    if info.sub != subject
                        || info.org != organization_slug
                        || info.org_id != organization_id
                    {
                        self.revoke_session(id).await?;
                        return Err(IdentityError::SessionExpired);
                    }
                    permissions = info.permissions;
                    display_name = info.name.or(display_name);
                    email = info.email.or(email);
                    if token_changed {
                        sqlx::query(
                            "UPDATE hub_sessions
                                SET permissions = $2, aal = $3, amr = $4,
                                    auth_time = to_timestamp($5), sid = $6,
                                    display_name = $7, email = $8,
                                    access_token_enc = $9, refresh_token_enc = $10,
                                    id_token_enc = $11,
                                    access_expires_at = now() + make_interval(secs => $12),
                                    revalidated_at = now(),
                                    idle_expires_at = LEAST(expires_at,
                                        now() + make_interval(secs => $13))
                              WHERE id = $1 AND revoked_at IS NULL",
                        )
                        .bind(id)
                        .bind(&permissions)
                        .bind(aal)
                        .bind(&amr)
                        .bind(auth_time)
                        .bind(&sid)
                        .bind(&display_name)
                        .bind(&email)
                        .bind(&access_enc)
                        .bind(&refresh_enc)
                        .bind(&id_enc)
                        .bind(access_ttl as f64)
                        .bind(self.options.idle_timeout.as_secs_f64())
                        .execute(&self.pool)
                        .await?;
                    } else {
                        sqlx::query(
                            "UPDATE hub_sessions
                                SET permissions = $2, display_name = $3, email = $4,
                                    revalidated_at = now(),
                                    idle_expires_at = LEAST(expires_at,
                                        now() + make_interval(secs => $5))
                              WHERE id = $1 AND revoked_at IS NULL",
                        )
                        .bind(id)
                        .bind(&permissions)
                        .bind(&display_name)
                        .bind(&email)
                        .bind(self.options.idle_timeout.as_secs_f64())
                        .execute(&self.pool)
                        .await?;
                    }
                }
                Err(OidcError::Revoked) => {
                    self.revoke_session(id).await?;
                    return Err(IdentityError::SessionExpired);
                }
                Err(_) => return Err(IdentityError::ProviderUnavailable),
            }
        } else {
            sqlx::query(
                "UPDATE hub_sessions
                    SET idle_expires_at = LEAST(expires_at,
                        now() + make_interval(secs => $2))
                  WHERE id = $1 AND revoked_at IS NULL",
            )
            .bind(id)
            .bind(self.options.idle_timeout.as_secs_f64())
            .execute(&self.pool)
            .await?;
        }

        let principal = Principal {
            subject,
            organization_id,
            organization_slug,
            permissions,
            aal,
            amr,
            auth_time,
        };
        Ok(ValidatedSession {
            id,
            principal,
            csrf_hash,
            display_name,
            email,
        })
    }

    /// Revokes the remote refresh token, revokes the local session and builds
    /// the RP-initiated logout redirect.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError::Unauthenticated`] when the session does not
    /// exist, [`IdentityError::SessionExpired`] when it was already revoked, or
    /// a database error.
    pub async fn logout(&self, token: &str) -> Result<LogoutResult, IdentityError> {
        let hash = sha256(token.as_bytes());
        let row = sqlx::query(
            "SELECT id, refresh_token_enc, id_token_enc, revoked_at IS NOT NULL AS revoked
               FROM hub_sessions WHERE token_hash = $1",
        )
        .bind(hash.as_slice())
        .fetch_optional(&self.pool)
        .await?
        .ok_or(IdentityError::Unauthenticated)?;
        let id: Uuid = row.try_get("id")?;
        if row.try_get::<bool, _>("revoked")? {
            return Err(IdentityError::SessionExpired);
        }
        let refresh_enc: Option<Vec<u8>> = row.try_get("refresh_token_enc")?;
        let id_enc: Vec<u8> = row.try_get("id_token_enc")?;
        if let Some(encrypted) = refresh_enc {
            match self.crypto.decrypt(id.as_bytes(), &encrypted) {
                Ok(bytes) => {
                    if let Ok(refresh) = String::from_utf8(bytes)
                        && let Err(error) = self.oidc.revoke(&refresh).await
                    {
                        tracing::warn!(%error, "cannot revoke refresh token at NeoID");
                    }
                }
                Err(_) => tracing::warn!("cannot decrypt refresh token for revocation"),
            }
        }
        let redirect_url = self
            .crypto
            .decrypt(id.as_bytes(), &id_enc)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .and_then(|id_token| {
                self.oidc
                    .logout_url(&id_token, &self.post_logout_uri())
                    .ok()
            });
        sqlx::query(
            "UPDATE hub_sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(LogoutResult { redirect_url })
    }

    async fn revoke_session(&self, id: Uuid) -> Result<(), IdentityError> {
        sqlx::query(
            "UPDATE hub_sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Current provider timestamp; useful to assert session deadline behavior.
    #[must_use]
    pub fn now_unix() -> i64 {
        unix_now()
    }
}

fn map_oidc_error(error: OidcError) -> IdentityError {
    match error {
        OidcError::InvalidToken | OidcError::MissingToken => IdentityError::InvalidIdentity,
        OidcError::TokenRejected(_) | OidcError::Revoked => IdentityError::InvalidIdentity,
        OidcError::Upstream | OidcError::Url => IdentityError::ProviderUnavailable,
    }
}

/// Accepts only internal relative return paths.
#[must_use]
pub fn sanitize_return_to(value: Option<&str>) -> Option<String> {
    let value = value?;
    if value.is_empty()
        || value.len() > 512
        || !value.starts_with('/')
        || value.starts_with("//")
        || value.contains('\\')
        || value.contains('\r')
        || value.contains('\n')
    {
        return None;
    }
    Some(value.to_owned())
}

/// Extracts one cookie value from a `Cookie` header.
#[must_use]
pub fn cookie_value<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    header.split(';').find_map(|part| {
        let (key, value) = part.trim().split_once('=')?;
        (key == name).then_some(value)
    })
}

/// Header carrying the double-submit CSRF token.
pub const CSRF_HEADER: &str = "x-csrf-token";

#[cfg(test)]
mod tests {
    use super::{cookie_value, sanitize_return_to};
    use crate::oidc::IdTokenClaims;

    #[test]
    fn return_to_rejects_open_redirects() {
        assert_eq!(sanitize_return_to(Some("/apps")), Some("/apps".to_owned()));
        assert_eq!(sanitize_return_to(Some("/")), Some("/".to_owned()));
        assert_eq!(sanitize_return_to(Some("https://evil.example")), None);
        assert_eq!(sanitize_return_to(Some("//evil.example")), None);
        assert_eq!(sanitize_return_to(Some("/\\evil")), None);
        assert_eq!(sanitize_return_to(Some("/ok\r\nSet-Cookie: x")), None);
        assert_eq!(sanitize_return_to(None), None);
    }

    #[test]
    fn parses_cookie_header_by_exact_name() {
        let header = "a=1; neohub_session=token; other=x";
        assert_eq!(cookie_value(header, "neohub_session"), Some("token"));
        assert_eq!(cookie_value(header, "session"), None);
    }

    #[test]
    fn unused_claims_keep_serde_compatibility() {
        let claims = IdTokenClaims {
            iss: "https://id".to_owned(),
            sub: "sub".to_owned(),
            aud: "neohub".to_owned(),
            exp: 0,
            iat: 0,
            auth_time: 0,
            nonce: None,
            amr: Vec::new(),
            aal: 1,
            acr: "urn:neoid:aal1".to_owned(),
            sid: "sid".to_owned(),
            name: None,
            email: None,
            org: "homelab".to_owned(),
            org_id: "org".to_owned(),
        };
        assert_eq!(claims.aud, "neohub");
    }
}
