//! OpenAPI contract served at `/openapi.json`.

use serde_json::{Value, json};

fn path_parameter() -> Value {
    json!([{
        "name": "id",
        "in": "path",
        "required": true,
        "schema": {"type": "string", "format": "uuid"}
    }])
}

fn etag_header() -> Value {
    json!({"ETag": {"schema": {"type": "string"}, "description": "Current resource revision"}})
}

fn error_codes(codes: &[&str]) -> serde_json::Map<String, Value> {
    [
        ("400", "#/components/responses/InvalidRequest"),
        ("401", "#/components/responses/Unauthorized"),
        ("403", "#/components/responses/Forbidden"),
        ("404", "#/components/responses/NotFound"),
        ("409", "#/components/responses/Conflict"),
        ("412", "#/components/responses/PreconditionFailed"),
        ("422", "#/components/responses/Validation"),
        ("428", "#/components/responses/PreconditionRequired"),
        ("500", "#/components/responses/Internal"),
    ]
    .into_iter()
    .filter(|(code, _)| codes.contains(code))
    .map(|(code, reference)| (code.to_owned(), json!({"$ref": reference})))
    .collect()
}

fn protected(codes: &[&str]) -> Value {
    Value::Object(error_codes(codes))
}

fn with_success(mut success: Value, description: &str, schema: Option<&str>, etag: bool) -> Value {
    let mut response = json!({"description": description});
    if let Some(schema) = schema {
        response["content"] = json!({
            "application/json": {"schema": {"$ref": format!("#/components/schemas/{schema}")}}
        });
    }
    if etag {
        response["headers"] = etag_header();
    }
    let object = success.as_object_mut().expect("object");
    let mut merged = serde_json::Map::new();
    merged.insert("200".to_owned(), response);
    for (code, value) in object.iter() {
        merged.insert(code.clone(), value.clone());
    }
    Value::Object(merged)
}

/// OpenAPI document served at `/openapi.json`.
#[must_use]
pub fn openapi_document() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "NeoHub",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Neo ecosystem operations hub."
        },
        "paths": {
            "/healthz": {"get": {"summary": "Liveness", "responses": {"200": {"description": "Alive"}}}},
            "/readyz": {"get": {"summary": "Readiness", "responses": {"200": {"description": "Ready"}, "503": {"description": "Not ready"}}}},
            "/metrics": {"get": {"summary": "Metrics", "responses": {"200": {"description": "Prometheus text"}}}},
            "/openapi.json": {"get": {"summary": "OpenAPI", "responses": {"200": {"description": "Contract"}}}},
            "/v1/auth/login": {"get": {"summary": "Start OIDC login with PKCE, state and nonce", "responses": {"303": {"description": "Redirect to NeoID authorization endpoint"}, "500": {"$ref": "#/components/responses/Internal"}, "503": {"$ref": "#/components/responses/IdentityUnavailable"}}}},
            "/v1/auth/callback": {"get": {"summary": "Complete OIDC callback and create an opaque session", "responses": {"303": {"description": "Session established"}, "400": {"description": "Invalid state"}, "401": {"description": "Authentication failed"}, "403": {"description": "Access denied"}, "500": {"$ref": "#/components/responses/Internal"}, "503": {"$ref": "#/components/responses/IdentityUnavailable"}}}},
            "/v1/auth/session": {"get": {"summary": "Current session and CSRF token", "responses": {"200": {"description": "Session view without OIDC tokens"}, "401": {"$ref": "#/components/responses/Unauthorized"}, "500": {"$ref": "#/components/responses/Internal"}, "503": {"$ref": "#/components/responses/IdentityUnavailable"}}}},
            "/v1/auth/logout": {"post": {"summary": "Revoke tokens, close session and start RP-initiated logout", "responses": {"200": {"description": "Logout URL for JSON clients", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/LogoutResponse"}}}}, "204": {"description": "Signed out"}, "303": {"description": "Redirect to NeoID end session endpoint"}, "401": {"$ref": "#/components/responses/Unauthorized"}, "403": {"$ref": "#/components/responses/Forbidden"}, "500": {"$ref": "#/components/responses/Internal"}, "503": {"$ref": "#/components/responses/IdentityUnavailable"}}}},
            "/v1/applications": {
                "get": {
                    "summary": "List applications with search, status, labels and cursor pagination",
                    "parameters": [
                        {"name": "q", "in": "query", "schema": {"type": "string"}},
                        {"name": "status", "in": "query", "schema": {"type": "string", "enum": ["draft", "available", "installed", "retired", "hidden"]}},
                        {"name": "label", "in": "query", "schema": {"type": "string"}},
                        {"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 100, "default": 50}},
                        {"name": "cursor", "in": "query", "schema": {"type": "string"}}
                    ],
                    "responses": with_success(
                        protected(&["401", "403", "422", "500"]),
                        "Application page",
                        Some("ApplicationPage"),
                        false
                    )
                },
                "post": {
                    "summary": "Register an application",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/NewApplication"}}}},
                    "responses": {
                        "201": {"description": "Application created", "headers": {"ETag": {"schema": {"type": "string"}}, "Location": {"schema": {"type": "string"}}}, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Application"}}}},
                        "400": {"$ref": "#/components/responses/InvalidRequest"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "409": {"$ref": "#/components/responses/Conflict"},
                        "422": {"$ref": "#/components/responses/Validation"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            },
            "/v1/applications/{id}": {
                "get": {
                    "summary": "Application detail with releases and installations",
                    "parameters": path_parameter(),
                    "responses": with_success(
                        protected(&["401", "403", "404", "500"]),
                        "Application detail",
                        Some("ApplicationDetail"),
                        true
                    )
                },
                "put": {
                    "summary": "Update an application (slug immutable)",
                    "parameters": path_parameter(),
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/UpdateApplication"}}}},
                    "responses": with_success(
                        protected(&["401", "403", "404", "412", "422", "428", "500"]),
                        "Application updated",
                        Some("Application"),
                        true
                    )
                },
                "delete": {
                    "summary": "Delete an application (step-up if it has installations)",
                    "parameters": path_parameter(),
                    "responses": {
                        "204": {"description": "Application deleted"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "404": {"$ref": "#/components/responses/NotFound"},
                        "409": {"$ref": "#/components/responses/Conflict"},
                        "412": {"$ref": "#/components/responses/PreconditionFailed"},
                        "428": {"$ref": "#/components/responses/PreconditionRequired"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            },
            "/v1/applications/{id}/releases": {
                "get": {
                    "summary": "List releases for an application",
                    "parameters": path_parameter(),
                    "responses": with_success(
                        protected(&["401", "403", "404", "500"]),
                        "Release page",
                        Some("ReleasePage"),
                        false
                    )
                },
                "post": {
                    "summary": "Register a release",
                    "parameters": path_parameter(),
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/NewRelease"}}}},
                    "responses": {
                        "201": {"description": "Release created", "headers": {"Location": {"schema": {"type": "string"}}}, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Release"}}}},
                        "400": {"$ref": "#/components/responses/InvalidRequest"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "404": {"$ref": "#/components/responses/NotFound"},
                        "409": {"$ref": "#/components/responses/Conflict"},
                        "422": {"$ref": "#/components/responses/Validation"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            },
            "/v1/environments": {
                "get": {
                    "summary": "List environments",
                    "responses": with_success(
                        protected(&["401", "403", "500"]),
                        "Environment page",
                        Some("EnvironmentPage"),
                        false
                    )
                },
                "post": {
                    "summary": "Create an environment",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/NewEnvironment"}}}},
                    "responses": {
                        "201": {"description": "Environment created", "headers": {"ETag": {"schema": {"type": "string"}}, "Location": {"schema": {"type": "string"}}}, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Environment"}}}},
                        "400": {"$ref": "#/components/responses/InvalidRequest"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "409": {"$ref": "#/components/responses/Conflict"},
                        "422": {"$ref": "#/components/responses/Validation"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            },
            "/v1/environments/{id}": {
                "get": {
                    "summary": "Get an environment",
                    "parameters": path_parameter(),
                    "responses": with_success(
                        protected(&["401", "403", "404", "500"]),
                        "Environment",
                        Some("Environment"),
                        true
                    )
                },
                "put": {
                    "summary": "Update an environment",
                    "parameters": path_parameter(),
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/UpdateEnvironment"}}}},
                    "responses": with_success(
                        protected(&["401", "403", "404", "409", "412", "422", "428", "500"]),
                        "Environment updated",
                        Some("Environment"),
                        true
                    )
                },
                "delete": {
                    "summary": "Delete an unused environment",
                    "parameters": path_parameter(),
                    "responses": {
                        "204": {"description": "Environment deleted"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "404": {"$ref": "#/components/responses/NotFound"},
                        "409": {"$ref": "#/components/responses/Conflict"},
                        "412": {"$ref": "#/components/responses/PreconditionFailed"},
                        "428": {"$ref": "#/components/responses/PreconditionRequired"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            },
            "/v1/installations": {
                "get": {
                    "summary": "List installations with filters and cursor pagination",
                    "parameters": [
                        {"name": "application_id", "in": "query", "schema": {"type": "string", "format": "uuid"}},
                        {"name": "environment", "in": "query", "schema": {"type": "string"}},
                        {"name": "environment_id", "in": "query", "schema": {"type": "string", "format": "uuid"}},
                        {"name": "status", "in": "query", "schema": {"type": "string", "enum": ["active", "retired"]}},
                        {"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 100, "default": 50}},
                        {"name": "cursor", "in": "query", "schema": {"type": "string"}}
                    ],
                    "responses": with_success(
                        protected(&["401", "403", "404", "422", "500"]),
                        "Installation page",
                        Some("InstallationPage"),
                        false
                    )
                },
                "post": {
                    "summary": "Create an installation",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/NewInstallation"}}}},
                    "responses": {
                        "201": {"description": "Installation created", "headers": {"ETag": {"schema": {"type": "string"}}, "Location": {"schema": {"type": "string"}}}, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Installation"}}}},
                        "400": {"$ref": "#/components/responses/InvalidRequest"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "404": {"$ref": "#/components/responses/NotFound"},
                        "409": {"$ref": "#/components/responses/Conflict"},
                        "422": {"$ref": "#/components/responses/Validation"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            },
            "/v1/installations/{id}": {
                "get": {
                    "summary": "Get an installation",
                    "parameters": path_parameter(),
                    "responses": with_success(
                        protected(&["401", "403", "404", "500"]),
                        "Installation",
                        Some("Installation"),
                        true
                    )
                },
                "put": {
                    "summary": "Update an installation",
                    "parameters": path_parameter(),
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/UpdateInstallation"}}}},
                    "responses": with_success(
                        protected(&["401", "403", "404", "409", "412", "422", "428", "500"]),
                        "Installation updated",
                        Some("Installation"),
                        true
                    )
                },
                "delete": {
                    "summary": "Delete an installation",
                    "parameters": path_parameter(),
                    "responses": {
                        "204": {"description": "Installation deleted"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "404": {"$ref": "#/components/responses/NotFound"},
                        "412": {"$ref": "#/components/responses/PreconditionFailed"},
                        "428": {"$ref": "#/components/responses/PreconditionRequired"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            },
            "/v1/services": {
                "get": {
                    "summary": "List services with application, kind, environment, text and cursor filters",
                    "parameters": [
                        {"name": "application_id", "in": "query", "schema": {"type": "string", "format": "uuid"}},
                        {"name": "kind", "in": "query", "schema": {"type": "string", "enum": ["api", "web", "worker", "oidc", "proxy"]}},
                        {"name": "environment", "in": "query", "schema": {"type": "string"}},
                        {"name": "q", "in": "query", "schema": {"type": "string"}},
                        {"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 100, "default": 50}},
                        {"name": "cursor", "in": "query", "schema": {"type": "string"}}
                    ],
                    "responses": with_success(
                        protected(&["401", "403", "422", "500"]),
                        "Service page",
                        Some("ServicePage"),
                        false
                    )
                },
                "post": {
                    "summary": "Create a service",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/NewService"}}}},
                    "responses": {
                        "201": {"description": "Service created", "headers": {"ETag": {"schema": {"type": "string"}}, "Location": {"schema": {"type": "string"}}}, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Service"}}}},
                        "400": {"$ref": "#/components/responses/InvalidRequest"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "404": {"$ref": "#/components/responses/NotFound"},
                        "409": {"$ref": "#/components/responses/Conflict"},
                        "422": {"$ref": "#/components/responses/Validation"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            },
            "/v1/services/{id}": {
                "get": {
                    "summary": "Get a service",
                    "parameters": path_parameter(),
                    "responses": with_success(
                        protected(&["401", "403", "404", "500"]),
                        "Service",
                        Some("Service"),
                        true
                    )
                },
                "put": {
                    "summary": "Update a service",
                    "parameters": path_parameter(),
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/UpdateService"}}}},
                    "responses": with_success(
                        protected(&["401", "403", "404", "409", "412", "422", "428", "500"]),
                        "Service updated",
                        Some("Service"),
                        true
                    )
                },
                "delete": {
                    "summary": "Delete a service and its instances",
                    "parameters": path_parameter(),
                    "responses": {
                        "204": {"description": "Service deleted"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "404": {"$ref": "#/components/responses/NotFound"},
                        "412": {"$ref": "#/components/responses/PreconditionFailed"},
                        "428": {"$ref": "#/components/responses/PreconditionRequired"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            },
            "/v1/instances": {
                "get": {
                    "summary": "List service instances with filters and cursor pagination",
                    "parameters": [
                        {"name": "application_id", "in": "query", "schema": {"type": "string", "format": "uuid"}},
                        {"name": "service_id", "in": "query", "schema": {"type": "string", "format": "uuid"}},
                        {"name": "kind", "in": "query", "schema": {"type": "string", "enum": ["api", "web", "worker", "oidc", "proxy"]}},
                        {"name": "environment", "in": "query", "schema": {"type": "string"}},
                        {"name": "environment_id", "in": "query", "schema": {"type": "string", "format": "uuid"}},
                        {"name": "status", "in": "query", "schema": {"type": "string", "enum": ["active", "retired"]}},
                        {"name": "limit", "in": "query", "schema": {"type": "integer", "minimum": 1, "maximum": 100, "default": 50}},
                        {"name": "cursor", "in": "query", "schema": {"type": "string"}}
                    ],
                    "responses": with_success(
                        protected(&["401", "403", "422", "500"]),
                        "Service instance page",
                        Some("ServiceInstancePage"),
                        false
                    )
                },
                "post": {
                    "summary": "Create a service instance",
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/NewServiceInstance"}}}},
                    "responses": {
                        "201": {"description": "Service instance created", "headers": {"ETag": {"schema": {"type": "string"}}, "Location": {"schema": {"type": "string"}}}, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/ServiceInstance"}}}},
                        "400": {"$ref": "#/components/responses/InvalidRequest"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "404": {"$ref": "#/components/responses/NotFound"},
                        "409": {"$ref": "#/components/responses/Conflict"},
                        "422": {"$ref": "#/components/responses/Validation"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            },
            "/v1/instances/{id}": {
                "get": {
                    "summary": "Get a service instance",
                    "parameters": path_parameter(),
                    "responses": with_success(
                        protected(&["401", "403", "404", "500"]),
                        "Service instance",
                        Some("ServiceInstance"),
                        true
                    )
                },
                "put": {
                    "summary": "Update a service instance",
                    "parameters": path_parameter(),
                    "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/UpdateServiceInstance"}}}},
                    "responses": with_success(
                        protected(&["401", "403", "404", "409", "412", "422", "428", "500"]),
                        "Service instance updated",
                        Some("ServiceInstance"),
                        true
                    )
                },
                "delete": {
                    "summary": "Delete a service instance",
                    "parameters": path_parameter(),
                    "responses": {
                        "204": {"description": "Service instance deleted"},
                        "401": {"$ref": "#/components/responses/Unauthorized"},
                        "403": {"$ref": "#/components/responses/Forbidden"},
                        "404": {"$ref": "#/components/responses/NotFound"},
                        "412": {"$ref": "#/components/responses/PreconditionFailed"},
                        "428": {"$ref": "#/components/responses/PreconditionRequired"},
                        "500": {"$ref": "#/components/responses/Internal"}
                    }
                }
            }
        },
        "components": {
            "responses": {
                "InvalidRequest": {"description": "Malformed request", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}},
                "Unauthorized": {"description": "Authentication required", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}},
                "Forbidden": {"description": "Missing permission, CSRF failure or step-up required", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}},
                "NotFound": {"description": "Resource not found in the session organization", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}},
                "Conflict": {"description": "Conflict with existing state or dependencies", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}},
                "PreconditionFailed": {"description": "ETag mismatch", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}},
                "PreconditionRequired": {"description": "If-Match header required", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}},
                "Validation": {"description": "Field validation failed", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}},
                "Internal": {"description": "Unexpected error", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}},
                "IdentityUnavailable": {"description": "Identity provider unavailable", "content": {"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}}}
            },
            "schemas": {
                "FieldError": {"type": "object", "properties": {"field": {"type": "string"}, "message": {"type": "string"}}},
                "LogoutResponse": {"type": "object", "required": ["logout_url"], "properties": {"logout_url": {"type": ["string", "null"]}}},
                "Problem": {"type": "object", "properties": {"type": {"type": "string"}, "title": {"type": "string"}, "status": {"type": "integer"}, "detail": {"type": "string"}, "instance": {"type": "string"}, "required_permission": {"type": "string"}, "errors": {"type": "array", "items": {"$ref": "#/components/schemas/FieldError"}}}},
                "Application": {"type": "object", "properties": {"id": {"type": "string", "format": "uuid"}, "slug": {"type": "string"}, "name": {"type": "string"}, "summary": {"type": "string"}, "description_md": {"type": "string"}, "homepage_url": {"type": ["string", "null"]}, "docs_url": {"type": ["string", "null"]}, "icon_url": {"type": ["string", "null"]}, "status": {"type": "string", "enum": ["draft", "available", "installed", "retired", "hidden"]}, "installed": {"type": "boolean"}, "owner_organization_id": {"type": "string"}, "neoid_application_slug": {"type": ["string", "null"]}, "distribution_package": {"type": ["string", "null"]}, "labels": {"type": "array", "items": {"type": "string"}}, "created_at": {"type": "string"}, "updated_at": {"type": "string"}}},
                "ApplicationDetail": {"allOf": [{"$ref": "#/components/schemas/Application"}, {"type": "object", "properties": {"releases": {"type": "array", "items": {"$ref": "#/components/schemas/Release"}}, "installations": {"type": "array", "items": {"$ref": "#/components/schemas/Installation"}}}}]},
                "ApplicationPage": {"type": "object", "properties": {"items": {"type": "array", "items": {"$ref": "#/components/schemas/Application"}}, "next_cursor": {"type": ["string", "null"]}}},
                "NewApplication": {"type": "object", "required": ["slug", "name"], "properties": {"slug": {"type": "string"}, "name": {"type": "string"}, "summary": {"type": "string"}, "description_md": {"type": "string"}, "homepage_url": {"type": "string"}, "docs_url": {"type": "string"}, "icon_url": {"type": "string"}, "status": {"type": "string", "enum": ["draft", "available", "retired", "hidden"]}, "neoid_application_slug": {"type": "string"}, "distribution_package": {"type": "string"}, "labels": {"type": "array", "items": {"type": "string"}}}},
                "UpdateApplication": {"type": "object", "properties": {"slug": {"type": "string", "description": "Only accepted when equal to the current slug"}, "name": {"type": "string"}, "summary": {"type": "string"}, "description_md": {"type": "string"}, "homepage_url": {"type": "string"}, "docs_url": {"type": "string"}, "icon_url": {"type": "string"}, "status": {"type": "string", "enum": ["draft", "available", "retired", "hidden"]}, "neoid_application_slug": {"type": "string"}, "distribution_package": {"type": "string"}, "labels": {"type": "array", "items": {"type": "string"}}}},
                "Release": {"type": "object", "properties": {"id": {"type": "string", "format": "uuid"}, "application_id": {"type": "string", "format": "uuid"}, "version": {"type": "string"}, "channel": {"type": "string"}, "released_at": {"type": "string"}, "notes_url": {"type": ["string", "null"]}, "source": {"type": ["string", "null"]}, "created_at": {"type": "string"}}},
                "ReleasePage": {"type": "object", "properties": {"items": {"type": "array", "items": {"$ref": "#/components/schemas/Release"}}, "next_cursor": {"type": ["string", "null"]}}},
                "NewRelease": {"type": "object", "required": ["version"], "properties": {"version": {"type": "string"}, "channel": {"type": "string"}, "released_at": {"type": "string"}, "notes_url": {"type": "string"}, "source": {"type": "string"}}},
                "Environment": {"type": "object", "properties": {"id": {"type": "string", "format": "uuid"}, "key": {"type": "string"}, "name": {"type": "string"}, "description": {"type": "string"}, "created_at": {"type": "string"}, "updated_at": {"type": "string"}}},
                "EnvironmentPage": {"type": "object", "properties": {"items": {"type": "array", "items": {"$ref": "#/components/schemas/Environment"}}, "next_cursor": {"type": ["string", "null"]}}},
                "NewEnvironment": {"type": "object", "required": ["key", "name"], "properties": {"key": {"type": "string"}, "name": {"type": "string"}, "description": {"type": "string"}}},
                "UpdateEnvironment": {"type": "object", "properties": {"key": {"type": "string"}, "name": {"type": "string"}, "description": {"type": "string"}}},
                "Installation": {"type": "object", "properties": {"id": {"type": "string", "format": "uuid"}, "application_id": {"type": "string", "format": "uuid"}, "environment_id": {"type": "string", "format": "uuid"}, "environment_key": {"type": "string"}, "environment_name": {"type": "string"}, "organization_ref": {"type": "string"}, "base_url": {"type": "string"}, "status": {"type": "string", "enum": ["active", "retired"]}, "installed_version": {"type": ["string", "null"]}, "installed_at": {"type": "string"}, "created_at": {"type": "string"}, "updated_at": {"type": "string"}}},
                "InstallationPage": {"type": "object", "properties": {"items": {"type": "array", "items": {"$ref": "#/components/schemas/Installation"}}, "next_cursor": {"type": ["string", "null"]}}},
                "NewInstallation": {"type": "object", "required": ["application_id", "base_url"], "properties": {"application_id": {"type": "string", "format": "uuid"}, "environment_id": {"type": "string", "format": "uuid"}, "environment": {"type": "string"}, "base_url": {"type": "string"}, "status": {"type": "string", "enum": ["active", "retired"]}, "installed_version": {"type": "string"}}},
                "UpdateInstallation": {"type": "object", "properties": {"environment_id": {"type": "string", "format": "uuid"}, "environment": {"type": "string"}, "base_url": {"type": "string"}, "status": {"type": "string", "enum": ["active", "retired"]}, "installed_version": {"type": "string"}}},
                "Service": {"type": "object", "properties": {"id": {"type": "string", "format": "uuid"}, "application_id": {"type": "string", "format": "uuid"}, "application_slug": {"type": "string"}, "key": {"type": "string"}, "kind": {"type": "string", "enum": ["api", "web", "worker", "oidc", "proxy"]}, "name": {"type": "string"}, "description": {"type": "string"}, "capabilities": {"type": "array", "items": {"type": "string", "enum": ["health", "meta", "openapi", "catalog"]}}, "created_at": {"type": "string"}, "updated_at": {"type": "string"}}},
                "ServicePage": {"type": "object", "properties": {"items": {"type": "array", "items": {"$ref": "#/components/schemas/Service"}}, "next_cursor": {"type": ["string", "null"]}}},
                "NewService": {"type": "object", "required": ["application_id", "key", "kind", "name"], "properties": {"application_id": {"type": "string", "format": "uuid"}, "key": {"type": "string"}, "kind": {"type": "string", "enum": ["api", "web", "worker", "oidc", "proxy"]}, "name": {"type": "string"}, "description": {"type": "string"}, "capabilities": {"type": "array", "items": {"type": "string", "enum": ["health", "meta", "openapi", "catalog"]}}}},
                "UpdateService": {"type": "object", "properties": {"key": {"type": "string"}, "kind": {"type": "string", "enum": ["api", "web", "worker", "oidc", "proxy"]}, "name": {"type": "string"}, "description": {"type": "string"}, "capabilities": {"type": "array", "items": {"type": "string", "enum": ["health", "meta", "openapi", "catalog"]}}}},
                "ServiceInstance": {"type": "object", "properties": {"id": {"type": "string", "format": "uuid"}, "service_id": {"type": "string", "format": "uuid"}, "application_id": {"type": "string", "format": "uuid"}, "installation_id": {"type": "string", "format": "uuid"}, "environment_id": {"type": "string", "format": "uuid"}, "environment_key": {"type": "string"}, "environment_name": {"type": "string"}, "base_url": {"type": "string"}, "status": {"type": "string", "enum": ["active", "retired"]}, "version_detected": {"type": ["string", "null"]}, "last_seen_at": {"type": ["string", "null"]}, "labels": {"type": "array", "items": {"type": "string"}}, "created_at": {"type": "string"}, "updated_at": {"type": "string"}}},
                "ServiceInstancePage": {"type": "object", "properties": {"items": {"type": "array", "items": {"$ref": "#/components/schemas/ServiceInstance"}}, "next_cursor": {"type": ["string", "null"]}}},
                "NewServiceInstance": {"type": "object", "required": ["service_id", "installation_id", "base_url"], "properties": {"service_id": {"type": "string", "format": "uuid"}, "installation_id": {"type": "string", "format": "uuid"}, "base_url": {"type": "string"}, "status": {"type": "string", "enum": ["active", "retired"]}, "version_detected": {"type": "string"}, "labels": {"type": "array", "items": {"type": "string"}}}},
                "UpdateServiceInstance": {"type": "object", "properties": {"installation_id": {"type": "string", "format": "uuid"}, "base_url": {"type": "string"}, "status": {"type": "string", "enum": ["active", "retired"]}, "version_detected": {"type": "string"}, "labels": {"type": "array", "items": {"type": "string"}}}}
            }
        }
    })
}
