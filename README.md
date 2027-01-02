# Taiwan GeoSecure

Edge AI security for environmental IoT sensors — offline anomaly detection, hash-chain integrity, Frigate-compatible MQTT event bridge (off by default, PII dropped) and local ONNX snapshot detection (D-FINE-Nano/RT-DETRv2, weights not bundled; Taiwan public live-image sources catalogued with terms check). See `docs/EDGE-DEPLOYMENT.md`, `docs/FRIGATE-BRIDGE.md`, `docs/VISION.md`.

Part of the Taiwan disaster-resilience & civic-tech open-data suite (geospatial trust for environmental IoT). See [Taiwan Disaster Resilience & Civic Tech Open Data](https://thorughbred78ai-svg.github.io/resilience.html). `cannot_judge` never means safe.

## Docker (one command)

```bash
docker run --rm -p 127.0.0.1:8937:8937 ghcr.io/thorughbred78ai-svg/taiwan-geosecure:latest
# then open http://127.0.0.1:8937/
```

Or build locally: `docker compose up --build`. The container binds
`0.0.0.0:8937` internally; the example publishes on loopback only.
This service has no login by default — do not expose it to the public
internet without a reverse proxy / access control. Docker 一鍵啟動如上；
預設僅綁本機，對外暴露前請加存取控制。


[繁體中文](README.md) | [English](README.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Français](README.fr.md) | [Deutsch](README.de.md)

<!-- hh-flagship-demo-v1 -->
> **Static hosted demo:** [https://thorughbred78ai-svg.github.io/flagship-demo.html#taiwan-geosecure](https://thorughbred78ai-svg.github.io/flagship-demo.html#taiwan-geosecure) — screenshot + synthetic sample output, no backend/live data. **Local trial:** `cargo run --release` → http://127.0.0.1:8937

**English first screen:** Taiwan GeoSecure is a lightweight Rust geospatial
data infrastructure: **GeoTrust** (SHA-256 dataset manifests, verification,
provenance hash chains), **GeoCatalog** (dataset metadata registry: source
registration, license/attribution, spatial/temporal metadata, version
tracking bound to GeoTrust manifests), **GeoProcess** (intersection,
buffer, spatial filtering, point-in-polygon, reproducible process
records + history), **GeoCRS** (CRS identification, EPSG metadata and
axis-order validation, TWD97 EPSG:3826 <-> WGS 84 EPSG:4326/CRS84
transformation), **OGC API Features** (landing page,
conformance, collections, items with bbox + pagination, CRS84 lon/lat),
**OGC expansion** (incremental Common/Records/Processes/Tiles/Connected
Systems/EDR foundation endpoints, self-tested only, **not certified** —
no official OGC conformance claimed), **GeoStream** (modular
time-series/sensor integration: Thing/Datastream/Observation model
adopting the vocabulary shared by OGC SensorThings API and OGC API -
Connected Systems, time-range queries, statistics, CSV export, and
normalizers for local MIT time-series APIs; **not certified**, no
SensorThings/Connected Systems conformance claimed), **GeoRisk Evidence** (standardized auditable analysis-result records: input dataset ids/versions/integrity refs, algorithm/model versions, parameters, execution timestamp, output ref, bilingual limitations and uncertainty, SHA-256 content hash; missing evidence is `cannot_judge`, never a safety verdict), **GeoEDR** (environmental data retrieval following OGC API - Environmental Data Retrieval concepts: `position`/`area`/`radius`/`cube`/`trajectory` queries over GeoStream observations plus labelled demo stations; incremental, **not certified**, `conformance_claimed: false`; empty/null is `cannot_judge`, never interpolated), **GeoFederation** (declared-peer registry + checksummed snapshot persistence; no live probe, peer trust `cannot_judge`), and **Security Gateway** (hashed API keys with rotation overlap, token-bucket rate limiting, hash-chained audit log). Unreleased batch (proposed v0.10.0) also adds an OGC conformance self-assessment checklist (`GET /ogc/conformance/checklist`, official suite not run, no claim upgraded) and a GeoStream data-quality report (gaps only vs a declared interval, else `cannot_judge`). See docs/FEDERATION.md.
v0.9.0 compiles, tests, verifies data integrity, serves a basic OGC API plus
incremental Records/Processes/Tiles/Connected Systems/EDR foundation
endpoints, a
dataset catalog, and spatial processing, and passes basic security checks (cargo audit, secret
scan, cosign-signed release). Creator: HHHuang. License: MIT OR Apache-2.0.

[![OpenSSF Scorecard](https://api.securityscorecards.dev/projects/github.com/thorughbred78ai-svg/taiwan-geosecure/badge)](https://securityscorecards.dev/viewer/?uri=github.com/thorughbred78ai-svg/taiwan-geosecure)
[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.25892244.svg)](https://doi.org/10.5281/zenodo.25892244)

![Screenshot](docs/screenshot.png)


## Use cases / When to use

- Verify geospatial dataset integrity and provenance before analysis or publication.
- Serve catalogue, spatial-processing and OGC-style endpoints from one local Rust binary.
- Record auditable evidence for analysis results, with missing evidence reported as cannot_judge.
- Validate CRS handling between TWD97 (EPSG:3826) and WGS 84.

Not for: Not a certified OGC implementation and not a safety verdict system; conformance_claimed is false and missing evidence is cannot_judge, never safe.

## Architecture

![Taiwan GeoSecure architecture: GIS client / agent to Security Gateway to GeoCatalog, GeoProcess, OGC API foundations and GeoStream; GeoCatalog to GeoTrust to GeoRisk Evidence; GeoProcess to GeoRisk Evidence; GeoStream to GeoEDR queries](docs/architecture.png)

<details>
<summary>Architecture diagram source (Mermaid)</summary>

```mermaid
flowchart LR
  Client[GIS client / agent] --> GW[Security Gateway<br/>hashed keys, rate limit, audit chain]
  GW --> CAT[GeoCatalog<br/>metadata registry]
  GW --> PROC[GeoProcess<br/>spatial operations]
  GW --> OGC[OGC API foundations<br/>Features / EDR / Records / Tiles]
  GW --> STREAM[GeoStream<br/>observations]
  CAT --> TRUST[GeoTrust<br/>SHA-256 manifests + provenance]
  PROC --> EVID[GeoRisk Evidence<br/>auditable result records]
  STREAM --> EDR[GeoEDR queries]
  TRUST --> EVID
```

</details>

English documentation index: [docs/INDEX.md](docs/INDEX.md).
OGC endpoints are incremental and self-tested only
(`conformance_claimed: false`, not certified); missing evidence is
`cannot_judge`, never a safety verdict.

## Quick start

```sh
cargo test --workspace
cargo run --release            # http://127.0.0.1:8937
curl localhost:8937/healthz
curl localhost:8937/api/catalog/datasets
curl localhost:8937/api/catalog/datasets/demo-stations
curl localhost:8937/api/process
curl localhost:8937/api/crs
curl localhost:8937/ogc/collections
curl 'localhost:8937/ogc/collections/demo-stations/items?bbox=121,24.5,122,25.5'
curl localhost:8937/ogc
curl localhost:8937/ogc/api
curl 'localhost:8937/ogc/records/collections/geocatalog-datasets/items?q=demo'
curl localhost:8937/ogc/processes
curl localhost:8937/ogc/tileMatrixSets/WorldCRS84Quad
curl localhost:8937/ogc/collections/demo-stations/tiles/WorldCRS84Quad/10/369/1715
curl localhost:8937/ogc/systems
curl 'localhost:8937/ogc/edr/collections/demo-stations/position?coords=POINT(121.56%2025.03)'
curl localhost:8937/api/stream
curl localhost:8937/api/stream/datastreams
curl localhost:8937/api/stream/datastreams/demo-rainfall/stats
curl localhost:8937/api/evidence
curl localhost:8937/api/evidence/schema
curl localhost:8937/api/evidence/records
curl localhost:8937/api/edr
curl localhost:8937/ogc/conformance/checklist
curl localhost:8937/api/federation
curl 'localhost:8937/api/stream/datastreams/demo-rainfall/quality?expected_interval_secs=3600'
curl localhost:8937/ogc/edr/collections
curl 'localhost:8937/ogc/edr/collections/geostream-observations/position?coords=POINT(121.56%2025.03)'
curl 'localhost:8937/ogc/edr/collections/geostream-observations/radius?coords=POINT(121.56%2025.03)&within=50&within-units=km'
curl 'localhost:8937/ogc/edr/collections/geostream-observations/cube?bbox=121,24,122,26'
curl 'localhost:8937/ogc/edr/collections/geostream-observations/trajectory?coords=LINESTRING(121.3%2024.99,121.56%2025.03)&within=5000'
```

API keys (never commit): copy `.env.example` to a mode-600 env file and set
`GEOSEcure_API_KEYS=id:key,...`. Catalog writes (`POST /api/catalog/*`),
verify, and audit require the `x-api-key` header. Without keys they return
`503 cannot_judge` — never silently allowed. GeoProcess `POST
/api/process/*` likewise requires `x-api-key`; CRS must be explicit
(CRS84/EPSG:4326, input lon,lat), intersection/polygon buffer support
convex hole-free clip/target polygons only (otherwise `cannot_judge`),
distances/areas are local equirectangular approximations, and every run
returns a reproducible record kept in bounded in-memory history. It is
OGC Processes sync execution (`POST /ogc/processes/{id}/execution`,
`x-api-key`, 503 cannot_judge when unconfigured) wraps the four operations
incrementally and claims no conformance.
GeoCRS `POST /api/crs/identify|validate|transform` likewise requires
`x-api-key`; only EPSG:3826 (TWD97 / TM2 zone 121, easting/northing
metres), EPSG:4326 (authority order lat,lon) and CRS84 (lon,lat) are
supported — missing, ambiguous (bare `TWD97`/`WGS84`) or unknown CRS
returns `400 cannot_judge`, never guessed, and EPSG:3825 (zone 119)
is not substituted with zone 121. Transform accuracy is ~1 m class
(EPSG:3830 null datum transformation; projection series <1 mm in the
area of use), not for cadastral/cm surveying — see `docs/CRS.md`. Demo catalog/collection data
is sample data, not official agency data; unknown positions stay
`geometry: null`, and unknown license/spatial/temporal metadata is reported
as `cannot_judge`, never guessed. The catalog, processing history, GeoStream store, and GeoRisk Evidence store are in-memory in
v0.9.0: restarting resets them to the seeded demo data (persistence is
a later stage). GeoStream writes (`POST /api/stream/*`, including
`/api/stream/normalize`) require `x-api-key` (503 cannot_judge when
unconfigured); reads are public. Empty series and null results are
`cannot_judge` (never safe/good, never zero), gaps are never
interpolated, naive datetimes are Asia/Taipei (+08:00), and demo
datastreams carry no observations. On 2026-12-27 GeoStream
normalization was verified live against taiwan-water-hub (reservoir
storage_pct, 24 points), taiwan-water-level-alert (station
3764200RV20002, 12 points), taiwan-air-quality (national_avg_aqi,
0 points, honest cannot_judge without a MOENV key), and
taiwan-tdx-status (availability_pct, 5 points) — see
`docs/GEOSTREAM.md` and `examples/verify_mit_timeseries.py`. Records (`/ogc/records/collections/geocatalog-datasets/items`) is an
incremental view over GeoCatalog datasets; Tiles serve WorldCRS84Quad
GeoJSON vector tiles; Connected Systems systems/datastreams and EDR
stations are labelled demo data with no live observations. None of the
expansion standards is certified — see `docs/OGC.md`, including the
2026-12-27 interoperability check against taiwan-water-hub (16
collections), taiwan-gis-ai (114), and taoyuan-impact (9), all serving
compatible GeoJSON FeatureCollection items. GeoRisk Evidence writes
(`POST /api/evidence/records|validate|verify`) require `x-api-key`
(503 cannot_judge when unconfigured); reads are public. A record
missing integrity refs, a model version, an output hash, limitations,
uncertainty, or a caller-supplied execution timestamp is stored as
`cannot_judge` — verification proves non-alteration and completeness
only, never that a conclusion is correct or safe. See
`docs/EVIDENCE.md`. GeoEDR queries (`GET /ogc/edr/collections/{id}/position|area|radius|cube|trajectory`,
info at `GET /api/edr`) follow OGC API - Environmental Data
Retrieval concepts over two collections: `geostream-observations`
(GeoStream Things/Datastreams/Observations, including series
normalized from local MIT APIs) and `demo-stations` (labelled
sample, no observations). Common parameters: `parameter-name`
(comma list, unknown rejected), `datetime` instant or
`start/end` interval with `..` open ends (epoch or RFC 3339,
naive = Asia/Taipei, exact/range match, never interpolated),
`within`/`within-units=m|km` for radius and trajectory corridor,
cube `bbox` (vertical z = `cannot_judge`), CRS84 lon,lat only
(other `crs` rejected, axis order never guessed), GeoJSON only.
Empty results and null values are `cannot_judge` (never zero,
safe, or good); unknown-position stations are excluded and
counted. Queries are public reads; observations enter only via
GeoStream writes (`x-api-key`, 503 cannot_judge when
unconfigured, 401 wrong key) — GeoEDR fetches nothing upstream.
Incremental and not certified (`conformance_claimed: false`); see
`docs/GEOEDR.md`, including the 2026-12-27 MIT API verification
(`examples/verify_geoedr.py`).

## Architecture

| Crate | Role |
|---|---|
| `crates/geotrust` | Manifest create/verify, provenance chain |
| `crates/geocatalog` | Dataset/source/license/spatial/temporal metadata, version tracking, GeoTrust manifest binding + chain verification |
| `crates/geoprocess` | Intersection, buffer, spatial filtering, point-in-polygon, reproducible records + history |
| `crates/geocrs` | CRS identification, EPSG metadata/axis-order validation, TWD97<->WGS 84 transform |
| `crates/ogc-features` | OGC collections/features/bbox/pagination types |
| `crates/ogc-expansion` | Incremental Common/Records/Processes/Tiles/Connected Systems/EDR foundation (not certified) |
| `crates/geostream` | Thing/Datastream/Observation time-series/sensor integration, statistics, CSV, MIT API normalizers (not certified) |
| `crates/georisk-evidence` | Standardized auditable analysis-result records (input ids/versions/integrity refs, algorithm/model versions, parameters, execution timestamp, output ref, limitations, uncertainty, content hash) |
| `crates/geoedr` | GeoEDR environmental data retrieval: OGC EDR position/area/radius/cube/trajectory query concepts over GeoStream observations (incremental, not certified) |
| `crates/security-gateway` | Hashed keys, rate limiter, audit ring |
| root binary | axum server, mimalloc, systemd socket activation, idle exit |

Next modules (one at a time): Federation.
See `AGENTS.md`.

---

## 繁體中文

Taiwan GeoSecure 是輕量 Rust 地理空間資料基礎設施：**GeoTrust**（SHA-256
資料 manifest、驗證、來源追溯 hash chain）、**GeoCatalog**（資料集
metadata 目錄：來源註冊、授權／署名、空間／時間 metadata、版本追蹤並
綁定 GeoTrust manifest）、**GeoProcess**（交集、緩衝區、空間篩選、
點在多邊形內、可重現處理紀錄與歷史）、**GeoCRS**（CRS 識別、EPSG
metadata／軸序驗證、TWD97 EPSG:3826 ↔ WGS 84 EPSG:4326/CRS84 轉換）、
**OGC API Features**（landing/conformance/
collections/items，bbox＋分頁，CRS84 lon,lat）、**OGC 擴充**（增量
Common/Records/Processes/Tiles/Connected Systems/EDR 基礎端點，僅本機
自測，**未認證**，不宣稱官方 OGC 符合性）、**GeoStream**（模組化
時間序列/感測整合：Thing/Datastream/Observation 模型，採用 OGC
SensorThings API 與 OGC API - Connected Systems 共通詞彙，時間範圍
查詢、統計、CSV 匯出、本機 MIT 時間序列正規化器；**未認證**，不宣稱
SensorThings/Connected Systems 符合性）、**GeoRisk Evidence**（標準化可稽核分析結果紀錄：輸入資料集 id/版本/完整性參照、演算法/模型版本、參數、執行時間戳、輸出參照、雙語限制與不確定性、SHA-256 內容雜湊；缺證據標示 cannot_judge，絕非安全判定）、**GeoEDR**（依 OGC API - Environmental Data Retrieval 概念的環境資料查詢：以 GeoStream 觀測與標示示範站點提供 `position`/`area`/`radius`/`cube`/`trajectory` 五種查詢；增量實作、**未認證**、`conformance_claimed: false`；空/null 標示 `cannot_judge`，絕不內插）、**安全閘道**（金鑰雜湊
儲存、token bucket 限流、稽核紀錄）。v0.9.0 可編譯、可測試、可驗證資料
完整性、提供基本 OGC API 與增量 Records/Processes/Tiles/Connected
Systems/EDR 基礎端點、資料目錄與空間分析、通過基本資安檢查（cargo audit、
secret scan、cosign 簽章 Release）。創作者 HHHuang，MIT。

未設定金鑰時 catalog 寫入／verify／audit 回 `503 cannot_judge`，絕不假裝
通過；示範資料非官方資料，座標未知保持 `geometry: null`，未知授權／
空間／時間 metadata 標示 `cannot_judge` 絕不臆測。GeoProcess 的
`POST /api/process/*` 需 `x-api-key`，CRS 必須明示（CRS84/EPSG:4326，
輸入 lon,lat），交集／多邊形緩衝僅支援無洞凸多邊形（否則
`cannot_judge`），距離／面積為本地等距圓柱近似，每次運算附可重現
紀錄並存入有界記憶體歷史；OGC Processes 同步執行（POST
/ogc/processes/{id}/execution，需 x-api-key，未設回 503 cannot_judge）
增量包裝四運算，不宣稱符合性。
GeoCRS 的 `POST /api/crs/identify|validate|transform` 需 `x-api-key`，
僅支援 EPSG:3826（TWD97 二度分帶 zone 121，easting/northing 公尺）、
EPSG:4326（軸序 lat,lon）、CRS84（lon,lat）；未明示、歧義（僅寫
TWD97/WGS84）或未知 CRS 回 `400 cannot_judge` 絕不臆測，EPSG:3825
（zone 119）不以 zone 121 代替。轉換精度約 1 m 等級（EPSG:3830
零位移基準轉換；投影級數於適用範圍內 <1 mm），不適用地籍／公分級
測量，詳見 `docs/CRS.md`。
v0.9.0 目錄、處理歷史、GeoStream 與 GeoRisk Evidence 儲存為記憶體內儲存，重啟後回復
示範資料（持久化為後續階段）。GeoStream 寫入（POST /api/stream/*，
含 /api/stream/normalize）需 x-api-key（未設回 503 cannot_judge），
讀取公開。空歷線與 null 測值標示 cannot_judge（不代表安全/良好，
也不當作零），缺口絕不內插，無時區時間以 Asia/Taipei（+08:00）
解讀，示範 datastream 無觀測值。2026-12-27 已實測 GeoStream 正規化
對接 taiwan-water-hub（水庫 storage_pct，24 筆）、
taiwan-water-level-alert（站 3764200RV20002，12 筆）、
taiwan-air-quality（national_avg_aqi，0 筆，無 MOENV 金鑰誠實
cannot_judge）、taiwan-tdx-status（availability_pct，5 筆），詳見
docs/GEOSTREAM.md 與 examples/verify_mit_timeseries.py。Records 為 GeoCatalog datasets 的增量檢視；Tiles
提供 WorldCRS84Quad GeoJSON 向量 tile；Connected Systems 與 EDR 為標示
示範資料，無即時觀測值。擴充標準皆未認證，詳見 docs/OGC.md（含
2026-12-27 與 taiwan-water-hub 16、taiwan-gis-ai 114、taoyuan-impact 9
個 collections 的互通驗證，items 皆為相容 GeoJSON FeatureCollection）。
不宣稱未通過官方測試的 OGC 符合性。無法判讀不代表安全。GeoRisk
Evidence 寫入（POST /api/evidence/records|validate|verify）需
x-api-key（未設回 503 cannot_judge），讀取公開；缺完整性參照、模型
版本、輸出雜湊、限制、不確定性或呼叫端執行時間戳的紀錄以
cannot_judge 儲存——驗證僅證明未竄改與完整性，不證明結論正確或
安全。詳見 docs/EVIDENCE.md。GeoEDR 查詢（GET /ogc/edr/collections/{id}/position|area|radius|cube|trajectory，資訊 GET /api/edr）依 OGC API - Environmental Data Retrieval 概念提供兩 collection：geostream-observations（GeoStream Thing/Datastream/Observation，含本機 MIT API 正規化歷線）與 demo-stations（標示示範、無觀測）。共通參數：parameter-name（逗號清單，未知拒絕）、datetime 瞬時或 start/end 區間（.. 開放端；epoch 或 RFC 3339，無時區以 Asia/Taipei 解讀，精確/區間比對，絕不內插）、radius 與 trajectory 走廊 within/within-units=m|km、cube bbox（垂直 z 為 cannot_judge）、僅 CRS84 lon,lat（其他 crs 拒絕，絕不臆測軸序）、僅 GeoJSON。空結果與 null 測值標示 cannot_judge（絕不當作零、安全或良好）；座標未知站點排除並計數。查詢為公開讀取；觀測僅經 GeoStream 寫入（需 x-api-key，未設回 503 cannot_judge，錯鑰 401），GeoEDR 本身不抓取上游。增量實作未認證（conformance_claimed: false），詳見 docs/GEOEDR.md（含 2026-12-27 MIT API 驗證 examples/verify_geoedr.py）。

## 資安與信任

SECURITY.md、docs/BUILD.md、docs/PRIVACY.md、docs/SBOM.md、docs/AUDIT.md、
docs/CRS.md、docs/OGC.md、docs/GEOSTREAM.md、docs/EVIDENCE.md、docs/GEOEDR.md、docs/FEDERATION.md（GeoFederation 宣告式同儕登錄＋快照持久化，不探測、信任 cannot_judge；金鑰輪替與稽核 hash chain；OGC 符合性自我評估清單未跑官方測試不升級宣稱）；Release 附 SHA256SUMS 與 cosign bundle（以 repo 內
cosign.pub 驗證）。Renovate 停用、Dependabot 啟用。

## Geo formats batch 1 / 地理格式批次 1 (unreleased / 未發布)

STAC 1.0 (`/stac`, `/stac/collections`, `/stac/search`), MVT 2.1 vector
tiles (`/tiles/{id}/{z}/{x}/{y}.mvt`, `/tilejson/{id}`), GeoParquet 1.1
export (`/ogc/collections/{id}/items.parquet`), and 3D Tiles 1.1
(`/3dtiles/{id}/tileset.json` + `points.glb`). Self-tested only, not
certified; unknowns are `cannot_judge`, never guessed. See
[docs/GEO-FORMATS.md](docs/GEO-FORMATS.md).

STAC 1.0 目錄/集合/搜尋、MVT 2.1 向量圖磚、GeoParquet 1.1 匯出與
3D Tiles 1.1 tileset + GLB 點雲。僅本機自測、未認證；未知值
`cannot_judge` 不臆測。詳見 [docs/GEO-FORMATS.md](docs/GEO-FORMATS.md)。

<!-- MODULES:START -->
## 六大應用模組導覽 / Six-Module Navigation

- **GeoSecure 基礎 / GeoSecure Foundation** (8): [meeting-survey](https://github.com/thorughbred78ai-svg/meeting-survey) · [omarchy-health-watch](https://github.com/thorughbred78ai-svg/omarchy-health-watch) · [pdf-reviewer](https://github.com/thorughbred78ai-svg/pdf-reviewer) · [taiwan-geosecure](https://github.com/thorughbred78ai-svg/taiwan-geosecure) · [taiwan-gis-ai](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [taiwan-gov-data-mcp](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [taiwan-open-dashboard](https://github.com/thorughbred78ai-svg/taiwan-open-dashboard) · [taiwan-rust-service-template](https://github.com/thorughbred78ai-svg/taiwan-rust-service-template)
- **水資源 / Water Resources** (18): [river-smart-platform](https://github.com/thorughbred78ai-svg/river-smart-platform) · [stormwater-design](https://github.com/thorughbred78ai-svg/stormwater-design) · [taiwan-1d-hydraulics](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics) · [taiwan-groundwater](https://github.com/thorughbred78ai-svg/taiwan-groundwater) · [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf) · [taiwan-outflow-check](https://github.com/thorughbred78ai-svg/taiwan-outflow-check) · [taiwan-water-data](https://github.com/thorughbred78ai-svg/taiwan-water-data) · [taiwan-water-hub](https://github.com/thorughbred78ai-svg/taiwan-water-hub) · [taiwan-water-level-alert](https://github.com/thorughbred78ai-svg/taiwan-water-level-alert) · [taiwan-water-open-series](https://github.com/thorughbred78ai-svg/taiwan-water-open-series) · [taiwan-water-quality](https://github.com/thorughbred78ai-svg/taiwan-water-quality) · [taiwan-water-use](https://github.com/thorughbred78ai-svg/taiwan-water-use) · [taoyuan-rain-survey](https://github.com/thorughbred78ai-svg/taoyuan-rain-survey) · [taoyuan-water-monitor](https://github.com/thorughbred78ai-svg/taoyuan-water-monitor) · [taoyuan-water-service](https://github.com/thorughbred78ai-svg/taoyuan-water-service) · [water-ai-iso](https://github.com/thorughbred78ai-svg/water-ai-iso) · [water-law-prompt](https://github.com/thorughbred78ai-svg/water-law-prompt) · [water-reclamation-platform](https://github.com/thorughbred78ai-svg/water-reclamation-platform)
- **防災 / Disaster Prevention** (6): [pumpsquad](https://github.com/thorughbred78ai-svg/pumpsquad) · [taiwan-disaster-dispatch](https://github.com/thorughbred78ai-svg/taiwan-disaster-dispatch) · [taiwan-flood-impact](https://github.com/thorughbred78ai-svg/taiwan-flood-impact) · [taiwan-hillside-conservation](https://github.com/thorughbred78ai-svg/taiwan-hillside-conservation) · [taiwan-seismic-design](https://github.com/thorughbred78ai-svg/taiwan-seismic-design) · [taoyuan-impact](https://github.com/thorughbred78ai-svg/taoyuan-impact)
- **交通 / Transport** (5): [taiwan-bike-info](https://github.com/thorughbred78ai-svg/taiwan-bike-info) · [taiwan-bus-info](https://github.com/thorughbred78ai-svg/taiwan-bus-info) · [taiwan-parking-ev](https://github.com/thorughbred78ai-svg/taiwan-parking-ev) · [taiwan-road-safety](https://github.com/thorughbred78ai-svg/taiwan-road-safety) · [taiwan-tdx-status](https://github.com/thorughbred78ai-svg/taiwan-tdx-status)
- **民生 / Livelihood** (8): [taiwan-air-quality](https://github.com/thorughbred78ai-svg/taiwan-air-quality) · [taiwan-childcare](https://github.com/thorughbred78ai-svg/taiwan-childcare) · [taiwan-dengue-heat](https://github.com/thorughbred78ai-svg/taiwan-dengue-heat) · [taiwan-living-prices](https://github.com/thorughbred78ai-svg/taiwan-living-prices) · [taiwan-longterm-care](https://github.com/thorughbred78ai-svg/taiwan-longterm-care) · [taiwan-rent-burden](https://github.com/thorughbred78ai-svg/taiwan-rent-burden) · [taiwan-utility-outage](https://github.com/thorughbred78ai-svg/taiwan-utility-outage) · [TWSE-OpenAPI](https://github.com/thorughbred78ai-svg/TWSE-OpenAPI)
- **公共工程 / Public Works** (11): [construction-log](https://github.com/thorughbred78ai-svg/construction-log) · [Sewage-Channel-Blockage-Prediction-Platform](https://github.com/thorughbred78ai-svg/Sewage-Channel-Blockage-Prediction-Platform) · [storm-sewer-analyzer](https://github.com/thorughbred78ai-svg/storm-sewer-analyzer) · [taiwan-construction-network](https://github.com/thorughbred78ai-svg/taiwan-construction-network) · [taiwan-procurement-radar](https://github.com/thorughbred78ai-svg/taiwan-procurement-radar) · [taiwan-public-works-doc-check](https://github.com/thorughbred78ai-svg/taiwan-public-works-doc-check) · [taiwan-public-works-map](https://github.com/thorughbred78ai-svg/taiwan-public-works-map) · [taiwan-qc-platform](https://github.com/thorughbred78ai-svg/taiwan-qc-platform) · [taiwan-sewer-connection](https://github.com/thorughbred78ai-svg/taiwan-sewer-connection) · [taiwan-valuation-payment](https://github.com/thorughbred78ai-svg/taiwan-valuation-payment) · [taoyuan-inspection-termux](https://github.com/thorughbred78ai-svg/taoyuan-inspection-termux)

詳見 [docs/MODULES.md](docs/MODULES.md) 與 GeoCatalog `GET /api/catalog/datasets?q=<模組id>`。
<!-- MODULES:END -->

---

## Offline behaviour / 離線行為

- 繁體中文：本機登錄、UI 與本機 API 可離線使用；外部聯邦/上游查詢與選用的雲端 AI（需金鑰）需連網，斷網時該等結果應視為無法判讀（cannot_judge），不得以本機登錄資料替代即時外部狀態。
- English: The local registry, UI and local APIs work offline; external federation/upstream queries and the optional cloud AI (key required) need connectivity, and offline those results are cannot_judge — local registry data must not stand in for live external state.

## PMTiles + six-language UI (batch1, 2026-12-31)

- `GET /pmtiles/{collection}.pmtiles?max_zoom=10` — single-file PMTiles v3
  archive (MVT, uncompressed, generated on demand, deduplicated contents).
  Example: `curl -o out.pmtiles http://127.0.0.1:8937/pmtiles/demo-stations.pmtiles`
- `GET /api/pmtiles` — endpoint documentation and collection list (JSON).
- Single-range requests are supported (206), so pmtiles.js / MapLibre GL
  protocol handlers can stream the archive.
- Limitations (cannot_judge): features without geometry are excluded and
  never guessed; a collection with no geometry, `max_zoom` outside 0–14, or
  a tile count over the 8192 cap returns `cannot_judge` JSON — never an
  empty archive, and never "safe". Geometry is not clipped/simplified
  beyond the existing MVT encoder. Self-tested locally only, not certified.
- Homepage language switcher: 繁體中文 / English / 日本語 / 한국어 /
  Français / Deutsch (`?lang=ja|ko|fr|de`, persisted in localStorage).
  Partial translation: homepage main copy only; untranslated content stays
  in Traditional Chinese / English and is labelled as such in the UI.

## Local AI features / 本機 AI 功能

摘要/分類/問答/異常偵測/報告草稿，本機 Ollama qwen 優先、信心<0.80或複雜才升級雲端（機密永不升級、無雲端金鑰 cannot_judge、高風險人工確認、負載自動調整、啟停閘門）。詳見 [docs/AI.md](docs/AI.md)。Local-first AI tasks via ai-router/ai-guardrails; see docs/AI.md.

## Demo / 示範

- [Demo guide / 示範文件](docs/DEMO.md) — local trial, screenshot, honest hosted-demo status. 本機試用、截圖與託管 demo 誠實狀態。
