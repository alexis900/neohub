# Changelog

Todos los cambios relevantes de NeoHub se documentan aquí. El formato sigue
[Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el versionado semántico.

## [Unreleased]

## [0.0.1] - 2026-12-10

### Added

- Workspace Rust (edition 2024, Rust 1.90) con `neohub-core`, `neohub-audit`, `neohub-api`,
  `neohub-server` y `xtask check-arch`.
- Configuración TOML con overrides `NEOHUB_*`, secretos `_FILE` y validación de producción (HTTPS,
  cookie segura, master key ≥32 bytes).
- Migración `0001_foundation.sql`: auditoría append-only con cadena SHA-256 y cabecera de cadena.
- API `/healthz`, `/readyz`, `/metrics` y `/openapi.json` con `problem+json`, request id, timeout,
  límite de cuerpo y cabeceras de seguridad.
- Comandos `serve`, `migrate`, `audit verify`, `openapi` y `healthcheck`.
- CI: fmt, clippy, tests, `check-arch`, `cargo deny` y drift de OpenAPI.
- Dockerfile distroless y Compose con PostgreSQL, migración y healthcheck.
- Documentación inicial: alcance, arquitectura, modelo de datos, API, controles de seguridad,
  modelo de amenazas, contrato NeoID ↔ NeoHub y superficies de observación por aplicación.
- ADR-0001 a ADR-0006: monolito modular, identidad delegada, sondeo seguro, contrato con NeoID,
  alcance de la primera versión y frontera con la distribución.
- Roadmap H0–H7 con puertas de salida y backlog en GitHub Issues.
