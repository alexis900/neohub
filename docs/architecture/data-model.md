# Modelo de datos

PostgreSQL 17, migraciones forward-only. Todas las tablas usan UUIDv7 como clave primaria.

## Directorio

```text
applications            id, slug, name, summary, description_md, homepage_url, docs_url,
                        icon_url, status, owner_organization_id, neoid_application_slug,
                        distribution_package, labels text[], revision, created_at, updated_at
application_releases    id, application_id, version, channel, released_at, notes_url, source,
                        created_at
environments            id, key, name, description, revision, created_at, updated_at
installations           id, application_id, environment_id, organization_ref, base_url,
                        status, installed_version, installed_at, revision, created_at, updated_at
```

- `slug`: único, inmutable y estable. Convención: coincide con el `client_id` de NeoID cuando la
  aplicación lo tiene, pero no hay FK entre ambos sistemas.
- `status`: `draft`, `available`, `installed`, `retired`, `hidden`. **`installed` es derivado** de
  la existencia de instalaciones activas; no se almacena como booleano duplicado.
- `owner_organization_id` y `organization_ref`: referencias al `org_id` de NeoID. NeoHub no crea ni
  modifica organizaciones.
- `neoid_application_slug`: enlace al registro OIDC. NeoHub no copia scopes, clientes ni roles.
- `distribution_package`: referencia al paquete en NeoStore/NeoDock. NeoHub no aloja artefactos.
- `slug` se valida con `^[a-z][a-z0-9-]{0,62}$`, rechaza nombres reservados (`admin`, `api`,
  `auth`…) y es único global; un trigger de PostgreSQL rechaza además cualquier cambio aunque se
  intente por SQL directo. Un alta concurrente con el mismo slug termina en un único registro
  (`INSERT ... ON CONFLICT DO NOTHING`).
- `environments` es global con semilla `homelab` y `laboratory`; las instalaciones sí pertenecen a
  la organización de la sesión (`organization_ref`).
- `revision` lo incrementa el trigger `directory_touch_revision` en cada `UPDATE` y alimenta
  `ETag`/`If-Match`.
- `application_releases` se borra en cascada con su aplicación; `installations` usa
  `ON DELETE RESTRICT` tanto para la aplicación como para el entorno, de modo que las
  dependencias no se pierden por accidente.
- Los estados almacenados son `draft`, `available`, `retired` y `hidden`; `installed` solo existe
  como estado efectivo calculado. Retirar la última instalación activa devuelve la aplicación a su
  estado almacenado sin escribir `status`.

## Servicios

```text
services                id, application_id, key, kind, name, description, capabilities jsonb,
                        revision, created_at, updated_at
service_instances       id, service_id, installation_id, base_url, status,
                        version_detected, last_seen_at, labels text[],
                        revision, created_at, updated_at
```

- `kind`: `api`, `web`, `worker`, `oidc`, `proxy`.
- `capabilities`: lista documentada de cadenas (`health`, `meta`, `openapi`, `catalog`). No se
  infiere: la declara el operador y se contrasta con la sonda. Un valor desconocido se rechaza en
  validación y en `CHECK` de PostgreSQL.
- `key` es única por aplicación (`^[a-z][a-z0-9-]{0,62}$`); borrar una aplicación elimina sus
  servicios en cascada y borrar un servicio elimina sus instancias.
- **URL única en la instancia:** el servicio no tiene URL; `service_instances.base_url` es el
  endpoint concreto de esa instancia y la instalación conserva la URL base de la aplicación. No
  se duplica el campo en `services`.
- Una instancia pertenece a una instalación de la misma aplicación (trigger
  `service_instances_match_application`) y del ámbito `organization_ref` de la sesión. La
  instalación usa `ON DELETE RESTRICT` para no perder instancias por accidente.
- `revision` lo incrementa `directory_touch_revision` en cada `UPDATE` y alimenta `ETag`/`If-Match`.
- `last_seen_at` y `version_detected` los actualizará el motor de sondas; de momento se pueden
  declarar al crear o actualizar la instancia.

## Salud

```text
health_checks           id, service_instance_id, name, kind, method, path, expected_status,
                        interval_s, timeout_ms, enabled, created_by
health_results          id, check_id, checked_at, outcome, http_status, latency_ms,
                        version_detected, tls_not_after, error_class
```

- `outcome`: `up`, `degraded`, `down`, `error`.
- `health_results` tiene retención configurable (30 días por defecto) y agregados por ventana.
- `tls_not_after` alimenta el aviso de caducidad del certificado interno.

## Integraciones

```text
integrations            id, key, source_application_id, target_application_id, kind, direction,
                        status, contract jsonb
integration_secrets     id, integration_id, name, ciphertext, nonce, key_version
```

- `contract` valida contra un esquema JSON versionado: modo de autenticación, scopes, endpoints y
  límites. Es documentación ejecutable, no un proxy.
- Los secretos se cifran con AES-256-GCM, HKDF-SHA-256 y AAD ligado a fila; la API solo permite
  escritura, nunca lectura.

## Identidad y sesión

```text
hub_sessions            id, token_hash, csrf_hash, subject, organization_id, organization_slug,
                        permissions text[], aal, amr text[], auth_time, nonce, sid,
                        display_name, email, access_token_enc, refresh_token_enc,
                        id_token_enc, issued_at, revalidated_at, access_expires_at,
                        idle_expires_at, expires_at, revoked_at
login_requests          id, state, nonce, pkce_verifier_enc, return_to, expires_at
```

- `token_hash` y `csrf_hash` son SHA-256; el navegador solo lleva el token opaco y el token
  CSRF de doble envío.
- `pkce_verifier_enc` y los tres campos `*_token_enc` se cifran con AES-256-GCM, HKDF-SHA-256 y
  el UUID de la fila como AAD.
- Los tokens de NeoID nunca se envían al navegador: viven cifrados en la fila de sesión.

## Auditoría y configuración

```text
audit_events            id, at, actor_sub, organization_ref, action, target, result,
                        request_id, hash, prev_hash
audit_chain_head        id, last_hash, updated_at
settings                key, value jsonb, updated_at, updated_by
```

`audit_events` es append-only por trigger y permisos de base de datos; nunca se actualiza ni se
borra. `audit verify` recalcula la cadena.

## Invariantes

1. Toda consulta de negocio filtra por `organization_ref` de la sesión; nunca por un valor del
   cuerpo.
2. `applications.slug` no cambia tras la creación.
3. Una instalación pertenece a una aplicación y a un entorno existentes.
4. Una sonda solo referencia una instancia registrada y un objetivo allowlisted.
5. Ningún secreto se serializa en respuestas ni se escribe en logs.
6. `installed` se calcula, no se escribe.
