use crate::engine::classifier::DomainRuleResult;
use crate::models::RiskLevel;

/// 多領域整體風險決策
#[derive(Debug, Clone)]
pub struct RiskDecision {
    /// 整體最高風險等級
    pub overall_risk: RiskLevel,

    /// 參與決策的分類結果數量
    pub classified_count: usize,

    /// 是否存在重大風險
    pub requires_priority_response: bool,

    /// 分類結果是否存在品質異常，需要 AI 複核
    pub requires_ai_review: bool,
}

/// 統一檢查分類結果品質，決定是否需要 AI 複核
pub fn results_require_ai_review(results: &[DomainRuleResult]) -> bool {
    results.iter().any(|result| {
        !result.confidence.is_finite()
            || !(0.0..=1.0).contains(&result.confidence)
            || result.confidence < 0.7
            || result.classification.trim().is_empty()
            || result.reasoning.trim().is_empty()
    })
}

/// 根據各領域分類結果，計算整體風險
pub fn make_risk_decision(results: &[DomainRuleResult]) -> RiskDecision {
    // 品質異常只觸發複核，不得降低原始風險等級
    let requires_ai_review = results_require_ai_review(results);

    // 保留所有結果中的最高風險，避免異常資料造成高風險遺失
    let overall_risk = results
        .iter()
        .map(|result| &result.risk_level)
        .max_by_key(|risk| risk_priority(risk))
        .cloned()
        .unwrap_or(RiskLevel::Unknown);

    let requires_priority_response = matches!(overall_risk, RiskLevel::High | RiskLevel::Critical);

    RiskDecision {
        overall_risk,
        classified_count: results.len(),
        requires_priority_response,
        requires_ai_review,
    }
}

/// 風險優先級
fn risk_priority(risk: &RiskLevel) -> u8 {
    match risk {
        RiskLevel::Unknown => 0,
        RiskLevel::Low => 1,
        RiskLevel::Medium => 2,
        RiskLevel::High => 3,
        RiskLevel::Critical => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domains::DomainId;

    fn result(risk_level: RiskLevel) -> DomainRuleResult {
        DomainRuleResult {
            domain: DomainId::Flood,
            risk_level,
            classification: "測試分類".into(),
            reasoning: "測試原因".into(),
            confidence: 0.9,
        }
    }

    #[test]
    fn invalid_confidence_preserves_critical_risk() {
        for confidence in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            let mut item = result(RiskLevel::Critical);
            item.confidence = confidence;

            let decision = make_risk_decision(&[item]);

            assert!(matches!(decision.overall_risk, RiskLevel::Critical));
            assert!(decision.requires_priority_response);
            assert!(decision.requires_ai_review);
        }
    }

    #[test]
    fn empty_classification_requires_review_without_lowering_risk() {
        let mut item = result(RiskLevel::High);
        item.classification = "  ".into();

        let decision = make_risk_decision(&[item]);

        assert!(decision.requires_ai_review);
        assert!(decision.requires_priority_response);
        assert!(matches!(decision.overall_risk, RiskLevel::High));
    }

    #[test]
    fn empty_reasoning_requires_review_without_lowering_risk() {
        let mut item = result(RiskLevel::Critical);
        item.reasoning.clear();

        let decision = make_risk_decision(&[item]);

        assert!(decision.requires_ai_review);
        assert!(decision.requires_priority_response);
        assert!(matches!(decision.overall_risk, RiskLevel::Critical));
    }

    #[test]
    fn selects_highest_risk() {
        let results = vec![
            result(RiskLevel::Low),
            result(RiskLevel::Critical),
            result(RiskLevel::Medium),
        ];

        let decision = make_risk_decision(&results);

        assert!(matches!(decision.overall_risk, RiskLevel::Critical));
    }

    #[test]
    fn detects_priority_response() {
        let results = vec![result(RiskLevel::High)];

        let decision = make_risk_decision(&results);

        assert!(decision.requires_priority_response);
    }

    #[test]
    fn returns_unknown_for_empty_results() {
        let decision = make_risk_decision(&[]);

        assert!(matches!(decision.overall_risk, RiskLevel::Unknown));
        assert_eq!(decision.classified_count, 0);
        assert!(!decision.requires_priority_response);
    }

    #[test]
    fn medium_risk_does_not_require_priority_response() {
        let results = vec![result(RiskLevel::Medium)];

        let decision = make_risk_decision(&results);

        assert!(!decision.requires_priority_response);
    }
}
