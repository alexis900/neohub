# Changelog

Todos los cambios relevantes de NeoHub se documentan aquí. El formato sigue
[Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el versionado semántico.

## [Unreleased]

### Changed

- `neohub-identity` delega OIDC/OAuth 2.0, JWKS, validación de ID token, UserInfo, refresh,
  revocación, logout, cifrado de tokens, cookies `__Host-`, CSRF de doble envío y comprobación de
  `Origin` en NeoSDK `0.2.0` (`neoid` + `session`). Se eliminan de NeoHub las copias propias de
  `reqwest`/`jsonwebtoken`, criptografía AES-GCM/HKDF y construcción de cookies; NeoHub conserva
  sus tablas `login_requests`/`hub_sessions`, revalidación, ámbito y auditoría.
- La discovery de NeoID se inicializa de forma perezosa (`OnceCell` compartida) para que el
  servidor no dependa de NeoID al arrancar.
- Los tests de integración de identidad se dividen en `tests/auth/{flow,faults,guards}` y
  `tests/auth/support/{mock,harness}` para mantener cada fichero dentro del límite de 600 líneas.

### Added

- Crate `neohub-identity`: RP OIDC confidencial con PKCE S256, `state` y `nonce` de un solo uso,
  JWKS con caché y refresco ante `kid` desconocido, validación RS256/`iss`/`aud`/`exp`/`iat` y
  revalidación contra UserInfo.
- Sesiones opacas de 256 bits con hash SHA-256 en `hub_sessions`, tokens de NeoID cifrados con
  AES-256-GCM/HKDF y AAD por fila, cookie `__Host-` `HttpOnly` `Secure` `SameSite=Lax` en
  producción, idle de 30 minutos, duración absoluta de 12 horas y CSRF de doble envío + `Origin`
  estricto.
- Rutas `GET /v1/auth/login`, `GET /v1/auth/callback`, `GET /v1/auth/session` y
  `POST /v1/auth/logout` con logout RP-initiated y revocación del refresh token en NeoID.
- Rotación de refresh tokens en cada uso; fallo o rechazo revoca la sesión local.
- Guard `neohub.*` por ruta con el ámbito de organización tomado solo de la sesión, denegación
  `problem+json` con `required_permission`, `CurrentPrincipal` fail-closed y auditoría de login,
  logout y denegaciones.
- Configuración `[neoid]` con overrides `NEOHUB_NEOID_*` y `_FILE`; migración `0002_identity.sql`.
- Tests de integración contra un NeoID simulado para flujo completo, fallos de ID token, JWKS,
  revocación, refresco, cookies seguras, matriz rol × permiso y denegación cross-org.
- Runbook de registro y rotación del secreto en `docs/deploy/neoid-runbook.md`.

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
