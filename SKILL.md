# SKILL — taiwan-geosecure

Use when verifying geospatial dataset integrity, browsing/registering
dataset catalog metadata, running GeoProcess spatial analysis
(intersection/buffer/filter/point-in-polygon), identifying/validating/
transforming CRS (GeoCRS TWD97/WGS 84), querying OGC API
Features collections or the incremental OGC expansion
(Common/Records/Processes/Tiles/Connected Systems/EDR, not certified),
working with GeoStream time series/sensors
(Thing/Datastream/Observation, statistics, CSV, MIT API normalization,
not certified), recording/verifying GeoRisk Evidence auditable
analysis-result records, querying GeoEDR environmental data
(OGC EDR position/area/radius/cube/trajectory, not certified), or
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
- OGC expansion (v0.5.0, incremental, NOT certified — never claim
  conformance): `GET /ogc/api` (OpenAPI), Records
  `GET /ogc/records/collections/geocatalog-datasets/items?q=&bbox=&limit=&offset=`
  + `/items/{recordId}` (GeoCatalog datasets; null geometry = unknown),
  Processes `GET /ogc/processes`, `GET /ogc/processes/{id}`,
  `POST /ogc/processes/{id}/execution` with `x-api-key` and
  `{"inputs": {...}}` (point-in-polygon/intersection/buffer/spatial-filter,
  sync only; 503 cannot_judge when keys unconfigured), Tiles
  `GET /ogc/tileMatrixSets/WorldCRS84Quad`,
  `GET /ogc/collections/{id}/tiles/WorldCRS84Quad/{z}/{row}/{col}` (GeoJSON),
  Connected Systems `GET /ogc/systems`, `/ogc/systems/{id}/datastreams`
  (demo only, observations honestly empty cannot_judge), EDR
  `GET /ogc/edr/collections/demo-stations/position?coords=POINT(lon lat)`,
  `.../area?coords=POLYGON((...))` (demo stations). See docs/OGC.md.
- GeoStream (v0.6.0, NOT certified — never claim SensorThings or
  Connected Systems conformance): `GET /api/stream` (model +
  evaluation + counts), `GET /api/stream/things?q=`,
  `GET /api/stream/datastreams?thing_id=&observed_property=&q=`,
  `GET /api/stream/datastreams/{id}/observations?from=&to=&limit=&offset=`
  (epoch or RFC 3339; naive = Asia/Taipei), `.../stats` (min/max/mean/
  count/trend), `.../observations.csv`. Writes need `x-api-key`:
  `POST /api/stream/things`, `POST /api/stream/datastreams` (Thing
  first), `POST .../observations` (single/array/`{observations:[...]}`,
  upsert by epoch, null result = cannot_judge point),
  `POST /api/stream/normalize` `{source, payload, datastream_id?}`
  with source taiwan-water-hub / taiwan-water-level-alert /
  taiwan-air-quality / taiwan-tdx-status / generic (dry-run unless
  datastream_id set). Empty series = cannot_judge, never safe/good,
  never interpolated. See docs/GEOSTREAM.md.
- GeoRisk Evidence (v0.7.0, `georisk-evidence/1.0`): `GET
  /api/evidence`, `GET /api/evidence/schema`, `GET
  /api/evidence/records?status=&q=`, `GET /api/evidence/records/{id}`
  (public). Writes need `x-api-key`: `POST /api/evidence/records`
  (201; identical claim idempotent 200), `POST /api/evidence/validate`
  (dry-run), `POST /api/evidence/verify` (record ⇒
  verified_complete/cannot_judge/mismatch). A claim binds input
  dataset ids/versions/integrity refs, algorithm id+version, model
  id+version or `model_not_applicable: true`, parameters object,
  `executed_at` RFC 3339 with timezone (naive rejected; omitted =
  server receipt labelled), output_ref, bilingual limitations,
  uncertainty. Missing evidence ⇒ status `cannot_judge`, never
  safe; verify proves non-alteration + completeness only, not
  correctness. See docs/EVIDENCE.md.
- GeoEDR (v0.9.0, OGC API - Environmental Data Retrieval concepts,
  NOT certified — never claim conformance, `conformance_claimed:
  false`): `GET /api/edr` (info/counts/rules), `GET /ogc/edr`,
  `GET /ogc/edr/collections`, `GET /ogc/edr/collections/{id}` with
  id `geostream-observations` (GeoStream Things/Datastreams/
  Observations) or `demo-stations` (labelled sample, no
  observations, always cannot_judge). Queries (public reads):
  `.../position?coords=POINT(lon lat)`,
  `.../area?coords=POLYGON((...))`,
  `.../radius?coords=POINT(lon lat)&within=<n>&within-units=m|km`,
  `.../cube?bbox=minLon,minLat,maxLon,maxLat` (6-value z bbox =
  400 cannot_judge), `.../trajectory?coords=LINESTRING(...)&
  within=<corridor m>`. Common: `parameter-name=a,b` (unknown =
  400), `datetime` instant or `start/end` with `..` open ends
  (epoch/RFC 3339, naive = Asia/Taipei, never interpolated),
  `crs=CRS84` only (other crs = 400, axis order never guessed),
  `f=geojson` only. Empty/null = cannot_judge (never zero/safe);
  unknown-position stations excluded + counted. Observations
  enter via GeoStream writes (x-api-key, 503/401); GeoEDR fetches
  nothing upstream. See docs/GEOEDR.md.
- Verify: `POST /api/geotrust/verify` with `x-api-key` header and
  `{"manifest": {...}, "data": "..."}`; `verified:false` means mismatch.
- Audit: `GET /api/gateway/audit` with `x-api-key`.
- 503 `cannot_judge` = keys not configured; never treat as success/safe.
- Demo dataset `demo-stations` and demo GeoStream things/datastreams are
  sample data, not official (demo datastreams have zero observations).
  Catalog, process history, GeoStream store, and GeoRisk Evidence
  store are in-memory in v0.9.0 (restart resets all; evidence demo
  record is cannot_judge, not a real analysis).
