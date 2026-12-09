# ADR-0004: Contrato con NeoID como cliente confidencial

- **Estado:** Aceptado
- **Fecha:** 2026-12-10
- **Decisores:** Responsable técnico de NeoHub

## Contexto

NeoID soporta clientes públicos y confidenciales, exige PKCE siempre y emite access tokens con
`aud` = `client_id` y permisos de la aplicación solicitante. No ofrece `client_credentials`,
introspección, tokens de servicio, claim de plataforma ni aplicaciones compartidas entre
organizaciones. La documentación de NeoID y su código divergen en algún punto (claim
`permissions`).

## Decisión

1. Registro como aplicación `neohub` en la organización `homelab`, con cliente **confidencial** y
   PKCE, secreto solo en backend.
2. Scopes: `openid profile email offline_access` + **cada** permiso `neohub.*` (no basta
   `neoid.permissions`).
3. Autorización por `permissions`; ámbito por `org_id` de la sesión; step-up por `aal`/`auth_time`.
4. Validación local del ID token por JWKS; revalidación por UserInfo para detectar revocación.
5. v1 mono-organización. Las carencias se documentan y se proponen a NeoID, sin workarounds
   inseguros.

## Consecuencias

- El alta debe hacerse con el catálogo de permisos definitivo; ampliarlo exige migración en NeoID.
- NeoHub no puede leer usuarios ni organizaciones de NeoID: enlaza a su consola.
- Si NeoID no está disponible, no hay login en NeoHub; ninguna aplicación se ve afectada.
- La rotación del secreto es hoy manual (NeoID no tiene API de clientes); hay issue abierta.
