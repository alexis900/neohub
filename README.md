# NeoHub

**Centro de operaciones e integración del ecosistema Neo.** Registra aplicaciones, servicios e
instancias, comprueba su disponibilidad y documenta los contratos de integración entre ellas. No
es un proveedor de identidad, ni un framework visual, ni una biblioteca compartida.

- **Estado:** H0–H2 implementados (fundaciones, identidad OIDC y registro de aplicaciones);
  cambios de H1/H2 en `[Unreleased]` de [CHANGELOG.md](CHANGELOG.md). El alcance completo está en
  [Roadmap.md](Roadmap.md) y [docs/scope.md](docs/scope.md).
- **Dominio previsto:** `hub.home.arpa` (pendiente de confirmar frente a `hub.homelab.arpa`).
- **Licencia:** Apache-2.0.

## Qué es y qué no es

| Es | No es |
|---|---|
| Registro operativo de aplicaciones, servicios e instancias | Un IdP ni un servidor de sesiones de identidad |
| Observador de disponibilidad y versión | Un sistema de monitorización con alertas y guardias |
| Catálogo curado del ecosistema | Una tienda de aplicaciones ni un repositorio de artefactos |
| Documentación viva de contratos de integración | Un API gateway ni un bus de eventos |
| Consola de administración del ecosistema | Una consola de usuarios, organizaciones o roles |

## Principios

1. **NeoID es la autoridad de identidad y autorización.** NeoHub no crea usuarios, no guarda
   contraseñas y no implementa roles ni permisos propios. Consume `neohub.*` del token.
2. **Las aplicaciones son autónomas.** NeoHub no está en su camino de autenticación ni de datos.
   Si NeoHub cae, NeoDNS, NeoLists y NeoStore siguen funcionando.
3. **Registro, no duplicación.** Los metadatos que ya posee una aplicación (versión, catálogo,
   distribución) se enlazan; no se copian ni se reimplementan.
4. **Monolito modular.** Un binario, PostgreSQL propio y límites de módulo verificados.
5. **Deny by default.** Cada ruta declara permiso; el ámbito de organización sale de la sesión.
6. **Sondeo seguro.** Solo se comprueban objetivos registrados y allowlisted; nunca URLs
   arbitrarias de usuario.

## Documentación

| Documento | Contenido |
|---|---|
| [Roadmap.md](Roadmap.md) | Hitos H0–H7 con puertas de salida |
| [docs/scope.md](docs/scope.md) | Alcance, exclusiones y no objetivos de v1 |
| [docs/architecture/overview.md](docs/architecture/overview.md) | Componentes, responsabilidades y flujo |
| [docs/architecture/modules.md](docs/architecture/modules.md) | Módulos y dirección de dependencias |
| [docs/architecture/data-model.md](docs/architecture/data-model.md) | Tablas e invariantes |
| [docs/architecture/api.md](docs/architecture/api.md) | Superficie HTTP y convenciones |
| [docs/security/controls.md](docs/security/controls.md) | Controles de seguridad, incluida la política anti-SSRF |
| [docs/security/threat-model.md](docs/security/threat-model.md) | Activos, actores y amenazas |
| [docs/integrations/neoid.md](docs/integrations/neoid.md) | Contrato NeoID ↔ NeoHub |
| [docs/integrations/applications.md](docs/integrations/applications.md) | Superficies de observación por aplicación |
| [docs/adr/](docs/adr/) | Decisiones de arquitectura |

## Ecosistema

| Proyecto | Rol | Integración con NeoHub |
|---|---|---|
| NeoID | Identidad, organizaciones, roles y permisos | OIDC (code + PKCE) y permisos `neohub.*` |
| NeoSDK | Biblioteca de integración compartida | Cliente OIDC/NeoID, cliente HTTP, CSRF/cookies y cifrado de tokens (`0.2.0`) |
| NeoDNS | Gestión DNS del homelab | Enlaces y metadatos; `/healthz`, `/v1/system/info` |
| NeoLists | Listas y tareas offline-first | `/healthz`, `/readyz`, `/v1/meta` |
| NeoStore / NeoDock | Distribución de apps Android | Enlace de catálogo; no se replica |
| NeoUI | Framework visual compartido | Consola de NeoHub |
