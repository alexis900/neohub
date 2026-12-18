# Changelog

Todos los cambios relevantes de NeoHub se documentan aquí. El formato sigue
[Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el versionado semántico.

## [Unreleased]

### Added

- Modo claro, oscuro y sistema en la consola con `ThemeProvider` y `ThemeToggle` de NeoUI,
  persistido en `localStorage` (`neohub.theme`) y aplicado a `data-theme` desde `index.html` para
  evitar parpadeos; botón de tema en la pantalla de acceso y en la cabecera.
- Módulo `web/src/theme/` con el proveedor de tema de la aplicación y el selector traducido.
- Menú de usuario en la cabecera con `AccountMenu` de NeoUI (avatar, nombre, correo, acceso a
  `Mi cuenta`, enlace a NeoID y cierre de sesión) y ruta `#/account` con vista `Mi cuenta`
  basada en `ProfileSummary` (identidad, organización, permisos y aviso de gestión en NeoID).
- `POST /v1/auth/logout` devuelve `200` con `{"logout_url": ...}` cuando el cliente pide
  `application/json`, manteniendo `303`/`204` para navegaciones; la consola usa esa URL para
  completar el logout RP-initiated sin perder la sesión de NeoID.
- Job periódico de limpieza de sesiones caducadas y `login_requests` expiradas
  (`IdentityService::purge_expired`/`spawn_cleanup`), iniciado por `neohub-server` cada 15 minutos;
  las sesiones activas y las revocadas aún vigentes no se borran.
- Modelo de servicios e instancias (`crates/neohub-services`, migración `0004_services.sql`):
  tablas `services` y `service_instances`, `kind` cerrado (`api`, `web`, `worker`, `oidc`,
  `proxy`), `capabilities` validadas (`health`, `meta`, `openapi`, `catalog`), URL solo en la
  instancia, pertenencia estricta a aplicación y organización y ETag por `revision`;
  `neohub-services` añadido a la allowlist de módulos. El borrado de una instalación con
  instancias devuelve 409.
- API CRUD de servicios e instancias (`/v1/services`, `/v1/services/{id}`, `/v1/instances`,
  `/v1/instances/{id}`) con permisos `neohub.service.read`/`neohub.service.manage`, filtros por
  aplicación, tipo, entorno y estado, paginación por cursor estable, ETag/`If-Match`, validación
  de URL y pertenencia, y auditoría de cada mutación (`services.*.created|updated|deleted`).
- Sección de servicios e instancias en el detalle de aplicación: tipo, capacidades declaradas,
  tabla de instancias con entorno, URL, estado, versión detectada y etiquetas; estados vacíos con
  enlace al alta, error con reintento y aviso sin `neohub.service.read` (sin mostrar URLs). Altas
  de servicio (`#/applications/{id}/services/new`) e instancia
  (`#/applications/{id}/instances/new?service=…`) con `POST` y CSRF, catálogos ES/EN y pruebas de
  interacción, axe y build.
- CRUD de aplicaciones en la consola: alta (`#/applications/new`, `POST /v1/applications`),
  edición (`#/applications/{id}/edit`, `PUT` con `If-Match` tomado del `ETag` del detalle y
  `slug` inmutable) y borrado con `ConfirmDialog` (`DELETE` con `If-Match`), visibles solo con
  `neohub.app.manage`; errores traducidos para validación, conflicto, step-up y revisión
  obsoleta.

### Changed

- NeoUI actualizado a `v0.2.7` (submódulo fijado al tag) con `SignInButton`, `AuthLayout` (y su
  hueco `corner`), `AuthHeader`, `ThemeProvider`, `ThemeToggle` y `useTheme`; la pantalla de acceso
  de NeoHub replica el diseño centrado de NeoID/NeoDNS con marca, título, descripción, botón
  principal, pista de rol, selector ES/EN y control de tema, con la etiqueta traducida
  `Iniciar sesión con NeoID` / `Sign in with NeoID`.
- Consola dividida en módulos (`app/`, `auth/`, `layout/`): routing y hook de hash, `SessionGate`,
  `LoginScreen`, `Workspace`, cabecera, navegación lateral y selector de idioma reutilizable.
- `compose.yaml` añade Caddy como front door en `https://10.0.1.10:5173/app/` (puerto permitido en
  firewalld) con TLS y cookie `Secure`, proxyfica la API y
  monta el secreto OIDC `deploy/secrets/neoid_client_secret`; documentado el despliegue local de
  la consola.

## [0.2.1] - 2026-12-17

### Changed

- Dependencia `neosdk` actualizada a `v0.3.1` (correcciones de auditoría de seguridad) y arnés
  `tools/neoserver-validation` fijado al mismo tag.

### Fixed

- `neoid.ca_cert` / `NEOHUB_NEOID_CA_CERT(_FILE)` permite confiar en la CA interna de NeoID al
  construir el cliente OIDC, necesario para desplegar NeoHub con el issuer HTTPS interno.
- `compose.yaml` exige `NEOHUB_MASTER_KEY`, pasa `NEOHUB_NEOID_CLIENT_SECRET`, issuer y CA
  configurables y monta la CA interna para que el despliegue local arranque sin configuración
  manual adicional.

## [0.2.0] - 2026-12-17

### Added

- Crate `neohub-directory` con el modelo y la persistencia de aplicaciones, releases, entornos e
  instalaciones, validación de URLs/etiquetas/estado y slug inmutable y reservado.
- Migración `0003_directory.sql` con triggers de revisión y de inmutabilidad de `slug`, unicidad
  global de `slug` y clave de entorno, semilla `homelab`/`laboratory`, cascada de releases y
  `ON DELETE RESTRICT` en instalaciones.
- Estado `installed` derivado de instalaciones activas (nunca persistido); retirar la última
  instalación activa devuelve la aplicación a su estado almacenado.
- CRUD de aplicaciones y releases con `neohub.app.read`/`neohub.app.manage`, paginación por cursor,
  búsqueda y filtros por estado y etiqueta, `ETag`/`If-Match` obligatorio (428/412), 409 en
  conflictos, 422 con errores por campo y auditoría de cada mutación.
- CRUD de entornos y de instalaciones por entorno con `environment` o `environment_id`, filtros,
  cursor y auditoría; el borrado de una aplicación con instalaciones exige step-up fresco y
  devuelve 409 para no perder referencias.
- OpenAPI ampliado en `crates/neohub-api/src/openapi.rs` con todas las rutas y códigos de respuesta
  del registro; `docs/openapi.json` regenerado.
- Consola mínima en `web/` sobre NeoUI `v0.2.3` (submódulo fijado al tag): listado con búsqueda,
  estado, etiquetas y paginación; detalle con releases, entornos e instalaciones; enlaces externos
  a la consola de NeoID y a documentación; i18n es/en y estilos responsivos.
- Tests de invariantes contra PostgreSQL real en `crates/neohub-directory/tests/invariants.rs`
  (concurrencia de slug, inmutabilidad por servicio y trigger, estado derivado, referencias y
  borrado con dependencias) y tests de API de permisos, cross-org, ETag, step-up, filtros y
  auditoría.
- Tests web con renderizado SSR de Vite, comprobación de catálogos es/en, teclado, formularios sin
  primitivas de identidad y axe sin violaciones críticas ni serias.
- Job `web` en CI con Node 24, pnpm 11.25.0, tests y build de producción con `VITE_BASE=/app/`.
- Arnés `tools/neoserver-validation` que valida NeoHub H7 como consumidor de `neosdk-neoserver`
  v1 (capabilities, bearer delegado, cursor, ETag/If-Match, idempotencia y `problem+json`).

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

### Changed

- `neosdk` se consume desde el repositorio público fijado por revisión en lugar de una ruta local,
  para que CI y la imagen Docker resuelvan la dependencia compartida sin chequeos externos.
- `openapi_document` vive en `crates/neohub-api/src/openapi.rs` para mantener el límite de 600
  líneas por fichero Rust.
- `neohub-identity` delega OIDC/OAuth 2.0, JWKS, validación de ID token, UserInfo, refresh,
  revocación, logout, cifrado de tokens, cookies `__Host-`, CSRF de doble envío y comprobación de
  `Origin` en NeoSDK `0.2.0` (`neoid` + `session`). Se eliminan de NeoHub las copias propias de
  `reqwest`/`jsonwebtoken`, criptografía AES-GCM/HKDF y construcción de cookies; NeoHub conserva
  sus tablas `login_requests`/`hub_sessions`, revalidación, ámbito y auditoría.
- La discovery de NeoID se inicializa de forma perezosa (`OnceCell` compartida) para que el
  servidor no dependa de NeoID al arrancar.
- Los tests de integración de identidad se dividen en `tests/auth/{flow,faults,guards}` y
  `tests/auth/support/{mock,harness}` para mantener cada fichero dentro del límite de 600 líneas.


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
