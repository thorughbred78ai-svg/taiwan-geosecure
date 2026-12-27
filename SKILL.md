# SKILL — taiwan-geosecure

Use when verifying geospatial dataset integrity, browsing/registering
dataset catalog metadata, running GeoProcess spatial analysis
(intersection/buffer/filter/point-in-polygon), identifying/validating/
transforming CRS (GeoCRS TWD97/WGS 84), querying OGC API
Features collections, or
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
- GeoProcess: `GET /api/process` (operations + limitations, public);
  `POST /api/process/point-in-polygon|intersection|buffer|filter` and
  `GET /api/process/history` need `x-api-key`. CRS explicit
  (`CRS84`/`EPSG:4326`, input lon,lat); intersection/polygon buffer
  convex hole-free clip/target only, else `cannot_judge`; each run
  returns a reproducible `process_record` (same input → same record_id).
- GeoCRS: `GET /api/crs` (public registry + accuracy);
  `POST /api/crs/identify` `{"identifier"}`,
  `POST /api/crs/validate` (claimed EPSG metadata → mismatches),
  `POST /api/crs/transform` `{"source_crs","target_crs","coordinates",
  "input_axis_order"?,"output_axis_order"?}` need `x-api-key`.
  Only EPSG:3826 (easting,northing m), EPSG:4326 (lat,lon), CRS84
  (lon,lat); bare TWD97/WGS84, unknown CRS, EPSG:3825 → 400
  cannot_judge, never guessed. Accuracy ~1 m class (EPSG:3830 null
  datum shift), not cadastral/cm surveying.
- OGC: `GET /ogc`, `/ogc/conformance`, `/ogc/collections`,
  `/ogc/collections/{id}/items?limit=&offset=&bbox=minLon,minLat,maxLon,maxLat`
- Verify: `POST /api/geotrust/verify` with `x-api-key` header and
  `{"manifest": {...}, "data": "..."}`; `verified:false` means mismatch.
- Audit: `GET /api/gateway/audit` with `x-api-key`.
- 503 `cannot_judge` = keys not configured; never treat as success/safe.
- Demo dataset `demo-stations` is sample data, not official. Catalog and process history are
  in-memory in v0.4.0 (restart resets both).
