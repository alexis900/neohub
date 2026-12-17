//! Input validation and normalization for the directory.

use std::collections::BTreeSet;

use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use url::Url;

use crate::error::{DirectoryError, FieldError};
use crate::model::{ApplicationStatus, InstallationStatus};

const RESERVED_SLUGS: [&str; 12] = [
    "admin",
    "api",
    "applications",
    "auth",
    "catalog",
    "environments",
    "health",
    "healthz",
    "metrics",
    "openapi",
    "readyz",
    "settings",
];

const MAX_LABELS: usize = 20;

fn is_slug(value: &str) -> bool {
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_lowercase() || value.len() > 63 {
        return false;
    }
    bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn is_neoid_slug(value: &str) -> bool {
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_lowercase() || value.len() > 63 {
        return false;
    }
    bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

/// Validates an application slug and rejects reserved names.
///
/// # Errors
///
/// Returns [`DirectoryError::Validation`] when the slug is invalid or reserved.
pub fn validate_slug(value: &str) -> Result<String, DirectoryError> {
    let trimmed = value.trim();
    if !is_slug(trimmed) {
        return Err(DirectoryError::field(
            "slug",
            "must match ^[a-z][a-z0-9-]{0,62}$",
        ));
    }
    if RESERVED_SLUGS.contains(&trimmed) {
        return Err(DirectoryError::field("slug", "is reserved"));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn normalize_text(
    field: &'static str,
    value: &str,
    max_chars: usize,
    required: bool,
) -> Result<String, FieldError> {
    let trimmed = value.trim();
    if required && trimmed.is_empty() {
        return Err(FieldError::new(field, "must not be empty"));
    }
    if trimmed.chars().count() > max_chars {
        return Err(FieldError::new(field, "is too long"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(FieldError::new(
            field,
            "must not contain control characters",
        ));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn normalize_optional_text(
    field: &'static str,
    value: Option<&str>,
    max_chars: usize,
) -> Result<Option<String>, FieldError> {
    let Some(raw) = value else { return Ok(None) };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max_chars {
        return Err(FieldError::new(field, "is too long"));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(FieldError::new(
            field,
            "must not contain control characters",
        ));
    }
    Ok(Some(trimmed.to_owned()))
}

pub(crate) fn normalize_url(
    field: &'static str,
    value: Option<&str>,
) -> Result<Option<String>, FieldError> {
    let Some(raw) = value else { return Ok(None) };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > 2048 {
        return Err(FieldError::new(field, "must not exceed 2048 characters"));
    }
    let url = Url::parse(trimmed).map_err(|_| FieldError::new(field, "must be an absolute URL"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err(FieldError::new(field, "must use http or https"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(FieldError::new(field, "must not contain credentials"));
    }
    Ok(Some(trimmed.to_owned()))
}

pub(crate) fn normalize_base_url(value: &str) -> Result<String, FieldError> {
    let url = normalize_url("base_url", Some(value))?
        .ok_or_else(|| FieldError::new("base_url", "must not be empty"))?;
    let parsed = Url::parse(&url).map_err(|_| FieldError::new("base_url", "invalid URL"))?;
    if parsed.query().is_some() || parsed.fragment().is_some() {
        return Err(FieldError::new(
            "base_url",
            "must not contain query or fragment",
        ));
    }
    Ok(url)
}

pub(crate) fn normalize_application_status(value: Option<&str>) -> Result<String, FieldError> {
    let Some(raw) = value else {
        return Ok(ApplicationStatus::Draft.as_str().to_owned());
    };
    let status = ApplicationStatus::parse(raw.trim())
        .ok_or_else(|| FieldError::new("status", "must be draft, available, retired or hidden"))?;
    Ok(status.as_str().to_owned())
}

pub(crate) fn normalize_installation_status(value: Option<&str>) -> Result<String, FieldError> {
    let Some(raw) = value else {
        return Ok(InstallationStatus::Active.as_str().to_owned());
    };
    let status = InstallationStatus::parse(raw.trim())
        .ok_or_else(|| FieldError::new("status", "must be active or retired"))?;
    Ok(status.as_str().to_owned())
}

pub(crate) fn normalize_labels(values: &[String]) -> Result<Vec<String>, FieldError> {
    let mut unique = BTreeSet::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty()
            || trimmed.len() > 32
            || !trimmed.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'.' | b'_' | b'-')
            })
        {
            return Err(FieldError::new(
                "labels",
                "must be unique lowercase tokens of at most 32 characters",
            ));
        }
        unique.insert(trimmed.to_owned());
        if unique.len() > MAX_LABELS {
            return Err(FieldError::new("labels", "must contain at most 20 labels"));
        }
    }
    Ok(unique.into_iter().collect())
}

pub(crate) fn normalize_neoid_slug(value: Option<&str>) -> Result<Option<String>, FieldError> {
    let Some(raw) = value else { return Ok(None) };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if !is_neoid_slug(trimmed) {
        return Err(FieldError::new(
            "neoid_application_slug",
            "must match ^[a-z][a-z0-9]{0,62}$",
        ));
    }
    Ok(Some(trimmed.to_owned()))
}

pub(crate) fn normalize_distribution_package(
    value: Option<&str>,
) -> Result<Option<String>, FieldError> {
    normalize_optional_text("distribution_package", value, 255)
}

pub(crate) fn normalize_version(value: Option<&str>) -> Result<Option<String>, FieldError> {
    normalize_optional_text("installed_version", value, 64)
}

pub(crate) fn normalize_release_version(value: &str) -> Result<String, FieldError> {
    normalize_text("version", value, 64, true)
}

pub(crate) fn normalize_channel(value: Option<&str>) -> Result<String, FieldError> {
    let channel = value.unwrap_or("stable").trim();
    if channel.is_empty()
        || channel.len() > 32
        || !channel
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(FieldError::new(
            "channel",
            "must be a lowercase token of at most 32 characters",
        ));
    }
    Ok(channel.to_owned())
}

pub(crate) fn parse_released_at(value: Option<&str>) -> Result<Option<i64>, FieldError> {
    let Some(raw) = value else { return Ok(None) };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let parsed = OffsetDateTime::parse(trimmed, &Rfc3339)
        .map_err(|_| FieldError::new("released_at", "must be an RFC 3339 timestamp"))?;
    Ok(Some(parsed.unix_timestamp()))
}

pub(crate) fn validate_limit_and_cursor(
    limit: Option<i64>,
    cursor: Option<&str>,
) -> Result<(i64, Option<uuid::Uuid>), DirectoryError> {
    let limit = limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return Err(DirectoryError::field("limit", "must be between 1 and 100"));
    }
    let cursor = cursor
        .filter(|value| !value.trim().is_empty())
        .map(|value| {
            uuid::Uuid::parse_str(value.trim())
                .map_err(|_| DirectoryError::field("cursor", "must be an opaque cursor"))
        })
        .transpose()?;
    Ok((limit, cursor))
}

pub(crate) fn escape_like(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        if matches!(character, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::{normalize_base_url, normalize_labels, normalize_url, validate_slug};

    #[test]
    fn slug_and_status_validation() {
        assert_eq!(validate_slug("neo-hub").expect("slug"), "neo-hub");
        assert!(validate_slug("NeoHub").is_err());
        assert!(validate_slug("admin").is_err());
        assert!(validate_slug("a--b").is_ok());
        assert_eq!(validate_slug("neohub").expect("slug"), "neohub");
    }

    #[test]
    fn urls_and_labels_are_validated() {
        assert!(normalize_url("homepage_url", Some("https://example.test")).is_ok());
        assert!(normalize_url("homepage_url", Some("ftp://example.test")).is_err());
        assert!(normalize_url("homepage_url", Some("https://u:p@example.test")).is_err());
        assert!(normalize_url("homepage_url", Some("")).is_ok());
        assert!(normalize_base_url("https://app.example.test/path").is_ok());
        assert!(normalize_base_url("https://app.example.test/path?x=1").is_err());
        let labels =
            normalize_labels(&["b".to_owned(), "a".to_owned(), "a".to_owned()]).expect("labels");
        assert_eq!(labels, vec!["a", "b"]);
        assert!(normalize_labels(&["A".to_owned()]).is_err());
    }
}
