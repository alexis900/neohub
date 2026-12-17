//! Configuration loading, environment overrides and validation.

use std::fmt;
use std::net::SocketAddr;
use std::path::Path;

use serde::Deserialize;
use thiserror::Error;

/// Smallest accepted master key length in production.
const MIN_MASTER_KEY_BYTES: usize = 32;

/// Deployment environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Environment {
    /// Local development.
    Development,
    /// Production rules apply.
    Production,
}

impl Environment {
    /// Whether production rules apply.
    #[must_use]
    pub const fn is_production(self) -> bool {
        matches!(self, Self::Production)
    }
}

/// Secret value that never prints its contents.
#[derive(Clone, Default, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    /// Wraps a plain value.
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Borrows the plain value.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// Whether the secret is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(***)")
    }
}

/// PostgreSQL settings.
#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseConfig {
    /// Connection URL.
    #[serde(default)]
    pub url: Secret,
    /// Maximum pool size.
    #[serde(default = "default_max_connections")]
    pub max_connections: u32,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: Secret::default(),
            max_connections: default_max_connections(),
        }
    }
}

/// HTTP security settings.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SecurityConfig {
    /// Send cookies only over HTTPS.
    #[serde(default)]
    pub cookie_secure: bool,
    /// Proxies whose forwarding headers are trusted.
    #[serde(default)]
    pub trusted_proxies: Vec<String>,
}

/// NeoID relying party settings.
#[derive(Debug, Clone, Deserialize)]
pub struct NeoIdConfig {
    /// NeoID issuer URL, used for the protocol endpoints and exact `iss` checks.
    #[serde(default = "default_neoid_issuer")]
    pub issuer: String,
    /// Confidential OAuth client identifier.
    #[serde(default = "default_neoid_client_id")]
    pub client_id: String,
    /// Confidential OAuth client secret. Only the backend sees it.
    #[serde(default)]
    pub client_secret: Secret,
    /// Organization slug requested during authorization.
    #[serde(default = "default_neoid_organization")]
    pub organization: String,
    /// Optional PEM root CA for an internal NeoID endpoint.
    #[serde(default)]
    pub ca_cert: Secret,
}

impl Default for NeoIdConfig {
    fn default() -> Self {
        Self {
            issuer: default_neoid_issuer(),
            client_id: default_neoid_client_id(),
            client_secret: Secret::default(),
            organization: default_neoid_organization(),
            ca_cert: Secret::default(),
        }
    }
}

/// Metrics settings.
#[derive(Debug, Clone, Deserialize)]
pub struct MetricsConfig {
    /// Whether `/metrics` is served.
    #[serde(default = "default_true")]
    pub enabled: bool,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// Complete application configuration.
#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    /// Deployment environment.
    #[serde(default = "default_environment")]
    pub environment: Environment,
    /// Public issuer URL.
    pub issuer: String,
    /// Listen address.
    #[serde(default = "default_listen")]
    pub listen: SocketAddr,
    /// Database settings.
    #[serde(default)]
    pub database: DatabaseConfig,
    /// Security settings.
    #[serde(default)]
    pub security: SecurityConfig,
    /// NeoID relying party settings.
    #[serde(default)]
    pub neoid: NeoIdConfig,
    /// Metrics settings.
    #[serde(default)]
    pub metrics: MetricsConfig,
    /// Master key for encrypted secrets.
    #[serde(default)]
    pub master_key: Secret,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            environment: default_environment(),
            issuer: "http://localhost:8080".to_owned(),
            listen: default_listen(),
            database: DatabaseConfig::default(),
            security: SecurityConfig::default(),
            neoid: NeoIdConfig::default(),
            metrics: MetricsConfig::default(),
            master_key: Secret::default(),
        }
    }
}

/// Configuration failure.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// The file cannot be read.
    #[error("cannot read configuration at {path}: {source}")]
    Read {
        /// Path that was attempted.
        path: String,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The file is not valid TOML.
    #[error("cannot parse configuration: {0}")]
    Parse(#[from] toml::de::Error),
    /// A value violates a rule.
    #[error("{field}: {reason}")]
    Invalid {
        /// Field or variable.
        field: String,
        /// Human-readable reason.
        reason: String,
    },
    /// An environment value cannot be parsed.
    #[error("invalid value for {variable}")]
    Environment {
        /// Variable name.
        variable: &'static str,
    },
    /// A `*_FILE` secret cannot be read.
    #[error("cannot read {variable} from {path}: {source}")]
    SecretFile {
        /// Variable whose value comes from a file.
        variable: String,
        /// File that was attempted.
        path: String,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
}

impl Config {
    /// Reads a TOML file, applies `NEOHUB_*` overrides and validates.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when the file is missing, invalid or violates a
    /// production rule.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.display().to_string(),
            source,
        })?;
        let mut config: Self = toml::from_str(&content)?;
        let overrides = read_environment()?;
        config.apply_environment(|name| overrides.get(name).cloned())?;
        config.validate()?;
        Ok(config)
    }

    /// Parses TOML without reading the environment.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when the document is invalid.
    pub fn from_toml(content: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(content)?;
        config.validate()?;
        Ok(config)
    }

    /// Applies environment overrides using the given lookup.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when a value cannot be parsed.
    pub fn apply_environment(
        &mut self,
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<(), ConfigError> {
        if let Some(value) = lookup("NEOHUB_ENVIRONMENT") {
            self.environment = match value.as_str() {
                "development" => Environment::Development,
                "production" => Environment::Production,
                _ => {
                    return Err(ConfigError::Environment {
                        variable: "NEOHUB_ENVIRONMENT",
                    });
                }
            };
        }
        if let Some(value) = lookup("NEOHUB_ISSUER") {
            self.issuer = value;
        }
        if let Some(value) = lookup("NEOHUB_LISTEN") {
            self.listen = value.parse().map_err(|_| ConfigError::Environment {
                variable: "NEOHUB_LISTEN",
            })?;
        }
        if let Some(value) = lookup("NEOHUB_DATABASE_URL") {
            self.database.url = Secret::new(value);
        }
        if let Some(value) = lookup("NEOHUB_DATABASE_MAX_CONNECTIONS") {
            self.database.max_connections =
                value.parse().map_err(|_| ConfigError::Environment {
                    variable: "NEOHUB_DATABASE_MAX_CONNECTIONS",
                })?;
        }
        if let Some(value) = lookup("NEOHUB_MASTER_KEY") {
            self.master_key = Secret::new(value);
        }
        if let Some(value) = lookup("NEOHUB_COOKIE_SECURE") {
            self.security.cookie_secure = value.parse().map_err(|_| ConfigError::Environment {
                variable: "NEOHUB_COOKIE_SECURE",
            })?;
        }
        if let Some(value) = lookup("NEOHUB_TRUSTED_PROXIES") {
            self.security.trusted_proxies = value
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect();
        }
        if let Some(value) = lookup("NEOHUB_METRICS_ENABLED") {
            self.metrics.enabled = value.parse().map_err(|_| ConfigError::Environment {
                variable: "NEOHUB_METRICS_ENABLED",
            })?;
        }
        if let Some(value) = lookup("NEOHUB_NEOID_ISSUER") {
            self.neoid.issuer = value;
        }
        if let Some(value) = lookup("NEOHUB_NEOID_CLIENT_ID") {
            self.neoid.client_id = value;
        }
        if let Some(value) = lookup("NEOHUB_NEOID_CLIENT_SECRET") {
            self.neoid.client_secret = Secret::new(value);
        }
        if let Some(value) = lookup("NEOHUB_NEOID_ORGANIZATION") {
            self.neoid.organization = value;
        }
        if let Some(value) = lookup("NEOHUB_NEOID_CA_CERT") {
            self.neoid.ca_cert = Secret::new(value);
        }
        Ok(())
    }

    /// Validates rules that depend on the environment.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::Invalid`] when a rule is violated.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.issuer.trim().is_empty() {
            return Err(invalid("issuer", "must not be empty"));
        }
        if self.database.url.is_empty() {
            return Err(invalid("database.url", "must not be empty"));
        }
        if self.database.max_connections == 0 {
            return Err(invalid("database.max_connections", "must be positive"));
        }
        if self.neoid.issuer.trim().is_empty() {
            return Err(invalid("neoid.issuer", "must not be empty"));
        }
        if self.neoid.client_id.trim().is_empty() {
            return Err(invalid("neoid.client_id", "must not be empty"));
        }
        if self.neoid.organization.trim().is_empty() {
            return Err(invalid("neoid.organization", "must not be empty"));
        }
        if self.environment.is_production() {
            if !self.issuer.starts_with("https://") {
                return Err(invalid("issuer", "must use https in production"));
            }
            if !self.neoid.issuer.starts_with("https://") {
                return Err(invalid("neoid.issuer", "must use https in production"));
            }
            if self.neoid.client_secret.is_empty() {
                return Err(invalid(
                    "neoid.client_secret",
                    "must not be empty in production",
                ));
            }
            if !self.security.cookie_secure {
                return Err(invalid(
                    "security.cookie_secure",
                    "must be true in production",
                ));
            }
            if self.master_key.expose().len() < MIN_MASTER_KEY_BYTES {
                return Err(invalid(
                    "master_key",
                    "must be at least 32 bytes in production",
                ));
            }
        }
        Ok(())
    }
}

fn invalid(field: &str, reason: &str) -> ConfigError {
    ConfigError::Invalid {
        field: field.to_owned(),
        reason: reason.to_owned(),
    }
}

const fn default_environment() -> Environment {
    Environment::Development
}

const fn default_max_connections() -> u32 {
    10
}

const fn default_true() -> bool {
    true
}

fn default_neoid_issuer() -> String {
    "http://localhost:4173".to_owned()
}

fn default_neoid_client_id() -> String {
    "neohub".to_owned()
}

fn default_neoid_organization() -> String {
    "homelab".to_owned()
}

fn default_listen() -> SocketAddr {
    SocketAddr::from(([0, 0, 0, 0], 8080))
}

/// Reads the environment and resolves every `*_FILE` companion.
fn read_environment() -> Result<std::collections::HashMap<String, String>, ConfigError> {
    let mut values: std::collections::HashMap<String, String> = std::env::vars().collect();
    let files: Vec<(String, String)> = values
        .iter()
        .filter(|(key, path)| key.starts_with("NEOHUB_") && !path.is_empty())
        .filter_map(|(key, path)| {
            key.strip_suffix("_FILE")
                .map(|base| (base.to_owned(), path.clone()))
        })
        .collect();
    for (base, path) in files {
        let content = std::fs::read_to_string(&path).map_err(|source| ConfigError::SecretFile {
            variable: format!("{base}_FILE"),
            path: path.clone(),
            source,
        })?;
        values.insert(base, content.trim().to_owned());
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::{Config, Environment, Secret};

    #[test]
    fn parses_minimal_configuration() {
        let config = Config::from_toml(
            r#"
issuer = "http://localhost:8080"
[database]
url = "postgres://neohub:neohub@localhost:5432/neohub"
"#,
        )
        .expect("config");
        assert_eq!(config.environment, Environment::Development);
        assert_eq!(config.listen.port(), 8080);
        assert_eq!(config.database.max_connections, 10);
    }

    #[test]
    fn environment_overrides_the_file() {
        let mut config = Config::default();
        config
            .apply_environment(|name| match name {
                "NEOHUB_ISSUER" => Some("https://hub.example.com".to_owned()),
                "NEOHUB_LISTEN" => Some("127.0.0.1:9090".to_owned()),
                "NEOHUB_DATABASE_URL" => Some("postgres://db".to_owned()),
                "NEOHUB_NEOID_CA_CERT" => Some("-----BEGIN CERTIFICATE-----".to_owned()),
                _ => None,
            })
            .expect("overrides");
        assert_eq!(config.issuer, "https://hub.example.com");
        assert_eq!(config.listen.port(), 9090);
        assert_eq!(config.neoid.ca_cert.expose(), "-----BEGIN CERTIFICATE-----");
    }

    #[test]
    fn production_requires_https_secure_cookies_and_a_master_key() {
        let mut config = Config {
            environment: Environment::Production,
            issuer: "http://hub.example.com".to_owned(),
            database: super::DatabaseConfig {
                url: Secret::new("postgres://db"),
                ..Default::default()
            },
            ..Config::default()
        };
        assert!(config.validate().is_err());

        config.issuer = "https://hub.example.com".to_owned();
        config.security.cookie_secure = true;
        config.master_key = Secret::new("x".repeat(32));
        assert!(config.validate().is_err());
        config.neoid.issuer = "https://id.example.com".to_owned();
        config.neoid.client_secret = Secret::new("client-secret");
        assert!(config.validate().is_ok());
    }

    #[test]
    fn environment_overrides_neoid() {
        let mut config = Config::default();
        config
            .apply_environment(|name| match name {
                "NEOHUB_NEOID_ISSUER" => Some("https://id.example.com".to_owned()),
                "NEOHUB_NEOID_CLIENT_ID" => Some("hub".to_owned()),
                "NEOHUB_NEOID_CLIENT_SECRET" => Some("secret".to_owned()),
                "NEOHUB_NEOID_ORGANIZATION" => Some("lab".to_owned()),
                _ => None,
            })
            .expect("overrides");
        assert_eq!(config.neoid.issuer, "https://id.example.com");
        assert_eq!(config.neoid.client_id, "hub");
        assert_eq!(config.neoid.client_secret.expose(), "secret");
        assert_eq!(config.neoid.organization, "lab");
    }

    #[test]
    fn secrets_are_redacted() {
        let secret = Secret::new("super-secret-value");
        assert_eq!(format!("{secret:?}"), "Secret(***)");
    }
}
