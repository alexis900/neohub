# ADR-0001: Monolito modular con fronteras verificadas

- **Estado:** Aceptado
- **Fecha:** 2026-12-10
- **Decisores:** Responsable técnico de NeoHub

## Contexto

NeoHub debe administrar decenas de aplicaciones e instancias en un homelab, con un equipo mínimo.
Microservicios, Kubernetes o un bus de eventos añaden coste operativo sin resolver ningún problema
actual. A la vez, un único crate sin límites acabaría mezclando identidad, sondeo y directorio.

## Decisión

Un workspace Rust con un binario, PostgreSQL como única dependencia de estado y módulos con
dirección de dependencias declarada. `neohub-api` compone; `neohub-server` es el composition root.
`cargo xtask check-arch` falla ante una arista no declarada o un ciclo.

## Consecuencias

- Despliegue de tres contenedores (Postgres, NeoHub, Caddy) y un `docker compose up`.
- Los límites son verificables en CI, no solo por convención.
- Escalar es vertical; si algún día se necesita separar el sondeo, el módulo ya está aislado.
- Renunciamos a despliegues independientes por módulo, que hoy no aportan valor.
