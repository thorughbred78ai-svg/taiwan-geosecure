#!/usr/bin/env python3
"""Local OGC/STAC self-test checklist — NOT official OGC validation.

本機自測清單，非官方 OGC 符合性測試、不宣稱認證 (conformance_claimed=false).
Checks each base URL (default the 3 flagships) with a per-request timeout:
  / 200 HTML · /ogc, /ogc/conformance, /ogc/collections, /stac, /stac/collections
  JSON shape, links[], conformsTo[] where applicable, and that
  conformance_claimed is exactly false + certification not_certified
  (x-certification accepted on STAC). Exit 1 on any failure.
Usage: python3 scripts/ogc_local_validator.py [--timeout 10] [BASE_URL ...]
"""
import json, sys, urllib.request, urllib.error
args = sys.argv[1:]; timeout = 10.0; bases = []
while args:
    a = args.pop(0)
    if a == "--timeout": timeout = float(args.pop(0))
    else: bases.append(a.rstrip("/"))
bases = bases or ["http://127.0.0.1:8937", "http://127.0.0.1:8936", "http://127.0.0.1:8931"]
fails = 0
def check(base, ep, fn):
    global fails
    try:
        with urllib.request.urlopen(base + ep, timeout=timeout) as r:
            body, code = r.read(), r.status
    except Exception as e:
        print(f"FAIL {base}{ep} request: {e}"); fails += 1; return
    try:
        msg = fn(code, body); print(f"PASS {base}{ep} {code} {msg}")
    except AssertionError as e:
        print(f"FAIL {base}{ep} {code} {e}"); fails += 1
def jbody(body):
    d = json.loads(body); assert isinstance(d, dict), "not a JSON object"; return d
def not_claimed(d):
    assert d.get("conformance_claimed") is False, f"conformance_claimed={d.get('conformance_claimed')!r} (must be false)"
    cert = d.get("certification") or d.get("x-certification")
    assert cert == "not_certified", f"certification={cert!r}"
    return "conformance_claimed=false not_certified"
for b in bases:
    def home(c, x):
        assert c == 200 and b"<html" in x.lower(), "not 200 HTML"
        return f"html {len(x)}B"
    check(b, "/", home)
    check(b, "/ogc", lambda c, x: not_claimed(jbody(x)) + f" links={len(jbody(x).get('links', []))}")
    def conf(c, x):
        d = jbody(x); assert isinstance(d.get("conformsTo"), list) and d["conformsTo"], "conformsTo missing/empty"
        return not_claimed(d) + f" conformsTo={len(d['conformsTo'])}"
    check(b, "/ogc/conformance", conf)
    check(b, "/ogc/collections", lambda c, x: f"collections={len(jbody(x).get('collections', []))}")
    def stac(c, x):
        d = jbody(x); assert d.get("stac_version"), "stac_version missing"
        return not_claimed(d) + f" stac={d['stac_version']}"
    check(b, "/stac", stac)
    check(b, "/stac/collections", lambda c, x: not_claimed(jbody(x)) + f" collections={len(jbody(x).get('collections', []))}")
print("RESULT:", "FAIL" if fails else "PASS", f"({fails} failures) — local self-test only, not official OGC certification / 僅本機自測，未認證")
sys.exit(1 if fails else 0)
