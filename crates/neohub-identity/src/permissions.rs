//! Application permissions and the authenticated principal.

use serde::Serialize;

/// Permission to read the application catalogue.
pub const APP_READ: &str = "neohub.app.read";
/// Permission to manage applications and releases.
pub const APP_MANAGE: &str = "neohub.app.manage";
/// Permission to read services and instances.
pub const SERVICE_READ: &str = "neohub.service.read";
/// Permission to manage services and instances.
pub const SERVICE_MANAGE: &str = "neohub.service.manage";
/// Permission to read health state.
pub const HEALTH_READ: &str = "neohub.health.read";
/// Permission to manage probes and health settings.
pub const HEALTH_MANAGE: &str = "neohub.health.manage";
/// Permission to read integrations.
pub const INTEGRATION_READ: &str = "neohub.integration.read";
/// Permission to manage integrations and secrets.
pub const INTEGRATION_MANAGE: &str = "neohub.integration.manage";
/// Permission to read activity and audit.
pub const ACTIVITY_READ: &str = "neohub.activity.read";
/// Permission to change instance settings.
pub const SETTINGS_MANAGE: &str = "neohub.settings.manage";
/// Full application administration.
pub const ADMIN: &str = "neohub.admin";

/// Frozen catalogue of permissions declared to NeoID.
pub const ALL_PERMISSIONS: [&str; 11] = [
    APP_READ,
    APP_MANAGE,
    SERVICE_READ,
    SERVICE_MANAGE,
    HEALTH_READ,
    HEALTH_MANAGE,
    INTEGRATION_READ,
    INTEGRATION_MANAGE,
    ACTIVITY_READ,
    SETTINGS_MANAGE,
    ADMIN,
];

/// Authenticated caller derived exclusively from the server-side session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Principal {
    /// Subject identifier from NeoID.
    pub subject: String,
    /// Organization identifier from the session; never from the request.
    pub organization_id: String,
    /// Organization slug from the session.
    pub organization_slug: String,
    /// Effective permissions granted by NeoID.
    pub permissions: Vec<String>,
    /// Authentication assurance level.
    pub aal: i16,
    /// Authentication methods.
    pub amr: Vec<String>,
    /// Unix timestamp of the original authentication.
    pub auth_time: i64,
}

/// Maps a NeoSDK NeoID identity into NeoHub's principal snapshot.
pub(crate) fn principal_from_identity(
    identity: &neosdk::neoid::NeoIdIdentity,
    auth_time: i64,
) -> Principal {
    Principal {
        subject: identity.subject.as_str().to_owned(),
        organization_id: identity.organization.id.to_string(),
        organization_slug: identity.organization.slug.clone(),
        permissions: identity.permissions.iter().map(str::to_owned).collect(),
        aal: identity.assurance.aal,
        amr: identity.assurance.amr.clone(),
        auth_time,
    }
}

impl Principal {
    /// Checks whether the principal carries the exact permission.
    #[must_use]
    pub fn has_permission(&self, permission: &str) -> bool {
        self.permissions.iter().any(|granted| granted == permission)
    }
}

/// The caller's session belongs to a different organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("resource is not in the session organization")]
pub struct OutOfScope;

impl Principal {
    /// Verifies that a resource belongs to the session organization.
    ///
    /// Callers map [`OutOfScope`] to a uniform 404 so other organizations'
    /// resources are not revealed.
    pub fn ensure_organization(&self, organization_id: &str) -> Result<(), OutOfScope> {
        if self.organization_id == organization_id {
            Ok(())
        } else {
            Err(OutOfScope)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ALL_PERMISSIONS, Principal};

    fn principal(permissions: &[&str]) -> Principal {
        Principal {
            subject: "subject".to_owned(),
            organization_id: "org-a".to_owned(),
            organization_slug: "a".to_owned(),
            permissions: permissions
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            aal: 2,
            amr: vec!["pwd".to_owned()],
            auth_time: 0,
        }
    }

    #[test]
    fn permission_catalogue_is_unique_and_prefixed() {
        for permission in ALL_PERMISSIONS {
            assert!(permission.starts_with("neohub."));
            assert_eq!(
                ALL_PERMISSIONS
                    .iter()
                    .filter(|candidate| **candidate == permission)
                    .count(),
                1
            );
        }
    }

    #[test]
    fn organization_scope_comes_from_the_principal() {
        let caller = principal(&["neohub.app.read"]);
        assert!(caller.ensure_organization("org-a").is_ok());
        assert!(caller.ensure_organization("org-b").is_err());
        assert!(caller.has_permission("neohub.app.read"));
        assert!(!caller.has_permission("neohub.app.manage"));
    }
}
