#!/usr/bin/env python3
"""Verify GeoEDR against local MIT environmental APIs.

Fetches one live series from each completed MIT service on Omarchy
loopback, registers a Thing/Datastream in GeoStream, ingests the
series via POST /api/stream/normalize (x-api-key), then runs all
five GeoEDR query types (position/area/radius/cube/trajectory)
plus error cases. Located stations (Shihmen Reservoir via
taiwan-water-hub OGC items, a river station via
taiwan-water-level-alert) carry real coordinates from the source
APIs; aggregate series (national AQI, TDX availability) have no
single location and are registered with unknown position, so EDR
honestly excludes them (cannot_judge) instead of fabricating a
point. Air quality without a MOENV key is 0 points cannot_judge.

Usage:
  GEOSEcure_API_KEY=<local test key> BASE=http://127.0.0.1:8937 \
      python3 examples/verify_geoedr.py

The API key is read from the environment only; never commit it.
Run against a throwaway GeoSecure instance (empty port) so the
registered verification stations do not pollute a long-lived one;
the store is in-memory and resets on restart anyway.
"""
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request

BASE = os.environ.get("BASE", "http://127.0.0.1:8937")
API_KEY = os.environ.get("GEOSEcure_API_KEY", "")


def req(method, url, body=None, key=None):
    data = json.dumps(body).encode() if body is not None else None
    headers = {"Content-Type": "application/json"}
    if key:
        headers["x-api-key"] = key
    request = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=30) as resp:
            return resp.status, json.load(resp)
    except urllib.error.HTTPError as exc:
        return exc.code, json.load(exc)


def get(url):
    return req("GET", url)


def post(path, body, key=API_KEY):
    return req("POST", BASE + path, body, key=key)


def edr(kind, params, collection="geostream-observations"):
    query = urllib.parse.urlencode(params)
    return get(f"{BASE}/ogc/edr/collections/{collection}/{kind}?{query}")


def register(thing_id, name_zh, name_en, location, ds_id, parameter, unit, source):
    thing = {
        "id": thing_id,
        "name_zh": name_zh,
        "name_en": name_en,
        "location": location,
        "properties": {"verify": "geoedr", "source": source},
        "demo": False,
    }
    status, _ = post("/api/stream/things", thing)
    if status not in (201, 409):
        raise RuntimeError(f"register thing {thing_id}: HTTP {status}")
    ds = {
        "id": ds_id,
        "thing_id": thing_id,
        "name_zh": name_zh,
        "name_en": name_en,
        "observed_property": parameter,
        "unit": unit,
        "source": source,
        "demo": False,
    }
    status, _ = post("/api/stream/datastreams", ds)
    if status not in (201, 409):
        raise RuntimeError(f"register datastream {ds_id}: HTTP {status}")


def ingest(source, payload, ds_id):
    status, result = post(
        "/api/stream/normalize",
        {"source": source, "payload": payload, "datastream_id": ds_id},
    )
    if status != 200:
        raise RuntimeError(f"normalize {source}: HTTP {status} {result}")
    return result


def summarize(label, status, result):
    features = result.get("features", [])
    ids = [f.get("id") for f in features]
    print(
        f"{label}: HTTP {status} matched={result.get('numberMatched')} "
        f"status={result.get('status')} observations={result.get('observation_count')} "
        f"with_value={result.get('observations_with_value')} "
        f"excluded_unknown={result.get('excluded_unknown_position')} ids={ids}"
    )
    return result


def main():
    if not API_KEY:
        print("cannot_judge: GEOSEcure_API_KEY not set; GeoStream writes require x-api-key")
        return 2
    failures = 0

    def check(label, condition):
        nonlocal failures
        print(f"  {'ok' if condition else 'FAIL'}: {label}")
        if not condition:
            failures += 1

    # --- taiwan-water-hub: Shihmen Reservoir storage_pct (located) ---
    status, items = get("http://127.0.0.1:8936/ogc/collections/reservoir/items?limit=200")
    shihmen = next(f for f in items["features"] if f["id"] == "res-10201")
    slon, slat = shihmen["geometry"]["coordinates"]
    status, payload = get(
        "http://127.0.0.1:8936/api/timeseries?category=reservoir&id=res-10201&metric=storage_pct"
    )
    register(
        "verify-shihmen-reservoir", "石門水庫（驗證）", "Shihmen Reservoir (verify)",
        {"lon": slon, "lat": slat}, "verify-shihmen-storage-pct",
        "storage_pct", "%", "taiwan-water-hub",
    )
    result = ingest("taiwan-water-hub", payload, "verify-shihmen-storage-pct")
    n = result["normalized"]
    print(
        f"taiwan-water-hub Shihmen ({slon:.5f},{slat:.5f}): series={n['series_id']} "
        f"points={n['stats']['count']} with_value={n['stats']['with_value']} "
        f"mean={n['stats']['mean']} ingested={result['ingested']}"
    )

    # --- taiwan-water-level-alert: river station (located) ---
    status, stations = get("http://127.0.0.1:8917/api/stations?q=3764200RV20002")
    station = stations["stations"][0]
    wlon, wlat = station["lon"], station["lat"]
    status, payload = get(
        "http://127.0.0.1:8917/api/timeseries?station_id=3764200RV20002"
    )
    register(
        "verify-river-3764200RV20002", "五股防潮閘門外水位（驗證）",
        "River station 3764200RV20002 (verify)", {"lon": wlon, "lat": wlat},
        "verify-river-level", "river_level", "m", "taiwan-water-level-alert",
    )
    result = ingest("taiwan-water-level-alert", payload, "verify-river-level")
    n = result["normalized"]
    print(
        f"taiwan-water-level-alert 3764200RV20002 ({wlon:.5f},{wlat:.5f}): "
        f"points={n['stats']['count']} with_value={n['stats']['with_value']} "
        f"mean={n['stats']['mean']} ingested={result['ingested']}"
    )

    # --- taiwan-air-quality: national AQI aggregate (no location) ---
    status, payload = get("http://127.0.0.1:8928/api/timeseries?series=national_avg_aqi")
    register(
        "verify-national-aqi", "全國平均 AQI（驗證）", "National average AQI (verify)",
        None, "verify-national-avg-aqi", "national_avg_aqi", "AQI",
        "taiwan-air-quality",
    )
    result = ingest("taiwan-air-quality", payload, "verify-national-avg-aqi")
    n = result["normalized"]
    print(
        f"taiwan-air-quality national_avg_aqi: points={n['stats']['count']} "
        f"status={n['status']} (no MOENV key = honest cannot_judge)"
    )

    # --- taiwan-tdx-status: availability aggregate (no location) ---
    status, payload = get("http://127.0.0.1:8927/api/timeseries/availability_pct")
    register(
        "verify-tdx-availability", "TDX 可用率（驗證）", "TDX availability (verify)",
        None, "verify-tdx-availability-pct", "availability_pct", "%",
        "taiwan-tdx-status",
    )
    result = ingest("taiwan-tdx-status", payload, "verify-tdx-availability-pct")
    n = result["normalized"]
    print(
        f"taiwan-tdx-status availability_pct: points={n['stats']['count']} "
        f"with_value={n['stats']['with_value']} mean={n['stats']['mean']}"
    )

    # --- Five EDR query types ---
    status, r = edr("position", {
        "coords": f"POINT({slon} {slat})", "parameter-name": "storage_pct",
    })
    summarize("position storage_pct @Shihmen", status, r)
    check("position nearest is Shihmen with valued observations",
          r["features"] and r["features"][0]["id"] == "verify-shihmen-reservoir"
          and r["status"] == "ok" and r["observations_with_value"] > 0)
    check("conformance never claimed",
          r["conformance_claimed"] is False and r["certification"] == "not_certified")

    status, r = edr("area", {
        "coords": f"POLYGON(({wlon-0.2} {wlat-0.2},{wlon+0.2} {wlat-0.2},"
                  f"{wlon+0.2} {wlat+0.2},{wlon-0.2} {wlat+0.2},{wlon-0.2} {wlat-0.2}))",
        "parameter-name": "river_level",
    })
    summarize("area river_level @Yilan station", status, r)
    check("area contains the river station with valued observations",
          any(f["id"] == "verify-river-3764200RV20002" for f in r["features"])
          and r["observations_with_value"] > 0)

    status, r = edr("radius", {
        "coords": f"POINT({slon} {slat})", "within": "30", "within-units": "km",
        "parameter-name": "storage_pct",
    })
    summarize("radius 30km storage_pct @Shihmen", status, r)
    check("radius contains Shihmen", any(
        f["id"] == "verify-shihmen-reservoir" for f in r["features"]))

    status, r = edr("cube", {
        "bbox": f"{slon-0.5},{slat-0.5},{slon+0.5},{slat+0.5}",
        "parameter-name": "storage_pct",
    })
    summarize("cube bbox storage_pct @Shihmen", status, r)
    check("cube contains Shihmen", any(
        f["id"] == "verify-shihmen-reservoir" for f in r["features"]))

    status, r = edr("trajectory", {
        "coords": f"LINESTRING({slon} {slat},{wlon} {wlat})", "within": "5000",
    })
    summarize("trajectory Shihmen->Yilan corridor 5km", status, r)
    ids = [f["id"] for f in r["features"]]
    check("trajectory contains both endpoint stations",
          "verify-shihmen-reservoir" in ids and "verify-river-3764200RV20002" in ids)

    # Aggregate/no-location parameters: honest cannot_judge.
    status, r = edr("position", {
        "coords": "POINT(121.56 25.03)", "parameter-name": "national_avg_aqi",
    })
    summarize("position national_avg_aqi (aggregate, no location)", status, r)
    check("aggregate AQI excluded as unknown position, cannot_judge",
          r["numberMatched"] == 0 and r["status"] == "cannot_judge"
          and r["excluded_unknown_position"] >= 1)
    status, r = edr("cube", {"bbox": "119,21.5,122.5,25.5",
                              "parameter-name": "availability_pct"})
    summarize("cube availability_pct (aggregate, no location)", status, r)
    check("aggregate availability excluded, cannot_judge (not zero)",
          r["numberMatched"] == 0 and r["status"] == "cannot_judge")

    # Demo collection: labelled, no observations, cannot_judge.
    status, r = edr("position", {"coords": "POINT(121.56 25.03)"},
                    collection="demo-stations")
    summarize("position demo-stations", status, r)
    check("demo position nearest demo-taipei, cannot_judge",
          r["features"][0]["id"] == "demo-taipei" and r["status"] == "cannot_judge")

    # --- Error cases ---
    cases = [
        ("unknown collection", edr("position", {"coords": "POINT(121.5 25)"},
                                   collection="nope"), 404),
        ("unknown parameter-name", edr("position", {
            "coords": "POINT(121.5 25)", "parameter-name": "nope"}), 400),
        ("radius missing within", edr("radius", {"coords": "POINT(121.5 25)"}), 400),
        ("cube vertical bbox", edr("cube", {"bbox": "121,24,0,122,26,100"}), 400),
        ("unsupported crs", edr("position", {
            "coords": "POINT(121.5 25)", "crs": "EPSG:4326"}), 400),
        ("bad coords", edr("position", {"coords": "POINT(x y)"}), 400),
        ("bad datetime", edr("position", {
            "coords": "POINT(121.5 25)", "datetime": "not-a-time"}), 400),
    ]
    for label, (status, r), expected in cases:
        print(f"error case {label}: HTTP {status} error={r.get('error')} "
              f"status={r.get('status')}")
        check(label, status == expected)

    # Write auth: wrong key 401 (unconfigured-key 503 is covered by
    # unit tests and the empty-port E2E without keys).
    status, r = post("/api/stream/things",
                     {"id": "verify-bad", "name_zh": "x", "name_en": "x"},
                     key="wrong-key")
    print(f"write with wrong key: HTTP {status}")
    check("wrong key rejected 401", status == 401)

    print(f"verify_geoedr: {'FAILURES=' + str(failures) if failures else 'all checks ok'}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
