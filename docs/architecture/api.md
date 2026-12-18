# API

REST versionada en `/v1`, OpenAPI generado desde el código y versionado en `docs/openapi.json`.
Respuestas de error en `problem+json` (RFC 9457), paginación por cursor y ETag en catálogo.

## Autenticación

Solo cookie de sesión opaca (`__Host-neohub_session` en producción). No se acepta
`Authorization: Bearer` en el navegador ni se exponen tokens de NeoID al cliente.

- `GET /v1/auth/login` inicia el flujo OIDC con PKCE, `state`, `nonce` y `return_to` interno.
- `GET /v1/auth/callback` valida el ID token, consulta UserInfo y crea la sesión opaca y la
  cookie CSRF de doble envío.
- `GET /v1/auth/session` devuelve los datos de cuenta, organización, permisos y el token CSRF;
  nunca devuelve tokens OIDC.
- `POST /v1/auth/logout` exige `Origin` y `X-CSRF-Token`, revoca el refresh en NeoID, invalida
  la sesión local y redirige al `end_session_endpoint`; si el cliente pide `application/json`,
  responde `200` con `{"logout_url": "..."}` (o `null`) para que la SPA navegue al logout.
- En mutaciones se exige `Origin` exacto y doble envío (`cookie` + `X-CSRF-Token`).
- Errores: 401 `urn:neohub:unauthenticated` o `urn:neohub:session-expired`; 403
  `urn:neohub:csrf` o `urn:neohub:forbidden` con `required_permission`; 503
  `urn:neohub:identity-unavailable` si NeoID no responde.

## Rutas

| Grupo | Rutas | Permiso |
|---|---|---|
| Auth | `GET /v1/auth/login`, `GET /v1/auth/callback`, `GET /v1/auth/session`, `POST /v1/auth/logout` | — |
| Resumen | `GET /v1/ecosystem/summary` | `neohub.app.read` |
| Aplicaciones | `GET/POST /v1/applications`, `GET/PUT/DELETE /v1/applications/{id}` | `neohub.app.read` / `neohub.app.manage` |
| Releases | `GET/POST /v1/applications/{id}/releases` | `neohub.app.read` / `neohub.app.manage` |
| Entornos | `GET/POST /v1/environments`, `GET/PUT/DELETE /v1/environments/{id}` | `neohub.app.read` / `neohub.app.manage` |
| Instalaciones | `GET/POST /v1/installations`, `GET/PUT/DELETE /v1/installations/{id}` | `neohub.app.read` / `neohub.app.manage` |
| Catálogo | `GET /v1/catalog` | `neohub.app.read` |
| Servicios | `GET/POST /v1/services`, `GET/PUT/DELETE /v1/services/{id}` | `neohub.service.read` / `neohub.service.manage` |
| Instancias | `GET/POST /v1/instances`, `GET/PUT/DELETE /v1/instances/{id}` | `neohub.service.read` / `neohub.service.manage` |
| Salud | `GET /v1/health/summary`, `GET /v1/instances/{id}/health` | `neohub.health.read` |
| Sondas | `GET/POST /v1/checks`, `POST /v1/checks/{id}/run` | `neohub.health.read` / `neohub.health.manage` |
| Integraciones | `GET/POST /v1/integrations`, `GET/PUT /v1/integrations/{id}` | `neohub.integration.read` / `neohub.integration.manage` |
| Secretos | `PUT /v1/integrations/{id}/secrets/{name}` | `neohub.integration.manage` |
| Actividad | `GET /v1/activity` | `neohub.activity.read` |
| Ajustes | `GET/PUT /v1/settings` | `neohub.settings.manage` |
| Operación | `GET /healthz`, `GET /readyz`, `GET /metrics`, `GET /openapi.json` | — (metrics no público) |

## Convenciones

- **Ámbito:** `organization_id` sale de la sesión. No se acepta en cuerpo ni en query.
- **Guard:** toda ruta protegida pasa por `with_permission(state, permiso, router)`; una ruta sin
  guard no recibe `CurrentPrincipal` y falla cerrada.
- **Denegación:** 403 con `problem+json` y `required_permission`; 404 para recursos de otra
  organización, sin revelar existencia.
- **Paginación:** `?limit=&cursor=`; `limit` máximo 100. Aplicaciones admite `q`, `status` y
  `label`; instalaciones admite `application_id`, `environment`/`environment_id` y `status`;
  servicios admite `application_id`, `kind`, `environment` y `q`; instancias admite
  `application_id`, `service_id`, `kind`, `environment`/`environment_id` y `status`. El orden es
  `id DESC` y el cursor es el último `id` visto, estable ante altas concurrentes.
- **Concurrencia:** los recursos editables exponen `ETag: "<revision>"`; `PUT` y `DELETE` exigen
  `If-Match` (428 si falta, 412 si está obsoleto).
- **Conflicto:** 409 `urn:neohub:conflict` para slug, release, entorno o clave de servicio
  duplicados y para borrar una aplicación, un entorno o una instalación con dependencias
  (instalaciones o instancias de servicio).
- **Step-up:** borrar una aplicación con instalaciones exige `neohub.app.manage` y step-up fresco
  (`aal >= 2`, `auth_time` ≤15 min); sin él devuelve 403 `urn:neohub:step-up-required`. Aun con
  step-up, las referencias de instalación se protegen y el borrado devuelve 409.
- **Validación:** 422 `urn:neohub:validation` con `errors` (`field` y `message`); nunca se refleja
  el valor recibido. `slug` es inmutable: cambiarlo devuelve 422. Servicios e instancias rechazan
  `kind` fuera de `api`/`web`/`worker`/`oidc`/`proxy`, capacidades fuera de
  `health`/`meta`/`openapi`/`catalog`, URLs con credenciales/query/fragment y una instalación que
  no pertenezca a la aplicación del servicio o a la organización de la sesión (404 si es ajena).
- **Estado derivado:** el `status` efectivo de una aplicación es `installed` cuando existe alguna
  instalación `active` de su organización, salvo que esté almacenada como `retired` o `hidden`.
- **OpenAPI:** `docs/openapi.json` se genera desde `crates/neohub-api/src/openapi.rs` e incluye
  todos los códigos de respuesta de cada ruta.
- **Límites:** cuerpo 1 MiB, timeout 15 s, `POST /v1/checks/{id}/run` limitado por objetivo.
- **Auditoría:** toda mutación y toda denegación generan evento.

## Fuera de la API

- No hay endpoint de usuarios, organizaciones, roles ni permisos: se enlaza a NeoID.
- No hay proxy hacia APIs de otras aplicaciones.
- No hay subida de artefactos.
- No hay webhooks de entrada en v1.
