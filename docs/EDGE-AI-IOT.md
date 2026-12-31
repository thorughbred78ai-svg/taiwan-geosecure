# AI+IoT edge

POST /api/edge/decide with readings[{sensor,value,warn_above,critical_above,unit}], online, confidential. Deterministic edge-local threshold decision, offline-capable; missing values cannot_judge. Local model default qwen3.5:0.8b think:false; confidential never escalates to cloud. No model weights or third-party code.
