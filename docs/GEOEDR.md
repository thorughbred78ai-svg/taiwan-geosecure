# GeoEDR (v0.9.0) / 環境資料查詢

GeoEDR is the environmental data retrieval layer of Taiwan
GeoSecure: `position` / `area` / `radius` / `cube` / `trajectory`
queries following the concepts of **OGC API - Environmental Data
Retrieval (EDR)**, served over the GeoStream
Thing/Datastream/Observation store (including series normalized
from local MIT APIs) plus the labelled demo-station collection.

GeoEDR 是 Taiwan GeoSecure 的環境資料查詢層：依 **OGC API -
Environmental Data Retrieval (EDR)** 概念提供 `position` / `area` /
`radius` / `cube` / `trajectory` 五種查詢，資料來自 GeoStream
Thing/Datastream/Observation 儲存（含由本機 MIT API 正規化的歷線）
與標示示範站點 collection。

**Not certified / 未認證**: incremental implementation, self-tested
locally only; no official OGC conformance test suite has been run,
so every response carries `conformance_claimed: false` and
`certification: "not_certified"`, and `GET /ogc/conformance` still
lists only the OGC API Features classes in `conformsTo`.

增量實作，僅經本機自測；未執行官方 OGC 符合性測試套件，每個回應皆
含 `conformance_claimed: false` 與 `certification: "not_certified"`，
`GET /ogc/conformance` 的 `conformsTo` 仍僅列 OGC API Features 類別。

## Collections

| Collection | Stations | Parameters | Notes |
|---|---|---|---|
| `geostream-observations` | GeoStream Things (demo seed + registered) | Datastream `observed_property` values (e.g. `rainfall`, `river_level`, `aqi`, `storage_pct`, `availability_pct`) | Real observations enter via GeoStream writes/normalize (x-api-key); demo datastreams have zero observations |
| `demo-stations` | 4 labelled demo stations (1 unknown position) | `demo_station` | Sample data only, no observations; every query result is `cannot_judge` |

`GET /ogc/edr` (landing + collections), `GET /ogc/edr/collections`,
`GET /ogc/edr/collections/{id}` (extent, `parameter_names`,
`data_queries` links for the five query types), `GET /api/edr`
(module info, counts, parameter rules, bilingual honesty notes).

## Queries

| Type | Endpoint | Geometry parameters |
|---|---|---|
| position | `GET /ogc/edr/collections/{id}/position` | `coords=POINT(lon lat)` → nearest station serving the requested parameter(s), with `distance_m_approx` |
| area | `GET .../area` | `coords=POLYGON((lon lat, ...))` → stations inside (boundary counts) |
| radius | `GET .../radius` | `coords=POINT(lon lat)&within=<n>&within-units=m\|km` (default `m`) → stations within radius, nearest first |
| cube | `GET .../cube` | `bbox=minLon,minLat,maxLon,maxLat` → stations in the box; a 6-value bbox with z is `400 vertical_cannot_judge` (no vertical data served, never silently ignored) |
| trajectory | `GET .../trajectory` | `coords=LINESTRING(lon lat, ...)&within=<corridor half-width m>` (default 0 = on the line only; `within-units` as radius) → stations within corridor, nearest first |

Common parameters (all five types):

- `parameter-name=a,b` — comma list; unknown names are rejected
  `400 unknown_parameter_name` (served names listed), never
  silently ignored. With `parameter-name` set, only stations
  serving a requested parameter are candidates.
- `datetime=<instant>` or `datetime=<start>/<end>` with `..` open
  ends — epoch seconds or RFC 3339; naive datetimes are
  Asia/Taipei (+08:00), the documented GeoStream assumption.
  Instant = exact epoch match only; gaps are never interpolated
  and no nearest-time substitution is made.
- `crs` — only `CRS84` (lon,lat) is accepted; any other value
  (including `EPSG:4326` lat,lon) is `400 unsupported_crs`.
  Axis order is never guessed.
- `f` — only `geojson` / `application/geo+json`; CoverageJSON and
  NetCDF are `400 unsupported_format` in this stage.

Response: GeoJSON `FeatureCollection`; each feature is a station
Point with `properties.parameters[]` (`parameter`, `unit`,
`datastream_id`, `source`, `demo`, `observation_count`,
`with_value`, `status`, `observations[{datetime, epoch, value,
status}]`). Top level carries `numberMatched`, `status`,
`observation_count`, `observations_with_value`,
`excluded_unknown_position`, `conformance_claimed: false`,
`certification: "not_certified"`.

## Honesty rules / 誠實規則

- Empty results (no station matched, or matched stations have no
  observations in range) and null observation values are
  `status: "cannot_judge"` — never zero, never interpolated,
  never safe/good. 無法判讀不代表安全。
- Unknown-position stations are excluded from geometry matching
  and counted in `excluded_unknown_position`; their positions are
  never fabricated.
- Distances are haversine (position/radius) or local
  equirectangular point-to-segment approximations (trajectory),
  always labelled `distance_m_approx`.
- Demo data stays labelled `demo: true`; the demo collection has
  no observations and always answers `cannot_judge`.
- Queries are public reads on loopback. Observations enter only
  through GeoStream writes (`POST /api/stream/*`, including
  `/api/stream/normalize`) behind the Security Gateway
  `x-api-key`: unconfigured keys return `503 cannot_judge`, a
  wrong key returns `401`. GeoEDR itself fetches nothing upstream
  (no SSRF surface); the caller fetches an MIT API and normalizes
  it, exactly as in GeoStream (docs/GEOSTREAM.md).
- The store is in-memory: restart resets to the demo seed (zero
  observations), so EDR answers `cannot_judge` until series are
  re-registered/re-normalized.

查詢為 loopback 公開讀取；觀測僅經 GeoStream 寫入
（`POST /api/stream/*`，含 `/api/stream/normalize`）並受 Security
Gateway `x-api-key` 保護：未設金鑰回 `503 cannot_judge`，錯鑰回
401。GeoEDR 本身不抓取上游（無 SSRF 面）；由呼叫端抓取 MIT API 後
正規化，與 GeoStream 相同模式。儲存為記憶體內：重啟回復示範種子
（零觀測），重新註冊/正規化前 EDR 回 `cannot_judge`。

## MIT API verification / MIT API 驗證 (2026-12-27, Omarchy loopback)

Re-runnable: `examples/verify_geoedr.py` (fetches each live MIT
series, registers a Thing/Datastream, ingests via
`POST /api/stream/normalize` with a local test key, then runs all
five EDR query types plus error cases against GeoSecure on an
empty test port). This is a structural integration check against
local services, not an official OGC conformance test.

| Source | Series ingested | EDR result |
|---|---|---|
| taiwan-water-hub 8936 | Shihmen Reservoir `res-10201` storage_pct (coords 121.24586,24.81161 from OGC reservoir items), 23 hourly points, all valued, mean 99.73% | position/radius 30 km/cube with `parameter-name=storage_pct`: matched 1 station, 23 observations, status ok |
| taiwan-water-level-alert 8917 | Station `3764200RV20002` river_level (121.81896,24.67304), 15 snapshot points, all valued, mean 0.109 m | area with `parameter-name=river_level`: matched 1, 15 observations, status ok; trajectory Shihmen→Yilan corridor 5 km: matched both stations, 38 observations, status ok |
| taiwan-air-quality 8928 | national_avg_aqi, 0 points, `cannot_judge` (no MOENV key) | position `parameter-name=national_avg_aqi`: matched 0, status cannot_judge, excluded_unknown_position 1 (aggregate, no fabricated point) |
| taiwan-tdx-status 8927 | availability_pct, 5 points, all valued, mean 62.5% | cube `parameter-name=availability_pct`: matched 0, status cannot_judge, excluded_unknown_position 1 (aggregate series has no station location; values remain queryable via GeoStream, not placed on a map) |

Error cases verified in the same run: unknown collection 404;
unknown parameter-name / radius missing within / cube vertical
bbox / unsupported crs / bad coords / bad datetime all 400 with
`status: cannot_judge`; GeoStream write with wrong key 401;
write with no keys configured 503 cannot_judge; demo-stations
position nearest demo-taipei with status cannot_judge.
`verify_geoedr: all checks ok`.

## Limits / 限制

- No CoverageJSON/NetCDF/GRIB output, no `locations`/`instances`
  query types, no vertical (z) dimension, no interpolation or
  gridding: station-point data only, as registered.
- No upstream fetching, caching, or persistence in this stage;
  one module at a time (Federation is next on the roadmap).
- Conformance will only be claimed after official OGC tests.
