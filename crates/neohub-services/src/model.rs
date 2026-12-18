//! Service and instance models, payloads and filters.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Closed set of deployable component kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceKind {
    /// HTTP API service.
    Api,
    /// Web frontend.
    Web,
    /// Background worker.
    Worker,
    /// OpenID Connect provider.
    Oidc,
    /// Reverse proxy.
    Proxy,
}

impl ServiceKind {
    /// Parses a stored kind value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "api" => Some(Self::Api),
            "web" => Some(Self::Web),
            "worker" => Some(Self::Worker),
            "oidc" => Some(Self::Oidc),
            "proxy" => Some(Self::Proxy),
            _ => None,
        }
    }

    /// Canonical lowercase name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Api => "api",
            Self::Web => "web",
            Self::Worker => "worker",
            Self::Oidc => "oidc",
            Self::Proxy => "proxy",
        }
    }
}

/// Declared capability of a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    /// Exposes a health endpoint.
    Health,
    /// Exposes a metadata endpoint.
    Meta,
    /// Exposes an OpenAPI document.
    Openapi,
    /// Exposes a catalogue endpoint.
    Catalog,
}

impl Capability {
    /// Parses a declared capability.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "health" => Some(Self::Health),
            "meta" => Some(Self::Meta),
            "openapi" => Some(Self::Openapi),
            "catalog" => Some(Self::Catalog),
            _ => None,
        }
    }

    /// Canonical lowercase name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Health => "health",
            Self::Meta => "meta",
            Self::Openapi => "openapi",
            Self::Catalog => "catalog",
        }
    }
}

/// Service instance lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceStatus {
    /// Active instance.
    Active,
    /// Retired instance.
    Retired,
}

impl InstanceStatus {
    /// Parses an instance status.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "retired" => Some(Self::Retired),
            _ => None,
        }
    }

    /// Canonical lowercase name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Retired => "retired",
        }
    }
}

/// Deployable service of an application. URLs belong to its instances.
#[derive(Debug, Clone, Serialize)]
pub struct Service {
    /// Identifier.
    pub id: Uuid,
    /// Owning application.
    pub application_id: Uuid,
    /// Owning application slug.
    pub application_slug: String,
    /// Key unique within the application.
    pub key: String,
    /// Closed kind.
    pub kind: String,
    /// Display name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Declared capabilities.
    pub capabilities: Vec<String>,
    /// Revision used for `ETag`/`If-Match`.
    #[serde(skip)]
    pub revision: i64,
    /// Creation timestamp.
    pub created_at: String,
    /// Last update timestamp.
    pub updated_at: String,
}

/// Concrete endpoint of a service in an installation.
#[derive(Debug, Clone, Serialize)]
pub struct ServiceInstance {
    /// Identifier.
    pub id: Uuid,
    /// Service identifier.
    pub service_id: Uuid,
    /// Application identifier derived from the service.
    pub application_id: Uuid,
    /// Installation identifier.
    pub installation_id: Uuid,
    /// Environment identifier derived from the installation.
    pub environment_id: Uuid,
    /// Environment key.
    pub environment_key: String,
    /// Environment display name.
    pub environment_name: String,
    /// Service endpoint URL.
    pub base_url: String,
    /// Status (`active` or `retired`).
    pub status: String,
    /// Detected or declared version.
    pub version_detected: Option<String>,
    /// Last time a probe saw the instance.
    pub last_seen_at: Option<String>,
    /// Labels.
    pub labels: Vec<String>,
    /// Revision used for `ETag`/`If-Match`.
    #[serde(skip)]
    pub revision: i64,
    /// Creation timestamp.
    pub created_at: String,
    /// Last update timestamp.
    pub updated_at: String,
}

/// Cursor page.
#[derive(Debug, Clone, Serialize)]
pub struct Page<T> {
    /// Page items.
    pub items: Vec<T>,
    /// Opaque cursor for the next page.
    pub next_cursor: Option<String>,
}

/// New service payload.
#[derive(Debug, Clone, Deserialize)]
pub struct NewService {
    /// Owning application.
    pub application_id: Uuid,
    /// Key unique within the application.
    pub key: String,
    /// Closed kind.
    pub kind: String,
    /// Display name.
    pub name: String,
    /// Description.
    #[serde(default)]
    pub description: Option<String>,
    /// Declared capabilities.
    #[serde(default)]
    pub capabilities: Vec<String>,
}

/// Partial service update payload.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateService {
    /// Key; must stay unique within the application.
    #[serde(default)]
    pub key: Option<String>,
    /// Closed kind.
    #[serde(default)]
    pub kind: Option<String>,
    /// Display name.
    #[serde(default)]
    pub name: Option<String>,
    /// Description.
    #[serde(default)]
    pub description: Option<String>,
    /// Declared capabilities.
    #[serde(default)]
    pub capabilities: Option<Vec<String>>,
}

/// New service instance payload.
#[derive(Debug, Clone, Deserialize)]
pub struct NewServiceInstance {
    /// Owning service.
    pub service_id: Uuid,
    /// Installation where the service runs.
    pub installation_id: Uuid,
    /// Service endpoint URL.
    pub base_url: String,
    /// Status; defaults to `active`.
    #[serde(default)]
    pub status: Option<String>,
    /// Detected or declared version.
    #[serde(default)]
    pub version_detected: Option<String>,
    /// Labels.
    #[serde(default)]
    pub labels: Vec<String>,
}

/// Partial service instance update payload.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateServiceInstance {
    /// Installation where the service runs.
    #[serde(default)]
    pub installation_id: Option<Uuid>,
    /// Service endpoint URL.
    #[serde(default)]
    pub base_url: Option<String>,
    /// Status.
    #[serde(default)]
    pub status: Option<String>,
    /// Detected or declared version.
    #[serde(default)]
    pub version_detected: Option<String>,
    /// Labels.
    #[serde(default)]
    pub labels: Option<Vec<String>>,
}

/// Filters for service listing.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ServiceFilter {
    /// Application identifier filter.
    #[serde(default)]
    pub application_id: Option<Uuid>,
    /// Kind filter.
    #[serde(default)]
    pub kind: Option<String>,
    /// Environment key where the service has an instance.
    #[serde(default)]
    pub environment: Option<String>,
    /// Text search in key, name and description.
    #[serde(default)]
    pub q: Option<String>,
    /// Page size (1..=100).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Cursor from the previous page.
    #[serde(default)]
    pub cursor: Option<String>,
}

/// Filters for service instance listing.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct InstanceFilter {
    /// Application identifier filter.
    #[serde(default)]
    pub application_id: Option<Uuid>,
    /// Service identifier filter.
    #[serde(default)]
    pub service_id: Option<Uuid>,
    /// Service kind filter.
    #[serde(default)]
    pub kind: Option<String>,
    /// Environment key filter.
    #[serde(default)]
    pub environment: Option<String>,
    /// Environment identifier filter.
    #[serde(default)]
    pub environment_id: Option<Uuid>,
    /// Instance status filter.
    #[serde(default)]
    pub status: Option<String>,
    /// Page size (1..=100).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Cursor from the previous page.
    #[serde(default)]
    pub cursor: Option<String>,
}
