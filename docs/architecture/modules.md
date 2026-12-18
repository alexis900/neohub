# Módulos y dependencias

Un solo binario con módulos que no se saltan su frontera. La allowlist se verificará con
`cargo xtask check-arch`, igual que en NeoID.

| Módulo | Responsabilidad | Puede depender de |
|---|---|---|
| `neohub-core` | Tipos base, errores, configuración, IDs, reloj, cifrado, cliente HTTP con política SSRF | — |
| `neohub-identity` | Orquestación de login, tablas `login_requests`/`hub_sessions`, revalidación, guard `neohub.*` y ámbito; OIDC, criptografía, cookies y CSRF delegados en NeoSDK | core, NeoSDK (`neoid` + `session`) |
| `neohub-directory` | Aplicaciones, releases, entornos e instalaciones; validación, estado `installed` derivado y persistencia SQL | core |
| `neohub-services` | Servicios, instancias, capacidades y persistencia SQL | core |
| `neohub-health` | Motor de sondas, programador, resultados y retención | core |
| `neohub-integrations` | Contratos de integración y secretos cifrados | core |
| `neohub-audit` | Registro append-only y cadena de integridad | core |
| `neohub-settings` | Configuración de instancia persistida | core |
| `neohub-api` | Routers, DTOs, middleware y OpenAPI | todos |
| `neohub-server` | Composition root: configuración, jobs y apagado | api |

## Reglas

1. `core` no depende de ningún otro módulo del workspace.
2. `health` no conoce `directory`: recibe objetivos ya resueltos por `api`. Así el motor de sondas
   es testeable y la política SSRF queda aislada.
3. `identity` no conoce datos de negocio: emite un principal (subject, organización, permisos,
   `aal`) que el resto consume. No reimplementa OIDC, JWKS, cifrado de tokens, cookies ni CSRF:
   esas primitivas vienen de NeoSDK (`neosdk::neoid` y `neosdk::session`).
4. `api` es el único que compone módulos; ningún módulo de dominio llama a otro por HTTP.
5. `server` es el único que lee configuración y arranca jobs.
6. Una arista nueva exige actualizar este documento y la allowlist; `check-arch` falla si no.

## Prohibiciones

- Escribir tablas de otro módulo.
- Importar `sqlx` fuera del módulo propietario y de `core`/`server`.
- Llamar a NeoID desde un handler: la verificación de token vive en `identity`.
- Resolver una URL de sondeo fuera de `health`.
