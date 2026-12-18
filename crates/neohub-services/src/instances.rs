//! Service instance CRUD, listing and filters.

use uuid::Uuid;

use crate::error::ServicesError;
use crate::model::{
    InstanceFilter, NewServiceInstance, Page, ServiceInstance, UpdateServiceInstance,
};
use crate::service::{INSTANCE_COLUMNS, ServiceInstanceRow, ServicesService};
use crate::validation::{
    normalize_base_url, normalize_instance_status, normalize_kind, normalize_labels,
    normalize_version, validate_limit_and_cursor,
};

struct ValidatedInstanceFilter {
    limit: i64,
    cursor: Option<Uuid>,
    application_id: Option<Uuid>,
    service_id: Option<Uuid>,
    kind: Option<String>,
    environment: Option<String>,
    environment_id: Option<Uuid>,
    status: Option<String>,
}

fn validate_instance_filter(
    filter: &InstanceFilter,
) -> Result<ValidatedInstanceFilter, ServicesError> {
    let (limit, cursor) = validate_limit_and_cursor(filter.limit, filter.cursor.as_deref())?;
    let kind = filter
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(normalize_kind)
        .transpose()
        .map_err(|error| ServicesError::Validation(vec![error]))?;
    let status = filter
        .status
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| normalize_instance_status(Some(value)))
        .transpose()
        .map_err(|error| ServicesError::Validation(vec![error]))?;
    let environment = filter
        .environment
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    Ok(ValidatedInstanceFilter {
        limit,
        cursor,
        application_id: filter.application_id,
        service_id: filter.service_id,
        kind,
        environment,
        environment_id: filter.environment_id,
        status,
    })
}

impl ServicesService {
    /// Creates an instance for a service in an installation of the same
    /// application and caller organization.
    ///
    /// # Errors
    ///
    /// Returns validation, not found or database errors.
    pub async fn create_instance(
        &self,
        organization_id: &str,
        service_id: Uuid,
        input: &NewServiceInstance,
    ) -> Result<ServiceInstance, ServicesError> {
        let service = self.load_service(organization_id, service_id).await?;
        let base_url = normalize_base_url(&input.base_url)
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        let status = normalize_instance_status(input.status.as_deref())
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        let version = normalize_version(input.version_detected.as_deref())
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        let labels = normalize_labels(&input.labels)
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        self.ensure_installation(
            organization_id,
            service.application_id,
            input.installation_id,
        )
        .await?;
        let sql = format!(
            "WITH inserted AS (
                INSERT INTO service_instances
                    (id, service_id, installation_id, base_url, status, version_detected, labels)
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                RETURNING *
             )
             SELECT {INSTANCE_COLUMNS}
               FROM inserted si
               JOIN services s ON s.id = si.service_id
               JOIN installations i ON i.id = si.installation_id
               JOIN environments e ON e.id = i.environment_id"
        );
        let row = sqlx::query_as::<_, ServiceInstanceRow>(&sql)
            .bind(Uuid::now_v7())
            .bind(service_id)
            .bind(input.installation_id)
            .bind(&base_url)
            .bind(&status)
            .bind(&version)
            .bind(&labels)
            .fetch_one(&self.pool)
            .await?;
        Ok(row.into())
    }

    /// Lists instances in the caller organization with filters and cursor.
    ///
    /// # Errors
    ///
    /// Returns validation or database errors.
    pub async fn list_instances(
        &self,
        organization_id: &str,
        filter: &InstanceFilter,
    ) -> Result<Page<ServiceInstance>, ServicesError> {
        let query = validate_instance_filter(filter)?;
        let limit = query.limit;
        let sql = format!(
            "SELECT {INSTANCE_COLUMNS}
               FROM service_instances si
               JOIN services s ON s.id = si.service_id
               JOIN applications a ON a.id = s.application_id
               JOIN installations i ON i.id = si.installation_id
               JOIN environments e ON e.id = i.environment_id
              WHERE a.owner_organization_id = $1
                AND i.organization_ref = $1
                AND ($2::uuid IS NULL OR si.id < $2)
                AND ($3::uuid IS NULL OR s.application_id = $3)
                AND ($4::uuid IS NULL OR si.service_id = $4)
                AND ($5::text IS NULL OR s.kind = $5)
                AND ($6::text IS NULL OR e.key = $6)
                AND ($7::uuid IS NULL OR i.environment_id = $7)
                AND ($8::text IS NULL OR si.status = $8)
              ORDER BY si.id DESC
              LIMIT $9"
        );
        let mut rows = sqlx::query_as::<_, ServiceInstanceRow>(&sql)
            .bind(organization_id)
            .bind(query.cursor)
            .bind(query.application_id)
            .bind(query.service_id)
            .bind(query.kind)
            .bind(query.environment)
            .bind(query.environment_id)
            .bind(query.status)
            .bind(limit + 1)
            .fetch_all(&self.pool)
            .await?;
        let next_cursor = if rows.len() as i64 > limit {
            rows.pop();
            rows.last().map(|row| row.id.to_string())
        } else {
            None
        };
        Ok(Page {
            items: rows.into_iter().map(ServiceInstance::from).collect(),
            next_cursor,
        })
    }

    /// Loads one instance within the caller organization.
    async fn load_instance(
        &self,
        organization_id: &str,
        id: Uuid,
    ) -> Result<ServiceInstanceRow, ServicesError> {
        let sql = format!(
            "SELECT {INSTANCE_COLUMNS}
               FROM service_instances si
               JOIN services s ON s.id = si.service_id
               JOIN applications a ON a.id = s.application_id
               JOIN installations i ON i.id = si.installation_id
               JOIN environments e ON e.id = i.environment_id
              WHERE si.id = $1
                AND a.owner_organization_id = $2
                AND i.organization_ref = $2"
        );
        sqlx::query_as::<_, ServiceInstanceRow>(&sql)
            .bind(id)
            .bind(organization_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(ServicesError::NotFound)
    }

    /// Returns one service instance.
    ///
    /// # Errors
    ///
    /// Returns [`ServicesError::NotFound`] when absent or from another organization.
    pub async fn get_instance(
        &self,
        organization_id: &str,
        id: Uuid,
    ) -> Result<ServiceInstance, ServicesError> {
        Ok(self.load_instance(organization_id, id).await?.into())
    }

    /// Updates an instance using optimistic revision checking.
    ///
    /// # Errors
    ///
    /// Returns validation, not found, stale revision or database errors.
    pub async fn update_instance(
        &self,
        organization_id: &str,
        id: Uuid,
        expected_revision: i64,
        input: &UpdateServiceInstance,
    ) -> Result<ServiceInstance, ServicesError> {
        let current = self.load_instance(organization_id, id).await?;
        if current.revision != expected_revision {
            return Err(ServicesError::PreconditionFailed);
        }
        if let Some(installation_id) = input.installation_id {
            self.ensure_installation(organization_id, current.application_id, installation_id)
                .await?;
        }
        let base_url = input
            .base_url
            .as_deref()
            .map(normalize_base_url)
            .transpose()
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        let status = input
            .status
            .as_deref()
            .map(|value| normalize_instance_status(Some(value)))
            .transpose()
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        let version = input
            .version_detected
            .as_deref()
            .map(|value| normalize_version(Some(value)))
            .transpose()
            .map_err(|error| ServicesError::Validation(vec![error]))?
            .flatten();
        let labels = input
            .labels
            .as_deref()
            .map(normalize_labels)
            .transpose()
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        let sql = format!(
            "WITH updated AS (
                UPDATE service_instances
                   SET installation_id = COALESCE($4::uuid, installation_id),
                       base_url = COALESCE($5::text, base_url),
                       status = COALESCE($6::text, status),
                       version_detected = COALESCE($7::text, version_detected),
                       labels = COALESCE($8::text[], labels)
                 WHERE id = $1
                   AND revision = $2
                   AND service_id IN (
                       SELECT s.id
                         FROM services s
                         JOIN applications a ON a.id = s.application_id
                        WHERE a.owner_organization_id = $3
                   )
                RETURNING *
             )
             SELECT {INSTANCE_COLUMNS}
               FROM updated si
               JOIN services s ON s.id = si.service_id
               JOIN installations i ON i.id = si.installation_id
               JOIN environments e ON e.id = i.environment_id"
        );
        let row = sqlx::query_as::<_, ServiceInstanceRow>(&sql)
            .bind(id)
            .bind(expected_revision)
            .bind(organization_id)
            .bind(input.installation_id)
            .bind(base_url)
            .bind(status)
            .bind(version)
            .bind(labels)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(ServicesError::PreconditionFailed)?;
        Ok(row.into())
    }

    /// Deletes a service instance using optimistic revision checking.
    ///
    /// # Errors
    ///
    /// Returns not found, stale revision or database errors.
    pub async fn delete_instance(
        &self,
        organization_id: &str,
        id: Uuid,
        expected_revision: i64,
    ) -> Result<(), ServicesError> {
        let current = self.load_instance(organization_id, id).await?;
        if current.revision != expected_revision {
            return Err(ServicesError::PreconditionFailed);
        }
        let result = sqlx::query(
            "DELETE FROM service_instances si
               USING services s, applications a
              WHERE si.id = $1
                AND si.service_id = s.id
                AND s.application_id = a.id
                AND a.owner_organization_id = $2
                AND si.revision = $3",
        )
        .bind(id)
        .bind(organization_id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await?;
        if result.rows_affected() == 0 {
            return Err(ServicesError::PreconditionFailed);
        }
        Ok(())
    }
}
