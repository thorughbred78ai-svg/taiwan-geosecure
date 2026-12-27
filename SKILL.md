# SKILL — taiwan-geosecure

Use when verifying geospatial dataset integrity, querying OGC API Features
collections, or checking gateway audit/rate-limit behaviour.

- Health: `GET /healthz`; info: `GET /api/info`
- OGC: `GET /ogc`, `/ogc/conformance`, `/ogc/collections`,
  `/ogc/collections/{id}/items?limit=&offset=&bbox=minLon,minLat,maxLon,maxLat`
- Verify: `POST /api/geotrust/verify` with `x-api-key` header and
  `{"manifest": {...}, "data": "..."}`; `verified:false` means mismatch.
- Audit: `GET /api/gateway/audit` with `x-api-key`.
- 503 `cannot_judge` = keys not configured; never treat as success/safe.
