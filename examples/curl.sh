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
# Authenticated (set GEOSEcure_API_KEY locally, never commit):
# curl -s -H "x-api-key: $GEOSEcure_API_KEY" "$BASE/api/gateway/audit"
