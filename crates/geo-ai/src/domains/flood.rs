use crate::domains::DomainId;
use crate::engine::classifier::{DomainClassifier, DomainRuleResult};
use crate::engine::rules;
use crate::models::GeoAIRequest;

#[derive(Debug, Default)]
pub struct FloodClassifier;

impl DomainClassifier for FloodClassifier {
    fn domain(&self) -> DomainId {
        DomainId::Flood
    }

    fn classify(&self, request: &GeoAIRequest) -> Option<DomainRuleResult> {
        let result = rules::classify(request)?;

        Some(DomainRuleResult {
            domain: DomainId::Flood,
            risk_level: result.risk_level,
            classification: result.classification,
            reasoning: result.reasoning,
            confidence: result.confidence,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RiskLevel;

    #[test]
    fn classifies_flood_event() {
        let classifier = FloodClassifier;

        let request = GeoAIRequest {
            event_id: None,
            event_type: "水災".into(),
            description: "目前發生嚴重淹水".into(),
            latitude: None,
            longitude: None,
            source: None,
        };

        let result = classifier.classify(&request).unwrap();

        assert_eq!(result.domain, DomainId::Flood);
        assert!(matches!(result.risk_level, RiskLevel::Critical));
    }

    #[test]
    fn ignores_unrelated_event() {
        let classifier = FloodClassifier;

        let request = GeoAIRequest {
            event_id: None,
            event_type: "一般資訊".into(),
            description: "今日天氣晴朗".into(),
            latitude: None,
            longitude: None,
            source: None,
        };

        assert!(classifier.classify(&request).is_none());
    }
}
