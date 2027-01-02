# Edge Vision Bridge（Frigate 相容事件）/ Frigate-compatible Event Bridge

外部引擎引用模式：本模組不自建 NVR、不複製 Frigate 程式，只消費其
MQTT 事件 metadata。Compatible with Frigate NVR (trademark of Frigate,
Inc.); this module is not affiliated with or endorsed by Frigate, Inc.,
and does not use its name/logo as branding. Frigate code is MIT; the
name/logo are trademarks outside that license.

## 部署 / Deployment

- Frigate 部署版本須 **≥ v0.18.4**（安全修復 GHSA-mfpr-ww27-42p4）並
  pin tag，勿用 `stable` 浮動標籤。Deploy Frigate ≥ v0.18.4, pinned.
- UI/API 只綁 loopback 或 Tailscale；MQTT broker 本機＋帳密。
- 橋接**預設關閉**。啟用需本機 env 檔（mode 600，不進 repo）設定：
  `EDGE_VISION_FRIGATE_ENABLED=1`、`EDGE_VISION_MQTT_HOST/PORT/USER/PASSWORD`、
  選配 `EDGE_VISION_MIN_SCORE`、`EDGE_VISION_LABEL_ALLOWLIST`、
  `EDGE_VISION_ZONE_ALLOWLIST`、`EDGE_VISION_MQTT_PREFIX`（預設 `frigate`）。
- 注意：服務為 socket activation＋閒置退出；MQTT 常駐訂閱只在程序
  存活期間運作。需要持續訂閱時請調整 idle 設定並評估溫度負載
  （常駐影像偵測撞 90°C 是主風險，子串流低解析度＋motion gating）。

## 事件流 / Event flow

只訂閱 `<prefix>/events` 與 `<prefix>/available`；**不訂閱**
snapshot（影像）與 tracked_object_update（人臉/車牌）。過濾：
`false_positive`、top_score 門檻、label/zone 白名單；`after.id` 去重。
正規化丟棄 `sub_label`、`recognized_license_plate`、`attributes.face`
等個資欄位，輸出 CAP 對齊事件（對齊 taiwan-disaster-dispatch
EVENT-FORMAT）＋GeoTrust hash-chain 稽核紀錄，可用
`POST /api/edge/integrity/verify` 驗證；事件計數可送
`POST /api/edge/anomaly`。**通報永遠人工核准，不自動外送。**
影像偵測不等淹水/安全判定；攝影機座標未本機設定時 cannot_judge。

## 端點 / Endpoints

- `GET /api/edge/vision` — 模組狀態（雙語）
- `POST /api/edge/vision/frigate-event` — 合成/注入事件正規化（無攝影機可驗）
  body: `{"payload": {frigate event}, "config": {"min_score":0.5,
  "label_allowlist":[],"zone_allowlist":[]}}`

## 法規 / Privacy

影像含人臉/車牌屬個資（hh-pii-v1）：原始影像只留 Frigate 本機、
保留期短、永不進公開 repo/雲端。公共場域/工作場所攝影需合法依據
與告示，部署者自行確認；本模組為決策支援工具，不提供合法性背書。
不做人臉/車牌辨識。cannot_judge 不代表安全。

MQTT client built without TLS (rumqttc default-features=false; rustls
advisories avoided): broker must be local/loopback or Tailscale-only.
MQTT 用戶端未編入 TLS，broker 限本機/loopback/Tailscale。
