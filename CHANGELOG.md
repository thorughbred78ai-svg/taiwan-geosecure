# Changelog

## 0.5.0 — 2026-12-27
- OGC expansion (`crates/ogc-expansion`): incremental Common
  (landing/conformance/OpenAPI at `/ogc`, `/ogc/conformance`,
  `/ogc/api`), Records (GeoCatalog datasets as the
  `geocatalog-datasets` records collection, q/source/bbox search),
  Processes (list/describe/sync execution wrapping the four
  GeoProcess operations, x-api-key, 503 cannot_judge when keys
  unconfigured), Tiles (WorldCRS84Quad tileMatrixSets, collection
  tiles metadata, GeoJSON vector tiles levels 0-18), Connected
  Systems (labelled demo systems/datastreams, observations honestly
  empty cannot_judge), EDR (demo-station position/area queries).
- Honest limits: self-tested locally only, NOT certified — no
  official OGC conformance test suite run; `conformsTo` lists only
  OGC API Features classes, expansion standards carry
  `conformance_claimed: false`. No async jobs/CQL2/HTML, single tile
  matrix set, demo-only Connected Systems/EDR data. See docs/OGC.md.
- Interoperability check 2026-12-27 (Omarchy loopback): water-hub
  8936 = 16 collections, gis-ai 8931 = 114, taoyuan-impact 8888 = 9,
  geosecure 8937 = 1; all items GeoJSON FeatureCollection with
  numberMatched and type/id/geometry/properties features —
  structurally compatible (not an official conformance test).
- Bilingual OGC expansion UI card; README/API/SKILL/AGENTS/SBOM/MCP/
  examples sync; workspace version 0.5.0; Renovate stays disabled.

## 0.4.0 — 2026-12-27
- GeoCRS (`crates/geocrs`): CRS identification (short code / OGC URN /
  OGC URL / registered name), EPSG metadata validation (name, datum,
  ellipsoid, axis order, units, ellipsoid/projection parameters with
  per-field mismatches), axis-order validation, and TWD97
  (EPSG:3826) <-> WGS 84 (EPSG:4326 lat,lon / CRS84 lon,lat)
  transformation (Transverse Mercator series, batch up to 1000,
  named coordinates, out-of-area-of-use warnings).
- API: `GET /api/crs` (public), `POST /api/crs/identify`,
  `POST /api/crs/validate`, `POST /api/crs/transform` (x-api-key,
  503 cannot_judge when keys unconfigured). Bilingual GeoCRS UI card
  with live registry; docs/CRS.md accuracy documentation.
- Honest limits: missing/ambiguous (bare TWD97/WGS84)/unknown CRS
  and EPSG:3825 (zone 119) return 400 cannot_judge — never guessed
  or substituted; swapped-looking TWD97 input is refused, never
  auto-swapped. Accuracy ~1 m class (EPSG:3830 null datum
  transformation; projection series <1 mm in area of use), not for
  cadastral/cm surveying. cosign.pub added to the repo for release
  verification.

## 0.3.0 — 2026-12-27
- GeoProcess (`crates/geoprocess`): geometry intersection, point/polygon
  buffer, spatial filtering (polygon/bbox/radius), point-in-polygon
  (inside/outside/boundary, holes), reproducible process records
  (input/output SHA-256, algorithm version, parameters; same input →
  same record_id) and bounded in-memory processing history.
- API: `GET /api/process`, `POST /api/process/point-in-polygon`,
  `POST /api/process/intersection`, `POST /api/process/buffer`,
  `POST /api/process/filter`, `GET /api/process/history`. POST/history
  require x-api-key (503 cannot_judge when keys unconfigured).
- Honest limits: CRS must be explicit (CRS84/EPSG:4326, input lon,lat);
  intersection/polygon buffer support convex hole-free clip/target
  polygons only (otherwise cannot_judge, never a wrong result);
  distances/areas are local equirectangular approximations; history is
  in-memory. Not an OGC API Processes implementation; no conformance
  claimed.

## 0.2.0 — 2026-12-27
- GeoCatalog (`crates/geocatalog`): dataset metadata registry — source
  registration, license/attribution metadata, spatial (explicit CRS,
  bbox validation) / temporal metadata, version tracking.
- GeoTrust integration: adding a version with data computes a SHA-256
  manifest chained to the previous version; supplied manifests must match
  the catalog record; verify + provenance-chain status endpoints.
- API: `GET/POST /api/catalog/sources`, `GET/POST /api/catalog/datasets`
  (q/source/bbox search), `GET /api/catalog/datasets/{id}`,
  `POST /api/catalog/datasets/{id}/versions`,
  `POST /api/catalog/datasets/{id}/verify`. Writes require x-api-key
  (503 cannot_judge when unconfigured). Unknown metadata = cannot_judge.
- Bilingual UI GeoCatalog card with live dataset list; docs/SKILL/MCP sync.
- Honest limits: in-memory catalog (restart resets to demo seed); no OGC
  API Records conformance claimed.

## 0.1.0 — 2026-12-27
- GeoTrust: SHA-256 manifests, verification, provenance hash chain.
- OGC API Features: landing/conformance/collections/items (bbox, pagination).
- Security Gateway: hashed API keys, token-bucket rate limit, audit log.
- Bilingual UI, mimalloc, systemd socket activation, idle exit.
