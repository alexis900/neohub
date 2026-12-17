# Validación NeoServer F3 (NeoHub H7)

Arnés de compilación y contrato para validar `neosdk-neoserver 0.3.0` desde NeoHub como consumidor
potencial de H7 (feed de actividad por NeoServer).

- Depende de `neohub-core` (tipo `Secret` real) y de `neosdk` con la feature mínima `neoserver`
  (`default-features = false`).
- Ejercita contra un servidor Axum simulado el contrato v1: `GET /capabilities`, bearer delegado,
  paginación por cursor, ETag/If-Match, `Idempotency-Key` con reintento acotado tras 503 y
  `problem+json` 412.
- Es un workspace Cargo independiente (`[workspace]`) para no alterar la resolución ni la imagen
  Docker de NeoHub. Depende del tag publicado `v0.3.1` de NeoSDK.

```bash
cargo test --manifest-path tools/neoserver-validation/Cargo.toml
```
