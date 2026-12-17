//! NeoHub identity orchestration on top of NeoSDK.
//!
//! NeoID is the only identity provider. NeoSDK provides OIDC/OAuth 2.0,
//! session primitives, cookies, CSRF and token encryption. This crate owns
//! NeoHub's login request/session tables and revalidation policy.

mod config;
mod error;
mod permissions;
mod service;
mod session;

pub use config::{IdentityConfig, IdentityOptions, sanitize_return_to};
pub use error::{
    CleanupReport, IdentityError, LoginResult, LoginStart, LogoutResult, ValidatedSession,
};
pub use neosdk::session::{CSRF_HEADER, cookie_value};
pub use permissions::{
    ACTIVITY_READ, ADMIN, ALL_PERMISSIONS, APP_MANAGE, APP_READ, HEALTH_MANAGE, HEALTH_READ,
    INTEGRATION_MANAGE, INTEGRATION_READ, OutOfScope, Principal, SERVICE_MANAGE, SERVICE_READ,
    SETTINGS_MANAGE,
};
pub use service::IdentityService;
