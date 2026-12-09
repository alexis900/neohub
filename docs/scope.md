# Alcance

## Dentro de v1

- Registro de aplicaciones del ecosistema con metadatos de producto y enlace a NeoID.
- Registro de servicios e instancias por entorno.
- Comprobación de disponibilidad, readiness, versión detectada y caducidad TLS.
- Catálogo curado de aplicaciones disponibles e instaladas.
- Contratos de integración declarativos entre aplicaciones.
- Consola de administración con NeoUI, i18n es/en y accesibilidad AA.
- Auditoría append-only y actividad consultable.

## Fuera de v1

| Exclusión | Motivo |
|---|---|
| Usuarios, contraseñas, MFA, organizaciones, roles o permisos propios | Son de NeoID |
| Catálogo de descargas o alojamiento de APK | Es de NeoStore/NeoDock |
| Alertas, guardias, SLO y páginas de estado públicas | No es un producto de monitorización |
| Proxy o gateway hacia APIs de otras aplicaciones | Acopla y crea un punto único de fallo |
| Bus de eventos, colas o webhooks de entrada | Sin caso de uso real todavía |
| Auto-registro de aplicaciones | El alta es administrativa y auditada |
| Multi-organización | Requiere cambios en NeoID (G1) |
| Descubrimiento automático de servicios | No se asume que todos deban registrarse |
| Ejecución de comandos o cambios en otras aplicaciones | NeoHub observa y enlaza |

## No objetivos permanentes

- Sustituir a NeoID como autoridad de identidad.
- Convertirse en dependencia obligatoria de NeoDNS, NeoLists o NeoStore.
- Implementar microservicios, Kubernetes, service mesh o replicación entre bases.
- Almacenar datos de negocio de otras aplicaciones.

## Criterio de éxito de v1

Un operador puede responder en un solo lugar: qué aplicaciones existen, dónde están desplegadas,
si responden, qué versión ejecutan, cómo se integran entre sí y quién hizo cada cambio, sin que
ninguna aplicación dependa de NeoHub para funcionar.
