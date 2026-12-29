use crate::domains::DomainId;
use crate::models::{GeoAIRequest, RiskLevel};

#[derive(Debug, Clone)]
pub struct DomainRuleResult {
    pub domain: DomainId,
    pub risk_level: RiskLevel,
    pub classification: String,
    pub reasoning: String,
    pub confidence: f32,
}

pub trait DomainClassifier: Send + Sync {
    fn domain(&self) -> DomainId;

    fn classify(&self, request: &GeoAIRequest) -> Option<DomainRuleResult>;
}
