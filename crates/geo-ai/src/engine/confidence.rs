use crate::domains::DomainId;
use crate::engine::analysis::AnalysisReport;

/// 本機模型複核的低信心門檻
pub const LOW_CONFIDENCE_THRESHOLD: f32 = 0.4;

/// AI 複核的信心門檻
pub const REVIEW_CONFIDENCE_THRESHOLD: f32 = 0.7;

/// 結構化信心等級
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfidenceLevel {
    High,
    Moderate,
    Low,
    Unavailable,
}

/// GeoAI 結構化信心評估結果
#[derive(Debug, Clone)]
pub struct ConfidenceAssessment {
    /// 候選領域數量
    pub candidate_count: usize,

    /// 已分類領域數量
    pub classified_count: usize,

    /// 有效信心值數量
    pub valid_confidence_count: usize,

    /// 無效信心值數量
    pub invalid_confidence_count: usize,

    /// 最低有效信心值
    pub minimum_confidence: Option<f32>,

    /// 平均有效信心值
    pub average_confidence: Option<f32>,

    /// 分類覆蓋率百分比
    pub coverage_percent: Option<f32>,

    /// 是否存在尚未分類的候選領域
    pub has_unclassified_domains: bool,

    /// 是否存在無效信心值
    pub has_invalid_confidence: bool,

    /// 綜合信心等級
    pub level: ConfidenceLevel,
}

/// 根據分析報告建立結構化信心評估
pub fn assess_confidence(report: &AnalysisReport) -> ConfidenceAssessment {
    // 每個領域只保留一筆信心值；重複結果採最低有效值。
    // 無效信心值仍獨立計數，確保資料異常會觸發低信心判定。
    let mut domain_confidences: Vec<(DomainId, f32)> = Vec::new();
    let mut invalid_confidence_count = 0;

    for result in &report.classified_domains {
        let confidence = result.confidence;

        if confidence.is_finite() && (0.0..=1.0).contains(&confidence) {
            if let Some((_, existing)) = domain_confidences
                .iter_mut()
                .find(|(domain, _)| *domain == result.domain)
            {
                *existing = existing.min(confidence);
            } else {
                domain_confidences.push((result.domain, confidence));
            }
        } else {
            invalid_confidence_count += 1;
        }
    }

    let valid_values: Vec<f32> = domain_confidences
        .iter()
        .map(|(_, confidence)| *confidence)
        .collect();

    let valid_confidence_count = valid_values.len();

    let minimum_confidence = valid_values.iter().copied().reduce(f32::min);

    let average_confidence = if valid_values.is_empty() {
        None
    } else {
        Some(valid_values.iter().sum::<f32>() / valid_values.len() as f32)
    };

    let has_unclassified_domains = !report.coverage.unclassified_domains.is_empty();

    let has_invalid_confidence = invalid_confidence_count > 0;

    let level = match minimum_confidence {
        None => ConfidenceLevel::Unavailable,

        Some(_) if has_unclassified_domains || has_invalid_confidence => ConfidenceLevel::Low,

        Some(value) if value < LOW_CONFIDENCE_THRESHOLD => ConfidenceLevel::Low,

        Some(value) if value < REVIEW_CONFIDENCE_THRESHOLD => ConfidenceLevel::Moderate,

        Some(_) => ConfidenceLevel::High,
    };

    ConfidenceAssessment {
        candidate_count: report.coverage.candidate_count,
        classified_count: report.coverage.classified_count,
        valid_confidence_count,
        invalid_confidence_count,
        minimum_confidence,
        average_confidence,
        coverage_percent: report.coverage.coverage_percent,
        has_unclassified_domains,
        has_invalid_confidence,
        level,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domains::DomainId;
    use crate::engine::analysis::build_analysis_report;
    use crate::engine::classifier::DomainRuleResult;
    use crate::engine::detection::DomainCandidate;
    use crate::models::RiskLevel;

    fn make_report(confidences: Vec<f32>, include_unclassified: bool) -> AnalysisReport {
        let mut candidates = vec![DomainCandidate {
            domain: DomainId::Flood,
            matched_keywords: vec!["淹水".into()],
        }];

        if include_unclassified {
            candidates.push(DomainCandidate {
                domain: DomainId::Traffic,
                matched_keywords: vec!["道路".into()],
            });
        }

        let results = confidences
            .into_iter()
            .map(|confidence| DomainRuleResult {
                domain: DomainId::Flood,
                risk_level: RiskLevel::Medium,
                classification: "測試分類".into(),
                reasoning: "信心評估測試".into(),
                confidence,
            })
            .collect();

        build_analysis_report(candidates, results)
    }

    #[test]
    fn identifies_high_confidence() {
        let report = make_report(vec![0.9, 0.8], false);
        let assessment = assess_confidence(&report);

        assert_eq!(assessment.level, ConfidenceLevel::High);
        assert_eq!(assessment.minimum_confidence, Some(0.8));
        assert_eq!(assessment.average_confidence, Some(0.8));
        assert_eq!(assessment.valid_confidence_count, 1);
    }

    #[test]
    fn duplicate_domain_uses_lowest_confidence_once() {
        let report = make_report(vec![0.9, 0.3], false);
        let assessment = assess_confidence(&report);

        assert_eq!(assessment.valid_confidence_count, 1);
        assert_eq!(assessment.minimum_confidence, Some(0.3));
        assert_eq!(assessment.average_confidence, Some(0.3));
        assert_eq!(assessment.level, ConfidenceLevel::Low);
    }

    #[test]
    fn identifies_moderate_confidence() {
        let report = make_report(vec![0.6, 0.8], false);
        let assessment = assess_confidence(&report);

        assert_eq!(assessment.level, ConfidenceLevel::Moderate);
        assert_eq!(assessment.minimum_confidence, Some(0.6));
    }

    #[test]
    fn identifies_low_confidence() {
        let report = make_report(vec![0.3], false);
        let assessment = assess_confidence(&report);

        assert_eq!(assessment.level, ConfidenceLevel::Low);
    }

    #[test]
    fn incomplete_coverage_is_low_confidence() {
        let report = make_report(vec![0.95], true);
        let assessment = assess_confidence(&report);

        assert_eq!(assessment.level, ConfidenceLevel::Low);
        assert!(assessment.has_unclassified_domains);
    }

    #[test]
    fn invalid_confidence_is_not_used_in_average() {
        let report = make_report(vec![0.8, f32::NAN], false);
        let assessment = assess_confidence(&report);

        assert_eq!(assessment.valid_confidence_count, 1);
        assert_eq!(assessment.invalid_confidence_count, 1);
        assert_eq!(assessment.minimum_confidence, Some(0.8));
        assert_eq!(assessment.average_confidence, Some(0.8));
        assert_eq!(assessment.level, ConfidenceLevel::Low);
    }

    #[test]
    fn rejects_out_of_range_confidence() {
        let report = make_report(vec![1.2], false);
        let assessment = assess_confidence(&report);

        assert_eq!(assessment.level, ConfidenceLevel::Unavailable);
        assert_eq!(assessment.invalid_confidence_count, 1);
        assert_eq!(assessment.minimum_confidence, None);
    }

    #[test]
    fn empty_results_are_unavailable() {
        let report = make_report(vec![], false);
        let assessment = assess_confidence(&report);

        assert_eq!(assessment.level, ConfidenceLevel::Unavailable);
        assert_eq!(assessment.valid_confidence_count, 0);
        assert_eq!(assessment.average_confidence, None);
    }
}
