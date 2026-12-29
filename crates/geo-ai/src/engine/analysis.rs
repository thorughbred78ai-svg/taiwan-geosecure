use crate::domains::DomainId;
use crate::engine::classifier::DomainRuleResult;
use crate::engine::decision::{make_risk_decision, results_require_ai_review, RiskDecision};
use crate::engine::detection::DomainCandidate;

/// AI 複核的信心值門檻
pub const AI_REVIEW_CONFIDENCE_THRESHOLD: f32 = 0.7;

/// 領域分類覆蓋率
#[derive(Debug, Clone)]
pub struct DomainCoverage {
    /// 偵測到的不同候選領域數
    pub candidate_count: usize,

    /// 已完成分類的候選領域數
    pub classified_count: usize,

    /// 尚未完成分類的領域
    pub unclassified_domains: Vec<DomainId>,

    /// 分類覆蓋率百分比；沒有候選領域時為 None
    pub coverage_percent: Option<f32>,
}

/// GeoAI 多領域分析報告
#[derive(Debug, Clone)]
pub struct AnalysisReport {
    pub candidate_domains: Vec<DomainCandidate>,
    pub classified_domains: Vec<DomainRuleResult>,
    pub risk_decision: RiskDecision,
    pub requires_ai_review: bool,
    pub coverage: DomainCoverage,
}

/// 計算分類覆蓋率
pub fn calculate_domain_coverage(
    candidates: &[DomainCandidate],
    results: &[DomainRuleResult],
) -> DomainCoverage {
    let mut candidate_ids = Vec::new();

    for candidate in candidates {
        if !candidate_ids.contains(&candidate.domain) {
            candidate_ids.push(candidate.domain);
        }
    }

    let mut classified_ids = Vec::new();

    for result in results {
        if candidate_ids.contains(&result.domain) && !classified_ids.contains(&result.domain) {
            classified_ids.push(result.domain);
        }
    }

    let unclassified_domains = candidate_ids
        .iter()
        .copied()
        .filter(|domain| !classified_ids.contains(domain))
        .collect::<Vec<_>>();

    let candidate_count = candidate_ids.len();
    let classified_count = classified_ids.len();

    let coverage_percent = if candidate_count == 0 {
        None
    } else {
        Some(classified_count as f32 / candidate_count as f32 * 100.0)
    };

    DomainCoverage {
        candidate_count,
        classified_count,
        unclassified_domains,
        coverage_percent,
    }
}

/// 判斷分析結果是否需要 AI 複核
pub fn should_request_ai_review(
    candidates: &[DomainCandidate],
    results: &[DomainRuleResult],
) -> bool {
    let has_unclassified_candidate = candidates.iter().any(|candidate| {
        !results
            .iter()
            .any(|result| result.domain == candidate.domain)
    });

    let has_invalid_result = results_require_ai_review(results);

    has_unclassified_candidate || has_invalid_result
}

/// 建立完整分析報告
pub fn build_analysis_report(
    candidates: Vec<DomainCandidate>,
    results: Vec<DomainRuleResult>,
) -> AnalysisReport {
    // 只接受屬於候選領域的分類結果
    let candidate_ids = candidates
        .iter()
        .map(|candidate| candidate.domain)
        .collect::<Vec<_>>();

    let accepted_results = results
        .iter()
        .filter(|result| candidate_ids.contains(&result.domain))
        .cloned()
        .collect::<Vec<_>>();

    // 使用原始結果檢查異常，避免錯置領域被靜默忽略
    let has_duplicate_domain_results =
        accepted_results.iter().enumerate().any(|(index, result)| {
            accepted_results[..index]
                .iter()
                .any(|previous| previous.domain == result.domain)
        });

    let requires_ai_review = should_request_ai_review(&candidates, &results)
        || accepted_results.len() != results.len()
        || has_duplicate_domain_results;

    let coverage = calculate_domain_coverage(&candidates, &accepted_results);

    let risk_decision = make_risk_decision(&accepted_results);

    AnalysisReport {
        candidate_domains: candidates,
        classified_domains: accepted_results,
        risk_decision,
        requires_ai_review,
        coverage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::RiskLevel;

    fn result(domain: DomainId, confidence: f32) -> DomainRuleResult {
        DomainRuleResult {
            domain,
            risk_level: RiskLevel::High,
            classification: "高風險事件".into(),
            reasoning: "測試".into(),
            confidence,
        }
    }

    fn candidate(domain: DomainId) -> DomainCandidate {
        DomainCandidate {
            domain,
            matched_keywords: vec!["測試".into()],
        }
    }

    #[test]
    fn ignores_result_outside_candidate_domains() {
        let report = build_analysis_report(
            vec![candidate(DomainId::Flood)],
            vec![result(DomainId::Flood, 0.9), result(DomainId::Energy, 0.99)],
        );

        assert_eq!(report.classified_domains.len(), 1);
        assert_eq!(report.coverage.classified_count, 1);
        assert!(report.requires_ai_review);
        assert!(matches!(report.risk_decision.overall_risk, RiskLevel::High));
    }

    #[test]
    fn rejects_only_outside_domain_when_no_valid_result_exists() {
        let report = build_analysis_report(
            vec![candidate(DomainId::Flood)],
            vec![result(DomainId::Energy, 0.99)],
        );

        assert!(report.classified_domains.is_empty());
        assert!(report.requires_ai_review);
        assert!(matches!(
            report.risk_decision.overall_risk,
            RiskLevel::Unknown
        ));
    }

    #[test]
    fn builds_report_with_high_risk() {
        let report = build_analysis_report(
            vec![candidate(DomainId::Flood)],
            vec![result(DomainId::Flood, 0.9)],
        );

        assert!(matches!(report.risk_decision.overall_risk, RiskLevel::High));
        assert!(report.risk_decision.requires_priority_response);
        assert!(!report.requires_ai_review);
        assert_eq!(report.coverage.candidate_count, 1);
        assert_eq!(report.coverage.classified_count, 1);
        assert_eq!(report.coverage.coverage_percent, Some(100.0));
    }

    #[test]
    fn requests_review_for_unclassified_candidate() {
        let report = build_analysis_report(vec![candidate(DomainId::Flood)], vec![]);

        assert!(report.requires_ai_review);
        assert!(matches!(
            report.risk_decision.overall_risk,
            RiskLevel::Unknown
        ));
        assert_eq!(report.coverage.classified_count, 0);
        assert_eq!(report.coverage.unclassified_domains, vec![DomainId::Flood]);
        assert_eq!(report.coverage.coverage_percent, Some(0.0));
    }

    #[test]
    fn duplicate_domain_results_require_review_without_lowering_risk() {
        let report = build_analysis_report(
            vec![candidate(DomainId::Flood)],
            vec![result(DomainId::Flood, 0.9), {
                let mut item = result(DomainId::Flood, 0.8);
                item.risk_level = RiskLevel::Critical;
                item
            }],
        );

        assert!(report.requires_ai_review);
        assert_eq!(report.coverage.classified_count, 1);
        assert!(matches!(
            report.risk_decision.overall_risk,
            RiskLevel::Critical
        ));
        assert!(report.risk_decision.requires_priority_response);
    }

    #[test]
    fn duplicate_high_confidence_results_still_require_review() {
        let report = build_analysis_report(
            vec![candidate(DomainId::Flood)],
            vec![result(DomainId::Flood, 0.95), result(DomainId::Flood, 0.90)],
        );

        assert!(report.requires_ai_review);
        assert_eq!(report.coverage.classified_count, 1);
        assert_eq!(report.risk_decision.classified_count, 2);
    }

    #[test]
    fn requests_review_for_low_confidence() {
        let report = build_analysis_report(
            vec![candidate(DomainId::Flood)],
            vec![result(DomainId::Flood, 0.5)],
        );

        assert!(report.requires_ai_review);
    }

    #[test]
    fn calculates_multi_domain_coverage() {
        let candidates = vec![
            candidate(DomainId::Typhoon),
            candidate(DomainId::Flood),
            candidate(DomainId::Traffic),
            candidate(DomainId::Energy),
        ];

        let results = vec![result(DomainId::Flood, 0.9)];

        let coverage = calculate_domain_coverage(&candidates, &results);

        assert_eq!(coverage.candidate_count, 4);
        assert_eq!(coverage.classified_count, 1);
        assert_eq!(coverage.unclassified_domains.len(), 3);
        assert_eq!(coverage.coverage_percent, Some(25.0));
    }

    #[test]
    fn returns_none_for_empty_candidates() {
        let coverage = calculate_domain_coverage(&[], &[]);

        assert_eq!(coverage.candidate_count, 0);
        assert_eq!(coverage.classified_count, 0);
        assert_eq!(coverage.coverage_percent, None);
    }

    #[test]
    fn ignores_duplicate_candidate_domains_in_coverage() {
        let candidates = vec![candidate(DomainId::Flood), candidate(DomainId::Flood)];

        let results = vec![result(DomainId::Flood, 0.9)];

        let coverage = calculate_domain_coverage(&candidates, &results);

        assert_eq!(coverage.candidate_count, 1);
        assert_eq!(coverage.classified_count, 1);
    }

    #[test]
    fn requests_review_for_invalid_confidence() {
        for confidence in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            let report = build_analysis_report(
                vec![candidate(DomainId::Flood)],
                vec![result(DomainId::Flood, confidence)],
            );

            assert!(report.requires_ai_review);
            assert!(matches!(report.risk_decision.overall_risk, RiskLevel::High));
        }
    }

    #[test]
    fn requests_review_for_empty_classification() {
        let mut invalid = result(DomainId::Flood, 0.9);
        invalid.classification = "  ".into();

        let report = build_analysis_report(vec![candidate(DomainId::Flood)], vec![invalid]);

        assert!(report.requires_ai_review);
        assert!(matches!(report.risk_decision.overall_risk, RiskLevel::High));
    }

    #[test]
    fn requests_review_for_empty_reasoning() {
        let mut invalid = result(DomainId::Flood, 0.9);
        invalid.reasoning = "".into();

        let report = build_analysis_report(vec![candidate(DomainId::Flood)], vec![invalid]);

        assert!(report.requires_ai_review);
        assert!(matches!(report.risk_decision.overall_risk, RiskLevel::High));
    }
}
