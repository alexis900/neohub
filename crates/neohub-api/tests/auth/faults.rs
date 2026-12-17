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

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn cleanup_job_removes_expired_rows_and_keeps_active_sessions() {
    let pool = pool().await;
    let (op, issuer) = start_mock_op().await;
    let options = IdentityOptions {
        cleanup_interval: Duration::from_millis(20),
        ..default_options()
    };
    let state = identity_state(&pool, &issuer, PUBLIC_ISSUER, false, options);
    let app = router(state.clone());
    let flow = perform_login(&app, &op, &issuer, PUBLIC_ISSUER).await;
    let active_subject = op.lock().identity.subject.clone();
    let marker = uuid::Uuid::now_v7().simple().to_string();
    sqlx::query(
        "INSERT INTO login_requests (id, state, nonce, pkce_verifier_enc, return_to, expires_at)
         VALUES
            ($1, $2, 'nonce', $3, '/', now() + interval '1 hour'),
            ($4, $5, 'nonce', $3, '/', now() - interval '1 hour')",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(format!("cleanup-{marker}-active"))
    .bind(vec![1_u8, 2, 3])
    .bind(uuid::Uuid::now_v7())
    .bind(format!("cleanup-{marker}-expired"))
    .execute(&pool)
    .await
    .expect("login requests");
    let expired_id = uuid::Uuid::now_v7();
    let idle_expired_id = uuid::Uuid::now_v7();
    sqlx::query(
        "INSERT INTO hub_sessions
            (id, token_hash, csrf_hash, subject, organization_id, organization_slug,
             permissions, aal, amr, auth_time, nonce, sid, display_name, email,
             access_token_enc, refresh_token_enc, id_token_enc,
             access_expires_at, idle_expires_at, expires_at)
         VALUES
            ($1, $2, $3, 'cleanup-expired', 'org', 'homelab', '{}', 1, '{}', now(),
             'nonce', 'sid', NULL, NULL, $4, NULL, $4, now() - interval '2 hours',
             now() - interval '1 hour', now() - interval '1 hour'),
            ($5, $6, $7, 'cleanup-idle', 'org', 'homelab', '{}', 1, '{}', now(),
             'nonce', 'sid', NULL, NULL, $4, NULL, $4, now() + interval '1 hour',
             now() - interval '1 minute', now() + interval '12 hours')",
    )
    .bind(expired_id)
    .bind(uuid::Uuid::now_v7().as_bytes().to_vec())
    .bind(uuid::Uuid::now_v7().as_bytes().to_vec())
    .bind(vec![1_u8, 2, 3])
    .bind(idle_expired_id)
    .bind(uuid::Uuid::now_v7().as_bytes().to_vec())
    .bind(uuid::Uuid::now_v7().as_bytes().to_vec())
    .execute(&pool)
    .await
    .expect("sessions");

    let cleanup = state.identity().expect("identity").spawn_cleanup();
    tokio::time::sleep(Duration::from_millis(150)).await;
    cleanup.abort();

    let active_sessions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM hub_sessions WHERE subject = $1")
            .bind(&active_subject)
            .fetch_one(&pool)
            .await
            .expect("active sessions");
    assert_eq!(active_sessions, 1);
    let active_requests: i64 =
        sqlx::query_scalar("SELECT count(*) FROM login_requests WHERE state LIKE $1")
            .bind(format!("cleanup-{marker}-active"))
            .fetch_one(&pool)
            .await
            .expect("active login requests");
    assert_eq!(active_requests, 1);
    let expired_rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM hub_sessions WHERE id = ANY($1)
          AND subject IN ('cleanup-expired', 'cleanup-idle')",
    )
    .bind(vec![expired_id, idle_expired_id])
    .fetch_one(&pool)
    .await
    .expect("removed sessions");
    assert_eq!(expired_rows, 0);
    let expired_requests: i64 =
        sqlx::query_scalar("SELECT count(*) FROM login_requests WHERE state LIKE $1")
            .bind(format!("cleanup-{marker}-expired"))
            .fetch_one(&pool)
            .await
            .expect("removed login requests");
    assert_eq!(expired_requests, 0);

    let (status, _, _) = body_json(
        send(
            &app,
            session_request(&flow.cookie_header, "/v1/auth/session"),
        )
        .await,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}
