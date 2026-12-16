//! Confidential OpenID Connect relying party against NeoID.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use neohub_core::Secret;
use serde::Deserialize;
use url::Url;

use crate::permissions::ALL_PERMISSIONS;

const SCOPES: &str = "openid profile email offline_access \
neohub.app.read neohub.app.manage neohub.service.read neohub.service.manage \
neohub.health.read neohub.health.manage neohub.integration.read neohub.integration.manage \
neohub.activity.read neohub.settings.manage neohub.admin";
const CLOCK_SKEW_SECONDS: u64 = 60;
const JWKS_TTL: Duration = Duration::from_secs(300);

/// OIDC protocol failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum OidcError {
    /// A required token was missing from the response.
    #[error("missing token in OIDC response")]
    MissingToken,
    /// The token endpoint rejected the grant.
    #[error("token endpoint rejected the request ({0})")]
    TokenRejected(u16),
    /// The provider could not be reached or returned an unexpected response.
    #[error("OIDC provider unavailable")]
    Upstream,
    /// The ID token failed validation.
    #[error("invalid ID token")]
    InvalidToken,
    /// The access token was revoked or is no longer valid.
    #[error("access token revoked")]
    Revoked,
    /// A URL could not be built.
    #[error("invalid OIDC URL")]
    Url,
}

/// Token endpoint response.
#[derive(Debug, Clone, Deserialize)]
pub struct TokenResponse {
    /// Bearer access token.
    pub access_token: String,
    /// Token type, normally `Bearer`.
    pub token_type: String,
    /// Access token lifetime in seconds.
    pub expires_in: i64,
    /// ID token, present when `openid` was requested.
    pub id_token: Option<String>,
    /// Rotated refresh token, present when `offline_access` was granted.
    pub refresh_token: Option<String>,
    /// Granted scopes.
    pub scope: String,
}

/// UserInfo response.
#[derive(Debug, Clone, Deserialize)]
pub struct UserInfo {
    /// Subject identifier.
    pub sub: String,
    /// Display name.
    pub name: Option<String>,
    /// Email address.
    pub email: Option<String>,
    /// Organization slug.
    pub org: String,
    /// Organization identifier.
    pub org_id: String,
    /// Effective application permissions.
    #[serde(default)]
    pub permissions: Vec<String>,
}

/// Validated ID token claims.
#[derive(Debug, Clone, Deserialize)]
pub struct IdTokenClaims {
    /// Issuer.
    pub iss: String,
    /// Subject identifier.
    pub sub: String,
    /// Audience, exactly the client id.
    pub aud: String,
    /// Expiration timestamp.
    pub exp: usize,
    /// Issued-at timestamp.
    pub iat: usize,
    /// Authentication timestamp.
    pub auth_time: usize,
    /// Nonce from the authorization request.
    pub nonce: Option<String>,
    /// Authentication methods.
    #[serde(default)]
    pub amr: Vec<String>,
    /// Authentication assurance level.
    pub aal: i16,
    /// Authentication context class.
    pub acr: String,
    /// Provider session id.
    pub sid: String,
    /// Display name.
    pub name: Option<String>,
    /// Email address.
    pub email: Option<String>,
    /// Organization slug.
    pub org: String,
    /// Organization identifier.
    pub org_id: String,
}

#[derive(Debug, Deserialize)]
struct JwksDocument {
    keys: Vec<Jwk>,
}

#[derive(Debug, Deserialize)]
struct Jwk {
    kid: Option<String>,
    kty: Option<String>,
    #[serde(rename = "use")]
    key_use: Option<String>,
    alg: Option<String>,
    n: Option<String>,
    e: Option<String>,
}

struct JwksCache {
    fetched_at: Instant,
    keys: HashMap<String, DecodingKey>,
}

/// OIDC client with a cached JWKS.
#[derive(Clone)]
pub struct OidcClient {
    issuer: String,
    client_id: String,
    client_secret: Secret,
    http: reqwest::Client,
    jwks: Arc<Mutex<Option<JwksCache>>>,
    jwks_ttl: Duration,
}

impl std::fmt::Debug for OidcClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OidcClient")
            .field("issuer", &self.issuer)
            .field("client_id", &self.client_id)
            .finish_non_exhaustive()
    }
}

impl OidcClient {
    /// Builds a client that never follows HTTP redirects.
    ///
    /// # Errors
    ///
    /// Returns [`OidcError::Url`] for an invalid issuer or [`OidcError::Upstream`]
    /// if the HTTP client cannot be constructed.
    pub fn new(
        issuer: &str,
        client_id: &str,
        client_secret: Secret,
        timeout: Duration,
    ) -> Result<Self, OidcError> {
        let issuer = issuer.trim_end_matches('/').to_owned();
        Url::parse(&issuer).map_err(|_| OidcError::Url)?;
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(timeout)
            .connect_timeout(timeout)
            .build()
            .map_err(|_| OidcError::Upstream)?;
        Ok(Self {
            issuer,
            client_id: client_id.to_owned(),
            client_secret,
            http,
            jwks: Arc::new(Mutex::new(None)),
            jwks_ttl: JWKS_TTL,
        })
    }

    /// Builds the authorization redirect URL with PKCE S256.
    ///
    /// # Errors
    ///
    /// Returns [`OidcError::Url`] when the endpoint or query cannot be built.
    pub fn authorize_url(
        &self,
        redirect_uri: &str,
        state: &str,
        nonce: &str,
        code_challenge: &str,
        organization: &str,
    ) -> Result<String, OidcError> {
        let mut url =
            Url::parse(&format!("{}/oauth2/authorize", self.issuer)).map_err(|_| OidcError::Url)?;
        url.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("scope", SCOPES)
            .append_pair("state", state)
            .append_pair("nonce", nonce)
            .append_pair("code_challenge", code_challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("neoid_organization", organization);
        Ok(url.into())
    }

    /// Builds the RP-initiated logout URL.
    ///
    /// # Errors
    ///
    /// Returns [`OidcError::Url`] when the endpoint or query cannot be built.
    pub fn logout_url(
        &self,
        id_token_hint: &str,
        post_logout_redirect_uri: &str,
    ) -> Result<String, OidcError> {
        let mut url =
            Url::parse(&format!("{}/oauth2/logout", self.issuer)).map_err(|_| OidcError::Url)?;
        url.query_pairs_mut()
            .append_pair("id_token_hint", id_token_hint)
            .append_pair("post_logout_redirect_uri", post_logout_redirect_uri);
        Ok(url.into())
    }

    /// Exchanges an authorization code using `client_secret_basic` and PKCE.
    ///
    /// # Errors
    ///
    /// Returns [`OidcError::TokenRejected`] or [`OidcError::Upstream`] when the
    /// provider rejects the request or cannot be reached.
    pub async fn exchange_code(
        &self,
        code: &str,
        redirect_uri: &str,
        code_verifier: &str,
    ) -> Result<TokenResponse, OidcError> {
        let response = self
            .http
            .post(format!("{}/oauth2/token", self.issuer))
            .basic_auth(&self.client_id, Some(self.client_secret.expose()))
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", redirect_uri),
                ("code_verifier", code_verifier),
            ])
            .send()
            .await
            .map_err(|_| OidcError::Upstream)?;
        parse_token_response(response).await
    }

    /// Rotates the refresh token and obtains a new token set.
    ///
    /// # Errors
    ///
    /// Returns [`OidcError::TokenRejected`] when the refresh token is invalid or
    /// reused, or [`OidcError::Upstream`] for transport failures.
    pub async fn refresh(&self, refresh_token: &str) -> Result<TokenResponse, OidcError> {
        let response = self
            .http
            .post(format!("{}/oauth2/token", self.issuer))
            .basic_auth(&self.client_id, Some(self.client_secret.expose()))
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh_token),
            ])
            .send()
            .await
            .map_err(|_| OidcError::Upstream)?;
        parse_token_response(response).await
    }

    /// Fetches current identity, organization and permissions from UserInfo.
    ///
    /// # Errors
    ///
    /// Returns [`OidcError::Revoked`] for a rejected access token,
    /// [`OidcError::Upstream`] for transport errors and [`OidcError::InvalidToken`]
    /// for an invalid response body.
    pub async fn userinfo(&self, access_token: &str) -> Result<UserInfo, OidcError> {
        let response = self
            .http
            .get(format!("{}/oauth2/userinfo", self.issuer))
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|_| OidcError::Upstream)?;
        if response.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(OidcError::Revoked);
        }
        if !response.status().is_success() {
            return Err(OidcError::Upstream);
        }
        response.json().await.map_err(|_| OidcError::InvalidToken)
    }

    /// Revokes a refresh token at the provider.
    ///
    /// # Errors
    ///
    /// Returns [`OidcError::Upstream`] when the revocation request fails.
    pub async fn revoke(&self, token: &str) -> Result<(), OidcError> {
        let response = self
            .http
            .post(format!("{}/oauth2/revoke", self.issuer))
            .basic_auth(&self.client_id, Some(self.client_secret.expose()))
            .form(&[("token", token), ("token_type_hint", "refresh_token")])
            .send()
            .await
            .map_err(|_| OidcError::Upstream)?;
        if !response.status().is_success() {
            return Err(OidcError::Upstream);
        }
        Ok(())
    }

    /// Validates an RS256 ID token against cached JWKS.
    ///
    /// # Errors
    ///
    /// Returns [`OidcError::InvalidToken`] for signature, algorithm, claim,
    /// nonce, issuer, audience or time failures.
    pub async fn validate_id_token(
        &self,
        token: &str,
        expected_nonce: &str,
        require_nonce: bool,
    ) -> Result<IdTokenClaims, OidcError> {
        let header = decode_header(token).map_err(|_| OidcError::InvalidToken)?;
        if header.alg != Algorithm::RS256 {
            return Err(OidcError::InvalidToken);
        }
        let kid = header.kid.ok_or(OidcError::InvalidToken)?;
        let key = self.key(&kid).await?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.leeway = CLOCK_SKEW_SECONDS;
        validation.validate_nbf = false;
        validation.set_issuer(&[&self.issuer]);
        validation.set_audience(&[&self.client_id]);
        let mut required = HashSet::new();
        for claim in ["exp", "iat", "iss", "aud", "sub"] {
            required.insert(claim.to_owned());
        }
        validation.required_spec_claims = required;

        let claims = decode::<IdTokenClaims>(token, &key, &validation)
            .map_err(|_| OidcError::InvalidToken)?
            .claims;
        if claims.iss != self.issuer || claims.aud != self.client_id {
            return Err(OidcError::InvalidToken);
        }
        let now = unix_now();
        let skew = i64::try_from(CLOCK_SKEW_SECONDS).unwrap_or(60);
        if i64::try_from(claims.iat).map_or(true, |iat| iat > now + skew)
            || i64::try_from(claims.exp).map_or(true, |exp| exp <= now - skew)
        {
            return Err(OidcError::InvalidToken);
        }
        match claims.nonce.as_deref() {
            Some(nonce) if nonce == expected_nonce => {}
            Some(_) => return Err(OidcError::InvalidToken),
            None if require_nonce => return Err(OidcError::InvalidToken),
            None => {}
        }
        Ok(claims)
    }

    async fn key(&self, kid: &str) -> Result<DecodingKey, OidcError> {
        {
            let guard = self
                .jwks
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(cache) = guard.as_ref()
                && cache.fetched_at.elapsed() < self.jwks_ttl
                && let Some(key) = cache.keys.get(kid)
            {
                return Ok(key.clone());
            }
        }
        self.fetch_jwks(kid).await
    }

    async fn fetch_jwks(&self, kid: &str) -> Result<DecodingKey, OidcError> {
        let response = self
            .http
            .get(format!(
                "{}/.well-known/jwks.json",
                self.issuer.trim_end_matches('/')
            ))
            .send()
            .await
            .map_err(|_| OidcError::Upstream)?;
        if !response.status().is_success() {
            return Err(OidcError::Upstream);
        }
        let document: JwksDocument = response.json().await.map_err(|_| OidcError::Upstream)?;
        let mut keys = HashMap::new();
        for key in document.keys {
            let Some(kid) = key.kid else { continue };
            if key.kty.as_deref() != Some("RSA") {
                continue;
            }
            if key.key_use.as_deref().is_some_and(|usage| usage != "sig") {
                continue;
            }
            if key.alg.as_deref().is_some_and(|alg| alg != "RS256") {
                continue;
            }
            let (Some(n), Some(e)) = (key.n, key.e) else {
                continue;
            };
            if let Ok(decoding) = DecodingKey::from_rsa_components(&n, &e) {
                keys.insert(kid, decoding);
            }
        }
        let selected = keys.get(kid).cloned();
        let mut guard = self
            .jwks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *guard = Some(JwksCache {
            fetched_at: Instant::now(),
            keys,
        });
        selected.ok_or(OidcError::InvalidToken)
    }
}

async fn parse_token_response(response: reqwest::Response) -> Result<TokenResponse, OidcError> {
    if !response.status().is_success() {
        let status = response.status().as_u16();
        if response.status().is_client_error() {
            return Err(OidcError::TokenRejected(status));
        }
        return Err(OidcError::Upstream);
    }
    response.json().await.map_err(|_| OidcError::Upstream)
}

/// Computes the S256 PKCE challenge for a verifier.
#[must_use]
pub fn pkce_challenge(verifier: &str) -> String {
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    URL_SAFE_NO_PAD.encode(crate::crypto::sha256(verifier.as_bytes()))
}

/// Current Unix time in seconds.
#[must_use]
pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
        })
}

/// Space-separated scopes requested from NeoID.
#[must_use]
pub fn requested_scopes() -> String {
    let scopes = SCOPES.to_owned();
    debug_assert!(
        ALL_PERMISSIONS
            .iter()
            .all(|permission| SCOPES.contains(permission))
    );
    scopes
}

#[cfg(test)]
mod tests {
    use super::{pkce_challenge, requested_scopes};
    use crate::permissions::ALL_PERMISSIONS;

    #[test]
    fn scopes_include_every_application_permission() {
        let scopes = requested_scopes();
        for permission in ALL_PERMISSIONS {
            assert!(scopes.split(' ').any(|scope| scope == permission));
        }
        for base in ["openid", "profile", "email", "offline_access"] {
            assert!(scopes.split(' ').any(|scope| scope == base));
        }
    }

    #[test]
    fn pkce_challenge_matches_rfc_example() {
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
}
