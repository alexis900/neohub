//! Login orchestration and service construction using NeoSDK.

use std::sync::Arc;

use neosdk::neoid::{ClientAuth, HttpClientConfig, NeoIdClient, NeoIdConfig};
use neosdk::session::{
    SessionCookieConfig, hash_token, new_session_material, verify_csrf as sdk_verify_csrf,
    verify_origin as sdk_verify_origin,
};
use neosdk::{AuthenticationError, SdkError, SecretString, TokenCipher};
use sqlx::{PgPool, Row as _};
use tokio::sync::OnceCell;
use url::Url;
use uuid::Uuid;

use crate::config::{IdentityConfig, IdentityOptions, sanitize_return_to};
use crate::error::{IdentityError, LoginResult, LoginStart};
use crate::permissions::{ALL_PERMISSIONS, principal_from_identity};

/// Identity service: OIDC login via NeoSDK plus NeoHub session storage.
#[derive(Clone)]
pub struct IdentityService {
    pub(crate) pool: PgPool,
    pub(crate) config: IdentityConfig,
    pub(crate) options: IdentityOptions,
    pub(crate) neoid_config: NeoIdConfig,
    pub(crate) neoid: Arc<OnceCell<NeoIdClient>>,
    pub(crate) cipher: TokenCipher,
    pub(crate) origin: String,
    pub(crate) cookies: SessionCookieConfig,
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
        let cookies = SessionCookieConfig::new("neohub", config.cookie_secure)
            .map_err(|_| IdentityError::Config("invalid session cookie config".to_owned()))?;
        let cipher = TokenCipher::new(&SecretString::new(config.master_key.expose()))
            .map_err(|_| IdentityError::Crypto)?;
        let additional_root_ca_pem = (!config.neoid_ca_cert.is_empty()).then(|| {
            let mut pem = config.neoid_ca_cert.expose().trim().as_bytes().to_vec();
            pem.push(b'\n');
            pem
        });
        let http = HttpClientConfig {
            timeout: options.http_timeout,
            connect_timeout: options.http_timeout,
            user_agent_product: format!("neohub/{}", env!("CARGO_PKG_VERSION")),
            allow_loopback_http: config.allow_loopback_http,
            additional_root_ca_pem,
            ..HttpClientConfig::default()
        };
        let mut neoid_config = NeoIdConfig::new(
            config.neoid_issuer.clone(),
            config.client_id.clone(),
            ClientAuth::ConfidentialSecret(SecretString::new(config.client_secret.expose())),
            redirect_uri_for(&config.public_issuer),
        )
        .with_organization(config.organization.clone())
        .with_application_permissions(ALL_PERMISSIONS.iter().copied())
        .with_post_logout_redirect(post_logout_uri_for(&config.public_issuer))
        .with_http(http);
        neoid_config.allow_loopback_redirect = config.allow_loopback_http;
        Ok(Self {
            pool,
            config,
            options,
            neoid_config,
            neoid: Arc::new(OnceCell::new()),
            cipher,
            origin,
            cookies,
        })
    }

    pub(crate) async fn client(&self) -> Result<&NeoIdClient, IdentityError> {
        self.neoid
            .get_or_try_init(|| async {
                NeoIdClient::discover(self.neoid_config.clone())
                    .await
                    .map_err(map_discovery_error)
            })
            .await
    }

    /// Cookie name for the opaque session.
    #[must_use]
    pub fn session_cookie_name(&self) -> &str {
        self.cookies.session_name()
    }

    /// Cookie name for the double-submit CSRF token.
    #[must_use]
    pub fn csrf_cookie_name(&self) -> &str {
        self.cookies.csrf_name()
    }

    /// Whether the session cookie must carry `Secure`.
    #[must_use]
    pub fn cookies_secure(&self) -> bool {
        self.cookies.secure()
    }

    /// Builds the session `Set-Cookie` header value.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError::Config`] if the token is not a safe cookie value.
    pub fn session_cookie_header(&self, token: &str) -> Result<String, IdentityError> {
        self.cookies
            .session_cookie(token)
            .map_err(|_| IdentityError::Config("invalid session cookie value".to_owned()))
    }

    /// Builds the CSRF `Set-Cookie` header value.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError::Config`] if the token is not a safe cookie value.
    pub fn csrf_cookie_header(&self, token: &str) -> Result<String, IdentityError> {
        self.cookies
            .csrf_cookie(token)
            .map_err(|_| IdentityError::Config("invalid csrf cookie value".to_owned()))
    }

    /// Builds the `Set-Cookie` value that clears the session cookie.
    #[must_use]
    pub fn clear_session_cookie_header(&self) -> String {
        self.cookies.clear_session_cookie()
    }

    /// Builds the `Set-Cookie` value that clears the CSRF cookie.
    #[must_use]
    pub fn clear_csrf_cookie_header(&self) -> String {
        self.cookies.clear_csrf_cookie()
    }

    /// Exact redirect URI registered in NeoID.
    #[must_use]
    pub fn redirect_uri(&self) -> String {
        redirect_uri_for(&self.config.public_issuer)
    }

    /// Post-logout URI registered in NeoID.
    #[must_use]
    pub fn post_logout_uri(&self) -> String {
        post_logout_uri_for(&self.config.public_issuer)
    }

    /// Checks an `Origin` header against the public issuer origin.
    #[must_use]
    pub fn verify_origin(&self, origin: &str) -> bool {
        sdk_verify_origin(&self.origin, Some(origin))
    }

    /// Validates a double-submit CSRF token bound to the session.
    #[must_use]
    pub fn verify_csrf(
        &self,
        session: &crate::error::ValidatedSession,
        cookie_token: &str,
        header_token: &str,
    ) -> bool {
        sdk_verify_csrf(&session.csrf_hash, cookie_token, header_token)
    }

    /// Creates a single-use login request and returns the authorization URL.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError`] when the provider URL cannot be built or the
    /// login request cannot be stored.
    pub async fn begin_login(&self, return_to: Option<&str>) -> Result<LoginStart, IdentityError> {
        let client = self.client().await?;
        let auth = client
            .begin_authorization()
            .map_err(|_| IdentityError::Config("cannot build authorization URL".to_owned()))?;
        let id = Uuid::now_v7();
        let state = auth.state.expose_secret().to_owned();
        let nonce = auth.nonce.expose_secret().to_owned();
        let safe_return = sanitize_return_to(return_to);
        let verifier_enc = self
            .cipher
            .seal(id.as_bytes(), &auth.pkce_verifier)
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
        Ok(LoginStart {
            redirect_url: auth.url.to_string(),
        })
    }

    /// Completes the callback: consumes state, exchanges code through NeoSDK,
    /// validates identity/UserInfo and creates the opaque session.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError`] when state, identity, provider or persistence
    /// fails.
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
            .cipher
            .open(request_id.as_bytes(), &verifier_enc)
            .map_err(|_| IdentityError::InvalidState)?;
        let client = self.client().await?;
        let nonce_secret = SecretString::new(nonce.clone());
        let login = client
            .exchange_code(code, &self.redirect_uri(), &verifier, &nonce_secret)
            .await
            .map_err(map_login_error)?;
        let identity = &login.identity;
        if identity.organization.slug != self.config.organization {
            return Err(IdentityError::InvalidIdentity);
        }
        let auth_time = identity
            .assurance
            .auth_time
            .ok_or(IdentityError::InvalidIdentity)?;
        let id_token = login
            .tokens
            .id_token
            .as_ref()
            .ok_or(IdentityError::InvalidIdentity)?;
        let session_id = Uuid::now_v7();
        let material = new_session_material();
        let session_token = material.session_token.expose_secret().to_owned();
        let csrf_token = material.csrf_token.expose_secret().to_owned();
        let token_hash = hash_token(&session_token);
        let csrf_hash = hash_token(&csrf_token);
        let access_enc = self
            .cipher
            .seal(session_id.as_bytes(), &login.tokens.access_token)
            .map_err(|_| IdentityError::Crypto)?;
        let refresh_enc = login
            .tokens
            .refresh_token
            .as_ref()
            .map(|token| self.cipher.seal(session_id.as_bytes(), token))
            .transpose()
            .map_err(|_| IdentityError::Crypto)?;
        let id_enc = self
            .cipher
            .seal(session_id.as_bytes(), id_token)
            .map_err(|_| IdentityError::Crypto)?;
        let principal = principal_from_identity(identity, auth_time);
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
        .bind(&principal.subject)
        .bind(&principal.organization_id)
        .bind(&principal.organization_slug)
        .bind(&principal.permissions)
        .bind(principal.aal)
        .bind(&principal.amr)
        .bind(auth_time)
        .bind(&nonce)
        .bind(&identity.provider_session_id)
        .bind(&identity.profile.name)
        .bind(&identity.profile.email)
        .bind(&access_enc)
        .bind(&refresh_enc)
        .bind(&id_enc)
        .bind(login.tokens.expires_in.as_secs_f64())
        .bind(self.options.idle_timeout.as_secs_f64())
        .bind(self.options.absolute_timeout.as_secs_f64())
        .execute(&self.pool)
        .await?;
        Ok(LoginResult {
            session_token,
            csrf_token,
            return_to: return_to.unwrap_or_else(|| "/".to_owned()),
            principal,
        })
    }
}

fn redirect_uri_for(public_issuer: &str) -> String {
    format!("{}/v1/auth/callback", public_issuer.trim_end_matches('/'))
}

fn post_logout_uri_for(public_issuer: &str) -> String {
    format!("{}/", public_issuer.trim_end_matches('/'))
}

pub(crate) fn map_discovery_error(error: SdkError) -> IdentityError {
    match error {
        SdkError::Configuration(_) | SdkError::Protocol(_) | SdkError::Unsupported { .. } => {
            IdentityError::Config("invalid NeoID configuration".to_owned())
        }
        SdkError::Crypto(_) => IdentityError::Crypto,
        SdkError::Transport(_)
        | SdkError::RateLimited { .. }
        | SdkError::Api(_)
        | SdkError::Authentication(_) => IdentityError::ProviderUnavailable,
        _ => IdentityError::Internal,
    }
}

pub(crate) fn map_login_error(error: SdkError) -> IdentityError {
    match error {
        SdkError::Configuration(_) | SdkError::Unsupported { .. } => {
            IdentityError::Config("identity provider configuration is not usable".to_owned())
        }
        SdkError::Crypto(_) => IdentityError::Crypto,
        SdkError::Transport(_) | SdkError::RateLimited { .. } => IdentityError::ProviderUnavailable,
        SdkError::Api(problem) if problem.status >= 500 => IdentityError::ProviderUnavailable,
        SdkError::Api(_)
        | SdkError::Authentication(
            AuthenticationError::TokenRejected(_)
            | AuthenticationError::Revoked
            | AuthenticationError::InvalidState,
        )
        | SdkError::Protocol(_)
        | SdkError::OrganizationScope => IdentityError::InvalidIdentity,
        _ => IdentityError::InvalidIdentity,
    }
}

pub(crate) fn map_userinfo_error(error: SdkError) -> IdentityError {
    match error {
        SdkError::Authentication(AuthenticationError::Revoked) => IdentityError::SessionExpired,
        SdkError::Crypto(_) => IdentityError::Crypto,
        _ => IdentityError::ProviderUnavailable,
    }
}

pub(crate) fn is_revoked(error: &SdkError) -> bool {
    matches!(
        error,
        SdkError::Authentication(AuthenticationError::Revoked)
    )
}
