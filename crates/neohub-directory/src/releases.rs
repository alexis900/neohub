//! Application releases.

use uuid::Uuid;

use crate::error::DirectoryError;
use crate::model::{NewRelease, Release};
use crate::service::{DirectoryService, RELEASE_COLUMNS, ReleaseRow, map_db_error};
use crate::validation::{
    normalize_channel, normalize_optional_text, normalize_release_version, normalize_url,
    parse_released_at,
};

impl DirectoryService {
    /// Lists releases for an application in the caller organization.
    ///
    /// # Errors
    ///
    /// Returns [`DirectoryError::NotFound`] for an unknown or foreign application.
    pub async fn list_releases(
        &self,
        organization_id: &str,
        application_id: Uuid,
    ) -> Result<Vec<Release>, DirectoryError> {
        self.ensure_application(organization_id, application_id)
            .await?;
        let sql = format!(
            "SELECT {RELEASE_COLUMNS}
               FROM application_releases r
               JOIN applications a ON a.id = r.application_id
              WHERE r.application_id = $1
                AND a.owner_organization_id = $2
              ORDER BY r.released_at DESC, r.id DESC"
        );
        let rows = sqlx::query_as::<_, ReleaseRow>(&sql)
            .bind(application_id)
            .bind(organization_id)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.into_iter().map(Release::from).collect())
    }

    /// Creates a release for an application in the caller organization.
    ///
    /// # Errors
    ///
    /// Returns validation, conflict or not found errors.
    pub async fn create_release(
        &self,
        organization_id: &str,
        application_id: Uuid,
        input: &NewRelease,
    ) -> Result<Release, DirectoryError> {
        self.ensure_application(organization_id, application_id)
            .await?;
        let version = normalize_release_version(&input.version)
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let channel = normalize_channel(input.channel.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let released_at = parse_released_at(input.released_at.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let notes_url = normalize_url("notes_url", input.notes_url.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let source = normalize_optional_text("source", input.source.as_deref(), 255)
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let id = Uuid::now_v7();
        let sql = format!(
            "WITH inserted AS (
                INSERT INTO application_releases
                    (id, application_id, version, channel, released_at, notes_url, source)
                VALUES ($1, $2, $3, $4,
                        COALESCE(to_timestamp($5::double precision), now()), $6, $7)
                RETURNING *
             )
             SELECT {RELEASE_COLUMNS} FROM inserted r"
        );
        let row = sqlx::query_as::<_, ReleaseRow>(&sql)
            .bind(id)
            .bind(application_id)
            .bind(&version)
            .bind(&channel)
            .bind(released_at.map(|value| value as f64))
            .bind(&notes_url)
            .bind(&source)
            .fetch_one(&self.pool)
            .await
            .map_err(|error| map_db_error(error, "release already exists"))?;
        Ok(row.into())
    }
}
