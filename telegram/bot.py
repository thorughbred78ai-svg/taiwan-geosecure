#!/usr/bin/env python3
"""Example: post Taiwan GeoSecure health to Telegram. Not connected by default."""
import json, os, urllib.request

def health(base="http://127.0.0.1:8937"):
    with urllib.request.urlopen(base + "/healthz", timeout=10) as r:
        return json.load(r)

def main():
    token = os.environ.get("TELEGRAM_BOT_TOKEN", "")
    chat = os.environ.get("TELEGRAM_CHAT_ID", "")
    h = health()
    modules = ",".join(h.get("modules", [])) or "cannot_judge"
    text = f"GeoSecure {h['version']} {h['status']} modules={modules}"
    if not token or not chat:
        print("cannot_judge: telegram not configured;", text)
        return
    data = json.dumps({"chat_id": chat, "text": text}).encode()
    req = urllib.request.Request(
        f"https://api.telegram.org/bot{token}/sendMessage",
        data=data, headers={"Content-Type": "application/json"})
    urllib.request.urlopen(req, timeout=10)

if __name__ == "__main__":
    main()
