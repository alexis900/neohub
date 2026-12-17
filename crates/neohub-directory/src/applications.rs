//! Application CRUD, listing and immutable slug rules.

use sqlx::Row as _;
use uuid::Uuid;

use crate::error::{DirectoryError, FieldError};
use crate::model::{
    Application, ApplicationDetail, ApplicationFilter, ApplicationStatus, NewApplication, Page,
    UpdateApplication,
};
use crate::service::{APPLICATION_COLUMNS, ApplicationRow, DirectoryService, map_db_error};
use crate::validation::{
    normalize_application_status, normalize_distribution_package, normalize_labels,
    normalize_neoid_slug, normalize_optional_text, normalize_text, normalize_url, validate_slug,
};

impl DirectoryService {
    /// Creates an application owned by the caller organization.
    ///
    /// # Errors
    ///
    /// Returns validation, conflict or database errors.
    pub async fn create_application(
        &self,
        organization_id: &str,
        input: &NewApplication,
    ) -> Result<Application, DirectoryError> {
        let slug = validate_slug(&input.slug)?;
        let name = normalize_text("name", &input.name, 120, true)
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let summary = normalize_optional_text("summary", input.summary.as_deref(), 300)
            .map_err(|error| DirectoryError::Validation(vec![error]))?
            .unwrap_or_default();
        let description =
            normalize_optional_text("description_md", input.description_md.as_deref(), 50_000)
                .map_err(|error| DirectoryError::Validation(vec![error]))?
                .unwrap_or_default();
        let homepage_url = normalize_url("homepage_url", input.homepage_url.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let docs_url = normalize_url("docs_url", input.docs_url.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let icon_url = normalize_url("icon_url", input.icon_url.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let status = normalize_application_status(input.status.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let neoid_slug = normalize_neoid_slug(input.neoid_application_slug.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let distribution = normalize_distribution_package(input.distribution_package.as_deref())
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let labels = normalize_labels(&input.labels)
            .map_err(|error| DirectoryError::Validation(vec![error]))?;

        let id = Uuid::now_v7();
        let sql = format!(
            "WITH inserted AS (
                INSERT INTO applications
                    (id, slug, name, summary, description_md, homepage_url, docs_url, icon_url,
                     status, owner_organization_id, neoid_application_slug,
                     distribution_package, labels)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
                ON CONFLICT (slug) DO NOTHING
                RETURNING *
             )
             SELECT {APPLICATION_COLUMNS} FROM inserted a"
        );
        let row = sqlx::query_as::<_, ApplicationRow>(&sql)
            .bind(id)
            .bind(&slug)
            .bind(&name)
            .bind(&summary)
            .bind(&description)
            .bind(&homepage_url)
            .bind(&docs_url)
            .bind(&icon_url)
            .bind(&status)
            .bind(organization_id)
            .bind(&neoid_slug)
            .bind(&distribution)
            .bind(&labels)
            .fetch_optional(&self.pool)
            .await
            .map_err(|error| map_db_error(error, "slug already exists"))?
            .ok_or(DirectoryError::Conflict("slug already exists"))?;
        Ok(row.into())
    }

    /// Lists applications in the caller organization with filters and cursor.
    ///
    /// # Errors
    ///
    /// Returns validation or database errors.
    pub async fn list_applications(
        &self,
        organization_id: &str,
        filter: &ApplicationFilter,
    ) -> Result<Page<Application>, DirectoryError> {
        let query = validate_application_filter(filter)?;
        let limit = query.limit;
        let sql = format!(
            "SELECT {APPLICATION_COLUMNS}
               FROM applications a
              WHERE a.owner_organization_id = $1
                AND ($2::uuid IS NULL OR a.id < $2)
                AND ($3::text IS NULL OR (
                    a.name ILIKE '%' || $3 || '%' ESCAPE '\\'
                    OR a.slug ILIKE '%' || $3 || '%' ESCAPE '\\'
                    OR a.summary ILIKE '%' || $3 || '%' ESCAPE '\\'
                ))
                AND ($4::text IS NULL OR (
                    CASE
                        WHEN a.status IN ('retired', 'hidden') THEN a.status
                        WHEN EXISTS (
                            SELECT 1 FROM installations i
                             WHERE i.application_id = a.id AND i.status = 'active'
                        ) THEN 'installed'
                        ELSE a.status
                    END = $4
                ))
                AND ($5::text IS NULL OR $5 = ANY(a.labels))
              ORDER BY a.id DESC
              LIMIT $6"
        );
        let mut rows = sqlx::query_as::<_, ApplicationRow>(&sql)
            .bind(organization_id)
            .bind(query.cursor)
            .bind(query.q)
            .bind(query.status)
            .bind(query.label)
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
            items: rows.into_iter().map(Application::from).collect(),
            next_cursor,
        })
    }

    /// Returns one application in the caller organization.
    ///
    /// # Errors
    ///
    /// Returns [`DirectoryError::NotFound`] when absent or owned by another organization.
    pub async fn get_application(
        &self,
        organization_id: &str,
        id: Uuid,
    ) -> Result<Application, DirectoryError> {
        let sql = format!(
            "SELECT {APPLICATION_COLUMNS}
               FROM applications a
              WHERE a.id = $1 AND a.owner_organization_id = $2"
        );
        let row = sqlx::query_as::<_, ApplicationRow>(&sql)
            .bind(id)
            .bind(organization_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(DirectoryError::NotFound)?;
        Ok(row.into())
    }

    /// Returns application detail with releases and installations.
    ///
    /// # Errors
    ///
    /// Returns [`DirectoryError::NotFound`] when absent.
    pub async fn get_application_detail(
        &self,
        organization_id: &str,
        id: Uuid,
    ) -> Result<ApplicationDetail, DirectoryError> {
        let application = self.get_application(organization_id, id).await?;
        let releases = self.list_releases(organization_id, id).await?;
        let installations = self
            .list_installations_for_application(organization_id, id)
            .await?;
        Ok(ApplicationDetail {
            application,
            releases,
            installations,
        })
    }

    /// Updates an application using optimistic revision checking.
    ///
    /// # Errors
    ///
    /// Returns validation, stale revision, not found or database errors.
    pub async fn update_application(
        &self,
        organization_id: &str,
        id: Uuid,
        expected_revision: i64,
        input: &UpdateApplication,
    ) -> Result<Application, DirectoryError> {
        let current_slug: Option<String> = sqlx::query_scalar(
            "SELECT slug FROM applications WHERE id = $1 AND owner_organization_id = $2",
        )
        .bind(id)
        .bind(organization_id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(current_slug) = current_slug else {
            return Err(DirectoryError::NotFound);
        };
        if let Some(slug) = input.slug.as_deref()
            && slug.trim() != current_slug
        {
            return Err(DirectoryError::field("slug", "is immutable"));
        }
        let name = input
            .name
            .as_deref()
            .map(|value| normalize_text("name", value, 120, true))
            .transpose()
            .map_err(|error| DirectoryError::Validation(vec![error]))?;
        let summary = input
            .summary
            .as_deref()
            .map(|value| normalize_optional_text("summary", Some(value), 300))
            .transpose()
            .map_err(|error| DirectoryError::Validation(vec![error]))?
            .map(|value| value.unwrap_or_default());
        let description = input
            .description_md
            .as_deref()
            .map(|value| normalize_optional_text("description_md", Some(value), 50_000))
            .transpose()
            .map_err(|error| DirectoryError::Validation(vec![error]))?
            .map(|value| value.unwrap_or_default());
        let homepage_url = match input.homepage_url.as_deref() {
            Some(value) => normalize_url("homepage_url", Some(value))
                .map_err(|error| DirectoryError::Validation(vec![error]))?,
            None => None,
        };
        let docs_url = match input.docs_url.as_deref() {
            Some(value) => normalize_url("docs_url", Some(value))
                .map_err(|error| DirectoryError::Validation(vec![error]))?,
            None => None,
        };
        let icon_url = match input.icon_url.as_deref() {
            Some(value) => normalize_url("icon_url", Some(value))
                .map_err(|error| DirectoryError::Validation(vec![error]))?,
            None => None,
        };
        let status = match input.status.as_deref() {
            Some(value) => Some(
                ApplicationStatus::parse(value.trim())
                    .ok_or_else(|| {
                        DirectoryError::Validation(vec![FieldError::new(
                            "status",
                            "must be draft, available, retired or hidden",
                        )])
                    })?
                    .as_str()
                    .to_owned(),
            ),
            None => None,
        };
        let neoid_slug = match input.neoid_application_slug.as_deref() {
            Some(value) => normalize_neoid_slug(Some(value))
                .map_err(|error| DirectoryError::Validation(vec![error]))?,
            None => None,
        };
        let distribution = match input.distribution_package.as_deref() {
            Some(value) => normalize_distribution_package(Some(value))
                .map_err(|error| DirectoryError::Validation(vec![error]))?,
            None => None,
        };
        let labels = input
            .labels
            .as_ref()
            .map(|values| normalize_labels(values))
            .transpose()
            .map_err(|error| DirectoryError::Validation(vec![error]))?;

        let sql = format!(
            "WITH updated AS (
                UPDATE applications
                   SET name = COALESCE($3, name),
                       summary = COALESCE($4, summary),
                       description_md = COALESCE($5, description_md),
                       homepage_url = COALESCE($6, homepage_url),
                       docs_url = COALESCE($7, docs_url),
                       icon_url = COALESCE($8, icon_url),
                       status = COALESCE($9, status),
                       neoid_application_slug = COALESCE($10, neoid_application_slug),
                       distribution_package = COALESCE($11, distribution_package),
                       labels = COALESCE($12, labels)
                 WHERE id = $1
                   AND owner_organization_id = $2
                   AND revision = $13
                RETURNING *
             )
             SELECT {APPLICATION_COLUMNS} FROM updated a"
        );
        let row = sqlx::query_as::<_, ApplicationRow>(&sql)
            .bind(id)
            .bind(organization_id)
            .bind(name)
            .bind(summary)
            .bind(description)
            .bind(homepage_url)
            .bind(docs_url)
            .bind(icon_url)
            .bind(status)
            .bind(neoid_slug)
            .bind(distribution)
            .bind(labels)
            .bind(expected_revision)
            .fetch_optional(&self.pool)
            .await
            .map_err(|error| map_db_error(error, "slug already exists"))?
            .ok_or(DirectoryError::PreconditionFailed)?;
        Ok(row.into())
    }

    /// Deletes an application, requiring fresh step-up when it has installations.
    ///
    /// # Errors
    ///
    /// Returns [`DirectoryError::StepUpRequired`] or [`DirectoryError::Conflict`]
    /// when installations exist, [`DirectoryError::PreconditionFailed`] for a
    /// stale revision and [`DirectoryError::NotFound`] when absent.
    pub async fn delete_application(
        &self,
        organization_id: &str,
        id: Uuid,
        expected_revision: i64,
        fresh_step_up: bool,
    ) -> Result<(), DirectoryError> {
        let mut transaction = self.begin().await?;
        let row = sqlx::query(
            "SELECT a.revision,
                    (SELECT count(*) FROM installations i WHERE i.application_id = a.id)
                        AS installation_count
               FROM applications a
              WHERE a.id = $1 AND a.owner_organization_id = $2
                FOR UPDATE OF a",
        )
        .bind(id)
        .bind(organization_id)
        .fetch_optional(&mut *transaction)
        .await?
        .ok_or(DirectoryError::NotFound)?;
        let revision: i64 = row.try_get("revision")?;
        let installations: i64 = row.try_get("installation_count")?;
        if revision != expected_revision {
            return Err(DirectoryError::PreconditionFailed);
        }
        if installations > 0 {
            if !fresh_step_up {
                return Err(DirectoryError::StepUpRequired);
            }
            return Err(DirectoryError::Conflict("application has installations"));
        }
        let result =
            sqlx::query("DELETE FROM applications WHERE id = $1 AND owner_organization_id = $2")
                .bind(id)
                .bind(organization_id)
                .execute(&mut *transaction)
                .await
                .map_err(|error| map_db_error(error, "application has installations"))?;
        if result.rows_affected() == 0 {
            return Err(DirectoryError::NotFound);
        }
        transaction.commit().await?;
        Ok(())
    }

    pub(crate) async fn ensure_application(
        &self,
        organization_id: &str,
        id: Uuid,
    ) -> Result<(), DirectoryError> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(
                SELECT 1 FROM applications
                 WHERE id = $1 AND owner_organization_id = $2
            )",
        )
        .bind(id)
        .bind(organization_id)
        .fetch_one(&self.pool)
        .await?;
        if exists {
            Ok(())
        } else {
            Err(DirectoryError::NotFound)
        }
    }
}

struct ApplicationQuery {
    limit: i64,
    cursor: Option<Uuid>,
    status: Option<String>,
    label: Option<String>,
    q: Option<String>,
}

fn validate_application_filter(
    filter: &ApplicationFilter,
) -> Result<ApplicationQuery, DirectoryError> {
    let (limit, cursor) =
        crate::validation::validate_limit_and_cursor(filter.limit, filter.cursor.as_deref())?;
    let status = match filter.status.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            let trimmed = raw.trim();
            if !matches!(
                trimmed,
                "draft" | "available" | "installed" | "retired" | "hidden"
            ) {
                return Err(DirectoryError::field(
                    "status",
                    "contains an unknown status",
                ));
            }
            Some(trimmed.to_owned())
        }
        _ => None,
    };
    let label = match filter.label.as_deref() {
        Some(raw) if !raw.trim().is_empty() => normalize_labels(&[raw.to_owned()])
            .map_err(|error| DirectoryError::Validation(vec![error]))?
            .into_iter()
            .next(),
        _ => None,
    };
    let q = match filter.q.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            let trimmed = raw.trim();
            if trimmed.chars().count() > 120 {
                return Err(DirectoryError::field("q", "must not exceed 120 characters"));
            }
            Some(crate::validation::escape_like(trimmed))
        }
        _ => None,
    };
    Ok(ApplicationQuery {
        limit,
        cursor,
        status,
        label,
        q,
    })
}
