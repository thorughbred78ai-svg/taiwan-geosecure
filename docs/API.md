# API

Base: `http://127.0.0.1:8937` (loopback default).

| Method | Path | Auth | Notes |
|---|---|---|---|
| GET | `/healthz`, `/api/health` | – | status, version, modules |
| GET | `/api/info` | – | bilingual description, gateway state |
| GET | `/ogc` | – | OGC landing page |
| GET | `/ogc/conformance` | – | conformsTo (Core/oas30/GeoJSON) |
| GET | `/ogc/collections` | – | collection list |
| GET | `/ogc/collections/{id}/items` | – | `limit` 1–1000, `offset`, `bbox` CRS84 |
| POST | `/api/geotrust/verify` | x-api-key | manifest + data → verified bool |
| GET | `/api/gateway/audit` | x-api-key | recent audit entries (no keys) |

Errors: 400 invalid bbox, 401 bad key, 404 collection, 429 rate limit,
503 cannot_judge (keys unconfigured). Rate limit: burst 60, refill 1/s.
