# GeoFederation / 聯邦同儕登錄

Declared-peer registry for federating GeoSecure instances and local
MIT services. **Declared only**: this service performs no live probe
of a peer (SSRF avoidance), so peer availability, identity, and OGC
conformance are always `trust_status: "cannot_judge"`,
`verified: false`, `conformance_claimed: false` until the operator
independently verifies them. A registered peer is never presented as
trusted or certified.

宣告式同儕登錄，用於串聯 GeoSecure 實例與本機 MIT 服務。**僅宣告**：
本服務不對同儕做即時探測（避免 SSRF），同儕可用性、身分與 OGC
符合性在操作者獨立驗證前恆為 `trust_status: "cannot_judge"`、
`verified: false`、`conformance_claimed: false`。已登錄同儕絕不
呈現為已信任或已認證。

## Endpoints / 端點

| Method | Path | Auth | Notes |
|---|---|---|---|
| GET | `/api/federation` | public | Peer list (declared only), capability vocabulary, persistence mode |
| POST | `/api/federation/peers` | `x-api-key` | Register `{id, name_zh, name_en, base_url, capabilities[]}`; 201, duplicate 409 |
| DELETE | `/api/federation/peers/{id}` | `x-api-key` | Remove a declared peer; unknown 404 |
| GET | `/api/federation/snapshot` | `x-api-key` | Checksummed snapshot export (`geofederation-snapshot/1.0`) |
| POST | `/api/federation/snapshot/import` | `x-api-key` | `{snapshot, replace}`; atomic, checksum verified |

Writes return `503 cannot_judge` when `GEOSEcure_API_KEYS` is
unconfigured and `401` for a wrong key — never silently allowed.
未設 `GEOSEcure_API_KEYS` 時寫入回 `503 cannot_judge`，錯鑰回
`401`，絕不默默放行。

## Validation / 驗證

- `id`: lowercase alphanumerics and hyphens, max 64 chars.
- `base_url`: `https://` only, except `http://` on loopback
  (`127.0.0.1` / `localhost` / `[::1]`) for local services. Userinfo,
  query, and fragment are rejected so credentials cannot be smuggled
  into a stored peer.
- `capabilities`: non-empty subset of `ogc-features`, `ogc-records`,
  `ogc-processes`, `ogc-tiles`, `ogc-connected-systems`, `ogc-edr`,
  `geocatalog`, `geostream`, `georisk-evidence`. Declaration only;
  listing a capability does not verify the peer implements it.

## Persistence / 持久化

- Default: in-memory; restart resets to an empty registry, reported
  as `persistence: "in_memory"` in `GET /api/federation`.
- Set `GEOSEcure_FEDERATION_SNAPSHOT=/path/peers.json` (mode-600 env
  file) to enable snapshot persistence: the file is loaded at
  startup (missing/invalid file logs `cannot_judge` and starts
  empty — peers are never fabricated) and rewritten atomically
  (tmp + rename, mode 600) after every register/remove/import.
  Responses report `persistence_status` (`snapshot_written` /
  `in_memory_only` / `cannot_judge`).
- Snapshot import is atomic: format, SHA-256 checksum, and every
  peer are validated before any state changes; a tampered snapshot
  is rejected whole. Merge mode (`replace: false`) never overwrites
  an existing peer id.

預設記憶體內，重啟回復空登錄並於 `GET /api/federation` 明示
`persistence: "in_memory"`。設定
`GEOSEcure_FEDERATION_SNAPSHOT=/path/peers.json` 後啟用快照持久化：
啟動載入（檔案缺失/損壞記錄 `cannot_judge` 並以空登錄啟動，絕不
捏造同儕），每次登錄/移除/匯入後以 tmp+rename 原子寫回（mode
600）。匯入為原子操作：格式、SHA-256 checksum 與每個同儕先全數
驗證才變更狀態，遭竄改快照整批拒絕；merge 模式不覆寫既有 id。

## Key rotation & audit chain / 金鑰輪替與稽核鏈

`GEOSEcure_API_KEYS` (mode-600 env file) accepts, comma-separated:

- `id:key` — current key
- `id~next:key` — staged next key, accepted immediately so clients
  can roll over before the current key is retired
- `id~prev:key@<epoch>` — previous key, accepted only until that
  Unix epoch (overlap window); a previous key without an expiry is
  refused

`GET /api/gateway/audit` (key required) returns hash-chained audit
entries (`seq`, `prev_hash`, `entry_hash`), `chain_verified`,
`dropped_entries` + `anchor_hash` (ring truncation is reported;
history before the anchor is `cannot_judge`), and `key_status`
(id/role/expiry only — key material and hashes are never returned).

`GEOSEcure_API_KEYS`（mode-600 env 檔）逗號分隔：`id:key` 現行、
`id~next:key` 預佈下一把（立即接受，客戶端可先切換）、
`id~prev:key@<epoch>` 前鑰僅接受至該 epoch（重疊期），無到期
epoch 的前鑰直接拒絕。`GET /api/gateway/audit`（需金鑰）回傳
hash chain 稽核紀錄、`chain_verified`、截斷資訊
（`dropped_entries`＋`anchor_hash`，anchor 之前為
`cannot_judge`）與 `key_status`（僅 id/role/到期，永不回傳金鑰
或其 hash）。

## Limits / 限制

- No live probing, health checking, data harvesting, or query
  federation yet; this batch is the registry + persistence +
  honesty foundation. Future probing must be operator-initiated,
  allowlist-bound, and SSRF-hardened before any trust upgrade.
- Other stores (GeoCatalog, GeoStream, GeoRisk Evidence, process
  history) remain in-memory; only the federation registry has
  snapshot persistence in this batch.
- 尚無即時探測、健康檢查、資料收割或查詢聯邦；本批為登錄＋
  持久化＋誠實標示基礎。未來探測須由操作者啟動、綁定白名單並
  強化 SSRF 防護，才可升級信任。其他儲存（GeoCatalog、GeoStream、
  GeoRisk Evidence、處理歷程）仍為記憶體內。
