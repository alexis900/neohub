//! PostgreSQL invariants for the directory registry.

use neohub_directory::{
    ApplicationFilter, DirectoryError, InstallationFilter, NewApplication, NewEnvironment,
    NewInstallation, NewRelease, UpdateApplication, UpdateInstallation,
};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

async fn pool() -> PgPool {
    let url = std::env::var("TEST_DATABASE_URL")
        .or_else(|_| std::env::var("NEOHUB_DATABASE_URL"))
        .expect("TEST_DATABASE_URL or NEOHUB_DATABASE_URL");
    PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .expect("connect")
}

fn make_slug(prefix: &str) -> String {
    format!("{prefix}-{}", Uuid::now_v7().simple())
}

fn app(slug: &str) -> NewApplication {
    NewApplication {
        slug: slug.to_owned(),
        name: "Test App".to_owned(),
        summary: Some("Summary".to_owned()),
        description_md: Some("Description".to_owned()),
        homepage_url: Some("https://app.example.test".to_owned()),
        docs_url: Some("https://docs.example.test".to_owned()),
        icon_url: None,
        status: Some("available".to_owned()),
        neoid_application_slug: Some("neohub".to_owned()),
        distribution_package: Some("test.package".to_owned()),
        labels: vec!["backend".to_owned(), "backend".to_owned(), "ops".to_owned()],
    }
}

fn make_org() -> String {
    format!("org-{}", Uuid::now_v7())
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn application_without_installation_and_derived_state() {
    let pool = pool().await;
    let service = neohub_directory::DirectoryService::new(pool.clone());
    let org = make_org();
    let created = service
        .create_application(&org, &app(&make_slug("app")))
        .await
        .expect("create application");
    assert_eq!(created.status, "available");
    assert!(!created.installed);
    assert_eq!(created.labels, vec!["backend", "ops"]);

    let environments = service.list_environments().await.expect("environments");
    let homelab = environments
        .iter()
        .find(|environment| environment.key == "homelab")
        .expect("homelab seeded");
    let installation = service
        .create_installation(
            &org,
            &NewInstallation {
                application_id: created.id,
                environment_id: Some(homelab.id),
                environment: None,
                base_url: "https://app.example.test".to_owned(),
                status: None,
                installed_version: Some("1.0.0".to_owned()),
            },
        )
        .await
        .expect("installation");
    assert_eq!(installation.environment_key, "homelab");
    assert_eq!(installation.status, "active");

    let installed = service
        .get_application(&org, created.id)
        .await
        .expect("installed app");
    assert_eq!(installed.status, "installed");
    assert!(installed.installed);
    let stored: String = sqlx::query_scalar("SELECT status FROM applications WHERE id = $1")
        .bind(created.id)
        .fetch_one(&pool)
        .await
        .expect("stored status");
    assert_eq!(stored, "available");

    let retired = service
        .update_installation(
            &org,
            installation.id,
            installation.revision,
            &UpdateInstallation {
                status: Some("retired".to_owned()),
                ..UpdateInstallation::default()
            },
        )
        .await
        .expect("retire");
    assert_eq!(retired.status, "retired");
    let no_longer_installed = service
        .get_application(&org, created.id)
        .await
        .expect("app");
    assert_eq!(no_longer_installed.status, "available");
    assert!(!no_longer_installed.installed);
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn slug_uniqueness_immutability_and_concurrency() {
    let pool = pool().await;
    let service = neohub_directory::DirectoryService::new(pool.clone());
    let org = make_org();
    let slug_value = make_slug("unique");
    let first = service
        .create_application(&org, &app(&slug_value))
        .await
        .expect("first");
    let duplicate = service
        .create_application(&org, &app(&slug_value))
        .await
        .expect_err("duplicate");
    assert!(matches!(duplicate, DirectoryError::Conflict(_)));

    let changed = service
        .update_application(
            &org,
            first.id,
            first.revision,
            &UpdateApplication {
                slug: Some(make_slug("other")),
                ..UpdateApplication::default()
            },
        )
        .await
        .expect_err("slug change");
    assert!(matches!(
        changed,
        DirectoryError::Validation(errors) if errors.iter().any(|error| error.field == "slug")
    ));
    let db_change = sqlx::query("UPDATE applications SET slug = $2 WHERE id = $1")
        .bind(first.id)
        .bind(make_slug("db"))
        .execute(&pool)
        .await;
    assert!(
        db_change.is_err(),
        "database trigger must reject slug change"
    );

    let reserved = service
        .create_application(&org, &app("admin"))
        .await
        .expect_err("reserved");
    assert!(matches!(reserved, DirectoryError::Validation(_)));

    let concurrent_slug = make_slug("race");
    let left_input = app(&concurrent_slug);
    let right_input = app(&concurrent_slug);
    let (left, right) = tokio::join!(
        service.create_application(&org, &left_input),
        service.create_application(&org, &right_input)
    );
    let successes = [left, right].into_iter().filter(Result::is_ok).count();
    assert_eq!(successes, 1, "only one concurrent insert succeeds");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM applications WHERE slug = $1")
        .bind(&concurrent_slug)
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(count, 1);
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn references_delete_dependencies_and_cross_organization_scope() {
    let pool = pool().await;
    let service = neohub_directory::DirectoryService::new(pool.clone());
    let org = make_org();
    let other_org = make_org();
    let application = service
        .create_application(&org, &app(&make_slug("ref")))
        .await
        .expect("application");
    let release = service
        .create_release(
            &org,
            application.id,
            &NewRelease {
                version: "1.0.0".to_owned(),
                channel: None,
                released_at: Some("2026-12-17T10:00:00Z".to_owned()),
                notes_url: Some("https://docs.example.test/notes".to_owned()),
                source: Some("git".to_owned()),
            },
        )
        .await
        .expect("release");
    assert_eq!(release.channel, "stable");
    let duplicate_release = service
        .create_release(
            &org,
            application.id,
            &NewRelease {
                version: "1.0.0".to_owned(),
                channel: Some("stable".to_owned()),
                released_at: None,
                notes_url: None,
                source: None,
            },
        )
        .await
        .expect_err("duplicate release");
    assert!(matches!(duplicate_release, DirectoryError::Conflict(_)));

    let missing_env = service
        .create_installation(
            &org,
            &NewInstallation {
                application_id: application.id,
                environment_id: Some(Uuid::now_v7()),
                environment: None,
                base_url: "https://app.example.test".to_owned(),
                status: None,
                installed_version: None,
            },
        )
        .await
        .expect_err("missing environment");
    assert!(matches!(
        missing_env,
        DirectoryError::Validation(errors)
            if errors.iter().any(|error| error.field == "environment_id")
    ));
    let environment_key = make_slug("env");
    let environment = service
        .create_environment(&NewEnvironment {
            key: environment_key.clone(),
            name: "Test Environment".to_owned(),
            description: None,
        })
        .await
        .expect("environment");
    let installation = service
        .create_installation(
            &org,
            &NewInstallation {
                application_id: application.id,
                environment_id: None,
                environment: Some(environment_key),
                base_url: "https://app.example.test".to_owned(),
                status: Some("active".to_owned()),
                installed_version: Some("1.0.0".to_owned()),
            },
        )
        .await
        .expect("installation");
    assert_eq!(installation.environment_id, environment.id);

    let no_step_up = service
        .delete_application(&org, application.id, application.revision, false)
        .await
        .expect_err("step-up");
    assert!(matches!(no_step_up, DirectoryError::StepUpRequired));
    let with_installations = service
        .delete_application(&org, application.id, application.revision, true)
        .await
        .expect_err("dependency");
    assert!(matches!(
        with_installations,
        DirectoryError::Conflict("application has installations")
    ));
    let env_in_use = service
        .delete_environment(environment.id, environment.revision)
        .await
        .expect_err("env in use");
    assert!(matches!(
        env_in_use,
        DirectoryError::Conflict("environment has installations")
    ));

    assert!(matches!(
        service.get_application(&other_org, application.id).await,
        Err(DirectoryError::NotFound)
    ));
    let cross_org_installation = service
        .create_installation(
            &other_org,
            &NewInstallation {
                application_id: application.id,
                environment_id: Some(environment.id),
                environment: None,
                base_url: "https://other.example.test".to_owned(),
                status: None,
                installed_version: None,
            },
        )
        .await
        .expect_err("cross org");
    assert!(matches!(cross_org_installation, DirectoryError::NotFound));
    let other_page = service
        .list_applications(&other_org, &ApplicationFilter::default())
        .await
        .expect("other list");
    assert!(other_page.items.is_empty());

    service
        .delete_installation(&org, installation.id, installation.revision)
        .await
        .expect("delete installation");
    service
        .delete_application(&org, application.id, application.revision, true)
        .await
        .expect("delete application");
    let cascade: i64 =
        sqlx::query_scalar("SELECT count(*) FROM application_releases WHERE application_id = $1")
            .bind(application.id)
            .fetch_one(&pool)
            .await
            .expect("releases");
    assert_eq!(cascade, 0);
    service
        .delete_environment(environment.id, environment.revision)
        .await
        .expect("delete environment");

    let filtered = service
        .list_installations(&org, &InstallationFilter::default())
        .await
        .expect("list");
    assert!(filtered.items.is_empty());
}
