# Superficies de observación por aplicación

NeoHub solo consume endpoints públicos y documentados. Este inventario se contrasta con el código
real; si una aplicación cambia su contrato, se actualiza aquí y se añade un test.

## NeoDNS 0.5.0

| Superficie | Estado | Uso |
|---|---|---|
| `GET /healthz` | Público; `{status, version}`, `SELECT 1` | Disponibilidad y versión |
| `GET /v1/system/info` | Público; `{name, version, issuer}` | Identidad del servicio |
| `GET /v1/system/changelog` | Público | Enlace informativo |
| `GET /v1/dns/engine/status` | Requiere `neodns.publication.read` + org de control | Fuera de v1 |
| `GET /v1/services` | Requiere `neodns.services.read` | Fuera de v1 |
| OpenAPI | Solo `docs/openapi.json` / CLI; no se sirve | Enlace al repositorio |

No hay `/metrics`, `/ready`, `/version` ni capacidades publicadas.

## NeoLists 0.13.0

| Superficie | Estado | Uso |
|---|---|---|
| `GET /healthz` | Público, 200 fijo | Disponibilidad |
| `GET /readyz` | Público, `SELECT 1` | Disponibilidad real |
| `GET /v1/meta` | Público; `{service, version, auth_providers, neoid{...}}` | Versión y capacidades |
| OpenAPI | No se sirve | — |

`/v1/meta` incluye hoy `issuer`, `client_id`, `redirect_uri` y `scopes` de NeoID; NeoHub no los
muestra ni los almacena. Existe una issue para revisar esa exposición.

## NeoStore

| Superficie | Estado | Uso |
|---|---|---|
| `GET /api/v1/catalog` | Público, ETag y cursor | Enlace de catálogo, no réplica |
| `GET /api/v1/apps/{package}` | Público | Enlace de detalle |
| `GET /health` | Público | Disponibilidad |

NeoHub no descarga APK ni reimplementa el catálogo: enlaza.

## NeoUI

No es un servicio desplegable: no se sondea. Se consume como submódulo en la consola.

## Reglas

1. Solo se sondean endpoints públicos de salud y metadatos.
2. No se envían credenciales en las sondas.
3. No se interpreta el cuerpo más allá de `status`, `version` y campos declarados.
4. Una aplicación sin endpoint de salud se marca como "sin sonda" y no se inventa una.
5. Los contratos que falten se documentan como carencia, no se suplen con scraping.
