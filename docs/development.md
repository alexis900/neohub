# Desarrollo

## Requisitos

- Rust fijado en `rust-toolchain.toml` (1.90, edition 2024).
- PostgreSQL 17.
- Node 24 y pnpm 11.25.0 para la consola.
- Docker Compose para el despliegue local.

## Configuración

`neohub.toml` se crea a partir de `neohub.toml.example` y está ignorado por Git. Cada clave
`NEOHUB_*` admite un `_FILE` para secretos de Docker. En producción la configuración falla si el
issuer no es HTTPS, la cookie no es segura o la master key tiene menos de 32 bytes.

## Orden de verificación

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo xtask check-arch
cargo deny check
```

Los tests de base de datos requieren una instancia migrada:

```bash
TEST_DATABASE_URL=postgres://neohub:neohub@localhost:5432/neohub \
  cargo test -p neohub-api --test auth -- --ignored
TEST_DATABASE_URL=postgres://neohub:neohub@localhost:5432/neohub \
  cargo test -p neohub-api --test directory -- --ignored
TEST_DATABASE_URL=postgres://neohub:neohub@localhost:5432/neohub \
  cargo test -p neohub-directory -- --ignored
TEST_DATABASE_URL=postgres://neohub:neohub@localhost:5432/neohub \
  cargo test -p neohub-services -- --ignored
```

En CI se ejecutan también con `cargo test --workspace --all-features -- --include-ignored`
después de aplicar las migraciones (incluidos los invariantes de directorio contra PostgreSQL
real).

## Consola

```bash
git submodule update --init --recursive
pnpm --dir web install --frozen-lockfile
pnpm --dir web test
VITE_API_MODE=http VITE_BASE=/app/ VITE_NEOID_URL=https://neoid.home.arpa pnpm --dir web build
```

Sin `VITE_API_MODE=http` se empaqueta el cliente simulado; sin `VITE_BASE=/app/` los assets apuntan
a `/` y la consola queda en blanco bajo Caddy. `VITE_NEOID_URL` configura el origen de la consola de
NeoID a la que enlazan las vistas de aplicación y roles; no se copian formularios de identidad.
Los tests de consola usan Node 24 y pnpm 11.25.0 (`pnpm --dir web test`), con renderizado SSR de
Vite, comprobaciones de teclado y axe. La consola persiste en `localStorage` el idioma
(`neohub.locale`) y el tema (`neohub.theme`: claro, oscuro o sistema); el tema se aplica con
`data-theme` en `<html>` mediante `ThemeProvider` y `ThemeToggle` de NeoUI.

La cabecera usa `AccountMenu` de NeoUI con el nombre y correo de la sesión, acceso a `Mi cuenta`
(`#/account`), enlace a la consola de NeoID y cierre de sesión RP-initiated. `Mi cuenta` compone
`ProfileSummary` con identidad, organización, permisos y el aviso de que la contraseña, el MFA y
el perfil se gestionan en NeoID; el cierre de sesión pide a `POST /v1/auth/logout` la respuesta
JSON para navegar a `logout_url`.

El detalle de aplicación incluye la sección de servicios e instancias (`neohub.service.read`):
tipo, capacidades traducidas, entorno, URL, estado y versión detectada. Sin permiso de lectura no
se muestran las URLs; con `neohub.service.manage` los estados vacíos enlazan a las altas
(`#/applications/{id}/services/new` y `#/applications/{id}/instances/new?service=…`), que envían
`POST /v1/services` y `POST /v1/instances` con el token CSRF.

Con `neohub.app.manage`, el listado enlaza al alta (`#/applications/new`) y el detalle permite
editar (`#/applications/{id}/edit`) y borrar con confirmación (`ConfirmDialog`). La edición y el
borrado envían `If-Match` con el `ETag` recibido en `GET /v1/applications/{id}`; el `slug` es de
solo lectura al editar.

## Validación del contrato NeoServer

El arnés de `tools/neoserver-validation` compila `neohub-core` y la feature mínima `neoserver` de
NeoSDK `v0.3.1` y prueba el contrato v1 contra un servidor simulado:

```bash
cargo test --manifest-path tools/neoserver-validation/Cargo.toml
```

## Despliegue

```bash
mkdir -p deploy/secrets && chmod 700 deploy/secrets
printf '%s\n' '<secreto-del-cliente-neoid>' > deploy/secrets/neoid_client_secret
chmod 644 deploy/secrets/neoid_client_secret   # bind mount: el contenedor no-root debe leerlo
cat > .env <<EOF
NEOHUB_MASTER_KEY=$(openssl rand -base64 32)
NEOHUB_CA_CERT=/ruta/a/myhomeca.crt
NEOHUB_NEOID_ISSUER=https://neoid.home.arpa
NEOHUB_ISSUER=https://10.0.1.10:5173
NEOHUB_COOKIE_SECURE=true
NEOHUB_TLS_CERT=/ruta/a/hub.crt
NEOHUB_TLS_KEY=/ruta/a/hub.key
EOF
chmod 600 .env
docker compose up -d --build
docker compose ps
```

La consola se sirve en `https://10.0.1.10:5173/app/` mediante Caddy con TLS, que proxyfica
`/v1/*`, `/healthz`, `/readyz` y `/metrics` al backend. Los artifacts `web/dist` deben compilarse
con `VITE_API_MODE=http VITE_BASE=/app/ VITE_NEOID_URL=https://neoid.home.arpa` antes de arrancar
Caddy.

Migración explícita, nunca al arrancar:

```bash
cargo run -p neohub-server -- migrate
cargo run -p neohub-server -- keys rotate
cargo run -p neohub-server -- audit verify
cargo run -p neohub-server -- serve
```
