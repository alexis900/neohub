//! Directory models, request payloads and filters.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Stored application lifecycle status. `installed` is derived and never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationStatus {
    /// Draft application.
    Draft,
    /// Available for installation.
    Available,
    /// Retired application.
    Retired,
    /// Hidden application.
    Hidden,
}

impl ApplicationStatus {
    /// Parses a stored status value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "available" => Some(Self::Available),
            "retired" => Some(Self::Retired),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }

    /// Canonical lowercase name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Available => "available",
            Self::Retired => "retired",
            Self::Hidden => "hidden",
        }
    }
}

/// Installation lifecycle status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallationStatus {
    /// Active installation; counts for derived `installed`.
    Active,
    /// Retired installation; does not count for derived `installed`.
    Retired,
}

impl InstallationStatus {
    /// Parses an installation status.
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

/// Registered application with derived installation state.
#[derive(Debug, Clone, Serialize)]
pub struct Application {
    /// Identifier.
    pub id: Uuid,
    /// Immutable unique slug.
    pub slug: String,
    /// Display name.
    pub name: String,
    /// Short summary.
    pub summary: String,
    /// Markdown description.
    pub description_md: String,
    /// Product homepage.
    pub homepage_url: Option<String>,
    /// Documentation URL.
    pub docs_url: Option<String>,
    /// Icon URL.
    pub icon_url: Option<String>,
    /// Effective status (`draft`/`available`/`retired`/`hidden` or derived `installed`).
    pub status: String,
    /// Whether at least one active installation exists.
    pub installed: bool,
    /// Owner organization from the session.
    pub owner_organization_id: String,
    /// Read-only link to the NeoID application slug.
    pub neoid_application_slug: Option<String>,
    /// Read-only link to the distribution package.
    pub distribution_package: Option<String>,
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

/// Application detail with releases and installations.
#[derive(Debug, Clone, Serialize)]
pub struct ApplicationDetail {
    /// Application fields.
    #[serde(flatten)]
    pub application: Application,
    /// Releases ordered newest first.
    pub releases: Vec<Release>,
    /// Installations visible to the session organization.
    pub installations: Vec<Installation>,
}

/// Release of an application.
#[derive(Debug, Clone, Serialize)]
pub struct Release {
    /// Identifier.
    pub id: Uuid,
    /// Application identifier.
    pub application_id: Uuid,
    /// Version string.
    pub version: String,
    /// Release channel.
    pub channel: String,
    /// Release timestamp.
    pub released_at: String,
    /// Release notes URL.
    pub notes_url: Option<String>,
    /// Source reference.
    pub source: Option<String>,
    /// Creation timestamp.
    pub created_at: String,
}

/// Deployment environment.
#[derive(Debug, Clone, Serialize)]
pub struct Environment {
    /// Identifier.
    pub id: Uuid,
    /// Unique key.
    pub key: String,
    /// Display name.
    pub name: String,
    /// Description.
    pub description: String,
    /// Revision used for `ETag`/`If-Match`.
    #[serde(skip)]
    pub revision: i64,
    /// Creation timestamp.
    pub created_at: String,
    /// Last update timestamp.
    pub updated_at: String,
}

/// Application installation in an environment.
#[derive(Debug, Clone, Serialize)]
pub struct Installation {
    /// Identifier.
    pub id: Uuid,
    /// Application identifier.
    pub application_id: Uuid,
    /// Environment identifier.
    pub environment_id: Uuid,
    /// Environment key.
    pub environment_key: String,
    /// Environment display name.
    pub environment_name: String,
    /// Organization scope from the session.
    pub organization_ref: String,
    /// Base URL.
    pub base_url: String,
    /// Status (`active` or `retired`).
    pub status: String,
    /// Installed version.
    pub installed_version: Option<String>,
    /// Installation timestamp.
    pub installed_at: String,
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

/// New application payload.
#[derive(Debug, Clone, Deserialize)]
pub struct NewApplication {
    /// Unique slug.
    pub slug: String,
    /// Display name.
    pub name: String,
    /// Short summary.
    #[serde(default)]
    pub summary: Option<String>,
    /// Markdown description.
    #[serde(default)]
    pub description_md: Option<String>,
    /// Homepage URL.
    #[serde(default)]
    pub homepage_url: Option<String>,
    /// Documentation URL.
    #[serde(default)]
    pub docs_url: Option<String>,
    /// Icon URL.
    #[serde(default)]
    pub icon_url: Option<String>,
    /// Stored lifecycle status; defaults to `draft`.
    #[serde(default)]
    pub status: Option<String>,
    /// NeoID application slug link.
    #[serde(default)]
    pub neoid_application_slug: Option<String>,
    /// Distribution package reference.
    #[serde(default)]
    pub distribution_package: Option<String>,
    /// Labels.
    #[serde(default)]
    pub labels: Vec<String>,
}

/// Partial/full application update payload.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateApplication {
    /// Slug; only accepted if equal to the current slug.
    #[serde(default)]
    pub slug: Option<String>,
    /// Display name.
    #[serde(default)]
    pub name: Option<String>,
    /// Short summary.
    #[serde(default)]
    pub summary: Option<String>,
    /// Markdown description.
    #[serde(default)]
    pub description_md: Option<String>,
    /// Homepage URL.
    #[serde(default)]
    pub homepage_url: Option<String>,
    /// Documentation URL.
    #[serde(default)]
    pub docs_url: Option<String>,
    /// Icon URL.
    #[serde(default)]
    pub icon_url: Option<String>,
    /// Stored lifecycle status.
    #[serde(default)]
    pub status: Option<String>,
    /// NeoID application slug link.
    #[serde(default)]
    pub neoid_application_slug: Option<String>,
    /// Distribution package reference.
    #[serde(default)]
    pub distribution_package: Option<String>,
    /// Labels.
    #[serde(default)]
    pub labels: Option<Vec<String>>,
}

/// New release payload.
#[derive(Debug, Clone, Deserialize)]
pub struct NewRelease {
    /// Version string.
    pub version: String,
    /// Channel; defaults to `stable`.
    #[serde(default)]
    pub channel: Option<String>,
    /// RFC 3339 release timestamp; defaults to now.
    #[serde(default)]
    pub released_at: Option<String>,
    /// Release notes URL.
    #[serde(default)]
    pub notes_url: Option<String>,
    /// Source reference.
    #[serde(default)]
    pub source: Option<String>,
}

/// New environment payload.
#[derive(Debug, Clone, Deserialize)]
pub struct NewEnvironment {
    /// Unique key.
    pub key: String,
    /// Display name.
    pub name: String,
    /// Description.
    #[serde(default)]
    pub description: Option<String>,
}

/// Environment update payload.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateEnvironment {
    /// Key.
    #[serde(default)]
    pub key: Option<String>,
    /// Display name.
    #[serde(default)]
    pub name: Option<String>,
    /// Description.
    #[serde(default)]
    pub description: Option<String>,
}

/// New installation payload.
#[derive(Debug, Clone, Deserialize)]
pub struct NewInstallation {
    /// Application identifier.
    pub application_id: Uuid,
    /// Environment identifier.
    #[serde(default)]
    pub environment_id: Option<Uuid>,
    /// Environment key (alternative to `environment_id`).
    #[serde(default)]
    pub environment: Option<String>,
    /// Base URL.
    pub base_url: String,
    /// Status; defaults to `active`.
    #[serde(default)]
    pub status: Option<String>,
    /// Installed version.
    #[serde(default)]
    pub installed_version: Option<String>,
}

/// Installation update payload.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct UpdateInstallation {
    /// Environment identifier.
    #[serde(default)]
    pub environment_id: Option<Uuid>,
    /// Environment key (alternative to `environment_id`).
    #[serde(default)]
    pub environment: Option<String>,
    /// Base URL.
    #[serde(default)]
    pub base_url: Option<String>,
    /// Status.
    #[serde(default)]
    pub status: Option<String>,
    /// Installed version.
    #[serde(default)]
    pub installed_version: Option<String>,
}

/// Filters for application listing.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ApplicationFilter {
    /// Text search in slug, name and summary.
    #[serde(default)]
    pub q: Option<String>,
    /// Effective status filter.
    #[serde(default)]
    pub status: Option<String>,
    /// Label filter.
    #[serde(default)]
    pub label: Option<String>,
    /// Page size (1..=100).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Cursor from the previous page.
    #[serde(default)]
    pub cursor: Option<String>,
}

/// Filters for installation listing.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct InstallationFilter {
    /// Application identifier filter.
    #[serde(default)]
    pub application_id: Option<Uuid>,
    /// Environment key or UUID filter.
    #[serde(default)]
    pub environment: Option<String>,
    /// Environment UUID filter.
    #[serde(default)]
    pub environment_id: Option<Uuid>,
    /// Status filter.
    #[serde(default)]
    pub status: Option<String>,
    /// Page size (1..=100).
    #[serde(default)]
    pub limit: Option<i64>,
    /// Cursor from the previous page.
    #[serde(default)]
    pub cursor: Option<String>,
}
