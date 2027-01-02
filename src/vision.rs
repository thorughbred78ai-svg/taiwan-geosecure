// Edge vision: (1) Frigate-compatible MQTT event bridge (external engine,
// metadata only) and (2) local ONNX snapshot detection (D-FINE-Nano /
// RT-DETRv2-R18, COCO-only, Apache-2.0 weights fetched separately, never
// bundled). Both feed one shared normalization layer producing CAP-aligned
// events (taiwan-disaster-dispatch docs/EVENT-FORMAT.md semantics) plus a
// GeoTrust hash-chain audit record. Personal-data fields (face names,
// license plates) are dropped during normalization and never stored.
// Notifications are never sent automatically: human approval required.
// cannot_judge never means safe. Creator: HHHuang. MIT OR Apache-2.0.
use axum::{http::StatusCode, response::{IntoResponse, Json}};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::Mutex;

pub const COCO_LABELS: [&str; 80] = [
    "person","bicycle","car","motorcycle","airplane","bus","train","truck","boat",
    "traffic light","fire hydrant","stop sign","parking meter","bench","bird","cat",
    "dog","horse","sheep","cow","elephant","bear","zebra","giraffe","backpack",
    "umbrella","handbag","tie","suitcase","frisbee","skis","snowboard","sports ball",
    "kite","baseball bat","baseball glove","skateboard","surfboard","tennis racket",
    "bottle","wine glass","cup","fork","knife","spoon","bowl","banana","apple",
    "sandwich","orange","broccoli","carrot","hot dog","pizza","donut","cake","chair",
    "couch","potted plant","bed","dining table","toilet","tv","laptop","mouse",
    "remote","keyboard","cell phone","microwave","oven","toaster","sink",
    "refrigerator","book","clock","vase","scissors","teddy bear","hair drier","toothbrush",
];

fn env_flag(name: &str) -> bool {
    std::env::var(name).map(|v| matches!(v.trim(), "1" | "true" | "yes")).unwrap_or(false)
}
fn env_list(name: &str) -> Vec<String> {
    std::env::var(name).unwrap_or_default().split(',')
        .map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}
fn cpu_temp_c() -> Option<f64> {
    let mut best: Option<f64> = None;
    if let Ok(rd) = std::fs::read_dir("/sys/class/hwmon") {
        for e in rd.flatten() {
            let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default();
            if matches!(name.trim(), "coretemp" | "thinkpad" | "acpitz") {
                if let Ok(raw) = std::fs::read_to_string(e.path().join("temp1_input")) {
                    if let Ok(v) = raw.trim().parse::<f64>() {
                        let c = v / 1000.0;
                        best = Some(best.map_or(c, |b: f64| b.max(c)));
                    }
                }
            }
        }
    }
    best
}

// ---------- shared normalization ----------
pub struct NormInput {
    pub source: &'static str, // "frigate_bridge" | "onnx_snapshot"
    pub raw_id: String,
    pub msg_type: &'static str, // Alert | Update | Cancel
    pub label: String,
    pub confidence: Option<f64>,
    pub camera: String,
    pub zones: Vec<String>,
    pub sent: String,
}
pub fn normalize(n: &NormInput, prev_hash: &str) -> Value {
    let ident = geotrust::sha256_hex(format!("{}:{}", n.source, n.raw_id).as_bytes());
    let conf = n.confidence;
    let (severity, urgency, certainty) = match (n.label.as_str(), conf) {
        ("person", Some(c)) if c >= 0.8 => ("Severe", "Immediate", "Observed"),
        ("person", Some(_)) => ("Moderate", "Expected", "Likely"),
        (_, Some(c)) if c >= 0.8 => ("Moderate", "Expected", "Observed"),
        (_, Some(_)) => ("Minor", "Future", "Possible"),
        _ => ("Unknown", "Unknown", "Unknown"),
    };
    let area = if n.zones.is_empty() { n.camera.clone() } else { n.zones.join(",") };
    let event = json!({
        "identifier": ident, "sender": "taiwan-geosecure-edge-vision",
        "sent": n.sent, "status": "Exercise", "msgType": n.msg_type, "scope": "Private",
        "event_type": format!("vision_{}", n.label.replace(' ', "_")),
        "severity": severity, "urgency": urgency, "certainty": certainty,
        "area": area, "camera": n.camera, "label": n.label, "zones": n.zones,
        "confidence": conf, "source": n.source,
        "coordinates": "cannot_judge (camera location not configured locally)",
        "human_approved": false,
        "note_zh": "影像偵測不等淹水/安全判定；通報須人工核准，不自動外送",
        "note_en": "Vision detection is not a flood/safety verdict; notification requires human approval, never auto-sent",
    });
    let canonical = serde_json::to_string(&event).unwrap_or_default();
    let hash = geotrust::sha256_hex(format!("{prev_hash}{canonical}").as_bytes());
    json!({"event": event, "audit": {"payload": event, "prev_hash": prev_hash, "hash": hash},
           "anomaly_input": {"sensor": format!("vision:{}:{}", n.camera, n.label), "value": conf}})
}

// in-memory audit chain head + dedup set (process-local; restart resets,
// reported honestly in /api/edge/vision)
static CHAIN: Mutex<String> = Mutex::new(String::new());
static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
fn chain_append(event_and_audit: &Value) -> String {
    let h = event_and_audit["audit"]["hash"].as_str().unwrap_or_default().to_string();
    if let Ok(mut g) = CHAIN.lock() { *g = h.clone(); }
    h
}
fn chain_head() -> String { CHAIN.lock().map(|g| g.clone()).unwrap_or_default() }
fn seen_insert(id: &str) -> bool {
    // returns true if already seen
    if let Ok(mut g) = SEEN.lock() {
        let set = g.get_or_insert_with(HashSet::new);
        if set.len() > 10000 { set.clear(); }
        !set.insert(id.to_string())
    } else { false }
}
fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    format!("unix:{secs}")
}

// ---------- Frigate-compatible event normalization ----------
#[derive(Deserialize, Default)]
pub struct FrigateCfg {
    #[serde(default)] pub min_score: Option<f64>,
    #[serde(default)] pub label_allowlist: Vec<String>,
    #[serde(default)] pub zone_allowlist: Vec<String>,
}
pub fn frigate_normalize(payload: &Value, cfg: &FrigateCfg) -> Result<Value, String> {
    let ty = payload["type"].as_str().unwrap_or("");
    let after = &payload["after"];
    if after.is_null() { return Err("cannot_judge: missing after object".into()); }
    // Personal-data fields (sub_label, recognized_license_plate,
    // attributes.face, ...) are intentionally never read here.
    if after["false_positive"].as_bool() == Some(true) {
        return Ok(json!({"status":"filtered","reason":"false_positive"}));
    }
    let id = after["id"].as_str().unwrap_or("");
    if id.is_empty() { return Err("cannot_judge: missing after.id".into()); }
    let label = after["label"].as_str().unwrap_or("unknown").to_string();
    let score = after["top_score"].as_f64().or_else(|| after["score"].as_f64());
    let min = cfg.min_score.unwrap_or(0.5);
    if score.map(|s| s < min).unwrap_or(true) {
        return Ok(json!({"status":"filtered","reason":"below_min_score_or_missing","top_score":score,"min_score":min}));
    }
    if !cfg.label_allowlist.is_empty() && !cfg.label_allowlist.contains(&label) {
        return Ok(json!({"status":"filtered","reason":"label_not_allowlisted","label":label}));
    }
    let zones: Vec<String> = ["entered_zones", "current_zones"].iter()
        .filter_map(|k| after[k].as_array())
        .flat_map(|a| a.iter().filter_map(|z| z.as_str().map(|s| s.to_string())))
        .collect();
    if !cfg.zone_allowlist.is_empty() && !zones.iter().any(|z| cfg.zone_allowlist.contains(z)) {
        return Ok(json!({"status":"filtered","reason":"zone_not_allowlisted","zones":zones}));
    }
    let msg_type = match ty { "new" => "Alert", "update" => "Update", "end" => "Cancel",
        _ => return Err(format!("cannot_judge: unknown event type {ty}")) };
    if ty == "new" && seen_insert(id) {
        return Ok(json!({"status":"duplicate","reason":"after.id already seen"}));
    }
    let n = NormInput {
        source: "frigate_bridge", raw_id: id.to_string(), msg_type,
        label, confidence: score,
        camera: after["camera"].as_str().unwrap_or("unknown").to_string(),
        zones, sent: now_iso(),
    };
    let out = normalize(&n, &chain_head());
    chain_append(&out);
    Ok(json!({"status":"normalized","result":out,
        "pii_dropped":["sub_label","recognized_license_plate","attributes.face"],
        "human_approval_required":true}))
}

#[derive(Deserialize)]
pub struct FrigateEventInput {
    pub payload: Value,
    #[serde(default)] pub config: FrigateCfg,
}
pub async fn frigate_event_api(Json(i): Json<FrigateEventInput>) -> impl IntoResponse {
    match frigate_normalize(&i.payload, &i.config) {
        Ok(v) => Json(v).into_response(),
        Err(e) => (StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({"status":"cannot_judge","error":e}))).into_response(),
    }
}

// ---------- MQTT bridge (runtime-gated, default off) ----------
pub fn spawn_mqtt_bridge() {
    if !env_flag("EDGE_VISION_FRIGATE_ENABLED") { return; }
    // Broker settings come from a local env file (mode 600, never in repo):
    // EDGE_VISION_MQTT_HOST/PORT/USER/PASSWORD, topic prefix default frigate.
    let host = std::env::var("EDGE_VISION_MQTT_HOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port: u16 = std::env::var("EDGE_VISION_MQTT_PORT").ok()
        .and_then(|v| v.parse().ok()).unwrap_or(1883);
    let prefix = std::env::var("EDGE_VISION_MQTT_PREFIX").unwrap_or_else(|_| "frigate".into());
    let cfg = FrigateCfg {
        min_score: std::env::var("EDGE_VISION_MIN_SCORE").ok().and_then(|v| v.parse().ok()),
        label_allowlist: env_list("EDGE_VISION_LABEL_ALLOWLIST"),
        zone_allowlist: env_list("EDGE_VISION_ZONE_ALLOWLIST"),
    };
    tokio::spawn(async move {
        loop {
            let mut opts = rumqttc::MqttOptions::new("taiwan-geosecure-edge-vision", &host, port);
            opts.set_keep_alive(std::time::Duration::from_secs(30));
            if let (Ok(u), Ok(p)) = (std::env::var("EDGE_VISION_MQTT_USER"),
                                      std::env::var("EDGE_VISION_MQTT_PASSWORD")) {
                opts.set_credentials(u, p);
            }
            let (client, mut eventloop) = rumqttc::AsyncClient::new(opts, 64);
            // Subscribe ONLY to events + availability. Never snapshot or
            // tracked_object_update topics (image / face / plate data).
            let _ = client.subscribe(format!("{prefix}/events"), rumqttc::QoS::AtMostOnce).await;
            let _ = client.subscribe(format!("{prefix}/available"), rumqttc::QoS::AtMostOnce).await;
            loop {
                match eventloop.poll().await {
                    Ok(rumqttc::Event::Incoming(rumqttc::Packet::Publish(p))) => {
                        if p.topic.ends_with("/events") {
                            if let Ok(v) = serde_json::from_slice::<Value>(&p.payload) {
                                match frigate_normalize(&v, &cfg) {
                                    Ok(out) => eprintln!("edge-vision frigate event: {}",
                                        out["status"].as_str().unwrap_or("?")),
                                    Err(e) => eprintln!("edge-vision frigate cannot_judge: {e}"),
                                }
                            }
                        }
                    }
                    Ok(_) => {}
                    Err(e) => { eprintln!("edge-vision mqtt disconnected: {e}; retry in 10s"); break; }
                }
            }
            tokio::time::sleep(std::time::Duration::from_secs(10)).await;
        }
    });
}

// ---------- ONNX snapshot detection ----------
pub fn model_manifest() -> Value {
    json!({"models":[
      {"id":"dfine-nano-coco","name":"D-FINE-Nano (COCO-only)","license":"Apache-2.0",
       "url":"https://huggingface.co/onnx-community/dfine-nano-coco-ONNX/resolve/main/onnx/model.onnx",
       "sha256": DFINE_SHA256, "input":[1,3,640,640], "classes":80,
       "provenance":"Peterande/D-FINE via ustc-community/dfine-nano-coco, ONNX export onnx-community"},
      {"id":"rtdetrv2-r18vd-coco","name":"RT-DETRv2-R18vd (COCO-only)","license":"Apache-2.0",
       "url":"https://huggingface.co/onnx-community/rtdetr_v2_r18vd-ONNX/resolve/main/onnx/model.onnx",
       "sha256": RTDETR_SHA256, "input":[1,3,640,640], "classes":80,
       "provenance":"PekingU/rtdetr_v2_r18vd, ONNX export onnx-community"},
    ],"weights_bundled":false,
    "note_zh":"權重不打包進 repo；以 scripts/fetch_vision_models.sh 下載並驗 SHA-256，雜湊不符拒絕載入。Objects365 預訓練版學術限定，不使用。",
    "note_en":"Weights are not bundled; fetch with scripts/fetch_vision_models.sh and verify SHA-256; mismatch refuses to load. Objects365-pretrained checkpoints are academic-only and not used."})
}
pub const DFINE_SHA256: &str = "f7febe9695cd6f71120abbeb0642d3d6b6c6bcc36f0ba1d79b66d302b5860814";
pub const RTDETR_SHA256: &str = "583a236ac21c95a7fd94f284fc21485e42355bfef82c27011ba78fbc09ee87e2";

pub async fn models_api() -> impl IntoResponse { Json(model_manifest()) }

pub async fn sources_api() -> impl IntoResponse {
    Json(json!({"sources":[
      {"id":"wra-disaster-images","name_zh":"經濟部水利署防災影像","name_en":"WRA disaster prevention images",
       "url":"https://data.gov.tw/datasets/36687","terms":"government open data; dataset description explicitly supports image processing/recognition for disaster prevention; attribute source",
       "fetch_allowed":true,"min_interval_secs":60},
      {"id":"wra-fhy-cctv","name_zh":"水利署防災資訊網即時影像","name_en":"WRA FHY live images",
       "url":"https://fhy.wra.gov.tw/fhyv2/monitor/cctv","terms":"official public viewing page; automated-use terms not stated",
       "fetch_allowed":false,"note":"catalog link only; prefer the open dataset"},
      {"id":"tw-live","name_zh":"tw.live 即時影像監視器（民間整合，非官方）","name_en":"tw.live (private aggregator, unofficial)",
       "url":"https://tw.live/","terms":"FAQ: embedding/reuse/commercial use requires original source authorization; aggregator owns no image rights",
       "fetch_allowed":false,"note":"catalog link only; use original sources"},
      {"id":"freeway-1968","name_zh":"高速公路局 1968 即時影像","name_en":"Freeway Bureau 1968 live images",
       "url":"https://1968.freeway.gov.tw/","terms":"public viewing; recording access governed by privacy notices; automated-use license not stated",
       "fetch_allowed":false,"note":"catalog link only pending official/TDX authorization"},
      {"id":"highway-bureau-cctv","name_zh":"公路局省縣道路即時路況資料庫","name_en":"Highway Bureau road CCTV database",
       "url":"https://motclaw.motc.gov.tw/webMotcLaw2018/Law/Print?LawID=E0378001",
       "terms":"application/authorization required (not open to individuals); fetch interval >= 60s; value-added redistribution needs consent + attribution",
       "fetch_allowed":false,"note":"catalog link only until authorized"},
    ],"policy_zh":"低頻取樣單站≥60秒、timeout、影像不落地不轉散布、只出metadata、不做人臉/車牌、標示來源、影像≠水深/災情判定、通報人工核准",
      "policy_en":"Low-frequency sampling >=60s per station, timeouts, images never stored/redistributed, metadata only, no face/plate recognition, source attribution, vision is not a flood/disaster verdict, human-approved notification"}))
}

// per-URL rate limit for public snapshot fetch (>=60s per station)
static LAST_FETCH: Mutex<Option<std::collections::HashMap<String, std::time::Instant>>> = Mutex::new(None);
fn rate_limit_check(url: &str) -> Result<(), String> {
    if let Ok(mut g) = LAST_FETCH.lock() {
        let map = g.get_or_insert_with(std::collections::HashMap::new);
        if let Some(t) = map.get(url) {
            if t.elapsed() < std::time::Duration::from_secs(60) {
                return Err(format!("rate_limited: same source fetched {}s ago; minimum interval 60s",
                    t.elapsed().as_secs()));
            }
        }
        map.insert(url.to_string(), std::time::Instant::now());
    }
    Ok(())
}

pub async fn info_api() -> impl IntoResponse {
    Json(json!({
      "module":"edge-vision","frigate_bridge_enabled": env_flag("EDGE_VISION_FRIGATE_ENABLED"),
      "onnx_feature_built": cfg!(feature = "vision-onnx"),
      "ort_dylib_configured": std::env::var("ORT_DYLIB_PATH").is_ok(),
      "model_dir": std::env::var("EDGE_VISION_MODEL_DIR").unwrap_or_else(|_| "~/.local/share/geosecure-vision/models".into()),
      "cpu_temp_c": cpu_temp_c(), "temp_guard_c": 85,
      "public_default_model":"rtdetrv2-r18vd-coco","public_default_min_score":0.30,
      "roi_presets":["羅莫溪匯流口","大鵬橫移門","民雄牛稠溪橋","成功大橋","後庄分洪排水站"],
      "audit_chain_head": chain_head(),
      "endpoints":["GET /api/edge/vision","POST /api/edge/vision/frigate-event",
                   "GET /api/edge/vision/models","GET /api/edge/vision/sources","POST /api/edge/vision/detect"],
      "note_zh":"Frigate 橋接預設關（EDGE_VISION_FRIGATE_ENABLED=1 才訂閱 MQTT）；影像預設不落地；不做人臉/車牌辨識；通報人工核准。cannot_judge 不代表安全。",
      "note_en":"Frigate bridge is off by default (set EDGE_VISION_FRIGATE_ENABLED=1 to subscribe MQTT); images are not stored by default; no face/plate recognition; human approval for notification. cannot_judge never means safe."}))
}

#[derive(Deserialize)]
pub struct DetectInput {
    #[serde(default)] pub model: Option<String>,
    #[serde(default)] pub image_base64: Option<String>,
    #[serde(default)] pub image_url: Option<String>,
    #[serde(default)] pub camera: Option<String>,
    #[serde(default)] pub min_score: Option<f64>,
    #[serde(default)] pub label_allowlist: Vec<String>,
    /// ROI [x,y,w,h] relative 0-1; overrides local config / preset.
    #[serde(default)] pub roi: Option<[f64; 4]>,
    /// Multi-frame consistency: number of snapshots (1-5, default 1;
    /// public URL sources wait >=60s between frames).
    #[serde(default)] pub frames: Option<usize>,
    /// Minimum fraction of frames a detection must appear in (default 0.5).
    #[serde(default)] pub vote_threshold: Option<f64>,
    /// Input resolution: 640 (default) or 960.
    #[serde(default)] pub input_size: Option<u32>,
    /// Multiple snapshots as base64 (local files); length sets frame count.
    #[serde(default)] pub images_base64: Vec<String>,
    #[serde(default)] pub frame_interval_secs: Option<u64>,
}

fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut rev = [255u8; 256];
    for (i, c) in T.iter().enumerate() { rev[*c as usize] = i as u8; }
    let clean: Vec<u8> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut out = Vec::new();
    for chunk in clean.chunks(4) {
        if chunk.len() < 2 { return Err("bad base64".into()); }
        let mut vals = [0u8; 4]; let mut pad = 0;
        for (i, b) in chunk.iter().enumerate() {
            if *b == b'=' { pad += 1; } else {
                let v = rev[*b as usize];
                if v == 255 { return Err("bad base64".into()); }
                vals[i] = v;
            }
        }
        out.push((vals[0] << 2) | (vals[1] >> 4));
        if pad < 2 { out.push((vals[1] << 4) | (vals[2] >> 2)); }
        if pad < 1 { out.push((vals[2] << 6) | vals[3]); }
    }
    Ok(out)
}

async fn fetch_url(url: &str) -> Result<Vec<u8>, String> {
    // SSRF guard: only operator-allowlisted host prefixes (local cameras /
    // approved public sources).
    let allow = env_list("EDGE_VISION_URL_ALLOWLIST");
    if allow.is_empty() || !allow.iter().any(|p| url.starts_with(p)) {
        return Err("cannot_judge: image_url not in EDGE_VISION_URL_ALLOWLIST".into());
    }
    rate_limit_check(url)?;
    let out = tokio::process::Command::new("curl")
        .args(["-sS", "-m", "10", "--max-filesize", "10485760", url])
        .output().await.map_err(|e| format!("cannot_judge: fetch failed {e}"))?;
    if !out.status.success() { return Err("cannot_judge: fetch failed".into()); }
    Ok(out.stdout)
}
fn decode_b64_image(b64: &str) -> Result<Vec<u8>, String> {
    let bytes = b64_decode(b64)?;
    if bytes.len() > 10 * 1024 * 1024 { return Err("cannot_judge: image over 10MB".into()); }
    Ok(bytes)
}
/// Gather 1-5 snapshots. Public URL sources wait >=60s between frames
/// (per-station rate limit); base64 snapshots are caller-supplied distinct
/// frames (a single image is never duplicated to fake consistency).
async fn fetch_frames(i: &DetectInput) -> Result<Vec<Vec<u8>>, String> {
    if !i.images_base64.is_empty() {
        if i.images_base64.len() > 5 { return Err("cannot_judge: at most 5 frames".into()); }
        return i.images_base64.iter().map(|b| decode_b64_image(b)).collect();
    }
    let n = i.frames.unwrap_or(1);
    if n == 0 || n > 5 { return Err("cannot_judge: frames must be 1-5".into()); }
    if let Some(url) = &i.image_url {
        let interval = i.frame_interval_secs.unwrap_or(60).max(60);
        let mut out = Vec::new();
        for f in 0..n {
            if f > 0 { tokio::time::sleep(std::time::Duration::from_secs(interval + 1)).await; }
            out.push(fetch_url(url).await?);
        }
        return Ok(out);
    }
    if let Some(b64) = &i.image_base64 {
        if n > 1 {
            return Err("cannot_judge: frames>1 needs images_base64 or image_url; a single image is not duplicated".into());
        }
        return Ok(vec![decode_b64_image(b64)?]);
    }
    Err("cannot_judge: image_base64, images_base64 or allowlisted image_url required".into())
}

// ---------- ROI (relative [x,y,w,h] 0-1) ----------
pub fn validate_roi(r: [f64; 4]) -> Result<[f64; 4], String> {
    let [x, y, w, h] = r;
    if !(0.0..1.0).contains(&x) || !(0.0..1.0).contains(&y)
        || w <= 0.05 || h <= 0.05 || x + w > 1.001 || y + h > 1.001 {
        return Err(format!("cannot_judge: invalid roi {r:?} (relative [x,y,w,h] within 0-1)"));
    }
    Ok([x, y, w.min(1.0 - x), h.min(1.0 - y)])
}
/// Preset ROI examples for the 5 WRA benchmark stations (water/bridge
/// area). Examples only: operator must confirm/adjust on screen per camera.
pub fn preset_roi(camera: &str) -> Option<[f64; 4]> {
    if camera.contains("羅莫溪") { Some([0.05, 0.35, 0.90, 0.60]) }
    else if camera.contains("大鵬橫移門") { Some([0.10, 0.30, 0.80, 0.65]) }
    else if camera.contains("民雄牛稠溪橋") { Some([0.05, 0.30, 0.90, 0.65]) }
    else if camera.contains("成功大橋") { Some([0.05, 0.25, 0.90, 0.70]) }
    else if camera.contains("後庄分洪排水站") { Some([0.10, 0.30, 0.80, 0.65]) }
    else { None }
}
fn roi_for(camera: &str, requested: Option<[f64; 4]>)
    -> Result<(Option<[f64; 4]>, &'static str), String> {
    if let Some(r) = requested { return Ok((Some(validate_roi(r)?), "request")); }
    // Local operator config (never in repo): EDGE_VISION_ROI_FILE points to
    // JSON {"camera name":[x,y,w,h], ...}; see docs/vision-roi.example.json.
    if let Ok(path) = std::env::var("EDGE_VISION_ROI_FILE") {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(v) = serde_json::from_str::<Value>(&text) {
                if let Some(a) = v.get(camera).and_then(|x| x.as_array()) {
                    let nums: Vec<f64> = a.iter().filter_map(|x| x.as_f64()).collect();
                    if nums.len() == 4 {
                        return Ok((Some(validate_roi([nums[0], nums[1], nums[2], nums[3]])?),
                                   "local_config"));
                    }
                }
            }
        }
    }
    if let Some(r) = preset_roi(camera) { return Ok((Some(r), "preset_example")); }
    Ok((None, "full_frame"))
}
/// Map a detection box from ROI-crop coordinates back to the original frame.
pub fn map_box_to_original(det: &Value, roi: Option<[f64; 4]>) -> Value {
    let mut d = det.clone();
    if let (Some([rx, ry, rw, rh]), Some(b)) = (roi, det["box_cxcywh_norm"].as_array()) {
        if b.len() == 4 {
            let (cx, cy, w, h) = (b[0].as_f64().unwrap_or(0.0), b[1].as_f64().unwrap_or(0.0),
                                  b[2].as_f64().unwrap_or(0.0), b[3].as_f64().unwrap_or(0.0));
            d["box_roi_norm"] = json!([cx, cy, w, h]);
            d["box_cxcywh_norm"] = json!([rx + cx * rw, ry + cy * rh, w * rw, h * rh]);
        }
    }
    d
}

// ---------- multi-frame voting ----------
fn box_iou(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    let (ax1, ay1, ax2, ay2) = (a[0] - a[2] / 2.0, a[1] - a[3] / 2.0,
                                a[0] + a[2] / 2.0, a[1] + a[3] / 2.0);
    let (bx1, by1, bx2, by2) = (b[0] - b[2] / 2.0, b[1] - b[3] / 2.0,
                                b[0] + b[2] / 2.0, b[1] + b[3] / 2.0);
    let iw = (ax2.min(bx2) - ax1.max(bx1)).max(0.0);
    let ih = (ay2.min(by2) - ay1.max(by1)).max(0.0);
    let inter = iw * ih;
    let union = a[2] * a[3] + b[2] * b[3] - inter;
    if union <= 0.0 { 0.0 } else { inter / union }
}
fn det_box(d: &Value) -> [f64; 4] {
    let b = d["box_cxcywh_norm"].as_array();
    [0, 1, 2, 3].map(|k| b.and_then(|a| a.get(k)).and_then(|v| v.as_f64()).unwrap_or(0.0))
}
/// Cluster same-label detections across frames (IoU>=0.3 or centre distance
/// <=0.1). Event confidence = (frames present / total frames) * mean score:
/// a low single-frame score repeated stably becomes a credible event, while
/// one-off noise is voted out. No ground truth: consistency, not accuracy.
pub fn vote_detections(frame_dets: &[Vec<Value>], vote_threshold: f64) -> Vec<Value> {
    struct Cluster { label: String, frames: HashSet<usize>, scores: Vec<f64>,
                     boxes: Vec<[f64; 4]> }
    let total = frame_dets.len().max(1);
    let mut clusters: Vec<Cluster> = Vec::new();
    for (fi, dets) in frame_dets.iter().enumerate() {
        for d in dets {
            let label = d["label"].as_str().unwrap_or("unknown").to_string();
            let bx = det_box(d);
            let score = d["score"].as_f64().unwrap_or(0.0);
            let hit = clusters.iter_mut().find(|c| {
                if c.label != label || c.frames.contains(&fi) { return false; }
                let n = c.boxes.len() as f64;
                let avg = [0, 1, 2, 3].map(|k| c.boxes.iter().map(|b| b[k]).sum::<f64>() / n);
                let dist = ((avg[0] - bx[0]).powi(2) + (avg[1] - bx[1]).powi(2)).sqrt();
                box_iou(&avg, &bx) >= 0.3 || dist <= 0.1
            });
            match hit {
                Some(c) => { c.frames.insert(fi); c.scores.push(score); c.boxes.push(bx); }
                None => clusters.push(Cluster { label, frames: [fi].into_iter().collect(),
                                                scores: vec![score], boxes: vec![bx] }),
            }
        }
    }
    let mut out: Vec<Value> = clusters.into_iter().filter_map(|c| {
        let support = c.frames.len();
        let ratio = support as f64 / total as f64;
        if ratio < vote_threshold { return None; }
        let mean = c.scores.iter().sum::<f64>() / c.scores.len() as f64;
        let n = c.boxes.len() as f64;
        let avg = [0, 1, 2, 3].map(|k| c.boxes.iter().map(|b| b[k]).sum::<f64>() / n);
        Some(json!({"label": c.label, "score": mean,
            "event_confidence": ratio * mean,
            "frames_present": support, "frames_total": total,
            "box_cxcywh_norm": avg}))
    }).collect();
    out.sort_by(|a, b| b["event_confidence"].as_f64()
        .partial_cmp(&a["event_confidence"].as_f64())
        .unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Decode + resize to 640x640 NCHW f32 in [0,1] (DETR-family preprocessing;
/// HF preprocessor for these exports: rescale 1/255, no mean/std norm).
pub fn preprocess(bytes: &[u8], roi: Option<[f64; 4]>, size: u32)
    -> Result<Vec<f32>, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("cannot_judge: decode {e}"))?;
    let img = match roi {
        Some([rx, ry, rw, rh]) => {
            let (w, h) = (img.width() as f64, img.height() as f64);
            img.crop_imm((rx * w) as u32, (ry * h) as u32,
                         ((rw * w) as u32).max(1), ((rh * h) as u32).max(1))
        }
        None => img,
    };
    let s = size as usize;
    let resized = img.resize_exact(size, size, image::imageops::FilterType::Triangle).to_rgb8();
    let mut data = vec![0f32; 3 * s * s];
    for (x, y, px) in resized.enumerate_pixels() {
        let idx = (y as usize) * s + x as usize;
        for c in 0..3 { data[c * s * s + idx] = px[c] as f32 / 255.0; }
    }
    Ok(data)
}

/// Post-process DETR outputs: logits [1,Q,80], boxes [1,Q,4] cxcywh norm.
pub fn postprocess(logits: &[f32], boxes: &[f32], min_score: f64,
                   allow: &[String]) -> Vec<Value> {
    let q = if logits.len() % 80 == 0 { logits.len() / 80 } else { 0 };
    let mut dets = Vec::new();
    for qi in 0..q.min(boxes.len() / 4) {
        let row = &logits[qi * 80..(qi + 1) * 80];
        let (cls, &best) = row.iter().enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or((0, &f32::NEG_INFINITY));
        let score = 1.0 / (1.0 + (-best as f64).exp());
        if score < min_score { continue; }
        let label = COCO_LABELS[cls];
        if !allow.is_empty() && !allow.iter().any(|a| a == label) { continue; }
        let b = &boxes[qi * 4..qi * 4 + 4];
        dets.push(json!({"label":label,"score":score,
            "box_cxcywh_norm":[b[0],b[1],b[2],b[3]]}));
    }
    dets.sort_by(|a, b| b["score"].as_f64().partial_cmp(&a["score"].as_f64())
        .unwrap_or(std::cmp::Ordering::Equal));
    dets
}

#[cfg(feature = "vision-onnx")]
fn run_onnx(model_path: &std::path::Path, input: Vec<f32>, size: u32) -> Result<(Vec<f32>, Vec<f32>), String> {
    use std::sync::OnceLock;
    static ENV: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();
    let env = ENV.get_or_init(|| {
        let dylib = std::env::var("ORT_DYLIB_PATH")
            .map_err(|_| "cannot_judge: ORT_DYLIB_PATH not set".to_string())?;
        ort::init_from(&dylib).map_err(|e| format!("cannot_judge: ort init {e}"))?
            .build().map_err(|e| format!("cannot_judge: ort build {e}"))
    });
    let env = env.as_ref().map_err(|e| e.clone())?;
    let mut session = ort::session::Session::builder(env)
        .map_err(|e| format!("cannot_judge: session builder {e}"))?
        .with_intra_threads(4).map_err(|e| format!("cannot_judge: threads {e}"))?
        .commit_from_file(model_path)
        .map_err(|e| format!("cannot_judge: load model {e}"))?;
    let tensor = ort::value::Tensor::from_array(([1usize, 3, size as usize, size as usize], input))
        .map_err(|e| format!("cannot_judge: tensor {e}"))?;
    let outputs = session.run(ort::inputs![tensor])
        .map_err(|e| format!("cannot_judge: inference {e}"))?;
    // Identify logits vs boxes by last dimension (80 vs 4).
    let mut logits = Vec::new(); let mut boxes = Vec::new();
    for (_, v) in outputs.iter() {
        let (shape, data) = v.try_extract_tensor::<f32>()
            .map_err(|e| format!("cannot_judge: extract {e}"))?;
        match shape.last().copied() {
            Some(80) => logits = data.to_vec(),
            Some(4) => boxes = data.to_vec(),
            _ => {}
        }
    }
    if logits.is_empty() || boxes.is_empty() {
        return Err("cannot_judge: unexpected model outputs".into());
    }
    Ok((logits, boxes))
}
#[cfg(not(feature = "vision-onnx"))]
fn run_onnx(_p: &std::path::Path, _i: Vec<f32>, _s: u32) -> Result<(Vec<f32>, Vec<f32>), String> {
    Err("cannot_judge: binary built without vision-onnx feature".into())
}

fn model_file(id: &str) -> Result<(std::path::PathBuf, &'static str), String> {
    let dir = std::env::var("EDGE_VISION_MODEL_DIR").unwrap_or_else(|_| {
        format!("{}/.local/share/geosecure-vision/models",
                std::env::var("HOME").unwrap_or_default())
    });
    let (file, sha) = match id {
        "dfine-nano-coco" => ("dfine-nano-coco.onnx", DFINE_SHA256),
        "rtdetrv2-r18vd-coco" => ("rtdetrv2-r18vd-coco.onnx", RTDETR_SHA256),
        _ => return Err(format!("cannot_judge: unknown model {id}")),
    };
    Ok((std::path::PathBuf::from(dir).join(file), sha))
}

pub async fn detect_api(Json(i): Json<DetectInput>) -> impl IntoResponse {
    let fail = |e: String| (StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({"status":"cannot_judge","error":e}))).into_response();
    let public_url = i.image_url.is_some();
    // Calibrated defaults (docs/BENCHMARK.md 2027-01-03): public live
    // snapshots default to the larger RT-DETRv2 model and min_score 0.30
    // (scene scores cluster low); uploaded snapshots keep D-FINE/0.50.
    let model_id = i.model.clone().unwrap_or_else(||
        if public_url { "rtdetrv2-r18vd-coco".into() } else { "dfine-nano-coco".into() });
    let min_score = i.min_score.unwrap_or(if public_url { 0.30 } else { 0.50 });
    let input_size = i.input_size.unwrap_or(640);
    if !matches!(input_size, 640 | 960) {
        return fail("cannot_judge: input_size must be 640 or 960".into());
    }
    let vote_threshold = i.vote_threshold.unwrap_or(0.5);
    if !(0.0..=1.0).contains(&vote_threshold) {
        return fail("cannot_judge: vote_threshold must be 0-1".into());
    }
    let camera = i.camera.clone().unwrap_or_else(|| "snapshot".into());
    let (roi, roi_source) = match roi_for(&camera, i.roi) {
        Ok(v) => v, Err(e) => return fail(e) };
    let (path, sha) = match model_file(&model_id) { Ok(v) => v, Err(e) => return fail(e) };
    if !path.exists() {
        return fail(format!("cannot_judge: model file missing at {} (run scripts/fetch_vision_models.sh)", path.display()));
    }
    match std::fs::read(&path) {
        Ok(bytes) => {
            let actual = geotrust::sha256_hex(&bytes);
            if actual != sha {
                return fail(format!("cannot_judge: model sha256 mismatch (expected {sha}, got {actual}); refusing to load"));
            }
        }
        Err(e) => return fail(format!("cannot_judge: read model {e}")),
    }
    let frames_bytes = match fetch_frames(&i).await { Ok(b) => b, Err(e) => return fail(e) };
    let frames_total = frames_bytes.len();
    let started = std::time::Instant::now();
    let mut frame_dets: Vec<Vec<Value>> = Vec::new();
    let mut frame_latency: Vec<f64> = Vec::new();
    for bytes in &frames_bytes {
        if let Some(t) = cpu_temp_c() {
            if t >= 85.0 {
                return fail(format!("temperature_guard: cpu {t:.0}C >= 85C, inference refused (retry later)"));
            }
        }
        let input = match preprocess(bytes, roi, input_size) {
            Ok(v) => v, Err(e) => return fail(e) };
        let fstarted = std::time::Instant::now();
        let p = path.clone();
        let (logits, boxes) = match tokio::task::spawn_blocking(
            move || run_onnx(&p, input, input_size)).await {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => return fail(e),
            Err(e) => return fail(format!("cannot_judge: inference task {e}")),
        };
        frame_latency.push(fstarted.elapsed().as_secs_f64() * 1000.0);
        let dets = postprocess(&logits, &boxes, min_score, &i.label_allowlist)
            .iter().map(|d| map_box_to_original(d, roi)).collect();
        frame_dets.push(dets);
    }
    let latency_ms = started.elapsed().as_secs_f64() * 1000.0;
    let voted = vote_detections(&frame_dets, vote_threshold);
    let mut events = Vec::new();
    for d in &voted {
        let conf = if frames_total > 1 { d["event_confidence"].as_f64() }
                   else { d["score"].as_f64() };
        let n = NormInput {
            source: "onnx_snapshot",
            raw_id: format!("{}:{}:{}", camera, d["label"].as_str().unwrap_or("?"), now_iso()),
            msg_type: "Alert",
            label: d["label"].as_str().unwrap_or("unknown").to_string(),
            confidence: conf,
            camera: camera.clone(), zones: vec![], sent: now_iso(),
        };
        let out = normalize(&n, &chain_head());
        chain_append(&out);
        events.push(out);
    }
    Json(json!({"status":"ok","model":model_id,"min_score":min_score,
        "input_size":input_size,"roi":roi,"roi_source":roi_source,
        "frames":frames_total,"vote_threshold":vote_threshold,
        "latency_ms":latency_ms,"frame_latency_ms":frame_latency,
        "source": i.image_url.clone().map(|u| json!({"kind":"public_snapshot_url","url":u}))
            .unwrap_or_else(|| json!({"kind":"uploaded_snapshot"})),
        "detections":voted,"voted_detections":voted,
        "frame_detections":frame_dets,"events":events,"image_stored":false,
        "human_approval_required":true,
        "note_zh":"快照判讀 metadata only；影像未落地；多幀投票為一致性非準確率；偵測不等淹水/安全判定，場景精度未驗證前 cannot_judge",
        "note_en":"Snapshot metadata only; image not stored; multi-frame voting measures consistency, not accuracy; detection is not a flood/safety verdict; scene accuracy cannot_judge until case-set validation"})).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn payload(extra: Value) -> Value {
        let mut after = json!({"id":"1700000000.123-cam1","camera":"underpass1","label":"car",
            "top_score":0.91,"false_positive":false,"entered_zones":["flood_zone"],
            "current_zones":["flood_zone"],"start_time":1700000000.0});
        if let (Some(a), Some(e)) = (after.as_object_mut(), extra.as_object()) {
            for (k, v) in e { a.insert(k.clone(), v.clone()); }
        }
        json!({"type":"new","before":null,"after":after})
    }
    #[test]
    fn frigate_normalizes_and_drops_pii() {
        let p = payload(json!({"sub_label":"Example Person","recognized_license_plate":"ABC-1234",
            "attributes":{"face":{"name":"Example Person"}}}));
        let out = frigate_normalize(&p, &FrigateCfg::default()).unwrap();
        assert_eq!(out["status"], "normalized");
        let s = serde_json::to_string(&out).unwrap();
        assert!(!s.contains("Example Person") && !s.contains("ABC-1234"), "PII leaked: {s}");
        assert_eq!(out["result"]["event"]["severity"], "Moderate");
        assert_eq!(out["result"]["event"]["human_approved"], false);
        // audit chain verifies with the existing integrity checker semantics
        let rec = &out["result"]["audit"];
        let expect = geotrust::sha256_hex(format!("{}{}",
            rec["prev_hash"].as_str().unwrap(),
            serde_json::to_string(&rec["payload"]).unwrap()).as_bytes());
        assert_eq!(expect, rec["hash"].as_str().unwrap());
    }
    #[test]
    fn frigate_filters_and_dedup() {
        let fp = payload(json!({"false_positive":true}));
        assert_eq!(frigate_normalize(&fp, &FrigateCfg::default()).unwrap()["status"], "filtered");
        let low = payload(json!({"top_score":0.2}));
        assert_eq!(frigate_normalize(&low, &FrigateCfg::default()).unwrap()["status"], "filtered");
        let cfg = FrigateCfg { min_score: None, label_allowlist: vec!["person".into()], zone_allowlist: vec![] };
        assert_eq!(frigate_normalize(&payload(json!({})), &cfg).unwrap()["status"], "filtered");
        let p = payload(json!({"id":"dedup-test-id-1"}));
        assert_eq!(frigate_normalize(&p, &FrigateCfg::default()).unwrap()["status"], "normalized");
        assert_eq!(frigate_normalize(&p, &FrigateCfg::default()).unwrap()["status"], "duplicate");
    }
    #[test]
    fn synthetic_benchmark_1000_events() {
        // Synthetic injection benchmark: 1000 Frigate-format events with PII
        // fields; assert normalization + PII drop + chain linkage.
        let started = std::time::Instant::now();
        let mut normalized = 0;
        for i in 0..1000 {
            let p = payload(json!({"id":format!("bench-{i}"),"sub_label":"Bench Person",
                "recognized_license_plate":"XYZ-9999"}));
            let out = frigate_normalize(&p, &FrigateCfg::default()).unwrap();
            assert_eq!(out["status"], "normalized");
            let s = serde_json::to_string(&out).unwrap();
            assert!(!s.contains("Bench Person") && !s.contains("XYZ-9999"));
            normalized += 1;
        }
        println!("synthetic frigate benchmark: {normalized}/1000 normalized in {:?}",
                 started.elapsed());
        assert_eq!(normalized, 1000);
    }
    #[test]
    fn postprocess_sigmoid_and_allowlist() {
        let mut logits = vec![-10f32; 2 * 80];
        logits[0] = 4.0;          // person ~0.982
        logits[80 + 2] = 2.0;     // car ~0.881
        let boxes = vec![0.5, 0.5, 0.2, 0.4, 0.3, 0.6, 0.3, 0.2];
        let dets = postprocess(&logits, &boxes, 0.5, &[]);
        assert_eq!(dets.len(), 2);
        assert_eq!(dets[0]["label"], "person");
        let only_car = postprocess(&logits, &boxes, 0.5, &["car".to_string()]);
        assert_eq!(only_car.len(), 1);
        assert!(postprocess(&logits, &boxes, 0.99, &[]).is_empty());
    }
    #[test]
    fn b64_roundtrip() {
        assert_eq!(b64_decode("aGVsbG8=").unwrap(), b"hello");
        assert!(b64_decode("!!!").is_err());
    }
    #[test]
    fn roi_validation_and_mapping() {
        assert!(validate_roi([0.1, 0.2, 0.8, 0.7]).is_ok());
        assert!(validate_roi([0.5, 0.5, 0.8, 0.7]).is_err());
        assert!(validate_roi([-0.1, 0.0, 0.5, 0.5]).is_err());
        let d = json!({"label":"car","score":0.4,"box_cxcywh_norm":[0.5,0.5,0.2,0.4]});
        let m = map_box_to_original(&d, Some([0.1, 0.2, 0.8, 0.6]));
        let b = m["box_cxcywh_norm"].as_array().unwrap();
        assert!((b[0].as_f64().unwrap() - 0.5).abs() < 1e-9);
        assert!((b[1].as_f64().unwrap() - 0.5).abs() < 1e-9);
        assert!((b[2].as_f64().unwrap() - 0.16).abs() < 1e-9);
        assert!(preset_roi("民雄牛稠溪橋(固定鏡頭)").is_some());
        assert!(preset_roi("unknown-cam").is_none());
    }
    #[test]
    fn multi_frame_voting() {
        let det = |label: &str, score: f64, cx: f64| json!({"label":label,"score":score,
            "box_cxcywh_norm":[cx,0.5,0.2,0.3]});
        let frames = vec![
            vec![det("car", 0.35, 0.50), det("bird", 0.9, 0.1)],
            vec![det("car", 0.40, 0.52)],
            vec![det("car", 0.30, 0.49), det("person", 0.8, 0.8)],
        ];
        let voted = vote_detections(&frames, 0.5);
        assert_eq!(voted.len(), 1, "one-off detections voted out: {voted:?}");
        assert_eq!(voted[0]["label"], "car");
        assert_eq!(voted[0]["frames_present"], 3);
        let ec = voted[0]["event_confidence"].as_f64().unwrap();
        assert!((ec - 0.35).abs() < 0.01, "event confidence {ec}");
        assert_eq!(vote_detections(&frames, 0.3).len(), 3);
    }
}
