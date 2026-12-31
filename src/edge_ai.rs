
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
