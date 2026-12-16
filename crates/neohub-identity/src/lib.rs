//! Identity relying party, opaque sessions, CSRF and authorization guards.
//!
//! NeoID is the only identity provider. This crate keeps OIDC tokens encrypted
//! in PostgreSQL, exposes only an opaque cookie to the browser and derives the
//! caller's organization and permissions from the server-side session.

pub mod crypto;
pub mod oidc;
pub mod permissions;
mod service;

pub use permissions::{
    ACTIVITY_READ, ADMIN, ALL_PERMISSIONS, APP_MANAGE, APP_READ, HEALTH_MANAGE, HEALTH_READ,
    INTEGRATION_MANAGE, INTEGRATION_READ, OutOfScope, Principal, SERVICE_MANAGE, SERVICE_READ,
    SETTINGS_MANAGE,
};
pub use service::{
    CSRF_HEADER, IdentityConfig, IdentityError, IdentityOptions, IdentityService, LoginResult,
    LoginStart, LogoutResult, ValidatedSession, cookie_value, sanitize_return_to,
};
