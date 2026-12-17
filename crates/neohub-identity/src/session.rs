//! Session loading, revalidation, refresh rotation and logout.

use neosdk::SecretString;
use neosdk::session::hash_token;
use sqlx::Row as _;
use uuid::Uuid;

use crate::error::{CleanupReport, IdentityError, LogoutResult, ValidatedSession};
use crate::permissions::Principal;
use crate::service::{IdentityService, is_revoked, map_userinfo_error};

impl IdentityService {
    /// Loads and validates a session, revalidating with UserInfo when due and
    /// rotating the refresh token when the access token is close to expiry.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError::Unauthenticated`] when the cookie is unknown,
    /// [`IdentityError::SessionExpired`] when the session is expired, revoked or
    /// rejected by NeoID, [`IdentityError::ProviderUnavailable`] when UserInfo
    /// cannot be reached, and database errors.
    pub async fn load_session(&self, token: &str) -> Result<ValidatedSession, IdentityError> {
        let hash = hash_token(token);
        let row = sqlx::query(
            "SELECT id, subject, organization_id, organization_slug, permissions, aal, amr,
                    EXTRACT(EPOCH FROM auth_time)::bigint AS auth_time,
                    nonce, sid, display_name, email, csrf_hash,
                    access_token_enc, refresh_token_enc, id_token_enc,
                    revoked_at IS NOT NULL AS revoked,
                    idle_expires_at <= now() AS idle_expired,
                    expires_at <= now() AS expired,
                    revalidated_at < now() - make_interval(secs => $2) AS needs_revalidate,
                    access_expires_at <= now() + make_interval(secs => $3) AS needs_refresh
               FROM hub_sessions
              WHERE token_hash = $1",
        )
        .bind(hash.as_slice())
        .bind(self.options.revalidate_after.as_secs_f64())
        .bind(self.options.refresh_skew.as_secs_f64())
        .fetch_optional(&self.pool)
        .await?
        .ok_or(IdentityError::Unauthenticated)?;

        let id: Uuid = row.try_get("id")?;
        if row.try_get::<bool, _>("revoked")?
            || row.try_get::<bool, _>("idle_expired")?
            || row.try_get::<bool, _>("expired")?
        {
            return Err(IdentityError::SessionExpired);
        }
        let subject: String = row.try_get("subject")?;
        let organization_id: String = row.try_get("organization_id")?;
        let organization_slug: String = row.try_get("organization_slug")?;
        let mut permissions: Vec<String> = row.try_get("permissions")?;
        let mut aal: i16 = row.try_get("aal")?;
        let mut amr: Vec<String> = row.try_get("amr")?;
        let mut auth_time: i64 = row.try_get("auth_time")?;
        let nonce: String = row.try_get("nonce")?;
        let mut sid: Option<String> = row.try_get("sid")?;
        let mut display_name: Option<String> = row.try_get("display_name")?;
        let mut email: Option<String> = row.try_get("email")?;
        let csrf_hash_vec: Vec<u8> = row.try_get("csrf_hash")?;
        let csrf_hash: [u8; 32] = csrf_hash_vec
            .try_into()
            .map_err(|_| IdentityError::Crypto)?;
        let mut access_enc: Vec<u8> = row.try_get("access_token_enc")?;
        let mut refresh_enc: Option<Vec<u8>> = row.try_get("refresh_token_enc")?;
        let mut id_enc: Vec<u8> = row.try_get("id_token_enc")?;
        let needs_revalidate: bool = row.try_get("needs_revalidate")?;
        let needs_refresh: bool = row.try_get("needs_refresh")?;

        let mut token_changed = false;
        let mut access_ttl = 0.0_f64;

        if needs_refresh {
            let Some(encrypted_refresh) = refresh_enc.as_deref() else {
                self.revoke_session(id).await?;
                return Err(IdentityError::SessionExpired);
            };
            let refresh = match self.cipher.open(id.as_bytes(), encrypted_refresh) {
                Ok(secret) => secret,
                Err(_) => {
                    self.revoke_session(id).await?;
                    return Err(IdentityError::SessionExpired);
                }
            };
            let client = self.client().await?;
            let nonce_secret = SecretString::new(nonce.clone());
            let login = match client.refresh(&refresh, Some(&nonce_secret)).await {
                Ok(login) => login,
                Err(_) => {
                    self.revoke_session(id).await?;
                    return Err(IdentityError::SessionExpired);
                }
            };
            let identity = &login.identity;
            if identity.subject.as_str() != subject
                || identity.organization.id.to_string() != organization_id
                || identity.organization.slug != organization_slug
            {
                self.revoke_session(id).await?;
                return Err(IdentityError::SessionExpired);
            }
            permissions = identity.permissions.iter().map(str::to_owned).collect();
            aal = identity.assurance.aal;
            amr.clone_from(&identity.assurance.amr);
            if let Some(value) = identity.assurance.auth_time {
                auth_time = value;
            }
            if identity.provider_session_id.is_some() {
                sid.clone_from(&identity.provider_session_id);
            }
            display_name = identity.profile.name.clone().or(display_name);
            email = identity.profile.email.clone().or(email);
            access_enc = self
                .cipher
                .seal(id.as_bytes(), &login.tokens.access_token)
                .map_err(|_| IdentityError::Crypto)?;
            if let Some(rotated) = login.tokens.refresh_token.as_ref() {
                refresh_enc = Some(
                    self.cipher
                        .seal(id.as_bytes(), rotated)
                        .map_err(|_| IdentityError::Crypto)?,
                );
            }
            if let Some(id_token) = login.tokens.id_token.as_ref() {
                id_enc = self
                    .cipher
                    .seal(id.as_bytes(), id_token)
                    .map_err(|_| IdentityError::Crypto)?;
            }
            access_ttl = login.tokens.expires_in.as_secs_f64();
            token_changed = true;
        } else if needs_revalidate {
            let access = self
                .cipher
                .open(id.as_bytes(), &access_enc)
                .map_err(|_| IdentityError::Crypto)?;
            let client = self.client().await?;
            match client.userinfo(&access).await {
                Ok(identity) => {
                    if identity.subject.as_str() != subject
                        || identity.organization.id.to_string() != organization_id
                        || identity.organization.slug != organization_slug
                    {
                        self.revoke_session(id).await?;
                        return Err(IdentityError::SessionExpired);
                    }
                    permissions = identity.permissions.iter().map(str::to_owned).collect();
                    display_name = identity.profile.name.or(display_name);
                    email = identity.profile.email.or(email);
                }
                Err(error) if is_revoked(&error) => {
                    self.revoke_session(id).await?;
                    return Err(IdentityError::SessionExpired);
                }
                Err(error) => return Err(map_userinfo_error(error)),
            }
        }

        if token_changed {
            sqlx::query(
                "UPDATE hub_sessions
                    SET permissions = $2, aal = $3, amr = $4,
                        auth_time = to_timestamp($5), sid = $6,
                        display_name = $7, email = $8,
                        access_token_enc = $9, refresh_token_enc = $10,
                        id_token_enc = $11,
                        access_expires_at = now() + make_interval(secs => $12),
                        revalidated_at = now(),
                        idle_expires_at = LEAST(expires_at,
                            now() + make_interval(secs => $13))
                  WHERE id = $1 AND revoked_at IS NULL",
            )
            .bind(id)
            .bind(&permissions)
            .bind(aal)
            .bind(&amr)
            .bind(auth_time)
            .bind(&sid)
            .bind(&display_name)
            .bind(&email)
            .bind(&access_enc)
            .bind(&refresh_enc)
            .bind(&id_enc)
            .bind(access_ttl)
            .bind(self.options.idle_timeout.as_secs_f64())
            .execute(&self.pool)
            .await?;
        } else if needs_revalidate {
            sqlx::query(
                "UPDATE hub_sessions
                    SET permissions = $2, display_name = $3, email = $4,
                        revalidated_at = now(),
                        idle_expires_at = LEAST(expires_at,
                            now() + make_interval(secs => $5))
                  WHERE id = $1 AND revoked_at IS NULL",
            )
            .bind(id)
            .bind(&permissions)
            .bind(&display_name)
            .bind(&email)
            .bind(self.options.idle_timeout.as_secs_f64())
            .execute(&self.pool)
            .await?;
        } else {
            sqlx::query(
                "UPDATE hub_sessions
                    SET idle_expires_at = LEAST(expires_at,
                        now() + make_interval(secs => $2))
                  WHERE id = $1 AND revoked_at IS NULL",
            )
            .bind(id)
            .bind(self.options.idle_timeout.as_secs_f64())
            .execute(&self.pool)
            .await?;
        }

        let principal = Principal {
            subject,
            organization_id,
            organization_slug,
            permissions,
            aal,
            amr,
            auth_time,
        };
        Ok(ValidatedSession {
            id,
            principal,
            csrf_hash,
            display_name,
            email,
        })
    }

    /// Revokes the remote refresh token, revokes the local session and builds
    /// the RP-initiated logout redirect.
    ///
    /// # Errors
    ///
    /// Returns [`IdentityError::Unauthenticated`] when the session does not
    /// exist, [`IdentityError::SessionExpired`] when it was already revoked, or
    /// a database error.
    pub async fn logout(&self, token: &str) -> Result<LogoutResult, IdentityError> {
        let hash = hash_token(token);
        let row = sqlx::query(
            "SELECT id, refresh_token_enc, id_token_enc, revoked_at IS NOT NULL AS revoked
               FROM hub_sessions WHERE token_hash = $1",
        )
        .bind(hash.as_slice())
        .fetch_optional(&self.pool)
        .await?
        .ok_or(IdentityError::Unauthenticated)?;
        let id: Uuid = row.try_get("id")?;
        if row.try_get::<bool, _>("revoked")? {
            return Err(IdentityError::SessionExpired);
        }
        let refresh_enc: Option<Vec<u8>> = row.try_get("refresh_token_enc")?;
        let id_enc: Vec<u8> = row.try_get("id_token_enc")?;
        let client = self.client().await;
        if let Some(encrypted) = refresh_enc {
            match self.cipher.open(id.as_bytes(), &encrypted) {
                Ok(refresh) => {
                    if let Ok(client) = &client
                        && let Err(error) = client.revoke_refresh(&refresh).await
                    {
                        tracing::warn!(%error, "cannot revoke refresh token at NeoID");
                    }
                }
                Err(_) => tracing::warn!("cannot decrypt refresh token for revocation"),
            }
        }
        let redirect_url = self
            .cipher
            .open(id.as_bytes(), &id_enc)
            .ok()
            .and_then(|id_token| {
                let client = client.ok()?;
                client
                    .end_session_url(id_token.expose_secret())
                    .ok()
                    .map(|url| url.to_string())
            });
        sqlx::query(
            "UPDATE hub_sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(LogoutResult { redirect_url })
    }

    pub(crate) async fn revoke_session(&self, id: Uuid) -> Result<(), IdentityError> {
        sqlx::query(
            "UPDATE hub_sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL",
        )
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Removes expired sessions and expired login requests.
    ///
    /// Active sessions, revoked-but-unexpired sessions (which still answer
    /// `session-expired` until they lapse) and unexpired login requests are
    /// never touched.
    ///
    /// # Errors
    ///
    /// Returns a database error when the cleanup cannot run.
    pub async fn purge_expired(&self) -> Result<CleanupReport, IdentityError> {
        let sessions = sqlx::query(
            "DELETE FROM hub_sessions
              WHERE expires_at <= now()
                 OR idle_expires_at <= now()",
        )
        .execute(&self.pool)
        .await?
        .rows_affected();
        let login_requests = sqlx::query("DELETE FROM login_requests WHERE expires_at <= now()")
            .execute(&self.pool)
            .await?
            .rows_affected();
        Ok(CleanupReport {
            sessions,
            login_requests,
        })
    }

    /// Spawns the periodic cleanup job using the configured interval.
    ///
    /// The job runs until the returned handle is aborted or the runtime shuts
    /// down; individual failures are logged and retried on the next tick.
    #[must_use]
    pub fn spawn_cleanup(&self) -> tokio::task::JoinHandle<()> {
        let service = self.clone();
        let period = self
            .options
            .cleanup_interval
            .max(std::time::Duration::from_millis(1));
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(period).await;
                match service.purge_expired().await {
                    Ok(report) if report.sessions > 0 || report.login_requests > 0 => {
                        tracing::debug!(
                            sessions = report.sessions,
                            login_requests = report.login_requests,
                            "purged expired identity rows"
                        );
                    }
                    Ok(_) => {}
                    Err(error) => tracing::warn!(%error, "identity cleanup failed"),
                }
            }
        })
    }
}
