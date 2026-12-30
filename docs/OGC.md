# OGC API expansion (v0.5.0, GeoEDR v0.9.0) / OGC API 擴充

Incremental foundation endpoints, self-tested locally only.
**Not certified**: no official OGC conformance test suite has been
run, so no conformance is claimed for Common, Records, Processes,
Tiles, Connected Systems, or EDR. `GET /ogc/conformance` lists in
`conformsTo` only the OGC API Features classes implemented since
v0.1.0; the expansion standards appear under
`implemented_incremental` with `conformance_claimed: false` and
`certification: "not_certified"`.

增量基礎端點，僅經本機自測。**未認證**：未執行官方 OGC 符合性
測試套件，不宣稱 Common、Records、Processes、Tiles、Connected
Systems、EDR 符合性。`GET /ogc/conformance` 的 `conformsTo` 僅列
v0.1.0 起已實作的 OGC API Features 類別；擴充標準列於
`implemented_incremental`，`conformance_claimed: false`、
`certification: "not_certified"`。

## Endpoints

| Standard | Endpoints | Notes |
|---|---|---|
| Common | `GET /ogc`, `/ogc/conformance`, `/ogc/api` | Landing links, conformance (not certified), OpenAPI 3.0 description |
| Records | `GET /ogc/records/collections`, `.../{id}`, `.../{id}/items?q=&source=&bbox=&limit=&offset=&type=`, `.../items/{recordId}` | GeoCatalog datasets as the `geocatalog-datasets` records collection; geometry = registered bbox polygon or `null` (unknown = `cannot_judge`) |
| Processes | `GET /ogc/processes`, `GET /ogc/processes/{id}`, `POST /ogc/processes/{id}/execution` | Sync execution wrapping GeoProcess `point-in-polygon` / `intersection` / `buffer` / `spatial-filter`; body `{"inputs": {...}}` (bare inputs also accepted); `x-api-key` required, `503 cannot_judge` when keys unconfigured, `401` bad key; no async jobs |
| Tiles | `GET /ogc/tileMatrixSets`, `GET /ogc/tileMatrixSets/WorldCRS84Quad`, `GET /ogc/collections/{id}/tiles`, `GET /ogc/collections/{id}/tiles/WorldCRS84Quad/{z}/{row}/{col}` | GeoJSON vector tiles, levels 0–18; point features inside the tile only, unknown geometry excluded; out-of-range tile = 400 |
| Connected Systems | `GET /ogc/systems`, `GET /ogc/systems/{id}`, `GET /ogc/systems/{id}/datastreams`, `.../datastreams/{dsId}/observations` | Demo systems/datastreams, explicitly sample data; observations return an honest empty `cannot_judge` result — no live or fabricated values |
| EDR (GeoEDR v0.9.0) | `GET /ogc/edr`, `GET /ogc/edr/collections`, `GET /ogc/edr/collections/{id}`, `.../position`, `.../area`, `.../radius`, `.../cube`, `.../trajectory`; info `GET /api/edr` | Two collections: `geostream-observations` (GeoStream observations incl. MIT-normalized series) + `demo-stations` (labelled sample, no observations). `parameter-name`/`datetime`/`within`/`bbox` per docs/GEOEDR.md; empty/null = cannot_judge; CRS84 only; GeoJSON only; not certified |

## Interoperability check / 互通驗證 (2026-12-27, Omarchy loopback)

Verified against completed MIT projects on the same host (socket
activation woke idle services; all HTTP 200, `application/json`):

| Service | Port | `GET /ogc/collections` count | First collection items (`?limit=2`) |
|---|---:|---:|---|
| taiwan-water-hub | 8936 | 16 | `reservoir`: FeatureCollection, numberMatched 98, 2 returned, Point features |
| taiwan-gis-ai | 8931 | 114 | `ncdr-alerts`: FeatureCollection, numberMatched 87, 2 returned, Point features |
| taoyuan-impact | 8888 | 9 | `villages`: FeatureCollection, numberMatched 529, 2 returned, Polygon features |
| taiwan-geosecure (this) | 8937 | 1 | `demo-stations`: FeatureCollection, numberMatched 4, 2 returned, Point features |

Compatibility: all four return `collections[]` with `id` and items
as GeoJSON `FeatureCollection` with `numberMatched` and features
carrying `type`/`id`/`geometry`/`properties` — the same structure
GeoSecure serves and its Records/Tiles/EDR GeoJSON outputs follow.
This is a structural interoperability check against local services,
not an official OGC conformance test.

互通性：四服務皆回 `collections[]`（含 `id`）與 GeoJSON
`FeatureCollection` items（含 `numberMatched`，features 含
`type`/`id`/`geometry`/`properties`），與 GeoSecure 及本次
Records/Tiles/EDR GeoJSON 輸出結構相容。此為本機服務結構互通
檢查，非官方 OGC 符合性測試。

## Limits / 限制

- No async process jobs, no CQL2 filter language, no HTML
  representations, single tile matrix set (WorldCRS84Quad), no
  raster/MVT tiles, demo-only Connected Systems data.
- GeoEDR: no CoverageJSON/NetCDF, no locations/instances query
  types, no vertical dimension, no interpolation/gridding;
  station-point data as registered in GeoStream (docs/GEOEDR.md).
- Records/Processes/Tiles/Connected Systems/EDR are foundation
  subsets; full standard coverage is future work, one stage at a
  time, and conformance will only be claimed after official tests.

## GeoStream relationship / 與 GeoStream 的關係 (v0.6.0)

GeoStream (`/api/stream/*`, docs/GEOSTREAM.md) adopts the
Thing/Datastream/Observation vocabulary shared by OGC SensorThings
API and Connected Systems, but it is a separate integration layer:
the Connected Systems demo resources above remain demo-only with
honestly empty observations, and neither surface claims SensorThings
or Connected Systems conformance.

GeoStream（/api/stream/*，docs/GEOSTREAM.md）採用 OGC SensorThings
API 與 Connected Systems 共通的 Thing/Datastream/Observation
詞彙，但為獨立整合層：上方 Connected Systems 示範資源仍為示範資料
且觀測誠實為空，兩者皆不宣稱 SensorThings 或 Connected Systems
符合性。

## Conformance checklist / 符合性清單 (self-assessment)

`GET /ogc/conformance/checklist` lists, per standard (Common,
Features, Records, Processes, Tiles, Connected Systems, EDR), which
requirements are `implemented_self_tested`, `partial`, or `missing`,
with `official_test_suite: "not_run_official"` and
`conformance_claimed: false` for every standard. It is a
self-assessment against implemented endpoints only — the official
OGC conformance test suites have not been run, so nothing here
upgrades any claim. Known gaps include HTML encoding, CQL2,
async process jobs, MVT/raster tiles, Connected Systems CRUD/MQTT,
and EDR locations/instances/CoverageJSON/vertical dimension.

`GET /ogc/conformance/checklist` 逐標準（Common、Features、
Records、Processes、Tiles、Connected Systems、EDR）列出需求為
`implemented_self_tested`／`partial`／`missing`，每標準皆
`official_test_suite: "not_run_official"`、
`conformance_claimed: false`。此為依已實作端點的自我評估，未執行
官方 OGC 符合性測試套件，不升級任何宣稱。已知缺口含 HTML 編碼、
CQL2、非同步 process jobs、MVT/點陣圖磚、Connected Systems
CRUD/MQTT、EDR locations/instances/CoverageJSON/垂直維度。

## Local self-test validator / 本機自測 validator

`python3 scripts/ogc_local_validator.py [--timeout 10] [BASE_URL ...]`
(defaults: GeoSecure 8937, Water Hub 8936, GIS AI 8931) checks `/`,
`/ogc`, `/ogc/conformance`, `/ogc/collections`, `/stac`,
`/stac/collections` for 200/JSON shape, `links`/`conformsTo`, and
`conformance_claimed: false` + `not_certified`. It is a local checklist
only — not the official OGC conformance test suite, and passing it does
not claim certification. 本機清單自測，非官方測試，通過不宣稱認證。
