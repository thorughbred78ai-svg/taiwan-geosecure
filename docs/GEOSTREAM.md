# GeoStream (v0.6.0) / 時間序列與感測整合

GeoStream is the modular time-series / sensor integration layer of
Taiwan GeoSecure: a Thing / Datastream / Observation model with
time-range queries, statistics, CSV export, and normalizers for the
time-series shapes already served by local MIT projects, so rainfall,
river level, traffic, and environmental sensing can be integrated
without inventing a proprietary interface.

GeoStream 是 Taiwan GeoSecure 的模組化時間序列／感測整合層：
Thing / Datastream / Observation 模型、時間範圍查詢、統計、CSV
匯出，以及對本機 MIT 專案既有時間序列形狀的正規化器，讓降雨、河川
水位、交通、環境感測能整合而不必發明專有介面。

## Evaluation: SensorThings vs Connected Systems / 評估結論

| Aspect | OGC SensorThings API (STA) | OGC API - Connected Systems |
|---|---|---|
| Model | Thing, Location, Sensor, ObservedProperty, Datastream, Observation, FeatureOfInterest | System, Datastream, Observation (+ deployment/procedure concepts) |
| Query style | OData (`$filter`, `$expand`, `$orderby`, `$top`) | OGC API family REST + GeoJSON, links |
| Streaming | MQTT extension | Not the core focus |
| Fit here | Mature station model, but a full STA server (OData parser, entity linking, MQTT, tasking) is far beyond a lightweight loopback service | Same core vocabulary, consistent with GeoSecure's existing OGC API surface; v0.5.0 already serves demo Connected Systems resources |

Decision: adopt the shared entity vocabulary of both standards
(Thing ≈ STA Thing / Connected Systems System; Datastream and
Observation mean the same in both) behind a small explicit REST API,
plus normalizers that reshape upstream payloads into Observations.
No proprietary interface is invented where a standard concept
exists. **Not certified**: GeoStream is neither a SensorThings nor a
Connected Systems implementation, no official conformance test suite
has been run, and no conformance is claimed. Future stages may add
an STA OData subset or Connected Systems observation resources on
top of this model, one stage at a time.

結論：採用兩標準共通的實體詞彙（Thing ≈ STA Thing / Connected
Systems System；Datastream、Observation 兩者同義），以小型明確
REST API 與上游 payload 正規化器實作；有標準概念處不發明專有介面。
**未認證**：GeoStream 並非 SensorThings 或 Connected Systems
實作，未執行官方符合性測試套件，不宣稱任何符合性。後續階段可在此
模型上逐步加 STA OData 子集或 Connected Systems 觀測資源。

## Model / 模型

- **Thing**: sensing station/system. `id`, `name_zh`, `name_en`,
  optional descriptions, optional `location {lon, lat}` (CRS84;
  unknown stays `null` + `location_status: cannot_judge`),
  free-form `properties`, `demo` flag.
- **Datastream**: one observed property of one Thing over time.
  `id`, `thing_id`, bilingual names, `observed_property`
  (registrant-defined, e.g. `rainfall`, `river_level`, `aqi`,
  `storage_pct`), `unit`, optional sensor names and `source`.
- **Observation**: `epoch` + `phenomenon_time_utc`, `result`
  (finite number or `null`), optional `quality`, `status`
  (`ok` / `cannot_judge`). A null result is an honest cannot_judge
  point: counted in `without_value`, excluded from statistics,
  never treated as zero.

## API

| Method | Path | Auth | Notes |
|---|---|---|---|
| GET | `/api/stream` | – | model, evaluation summary, counts, integration sources |
| GET | `/api/stream/things?q=&limit=&offset=` | – | Thing list |
| POST | `/api/stream/things` | x-api-key | register Thing (409 duplicate) |
| GET | `/api/stream/things/{id}` | – | Thing + datastream ids |
| GET | `/api/stream/datastreams?thing_id=&observed_property=&q=` | – | Datastream list with counts/status |
| POST | `/api/stream/datastreams` | x-api-key | register Datastream (Thing must exist) |
| GET | `/api/stream/datastreams/{id}` | – | Datastream metadata + status |
| GET | `/api/stream/datastreams/{id}/observations?from=&to=&limit=&offset=` | – | time-range query |
| POST | `/api/stream/datastreams/{id}/observations` | x-api-key | single, array, or `{observations:[...]}`; upsert by epoch |
| GET | `/api/stream/datastreams/{id}/stats?from=&to=` | – | count/with/without, min/max/mean, first/last/change/change_pct, trend |
| GET | `/api/stream/datastreams/{id}/observations.csv?from=&to=` | – | CSV export |
| POST | `/api/stream/normalize` | x-api-key | `{source, payload, datastream_id?}` dry-run reshape, or ingest into an existing datastream |

Writes without configured keys return `503 cannot_judge`; a wrong
key returns 401. Time inputs accept epoch seconds or RFC 3339;
naive datetimes (no offset, as served by taiwan-water-hub) are
interpreted as Asia/Taipei (+08:00). Storage resolution is one
second; fractional seconds are truncated. Trend compares the last
vs first valued point (`stable` within max(1e-9, 0.1% of |first|));
fewer than two valued points is `cannot_judge`. Bounds: 1,000
Things, 2,000 Datastreams, 10,000 observations per datastream,
1,000 per batch. The store is in-memory: restart resets to the demo
seed (3 demo Things/Datastreams, zero observations).

寫入未設金鑰回 `503 cannot_judge`，金鑰錯誤回 401。時間輸入接受
epoch 秒或 RFC 3339；無時區時間（如 taiwan-water-hub）以
Asia/Taipei（+08:00）解讀。儲存解析度一秒，小數秒截斷。趨勢比較
最後與第一個有值觀測（變化在 max(1e-9, |first| 的 0.1%) 內為
stable）；有值觀測少於 2 筆標示 cannot_judge。上限：Thing 1,000、
Datastream 2,000、每 Datastream 觀測 10,000、單批 1,000。儲存為
記憶體內：重啟回復示範種子（3 個示範 Thing/Datastream，零觀測）。

## Integration verification / 整合驗證 (2026-12-27, Omarchy loopback)

Live probe of the completed MIT services, then normalization through
`POST /api/stream/normalize` (re-runnable:
`examples/verify_mit_timeseries.py`). This is a structural
integration check against local services, not an official
conformance test.

| Source | Endpoint probed | Live result | Normalized |
|---|---|---|---|
| taiwan-water-hub 8936 (v1.9.0) | `GET /api/timeseries` index: 10 categories (reservoir…groundwater); `?category=reservoir&id=all&metric=storage_pct` | 24 hourly points, unit `%`, naive Taipei times, source stats count 24 / mean 80.275 / trend down | `reservoir/all/storage_pct`, 24 points, all valued, skipped 0, stats reproduced (see verification run below) |
| taiwan-water-level-alert 8917 (v1.2.0) | `GET /api/timeseries` + `?station_id=3764200RV20002`; `GET /api/indicators` | 3 datasets (river ok; urban flood sensors + NCDR cannot_judge), coverage 12 snapshots / 17,871 valid points / 1,494 stations; station series 12 points `value_m`; indicators completeness 86.97% valid, freshness 74.94% within 1h | 12 points, unit `m`, skipped 0 |
| taiwan-air-quality 8928 (v1.2.0) | `GET /api/timeseries`, `?series=national_avg_aqi`, `/api/aqi`, `/api/indicators`, `/api/history` | No MOENV key: 4 series, 0 points, `cannot_judge` (never good/safe), history 0 snapshots | Honest empty `cannot_judge`, 0 points, mean null — correctly not fabricated |
| taiwan-tdx-status 8927 (v1.1.0) | `GET /api/timeseries` (27 series, 40 samples / 5 probe rounds), `/api/timeseries/availability_pct`, `/api/status`, `/api/indicators` | availability series 5 points `{t(epoch), v}` = 62.5% | 5 points, unit `%`, trend `stable`, mean 62.5 |

Exact counts from the verification run are recorded in
CHANGELOG.md (0.6.0). Compatibility: all four shapes
(`points[{t,value}]`, `points[{time,epoch,value_m}]`,
`points[] + cannot_judge`, `points[{t(epoch),v}]`) normalize into
the same Observation model without interpolation; source-declared
cannot_judge stays cannot_judge.

## Limits / 限制

- No OData `$filter/$expand`, no MQTT, no tasking, no
  FeatureOfInterest linking; no SensorThings/Connected Systems
  conformance claimed.
- In-memory only; no persistence, no scheduled upstream polling
  (ingest is explicit via POST/normalize), one-second resolution.
- Demo Things/Datastreams are sample metadata with zero
  observations; empty series are `cannot_judge`, which never means
  safe or good. 無法判讀不代表安全。

## Data-quality report / 資料品質報告

`GET /api/stream/datastreams/{id}/quality?from=&to=&expected_interval_secs=`
reports count, valued/null counts and `null_ratio` (null when the
series is empty — unknown, never zero), sampling interval
min/max/median, and gaps relative to an operator-declared
`expected_interval_secs` (gap = interval > 1.5x expected, with
approximate missing-interval count, capped at 100 gaps). Without a
declared interval, or with fewer than 2 points, `gap_status` is
`cannot_judge`: regularity is never assumed. Gaps and nulls are
reported only — never interpolated, zero-filled, or treated as
safe/good. Not certified; no conformance claimed.

`GET /api/stream/datastreams/{id}/quality` 呈報筆數、有值/null
筆數與 `null_ratio`（空歷線為 null，未知絕不當零）、取樣間隔
min/max/median，以及相對操作者宣告 `expected_interval_secs` 的
缺口（間隔 >1.5 倍預期，上限 100 筆）。未宣告間隔或少於 2 點時
`gap_status` 為 `cannot_judge`，絕不假設規律。缺口與 null 僅
呈報，絕不內插、補零或視為安全/良好。未認證，不宣稱符合性。
