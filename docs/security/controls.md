# Controles de seguridad

Contrato de seguridad de NeoHub. Toda implementación debe poder rastrearse a esta tabla y toda
excepción exige ADR.

## Identidad y sesión

| Control | Implementación |
|---|---|
| Cliente OIDC | Confidencial, `client_secret_basic`, PKCE S256 obligatorio (NeoID lo exige siempre) |
| Validación de ID token | RS256 con `kid`, `iss` exacto, `aud` = `neohub`, `exp`/`iat` con skew ≤60 s, `nonce` |
| JWKS | Caché con TTL, refresco ante `kid` desconocido, sin confiar en `jku`/`x5u` |
| Sesión | 256 bits opacos, hash SHA-256 en BD, cookie `__Host-` `HttpOnly` `Secure` `SameSite=Lax` |
| Vida de sesión | 30 min idle / 12 h absoluta; rotación al login; revocación individual |
| Revalidación | UserInfo cada 30–60 s y antes de operaciones sensibles; `sub`/`org` distintos ⇒ revocar |
| Refresh | Rotación en cada uso; fallo o reutilización ⇒ revocar sesión local |
| Logout | Revocar refresh en NeoID, `end_session_endpoint` y borrar sesión |
| Tokens | Nunca llegan al navegador; cifrados en la fila de sesión con AES-256-GCM |

## Autorización

| Control | Implementación |
|---|---|
| Modelo | Permisos `neohub.*` calculados por NeoID; NeoHub solo comprueba |
| Guard | Middleware por ruta con permiso declarado; ruta sin guard = fallo de autorización |
| Ámbito | `organization_id` desde la sesión; ignorado si llega en cuerpo o query |
| Denegación | 403 con `required_permission`; 404 para recursos de otra organización |
| Step-up | Operaciones destructivas exigen `aal=2` y `auth_time` ≤15 min; si no, se deniega |
| Tests | Matriz rol × permiso y denegación cross-org en CI |
| Directorio | Toda consulta de aplicaciones e instalaciones filtra por la organización de la sesión; validación de URLs sin credenciales, etiquetas acotadas y slug reservado; mutaciones y denegaciones auditadas |
| Concurrencia | `If-Match` obligatorio en `PUT`/`DELETE` de recursos editables; `ETag` derivado de una revisión atómica en PostgreSQL |
| Step-up de directorio | Borrar una aplicación con instalaciones exige `aal=2` y `auth_time` ≤15 min además de `neohub.app.manage`; las referencias siguen protegidas con `ON DELETE RESTRICT` |

## Sesión web

| Control | Implementación |
|---|---|
| CSRF | `SameSite=Lax` + validación estricta de `Origin` + token doble en mutaciones |
| CORS | Deshabilitado (mismo origen); nunca `*` con credenciales |
| Cabeceras | CSP sin `unsafe-inline`, `frame-ancestors 'none'`, `nosniff`, `Referrer-Policy` |
| Open redirect | `return_to` solo rutas relativas internas allowlisted |
| Límites | Cuerpo 1 MiB, timeout 15 s, rate limit en login y ejecución manual de sondas |

## Secretos

| Control | Implementación |
|---|---|
| Almacenamiento | TOML + `NEOHUB_*` y `_FILE`; master key ≥32 bytes |
| Cifrado | AES-256-GCM, HKDF-SHA-256, AAD ligado a fila y `key_version` |
| Rotación | `keys rotate` / `keys reencrypt` / `keys verify`, con solapamiento |
| Exposición | Secretos de integración write-only; nunca en respuestas, logs ni consola |
| Repositorio | `.env`, `deploy/secrets/` y material criptográfico ignorados |

## Sondeo seguro (anti-SSRF)

Este es el control más delicado: una sonda es una petición HTTP saliente que un operador puede
dirigir a una dirección interna.

1. **Solo objetivos registrados.** La URL de la sonda se construye a partir de una instancia dada de
   alta; no se acepta una URL libre del usuario.
2. **Esquema y forma.** Solo `http`/`https`, sin credenciales embebidas, sin fragmentos y con
   longitud acotada.
3. **Resolución y fijación.** Se resuelve el nombre, se valida cada IP y se conecta a la IP
   resuelta con la cabecera `Host` original; no se vuelve a resolver.
4. **Rangos prohibidos.** Loopback, link-local, multicast, unspecified y metadata
   (`169.254.169.254`) siempre bloqueados. Rangos privados solo si están en
   `NEOHUB_PROBE_CIDRS`, y puertos solo si están en `NEOHUB_PROBE_PORTS`.
5. **Sin redirects.** Se rechaza cualquier `3xx`; no se sigue `Location`.
6. **Límites.** Timeout 5 s, respuesta ≤256 KiB, sin proxy de entorno, sin TLS inseguro.
7. **Autorización.** Solo `neohub.health.manage` registra o edita objetivos; la ejecución manual está
   limitada por objetivo y auditada.
8. **Defensa en profundidad.** Política de red de salida que solo permite los destinos declarados.

## Observabilidad y auditoría

| Control | Implementación |
|---|---|
| Auditoría | Append-only por trigger y permisos, cadena SHA-256, `audit verify`, export |
| Logs | JSON con request ID; sin tokens, cookies, secretos ni PII innecesaria |
| Métricas | `/metrics` solo en red interna; sin etiquetas de alta cardinalidad |
| Readiness | Comprueba PostgreSQL y migraciones aplicadas; nunca llama a terceros |

## Multi-organización

v1 es mono-organización. Aun así, toda tabla de negocio lleva `organization_ref` y toda consulta se
filtra por la sesión, con test cross-org, para que la evolución multi-organización no requiera
reescribir el modelo. La limitación se documenta en
[ADR-0005](../adr/0005-v1-scope.md).
