# Privacy / 隱私

No telemetry, no tracking, no external calls at runtime. Audit log is an
in-memory ring buffer (500 entries: epoch, key id, method, path, decision)
and is lost on restart. API keys are hashed in memory and never logged.
Demo data is sample data only.
