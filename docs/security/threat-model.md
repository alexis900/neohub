# Modelo de amenazas

Activos: metadatos de aplicaciones y servicios, contratos de integración, secretos de integración,
sesiones, auditoría y disponibilidad de la consola.

Actores: operador legítimo, miembro de la organización sin permisos, atacante en la red local,
aplicación comprometida del ecosistema y error operativo.

| # | Amenaza | Impacto | Mitigación |
|---|---|---|---|
| T1 | SSRF: usar una sonda para alcanzar servicios internos o metadata | Alto | Objetivos registrados, allowlist de CIDR/host/puerto, IP fijada, sin redirects, timeout y tamaño acotados |
| T2 | Robo de cookie de sesión | Alto | `__Host-`, `HttpOnly`, `Secure`, `SameSite=Lax`, vida corta, revalidación, TLS |
| T3 | CSRF en mutaciones | Medio | `Origin` estricto + token doble |
| T4 | Token de NeoID manipulado o de otra audiencia | Alto | RS256 con JWKS, `iss`/`aud`/`exp`/`nonce`, rechazo de `alg` no permitido |
| T5 | Sesión revocada en NeoID pero viva en NeoHub | Medio | Revalidación UserInfo periódica y en operaciones sensibles |
| T6 | Escalada de privilegios vía `organization_id` del cuerpo | Alto | Ámbito solo desde la sesión; guard por ruta; test cross-org |
| T7 | Fuga de secretos de integración | Alto | Cifrado con master key, write-only, prohibido en logs y respuestas |
| T8 | App comprometida devuelve contenido malicioso en `/healthz` | Bajo | Respuesta no se renderiza; solo estado, latencia y versión acotada |
| T9 | NeoHub se convierte en dependencia y su caída bloquea apps | Alto | Sin camino de auth/datos; apps no lo llaman; sin BD compartida |
| T10 | Auditoría manipulada | Alto | Append-only, cadena SHA-256, permisos de BD, `audit verify` |
| T11 | Enumeración de recursos de otra organización | Medio | 404 uniforme, sin distinguir existencia |
| T12 | Fuerza bruta en login o ejecución manual de sondas | Medio | Rate limit, backoff y auditoría |

## Fuera de alcance

- Comprometer NeoID: si el OP está comprometido, puede emitir identidades válidas. NeoHub no puede
  mitigarlo; solo detectar cambios de `sub`/`org` en la revalidación.
- Comprometer una aplicación del ecosistema: NeoHub la observa, no la controla.
- DoS de red local.
