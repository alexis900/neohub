# Arquitectura

## Contexto

NeoHub es un servicio independiente que observa y documenta el ecosistema. No participa en el
flujo de autenticación de otras aplicaciones ni en su tráfico de negocio: solo inicia peticiones
salientes de sondeo y redirige al navegador a NeoID para el login.

```text
                    ┌─────────────────────────────────────┐
 Navegador ─TLS────► │ Caddy  hub.home.arpa                │
                    │  /app/* → web/dist (SPA NeoUI)      │
                    │  /v1/*  → neohub:8080               │
                    └───────────────┬─────────────────────┘
                                    │
                  ┌─────────────────▼──────────────────────────┐
                  │ neohub (axum · 1 binario)                  │
                  │  api │ identity │ directory │ services     │
                  │  health │ integrations │ audit │ settings  │
                  └───────┬──────────────────────┬─────────────┘
                          │ SQL                  │ HTTPS saliente
                 ┌────────▼────────┐    ┌────────▼──────────────────────┐
                 │ postgres 17     │    │ NeoDNS  /healthz /v1/system/* │
                 │ (solo NeoHub)   │    │ NeoLists /healthz /readyz/meta│
                 └─────────────────┘    │ NeoStore /api/v1/catalog      │
                                        └───────────────────────────────┘
                          ▲
                          │ OIDC (code + PKCE + client_secret)
                 ┌────────┴────────┐
                 │ NeoID           │ identidad · org · permisos
                 └─────────────────┘
```

## Principios

1. **Monolito modular.** Un binario, PostgreSQL como única dependencia de estado, límites de
   módulo verificados en CI.
2. **Identidad delegada.** NeoID emite la identidad, la organización activa y los permisos
   `neohub.*`. NeoHub mantiene solo su propia sesión de aplicación.
3. **El registro es el producto.** Aplicaciones, servicios, instancias y contratos son datos
   estructurados con API estable, no una vista sobre otros sistemas.
4. **Observador, no intermediario.** Las aplicaciones no llaman a NeoHub; NeoHub no proxya su
   tráfico y no comparte base de datos.
5. **Deny by default.** Autorización explícita por ruta, ámbito de organización derivado de la
   sesión y auditoría de denegaciones.

## Responsabilidades

| Capacidad | NeoID | NeoHub | Aplicación |
|---|---|---|---|
| Identidades, contraseñas, MFA | Autoridad | Solo recibe `sub` | Delega |
| Organizaciones y membresías | Autoridad | Referencia (`org_id`) | Puede tener su propio tenant |
| Roles y permisos | Autoridad | Declara `neohub.*` y los consume | Declara su catálogo |
| Registro OIDC (cliente, scopes) | Autoridad | Enlaza por slug | Consume |
| Metadatos de producto | No existe | Autoridad | Publica o expone |
| Instalaciones y entornos | No existe | Autoridad | Reporta versión |
| Disponibilidad | No existe | Observador | Expone `/healthz` |
| Contratos de integración | No existe | Autoridad documental | Implementa su lado |
| Auditoría | La suya | La suya, con cadena | La suya |

## Flujo de una petición

1. Proxy → cabeceras de seguridad y límite de cuerpo.
2. Request ID, tracing y métricas.
3. Validación de entrada (tamaño, tipo, forma).
4. Autenticación: cookie de sesión opaca (no hay bearer en el navegador).
5. Resolución del ámbito: `org_id`, permisos y `aal` desde la sesión.
6. Autorización: permiso exigido por el handler.
7. Servicio de dominio en una transacción.
8. Evento de auditoría (éxito o denegación).
9. Respuesta JSON o `problem+json`, sin filtrar detalles internos.

## Despliegue

Docker Compose con tres servicios: `postgres`, `neohub` (UID 65532) y `caddy`. Secretos en
`deploy/secrets/`. Migración explícita, nunca al arrancar. La consola se sirve desde el mismo
origen para simplificar cookies, CSRF y CSP.

## Límites deliberados

- Sin microservicios, Kubernetes, service mesh, bus de eventos ni API gateway.
- Sin copia de datos de negocio de las aplicaciones.
- Sin usuarios, roles ni permisos propios.
- Sin auto-registro de aplicaciones en v1: el alta es administrativa y auditada.
