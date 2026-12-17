# Contrato NeoID ↔ NeoHub

NeoID es la autoridad de identidad y autorización. Este documento fija qué se registra, qué se
solicita, qué se valida y qué no existe todavía. Está contrastado con el código de NeoID `0.5.0`
(`v0.5.0-50-g44a0f1c`), no solo con su documentación.

## Registro de la aplicación

| Campo | Valor |
|---|---|
| `slug` | `neohub` (inmutable; prefijo obligatorio de sus permisos) |
| Organización | `homelab` |
| `access_policy` | `roles` |
| `client_id` | `neohub` |
| `client_type` | **confidential**, `client_secret_basic` |
| `require_pkce` | `true` (NeoID exige PKCE siempre) |
| Redirect | `https://hub.home.arpa/v1/auth/callback` |
| Post-logout | `https://hub.home.arpa/` |
| TTL de acceso | 600 s (valor por defecto; no configurable por API) |
| Secreto | Solo en backend, montado como secreto de Docker; nunca en el frontend |

## Permisos y roles

Permisos (catálogo congelado antes del alta, porque NeoID no permite añadirlos después):

`neohub.app.read`, `neohub.app.manage`, `neohub.service.read`, `neohub.service.manage`,
`neohub.health.read`, `neohub.health.manage`, `neohub.integration.read`,
`neohub.integration.manage`, `neohub.activity.read`, `neohub.settings.manage`, `neohub.admin`.

| Rol | Permisos |
|---|---|
| `neohub-viewer` | todos los `*.read` |
| `neohub-operator` | viewer + `app.manage`, `service.manage`, `health.manage`, `integration.manage` |
| `neohub-admin` | operator + `settings.manage`, `admin` |

Cada permiso se expone como scope OAuth con la misma clave. Los roles son de la organización
`homelab`; no existen roles por aplicación.

## Implementación

NeoHub consume NeoSDK `0.3.1` (`neoid` + `session`): discovery, URL de autorización, canje,
JWKS, validación de ID token, UserInfo, refresh, revocación, logout, `TokenCipher`,
`SessionCookieConfig` y verificación de CSRF/`Origin` viven en el SDK. `neohub-identity` conserva
las tablas `login_requests`/`hub_sessions`, la política de revalidación y la auditoría. La
discovery se inicializa de forma perezosa para no acoplar el arranque del servidor a NeoID.

## Flujo

1. `GET /v1/auth/login` genera `state`, `nonce` y `code_verifier` (cifrado en BD).
2. Redirección a `/oauth2/authorize` con `response_type=code`, PKCE `S256`, `state`, `nonce`,
   `neoid_organization=homelab` y todos los scopes `neohub.*`.
3. NeoID autentica, resuelve la membresía, aplica la política `roles`, calcula permisos y pide
   consentimiento si hay scopes nuevos.
4. Callback: se valida `state`, se canjea el código con `client_secret_basic` y se valida el ID
   token (RS256, `iss`, `aud`, `nonce`).
5. NeoHub crea su sesión opaca y guarda los tokens cifrados. El navegador solo recibe la cookie.
6. Revalidación periódica con UserInfo (`sub`, `org`, `org_id`, `permissions`); `aal`, `amr`,
   `auth_time` y `sid` se toman del ID token validado. Un cambio de `sub`, `org` u `org_id`
   revoca la sesión local.
7. El refresh se rota en cada uso; si NeoID lo rechaza o reutiliza, la sesión local se revoca.
8. El logout revoca el refresh en NeoID, invalida la sesión local y redirige a
   `end_session_endpoint` con `id_token_hint` y `post_logout_redirect_uri`. La consola solicita
   la respuesta JSON (`logout_url`) y navega a esa URL tras limpiar la sesión.

## Claims utilizados

| Claim | Uso |
|---|---|
| `sub` | Identidad del actor y clave de auditoría |
| `org`, `org_id` | Ámbito; nunca se acepta del cuerpo |
| `permissions` | Guard por ruta |
| `aal`, `acr`, `auth_time` | Step-up de operaciones sensibles |
| `sid` | Correlación con la sesión del OP |
| `name`, `email` (ID token/UserInfo) | Menú de cuenta; el access token no los lleva |
| `aal`, `amr`, `auth_time`, `sid` (ID token) | Step-up, trazabilidad y revocación local |

## Validación

- Firma RS256 con `kid` del JWKS; se rechaza cualquier otro `alg`.
- `iss` exacto, `aud` = `neohub`, `exp`/`iat` con skew ≤60 s, `nonce` en el ID token.
- El access token no se usa contra las APIs de NeoID: esas rutas exigen cookie de sesión y
  membresía, no bearer.
- Sin introspección disponible, la revocación se detecta con UserInfo (que sí comprueba `jti` y
  sesión) y con la caducidad del access token.

## Errores

| Situación | Respuesta |
|---|---|
| Sin sesión | 401 y redirección a login |
| Sesión caducada o revocada | 401, sesión destruida, aviso distinto de "sin permiso" |
| Permiso insuficiente | 403 `problem+json` con `required_permission` |
| `access_denied` del OP | Página que explica la política de la aplicación |
| Refresh inválido o reutilizado | Sesión revocada y nuevo login |

## Carencias y evolución propuesta en NeoID

| # | Carencia (evidencia) | Efecto | Evolución |
|---|---|---|---|
| G1 | `applications.organization_id` obligatorio (`migrations/0020`) | v1 mono-organización | `application_organizations` o app de plataforma |
| G2 | `permissions` excluye permisos de plataforma (ADR-0009) | No hay operador global en el token | Scope `neoid.platform` + claim opt-in |
| G3 | `max_age` no se parsea y `prompt` solo admite `consent\|none` (`authorize.rs`) | No se puede forzar reautenticación | Soportar `max_age`/`acr_values` |
| G4 | Sin `client_credentials` ni introspección | Sin llamadas máquina-a-máquina | Solo con caso de uso y ADR |
| G5 | Sin ciclo de vida de clientes (rotar secreto, redirects, TTL, disable) | Rotación manual con cliente nuevo y deshabilitación por SQL ([runbook](../deploy/neoid-runbook.md)) | API de clientes (NeoID #205) |
| G6 | `permissions` se rellena solo si se piden los scopes de permiso (`token.rs:305-310`) | `neoid.permissions` no basta | Alinear código y ADR-0009 |
| G7 | Sin metadatos de aplicación (URL, icono, versión) | Correcto: los posee NeoHub | Ninguna; frontera deliberada |

## Invariantes

1. NeoHub nunca crea ni modifica identidades, organizaciones, membresías, roles o clientes.
2. Ningún permiso de NeoHub se concede fuera de NeoID.
3. Cambiar permisos no invalida tokens ya emitidos: se aplica en la siguiente emisión o refresh
   (TTL 10 min).
4. Si NeoID no está disponible, NeoHub no permite login; las aplicaciones siguen operando.
