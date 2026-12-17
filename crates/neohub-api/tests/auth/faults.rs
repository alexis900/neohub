//! ID token fault, JWKS, revalidation and refresh integration tests.

use std::time::Duration;

use axum::http::{StatusCode, header};
use neohub_api::router;
use neohub_identity::{ALL_PERMISSIONS, IdentityOptions};
use serde_json::json;

use crate::support::*;

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn id_token_faults_are_rejected() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));
    let faults = [
        IdTokenFault::WrongNonce,
        IdTokenFault::WrongAudience,
        IdTokenFault::WrongIssuer,
        IdTokenFault::BadSignature,
        IdTokenFault::Hs256,
        IdTokenFault::Expired,
        IdTokenFault::UnknownKid,
    ];
    for fault in faults {
        op.set_fault(Some(fault));
        let location = start_login(&app, "").await;
        let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
        let (status, headers, body) = body_json(response).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "fault {fault:?}");
        assert_eq!(
            body["type"], "urn:neohub:authentication-failed",
            "fault {fault:?}"
        );
        assert!(!headers.get_all(header::SET_COOKIE).iter().any(|value| {
            value
                .to_str()
                .is_ok_and(|cookie| cookie.contains("neohub_session="))
        }));
    }
    op.set_fault(None);
    let location = start_login(&app, "").await;
    let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn jwks_cache_refreshes_on_unknown_kid() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        default_options(),
    ));
    let location = start_login(&app, "").await;
    let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let first_fetches = op.jwks_fetches();
    assert!(first_fetches >= 1);

    op.set_active_kid("kid-2");
    let location = start_login(&app, "").await;
    let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert!(op.jwks_fetches() > first_fetches);

    let before = op.jwks_fetches();
    op.set_fault(Some(IdTokenFault::UnknownKid));
    let location = start_login(&app, "").await;
    let response = login_to(&app, &op, &location, &issuer, PUBLIC_ISSUER).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    // The forced refresh for kid-2 already consumed the single unknown-kid
    // refresh window; another unknown kid is rejected without hammering JWKS.
    assert_eq!(op.jwks_fetches(), before);
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn revoked_session_fails_on_revalidation_and_identity_change_revokes() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let options = IdentityOptions {
        revalidate_after: Duration::ZERO,
        ..IdentityOptions::default()
    };
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        options,
    ));
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
    let subject = op.lock().identity.subject.clone();

    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    op.revoke_last_access();
    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:session-expired");
    let revoked: bool = sqlx::query_scalar(
        "SELECT revoked_at IS NOT NULL FROM hub_sessions
          WHERE subject = $1 ORDER BY issued_at DESC LIMIT 1",
    )
    .bind(&subject)
    .fetch_one(&pool)
    .await
    .expect("session row");
    assert!(revoked);
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Changing sub or org in UserInfo revokes the local session.
    op.set_identity("other-subject", ORGANIZATION, ORG_ID);
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut changed = json!({
        "sub": "different-subject",
        "org": ORGANIZATION,
        "org_id": ORG_ID,
        "permissions": ALL_PERMISSIONS
    });
    op.set_userinfo_override(Some(changed.clone()));
    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:session-expired");
    op.set_userinfo_override(None);
    op.set_identity("fresh-subject", ORGANIZATION, ORG_ID);
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    changed["sub"] = json!("fresh-subject");
    changed["org"] = json!("other-org");
    op.set_userinfo_override(Some(changed));
    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:session-expired");
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn refresh_tokens_rotate_and_failures_revoke_the_session() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let options = IdentityOptions {
        revalidate_after: Duration::ZERO,
        refresh_skew: Duration::from_secs(3600),
        ..IdentityOptions::default()
    };
    let app = router(identity_state(
        &pool,
        &issuer,
        PUBLIC_ISSUER,
        false,
        options,
    ));
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
    let subject = op.lock().identity.subject.clone();
    let initial_refresh = op.last_refresh();

    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let requests = op.refresh_requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0], initial_refresh);
    let rotated_refresh = op.last_refresh();
    assert_ne!(rotated_refresh, initial_refresh);
    let stored: Vec<u8> = sqlx::query_scalar(
        "SELECT refresh_token_enc FROM hub_sessions
          WHERE subject = $1 ORDER BY issued_at DESC LIMIT 1",
    )
    .bind(&subject)
    .fetch_one(&pool)
    .await
    .expect("encrypted refresh");
    assert!(
        !stored
            .windows(rotated_refresh.len())
            .any(|window| window == rotated_refresh.as_bytes())
    );
    assert!(
        !stored
            .windows(initial_refresh.len())
            .any(|window| window == initial_refresh.as_bytes())
    );

    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let requests = op.refresh_requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1], rotated_refresh);

    op.set_fail_refresh(true);
    let (status, _, body) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["type"], "urn:neohub:session-expired");
    let revoked: bool = sqlx::query_scalar(
        "SELECT revoked_at IS NOT NULL FROM hub_sessions
          WHERE subject = $1 ORDER BY issued_at DESC LIMIT 1",
    )
    .bind(&subject)
    .fetch_one(&pool)
    .await
    .expect("session row");
    assert!(revoked);
}
