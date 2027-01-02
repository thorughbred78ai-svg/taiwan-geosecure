# Benchmark / 效能實測

Measured 2026-12-31 (Asia/Taipei) on the maintainer's Omarchy desktop
(Lenovo T14s, i7-10810U, 31 GB RAM), sequential low-parallel runs,
CPU package temperature 82°C at start (other load) falling to 62°C,
below the 90°C limit. Warm service only; cold-start/socket-activation
latency was not measured and is cannot_judge. Localhost numbers do
not represent network, upstream-API, or AI-inference latency.

| Metric | Result |
|---|---|
| Binary size | 3.75 MB |
| Homepage (warm, localhost, 7 sequential curl) median / min / max | 0.4 / 0.3 / 0.8 ms, HTTP 200 x7 |
| Homepage size | 165793 bytes |
| Resident memory (VmRSS of listening process) | 7.1 MB |

Method: `curl` timing of `GET /` x7 sequentially (median reported),
release binary file size, `/proc/<pid>/status` VmRSS. Re-run locally
before citing; numbers vary by machine and load. 實測日期與方法如上，
本機暖機數字不代表網路或上游 API 延遲，未測項目標 cannot_judge。


## hh-benchmark-v1 record

Benchmark evidence above; real-world accuracy cannot_judge unless stated otherwise. Rerun on model changes.

## Edge vision benchmark (2027-01-03, T14s i7-10810U, Omarchy)

Frigate-compatible bridge: synthetic injection of 1,000 Frigate-format
events (with face-name/plate PII fields) normalized 1000/1000 with PII
dropped and hash-chain linkage asserted (`cargo test vision::`, 0.02 s
for the vision test group). Real Frigate/camera deployment not tested:
cannot_judge.

ONNX snapshot detection (`--features vision-onnx`, ort 2.0.0-rc.15
load-dynamic, ONNX Runtime 1.32.0 CPU EP, 4 intra threads, 640x640):
5 sequential runs on the repo screenshot via `POST /api/edge/vision/detect`.

| Model | Median latency | Min–max | Weights |
|---|---|---|---|
| D-FINE-Nano COCO | 250.3 ms | 244.2–266.9 ms | 15 MB |
| RT-DETRv2-R18vd COCO | 465.5 ms | 433.0–479.7 ms | 78 MB |

Process VmRSS after both models loaded: ~189–224 MB (vs ~7 MB without
vision). CPU package 48–63°C during runs; one inference was refused by
the 85°C temperature guard when the sensor read 86°C (guard verified
working; cause of the transient spike not isolated).

Taiwan public live-image cases (WRA disaster images, data.gov.tw
dataset 36687, single snapshot per station, image not stored):
D-FINE 羅莫溪匯流口 266 ms (top person 0.47 at min_score 0.3 — low
confidence, scene mismatch expected), 大鵬橫移門 240 ms (stop sign
0.56); RT-DETRv2 民雄牛稠溪橋 469 ms (frisbee 0.51, car 0.31),
成功大橋 439 ms (stop sign 0.64). These are metadata-only smoke
cases, not accuracy evidence: scene accuracy cannot_judge until a
labelled case set exists. Vision is not a flood/disaster verdict.

## Edge vision low-cost optimization benchmark (2027-01-03, T14s)

ROI crop + multi-frame voting + threshold calibration (v0.12.0).
Method: WRA disaster images (data.gov.tw 36687), 5 stations, 3 snapshots
per station 61s apart, RT-DETRv2-R18vd 640x640, same frames for
before/after; transient temp files deleted, images not stored.
Before = full frame, 1 frame. After = preset ROI + 3-frame voting
(vote_threshold 0.5). No labelled ground truth: counts/confidence/
consistency only, accuracy cannot_judge, no accuracy-improvement claim.
Scene-mismatch labels (clock/tv/frisbee/sheep/cow) persist after ROI:
COCO has no river/gate classes.

| Station | Full >=0.10 n | Full >=0.30 n (top) | ROI 1-frame n (top) | ROI+3-frame voted n (top event conf, per-frame n) |
|---|---|---|---|---|
| 羅莫溪匯流口 | 67 | 10 (traffic light 0.53) | 4 (clock 0.52, person 0.34) | 4 (clock 0.52; 4/4/4) |
| 大鵬橫移門(固定) | 84 | 15 (truck 0.82) | 14 (bus 0.89) | 13 (bus 0.88; 12/14/12) |
| 民雄牛稠溪橋(固定鏡頭) | 14 | 1 (frisbee 0.48) | 3 (sheep 0.64, frisbee 0.53) | 2 (frisbee 0.60; 3/1/2) |
| 成功大橋 | 10 | 1 (stop sign 0.43) | 3 (cow 0.44) | 7 (bird 0.47; 7/7/7, public-URL frames=3 defaults run) |
| 後庄分洪排水站(固定鏡頭) | 24 | 4 (potted plant 0.48) | 4 (person 0.57) | 5 (person 0.54; 4/4/5) |

Calibration: at min_score 0.10 the noise tail is large (10-84 detections);
plausible scene scores cluster 0.30-0.50, so the old 0.50 default kept
almost nothing outside 大鵬橫移門. Public snapshots now default to
RT-DETRv2 + min_score 0.30, with voting removing one-off noise
(e.g. 民雄 3/1/2 per-frame -> 2 voted events). 羅莫溪匯流口 returned
byte-identical frames (same SHA-256) across 61s intervals, so its voting
consistency is not meaningful until the source image updates.

Latency: single frame 501-568 ms; 3-frame total 1360-1611 ms.
input_size 960 (羅莫溪 ROI): RT-DETRv2 809 ms with 0 detections >=0.30,
D-FINE-Nano 418 ms (tv 0.35) vs 640 ROI top clock 0.52 — 960 was not
better on this scene and stays opt-in, 640 remains default.
Temperature guard refused several burst inferences at 85-96C sensor
readings during the benchmark; retries after cool-down succeeded
(guard verified again). Repeated inference heats the package: keep
snapshot cadence low.
