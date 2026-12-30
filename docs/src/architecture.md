# Architecture / 架構

- Workspace of focused crates under `crates/` (geotrust, geocatalog, geoprocess, geocrs, ogc-features, ogc-expansion, security-gateway, geostream, georisk-evidence, geoedr, geo-ai, geofederation); the root binary wires them behind one axum server.
- Unknown/ambiguous CRS, missing keys and empty series are `cannot_judge`, never guessed and never presented as safe.
- Bind: systemd socket activation (fd 3) or `BIND_ADDR` > `PORT` > `127.0.0.1:8937`; idle exit 600s; graceful shutdown.

See `ARCHITECTURE.md` in the repository for detail.
