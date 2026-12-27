# SBOM

Direct dependencies (see Cargo.lock for full pinned graph):
axum, tokio, serde, serde_json, sha2, mimalloc (optional, default on).
Workspace crates: geotrust, geocatalog, ogc-features, security-gateway.
Generate a full SBOM with `cargo cyclonedx` or `cargo sbom` if needed;
licenses are MIT/Apache-2.0 compatible. `cargo audit` runs in CI.
