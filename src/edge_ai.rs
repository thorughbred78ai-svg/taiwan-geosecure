
// AI+IoT edge decision helper (caller-supplied sensor readings).
// Concept reference: international MIT edge-AI examples (local inference,
// sensing, offline decision, quantized models); original code, no model
// weights. Deterministic threshold decision; local qwen default is
// qwen3.5:0.8b think:false per hh-spec-v3, cloud never for confidential.
use axum::{http::StatusCode,response::{IntoResponse,Json}};
use serde::Deserialize;
#[derive(Deserialize)] pub struct Reading{pub sensor:String,pub value:Option<f64>,pub warn_above:Option<f64>,pub critical_above:Option<f64>,#[serde(default)]pub unit:Option<String>}
#[derive(Deserialize)] pub struct Input{pub readings:Vec<Reading>,#[serde(default)]pub online:Option<bool>,#[serde(default)]pub confidential:bool}
pub fn compute(i:&Input)->Result<serde_json::Value,String>{
 if i.readings.is_empty(){return Err("cannot_judge: readings required".into())}
 let mut out=vec![]; let mut worst="normal";
 for r in &i.readings{
  let status=match (r.value,r.warn_above,r.critical_above){(Some(v),Some(w),Some(c)) if v>=c=>"critical",(Some(v),Some(w),_) if v>=w=>"warning",(Some(_),Some(_),_)=>"normal",_=>"cannot_judge"};
  if status=="critical"||(status=="warning"&&worst!="critical"){worst=status}
  out.push(serde_json::json!({"sensor":r.sensor,"value":r.value,"unit":r.unit,"status":status}));}
 Ok(serde_json::json!({"decision":worst,"readings":out,"mode":if i.online==Some(true){"online_edge"}else{"offline_edge"},"local_model":"qwen3.5:0.8b","think":false,"cloud_escalation":if i.confidential{"never_confidential"}else{"only_low_confidence_non_confidential"},"note_zh":"邊緣本機決策，缺值 cannot_judge 不代表安全；機密永不升級雲端","note_en":"Edge-local decision; missing values are cannot_judge, not safe; confidential data never escalates to cloud"}))}
pub async fn api(Json(i):Json<Input>)->impl IntoResponse{match compute(&i){Ok(v)=>Json(v).into_response(),Err(e)=>(StatusCode::UNPROCESSABLE_ENTITY,Json(serde_json::json!({"status":"cannot_judge","error":e}))).into_response()}}
#[cfg(test)] mod tests{use super::*;#[test] fn t(){let v=compute(&Input{readings:vec![Reading{sensor:"level".into(),value:Some(3.0),warn_above:Some(2.0),critical_above:Some(2.5),unit:Some("m".into())}],online:Some(false),confidential:true}).unwrap();assert_eq!(v["decision"],"critical");assert_eq!(v["cloud_escalation"],"never_confidential");}}

// ---- Sensor anomaly detection (statistical rules, edge-local) ----
// z-score spike, rate-of-change, stuck-value. Missing/short series are
// cannot_judge, never "normal". Optional local qwen3.5:0.8b explanation is
// requested by the caller via /api/ai/task; this endpoint is deterministic.
#[derive(Deserialize)]
pub struct AnomalyInput {
    pub sensor: String,
    pub series: Vec<Option<f64>>,
    #[serde(default)] pub z_threshold: Option<f64>,
    #[serde(default)] pub rate_threshold: Option<f64>,
    #[serde(default)] pub stuck_window: Option<usize>,
}
pub fn detect_anomaly(i: &AnomalyInput) -> serde_json::Value {
    let vals: Vec<f64> = i.series.iter().filter_map(|v| *v).collect();
    let missing = i.series.len() - vals.len();
    if vals.len() < 5 {
        return serde_json::json!({"sensor":i.sensor,"status":"cannot_judge",
            "reason":"fewer than 5 valid readings","valid":vals.len(),"missing":missing,
            "note":"cannot_judge never means safe"});
    }
    let n = vals.len() as f64;
    let mean = vals.iter().sum::<f64>() / n;
    let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    let sd = var.sqrt();
    let z_thr = i.z_threshold.unwrap_or(3.0);
    let rate_thr = i.rate_threshold.unwrap_or(f64::INFINITY);
    let stuck_w = i.stuck_window.unwrap_or(5).max(2);
    // Robust z-score (median/MAD): a single spike inflates mean/sd and can
    // mask itself under the classic z-score.
    let mut sorted = vals.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = sorted[sorted.len() / 2];
    let mut devs: Vec<f64> = vals.iter().map(|v| (v - median).abs()).collect();
    devs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mad = devs[devs.len() / 2];
    let mut flags = vec![];
    for (idx, v) in vals.iter().enumerate() {
        let rz = if mad > 0.0 { 0.6745 * (v - median) / mad } else { 0.0 };
        if mad > 0.0 && rz.abs() >= z_thr {
            flags.push(serde_json::json!({"index":idx,"value":v,"kind":"robust_z_spike","robust_z":rz}));
        }
        if idx > 0 && (v - vals[idx - 1]).abs() >= rate_thr {
            flags.push(serde_json::json!({"index":idx,"value":v,"kind":"rate_of_change","delta":v-vals[idx-1]}));
        }
    }
    if vals.len() >= stuck_w {
        let tail = &vals[vals.len() - stuck_w..];
        if tail.iter().all(|v| *v == tail[0]) {
            flags.push(serde_json::json!({"index":vals.len()-1,"value":tail[0],"kind":"stuck_value","window":stuck_w}));
        }
    }
    serde_json::json!({"sensor":i.sensor,
        "status": if flags.is_empty() {"normal"} else {"anomaly"},
        "flags":flags,"valid":vals.len(),"missing":missing,"mean":mean,"sd":sd,
        "method":"z-score + rate-of-change + stuck-value (statistical rules, edge-local)",
        "local_model":"qwen3.5:0.8b (optional explanation via /api/ai/task)",
        "note":"missing values excluded and counted; cannot_judge never means safe"})
}
pub async fn anomaly_api(Json(i): Json<AnomalyInput>) -> impl IntoResponse {
    Json(detect_anomaly(&i)).into_response()
}

// ---- Sensor data integrity: hash-chain verification (GeoTrust SHA-256) ----
// Each record: {"payload": <any JSON>, "prev_hash": hex, "hash": hex}
// where hash = sha256(prev_hash + canonical_json(payload)).
#[derive(Deserialize)]
pub struct ChainInput { pub records: Vec<ChainRecord> }
#[derive(Deserialize)]
pub struct ChainRecord {
    pub payload: serde_json::Value,
    #[serde(default)] pub prev_hash: String,
    pub hash: String,
}
pub fn verify_chain(i: &ChainInput) -> serde_json::Value {
    if i.records.is_empty() {
        return serde_json::json!({"status":"cannot_judge","reason":"no records"});
    }
    let mut prev = String::new();
    for (idx, r) in i.records.iter().enumerate() {
        if idx > 0 && r.prev_hash != prev {
            return serde_json::json!({"status":"broken","index":idx,"reason":"prev_hash mismatch"});
        }
        let canonical = serde_json::to_string(&r.payload).unwrap_or_default();
        let expect = geotrust::sha256_hex(format!("{}{}", r.prev_hash, canonical).as_bytes());
        if expect != r.hash {
            return serde_json::json!({"status":"broken","index":idx,"reason":"hash mismatch (tampered or wrong canonical form)"});
        }
        prev = r.hash.clone();
    }
    serde_json::json!({"status":"verified","records":i.records.len(),"head_hash":prev,
        "method":"sha256(prev_hash + canonical_json(payload)) via GeoTrust"})
}
pub async fn integrity_api(Json(i): Json<ChainInput>) -> impl IntoResponse {
    Json(verify_chain(&i)).into_response()
}

#[cfg(test)]
mod anomaly_tests {
    use super::*;
    fn series(v: Vec<Option<f64>>) -> AnomalyInput {
        AnomalyInput { sensor: "level".into(), series: v, z_threshold: None, rate_threshold: Some(2.0), stuck_window: Some(4) }
    }
    #[test]
    fn spike_and_stuck_detected() {
        let mut v: Vec<Option<f64>> = (0..20).map(|i| Some(1.0 + (i % 3) as f64 * 0.01)).collect();
        v.push(Some(9.0));
        assert_eq!(detect_anomaly(&series(v))["status"], "anomaly");
        let stuck: Vec<Option<f64>> = vec![Some(1.0), Some(1.1), Some(1.2), Some(2.0), Some(2.0), Some(2.0), Some(2.0)];
        assert_eq!(detect_anomaly(&series(stuck))["status"], "anomaly");
    }
    #[test]
    fn short_series_cannot_judge() {
        assert_eq!(detect_anomaly(&series(vec![Some(1.0), None, Some(1.1)]))["status"], "cannot_judge");
    }
    #[test]
    fn synthetic_benchmark() {
        // Synthetic benchmark: 100 normal series + 100 with injected spike.
        // Deterministic pseudo-random via LCG; honest synthetic limits apply.
        let mut seed = 42u64;
        let mut rnd = move || { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1); (seed >> 33) as f64 / 2147483648.0 };
        let (mut tp, mut fp) = (0, 0);
        for _ in 0..100 {
            let v: Vec<Option<f64>> = (0..30).map(|_| Some(10.0 + rnd() * 0.2)).collect();
            if detect_anomaly(&series(v))["status"] == "anomaly" { fp += 1; }
        }
        for _ in 0..100 {
            let mut v: Vec<Option<f64>> = (0..30).map(|_| Some(10.0 + rnd() * 0.2)).collect();
            v[15] = Some(15.0);
            if detect_anomaly(&series(v))["status"] == "anomaly" { tp += 1; }
        }
        println!("synthetic benchmark: detection {tp}/100, false positives {fp}/100");
        assert!(tp >= 95 && fp <= 5, "tp={tp} fp={fp}");
    }
    #[test]
    fn chain_verify_and_tamper() {
        let p1 = serde_json::json!({"sensor":"level","value":1.2});
        let h1 = geotrust::sha256_hex(format!("{}{}", "", serde_json::to_string(&p1).unwrap()).as_bytes());
        let p2 = serde_json::json!({"sensor":"level","value":1.3});
        let h2 = geotrust::sha256_hex(format!("{}{}", h1, serde_json::to_string(&p2).unwrap()).as_bytes());
        let ok = ChainInput { records: vec![
            ChainRecord { payload: p1.clone(), prev_hash: String::new(), hash: h1.clone() },
            ChainRecord { payload: p2.clone(), prev_hash: h1.clone(), hash: h2 }] };
        assert_eq!(verify_chain(&ok)["status"], "verified");
        let bad = ChainInput { records: vec![
            ChainRecord { payload: serde_json::json!({"sensor":"level","value":9.9}), prev_hash: String::new(), hash: h1 }] };
        assert_eq!(verify_chain(&bad)["status"], "broken");
    }
}
