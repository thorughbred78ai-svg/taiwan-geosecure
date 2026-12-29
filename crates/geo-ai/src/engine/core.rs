use crate::domains::flood::FloodClassifier;
use crate::engine::analysis::{build_analysis_report, AnalysisReport};
use crate::engine::classifier::DomainRuleResult;
use crate::engine::detection::detect_domains;
use crate::engine::registry::{DomainRegistry, RegistryError};
use crate::engine::DomainClassifier;
use crate::models::GeoAIRequest;

pub struct GeoAIEngine {
    registry: DomainRegistry,
}

impl GeoAIEngine {
    /// 建立預設 GeoAI 引擎
    pub fn new() -> Result<Self, RegistryError> {
        let mut registry = DomainRegistry::new();

        registry.register(FloodClassifier)?;

        Ok(Self { registry })
    }

    /// 註冊額外的領域分類器
    pub fn register_classifier<C>(&mut self, classifier: C) -> Result<(), RegistryError>
    where
        C: DomainClassifier + 'static,
    {
        self.registry.register(classifier)
    }

    /// 執行既有分類分析，維持舊 API 相容
    pub fn analyze(&self, request: &GeoAIRequest) -> Vec<DomainRuleResult> {
        self.registry.classify(request)
    }

    /// 執行候選領域偵測及實際分類，產生完整分析報告
    pub fn analyze_report(&self, request: &GeoAIRequest) -> AnalysisReport {
        let candidate_domains = detect_domains(request);

        let classified_domains = self.registry.classify(request);

        build_analysis_report(candidate_domains, classified_domains)
    }

    /// 取得目前已註冊的分類器數量
    pub fn registered_count(&self) -> usize {
        self.registry.registered_count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domains::DomainId;
    use crate::models::RiskLevel;

    fn request(description: &str) -> GeoAIRequest {
        GeoAIRequest {
            event_id: None,
            event_type: "災害事件".into(),
            description: description.into(),
            latitude: None,
            longitude: None,
            source: None,
        }
    }

    #[test]
    fn creates_engine_with_flood_classifier() {
        let engine = GeoAIEngine::new().unwrap();
        assert_eq!(engine.registered_count(), 1);
    }

    #[test]
    fn analyzes_critical_flood() {
        let engine = GeoAIEngine::new().unwrap();
        let results = engine.analyze(&request("目前發生嚴重淹水"));

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].domain, DomainId::Flood);
        assert!(matches!(results[0].risk_level, RiskLevel::Critical));
    }

    #[test]
    fn returns_empty_for_unrelated_event() {
        let engine = GeoAIEngine::new().unwrap();
        let results = engine.analyze(&request("今日天氣晴朗"));

        assert!(results.is_empty());
    }

    #[test]
    fn supports_custom_classifier_registration() {
        let mut engine = GeoAIEngine::new().unwrap();
        let result = engine.register_classifier(FloodClassifier);

        assert!(result.is_err());
        assert_eq!(engine.registered_count(), 1);
    }

    #[test]
    fn report_contains_flood_candidate_and_classification() {
        let engine = GeoAIEngine::new().unwrap();
        let report = engine.analyze_report(&request("目前發生嚴重淹水"));

        assert!(report
            .candidate_domains
            .iter()
            .any(|item| item.domain == DomainId::Flood));

        assert!(report
            .classified_domains
            .iter()
            .any(|item| item.domain == DomainId::Flood));
    }
}
