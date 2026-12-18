//! Input validation and normalization for services and instances.

use std::collections::BTreeSet;

use url::Url;
use uuid::Uuid;

use crate::error::{FieldError, ServicesError};
use crate::model::{Capability, InstanceStatus, ServiceKind};

const MAX_LABELS: usize = 20;

fn is_key(value: &str) -> bool {
    let mut bytes = value.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_lowercase() || value.len() > 63 {
        return false;
    }
    bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub(crate) fn normalize_key(value: &str) -> Result<String, FieldError> {
    let trimmed = value.trim();
    if !is_key(trimmed) {
        return Err(FieldError::new("key", "must match ^[a-z][a-z0-9-]{0,62}$"));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn normalize_kind(value: &str) -> Result<String, FieldError> {
    ServiceKind::parse(value.trim())
        .map(|kind| kind.as_str().to_owned())
        .ok_or_else(|| FieldError::new("kind", "must be api, web, worker, oidc or proxy"))
}

pub(crate) fn normalize_capabilities(values: &[String]) -> Result<Vec<String>, FieldError> {
    let mut unique = BTreeSet::new();
    for value in values {
        let trimmed = value.trim();
        let capability = Capability::parse(trimmed)
            .ok_or_else(|| FieldError::new("capabilities", "contains an unknown capability"))?;
        unique.insert(capability.as_str().to_owned());
    }
    Ok(unique.into_iter().collect())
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

pub(crate) fn normalize_base_url(value: &str) -> Result<String, FieldError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(FieldError::new("base_url", "must not be empty"));
    }
    if trimmed.len() > 2048 {
        return Err(FieldError::new(
            "base_url",
            "must not exceed 2048 characters",
        ));
    }
    let url =
        Url::parse(trimmed).map_err(|_| FieldError::new("base_url", "must be an absolute URL"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host().is_none() {
        return Err(FieldError::new("base_url", "must use http or https"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(FieldError::new("base_url", "must not contain credentials"));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(FieldError::new(
            "base_url",
            "must not contain query or fragment",
        ));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn normalize_instance_status(value: Option<&str>) -> Result<String, FieldError> {
    let Some(raw) = value else {
        return Ok(InstanceStatus::Active.as_str().to_owned());
    };
    InstanceStatus::parse(raw.trim())
        .map(|status| status.as_str().to_owned())
        .ok_or_else(|| FieldError::new("status", "must be active or retired"))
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

pub(crate) fn normalize_version(value: Option<&str>) -> Result<Option<String>, FieldError> {
    normalize_optional_text("version_detected", value, 64)
}

pub(crate) fn validate_limit_and_cursor(
    limit: Option<i64>,
    cursor: Option<&str>,
) -> Result<(i64, Option<Uuid>), ServicesError> {
    let limit = limit.unwrap_or(50);
    if !(1..=100).contains(&limit) {
        return Err(ServicesError::field("limit", "must be between 1 and 100"));
    }
    let cursor = cursor
        .filter(|value| !value.trim().is_empty())
        .map(|value| {
            Uuid::parse_str(value.trim())
                .map_err(|_| ServicesError::field("cursor", "must be an opaque cursor"))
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
    use super::{normalize_base_url, normalize_capabilities, normalize_key, normalize_kind};

    #[test]
    fn kind_capabilities_and_keys_are_validated() {
        assert_eq!(normalize_kind("api").expect("kind"), "api");
        assert!(normalize_kind("database").is_err());
        assert_eq!(normalize_key("neohub-api").expect("key"), "neohub-api");
        assert!(normalize_key("API").is_err());
        let capabilities =
            normalize_capabilities(&["health".to_owned(), "meta".to_owned(), "health".to_owned()])
                .expect("capabilities");
        assert_eq!(capabilities, vec!["health", "meta"]);
        assert!(normalize_capabilities(&["telemetry".to_owned()]).is_err());
        assert!(normalize_base_url("https://api.example.test/v1").is_ok());
        assert!(normalize_base_url("https://api.example.test/?x=1").is_err());
        assert!(normalize_base_url("ftp://api.example.test").is_err());
    }
}
