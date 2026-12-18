//! Installations per environment, cursor listing and filters.

use uuid::Uuid;

use crate::error::DirectoryError;
use crate::model::{
    Installation, InstallationFilter, InstallationStatus, NewInstallation, Page, UpdateInstallation,
};
use crate::service::{DirectoryService, INSTALLATION_COLUMNS, InstallationRow, map_db_error};
use crate::validation::{
    normalize_base_url, normalize_installation_status, normalize_version, validate_limit_and_cursor,
};

impl DirectoryService {
    /// Creates an installation in the caller organization.
    ///
    /// # Errors
    ///
    /// Returns validation, not found or database errors.
    pub async fn create_installation(
        &self,
        organization_id: &str,
        input: &NewInstallation,
    ) -> Result<Installation, DirectoryError> {
        self.ensure_application(organization_id, input.application_id)
            .await?;
        let field = if input.environment_id.is_some() {
            "environment_id"
        } else {
            "environment"
        };
        let environment_id = self
            .resolve_environment(input.environment_id, input.environment.as_deref(), field)
            .await?;
        let base_url = normalize_base_url(&input.base_url)
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let status = normalize_installation_status(input.status.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let installed_version = normalize_version(input.installed_version.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let id = Uuid::now_v7();
        let sql = format!(
            "WITH inserted AS (
                INSERT INTO installations
                    (id, application_id, environment_id, organization_ref, base_url,
                     status, installed_version)
                VALUES ($1, $2, $3, $4, $5, $6, $7)
                RETURNING *
             ),
             selected AS (
                SELECT {INSTALLATION_COLUMNS}
                  FROM inserted i
                  JOIN environments e ON e.id = i.environment_id
             )
             SELECT * FROM selected"
        );
        let row = sqlx::query_as::<_, InstallationRow>(&sql)
            .bind(id)
            .bind(input.application_id)
            .bind(environment_id)
            .bind(organization_id)
            .bind(&base_url)
            .bind(&status)
            .bind(&installed_version)
            .fetch_one(&self.pool)
            .await
            .map_err(|error| map_db_error(error, "installation conflict"))?;
        Ok(row.into())
    }

    /// Lists installations with filters and cursor pagination.
    ///
    /// # Errors
    ///
    /// Returns validation, not found or database errors.
    pub async fn list_installations(
        &self,
        organization_id: &str,
        filter: &InstallationFilter,
    ) -> Result<Page<Installation>, DirectoryError> {
        let (limit, cursor) = validate_limit_and_cursor(filter.limit, filter.cursor.as_deref())?;
        let status = match filter.status.as_deref() {
            Some(raw) if !raw.trim().is_empty() => Some(
                InstallationStatus::parse(raw.trim())
                    .ok_or_else(|| DirectoryError::field("status", "must be active or retired"))?
                    .as_str()
                    .to_owned(),
            ),
            _ => None,
        };
        let environment_id = if filter.environment_id.is_some() || filter.environment.is_some() {
            let field = if filter.environment_id.is_some() {
                "environment_id"
            } else {
                "environment"
            };
            Some(
                self.resolve_environment(
                    filter.environment_id,
                    filter.environment.as_deref(),
                    field,
                )
                .await?,
            )
        } else {
            None
        };
        if let Some(application_id) = filter.application_id {
            self.ensure_application(organization_id, application_id)
                .await?;
        }
        let sql = format!(
            "SELECT {INSTALLATION_COLUMNS}
               FROM installations i
               JOIN environments e ON e.id = i.environment_id
               JOIN applications a ON a.id = i.application_id
              WHERE i.organization_ref = $1
                AND a.owner_organization_id = $1
                AND ($2::uuid IS NULL OR i.id < $2)
                AND ($3::uuid IS NULL OR i.application_id = $3)
                AND ($4::uuid IS NULL OR i.environment_id = $4)
                AND ($5::text IS NULL OR i.status = $5)
              ORDER BY i.id DESC
              LIMIT $6"
        );
        let mut rows = sqlx::query_as::<_, InstallationRow>(&sql)
            .bind(organization_id)
            .bind(cursor)
            .bind(filter.application_id)
            .bind(environment_id)
            .bind(status)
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
            items: rows.into_iter().map(Installation::from).collect(),
            next_cursor,
        })
    }

    /// Lists all installations of one application for detail views.
    ///
    /// # Errors
    ///
    /// Returns not found or database errors.
    pub async fn list_installations_for_application(
        &self,
        organization_id: &str,
        application_id: Uuid,
    ) -> Result<Vec<Installation>, DirectoryError> {
        self.ensure_application(organization_id, application_id)
            .await?;
        let sql = format!(
            "SELECT {INSTALLATION_COLUMNS}
               FROM installations i
               JOIN environments e ON e.id = i.environment_id
               JOIN applications a ON a.id = i.application_id
              WHERE i.organization_ref = $1
                AND a.owner_organization_id = $1
                AND i.application_id = $2
              ORDER BY i.id DESC"
        );
        let rows = sqlx::query_as::<_, InstallationRow>(&sql)
            .bind(organization_id)
            .bind(application_id)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().map(Installation::from).collect())
    }

    /// Returns one installation in the caller organization.
    ///
    /// # Errors
    ///
    /// Returns [`DirectoryError::NotFound`] when absent or foreign.
    pub async fn get_installation(
        &self,
        organization_id: &str,
        id: Uuid,
    ) -> Result<Installation, DirectoryError> {
        let sql = format!(
            "SELECT {INSTALLATION_COLUMNS}
               FROM installations i
               JOIN environments e ON e.id = i.environment_id
               JOIN applications a ON a.id = i.application_id
              WHERE i.id = $1
                AND i.organization_ref = $2
                AND a.owner_organization_id = $2"
        );
        let row = sqlx::query_as::<_, InstallationRow>(&sql)
            .bind(id)
            .bind(organization_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DirectoryError::NotFound)?;
        Ok(row.into())
    }

    /// Updates an installation using optimistic revision checking.
    ///
    /// # Errors
    ///
    /// Returns validation, stale revision or not found errors.
    pub async fn update_installation(
        &self,
        organization_id: &str,
        id: Uuid,
        expected_revision: i64,
        input: &UpdateInstallation,
    ) -> Result<Installation, DirectoryError> {
        self.get_installation(organization_id, id).await?;
        let environment_id = if input.environment_id.is_some() || input.environment.is_some() {
            let field = if input.environment_id.is_some() {
                "environment_id"
            } else {
                "environment"
            };
            Some(
                self.resolve_environment(input.environment_id, input.environment.as_deref(), field)
                    .await?,
            )
        } else {
            None
        };
        let base_url = match input.base_url.as_deref() {
            Some(value) => Some(
                normalize_base_url(value)
                    .map_err(|error| DirectoryError::Validation(vec![error]))?,
            ),
            None => None,
        };
        let status = match input.status.as_deref() {
            Some(value) => {
                let status = InstallationStatus::parse(value.trim())
                    .ok_or_else(|| DirectoryError::field("status", "must be active or retired"))?;
                Some(status.as_str().to_owned())
            }
            None => None,
        };
        let installed_version = match input.installed_version.as_deref() {
            Some(value) => normalize_version(Some(value))
                .map_err(|error| DirectoryError::Validation(vec![error]))?,
            None => None,
        };
        let sql = format!(
            "WITH updated AS (
                UPDATE installations
                   SET environment_id = COALESCE($4, environment_id),
                       base_url = COALESCE($5, base_url),
                       status = COALESCE($6, status),
                       installed_version = COALESCE($7, installed_version)
                 WHERE id = $1
                   AND organization_ref = $2
                   AND revision = $3
                RETURNING *
             ),
             selected AS (
                SELECT {INSTALLATION_COLUMNS}
                  FROM updated i
                  JOIN environments e ON e.id = i.environment_id
             )
             SELECT * FROM selected"
        );
        let row = sqlx::query_as::<_, InstallationRow>(&sql)
            .bind(id)
            .bind(organization_id)
            .bind(expected_revision)
            .bind(environment_id)
            .bind(base_url)
            .bind(status)
            .bind(installed_version)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DirectoryError::PreconditionFailed)?;
        Ok(row.into())
    }

    /// Deletes an installation using optimistic revision checking.
    ///
    /// # Errors
    ///
    /// Returns stale revision or not found errors.
    pub async fn delete_installation(
        &self,
        organization_id: &str,
        id: Uuid,
        expected_revision: i64,
    ) -> Result<(), DirectoryError> {
        let current = self.get_installation(organization_id, id).await?;
        if current.revision != expected_revision {
            return Err(DirectoryError::PreconditionFailed);
        }
        let result = sqlx::query(
            "DELETE FROM installations
              WHERE id = $1 AND organization_ref = $2 AND revision = $3",
        )
        .bind(id)
        .bind(organization_id)
        .bind(expected_revision)
        .execute(&self.pool)
        .await
        .map_err(|error| {
            crate::service::map_db_error(error, "installation has service instances")
        })?;
        if result.rows_affected() == 0 {
            return Err(DirectoryError::PreconditionFailed);
        }
        Ok(())
    }
}
