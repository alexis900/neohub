# ADR-0006: Registro operativo frente a catálogo de distribución

- **Estado:** Aceptado
- **Fecha:** 2026-12-10
- **Decisores:** Responsable técnico de NeoHub

## Contexto

NeoStore ya publica un catálogo de aplicaciones Android con metadatos, releases y un repositorio
F-Droid; NeoDock describe el mismo dominio en fase 0. NeoHub necesita metadatos de producto, pero
no debe convertirse en una segunda tienda ni en un repositorio de artefactos.

## Decisión

NeoHub registra la **operación**: propietario, documentación, entornos, instancias, versiones
desplegadas, salud e integraciones. No aloja binarios, no firma índices y no gestiona envíos ni
aprobaciones.

La relación con la distribución es una referencia: `distribution_package`. La descarga y sus
metadatos viven en NeoStore/NeoDock; NeoHub enlaza al detalle.

## Consecuencias

- No hay duplicación de pipelines ni de almacenamiento.
- El catálogo de NeoHub responde "qué está desplegado y cómo", no "qué puedo descargar".
- La decisión pendiente NeoStore ↔ NeoDock no bloquea a NeoHub: solo cambia el destino del enlace.
