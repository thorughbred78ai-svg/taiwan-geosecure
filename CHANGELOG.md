# Changelog

## 0.7.0 — 2026-12-27
- GeoRisk Evidence (`crates/georisk-evidence`, format
  `georisk-evidence/1.0`): standardized auditable analysis-result
  records binding input dataset ids/versions/integrity refs
  (SHA-256 / GeoTrust manifest hash), algorithm id+version, model
  id+version (or explicit `model_not_applicable`), parameters,
  execution timestamp (RFC 3339 with timezone; naive rejected,
  omitted = server receipt time labelled as such), output ref
  (+SHA-256), bilingual limitations, and uncertainty (level +
  bilingual description + optional quantitative value), with an
  optional previous-record chain link. `evidence_id` is the SHA-256
  content hash over canonical sorted-key JSON (excludes submitter
  and receipt time), so identical claims are idempotent.
- API: `GET /api/evidence`, `GET /api/evidence/schema`,
  `GET /api/evidence/records` (status/q/limit/offset),
  `GET /api/evidence/records/{id}`, `POST /api/evidence/records`
  (201, idempotent re-submit 200), `POST /api/evidence/validate`
  (dry-run), `POST /api/evidence/verify`
  (verified_complete/cannot_judge/mismatch). Reads public;
  writes/validate/verify require x-api-key (503 cannot_judge when
  keys unconfigured, 401 wrong key). Bilingual GeoRisk Evidence UI
  card.
- Honest limits: records are auditable claims, not verdicts.
  Missing integrity refs, model version, output hash, limitations,
  uncertainty, or caller-supplied execution timestamp ⇒ status
  cannot_judge with stable warning codes, never safe/good.
  Verification proves non-alteration after hashing + completeness
  only; it does not prove inputs exist, outputs are correct, or
  conclusions are sound. In-memory store (max 1,000 records,
  canonical record ≤ 64 KiB; restart resets to one labelled demo
  record, cannot_judge). No external standard/certification claimed.
  See docs/EVIDENCE.md.
- Bilingual README/API/SKILL/AGENTS/SBOM/MCP/examples sync;
  workspace version 0.7.0; Renovate stays disabled.

## 0.6.0 — 2026-12-27
- GeoStream (`crates/geostream`): modular time-series / sensor
  integration layer. Evaluation of OGC SensorThings API vs OGC API -
  Connected Systems (docs/GEOSTREAM.md): adopts their shared
  Thing/Datastream/Observation vocabulary behind a small explicit
  REST API instead of inventing a proprietary interface; full STA
  (OData $filter/$expand, MQTT, tasking) is out of scope.
- API: `GET /api/stream`, `GET/POST /api/stream/things`,
  `GET/POST /api/stream/datastreams`,
  `GET/POST /api/stream/datastreams/{id}/observations` (time-range
  `from`/`to`, epoch or RFC 3339, naive = Asia/Taipei; upsert by
  epoch), `GET .../stats` (count/with/without, min/max/mean,
  first/last/change/change_pct, trend), `GET .../observations.csv`,
  `POST /api/stream/normalize` (dry-run or ingest). Reads public;
  writes/normalize require x-api-key (503 cannot_judge when keys
  unconfigured, 401 wrong key). Bilingual GeoStream UI card.
- Honest limits: NOT certified — neither a SensorThings nor a
  Connected Systems implementation, no official conformance test
  suite run, no conformance claimed. In-memory store (restart resets
  to 3 demo Things/Datastreams with zero observations); empty series
  and null results are cannot_judge (never safe/good, never zero);
  gaps are never interpolated or derived from another variable;
  one-second resolution.
- Integration verification 2026-12-27 (Omarchy loopback, live;
  re-runnable via examples/verify_mit_timeseries.py):
  taiwan-water-hub 8936 reservoir/all/storage_pct 24 points
  (min 76.5, max 81.9, mean 80.275, trend down, skipped 0 — matches
  source stats); taiwan-water-level-alert 8917 station
  3764200RV20002 12 points (min -0.13 m, max 0.265 m, mean 0.09375,
  trend down, skipped 0; index coverage 12 snapshots / 17,871 valid
  points / 1,494 stations, indicators completeness 86.97%);
  taiwan-air-quality 8928 national_avg_aqi 0 points, honest
  cannot_judge without MOENV key (mean null, not fabricated);
  taiwan-tdx-status 8927 availability_pct 5 points (62.5%, trend
  stable, skipped 0). Normalize+ingest, range query, stats, and CSV
  verified end to end on an empty test port.
- Bilingual README/API/SKILL/AGENTS/SBOM/MCP/examples sync;
  workspace version 0.6.0; Renovate stays disabled.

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
