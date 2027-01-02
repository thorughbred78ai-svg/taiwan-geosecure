# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.10.1](https://github.com/thorughbred78ai-svg/taiwan-geosecure/releases/tag/taiwan-geosecure-v0.10.1) - 2027-01-02

### Added

- edge AI anomaly detection and hash-chain integrity
- Docker one-command install, GHCR workflow on tag
- add homepage entry card for new feature API
- edge AI IoT local decision endpoint
- adopt hh-spec-v3 verification gate and local AI default
- local-first AI tasks, 90C thermal guard, day/night Primer theme
- local AI status card with load-adaptive params
- six-language UI, PMTiles and collector evidence/datum metadata
- Primer UI tokens, OGC conformance flags, local validator
- homepage STAC/GeoParquet/3D Tiles entry cards
- geo formats, docs/bench/fuzz/otel, six-language README
- *(geo-ai)* add confidence-aware review worker v0.2.0
- *(geo-ai)* add hybrid geospatial AI engine
- GeoEDR environmental data retrieval position/area/radius/cube/trajectory v0.9.0 (not certified)
- six-module classification of 56 public MIT projects in GeoCatalog v0.8.0
- GeoRisk Evidence auditable analysis-result records v0.7.0
- GeoStream time-series/sensor integration Thing/Datastream/Observation v0.6.0 (not certified)
- OGC API expansion Common/Records/Processes/Tiles/Connected Systems/EDR v0.5.0 (incremental, not certified)
- GeoCRS CRS identification, EPSG metadata/axis-order validation, TWD97/WGS84 transform v0.4.0
- GeoProcess spatial analysis v0.3.0
- GeoCatalog dataset metadata registry v0.2.0
- Taiwan GeoSecure foundation v0.1.0 (GeoTrust, OGC API Features, Security Gateway)

### Fixed

- six-language UI switching (hh-i18n-v2)
- dark mode text/background contrast (hh-dark-fix-v2)

### Other

- add Zenodo DOI badge and citation
- disaster resilience and civic-tech theme
- allow manual Docker publish
- v0.10.1 docs and discovery metadata
- AI discovery metadata (codemeta, CITATION.cff, llms-full, use cases)
- social preview image, llms.txt discovery links, SEO first screen
- PNG architecture diagram in README (Mermaid source kept folded)
- English docs index, architecture diagram, Scorecard badge, promotion drafts
- prefix project name with Taiwan (name, header, description)
- rename to Taiwan realtime water, rain and inundation monitoring
- rename to Taiwan Heavy Rain Disaster Survey Platform
- rename to Taiwan Construction Supervision Records
- rename to Taiwan Sewage Channel Blockage Prediction Platform
- hh-spec-v5 personal-data + VPN access (hh-pii-v1/hh-vpn-v1)
- measured benchmark (binary, homepage latency, RSS)
- add strengths evidence and check
- flagship static demo and six-language summaries
- add demo guide, refresh screenshot and docs entry
- adopt hh-spec-v2 unified spec (international standards, deploy check)
- AI handoff/governance batch (AGENTS, llms.txt, templates, Scorecard/SBOM)
- Bump taiwan-geosecure to v0.10.0
- GeoSecure v0.10 (proposed): GeoFederation, OGC conformance checklist, gateway key rotation/audit chain, GeoStream quality, screenshot
- Homepage entry card for recently added API features (synthetic editable example, bilingual, cannot_judge labelled).
# Changelog

## Unreleased (proposed 0.10.0, not yet released/pushed)
- docs: dated local benchmark (docs/BENCHMARK.md, 2026-12-31 warm localhost; no behaviour change).
- docs: flagship strengthening — static hosted demo link, expanded ja/ko/fr/de README summaries, demo guide update (no behaviour change).
- AI+IoT edge decision API (offline threshold decision, qwen3.5:0.8b think:false, confidential never cloud).
- Geo formats batch 1 (`crates/geo-formats`, docs/GEO-FORMATS.md):
  STAC 1.0 catalog/collections/items/search, MVT 2.1 vector tiles
  (WebMercatorQuad XYZ + TileJSON), GeoParquet 1.1 WKB export,
  3D Tiles 1.1 tileset + GLB points. Pure Rust, no new dependencies;
  vendored byte-identical from taiwan-shared-crates. Self-tested
  incl. independent MVT decoder / Parquet reader; not certified,
  unknowns cannot_judge. OGC checklist MVT item missing -> partial.
- GeoFederation (`crates/geofederation`, docs/FEDERATION.md):
  declared-peer registry (capability allowlist, https-only base URLs
  except loopback http, userinfo/query/fragment rejected), atomic
  checksummed snapshot export/import (`geofederation-snapshot/1.0`),
  optional snapshot-file persistence via
  `GEOSEcure_FEDERATION_SNAPSHOT` (atomic tmp+rename, mode 600,
  invalid file starts empty with cannot_judge log). No live probe
  (SSRF avoidance): peer trust is cannot_judge, verified=false,
  conformance_claimed=false. Writes/snapshot require x-api-key
  (503 cannot_judge unconfigured, 401 wrong key).
- OGC conformance checklist: `GET /ogc/conformance/checklist`
  per-standard self-assessment (implemented_self_tested / partial /
  missing, official_test_suite=not_run_official,
  conformance_claimed=false for every standard). No claim upgraded;
  official OGC suites still not run.
- Security Gateway: API key rotation overlap (`id~next:key` staged,
  `id~prev:key@<epoch>` previous accepted only until epoch, prev
  without expiry refused); audit log is now a SHA-256 hash chain
  with seq/prev_hash/entry_hash, truncation anchor
  (dropped_entries + anchor_hash; pre-anchor history cannot_judge),
  `chain_verified` and key_status (id/role/expiry only) in
  `GET /api/gateway/audit`.
- GeoStream data-quality report:
  `GET /api/stream/datastreams/{id}/quality` (null ratio, interval
  min/max/median, gaps vs operator-declared expected interval;
  undeclared interval = gap_status cannot_judge, never interpolated).
- Honest limits unchanged: other stores remain in-memory; no peer
  probing/harvesting/query federation yet; nothing certified.

## 0.9.0 — 2026-12-27
- GeoEDR (`crates/geoedr`): environmental data retrieval following
  OGC API - Environmental Data Retrieval concepts — `position` /
  `area` / `radius` / `cube` / `trajectory` queries over two
  collections: `geostream-observations` (GeoStream
  Thing/Datastream/Observation data, including series normalized
  from local MIT APIs) and `demo-stations` (labelled sample, no
  observations). Common parameters: `parameter-name` comma list
  (unknown rejected 400; only stations serving a requested
  parameter are candidates), `datetime` instant or `start/end`
  interval with `..` open ends (epoch/RFC 3339, naive =
  Asia/Taipei, exact/range match, never interpolated),
  `within`/`within-units=m|km` (radius; trajectory corridor
  half-width, default 0), cube `bbox` (6-value vertical z bbox =
  400 cannot_judge, never silently ignored), CRS84 lon,lat only
  (other `crs` = 400, axis order never guessed), GeoJSON only
  (CoverageJSON/NetCDF = 400). `GET /api/edr` module info;
  bilingual GeoEDR UI card.
- Honest limits: incremental, self-tested locally only, NOT
  certified — every response carries `conformance_claimed: false`
  / `certification: "not_certified"` and `/ogc/conformance` still
  claims only OGC API Features. Empty results and null values are
  `cannot_judge` (never zero, safe, or good); unknown-position
  stations are excluded and counted; distances are labelled
  `distance_m_approx`. Queries are public reads; observations
  enter only via GeoStream writes (x-api-key, 503 cannot_judge
  when keys unconfigured, 401 wrong key); GeoEDR fetches nothing
  upstream. In-memory store (restart resets to demo seed).
  See docs/GEOEDR.md.
- MIT API verification (2026-12-27, Omarchy loopback,
  examples/verify_geoedr.py): taiwan-water-hub Shihmen Reservoir storage_pct 23 points (mean
  99.73%), taiwan-water-level-alert station 3764200RV20002
  river_level 15 points (mean 0.109 m) — position/area/radius/
  cube/trajectory all matched with valued observations (trajectory
  38 observations across both stations); taiwan-air-quality
  national_avg_aqi 0 points cannot_judge (no MOENV key) and
  taiwan-tdx-status availability_pct 5 points (mean 62.5%) are
  aggregate series with no station location, honestly excluded
  (matched 0, cannot_judge, excluded_unknown_position 1) rather
  than placed at a fabricated point. Error cases 404/400/401 and
  no-key write 503 verified; all checks ok.
- Bilingual README/API/SKILL/AGENTS/SBOM/MCP/examples sync;
  workspace version 0.9.0; Renovate stays disabled
  (`enabled: false`); mimalloc + socket activation unchanged.

## 0.8.0 — 2026-12-27
- Six-module classification of 56 public MIT projects (foundation 8 /
  water 18 / disaster 6 / transport 5 / livelihood 8 / public-works 11)
  registered in GeoCatalog from catalog/modules.json (seeded at startup,
  searchable via GET /api/catalog/datasets?q=<module-id>), generated by
  examples/classify_modules.py (local gh query, fails on unmapped repo).
  docs/MODULES.md + README six-module navigation. No repository deleted;
  each project keeps independent releases, sharing GeoSecure
  OGC/GeoTrust/Security Gateway to cut maintenance cost.
  Spatial/temporal metadata unknown = cannot_judge, never guessed.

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

## Unreleased
- hh-vpn-v1: VPN/private-network access rules in hh-spec-v5 (WireGuard mesh/Tailscale, tailnet ACL least privilege, no public exposure, VPN != authorization). 2026-12-31.
- hh-spec-v5 (hh-pii-v1): personal-data protection checklist, `scripts/check_pii.py` DLP scanner, checker `pii:*` + verify pii-scan gate; zero-trust API / rate-limit / cumulative-anomaly guidance. 2026-12-31 fleet revamp.

- Six-language UI fix (hh-i18n-v2): unified zh-TW/en/ja/ko/fr/de switcher translating visible UI text; untranslated proper nouns/upstream data may remain original or English, cannot_judge never means safe.

- docs: demo/screenshot/docs entry strengthening (DEMO guide, refreshed screenshot).
- hh-spec-v3: verification gate script, AI default qwen3.5:0.8b think:false, low-cost analysis/visual rules.

- docs: strengths check (performance/security/offline/evidence)
