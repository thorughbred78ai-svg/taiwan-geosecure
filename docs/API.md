# API

Base: `http://127.0.0.1:8937` (loopback default).

| Method | Path | Auth | Notes |
|---|---|---|---|
| GET | `/healthz`, `/api/health` | – | status, version, modules |
| GET | `/api/info` | – | bilingual description, gateway + catalog state |
| GET | `/api/catalog/sources` | – | registered dataset sources |
| POST | `/api/catalog/sources` | x-api-key | register source (id, name_zh, name_en, organization?, homepage?, demo?) |
| GET | `/api/catalog/datasets` | – | search: `q`, `source`, `bbox=minLon,minLat,maxLon,maxLat` |
| POST | `/api/catalog/datasets` | x-api-key | register dataset metadata (source must exist) |
| GET | `/api/catalog/datasets/{id}` | – | full record + version history + chain_status |
| POST | `/api/catalog/datasets/{id}/versions` | x-api-key | add version; `data` computes+chains a GeoTrust manifest, or supply `manifest` |
| POST | `/api/catalog/datasets/{id}/verify` | x-api-key | `{version?, data}` → verified / mismatch / cannot_judge |
| GET | `/ogc` | – | OGC landing page |
| GET | `/ogc/conformance` | – | conformsTo (Core/oas30/GeoJSON) |
| GET | `/ogc/collections` | – | collection list |
| GET | `/ogc/collections/{id}/items` | – | `limit` 1–1000, `offset`, `bbox` CRS84 |
| GET | `/ogc/api` | – | OpenAPI 3.0 description (Common service-desc) |
| GET | `/ogc/records/collections` | – | Records collections (incremental, not certified) |
| GET | `/ogc/records/collections/{id}` | – | `geocatalog-datasets` records collection metadata |
| GET | `/ogc/records/collections/{id}/items` | – | Records search over GeoCatalog datasets: `q`, `source`, `bbox`, `limit`, `offset`, `type=dataset` |
| GET | `/ogc/records/collections/{id}/items/{recordId}` | – | single record (GeoJSON Feature; bbox polygon or null geometry) |
| GET | `/ogc/processes` | – | process list (4 GeoProcess operations, sync-execute) |
| GET | `/ogc/processes/{id}` | – | process description (inputs/outputs) |
| POST | `/ogc/processes/{id}/execution` | x-api-key | sync execution, body `{"inputs": {...}}` (bare inputs accepted); 503 cannot_judge when keys unconfigured |
| GET | `/ogc/tileMatrixSets` | – | tile matrix set list (WorldCRS84Quad) |
| GET | `/ogc/tileMatrixSets/{id}` | – | tile matrix set definition (levels 0–18) |
| GET | `/ogc/collections/{id}/tiles` | – | collection tilesets metadata |
| GET | `/ogc/collections/{id}/tiles/{tms}/{z}/{row}/{col}` | – | GeoJSON vector tile (points in tile; unknown geometry excluded) |
| GET | `/ogc/systems` | – | Connected Systems demo systems (sample data) |
| GET | `/ogc/systems/{id}` | – | demo system |
| GET | `/ogc/systems/{id}/datastreams` | – | demo datastreams (sample metadata only) |
| GET | `/ogc/systems/{id}/datastreams/{dsId}/observations` | – | honest empty cannot_judge (no fabricated values) |
| GET | `/api/edr` | – | GeoEDR module info/counts/parameter rules (bilingual, not certified) |
| GET | `/ogc/edr`, `/ogc/edr/collections`, `/ogc/edr/collections/{id}` | – | EDR landing/collections: `geostream-observations` + `demo-stations` (parameter_names, data_queries) |
| GET | `/ogc/edr/collections/{id}/position` | – | `coords=POINT(lon lat)` → nearest station serving parameter-name + distance_m_approx + observations |
| GET | `/ogc/edr/collections/{id}/area` | – | `coords=POLYGON((lon lat,...))` → stations inside + observations |
| GET | `/ogc/edr/collections/{id}/radius` | – | `coords=POINT(lon lat)&within=<n>&within-units=m\|km` → stations within radius, nearest first |
| GET | `/ogc/edr/collections/{id}/cube` | – | `bbox=minLon,minLat,maxLon,maxLat` → stations in box (6-value z bbox = 400 cannot_judge) |
| GET | `/ogc/edr/collections/{id}/trajectory` | – | `coords=LINESTRING(lon lat,...)&within=<corridor m>` → stations within corridor, nearest first |
| GET | `/api/process` | – | GeoProcess operations + limitations |
| POST | `/api/process/point-in-polygon` | x-api-key | `{crs, point, polygon}` → inside/outside/boundary + process_record |
| POST | `/api/process/intersection` | x-api-key | `{crs, subject, clip}` → geometry/null + area_m2_approx |
| POST | `/api/process/buffer` | x-api-key | `{crs, point\|polygon, distance_m, segments?}` → geometry + area |
| POST | `/api/process/filter` | x-api-key | `{crs, points, polygon\|bbox\|center+radius_m}` → matched points |
| GET | `/api/process/history` | x-api-key | recent reproducible process records (in-memory) |
| GET | `/api/crs` | – | GeoCRS registry (EPSG:3826/4326, CRS84) + accuracy |
| POST | `/api/crs/identify` | x-api-key | `{identifier}` → CRS metadata; unknown/ambiguous → 400 cannot_judge |
| POST | `/api/crs/validate` | x-api-key | claimed EPSG metadata → valid report + mismatches |
| POST | `/api/crs/transform` | x-api-key | `{source_crs, target_crs, coordinates, input_axis_order?, output_axis_order?}` |
| GET | `/api/stream` | – | GeoStream model/evaluation/counts/integration sources (not certified) |
| GET | `/api/stream/things` | – | Thing list: `q`, `limit`, `offset` |
| POST | `/api/stream/things` | x-api-key | register Thing (id, name_zh/en, location? CRS84, properties?, demo?) |
| GET | `/api/stream/things/{id}` | – | Thing + datastream ids; unknown location = null/cannot_judge |
| GET | `/api/stream/datastreams` | – | `thing_id`, `observed_property`, `q`, `limit`, `offset` |
| POST | `/api/stream/datastreams` | x-api-key | register Datastream (Thing must exist; observed_property, unit) |
| GET | `/api/stream/datastreams/{id}` | – | metadata + observation count + status |
| GET | `/api/stream/datastreams/{id}/observations` | – | `from`/`to` (epoch or RFC 3339, naive = Asia/Taipei), `limit`, `offset` |
| POST | `/api/stream/datastreams/{id}/observations` | x-api-key | single/array/`{observations:[...]}`; upsert by epoch; null result = cannot_judge |
| GET | `/api/stream/datastreams/{id}/stats` | – | count/with/without, min/max/mean, first/last/change, trend |
| GET | `/api/stream/datastreams/{id}/observations.csv` | – | CSV export (`from`/`to`) |
| POST | `/api/stream/normalize` | x-api-key | `{source, payload, datastream_id?}`; sources: taiwan-water-hub, taiwan-water-level-alert, taiwan-air-quality, taiwan-tdx-status, generic |
| GET | `/api/evidence` | – | GeoRisk Evidence info/counts/format (bilingual) |
| GET | `/api/evidence/schema` | – | machine-readable `georisk-evidence/1.0` format |
| GET | `/api/evidence/records` | – | summaries: `status`, `q`, `limit`, `offset` |
| POST | `/api/evidence/records` | x-api-key | create auditable record (201; identical claim idempotent 200); gaps ⇒ status cannot_judge |
| GET | `/api/evidence/records/{id}` | – | full record; unknown id ⇒ 404 cannot_judge |
| POST | `/api/evidence/validate` | x-api-key | dry-run hash + completeness, not stored |
| POST | `/api/evidence/verify` | x-api-key | record ⇒ verified_complete / cannot_judge / mismatch |
| POST | `/api/geotrust/verify` | x-api-key | manifest + data → verified bool |
| GET | `/api/gateway/audit` | x-api-key | recent audit entries (no keys) |

Dataset metadata fields: `title_zh/title_en`, `description_zh/en`,
`source_id`, `license` (spdx_id, name_zh/en, attribution_zh/en, url),
`spatial` (bbox, explicit `crs` — never assumed, geometry_type),
`temporal` (start/end ISO 8601, update_frequency), `keywords`, `format`,
`distribution_url`, `demo`. Unknown license/spatial/temporal metadata is
reported under `completeness` as `cannot_judge`, never guessed. OGC expansion (Common/Records/Processes/Tiles/Connected Systems/EDR) is
incremental and not certified; `conformsTo` lists only OGC API Features
classes, expansion standards carry `conformance_claimed: false` — see
docs/OGC.md. Catalog, process history, the GeoStream store, and the GeoRisk
Evidence store are in-memory (v0.9.0); restart resets all to demo
seeds. GeoStream
(Thing/Datastream/Observation) adopts SensorThings/Connected Systems
vocabulary only — not certified, no conformance claimed; empty series
and null results are cannot_judge, gaps are never interpolated. See
docs/GEOSTREAM.md. GeoProcess: CRS explicit (CRS84/EPSG:4326, input
lon,lat); intersection/polygon buffer convex hole-free clip/target only,
otherwise cannot_judge; OGC Processes sync execution wraps the four
operations incrementally, no conformance claimed.
GeoRisk Evidence (`georisk-evidence/1.0`): records bind input
dataset ids/versions/integrity refs, algorithm/model versions (or
explicit model_not_applicable), parameters, execution timestamp
(RFC 3339 with timezone; naive rejected, omitted = server receipt
labelled + cannot_judge), output ref, bilingual limitations, and
uncertainty; evidence_id is the SHA-256 content hash over canonical
sorted-key JSON. Missing evidence ⇒ status cannot_judge, never
safe; verify proves non-alteration + completeness only. See
docs/EVIDENCE.md. GeoCRS: only EPSG:3826 (TWD97 / TM2 zone 121, easting/northing metres),
EPSG:4326 (authority lat,lon) and CRS84 (lon,lat); missing/ambiguous
(bare TWD97/WGS84)/unknown CRS and EPSG:3825 (zone 119) → 400
cannot_judge, never guessed or substituted. Axis orders default to
authority order, may be declared (lon_lat/lat_lon/easting_northing/
northing_easting), and are echoed with named_coordinates; swapped-
looking TWD97 input is refused, never auto-swapped. Accuracy ~1 m
class (EPSG:3830 null datum transformation; projection <1 mm in area
of use), not cadastral/cm surveying. See docs/CRS.md.

GeoEDR (OGC API - Environmental Data Retrieval concepts,
incremental, not certified, `conformance_claimed: false`): common
query parameters `parameter-name=a,b` (unknown = 400),
`datetime` instant or `start/end` with `..` open ends (epoch or
RFC 3339, naive = Asia/Taipei, exact/range match, never
interpolated), `crs=CRS84` only (other crs = 400, axis order
never guessed), `f=geojson` only (CoverageJSON/NetCDF = 400).
Empty results and null values are `cannot_judge` (never zero,
safe, or good); unknown-position stations are excluded and
counted; demo-stations have no observations. Queries are public
reads; observations enter via GeoStream writes (x-api-key, 503
cannot_judge unconfigured, 401 wrong key). See docs/GEOEDR.md.

Errors: 400 invalid field/bbox/manifest mismatch/evidence claim/EDR query, 401 bad key, 404 unknown
source/dataset/collection/thing/datastream/evidence record, 409 duplicate
source/dataset/version/thing/datastream, 413 GeoStream/evidence capacity, 429 rate
limit, 503 cannot_judge (keys unconfigured). Catalog errors include a
stable `error` code plus `message_zh`/`message_en`. Rate limit: burst 60,
refill 1/s.

## PMTiles + six-language UI (batch1, 2026-12-31)

- `GET /pmtiles/{collection}.pmtiles?max_zoom=10` — single-file PMTiles v3
  archive (MVT, uncompressed, generated on demand, deduplicated contents).
  Example: `curl -o out.pmtiles http://127.0.0.1:8937/pmtiles/demo-stations.pmtiles`
- `GET /api/pmtiles` — endpoint documentation and collection list (JSON).
- Single-range requests are supported (206), so pmtiles.js / MapLibre GL
  protocol handlers can stream the archive.
- Limitations (cannot_judge): features without geometry are excluded and
  never guessed; a collection with no geometry, `max_zoom` outside 0–14, or
  a tile count over the 8192 cap returns `cannot_judge` JSON — never an
  empty archive, and never "safe". Geometry is not clipped/simplified
  beyond the existing MVT encoder. Self-tested locally only, not certified.
- Homepage language switcher: 繁體中文 / English / 日本語 / 한국어 /
  Français / Deutsch (`?lang=ja|ko|fr|de`, persisted in localStorage).
  Partial translation: homepage main copy only; untranslated content stays
  in Traditional Chinese / English and is labelled as such in the UI.


## Local AI status / 本機 AI 狀態

- `GET /api/ai/status` — AI feature gate state, Ollama TCP reachability
  (probe only, no model load / inference / cloud quota), measured system
  load (`/proc/loadavg`, `/proc/meminfo`; unreadable = `cannot_judge`,
  never idle/safe), load tier (`normal`/`busy`/`overloaded`) and
  auto-adapted parameters: model (`qwen3.5:2b` / `qwen3.5:0.8b` /
  deferred), max concurrency, timeout, cloud-escalation allowance
  (confidence threshold 0.80; confidential data never escalates).
- `POST /api/ai/start` / `POST /api/ai/stop` — toggle this service's AI
  feature gate only; the shared Ollama daemon is NOT started/stopped, so
  other local services are unaffected. Overloaded tier defers local
  inference and keeps cloud escalation off (quota protection).
  `AI_ENABLED=0` starts with the gate off. Service binds loopback by
  default; do not expose these endpoints on a non-loopback bind without
  the Security Gateway in front.
- 啟動／停止僅切換本服務 AI 閘門；負載過高延後推論且不升級雲端。
  cannot_judge 不代表安全，AI 輸出需專家最終判斷。

## Local AI features / 本機 AI 功能（批次 2）

- `GET /api/ai/status` · `POST /api/ai/start|stop|task` — summary/classify/qa/anomaly/report_draft, local Ollama qwen first (confidence ≥0.80), cloud escalation only on low confidence/complex and never for confidential/personal data; no cloud key = `cannot_judge`; high risk requires human confirmation; load-adaptive model/concurrency/timeout; start/stop toggles this service's gate only. See `docs/AI.md`.
- MCP: tools `ai_status`/`ai_task`/`ai_start`/`ai_stop`（gov-data-mcp）。
