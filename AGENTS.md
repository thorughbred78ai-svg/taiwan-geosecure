# AGENTS.md — AI agent handoff / AI 接續文件

Taiwan GeoSecure (v0.9.0). Read this before changing code so any
AI agent (Muse, ChatGPT, others) can continue without re-deriving context.

## Stable modules (do not rewrite without technical justification)
- `crates/geotrust` — SHA-256 manifests, `verify`, provenance hash chain.
- `crates/geocatalog` — dataset/source/license/spatial/temporal metadata,
  version tracking bound to GeoTrust manifests (v0.2.0). In-memory only;
  restart resets to demo seed. No OGC Records conformance claimed.
- `crates/geoprocess` — intersection/buffer/spatial filter/
  point-in-polygon, reproducible records + bounded history (v0.3.0).
- `crates/geocrs` — CRS identification, EPSG metadata/axis-order
  validation, TWD97 (EPSG:3826) <-> WGS 84 (EPSG:4326/CRS84)
  transform (v0.4.0). Unknown/ambiguous CRS = cannot_judge; datum
  step is EPSG:3830 null transformation (~1 m), never claim more.
- `crates/ogc-features` — OGC API Features core types, bbox/pagination.
- `crates/ogc-expansion` — incremental Common/Records/Processes/Tiles/
  Connected Systems/EDR foundation (v0.5.0). Self-tested only, NOT
  certified: conformsTo lists Features only, expansion standards carry
  conformance_claimed=false. Demo systems/EDR data labelled demo.
- `crates/geostream` — Thing/Datastream/Observation time-series/sensor
  integration (v0.6.0): time-range query, stats, CSV, normalizers for
  taiwan-water-hub / taiwan-water-level-alert / taiwan-air-quality /
  taiwan-tdx-status shapes. Adopts SensorThings/Connected Systems
  vocabulary only; NOT certified, no conformance claimed. In-memory;
  empty/null = cannot_judge, never interpolated; naive time =
  Asia/Taipei. Evaluation + live verification in docs/GEOSTREAM.md.
- `crates/georisk-evidence` — standardized auditable analysis-result
  records (v0.7.0, `georisk-evidence/1.0`): input dataset
  ids/versions/integrity refs, algorithm/model versions (or explicit
  not-applicable), parameters, execution timestamp, output ref,
  bilingual limitations + uncertainty, SHA-256 content hash over
  canonical sorted-key JSON (idempotent identical claims). Missing
  evidence = cannot_judge, never a verdict; verify proves
  non-alteration + completeness only. In-memory; demo seed labelled
  cannot_judge. Format in docs/EVIDENCE.md.
- `crates/geoedr` — GeoEDR environmental data retrieval (v0.9.0):
  OGC API - Environmental Data Retrieval position/area/radius/cube/
  trajectory query concepts over GeoStream observations
  (`geostream-observations` collection) + labelled demo stations.
  Incremental, NOT certified, conformance_claimed=false; empty/null
  = cannot_judge, never interpolated; CRS84 lon,lat only (other crs
  rejected); GeoJSON only; vertical z = cannot_judge. Queries are
  public reads; data enters via GeoStream writes (x-api-key).
  Verified against local MIT APIs (docs/GEOEDR.md,
  examples/verify_geoedr.py).
- Six-module classification (v0.8.0): 56 public MIT projects in
  GeoCatalog from catalog/modules.json (docs/MODULES.md).
- `crates/geofederation` — declared-peer registry + checksummed
  snapshot persistence (Unreleased, proposed v0.10.0): capability
  allowlist, https-only (loopback http ok), NO live probe (SSRF),
  trust always cannot_judge/verified=false; snapshot import atomic.
  OGC checklist GET /ogc/conformance/checklist (self-assessment,
  official suite not run, no claim upgraded). Security Gateway key
  rotation prev/next overlap + hash-chained audit with anchor.
  GeoStream quality report (gaps only vs declared interval).
- `crates/security-gateway` — hashed API keys, token bucket, audit ring.
- Root binary — axum server only; business logic stays in crates.

## Rules
- Never fake data or conformance; unknown = `cannot_judge` / `geometry: null`.
- No secrets in repo/chat; keys via mode-600 env file (`GEOSEcure_API_KEYS`).
- Bilingual zh-TW/English UI + README; creator HHHuang; no header logos.
- mimalloc default, systemd socket activation, idle exit 600s,
  BIND_ADDR > PORT > 127.0.0.1:8937, bind failure exits 1 (no panic).
- Local test first (Omarchy), save GitHub Actions quota.
- One module at a time; report files/build/tests/security/limitations/next.

## Roadmap (Task 002 order)
GeoCatalog (done v0.2.0) → GeoProcess (done v0.3.0) → GeoCRS (done
v0.4.0: EPSG:3826/4326/CRS84, never assume CRS) → OGC API expansion
(done v0.5.0 incremental: Common/Records/Processes/Tiles/Connected
Systems/EDR foundation, not certified, no conformance claim without
official tests) → GeoStream (done v0.6.0: SensorThings vs Connected
Systems evaluation in docs/GEOSTREAM.md, Thing/Datastream/Observation,
MIT time-series normalization verified live, not certified) →
GeoRisk Evidence (done v0.7.0: auditable analysis-result format,
docs/EVIDENCE.md) → six-module classification (done v0.8.0) →
GeoEDR (done v0.9.0: EDR position/area/radius/cube/trajectory over
GeoStream, not certified, docs/GEOEDR.md) → Federation registry +
snapshot persistence + OGC checklist + key rotation/audit chain +
GeoStream quality (Unreleased, proposed v0.10.0, docs/FEDERATION.md;
peer probing/harvesting still future, trust cannot_judge).
