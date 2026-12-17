# NeoHub — Guía del repositorio

NeoHub es el centro de operaciones e integración del ecosistema Neo. Registra aplicaciones,
servicios e instancias, comprueba disponibilidad y documenta contratos de integración. **No** es
un proveedor de identidad, un framework visual ni una biblioteca compartida.

## Estado

Planificación. El repositorio contiene documentación y el backlog; no hay código, migraciones ni
despliegue. El alcance está en [Roadmap.md](Roadmap.md) y [docs/scope.md](docs/scope.md).

## Reglas permanentes

1. **Issue primero.** No se implementa nada sin una issue con objetivo y criterios de aceptación
   verificables. GitHub Issues es la fuente de verdad; no hay una hoja de ruta paralela.
2. **Rama por tarea.** `feat/`, `fix/`, `docs/`, `refactor/`, `security/`, `audit/`. No se trabaja
   sobre `main`.
3. **NeoID manda en identidad.** No se crean usuarios, contraseñas, organizaciones, membresías,
   roles ni sesiones de identidad propias. La autorización consume `neohub.*` del token.
4. **Aplicaciones autónomas.** NeoHub nunca entra en el camino de autenticación ni de datos de
   otra aplicación. Si NeoHub cae, las aplicaciones siguen operando. La integración con NeoID y
   las primitivas de sesión se consumen de NeoSDK; no se duplican OIDC, JWKS, cifrado de tokens,
   cookies ni CSRF en NeoHub.
5. **Fronteras de módulos.** La dirección de dependencias de
   [docs/architecture/modules.md](docs/architecture/modules.md) se verifica con
   `cargo xtask check-arch`. Una arista nueva exige actualizar la allowlist.
6. **Deny by default.** Cada ruta declara su permiso; el ámbito de organización sale de la sesión,
   nunca del cuerpo. Toda consulta nueva necesita un test cross-org.
7. **Sondeo seguro.** Solo se comprueban objetivos registrados y allowlisted. Nunca se acepta una
   URL arbitraria del usuario. Ver [docs/security/controls.md](docs/security/controls.md).
8. **NeoUI no se duplica.** NeoHub no declara primitivas propias de interfaz; compone
   `@neoui/react`. Si falta un patrón, se propone a NeoUI.
9. **Migraciones forward-only**, numeradas, inmutables una vez publicadas. Los cambios destructivos
   usan expand/contract en releases distintas.
10. **Documentación viva.** Todo cambio de API, modelo de datos, seguridad o despliegue actualiza
    su documento o añade un ADR. El CHANGELOG se actualiza en el mismo PR, en `[Unreleased]`.
11. **Secretos fuera del repositorio.** Nunca se commitean claves, tokens, contraseñas ni `.env`.
    Los logs no contienen secretos ni PII innecesaria. Ningún fichero `.rs` supera las 600 líneas
    (`cargo run -p xtask -- check-lines`).
12. **Idioma.** Documentación y textos de producto en español. Identificadores, tablas, columnas,
    permisos y código en inglés. La UI recibe las cadenas de la aplicación; los catálogos estarán en
    `web/src/locales/{es,en}.ts` y todo texto visible pasará por `t(...)`.

## Mapa previsto

- `crates/neohub-core`: tipos, errores, configuración, cifrado y cliente HTTP con política SSRF.
- `crates/neohub-identity`: RP OIDC, sesiones, guard y ámbito.
- `crates/neohub-directory`: aplicaciones, releases, entornos e instalaciones.
- `crates/neohub-services`: servicios e instancias.
- `crates/neohub-health`: motor de sondas, programador y resultados.
- `crates/neohub-integrations`: contratos y secretos write-only.
- `crates/neohub-audit`: append-only con cadena.
- `crates/neohub-api` y `crates/neohub-server`.
- `migrations/`, `web/`, `deploy/`, `docs/`, `xtask/`.

## Verificación

Cuando exista código, el orden de CI será:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo xtask check-arch
cargo deny check
```

Los tests de base de datos usarán `TEST_DATABASE_URL` con PostgreSQL 17 migrado. La consola usa
Node 24 y pnpm 11.25.0; `pnpm --dir web test` ejecutará `node --test` y axe.

## Commits y PRs

- Conventional Commits: `<type>(<scope>): <description>`; asunto en minúscula, imperativo, ≤72
  caracteres.
- Tipos: `feat`, `fix`, `docs`, `test`, `refactor`, `build`, `ci`, `chore`, `perf`, `security`.
- Ámbitos: `core`, `identity`, `directory`, `services`, `health`, `integrations`, `audit`, `api`,
  `server`, `web`, `neoui`, `deploy`, `docs`.
- Un commit, un cambio coherente. `Closes #N` solo si se cumplen todos los criterios.
- Remoto `github.com/alexis900/neohub`; autenticación con `gh` por HTTPS.

## Licencia

Apache-2.0. Las contribuciones se distribuyen bajo ese término.
