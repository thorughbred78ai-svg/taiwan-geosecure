use crate::domains::DomainId;
use crate::engine::classifier::{DomainClassifier, DomainRuleResult};
use crate::models::GeoAIRequest;

#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("領域分類器已經註冊：{0:?}")]
    DuplicateDomain(DomainId),
}

#[derive(Default)]
pub struct DomainRegistry {
    classifiers: Vec<Box<dyn DomainClassifier>>,
}

impl DomainRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<C>(&mut self, classifier: C) -> Result<(), RegistryError>
    where
        C: DomainClassifier + 'static,
    {
        let domain = classifier.domain();

        if self.classifiers.iter().any(|item| item.domain() == domain) {
            return Err(RegistryError::DuplicateDomain(domain));
        }

        self.classifiers.push(Box::new(classifier));
        Ok(())
    }

    pub fn classify(&self, request: &GeoAIRequest) -> Vec<DomainRuleResult> {
        self.classifiers
            .iter()
            .filter_map(|classifier| {
                let expected_domain = classifier.domain();
                let result = classifier.classify(request)?;

                // 分類器不得回傳其他領域的結果
                if result.domain != expected_domain {
                    return None;
                }

                Some(result)
            })
            .collect()
    }

    pub fn registered_count(&self) -> usize {
        self.classifiers.len()
    }

    pub fn registered_domains(&self) -> Vec<DomainId> {
        self.classifiers
            .iter()
            .map(|classifier| classifier.domain())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domains::flood::FloodClassifier;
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
    fn registers_flood_classifier() {
        let mut registry = DomainRegistry::new();

        registry.register(FloodClassifier).unwrap();

        assert_eq!(registry.registered_count(), 1);
        assert_eq!(registry.registered_domains(), vec![DomainId::Flood]);
    }

    #[test]
    fn rejects_duplicate_domain() {
        let mut registry = DomainRegistry::new();

        registry.register(FloodClassifier).unwrap();

        let result = registry.register(FloodClassifier);

        assert!(matches!(
            result,
            Err(RegistryError::DuplicateDomain(DomainId::Flood))
        ));
    }

    #[test]
    fn dispatches_flood_event() {
        let mut registry = DomainRegistry::new();
        registry.register(FloodClassifier).unwrap();

        let results = registry.classify(&request("目前發生嚴重淹水"));

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].domain, DomainId::Flood);
        assert!(matches!(results[0].risk_level, RiskLevel::Critical));
    }

    struct MismatchedDomainClassifier;

    impl DomainClassifier for MismatchedDomainClassifier {
        fn domain(&self) -> DomainId {
            DomainId::Flood
        }

        fn classify(&self, _request: &GeoAIRequest) -> Option<DomainRuleResult> {
            Some(DomainRuleResult {
                domain: DomainId::Energy,
                risk_level: RiskLevel::Critical,
                classification: "錯置領域測試".into(),
                reasoning: "刻意回傳錯誤領域".into(),
                confidence: 0.99,
            })
        }
    }

    #[test]
    fn rejects_mismatched_domain_result() {
        let mut registry = DomainRegistry::new();

        registry.register(MismatchedDomainClassifier).unwrap();

        let results = registry.classify(&request("測試事件"));

        assert!(
            results.is_empty(),
            "Registry 不應接受與註冊領域不一致的結果"
        );
    }

    #[test]
    fn returns_empty_for_unrelated_event() {
        let mut registry = DomainRegistry::new();
        registry.register(FloodClassifier).unwrap();

        let results = registry.classify(&request("今日天氣晴朗"));

        assert!(results.is_empty());
    }
}
