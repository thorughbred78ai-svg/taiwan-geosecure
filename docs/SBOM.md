# SBOM

Direct dependencies (see Cargo.lock for full pinned graph):
axum, tokio, serde, serde_json, sha2, mimalloc (optional, default on).
Workspace crates: geotrust, geocatalog, geoprocess, geocrs,
ogc-features, ogc-expansion, geostream, georisk-evidence,
geoedr, security-gateway. GeoCRS, ogc-expansion, geostream, and
geoedr add no
external dependencies (serde/serde_json only, already in the
graph); georisk-evidence uses sha2 (already in the graph via
geotrust).
Generate a full SBOM with `cargo cyclonedx` or `cargo sbom` if needed;
licenses are MIT/Apache-2.0 compatible. `cargo audit` runs in CI.
