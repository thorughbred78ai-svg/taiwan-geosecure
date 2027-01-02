# Documentation index (English)

Taiwan GeoSecure — lightweight Rust geospatial data infrastructure with
integrity, provenance and a security gateway. Creator: HHHuang. MIT.
**Honest status:** OGC-related endpoints are incremental and self-tested
only; `conformance_claimed: false`, no official OGC/SensorThings
certification is claimed. Missing evidence is `cannot_judge`, never a
safety verdict. Benchmarks in [BENCHMARK.md](BENCHMARK.md) are localhost
measurements with the stated method, not network or AI-inference latency.

## Start here
- [DEMO.md](DEMO.md) — static demo (screenshot + synthetic sample) and local trial
- [API.md](API.md) — HTTP API surface
- [MODULES.md](MODULES.md) — six-module ecosystem catalogue
- [OGC.md](OGC.md) — OGC API foundations and conformance self-assessment
- [CRS.md](CRS.md) — CRS identification, TWD97 (EPSG:3826) <-> WGS 84

## Trust and evidence
- [EVIDENCE.md](EVIDENCE.md) — GeoRisk evidence records
- [FEDERATION.md](FEDERATION.md) — declared peers, snapshot persistence
- [GEOSTREAM.md](GEOSTREAM.md) — time-series / sensor model and data quality
- [GEOEDR.md](GEOEDR.md) — environmental data retrieval queries
- [GEO-FORMATS.md](GEO-FORMATS.md) — STAC / MVT / GeoParquet / 3D Tiles

## Operations and governance
- [BUILD.md](BUILD.md) · [AUDIT.md](AUDIT.md) · [SBOM.md](SBOM.md)
- [PRIVACY.md](PRIVACY.md) · [PERSONAL-DATA-PROTECTION.md](PERSONAL-DATA-PROTECTION.md)
- [SPEC-COMPLIANCE.md](SPEC-COMPLIANCE.md) · [STRENGTHS.md](STRENGTHS.md)
- [OBSERVABILITY.md](OBSERVABILITY.md) · [EDGE-AI-IOT.md](EDGE-AI-IOT.md) · [FRIGATE-BRIDGE.md](FRIGATE-BRIDGE.md) · [VISION.md](VISION.md)
- [AI.md](AI.md) — local-AI routing rules (secrets never escalate to cloud)
