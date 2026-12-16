# Desarrollo

> Este documento describe la verificación prevista. Hasta que se complete H0 no hay código ni
> comandos ejecutables.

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
```

En CI se ejecutan también con `cargo test --workspace --all-features -- --include-ignored`
después de aplicar las migraciones.

## Consola

```bash
git submodule update --init --recursive
pnpm --dir web install --frozen-lockfile
pnpm --dir web test
VITE_API_MODE=http VITE_BASE=/app/ pnpm --dir web build
```

Sin `VITE_API_MODE=http` se empaqueta el cliente simulado; sin `VITE_BASE=/app/` los assets apuntan
a `/` y la consola queda en blanco bajo Caddy.

## Despliegue

```bash
./scripts/dev-secrets.sh
docker compose up -d --build
docker compose ps
```

Migración explícita, nunca al arrancar:

```bash
cargo run -p neohub-server -- migrate
cargo run -p neohub-server -- keys rotate
cargo run -p neohub-server -- audit verify
cargo run -p neohub-server -- serve
```
