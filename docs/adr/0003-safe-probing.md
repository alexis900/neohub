# ADR-0003: Sondeo seguro y política anti-SSRF

- **Estado:** Aceptado
- **Fecha:** 2026-12-10
- **Decisores:** Responsable técnico de NeoHub

## Contexto

La comprobación de salud implica peticiones HTTP salientes desde la red interna. Si un usuario
puede elegir el destino, NeoHub se convierte en un proxy para alcanzar servicios internos,
paneles de administración o el endpoint de metadata del proveedor cloud.

## Decisión

1. Solo se sondearán instancias registradas; la URL no es un campo libre.
2. Se resuelve el nombre y se conecta a la IP validada, fijando `Host`. No se re-resuelve.
3. Se bloquean loopback, link-local, multicast, unspecified y metadata. Los rangos privados solo se
   permiten si están en `NEOHUB_PROBE_CIDRS`; los puertos, en `NEOHUB_PROBE_PORTS`.
4. Sin redirects, timeout 5 s, respuesta ≤256 KiB, sin proxy de entorno ni TLS inseguro.
5. Solo `neohub.health.manage` registra objetivos; la ejecución manual está limitada y auditada.
6. Defensa en profundidad: política de red de salida restringida a los destinos declarados.

## Consecuencias

- Un operador debe declarar explícitamente cada destino; no hay "probar una URL".
- Un cambio de red exige actualizar la allowlist, lo que deja rastro en configuración y auditoría.
- Las aplicaciones externas al homelab requieren allowlist y revisión, no se asumen permitidas.
