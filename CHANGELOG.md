# Changelog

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
