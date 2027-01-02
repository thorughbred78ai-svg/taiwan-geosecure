# 本機影像快照判讀 / Local ONNX Snapshot Detection

ONNX Runtime（MIT）＋ Rust `ort`（MIT OR Apache-2.0，pin
`=2.0.0-rc.15`、`load-dynamic` 執行期載入函式庫）＋ D-FINE-Nano /
RT-DETRv2-R18vd（Apache-2.0，COCO-only checkpoint）。Ultralytics YOLO
為 AGPL-3.0（含權重），不使用；Objects365 預訓練版學術限定，不使用。

## 權重與執行期 / Weights & runtime

權重**不打包進 repo**。`scripts/fetch_vision_models.sh` 下載至
`~/.local/share/geosecure-vision/models/` 並驗 SHA-256（manifest 見
`GET /api/edge/vision/models`），雜湊不符拒絕載入。ONNX Runtime
函式庫以 `ORT_DYLIB_PATH` 指向本機 `libonnxruntime.so`；缺失時端點
回 cannot_judge，不假造。建置需 `--features vision-onnx`。

## 端點 / Endpoint

`POST /api/edge/vision/detect`
body: `{"model":"dfine-nano-coco"|"rtdetrv2-r18vd-coco",
"image_base64":"..."}` 或 allowlist 內的 `image_url`
（`EDGE_VISION_URL_ALLOWLIST` 前綴白名單，防 SSRF；未設定一律拒絕）、
選配 `camera`、`min_score`、`label_allowlist`。

輸出 detections（label/score/box）＋ CAP 對齊事件＋ hash-chain 稽核；
**影像預設不落地**（記憶體判讀）、metadata 最小化、通報人工核准。
溫度 guard：CPU ≥85°C 拒絕推論並明示（retry later），不可讀時不假設涼爽。

## 限制 / Limits

- 快照/低 fps 判讀定位，非即時串流 NVR（常駐串流由 Frigate 橋接承擔）。
- COCO 80 類：person/car 等可偵測；安全帽、漂流物無對應類別，
  cannot_judge，需自訓列後期。**影像≠水深判定**，水深以水利署
  情境/感測為準。
- 不做人臉辨識、不做車牌辨識。場景精度無案例集驗證前 cannot_judge；
  延遲/RSS 實測見 `docs/BENCHMARK.md`。
- 公共場域攝影合法依據由部署者確認（同 FRIGATE-BRIDGE.md）。

## 台灣公開即時影像來源目錄 / Taiwan public live-image sources

實機攝影機部署前，先以台灣公開即時影像快照做判讀實測。逐來源條款
查核（2027-01-03）；條款不明或需申請者只列目錄連結、不抓取。

| 來源 | 條款查核 | 取用方式 |
|---|---|---|
| 經濟部水利署防災影像（data.gov.tw 資料集 36687，163 站/121 攝影機、每分鐘 1 張） | 政府資料開放平臺資料集，說明明示可透過影像處理與辨識技術提供防災現場資訊；依政府資料開放授權條款使用並標示來源 | **可低頻取樣判讀**（單站 ≥60 秒、timeout、影像不落地、只出 metadata、標示來源） |
| 水利署防災資訊網即時影像 fhy.wra.gov.tw/fhyv2/monitor/cctv | 官方公開瀏覽頁，圖片輪播（1 分鐘 1 張）；自動取用條款未明示 | 目錄連結；判讀優先用上列開放資料集 |
| tw.live（民間整合平台，非官方） | FAQ 明示：嵌入/轉載/商業使用須先確認原始來源單位授權，本站不代表擁有授權 | **只列目錄連結，不抓取**；回原始來源取用 |
| 高速公路局 1968 即時影像 | 公開瀏覽；錄影調閱有專門注意事項（隱私、不得營利/公開），自動取用授權未明示 | 目錄連結，不抓取（待 TDX/官方授權確認） |
| 公路局省縣道路即時路況資料庫 | 申請使用要點：須申請授權（個人不開放）、擷取週期不得小於 1 分鐘、加值對外提供須同意並標示來源 | 目錄連結；申請核准後才可介接（TDX 金鑰另計） |

判讀限制：低頻取樣（單站間隔 ≥60 秒，端點強制 rate limit）、
timeout、尊重 rate limit/robots、影像不落地不轉散布、只輸出偵測
metadata（COCO 類別＋信心＋時間＋來源標示）、不做人臉/車牌辨識。
公開影像判讀 ≠ 水深/災情判定，通報人工核准，cannot_judge 明示。

`GET /api/edge/vision/sources` 回傳此目錄（機器可讀）。

## 低成本信心優化 / Low-cost confidence optimization (v0.12.0)

信心低多為場景落差（河川/水門不在 COCO 分布）；以下不訓練模型：

1. **ROI 裁切**：`roi:[x,y,w,h]`（相對 0-1）判讀前裁切放大、座標映射回
   原圖（`box_cxcywh_norm` 為原圖座標、`box_roi_norm` 為裁切座標）。
   優先序：request `roi` > 本機設定檔 `EDGE_VISION_ROI_FILE`（JSON，
   repo 外、範例 `docs/vision-roi.example.json`）> 內建預設範例
   （水利署 5 站水面/橋面區域，**須逐站畫面確認調整**）> 全圖。
2. **多幀一致性**：`frames`（1-5，預設 1；公開 URL 來源幀間等待 ≥60 秒
   尊重單站 rate limit；本機以 `images_base64` 傳多張不同快照，單張不
   複製造假）＋`vote_threshold`（預設 0.5）。同類別 IoU≥0.3 或中心距離
   ≤0.1 聚類，事件信心＝出現比例×平均分數；單幀噪聲被投票淘汰。
   回應含 `frame_detections` 明細與 `voted_detections`。投票量測
   **一致性非準確率**，無標註真值精度 cannot_judge。
3. **門檻校準**：公開影像（`image_url`）預設改 RT-DETRv2-R18 大模型＋
   `min_score` 0.30（實測分布見 BENCHMARK.md）；上傳快照維持
   D-FINE-Nano/0.50。`input_size` 可選 640（預設）/960，延遲實測見
   BENCHMARK.md。

Low single-frame scores mostly reflect scene mismatch. ROI crop (request >
local EDGE_VISION_ROI_FILE > built-in WRA 5-station preset examples, to be
confirmed on screen > full frame), multi-frame voting (frames 1-5,
>=60s apart for public URLs, event confidence = support ratio x mean
score; consistency, not accuracy), and calibrated defaults (public
snapshots: RT-DETRv2 + min_score 0.30; uploads: D-FINE + 0.50;
input_size 640/960).
