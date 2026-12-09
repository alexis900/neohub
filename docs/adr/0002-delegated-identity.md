# ADR-0002: Identidad y autorización delegadas en NeoID

- **Estado:** Aceptado
- **Fecha:** 2026-12-10
- **Decisores:** Responsable técnico de NeoHub

## Contexto

NeoID ya implementa identidades, organizaciones, membresías, roles, permisos, sesiones, MFA y un
proveedor OIDC/OAuth 2.0 con permisos por aplicación (`<app>.<recurso>.<acción>`). Reimplementar
cualquiera de esas piezas duplicaría la autoridad y crearía dos fuentes de verdad.

## Decisión

NeoHub es un cliente OIDC confidencial de NeoID. Declara su catálogo `neohub.*`, solicita los scopes
correspondientes y autoriza con el claim `permissions`. Mantiene una sesión de aplicación propia
(opaca, en servidor) y nunca almacena contraseñas, factores ni credenciales de identidad.

Los tokens de NeoID no se envían al navegador; se cifran en la fila de sesión. La revocación se
detecta revalidando con UserInfo, porque NeoID no ofrece introspección.

## Consecuencias

- NeoHub no puede operar sin NeoID para el login; las aplicaciones sí.
- Los cambios de permisos se aplican en la siguiente emisión o refresh (TTL 10 min).
- El catálogo `neohub.*` debe congelarse antes de crear la aplicación: NeoID no permite añadir
  permisos después.
- Cualquier necesidad de permisos de plataforma o multi-organización exige evolución en NeoID,
  no un atajo local. Ver [ADR-0004](0004-neoid-contract.md).
