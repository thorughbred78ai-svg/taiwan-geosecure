# Taiwan GeoSecure

**English first screen:** Taiwan GeoSecure is a lightweight Rust geospatial
data infrastructure: **GeoTrust** (SHA-256 dataset manifests, verification,
provenance hash chains), **GeoCatalog** (dataset metadata registry: source
registration, license/attribution, spatial/temporal metadata, version
tracking bound to GeoTrust manifests), **GeoProcess** (intersection,
buffer, spatial filtering, point-in-polygon, reproducible process
records + history), **GeoCRS** (CRS identification, EPSG metadata and
axis-order validation, TWD97 EPSG:3826 <-> WGS 84 EPSG:4326/CRS84
transformation), **OGC API Features** (landing page,
conformance, collections, items with bbox + pagination, CRS84 lon/lat), and
**Security Gateway** (hashed API keys, token-bucket rate limiting, audit log).
v0.4.0 compiles, tests, verifies data integrity, serves a basic OGC API, a
dataset catalog, and spatial processing, and passes basic security checks (cargo audit, secret
scan, cosign-signed release). Creator: HHHuang. License: MIT.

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
not an OGC API Processes implementation and claims no conformance.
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
as `cannot_judge`, never guessed. The catalog and processing history are in-memory in v0.4.0:
restarting resets it to the seeded demo catalog (persistence is a later
stage). GeoCatalog is not an OGC API Records implementation and claims no
OGC conformance beyond the Features endpoints already served.

## Architecture

| Crate | Role |
|---|---|
| `crates/geotrust` | Manifest create/verify, provenance chain |
| `crates/geocatalog` | Dataset/source/license/spatial/temporal metadata, version tracking, GeoTrust manifest binding + chain verification |
| `crates/geoprocess` | Intersection, buffer, spatial filtering, point-in-polygon, reproducible records + history |
| `crates/geocrs` | CRS identification, EPSG metadata/axis-order validation, TWD97<->WGS 84 transform |
| `crates/ogc-features` | OGC collections/features/bbox/pagination types |
| `crates/security-gateway` | Hashed keys, rate limiter, audit ring |
| root binary | axum server, mimalloc, systemd socket activation, idle exit |

Next modules (one at a time): OGC API expansion,
GeoStream, GeoRisk Evidence, Federation. See `AGENTS.md`.

---

## 繁體中文

Taiwan GeoSecure 是輕量 Rust 地理空間資料基礎設施：**GeoTrust**（SHA-256
資料 manifest、驗證、來源追溯 hash chain）、**GeoCatalog**（資料集
metadata 目錄：來源註冊、授權／署名、空間／時間 metadata、版本追蹤並
綁定 GeoTrust manifest）、**GeoProcess**（交集、緩衝區、空間篩選、
點在多邊形內、可重現處理紀錄與歷史）、**GeoCRS**（CRS 識別、EPSG
metadata／軸序驗證、TWD97 EPSG:3826 ↔ WGS 84 EPSG:4326/CRS84 轉換）、
**OGC API Features**（landing/conformance/
collections/items，bbox＋分頁，CRS84 lon,lat）、**安全閘道**（金鑰雜湊
儲存、token bucket 限流、稽核紀錄）。v0.4.0 可編譯、可測試、可驗證資料
完整性、提供基本 OGC API、資料目錄與空間分析、通過基本資安檢查（cargo audit、
secret scan、cosign 簽章 Release）。創作者 HHHuang，MIT。

未設定金鑰時 catalog 寫入／verify／audit 回 `503 cannot_judge`，絕不假裝
通過；示範資料非官方資料，座標未知保持 `geometry: null`，未知授權／
空間／時間 metadata 標示 `cannot_judge` 絕不臆測。GeoProcess 的
`POST /api/process/*` 需 `x-api-key`，CRS 必須明示（CRS84/EPSG:4326，
輸入 lon,lat），交集／多邊形緩衝僅支援無洞凸多邊形（否則
`cannot_judge`），距離／面積為本地等距圓柱近似，每次運算附可重現
紀錄並存入有界記憶體歷史；非 OGC API Processes，不宣稱符合性。
GeoCRS 的 `POST /api/crs/identify|validate|transform` 需 `x-api-key`，
僅支援 EPSG:3826（TWD97 二度分帶 zone 121，easting/northing 公尺）、
EPSG:4326（軸序 lat,lon）、CRS84（lon,lat）；未明示、歧義（僅寫
TWD97/WGS84）或未知 CRS 回 `400 cannot_judge` 絕不臆測，EPSG:3825
（zone 119）不以 zone 121 代替。轉換精度約 1 m 等級（EPSG:3830
零位移基準轉換；投影級數於適用範圍內 <1 mm），不適用地籍／公分級
測量，詳見 `docs/CRS.md`。
v0.4.0 目錄與處理歷史為記憶體內儲存，重啟後回復示範目錄並清空歷史
（持久化為後續階段）。GeoCatalog 不是 OGC
API Records 實作，不宣稱未通過測試的 OGC 符合性。無法判讀不代表安全。

## 資安與信任

SECURITY.md、docs/BUILD.md、docs/PRIVACY.md、docs/SBOM.md、docs/AUDIT.md、
docs/CRS.md；Release 附 SHA256SUMS 與 cosign bundle（以 repo 內
cosign.pub 驗證）。Renovate 停用、Dependabot 啟用。
