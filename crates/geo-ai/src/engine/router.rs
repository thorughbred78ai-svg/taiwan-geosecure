use crate::engine::analysis::AnalysisReport;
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
    /// 需要 Groq 複核的領域數量門檻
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

    /// 依據 Rust 分析結果決定 AI 複核路徑
    pub fn route(&self, report: &AnalysisReport) -> ReviewRoute {
        let risk = &report.risk_decision.overall_risk;

        // 重大風險優先保留 Rust 判斷，不等待 AI
        if matches!(risk, RiskLevel::High | RiskLevel::Critical) {
            return ReviewRoute::RustOnly;
        }

        // 沒有需要複核的情況
        if !report.requires_ai_review {
            return ReviewRoute::RustOnly;
        }

        // 跨領域複雜事件交由雲端進階複核
        if report.candidate_domains.len() >= self.config.complex_domain_threshold {
            return ReviewRoute::GroqCloud;
        }

        // 取得最低分類信心值
        let minimum_confidence = report
            .classified_domains
            .iter()
            .map(|result| result.confidence)
            .filter(|value| value.is_finite())
            .fold(1.0_f32, f32::min);

        // 分類不完整或信心不足，先交由本機模型
        if minimum_confidence < self.config.local_confidence_threshold
            || report.classified_domains.is_empty()
        {
            return ReviewRoute::LocalQwen;
        }

        // 其他需要複核的情況，先使用本機模型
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

    #[test]
    fn high_risk_uses_rust_only() {
        let router = ReviewRouter::default();
        let report = make_report(RiskLevel::High, 0.9, true);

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
    fn complex_multi_domain_event_uses_groq() {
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

        assert_eq!(router.route(&report), ReviewRoute::GroqCloud);
    }
}
