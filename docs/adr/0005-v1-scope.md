# ADR-0005: Alcance de la primera versión

- **Estado:** Aceptado
- **Fecha:** 2026-12-10
- **Decisores:** Responsable técnico de NeoHub

## Contexto

El ecosistema tiene tres aplicaciones integrables (NeoDNS, NeoLists, NeoStore), una organización
real (`homelab`) y ninguna necesidad demostrada de eventos, multi-organización ni auto-registro.
NeoID no puede emitir tokens válidos para varias organizaciones desde una sola aplicación.

## Decisión

v1 incluye H0–H5 y un H6 mínimo: registro de aplicaciones, servicios e instancias, salud, catálogo,
consola y contratos declarativos. Se excluyen eventos, auto-registro, catálogo público, tokens de
servicio y multi-organización.

Aun siendo mono-organización, toda tabla de negocio lleva `organization_ref` y toda consulta filtra
por la sesión, con test cross-org, para no reescribir el modelo después.

## Consecuencias

- Entrega pequeña y verificable; el valor aparece antes de la complejidad.
- La consola no muestra gráficas históricas: NeoUI no las tiene y no se duplican primitivas.
- El estado "instalado" es derivado, no un campo editable.
- H7 (eventos) no empieza sin un spike con dos consumidores reales.
