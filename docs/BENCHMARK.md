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
