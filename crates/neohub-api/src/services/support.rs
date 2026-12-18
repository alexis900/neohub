//! Shared helpers for services HTTP handlers.

use neohub_directory::FieldError;
use neohub_services::ServicesError;

use crate::ApiError;

pub(crate) fn services_error(error: ServicesError) -> ApiError {
    match error {
        ServicesError::Database(error) => {
            tracing::error!(%error, "services database operation failed");
            ApiError::internal()
        }
        ServicesError::NotFound => ApiError::not_found(),
        ServicesError::Conflict(detail) => ApiError::conflict(detail),
        ServicesError::Validation(errors) => ApiError::validation(
            errors
                .into_iter()
                .map(|error| FieldError::new(error.field, error.message))
                .collect(),
        ),
        ServicesError::PreconditionFailed => ApiError::precondition_failed(),
    }
}
