# Roadmap

Hitos pequeños y verificables. Cada hito tiene una puerta de salida objetiva; no se avanza sin
cumplirla. Las issues viven en GitHub y son la fuente de verdad del trabajo pendiente.

```text
H0 ─► H1 ─► H2 ─► H3 ─► H4 ─► H5 ─► H6 ─► H7 (diferido)
```

## H0 — Fundaciones (0.0.1)

**Objetivo:** esqueleto operable y verificable, sin lógica de negocio.

- Workspace Cargo, toolchain fijada, lints (`unsafe` prohibido, `missing_docs`), `deny.toml`.
- Configuración validada con fallo rápido, TOML y `NEOHUB_*`/`_FILE`.
- PostgreSQL, migraciones forward-only y comando `migrate` idempotente con advisory lock.
- `problem+json`, request ID, tracing, `/healthz`, `/readyz`, `/metrics`.
- Auditoría append-only con cadena SHA-256 y `audit verify`.
- CI: fmt, clippy, test, deny, `check-arch` y drift de OpenAPI.

**Puerta:** `docker compose up` sano desde un host limpio; migración desde base vacía; CI verde;
`check-arch` detecta una violación de prueba.

## H1 — Identidad y contrato NeoID (0.1.0)

**Objetivo:** login real y cero identidad propia.

- Contrato [NeoID ↔ NeoHub](docs/integrations/neoid.md) y alta de la aplicación `neohub` en NeoID.
- RP OIDC confidencial con PKCE, `state` y `nonce`; validación de ID token por JWKS.
- Sesión opaca en servidor, CSRF, revalidación vía UserInfo y refresh con rotación.
- Guard `neohub.*`, ámbito de organización desde la sesión y matriz rol × permiso.
- Logout RP-initiated y revocación.

**Puerta:** login y logout completos; 403 sin permiso; sesión revocada falla en la siguiente
petición; test cross-org; ninguna credencial de identidad almacenada por NeoHub.

## H2 — Registro de aplicaciones (0.2.0)

**Objetivo:** producto, release, entorno e instalación.

- Tablas y CRUD de aplicaciones, releases, entornos e instalaciones.
- `slug` inmutable; estado `installed` derivado de instalaciones activas.
- Enlace por slug a la aplicación de NeoID, sin copiar scopes, clientes ni roles.
- Listado y detalle en la consola.

**Puerta:** alta completa por API y consola; invariantes cubiertas por tests; toda escritura
auditada.

## H3 — Servicios e instancias (0.3.0)

**Objetivo:** modelo aplicación → servicio → instancia, con capacidades declaradas.

**Puerta:** una aplicación con dos servicios y tres instancias se representa sin campos ad hoc;
paginación por cursor y filtros estables.

## H4 — Salud (0.4.0)

**Objetivo:** observación segura de disponibilidad, versión y TLS.

- Motor de sondas HTTP/TCP sin redirects, con IP resuelta fijada y timeout acotado.
- Política anti-SSRF: allowlist de hosts, CIDR y puertos; bloqueo de loopback, link-local y
  metadata.
- Programador con jitter, concurrencia limitada y backoff; retención de resultados.
- Versión detectada, deriva frente a la release vigente y caducidad del certificado.
- Panel de salud en la consola.

**Puerta:** batería negativa SSRF en verde; caída simulada detectada en ≤2 intervalos; ningún
objetivo fuera de allowlist puede sondearse.

## H5 — Consola (0.5.0)

**Objetivo:** centro de operaciones usable, sobre NeoUI.

- AppShell, navegación, i18n es/en y menú de cuenta.
- Resumen del ecosistema, catálogo, actividad y auditoría.
- Accesibilidad AA, teclado completo y E2E de flujos críticos.

**Puerta:** axe sin violaciones críticas ni serias; E2E en verde; sin primitivas de interfaz
duplicadas.

## H6 — Integraciones (0.6.0)

**Objetivo:** contratos explícitos, no un gateway.

- Modelo declarativo de integraciones y secretos write-only.
- Alta de NeoDNS (enlaces y metadatos), NeoLists (`/v1/meta`) y NeoStore (catálogo).
- Inventario de contratos y límites por aplicación.

**Puerta:** cada integración documentada; la caída de una aplicación no degrada NeoHub ni a las
demás.

## H7 — Eventos (diferido)

**Objetivo:** outbox y webhooks firmados, solo si existen dos consumidores reales.

**Puerta:** spike con casos de uso aprobados antes de implementar. Sin él, no se empieza.
