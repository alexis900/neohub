//! Services persistence facade and shared row mappings.

use sqlx::PgPool;
use sqlx::types::Json;
use uuid::Uuid;

use crate::error::ServicesError;
use crate::model::{Service, ServiceInstance};

pub(crate) const SERVICE_COLUMNS: &str = r#"
    s.id, s.application_id, a.slug AS application_slug,
    s.key, s.kind, s.name, s.description, s.capabilities, s.revision,
    to_char(s.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
    to_char(s.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS updated_at
"#;

pub(crate) const INSTANCE_COLUMNS: &str = r#"
    si.id, si.service_id, s.application_id, si.installation_id,
    i.environment_id, e.key AS environment_key, e.name AS environment_name,
    si.base_url, si.status, si.version_detected,
    to_char(si.last_seen_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS last_seen_at,
    si.labels, si.revision,
    to_char(si.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS created_at,
    to_char(si.updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS updated_at
"#;

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct ServiceRow {
    pub(crate) id: Uuid,
    pub(crate) application_id: Uuid,
    pub(crate) application_slug: String,
    pub(crate) key: String,
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) capabilities: Json<Vec<String>>,
    pub(crate) revision: i64,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

impl From<ServiceRow> for Service {
    fn from(row: ServiceRow) -> Self {
        Self {
            id: row.id,
            application_id: row.application_id,
            application_slug: row.application_slug,
            key: row.key,
            kind: row.kind,
            name: row.name,
            description: row.description,
            capabilities: row.capabilities.0,
            revision: row.revision,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, sqlx::FromRow)]
pub(crate) struct ServiceInstanceRow {
    pub(crate) id: Uuid,
    pub(crate) service_id: Uuid,
    pub(crate) application_id: Uuid,
    pub(crate) installation_id: Uuid,
    pub(crate) environment_id: Uuid,
    pub(crate) environment_key: String,
    pub(crate) environment_name: String,
    pub(crate) base_url: String,
    pub(crate) status: String,
    pub(crate) version_detected: Option<String>,
    pub(crate) last_seen_at: Option<String>,
    pub(crate) labels: Vec<String>,
    pub(crate) revision: i64,
    pub(crate) created_at: String,
    pub(crate) updated_at: String,
}

impl From<ServiceInstanceRow> for ServiceInstance {
    fn from(row: ServiceInstanceRow) -> Self {
        Self {
            id: row.id,
            service_id: row.service_id,
            application_id: row.application_id,
            installation_id: row.installation_id,
            environment_id: row.environment_id,
            environment_key: row.environment_key,
            environment_name: row.environment_name,
            base_url: row.base_url,
            status: row.status,
            version_detected: row.version_detected,
            last_seen_at: row.last_seen_at,
            labels: row.labels,
            revision: row.revision,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

/// Services and instances catalogue over PostgreSQL.
#[derive(Clone)]
pub struct ServicesService {
    pub(crate) pool: PgPool,
}

impl ServicesService {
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

    /// Ensures the application belongs to the caller organization.
    pub(crate) async fn ensure_application(
        &self,
        organization_id: &str,
        application_id: Uuid,
    ) -> Result<(), ServicesError> {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM applications WHERE id = $1 AND owner_organization_id = $2",
        )
        .bind(application_id)
        .bind(organization_id)
        .fetch_optional(&self.pool)
        .await?;
        found.map(|_| ()).ok_or(ServicesError::NotFound)
    }

    /// Loads the service and its application metadata within the session org.
    pub(crate) async fn load_service(
        &self,
        organization_id: &str,
        id: Uuid,
    ) -> Result<ServiceRow, ServicesError> {
        let sql = format!(
            "SELECT {SERVICE_COLUMNS}
               FROM services s
               JOIN applications a ON a.id = s.application_id
              WHERE s.id = $1 AND a.owner_organization_id = $2"
        );
        sqlx::query_as::<_, ServiceRow>(&sql)
            .bind(id)
            .bind(organization_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(ServicesError::NotFound)
    }

    /// Verifies that an installation belongs to the session organization and
    /// to the given service application.
    pub(crate) async fn ensure_installation(
        &self,
        organization_id: &str,
        application_id: Uuid,
        installation_id: Uuid,
    ) -> Result<(), ServicesError> {
        let found: Option<(Uuid, String)> = sqlx::query_as(
            "SELECT application_id, organization_ref
               FROM installations
              WHERE id = $1 AND organization_ref = $2",
        )
        .bind(installation_id)
        .bind(organization_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some((owner_application, _)) = found else {
            return Err(ServicesError::NotFound);
        };
        if owner_application != application_id {
            return Err(ServicesError::field(
                "installation_id",
                "does not belong to the service application",
            ));
        }
        Ok(())
    }
}

pub(crate) fn map_db_error(error: sqlx::Error, conflict: &'static str) -> ServicesError {
    if let Some(database) = error.as_database_error()
        && matches!(database.code().as_deref(), Some("23505" | "23503"))
    {
        return ServicesError::Conflict(conflict);
    }
    ServicesError::Database(error)
}
