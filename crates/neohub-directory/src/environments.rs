//! Environment CRUD and lookup.

use sqlx::Row as _;
use uuid::Uuid;

use crate::error::DirectoryError;
use crate::model::{Environment, NewEnvironment, UpdateEnvironment};
use crate::service::{DirectoryService, ENVIRONMENT_COLUMNS, EnvironmentRow, map_db_error};
use crate::validation::{normalize_optional_text, normalize_text, validate_slug};

impl DirectoryService {
    /// Lists all environments.
    ///
    /// # Errors
    ///
    /// Returns database errors.
    pub async fn list_environments(&self) -> Result<Vec<Environment>, DirectoryError> {
        let sql = format!("SELECT {ENVIRONMENT_COLUMNS} FROM environments e ORDER BY e.key");
        let rows = sqlx::query_as::<_, EnvironmentRow>(&sql)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().map(Environment::from).collect())
    }

    /// Returns one environment.
    ///
    /// # Errors
    ///
    /// Returns [`DirectoryError::NotFound`] when absent.
    pub async fn get_environment(&self, id: Uuid) -> Result<Environment, DirectoryError> {
        let sql = format!("SELECT {ENVIRONMENT_COLUMNS} FROM environments e WHERE e.id = $1");
        let row = sqlx::query_as::<_, EnvironmentRow>(&sql)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DirectoryError::NotFound)?;
        Ok(row.into())
    }

    /// Creates an environment.
    ///
    /// # Errors
    ///
    /// Returns validation or conflict errors.
    pub async fn create_environment(
        &self,
        input: &NewEnvironment,
    ) -> Result<Environment, DirectoryError> {
        let key = validate_slug(&input.key)?;
        let name = normalize_text("name", &input.name, 120, true)
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let description = normalize_optional_text("description", input.description.as_deref(), 500)
            .map_err(|error| DirectoryError::Validation(vec![error]))?
            .unwrap_or_default();
        let id = Uuid::now_v7();
        let sql = format!(
            "WITH inserted AS (
                INSERT INTO environments (id, key, name, description)
                VALUES ($1, $2, $3, $4)
                ON CONFLICT (key) DO NOTHING
                RETURNING *
             )
             SELECT {ENVIRONMENT_COLUMNS} FROM inserted e"
        );
        let row = sqlx::query_as::<_, EnvironmentRow>(&sql)
            .bind(id)
            .bind(&key)
            .bind(&name)
            .bind(&description)
            .fetch_optional(&self.pool)
            .await
            .map_err(|error| map_db_error(error, "environment key already exists"))?
            .ok_or(DirectoryError::Conflict("environment key already exists"))?;
        Ok(row.into())
    }

    /// Updates an environment using optimistic revision checking.
    ///
    /// # Errors
    ///
    /// Returns validation, stale revision or conflict errors.
    pub async fn update_environment(
        &self,
        id: Uuid,
        expected_revision: i64,
        input: &UpdateEnvironment,
    ) -> Result<Environment, DirectoryError> {
        let key = match input.key.as_deref() {
            Some(value) => Some(validate_slug(value)?),
            None => None,
        };
        let name = input
            .name
            .as_deref()
            .map(|value| normalize_text("name", value, 120, true))
            .transpose()
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let description = match input.description.as_deref() {
            Some(value) => normalize_optional_text("description", Some(value), 500)
                .map_err(|error| DirectoryError::Validation(vec![error]))?,
            None => None,
        };
        let sql = format!(
            "WITH updated AS (
                UPDATE environments
                   SET key = COALESCE($3, key),
                       name = COALESCE($4, name),
                       description = COALESCE($5, description)
                 WHERE id = $1 AND revision = $2
                RETURNING *
             )
             SELECT {ENVIRONMENT_COLUMNS} FROM updated e"
        );
        let row = sqlx::query_as::<_, EnvironmentRow>(&sql)
            .bind(id)
            .bind(expected_revision)
            .bind(key)
            .bind(name)
            .bind(description)
            .fetch_optional(&self.pool)
            .await
            .map_err(|error| map_db_error(error, "environment key already exists"))?;
        if let Some(row) = row {
            return Ok(row.into());
        }
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM environments WHERE id = $1)")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
        if exists {
            Err(DirectoryError::PreconditionFailed)
        } else {
            Err(DirectoryError::NotFound)
        }
    }

    /// Deletes an environment when no installation references it.
    ///
    /// # Errors
    ///
    /// Returns stale revision, conflict or not found errors.
    pub async fn delete_environment(
        &self,
        id: Uuid,
        expected_revision: i64,
    ) -> Result<(), DirectoryError> {
        let mut transaction = self.begin().await?;
        let row = sqlx::query(
            "SELECT e.revision,
                    (SELECT count(*) FROM installations i WHERE i.environment_id = e.id)
                        AS installation_count
               FROM environments e
              WHERE e.id = $1
                FOR UPDATE OF e",
        )
        .bind(id)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or(DirectoryError::NotFound)?;
        let revision: i64 = row.try_get("revision")?;
        let installations: i64 = row.try_get("installation_count")?;
        if revision != expected_revision {
            return Err(DirectoryError::PreconditionFailed);
        }
        if installations > 0 {
            return Err(DirectoryError::Conflict("environment has installations"));
        }
        sqlx::query("DELETE FROM environments WHERE id = $1")
            .bind(id)
            .execute(&mut *transaction)
            .await
            .map_err(|error| map_db_error(error, "environment has installations"))?;
        transaction.commit().await?;
        Ok(())
    }

    pub(crate) async fn resolve_environment(
        &self,
        environment_id: Option<Uuid>,
        environment_ref: Option<&str>,
        field: &'static str,
    ) -> Result<Uuid, DirectoryError> {
        if let Some(id) = environment_id {
            let exists: bool =
                sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM environments WHERE id = $1)")
                    .bind(id)
                    .fetch_one(&self.pool)
                    .await?;
            return if exists {
                Ok(id)
            } else {
                Err(DirectoryError::field(field, "environment does not exist"))
            };
        }
        let Some(reference) = environment_ref
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return Err(DirectoryError::field(field, "environment is required"));
        };
        let id: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM environments WHERE key = $1 OR id::text = $1")
                .bind(reference)
                .fetch_optional(&self.pool)
                .await?;
        id.ok_or_else(|| DirectoryError::field(field, "environment does not exist"))
    }
}
