#!/usr/bin/env bash
set -euo pipefail
BASE="${BASE:-http://127.0.0.1:8937}"
curl -s "$BASE/healthz"; echo
curl -s "$BASE/api/catalog/datasets"; echo
curl -s "$BASE/api/catalog/datasets/demo-stations"; echo
curl -s "$BASE/api/process"; echo
curl -s "$BASE/api/crs"; echo
curl -s "$BASE/ogc/conformance"; echo
curl -s "$BASE/ogc/collections"; echo
curl -s "$BASE/ogc"; echo
curl -s "$BASE/ogc/api"; echo
curl -s "$BASE/ogc/records/collections/geocatalog-datasets/items?q=demo"; echo
curl -s "$BASE/ogc/processes"; echo
curl -s "$BASE/ogc/tileMatrixSets/WorldCRS84Quad"; echo
curl -s "$BASE/ogc/collections/demo-stations/tiles/WorldCRS84Quad/10/369/1715"; echo
curl -s "$BASE/ogc/systems"; echo
curl -s "$BASE/ogc/edr/collections/demo-stations/position?coords=POINT(121.56%2025.03)"; echo
curl -s "$BASE/ogc/collections/demo-stations/items?bbox=121,24.5,122,25.5"; echo
curl -s "$BASE/api/stream"; echo
curl -s "$BASE/api/stream/things"; echo
curl -s "$BASE/api/stream/datastreams"; echo
curl -s "$BASE/api/stream/datastreams/demo-rainfall/observations"; echo
curl -s "$BASE/api/stream/datastreams/demo-rainfall/stats"; echo
curl -s "$BASE/api/stream/datastreams/demo-rainfall/observations.csv"; echo
curl -s "$BASE/api/evidence"; echo
curl -s "$BASE/api/evidence/schema"; echo
curl -s "$BASE/api/evidence/records"; echo
curl -s "$BASE/api/edr"; echo
curl -s "$BASE/ogc/edr/collections"; echo
curl -s "$BASE/ogc/edr/collections/geostream-observations/position?coords=POINT(121.56%2025.03)"; echo
curl -s "$BASE/ogc/edr/collections/geostream-observations/radius?coords=POINT(121.56%2025.03)&within=50&within-units=km"; echo
curl -s "$BASE/ogc/edr/collections/geostream-observations/cube?bbox=121,24,122,26"; echo
curl -s "$BASE/ogc/edr/collections/geostream-observations/trajectory?coords=LINESTRING(121.3%2024.99,121.56%2025.03)&within=5000"; echo
# Live MIT normalization check (needs a local test key in env):
# GEOSEcure_API_KEY=... python3 examples/verify_mit_timeseries.py
# Authenticated (set GEOSEcure_API_KEY locally, never commit):
# curl -s -H "x-api-key: $GEOSEcure_API_KEY" "$BASE/api/gateway/audit"
