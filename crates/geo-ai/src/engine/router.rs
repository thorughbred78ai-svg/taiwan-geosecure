use crate::engine::analysis::AnalysisReport;
use crate::engine::confidence::{assess_confidence, ConfidenceLevel};
use crate::models::RiskLevel;

/// GeoAI 分析後的複核路由
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewRoute {
    /// Rust 規則已足以處理
    RustOnly,

    /// 交由本機輕量模型複核
    LocalQwen,

    /// 交由雲端模型進階複核
    GroqCloud,
}

/// Router 設定
#[derive(Debug, Clone)]
pub struct RouterConfig {
    /// 需要 Groq 複核的候選領域數量門檻
    pub complex_domain_threshold: usize,

    /// 本機模型適用的最低信心值
    pub local_confidence_threshold: f32,
}

impl Default for RouterConfig {
    fn default() -> Self {
        Self {
            complex_domain_threshold: 4,
            local_confidence_threshold: 0.4,
        }
    }
}

/// GeoAI Review Router
pub struct ReviewRouter {
    config: RouterConfig,
}

impl ReviewRouter {
    pub fn new(config: RouterConfig) -> Self {
        Self { config }
    }

    /// 依據 Rust 分析結果及結構化信心評估決定 AI 複核路徑
    pub fn route(&self, report: &AnalysisReport) -> ReviewRoute {
        let risk = &report.risk_decision.overall_risk;

        // 重大風險由 Rust 優先處理，不等待 AI
        if matches!(risk, RiskLevel::High | RiskLevel::Critical) {
            return ReviewRoute::RustOnly;
        }

        // 沒有需要複核的情況
        if !report.requires_ai_review {
            return ReviewRoute::RustOnly;
        }

        let assessment = assess_confidence(report);

        // 沒有有效信心值，或分類品質不足，先交由本機模型
        let minimum_confidence = match assessment.minimum_confidence {
            Some(value) => value,
            None => return ReviewRoute::LocalQwen,
        };

        if assessment.has_invalid_confidence
            || assessment.has_unclassified_domains
            || minimum_confidence < self.config.local_confidence_threshold
        {
            return ReviewRoute::LocalQwen;
        }

        // 只有分類覆蓋完整且信心有效的複雜事件才升級 Groq
        let is_complex_event = assessment.candidate_count >= self.config.complex_domain_threshold;

        let has_complete_coverage = assessment.candidate_count > 0
            && assessment.classified_count == assessment.candidate_count
            && !assessment.has_unclassified_domains;

        let has_sufficient_confidence = matches!(
            assessment.level,
            ConfidenceLevel::High | ConfidenceLevel::Moderate
        );

        if is_complex_event && has_complete_coverage && has_sufficient_confidence {
            return ReviewRoute::GroqCloud;
        }

        // 其餘需要複核的情況使用本機模型
        ReviewRoute::LocalQwen
    }
}

impl Default for ReviewRouter {
    fn default() -> Self {
        Self::new(RouterConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domains::DomainId;
    use crate::engine::analysis::build_analysis_report;
    use crate::engine::classifier::DomainRuleResult;
    use crate::engine::detection::DomainCandidate;

    fn make_report(risk: RiskLevel, confidence: f32, requires_review: bool) -> AnalysisReport {
        let candidates = vec![DomainCandidate {
            domain: DomainId::Flood,
            matched_keywords: vec!["淹水".to_string()],
        }];

        let results = vec![DomainRuleResult {
            domain: DomainId::Flood,
            risk_level: risk,
            classification: "測試分類".to_string(),
            reasoning: "Router 測試".to_string(),
            confidence,
        }];

        let mut report = build_analysis_report(candidates, results);
        report.requires_ai_review = requires_review;
        report
    }

    fn make_multi_domain_report() -> AnalysisReport {
        let domains = vec![
            DomainId::Flood,
            DomainId::Traffic,
            DomainId::Energy,
            DomainId::Environment,
        ];

        let candidates = domains
            .iter()
            .map(|domain| DomainCandidate {
                domain: *domain,
                matched_keywords: vec!["測試".to_string()],
            })
            .collect();

        let results = domains
            .into_iter()
            .map(|domain| DomainRuleResult {
                domain,
                risk_level: RiskLevel::Medium,
                classification: "測試分類".to_string(),
                reasoning: "跨領域測試".to_string(),
                confidence: 0.8,
            })
            .collect();

        let mut report = build_analysis_report(candidates, results);
        report.requires_ai_review = true;
        report
    }

    #[test]
    fn high_risk_uses_rust_only() {
        let router = ReviewRouter::default();
        let report = make_report(RiskLevel::High, 0.9, true);

        assert_eq!(router.route(&report), ReviewRoute::RustOnly);
    }

    #[test]
    fn critical_risk_uses_rust_only() {
        let router = ReviewRouter::default();
        let report = make_report(RiskLevel::Critical, 0.3, true);

        assert_eq!(router.route(&report), ReviewRoute::RustOnly);
    }

    #[test]
    fn low_confidence_uses_local_qwen() {
        let router = ReviewRouter::default();
        let report = make_report(RiskLevel::Medium, 0.3, true);

        assert_eq!(router.route(&report), ReviewRoute::LocalQwen);
    }

    #[test]
    fn no_review_uses_rust_only() {
        let router = ReviewRouter::default();
        let report = make_report(RiskLevel::Low, 0.9, false);

        assert_eq!(router.route(&report), ReviewRoute::RustOnly);
    }

    #[test]
    fn complete_complex_multi_domain_event_uses_groq() {
        let router = ReviewRouter::default();
        let report = make_multi_domain_report();

        assert_eq!(router.route(&report), ReviewRoute::GroqCloud);
    }

    #[test]
    fn incomplete_complex_multi_domain_event_uses_local_qwen() {
        let router = ReviewRouter::default();

        let candidates = vec![
            DomainId::Flood,
            DomainId::Traffic,
            DomainId::Energy,
            DomainId::Environment,
        ]
        .into_iter()
        .map(|domain| DomainCandidate {
            domain,
            matched_keywords: vec!["測試".to_string()],
        })
        .collect();

        let results = vec![DomainRuleResult {
            domain: DomainId::Flood,
            risk_level: RiskLevel::Medium,
            classification: "測試".to_string(),
            reasoning: "測試".to_string(),
            confidence: 0.8,
        }];

        let mut report = build_analysis_report(candidates, results);
        report.requires_ai_review = true;

        assert_eq!(router.route(&report), ReviewRoute::LocalQwen);
    }

    #[test]
    fn invalid_confidence_uses_local_qwen() {
        let router = ReviewRouter::default();
        let report = make_report(RiskLevel::Medium, f32::NAN, true);

        assert_eq!(router.route(&report), ReviewRoute::LocalQwen);
    }
}
