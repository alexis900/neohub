//! PostgreSQL invariants for the services catalogue.

use neohub_services::{
    InstanceFilter, NewService, NewServiceInstance, ServiceFilter, ServicesError, ServicesService,
    UpdateService, UpdateServiceInstance,
};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

const HOMELAB: &str = "0199b000-0000-7000-8000-000000000001";
const LABORATORY: &str = "0199b000-0000-7000-8000-000000000002";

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

fn make_org() -> String {
    format!("org-{}", Uuid::now_v7())
}

async fn create_application(pool: &PgPool, org: &str) -> Uuid {
    let id = Uuid::now_v7();
    let slug = format!("svc-app-{}", id.simple());
    sqlx::query(
        "INSERT INTO applications (id, slug, name, owner_organization_id)
         VALUES ($1, $2, 'Service Test App', $3)",
    )
    .bind(id)
    .bind(&slug)
    .bind(org)
    .execute(pool)
    .await
    .expect("application");
    id
}

async fn create_installation(
    pool: &PgPool,
    application_id: Uuid,
    org: &str,
    environment: &str,
    base_url: &str,
) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO installations
            (id, application_id, environment_id, organization_ref, base_url)
         VALUES ($1, $2, $3::uuid, $4, $5)",
    )
    .bind(id)
    .bind(application_id)
    .bind(environment)
    .bind(org)
    .bind(base_url)
    .execute(pool)
    .await
    .expect("installation");
    id
}

fn service(application_id: Uuid, key: &str, kind: &str, capabilities: &[&str]) -> NewService {
    NewService {
        application_id,
        key: key.to_owned(),
        kind: kind.to_owned(),
        name: format!("Service {key}"),
        description: Some("Service description".to_owned()),
        capabilities: capabilities
            .iter()
            .map(|value| (*value).to_owned())
            .collect(),
    }
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn application_with_two_services_and_three_instances() {
    let pool = pool().await;
    let service_catalogue = ServicesService::new(pool.clone());
    let org = make_org();
    let application_id = create_application(&pool, &org).await;
    let homelab = create_installation(
        &pool,
        application_id,
        &org,
        HOMELAB,
        "https://app.example.test",
    )
    .await;
    let laboratory = create_installation(
        &pool,
        application_id,
        &org,
        LABORATORY,
        "https://lab.example.test",
    )
    .await;

    let api = service_catalogue
        .create_service(
            &org,
            &service(application_id, "api", "api", &["openapi", "health", "meta"]),
        )
        .await
        .expect("api service");
    assert!(!api.application_slug.is_empty());
    assert_eq!(api.kind, "api");
    assert_eq!(api.capabilities, vec!["health", "meta", "openapi"]);
    assert_eq!(api.revision, 1);
    let web = service_catalogue
        .create_service(
            &org,
            &service(application_id, "web", "web", &["health", "meta"]),
        )
        .await
        .expect("web service");

    let api_homelab = service_catalogue
        .create_instance(
            &org,
            &NewServiceInstance {
                service_id: api.id,
                installation_id: homelab,
                base_url: "https://app.example.test/api".to_owned(),
                status: None,
                version_detected: Some("1.0.0".to_owned()),
                labels: vec!["backend".to_owned()],
            },
        )
        .await
        .expect("api instance");
    assert_eq!(api_homelab.environment_key, "homelab");
    assert_eq!(api_homelab.application_id, application_id);
    assert_eq!(api_homelab.status, "active");
    let web_homelab = service_catalogue
        .create_instance(
            &org,
            &NewServiceInstance {
                service_id: web.id,
                installation_id: homelab,
                base_url: "https://app.example.test/".to_owned(),
                status: Some("active".to_owned()),
                version_detected: None,
                labels: vec![],
            },
        )
        .await
        .expect("web homelab");
    let web_lab = service_catalogue
        .create_instance(
            &org,
            &NewServiceInstance {
                service_id: web.id,
                installation_id: laboratory,
                base_url: "https://lab.example.test/".to_owned(),
                status: Some("retired".to_owned()),
                version_detected: Some("0.9.0".to_owned()),
                labels: vec!["frontend".to_owned()],
            },
        )
        .await
        .expect("web lab");
    assert_ne!(web_homelab.id, web_lab.id);

    let by_application = service_catalogue
        .list_services(
            &org,
            &ServiceFilter {
                application_id: Some(application_id),
                ..ServiceFilter::default()
            },
        )
        .await
        .expect("list services");
    assert_eq!(by_application.items.len(), 2);

    let api_only = service_catalogue
        .list_services(
            &org,
            &ServiceFilter {
                kind: Some("api".to_owned()),
                ..ServiceFilter::default()
            },
        )
        .await
        .expect("list api");
    assert_eq!(api_only.items.len(), 1);
    assert_eq!(api_only.items[0].id, api.id);
    let api_ids: Vec<Uuid> = api_only.items.iter().map(|item| item.id).collect();
    assert!(api_ids.contains(&api.id));

    let laboratory_services = service_catalogue
        .list_services(
            &org,
            &ServiceFilter {
                environment: Some("laboratory".to_owned()),
                ..ServiceFilter::default()
            },
        )
        .await
        .expect("list by environment");
    assert_eq!(laboratory_services.items.len(), 1);
    assert_eq!(laboratory_services.items[0].id, web.id);

    let instances = service_catalogue
        .list_instances(
            &org,
            &InstanceFilter {
                application_id: Some(application_id),
                ..InstanceFilter::default()
            },
        )
        .await
        .expect("list instances");
    assert_eq!(instances.items.len(), 3);

    let retired = service_catalogue
        .list_instances(
            &org,
            &InstanceFilter {
                status: Some("retired".to_owned()),
                ..InstanceFilter::default()
            },
        )
        .await
        .expect("retired instances");
    assert_eq!(retired.items.len(), 1);
    assert_eq!(retired.items[0].id, web_lab.id);

    let homelab_api = service_catalogue
        .list_instances(
            &org,
            &InstanceFilter {
                environment: Some("homelab".to_owned()),
                kind: Some("api".to_owned()),
                ..InstanceFilter::default()
            },
        )
        .await
        .expect("filtered instances");
    assert_eq!(homelab_api.items.len(), 1);
    assert_eq!(homelab_api.items[0].id, api_homelab.id);

    let page_one = service_catalogue
        .list_instances(
            &org,
            &InstanceFilter {
                service_id: Some(web.id),
                limit: Some(1),
                ..InstanceFilter::default()
            },
        )
        .await
        .expect("page one");
    let cursor = page_one.next_cursor.clone().expect("next cursor");
    let page_two = service_catalogue
        .list_instances(
            &org,
            &InstanceFilter {
                service_id: Some(web.id),
                limit: Some(1),
                cursor: Some(cursor),
                ..InstanceFilter::default()
            },
        )
        .await
        .expect("page two");
    assert_eq!(page_two.items.len(), 1);
    assert_ne!(page_one.items[0].id, page_two.items[0].id);

    let updated = service_catalogue
        .update_service(
            &org,
            api.id,
            api.revision,
            &UpdateService {
                capabilities: Some(vec!["catalog".to_owned()]),
                description: Some("Updated".to_owned()),
                ..UpdateService::default()
            },
        )
        .await
        .expect("update service");
    assert_eq!(updated.capabilities, vec!["catalog"]);
    assert_eq!(updated.revision, 2);
    let stale = service_catalogue
        .update_service(&org, api.id, api.revision, &UpdateService::default())
        .await
        .expect_err("stale revision");
    assert!(matches!(stale, ServicesError::PreconditionFailed));

    let updated_instance = service_catalogue
        .update_instance(
            &org,
            api_homelab.id,
            api_homelab.revision,
            &UpdateServiceInstance {
                status: Some("retired".to_owned()),
                ..UpdateServiceInstance::default()
            },
        )
        .await
        .expect("update instance");
    assert_eq!(updated_instance.status, "retired");
    assert_eq!(updated_instance.revision, 2);

    let deleted_instance = service_catalogue
        .delete_instance(&org, web_lab.id, web_lab.revision)
        .await;
    assert!(deleted_instance.is_ok());

    // Deleting a service cascades to its remaining instances.
    service_catalogue
        .delete_service(&org, web.id, web.revision)
        .await
        .expect("delete service");
    let remaining: i64 =
        sqlx::query_scalar("SELECT count(*) FROM service_instances WHERE service_id = $1")
            .bind(web.id)
            .fetch_one(&pool)
            .await
            .expect("remaining");
    assert_eq!(remaining, 0);
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn unknown_capability_and_duplicate_key_are_rejected() {
    let pool = pool().await;
    let service_catalogue = ServicesService::new(pool.clone());
    let org = make_org();
    let application_id = create_application(&pool, &org).await;
    let invalid = service_catalogue
        .create_service(
            &org,
            &service(
                application_id,
                "telemetry",
                "worker",
                &["health", "telemetry"],
            ),
        )
        .await
        .expect_err("unknown capability");
    assert!(matches!(
        invalid,
        ServicesError::Validation(errors) if errors.iter().any(|error| error.field == "capabilities")
    ));
    let created = service_catalogue
        .create_service(
            &org,
            &service(application_id, "worker", "worker", &["health"]),
        )
        .await
        .expect("created");
    let duplicate = service_catalogue
        .create_service(&org, &service(application_id, "worker", "api", &[]))
        .await
        .expect_err("duplicate key");
    assert!(matches!(duplicate, ServicesError::Conflict(_)));
    let invalid_kind = service_catalogue
        .create_service(&org, &service(application_id, "other", "database", &[]))
        .await
        .expect_err("invalid kind");
    assert!(matches!(
        invalid_kind,
        ServicesError::Validation(errors) if errors.iter().any(|error| error.field == "kind")
    ));
    let invalid_url = service_catalogue
        .create_instance(
            &org,
            &NewServiceInstance {
                service_id: created.id,
                installation_id: Uuid::now_v7(),
                base_url: "https://app.example.test/?token=1".to_owned(),
                status: None,
                version_detected: None,
                labels: vec![],
            },
        )
        .await
        .expect_err("invalid url");
    assert!(matches!(
        invalid_url,
        ServicesError::Validation(errors) if errors.iter().any(|error| error.field == "base_url")
    ));
    let db_invalid =
        sqlx::query("UPDATE services SET capabilities = '[\"unknown\"]'::jsonb WHERE id = $1")
            .bind(created.id)
            .execute(&pool)
            .await;
    assert!(
        db_invalid.is_err(),
        "database check must reject capabilities"
    );
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn services_and_instances_are_scoped_to_organization_and_application() {
    let pool = pool().await;
    let service_catalogue = ServicesService::new(pool.clone());
    let org = make_org();
    let other_org = make_org();
    let application_id = create_application(&pool, &org).await;
    let other_application = create_application(&pool, &org).await;
    let foreign_application = create_application(&pool, &other_org).await;
    let installation = create_installation(
        &pool,
        application_id,
        &org,
        HOMELAB,
        "https://app.example.test",
    )
    .await;
    let other_installation = create_installation(
        &pool,
        other_application,
        &org,
        HOMELAB,
        "https://other.example.test",
    )
    .await;
    let foreign_installation = create_installation(
        &pool,
        foreign_application,
        &other_org,
        HOMELAB,
        "https://foreign.example.test",
    )
    .await;

    let cross_org_service = service_catalogue
        .create_service(
            &org,
            &service(foreign_application, "api", "api", &["health"]),
        )
        .await
        .expect_err("foreign application");
    assert!(matches!(cross_org_service, ServicesError::NotFound));

    let created = service_catalogue
        .create_service(&org, &service(application_id, "api", "api", &["health"]))
        .await
        .expect("service");
    let foreign_read = service_catalogue
        .get_service(&other_org, created.id)
        .await
        .expect_err("foreign read");
    assert!(matches!(foreign_read, ServicesError::NotFound));

    let wrong_application = service_catalogue
        .create_instance(
            &org,
            &NewServiceInstance {
                service_id: created.id,
                installation_id: other_installation,
                base_url: "https://app.example.test/api".to_owned(),
                status: None,
                version_detected: None,
                labels: vec![],
            },
        )
        .await
        .expect_err("other application installation");
    assert!(matches!(
        wrong_application,
        ServicesError::Validation(errors) if errors.iter().any(|error| error.field == "installation_id")
    ));

    let foreign = service_catalogue
        .create_instance(
            &org,
            &NewServiceInstance {
                service_id: created.id,
                installation_id: foreign_installation,
                base_url: "https://app.example.test/api".to_owned(),
                status: None,
                version_detected: None,
                labels: vec![],
            },
        )
        .await
        .expect_err("foreign installation");
    assert!(matches!(foreign, ServicesError::NotFound));

    let instance = service_catalogue
        .create_instance(
            &org,
            &NewServiceInstance {
                service_id: created.id,
                installation_id: installation,
                base_url: "https://app.example.test/api".to_owned(),
                status: None,
                version_detected: None,
                labels: vec![],
            },
        )
        .await
        .expect("instance");
    let foreign_instance = service_catalogue
        .get_instance(&other_org, instance.id)
        .await
        .expect_err("foreign instance");
    assert!(matches!(foreign_instance, ServicesError::NotFound));
    let foreign_list = service_catalogue
        .list_services(&other_org, &ServiceFilter::default())
        .await
        .expect("foreign list");
    assert!(foreign_list.items.is_empty());

    // The database itself rejects an instance pointing to another application.
    let db_mismatch = sqlx::query(
        "INSERT INTO service_instances (id, service_id, installation_id, base_url)
         VALUES ($1, $2, $3, 'https://other.example.test/api')",
    )
    .bind(Uuid::now_v7())
    .bind(created.id)
    .bind(other_installation)
    .execute(&pool)
    .await;
    assert!(
        db_mismatch.is_err(),
        "database trigger must reject application mismatch"
    );
}
