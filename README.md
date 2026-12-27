# Taiwan GeoSecure

**English first screen:** Taiwan GeoSecure is a lightweight Rust geospatial
data infrastructure foundation: **GeoTrust** (SHA-256 dataset manifests,
verification, provenance hash chains), **OGC API Features** (landing page,
conformance, collections, items with bbox + pagination, CRS84 lon/lat), and
**Security Gateway** (hashed API keys, token-bucket rate limiting, audit log).
v0.1.0 compiles, tests, verifies data integrity, serves a basic OGC API, and
passes basic security checks (cargo audit, secret scan, cosign-signed
release). Creator: HHHuang. License: MIT.

## Quick start

```sh
cargo test --workspace
cargo run --release            # http://127.0.0.1:8937
curl localhost:8937/healthz
curl localhost:8937/ogc/collections
curl 'localhost:8937/ogc/collections/demo-stations/items?bbox=121,24.5,122,25.5'
```

API keys (never commit): copy `.env.example` to a mode-600 env file and set
`GEOSEcure_API_KEYS=id:key,...`. Without keys, verify/audit endpoints return
`503 cannot_judge` — never silently allowed. Demo collection data is sample
data, not official agency data; unknown positions stay `geometry: null`.

## Architecture

| Crate | Role |
|---|---|
| `crates/geotrust` | Manifest create/verify, provenance chain |
| `crates/ogc-features` | OGC collections/features/bbox/pagination types |
| `crates/security-gateway` | Hashed keys, rate limiter, audit ring |
| root binary | axum server, mimalloc, systemd socket activation, idle exit |

Next modules (one at a time): GeoCatalog, GeoProcess, GeoCRS, OGC API
expansion, GeoStream, GeoRisk Evidence, Federation. See `AGENTS.md`.

---

## 繁體中文

Taiwan GeoSecure 是輕量 Rust 地理空間資料基礎設施：**GeoTrust**（SHA-256
資料 manifest、驗證、來源追溯 hash chain）、**OGC API Features**
（landing/conformance/collections/items，bbox＋分頁，CRS84 lon,lat）、
**安全閘道**（金鑰雜湊儲存、token bucket 限流、稽核紀錄）。v0.1.0
可編譯、可測試、可驗證資料完整性、提供基本 OGC API、通過基本資安檢查
（cargo audit、secret scan、cosign 簽章 Release）。創作者 HHHuang，MIT。

未設定金鑰時 verify/audit 回 `503 cannot_judge`，絕不假裝通過；示範
collection 為範例資料非官方資料，座標未知保持 `geometry: null`。
無法判讀不代表安全。

## 資安與信任

SECURITY.md、docs/BUILD.md、docs/PRIVACY.md、docs/SBOM.md、docs/AUDIT.md；
Release 附 SHA256SUMS 與 cosign bundle。Renovate 停用、Dependabot 啟用。
