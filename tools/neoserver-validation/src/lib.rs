//! Validation harness for NeoHub H7 against the NeoSDK NeoServer v1 client.
//!
//! The directory app persists its own data; H7 activity is read/acknowledged via
//! NeoServer with a delegated bearer token. This crate compiles the real
//! `neohub-core` secret type against `neosdk::neoserver`.

use std::sync::Arc;

use neohub_core::Secret;
use neosdk::neoserver::{
    BearerTokenSource, CursorPage, HttpClientConfig, HttpMethod, NeoServerClient, NeoServerConfig,
    PageRequest,
};
use neosdk::{SdkError, SecretString};
use serde::{Deserialize, Serialize};

/// Activity entry expected by the future NeoHub H7 feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityEntry {
    /// Entry identifier.
    pub id: String,
    /// Stable event action.
    pub action: String,
    /// Affected resource.
    #[serde(default)]
    pub target: Option<String>,
}

#[derive(Debug, Serialize)]
struct ActivityAck {
    acknowledged: bool,
}

struct HostTokenSource(Option<SecretString>);

impl BearerTokenSource for HostTokenSource {
    fn token(&self) -> Option<SecretString> {
        self.0.clone()
    }
}

/// NeoHub-side consumer for the NeoServer activity capability.
pub struct ActivityConsumer {
    client: NeoServerClient,
}

impl ActivityConsumer {
    /// Builds a NeoServer client using NeoHub's `Secret` redaction wrapper and a
    /// delegated access token.
    pub fn new(
        base_url: &str,
        token: &Secret,
        allow_loopback_http: bool,
    ) -> Result<Self, SdkError> {
        let token = if token.is_empty() {
            None
        } else {
            Some(SecretString::new(token.expose().to_owned()))
        };
        let config = NeoServerConfig::new(base_url)
            .with_http(HttpClientConfig {
                allow_loopback_http,
                user_agent_product: "neohub/0.2.1".to_owned(),
                ..HttpClientConfig::default()
            })
            .with_bearer(Arc::new(HostTokenSource(token)));
        Ok(Self {
            client: NeoServerClient::new(config)?,
        })
    }

    /// Underlying SDK client, exposed for diagnostics and tests.
    #[must_use]
    pub fn client(&self) -> &NeoServerClient {
        &self.client
    }

    /// Fetches one cursor page of activity after checking the capability.
    pub async fn fetch_activity(
        &self,
        cursor: Option<String>,
        limit: u32,
    ) -> Result<CursorPage<ActivityEntry>, SdkError> {
        self.client.require_capability("activity", 1).await?;
        self.client
            .get_page(
                "/h7/activity",
                &PageRequest {
                    cursor,
                    limit: Some(limit),
                },
            )
            .await
    }

    /// Acknowledges an activity entry using optimistic concurrency and a
    /// caller-provided idempotency key so retries are bounded and safe.
    pub async fn acknowledge_activity(
        &self,
        id: &str,
        etag: &str,
        idempotency_key: &str,
    ) -> Result<(), SdkError> {
        self.client
            .request(HttpMethod::Post, format!("/h7/activity/{id}/ack"))
            .if_match(etag)
            .idempotency_key(idempotency_key)
            .json(&ActivityAck { acknowledged: true })?
            .send()
            .await?;
        Ok(())
    }
}
