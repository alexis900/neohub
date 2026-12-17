//! NeoHub identity configuration and options.

use std::time::Duration;

use neohub_core::{Config, Secret};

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
    /// Optional PEM root CA for an internal NeoID endpoint.
    pub neoid_ca_cert: Secret,
    /// Allow loopback HTTP to NeoID in development (never remote HTTP).
    pub allow_loopback_http: bool,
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
            neoid_ca_cert: config.neoid.ca_cert.clone(),
            allow_loopback_http: !config.environment.is_production(),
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
    /// Interval between expired session and login request cleanups.
    pub cleanup_interval: Duration,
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
            cleanup_interval: Duration::from_secs(15 * 60),
        }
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

#[cfg(test)]
mod tests {
    use super::sanitize_return_to;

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
}
