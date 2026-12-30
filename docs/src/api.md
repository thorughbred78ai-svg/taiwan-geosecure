# API overview / API 概覽

- `GET /ogc/...` OGC API Features + incremental expansion endpoints (self-tested, not certified).
- GeoCRS transform, GeoCatalog, GeoStream, GeoEDR, GeoFederation and gateway endpoints — see `docs/API.md`, `docs/OGC.md`, `docs/CRS.md`, `docs/GEOSTREAM.md`, `docs/GEOEDR.md`, `docs/FEDERATION.md` in the repository.
- Writes require an API key; unconfigured keys return 503 `cannot_judge`.
