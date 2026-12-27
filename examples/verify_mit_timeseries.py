#!/usr/bin/env python3
"""Verify GeoStream normalization against local MIT time-series APIs.

Fetches one live series from each completed MIT service on Omarchy
loopback and POSTs it to GeoStream `POST /api/stream/normalize`
(dry-run, nothing ingested), printing the actual normalized counts.
Failures and cannot_judge results are reported honestly, never
treated as success/safe.

Usage:
  GEOSEcure_API_KEY=<local test key> python3 examples/verify_mit_timeseries.py
  BASE=http://127.0.0.1:8937 (default)  # GeoStream base URL

The API key is read from the environment only; never commit it.
"""
import json
import os
import sys
import urllib.error
import urllib.request

BASE = os.environ.get("BASE", "http://127.0.0.1:8937")
API_KEY = os.environ.get("GEOSEcure_API_KEY", "")

# (source id for /api/stream/normalize, live series URL)
SOURCES = [
    (
        "taiwan-water-hub",
        "http://127.0.0.1:8936/api/timeseries?category=reservoir&id=all&metric=storage_pct",
    ),
    (
        "taiwan-water-level-alert",
        "http://127.0.0.1:8917/api/timeseries?station_id=3764200RV20002",
    ),
    (
        "taiwan-air-quality",
        "http://127.0.0.1:8928/api/timeseries?series=national_avg_aqi",
    ),
    (
        "taiwan-tdx-status",
        "http://127.0.0.1:8927/api/timeseries/availability_pct",
    ),
]


def get_json(url):
    with urllib.request.urlopen(url, timeout=30) as resp:
        return resp.status, json.load(resp)


def normalize(source, payload):
    body = json.dumps({"source": source, "payload": payload}).encode()
    req = urllib.request.Request(
        BASE + "/api/stream/normalize",
        data=body,
        headers={"Content-Type": "application/json", "x-api-key": API_KEY},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=30) as resp:
        return resp.status, json.load(resp)


def main():
    if not API_KEY:
        print("cannot_judge: GEOSEcure_API_KEY not set; normalize requires x-api-key")
        return 2
    failures = 0
    for source, url in SOURCES:
        try:
            status, payload = get_json(url)
            nstatus, result = normalize(source, payload)
            n = result["normalized"]
            stats = n["stats"]
            print(
                f"{source}: fetch HTTP {status}, normalize HTTP {nstatus}, "
                f"series={n['series_id']} unit={n['unit']} status={n['status']} "
                f"points={stats['count']} with_value={stats['with_value']} "
                f"skipped={n['skipped']} min={stats['min']} max={stats['max']} "
                f"mean={stats['mean']} trend={stats['trend']}"
            )
        except (urllib.error.URLError, OSError, ValueError, KeyError) as exc:
            failures += 1
            print(f"{source}: FAILED ({exc}); reported honestly, not skipped silently")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
