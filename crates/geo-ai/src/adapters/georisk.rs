use georisk_evidence::{
    build_record, verify_record, BilingualText, ComponentRef, EvidenceInput, EvidenceRecord,
    InputDataset, OutputRef, Uncertainty,
};

use serde_json::{json, Value};

use crate::engine::AIReviewEvidence;

#[derive(Debug)]
pub enum GeoRiskAdapterError {
    Evidence(georisk_evidence::EvidenceError),
    InvalidTimestamp,
    VerificationFailed,
    UnsupportedSchema,
}

impl std::fmt::Display for GeoRiskAdapterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Evidence(e) => write!(f, "GeoRisk Evidence error: {}", e.message_en),
            Self::InvalidTimestamp => write!(f, "Invalid execution timestamp"),
            Self::VerificationFailed => write!(f, "Evidence hash verification failed"),
            Self::UnsupportedSchema => write!(f, "Evidence schema is unsupported"),
        }
    }
}

impl std::error::Error for GeoRiskAdapterError {}

impl From<georisk_evidence::EvidenceError> for GeoRiskAdapterError {
    fn from(value: georisk_evidence::EvidenceError) -> Self {
        Self::Evidence(value)
    }
}

pub struct GeoRiskAdapter;

impl GeoRiskAdapter {
    pub fn build(
        evidence: &AIReviewEvidence,
        input_datasets: Vec<InputDataset>,
        output_ref: OutputRef,
        recorded_by: &str,
        now_unix: i64,
    ) -> Result<EvidenceRecord, GeoRiskAdapterError> {
        let executed_at = georisk_evidence::rfc3339_utc(evidence.timestamp_unix as i64);

        if !georisk_evidence::valid_rfc3339(&executed_at) {
            return Err(GeoRiskAdapterError::InvalidTimestamp);
        }

        let model_id = evidence.ai_provider.clone();
        let model_version = evidence.model.clone();

        let parameters: Value = json!({
            "event_id": evidence.event_id,
            "review_id": evidence.review_id,
            "event_type": evidence.event_type,
            "rust_risk": evidence.rust_risk,
            "candidate_domains": evidence.candidate_domains,
            "ai_provider": evidence.ai_provider,
            "ai_review_status": format!("{:?}", evidence.review_status),
            "model": evidence.model,
            "escalated": evidence.escalated,
            "escalation_reason": evidence.escalation_reason,
            "ai_review": evidence.ai_review,
            "error": evidence.error,
            "geoai_schema_version": evidence.schema_version
        });

        let input = EvidenceInput {
            title_zh: format!("GeoAI 分析：{}", evidence.event_type),
            title_en: format!("GeoAI Analysis: {}", evidence.event_type),
            summary_zh: evidence.ai_review.clone(),
            summary_en: Some(
                "AI review is supplementary; original Rust risk is preserved.".to_string(),
            ),
            analysis_id: evidence.event_id.clone(),
            input_datasets,
            algorithm: ComponentRef {
                id: "taiwan-geoai-hybrid-engine".into(),
                version: "0.1.0".into(),
                uri: None,
            },
            model: if model_id == "None" || model_version.is_empty() {
                None
            } else {
                Some(ComponentRef {
                    id: model_id,
                    version: model_version,
                    uri: None,
                })
            },
            model_not_applicable: false,
            parameters,
            executed_at: Some(executed_at),
            executor: Some("Taiwan GeoAI Engine".into()),
            output_ref,
            limitations: vec![
                BilingualText {
                    zh: "AI 複核意見不會覆蓋 Rust 原始風險判斷。".into(),
                    en: "AI review does not override the original Rust risk assessment.".into(),
                },
                BilingualText {
                    zh: "證據完整性驗證不代表分析結論正確。".into(),
                    en: "Evidence integrity verification does not prove analytical correctness."
                        .into(),
                },
            ],
            uncertainty: Uncertainty {
                level: "cannot_judge".into(),
                description_zh: Some("需依輸入資料完整性及模型複核結果進一步判斷。".into()),
                description_en: Some(
                    "Further assessment depends on input evidence completeness and model review."
                        .into(),
                ),
                quantitative: None,
            },
            previous_evidence_id: None,
            demo: false,
        };

        let record = build_record(input, recorded_by, now_unix, None)?;

        let verification = verify_record(&record);

        if verification["schema_supported"] != true {
            return Err(GeoRiskAdapterError::UnsupportedSchema);
        }

        if verification["hash_match"] != true {
            return Err(GeoRiskAdapterError::VerificationFailed);
        }

        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::AIReviewStatus;

    fn test_evidence(status: AIReviewStatus) -> AIReviewEvidence {
        AIReviewEvidence {
            schema_version: "1.0.0".into(),
            event_id: Some("geoai-adapter-status-test".into()),
            review_id: Some(uuid::Uuid::new_v4().to_string()),
            event_type: "道路積淹水".into(),
            rust_risk: "High".into(),
            candidate_domains: vec!["Flood".into()],
            ai_provider: "None".into(),
            model: String::new(),
            escalated: false,
            escalation_reason: None,
            ai_review: None,
            error: None,
            review_status: status,
            timestamp_unix: 1_800_000_000,
        }
    }

    #[test]
    fn adapter_preserves_all_review_status_values() {
        let cases = [
            (AIReviewStatus::NotRequested, "NotRequested"),
            (AIReviewStatus::Completed, "Completed"),
            (AIReviewStatus::Failed, "Failed"),
        ];

        for (status, expected) in cases {
            let evidence = test_evidence(status);

            let record = GeoRiskAdapter::build(
                &evidence,
                vec![InputDataset {
                    dataset_id: "geoai-unit-test-dataset".into(),
                    version: "1.0.0-test".into(),
                    source_id: Some("unit-test-only".into()),
                    integrity_ref: None,
                }],
                OutputRef {
                    id: Some("geoai-unit-test-output".into()),
                    uri: None,
                    sha256: None,
                    media_type: Some("application/json".into()),
                },
                "geo-ai-test",
                1_800_000_000,
            )
            .expect("GeoRisk adapter should build a valid record");

            assert_eq!(
                record.parameters["ai_review_status"], expected,
                "Adapter should preserve {:?}",
                status
            );

            assert_eq!(record.parameters["rust_risk"], "High");

            let verification = verify_record(&record);
            assert_eq!(verification["hash_match"], true);
            assert_eq!(verification["schema_supported"], true);
        }
    }
}
