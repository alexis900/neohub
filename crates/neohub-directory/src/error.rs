//! Directory errors and field validation failures.

use serde::Serialize;
use thiserror::Error;

/// A validation failure for one request field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldError {
    /// Field name; never contains the rejected value.
    pub field: &'static str,
    /// Human-readable reason.
    pub message: &'static str,
}

impl FieldError {
    /// Builds a field error.
    #[must_use]
    pub const fn new(field: &'static str, message: &'static str) -> Self {
        Self { field, message }
    }
}

/// Directory domain failure.
#[derive(Debug, Error)]
pub enum DirectoryError {
    /// Database operation failed.
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    /// Resource does not exist in the caller organization.
    #[error("not found")]
    NotFound,
    /// Conflict with an existing resource or dependency.
    #[error("conflict: {0}")]
    Conflict(&'static str),
    /// Request validation failed.
    #[error("validation failed")]
    Validation(Vec<FieldError>),
    /// `If-Match` revision does not match the stored resource.
    #[error("precondition failed")]
    PreconditionFailed,
    /// Operation requires fresh step-up authentication.
    #[error("step-up required")]
    StepUpRequired,
}

impl DirectoryError {
    /// Builds a single-field validation error.
    #[must_use]
    pub fn field(field: &'static str, message: &'static str) -> Self {
        Self::Validation(vec![FieldError::new(field, message)])
    }
}
