use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoAIRequest {
    /// 上游事件識別碼；沒有可靠識別碼時保持 None。
    pub event_id: Option<String>,
    pub event_type: String,
    pub description: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoAIResult {
    pub risk_level: RiskLevel,
    pub classification: String,
    pub reasoning: String,
    pub confidence: f32,
    pub model: String,
}
