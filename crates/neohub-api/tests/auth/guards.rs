//! Role-by-permission guard and cross-organization integration tests.

use axum::Json;
use axum::Router;
use axum::extract::Path;
use axum::http::{Request, StatusCode, header};
use axum::routing::get;
use neohub_api::{ApiError, CurrentPrincipal, router, with_permission};
use neohub_identity::ALL_PERMISSIONS;
use serde_json::{Value, json};

use crate::support::*;

async fn protected_handler(CurrentPrincipal(principal): CurrentPrincipal) -> Json<Value> {
    Json(json!({
        "subject": principal.subject,
        "organization_id": principal.organization_id,
        "permissions": principal.permissions
    }))
}

async fn scoped_handler(
    Path(organization): Path<String>,
    CurrentPrincipal(principal): CurrentPrincipal,
) -> Result<Json<Value>, ApiError> {
    principal
        .ensure_organization(&organization)
        .map_err(|_| ApiError::not_found())?;
    Ok(Json(json!({
        "organization_id": principal.organization_id,
        "requested": organization
    })))
}

fn viewer_permissions() -> Vec<&'static str> {
    vec![
        "neohub.app.read",
        "neohub.service.read",
        "neohub.health.read",
        "neohub.integration.read",
        "neohub.activity.read",
    ]
}

fn operator_permissions() -> Vec<&'static str> {
    let mut permissions = viewer_permissions();
    permissions.extend([
        "neohub.app.manage",
        "neohub.service.manage",
        "neohub.health.manage",
        "neohub.integration.manage",
    ]);
    permissions
}

fn admin_permissions() -> Vec<&'static str> {
    let mut permissions = operator_permissions();
    permissions.extend(["neohub.settings.manage", "neohub.admin"]);
    permissions
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn role_by_permission_matrix_and_csrf_guard() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let state = identity_state(&pool, &issuer, PUBLIC_ISSUER, false, default_options());
    let app = router(state.clone());
    let roles: [(&str, Vec<&'static str>, Vec<&'static str>); 3] = [
        (
            "viewer",
            viewer_permissions(),
            vec![
                "neohub.app.manage",
                "neohub.service.manage",
                "neohub.health.manage",
                "neohub.integration.manage",
                "neohub.settings.manage",
                "neohub.admin",
            ],
        ),
        (
            "operator",
            operator_permissions(),
            vec!["neohub.settings.manage", "neohub.admin"],
        ),
        ("admin", admin_permissions(), Vec::new()),
    ];
    for (role, granted, denied) in roles {
        op.set_permissions(&granted);
        let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
        for permission in ALL_PERMISSIONS {
            let protected =
                Router::new().route("/protected", get(protected_handler).post(protected_handler));
            let guarded =
                with_permission(state.clone(), permission, protected).with_state(state.clone());
            let response = send(
                &guarded,
                Request::get("/protected")
                    .header(header::COOKIE, &flow.cookie_header)
                    .body(axum::body::Body::empty())
                    .expect("request"),
            )
            .await;
            let expected_allowed = !denied.contains(&permission);
            assert!(granted.contains(&permission) || !expected_allowed);
            if expected_allowed {
                assert_eq!(
                    response.status(),
                    StatusCode::OK,
                    "role {role} permission {permission}"
                );
            } else {
                let (status, _, body) = body_json(response).await;
                assert_eq!(
                    status,
                    StatusCode::FORBIDDEN,
                    "role {role} permission {permission}"
                );
                assert_eq!(body["type"], "urn:neohub:forbidden");
                assert_eq!(body["required_permission"], permission);
            }
        }
        // Unsafe mutation requires Origin and double-submit CSRF even when the
        // permission is granted.
        let protected =
            Router::new().route("/protected", get(protected_handler).post(protected_handler));
        let guarded =
            with_permission(state.clone(), "neohub.app.read", protected).with_state(state.clone());
        let no_csrf = Request::post("/protected")
            .header(header::COOKIE, &flow.cookie_header)
            .body(axum::body::Body::empty())
            .expect("request");
        let (status, _, body) = body_json(send(&guarded, no_csrf).await).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["type"], "urn:neohub:csrf");
        let with_csrf = Request::post("/protected")
            .header(header::COOKIE, &flow.cookie_header)
            .header(header::ORIGIN, PUBLIC_ISSUER)
            .header("x-csrf-token", &flow.csrf_token)
            .body(axum::body::Body::empty())
            .expect("request");
        let (status, _, _) = body_json(send(&guarded, with_csrf).await).await;
        assert_eq!(status, StatusCode::OK);
    }
    let no_session = Request::get("/protected")
        .body(axum::body::Body::empty())
        .expect("request");
    let protected = Router::new().route("/protected", get(protected_handler));
    let guarded = with_permission(state.clone(), "neohub.app.read", protected).with_state(state);
    let (status, _, body) = body_json(send(&guarded, no_session).await).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:unauthenticated");
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn cross_organization_scope_and_missing_guard_fail_closed() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let state = identity_state(&pool, &issuer, PUBLIC_ISSUER, false, default_options());
    let app = router(state.clone());
    op.set_identity("subject-scope", ORGANIZATION, ORG_A);
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;

    let scoped = Router::new().route("/scoped/{organization}", get(scoped_handler));
    let guarded =
        with_permission(state.clone(), "neohub.app.read", scoped).with_state(state.clone());
    let allowed = send(
        &guarded,
        session_request(
            &flow.cookie_header,
            &format!("/scoped/{ORG_A}?organization_id={ORG_B}"),
        ),
    )
    .await;
    let (status, _, body) = body_json(allowed).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["organization_id"], ORG_A);
    assert_eq!(body["requested"], ORG_A);

    let denied = send(
        &guarded,
        session_request(&flow.cookie_header, &format!("/scoped/{ORG_B}")),
    )
    .await;
    let (status, _, body) = body_json(denied).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["type"], "urn:neohub:not-found");

    // A route without the permission guard does not receive a Principal and
    // fails closed instead of trusting the raw session cookie.
    let unprotected = Router::new()
        .route("/protected", get(protected_handler))
        .with_state(state);
    let response = send(
        &unprotected,
        session_request(&flow.cookie_header, "/protected"),
    )
    .await;
    let (status, _, body) = body_json(response).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:unauthenticated");
}
