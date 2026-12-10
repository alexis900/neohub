//! Append-only audit log with a SHA-256 hash chain.

use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row as _};
use uuid::Uuid;

/// Outcome of an audited action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditResult {
    /// The action was allowed.
    Allowed,
    /// The action was denied.
    Denied,
}

impl AuditResult {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Allowed => "allowed",
            Self::Denied => "denied",
        }
    }
}

/// Event to append to the log.
#[derive(Debug)]
pub struct NewEvent<'a> {
    /// Identity that performed the action, when known.
    pub actor: Option<&'a str>,
    /// Stable action key.
    pub action: &'a str,
    /// Affected resource.
    pub target: Option<&'a str>,
    /// Outcome.
    pub result: AuditResult,
    /// Request correlation id.
    pub request_id: Option<&'a str>,
    /// Extra structured data. Never include secrets or unnecessary PII.
    pub metadata: serde_json::Value,
}

/// Result of verifying the chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyReport {
    /// Number of events checked.
    pub events: u64,
    /// Whether every hash and link matches.
    pub valid: bool,
    /// First event that failed, when any.
    pub first_invalid: Option<Uuid>,
}

/// Append-only audit log.
#[derive(Clone)]
pub struct AuditLog {
    pool: PgPool,
}

impl AuditLog {
    /// Builds a log over the given pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Appends an event and advances the chain head atomically.
    ///
    /// # Errors
    ///
    /// Returns the database error when the transaction fails.
    pub async fn record(&self, event: NewEvent<'_>) -> Result<(), sqlx::Error> {
        let mut transaction = self.pool.begin().await?;
        let previous: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT hash FROM audit_chain_head WHERE id FOR UPDATE")
                .fetch_one(&mut *transaction)
                .await?;
        let id = Uuid::now_v7();
        let metadata_text = serde_json::to_string(&event.metadata).unwrap_or_else(|_| "{}".into());
        let parts = [
            id.to_string(),
            event.action.to_owned(),
            event.target.unwrap_or_default().to_owned(),
            event.result.as_str().to_owned(),
            event.actor.unwrap_or_default().to_owned(),
            event.request_id.unwrap_or_default().to_owned(),
            metadata_text.clone(),
        ];
        let hash = digest(previous.as_deref(), &parts);
        sqlx::query(
            "INSERT INTO audit_events
                (id, actor, action, target, result, request_id, metadata, metadata_text,
                 hash, prev_hash)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(id)
        .bind(event.actor)
        .bind(event.action)
        .bind(event.target)
        .bind(event.result.as_str())
        .bind(event.request_id)
        .bind(&event.metadata)
        .bind(&metadata_text)
        .bind(hash.to_vec())
        .bind(previous)
        .execute(&mut *transaction)
        .await?;
        sqlx::query("UPDATE audit_chain_head SET hash = $1 WHERE id")
            .bind(hash.to_vec())
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        Ok(())
    }

    /// Recomputes the chain and reports the first mismatch.
    ///
    /// # Errors
    ///
    /// Returns the database error when the query fails.
    pub async fn verify(&self) -> Result<VerifyReport, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT id, actor, action, target, result, request_id, metadata_text, hash, prev_hash
               FROM audit_events
              ORDER BY at, id",
        )
        .fetch_all(&self.pool)
        .await?;
        let mut previous: Option<Vec<u8>> = None;
        let mut events = 0_u64;
        for row in rows {
            events += 1;
            let id: Uuid = row.try_get("id")?;
            let parts = [
                id.to_string(),
                row.try_get::<String, _>("action")?,
                row.try_get::<Option<String>, _>("target")?
                    .unwrap_or_default(),
                row.try_get::<String, _>("result")?,
                row.try_get::<Option<String>, _>("actor")?
                    .unwrap_or_default(),
                row.try_get::<Option<String>, _>("request_id")?
                    .unwrap_or_default(),
                row.try_get::<String, _>("metadata_text")?,
            ];
            let expected = digest(previous.as_deref(), &parts);
            let stored: Vec<u8> = row.try_get("hash")?;
            let stored_prev: Option<Vec<u8>> = row.try_get("prev_hash")?;
            if stored != expected || stored_prev != previous {
                return Ok(VerifyReport {
                    events,
                    valid: false,
                    first_invalid: Some(id),
                });
            }
            previous = Some(stored);
        }
        Ok(VerifyReport {
            events,
            valid: true,
            first_invalid: None,
        })
    }
}

/// Hashes length-prefixed parts so concatenation is unambiguous.
fn digest(previous: Option<&[u8]>, parts: &[String]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    if let Some(previous) = previous {
        hasher.update(previous);
    }
    for part in parts {
        hasher.update(u64::try_from(part.len()).unwrap_or(u64::MAX).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::{AuditResult, digest};

    #[test]
    fn result_names_are_stable() {
        assert_eq!(AuditResult::Allowed.as_str(), "allowed");
        assert_eq!(AuditResult::Denied.as_str(), "denied");
    }

    #[test]
    fn digest_is_deterministic_and_order_sensitive() {
        let first = digest(None, &["a".into(), "b".into()]);
        let second = digest(None, &["a".to_owned(), "b".to_owned()]);
        assert_eq!(first, second);
        assert_ne!(first, digest(None, &["ab".into(), String::new()]));
        assert_ne!(first, digest(Some(&first), &["a".into(), "b".into()]));
    }
}
