//! Directory persistence facade and shared row mappings.

use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::error::DirectoryError;
use crate::model::{Application, Environment, Installation, Release};

pub(crate) const APPLICATION_COLUMNS: &str = r#"
    a.id, a.slug, a.name, a.summary, a.description_md,
    a.homepage_url, a.docs_url, a.icon_url,
    CASE
        WHEN a.status IN ('retired', 'hidden') THEN a.status
        WHEN EXISTS (
            SELECT 1 FROM installations i
             WHERE i.application_id = a.id AND i.status = 'active'
               AND i.organization_ref = a.owner_organization_id
        ) THEN 'installed'
        ELSE a.status
    END AS status,
    EXISTS (
        SELECT 1 FROM installations i
         WHERE i.application_id = a.id AND i.status = 'active'
           AND i.organization_ref = a.owner_organization_id
    ) AS installed,
    a.owner_organization_id, a.neoid_application_slug, a.distribution_package,
    a.labels, a.revision,
    to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
    to_char(a.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS updated_at
"#;

pub(crate) const RELEASE_COLUMNS: &str = r#"
    r.id, r.application_id, r.version, r.channel,
    to_char(r.released_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS released_at,
    r.notes_url, r.source,
    to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at
"#;

pub(crate) const ENVIRONMENT_COLUMNS: &str = r#"
    e.id, e.key, e.name, e.description, e.revision,
    to_char(e.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
    to_char(e.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS updated_at
"#;

pub(crate) const INSTALLATION_COLUMNS: &str = r#"
    i.id, i.application_id, i.environment_id,
    e.key AS environment_key, e.name AS environment_name,
    i.organization_ref, i.base_url, i.status, i.installed_version,
    to_char(i.installed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS installed_at,
    i.revision,
    to_char(i.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
    to_char(i.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS updated_at
"#;

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct ApplicationRow {
    pub(crate) id: Uuid,
    pub(crate) slug: String,
    pub(crate) name: String,
    pub(crate) summary: String,
    pub(crate) description_md: String,
    pub(crate) homepage_url: Option<String>,
    pub(crate) docs_url: Option<String>,
    pub(crate) icon_url: Option<String>,
    pub(crate) status: String,
    pub(crate) installed: bool,
    pub(crate) owner_organization_id: String,
    pub(crate) neoid_application_slug: Option<String>,
    pub(crate) distribution_package: Option<String>,
    pub(crate) labels: Vec<String>,
    pub(crate) revision: i64,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

impl From<ApplicationRow> for Application {
    fn from(row: ApplicationRow) -> Self {
        Self {
            id: row.id,
            slug: row.slug,
            name: row.name,
            summary: row.summary,
            description_md: row.description_md,
            homepage_url: row.homepage_url,
            docs_url: row.docs_url,
            icon_url: row.icon_url,
            status: row.status,
            installed: row.installed,
            owner_organization_id: row.owner_organization_id,
            neoid_application_slug: row.neoid_application_slug,
            distribution_package: row.distribution_package,
            labels: row.labels,
            revision: row.revision,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct ReleaseRow {
    pub(crate) id: Uuid,
    pub(crate) application_id: Uuid,
    pub(crate) version: String,
    pub(crate) channel: String,
    pub(crate) released_at: String,
    pub(crate) notes_url: Option<String>,
    pub(crate) source: Option<String>,
    pub(crate) created_at: String,
}

impl From<ReleaseRow> for Release {
    fn from(row: ReleaseRow) -> Self {
        Self {
            id: row.id,
            application_id: row.application_id,
            version: row.version,
            channel: row.channel,
            released_at: row.released_at,
            notes_url: row.notes_url,
            source: row.source,
            created_at: row.created_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct EnvironmentRow {
    pub(crate) id: Uuid,
    pub(crate) key: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) revision: i64,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

impl From<EnvironmentRow> for Environment {
    fn from(row: EnvironmentRow) -> Self {
        Self {
            id: row.id,
            key: row.key,
            name: row.name,
            description: row.description,
            revision: row.revision,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct InstallationRow {
    pub(crate) id: Uuid,
    pub(crate) application_id: Uuid,
    pub(crate) environment_id: Uuid,
    pub(crate) environment_key: String,
    pub(crate) environment_name: String,
    pub(crate) organization_ref: String,
    pub(crate) base_url: String,
    pub(crate) status: String,
    pub(crate) installed_version: Option<String>,
    pub(crate) installed_at: String,
    pub(crate) revision: i64,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

impl From<InstallationRow> for Installation {
    fn from(row: InstallationRow) -> Self {
        Self {
            id: row.id,
            application_id: row.application_id,
            environment_id: row.environment_id,
            environment_key: row.environment_key,
            environment_name: row.environment_name,
            organization_ref: row.organization_ref,
            base_url: row.base_url,
            status: row.status,
            installed_version: row.installed_version,
            installed_at: row.installed_at,
            revision: row.revision,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

/// Directory service over PostgreSQL.
#[derive(Clone)]
pub struct DirectoryService {
    pub(crate) pool: PgPool,
}

impl DirectoryService {
    /// Builds the service over a pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Borrows the database pool.
    #[must_use]
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub(crate) async fn begin(&self) -> Result<Transaction<'_, Postgres>, DirectoryError> {
        Ok(self.pool.begin().await?)
    }
}

pub(crate) fn map_db_error(error: sqlx::Error, conflict: &'static str) -> DirectoryError {
    if let Some(database) = error.as_database_error()
        && matches!(database.code().as_deref(), Some("23505" | "23503"))
    {
        return DirectoryError::Conflict(conflict);
    }
    DirectoryError::Database(error)
}
