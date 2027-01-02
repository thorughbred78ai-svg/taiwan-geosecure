# Edge deployment guide — GeoSecure edge AI security

Edge AI security for environmental IoT sensors: deterministic statistical
anomaly detection and hash-chain integrity verification that run fully
offline on small devices. Optional local-model explanation via
qwen3.5:0.8b (think:false); confidential data never escalates to cloud.

## Endpoints

- `POST /api/edge/decide` — threshold decision over sensor readings.
- `POST /api/edge/anomaly` — z-score spike + rate-of-change + stuck-value
  over a series (`{"sensor":"level","series":[1.0,1.1,null,...]}`).
  Fewer than 5 valid readings returns `cannot_judge` (never "normal").
- `POST /api/edge/integrity/verify` — verify a hash chain of sensor
  records: `hash = sha256(prev_hash + canonical_json(payload))` (GeoTrust).

Synthetic benchmark (2027-01-02, LCG-generated series, spike injection):
detection 100/100, false positives 0/100. Synthetic limits: real sensor
noise, drift and seasonality are not represented; tune thresholds per
sensor and validate on recorded data before operational use.

## Measured footprint (Omarchy x86_64, 2027-01-02)

- Release binary: ~3.9 MB. Resident RSS: ~7 MB. Docker image: 141 MB
  (mostly base OS). Cold start: under 1 s locally.
- Phone (Termux) and Raspberry Pi figures: cannot_judge — not measured
  on those devices; do not quote the x86_64 numbers for them.

## Termux / Raspberry Pi

```bash
cargo build --release
BIND_ADDR=127.0.0.1:8937 IDLE_TIMEOUT_SECS=0 ./target/release/taiwan-geosecure
# or Docker:
docker run --rm -p 127.0.0.1:8937:8937 ghcr.io/thorughbred78ai-svg/taiwan-geosecure:latest
```

Keep the bind on loopback; expose only through a reverse proxy / VPN with
access control. Write endpoints require API keys
(`~/.config/taiwan-open/geosecure.env`, mode 600).

## Offline decision & store-and-forward design

1. Decide locally first (`/api/edge/decide`, `/api/edge/anomaly`); the
   result is valid with no network.
2. Append each reading + decision to a local hash-chained log
   (`prev_hash`/`hash` as above) so gaps or tampering are detectable.
3. When connectivity returns, upload the chain segment; the receiver
   verifies with `/api/edge/integrity/verify` before accepting, and
   deduplicates by head hash. Conflicts stay `cannot_judge` for human
   review — never silently overwritten.
