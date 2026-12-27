# SKILL — taiwan-geosecure

Use when verifying geospatial dataset integrity, browsing/registering
dataset catalog metadata, querying OGC API Features collections, or
checking gateway audit/rate-limit behaviour.

- Health: `GET /healthz`; info: `GET /api/info`
- Catalog: `GET /api/catalog/sources`,
  `GET /api/catalog/datasets?q=&source=&bbox=minLon,minLat,maxLon,maxLat`,
  `GET /api/catalog/datasets/{id}` (versions, manifest hashes,
  completeness, chain_status). Unknown metadata = `cannot_judge`.
- Catalog writes need `x-api-key`: `POST /api/catalog/sources`,
  `POST /api/catalog/datasets` (source first),
  `POST /api/catalog/datasets/{id}/versions` with
  `{"version","released_at","data"}` (server computes + chains the
  GeoTrust manifest) or a matching `manifest`,
  `POST /api/catalog/datasets/{id}/verify` with `{"version?","data"}` →
  `verified` / `mismatch` / `cannot_judge` (no manifest registered).
- OGC: `GET /ogc`, `/ogc/conformance`, `/ogc/collections`,
  `/ogc/collections/{id}/items?limit=&offset=&bbox=minLon,minLat,maxLon,maxLat`
- Verify: `POST /api/geotrust/verify` with `x-api-key` header and
  `{"manifest": {...}, "data": "..."}`; `verified:false` means mismatch.
- Audit: `GET /api/gateway/audit` with `x-api-key`.
- 503 `cannot_judge` = keys not configured; never treat as success/safe.
- Demo dataset `demo-stations` is sample data, not official. Catalog is
  in-memory in v0.2.0 (restart resets to demo seed).
