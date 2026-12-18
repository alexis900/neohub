//! Service CRUD, listing and filters.

use sqlx::types::Json;
use uuid::Uuid;

use crate::error::ServicesError;
use crate::model::{NewService, Page, Service, ServiceFilter, UpdateService};
use crate::service::{SERVICE_COLUMNS, ServiceRow, ServicesService, map_db_error};
use crate::validation::{
    escape_like, normalize_capabilities, normalize_key, normalize_kind, normalize_optional_text,
    normalize_text, validate_limit_and_cursor,
};

struct ValidatedServiceFilter {
    limit: i64,
    cursor: Option<Uuid>,
    application_id: Option<Uuid>,
    kind: Option<String>,
    environment: Option<String>,
    q: Option<String>,
}

fn validate_service_filter(
    filter: &ServiceFilter,
) -> Result<ValidatedServiceFilter, ServicesError> {
    let (limit, cursor) = validate_limit_and_cursor(filter.limit, filter.cursor.as_deref())?;
    let kind = filter
        .kind
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(normalize_kind)
        .transpose()
        .map_err(|error| ServicesError::Validation(vec![error]))?;
    let environment = filter
        .environment
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let q = filter
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(escape_like);
    Ok(ValidatedServiceFilter {
        limit,
        cursor,
        application_id: filter.application_id,
        kind,
        environment,
        q,
    })
}

impl ServicesService {
    /// Creates a service under an application owned by the caller organization.
    ///
    /// # Errors
    ///
    /// Returns validation, not found, conflict or database errors.
    pub async fn create_service(
        &self,
        organization_id: &str,
        input: &NewService,
    ) -> Result<Service, ServicesError> {
        let key =
            normalize_key(&input.key).map_err(|error| ServicesError::Validation(vec![error]))?;
        let kind =
            normalize_kind(&input.kind).map_err(|error| ServicesError::Validation(vec![error]))?;
        let name = normalize_text("name", &input.name, 120, true)
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        let description = normalize_optional_text("description", input.description.as_deref(), 500)
            .map_err(|error| ServicesError::Validation(vec![error]))?
            .unwrap_or_default();
        let capabilities = normalize_capabilities(&input.capabilities)
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        self.ensure_application(organization_id, input.application_id)
            .await?;
        let id = Uuid::now_v7();
        let sql = format!(
            "WITH inserted AS (
                INSERT INTO services
                    (id, application_id, key, kind, name, description, capabilities)
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                ON CONFLICT (application_id, key) DO NOTHING
                RETURNING *
             )
             SELECT {SERVICE_COLUMNS}
               FROM inserted s
               JOIN applications a ON a.id = s.application_id"
        );
        let row = sqlx::query_as::<_, ServiceRow>(&sql)
            .bind(id)
            .bind(input.application_id)
            .bind(&key)
            .bind(&kind)
            .bind(&name)
            .bind(&description)
            .bind(Json(capabilities))
            .fetch_optional(&self.pool)
            .await
            .map_err(|error| map_db_error(error, "service key already exists"))?
            .ok_or(ServicesError::Conflict("service key already exists"))?;
        Ok(row.into())
    }

    /// Lists services in the caller organization with filters and cursor.
    ///
    /// # Errors
    ///
    /// Returns validation or database errors.
    pub async fn list_services(
        &self,
        organization_id: &str,
        filter: &ServiceFilter,
    ) -> Result<Page<Service>, ServicesError> {
        let query = validate_service_filter(filter)?;
        let limit = query.limit;
        let sql = format!(
            "SELECT {SERVICE_COLUMNS}
               FROM services s
               JOIN applications a ON a.id = s.application_id
              WHERE a.owner_organization_id = $1
                AND ($2::uuid IS NULL OR s.id < $2)
                AND ($3::uuid IS NULL OR s.application_id = $3)
                AND ($4::text IS NULL OR s.kind = $4)
                AND ($5::text IS NULL OR EXISTS (
                    SELECT 1
                      FROM service_instances si
                      JOIN installations i ON i.id = si.installation_id
                      JOIN environments e ON e.id = i.environment_id
                     WHERE si.service_id = s.id AND e.key = $5
                ))
                AND ($6::text IS NULL OR (
                    s.name ILIKE '%' || $6 || '%' ESCAPE '\\'
                    OR s.key ILIKE '%' || $6 || '%' ESCAPE '\\'
                    OR s.description ILIKE '%' || $6 || '%' ESCAPE '\\'
                ))
              ORDER BY s.id DESC
              LIMIT $7"
        );
        let mut rows = sqlx::query_as::<_, ServiceRow>(&sql)
            .bind(organization_id)
            .bind(query.cursor)
            .bind(query.application_id)
            .bind(query.kind)
            .bind(query.environment)
            .bind(query.q)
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
            items: rows.into_iter().map(Service::from).collect(),
            next_cursor,
        })
    }

    /// Returns one service in the caller organization.
    ///
    /// # Errors
    ///
    /// Returns [`ServicesError::NotFound`] when absent or from another organization.
    pub async fn get_service(
        &self,
        organization_id: &str,
        id: Uuid,
    ) -> Result<Service, ServicesError> {
        Ok(self.load_service(organization_id, id).await?.into())
    }

    /// Updates a service using optimistic revision checking.
    ///
    /// # Errors
    ///
    /// Returns validation, not found, conflict, stale revision or database errors.
    pub async fn update_service(
        &self,
        organization_id: &str,
        id: Uuid,
        expected_revision: i64,
        input: &UpdateService,
    ) -> Result<Service, ServicesError> {
        let current = self.load_service(organization_id, id).await?;
        if current.revision != expected_revision {
            return Err(ServicesError::PreconditionFailed);
        }
        let key = input
            .key
            .as_deref()
            .map(normalize_key)
            .transpose()
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        let kind = input
            .kind
            .as_deref()
            .map(normalize_kind)
            .transpose()
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        let name = input
            .name
            .as_deref()
            .map(|value| normalize_text("name", value, 120, true))
            .transpose()
            .map_err(|error| ServicesError::Validation(vec![error]))?;
        let description = input
            .description
            .as_deref()
            .map(|value| normalize_optional_text("description", Some(value), 500))
            .transpose()
            .map_err(|error| ServicesError::Validation(vec![error]))?
            .map(|value| value.unwrap_or_default());
        let capabilities = input
            .capabilities
            .as_deref()
            .map(normalize_capabilities)
            .transpose()
            .map_err(|error| ServicesError::Validation(vec![error]))?
            .map(Json);
        let sql = format!(
            "WITH updated AS (
                UPDATE services
                   SET key = COALESCE($4::text, key),
                       kind = COALESCE($5::text, kind),
                       name = COALESCE($6::text, name),
                       description = COALESCE($7::text, description),
                       capabilities = COALESCE($8::jsonb, capabilities)
                 WHERE id = $1
                   AND revision = $2
                   AND application_id IN (
                       SELECT id FROM applications WHERE owner_organization_id = $3
                   )
                RETURNING *
             )
             SELECT {SERVICE_COLUMNS}
               FROM updated s
               JOIN applications a ON a.id = s.application_id"
        );
        let row = sqlx::query_as::<_, ServiceRow>(&sql)
            .bind(id)
            .bind(expected_revision)
            .bind(organization_id)
            .bind(key)
            .bind(kind)
            .bind(name)
            .bind(description)
            .bind(capabilities)
            .fetch_optional(&self.pool)
            .await
            .map_err(|error| map_db_error(error, "service key already exists"))?
            .ok_or(ServicesError::PreconditionFailed)?;
        Ok(row.into())
    }

    /// Deletes a service and cascades to its instances.
    ///
    /// # Errors
    ///
    /// Returns not found, stale revision or database errors.
    pub async fn delete_service(
        &self,
        organization_id: &str,
        id: Uuid,
        expected_revision: i64,
    ) -> Result<(), ServicesError> {
        let current = self.load_service(organization_id, id).await?;
        if current.revision != expected_revision {
            return Err(ServicesError::PreconditionFailed);
        }
        let result = sqlx::query(
            "DELETE FROM services s
               USING applications a
              WHERE s.id = $1
                AND s.application_id = a.id
                AND a.owner_organization_id = $2
                AND s.revision = $3",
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
