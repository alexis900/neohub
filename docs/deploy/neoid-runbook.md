# Runbook: registro de NeoHub en NeoID y rotación del secreto

Este procedimiento cubre el alta de la aplicación `neohub`, la concesión de roles y la rotación
del cliente confidencial mientras NeoID no exponga todavía el ciclo de vida de clientes
([NeoID #205](https://github.com/alexis900/NeoID/issues/205)). El registro inicial está
trazado en [NeoID #209](https://github.com/alexis900/NeoID/issues/209).

## Invariantes

- El catálogo `neohub.*` se congela antes de crear la aplicación: NeoID no permite añadir
  permisos a una aplicación existente.
- El secreto se ve una sola vez, al crear el cliente, y solo vive en el backend
  (`NEOHUB_NEOID_CLIENT_SECRET` o `_FILE`). Nunca se copia a Git, tickets, logs ni consola web.
- NeoHub solo enlaza las identidades y roles de NeoID; no crea usuarios, organizaciones,
  membresías ni roles propios.
- Los permisos se solicitan como scopes (`openid profile email offline_access` + cada
  `neohub.*`) porque el claim `permissions` se rellena con los scopes pedidos.

## 1. Alta inicial

1. Confirmar que la organización `homelab` existe y que el operador tiene una sesión con
   permisos de administración en NeoID.
2. Crear la aplicación con `access_policy = roles` y los once permisos congelados:

   ```json
   POST /v1/organizations/{homelab_id}/applications
   {
     "slug": "neohub",
     "name": "NeoHub",
     "description": "Centro de operaciones del ecosistema Neo",
     "access_policy": "roles",
     "permissions": [
       "neohub.app.read",
       "neohub.app.manage",
       "neohub.service.read",
       "neohub.service.manage",
       "neohub.health.read",
       "neohub.health.manage",
       "neohub.integration.read",
       "neohub.integration.manage",
       "neohub.activity.read",
       "neohub.settings.manage",
       "neohub.admin"
     ]
   }
   ```

   La creación de la aplicación escribe el evento de auditoría `application.created` en la
   cadena de NeoID. Si la aplicación ya existe por una migración de NeoID, no se repite: se
   verifica con las consultas del paso 6.

3. Crear los roles de la organización con los permisos ya creados:

   ```json
   POST /v1/organizations/{homelab_id}/roles
   {"key": "neohub-viewer", "name": "NeoHub viewer",
    "permissions": ["neohub.app.read", "neohub.service.read", "neohub.health.read",
                    "neohub.integration.read", "neohub.activity.read"]}

   POST /v1/organizations/{homelab_id}/roles
   {"key": "neohub-operator", "name": "NeoHub operator",
    "permissions": ["neohub.app.read", "neohub.service.read", "neohub.health.read",
                    "neohub.integration.read", "neohub.activity.read",
                    "neohub.app.manage", "neohub.service.manage",
                    "neohub.health.manage", "neohub.integration.manage"]}

   POST /v1/organizations/{homelab_id}/roles
   {"key": "neohub-admin", "name": "NeoHub admin",
    "permissions": ["neohub.app.read", "neohub.service.read", "neohub.health.read",
                    "neohub.integration.read", "neohub.activity.read",
                    "neohub.app.manage", "neohub.service.manage",
                    "neohub.health.manage", "neohub.integration.manage",
                    "neohub.settings.manage", "neohub.admin"]}
   ```

4. Asociar los tres roles a la aplicación (`PUT /v1/organizations/{homelab_id}/applications/{app_id}`
   con `access_policy = "roles"` y `allowed_roles` con sus UUID).
5. Crear el cliente confidencial desde la API de NeoID (queda auditado como
   `oauth.client.created`):

   ```json
   POST /v1/organizations/{homelab_id}/applications/{app_id}/clients
   {
     "client_id": "neohub",
     "client_type": "confidential",
     "redirect_uris": ["https://hub.home.arpa/v1/auth/callback"],
     "post_logout_uris": ["https://hub.home.arpa/"],
     "allowed_scopes": [
       "openid", "profile", "email", "offline_access",
       "neohub.app.read", "neohub.app.manage",
       "neohub.service.read", "neohub.service.manage",
       "neohub.health.read", "neohub.health.manage",
       "neohub.integration.read", "neohub.integration.manage",
       "neohub.activity.read", "neohub.settings.manage", "neohub.admin"
     ],
     "require_pkce": true
   }
   ```

   Guardar el `secret` devuelto en el gestor de secretos del despliegue, por ejemplo
   `deploy/secrets/neoid_client_secret` (ignorado por Git) y montarlo como
   `NEOHUB_NEOID_CLIENT_SECRET_FILE`. Configurar en NeoHub:

   ```toml
   [neoid]
   issuer = "https://id.home.arpa"
   client_id = "neohub"
   organization = "homelab"
   # client_secret solo por NEOHUB_NEOID_CLIENT_SECRET o _FILE
   ```

6. Verificación previa al arranque (sin exponer secretos):

   ```sql
   SELECT a.id, a.slug, a.access_policy, o.slug AS organization
     FROM applications a JOIN organizations o ON o.id = a.organization_id
    WHERE a.slug = 'neohub';

   SELECT c.client_id, c.client_type, c.token_endpoint_auth_method,
          c.require_pkce, c.disabled_at, c.last_secret_rotated_at
     FROM oauth_clients c JOIN applications a ON a.id = c.application_id
    WHERE a.slug = 'neohub' ORDER BY c.created_at;

   SELECT r.key, r.kind, r.uri
     FROM client_redirect_uris r JOIN oauth_clients c ON c.id = r.client_id
    WHERE c.client_id = 'neohub' ORDER BY r.kind, r.uri;

   SELECT s.key
     FROM client_allowed_scopes s JOIN oauth_clients c ON c.id = s.client_id
    WHERE c.client_id = 'neohub' ORDER BY s.key;
   ```

   Debe haber un único cliente activo, sin comodines en redirect URIs, con PKCE y todos los
   scopes `neohub.*`.

7. Aplicar la migración de NeoHub (`neohub-server migrate`) y arrancar `serve` con la
   configuración anterior. El login es `GET /v1/auth/login`.

## 2. Rotación del secreto

Mientras no exista `POST .../clients/{id}/rotate-secret`, se rota sustituyendo el cliente:

1. Crear un cliente **nuevo** con la API del paso 5, por ejemplo `client_id = "neohub-20261216"`,
   con las mismas redirect URIs, post-logout, PKCE y scopes. La creación queda auditada en NeoID
   (`oauth.client.created`) y devuelve el secreto una sola vez.
2. Guardar el secreto nuevo en el gestor de secretos y actualizar
   `NEOHUB_NEOID_CLIENT_ID=neohub-20261216` y `NEOHUB_NEOID_CLIENT_SECRET_FILE`. No reescribir el
   fichero de secreto antiguo hasta completar la verificación.
3. Reiniciar NeoHub y verificar de extremo a extremo:
   - `GET /v1/auth/login` redirige a NeoID con `client_id = neohub-20261216`.
   - El callback crea sesión y `GET /v1/auth/session` devuelve permisos y organización.
   - Un usuario sin rol de NeoHub recibe `403` con la página de acceso denegado.
   - `POST /v1/auth/logout` revoca el refresh, invalida la sesión y redirige al logout de NeoID.
4. Deshabilitar el cliente anterior por SQL, en una transacción y con el DBA presente. Se
   revocan también sus refresh tokens activos; los access tokens existentes dejan de ser
   renovables y caducan como máximo en 10 minutos (NeoID no tiene introspección):

   ```sql
   BEGIN;

   WITH old_client AS (
       SELECT c.id
         FROM oauth_clients c
         JOIN applications a ON a.id = c.application_id
        WHERE a.slug = 'neohub' AND c.client_id = 'neohub'
   )
   UPDATE oauth_clients
      SET disabled_at = now()
    WHERE id IN (SELECT id FROM old_client)
      AND disabled_at IS NULL
   RETURNING id, client_id, disabled_at;

   UPDATE refresh_token_families
      SET revoked_at = now(), revoke_reason = 'client rotation'
    WHERE client_id = (SELECT id FROM oauth_clients WHERE client_id = 'neohub')
      AND revoked_at IS NULL;

   COMMIT;
   ```

   NeoID todavía no audita `disabled_at` por API; no se inserta a mano en `audit_events`
   porque rompería la cadena SHA-256. Registrar el ticket de cambio, el actor, la fecha y el
   resultado de las consultas siguientes, y cerrar el seguimiento en NeoID #205.

5. Comprobar que no quedan clientes activos de más y que no hay sesiones de NeoHub con tokens
   emitidos por el cliente anterior tras la caducidad del access token:

   ```sql
   SELECT c.client_id, c.disabled_at, c.last_secret_rotated_at
     FROM oauth_clients c JOIN applications a ON a.id = c.application_id
    WHERE a.slug = 'neohub' ORDER BY c.created_at;
   -- Exactamente una fila con disabled_at IS NULL y client_id = NEOHUB_NEOID_CLIENT_ID.
   ```

   En NeoHub, el historial de sesiones revocadas queda en `hub_sessions.revoked_at`; no se
   borran tokens ni filas para conservar la trazabilidad.

## 3. Rollback

Si la verificación del cliente nuevo falla:

1. Restaurar en NeoHub el `client_id` y el secreto anteriores (que no se han borrado todavía).
2. Reiniciar NeoHub y comprobar login, sesión y logout.
3. Si el cliente anterior llegó a deshabilitarse, reactivarlo y deshabilitar el nuevo por SQL:

   ```sql
   BEGIN;
   UPDATE oauth_clients SET disabled_at = NULL
    WHERE client_id = 'neohub' AND disabled_at IS NOT NULL;
   UPDATE oauth_clients SET disabled_at = now()
    WHERE client_id = 'neohub-20261216' AND disabled_at IS NULL;
   COMMIT;
   ```

4. Repetir la consulta de clientes activos: debe quedar exactamente uno, el restaurado. Una vez
   confirmado, eliminar el secreto descartado del gestor y del despliegue.

## 4. Referencias

- [Contrato NeoID ↔ NeoHub](../integrations/neoid.md)
- [Controles de seguridad](../security/controls.md)
- NeoID #205: ciclo de vida de clientes OAuth
- NeoID #209: registro de la aplicación `neohub`
