use geo_ai::{AIReviewEvidence, GeoRiskAdapter};
use georisk_evidence::{InputDataset, OutputRef};
use serde_json::json;

fn main() {
    let evidence = AIReviewEvidence {
        schema_version: "1.0.0".into(),
        event_id: Some("geoai-adapter-test-001".into()),
        review_id: Some("geoai-adapter-review-001".into()),
        event_type: "道路積淹水".into(),
        rust_risk: "High".into(),
        candidate_domains: vec!["Flood".into(), "Traffic".into()],
        ai_provider: "GroqCloud".into(),
        model: "qwen/qwen3.8-27b".into(),
        escalated: true,
        escalation_reason: Some("LocalUncertainty".into()),
        ai_review: Some("維持 Rust 原始 High 風險判斷。".into()),
        error: None,
        review_status: geo_ai::engine::hybrid::AIReviewStatus::Completed,
        timestamp_unix: 1798466284,
    };

    let datasets = vec![InputDataset {
        dataset_id: "taiwan-flood-test".into(),
        version: "test-1.0".into(),
        source_id: Some("smoke-test".into()),
        integrity_ref: None,
    }];

    let output = OutputRef {
        id: Some("geoai-output-test-001".into()),
        uri: None,
        sha256: None,
        media_type: Some("application/json".into()),
    };

    let now = evidence.timestamp_unix as i64 + 60;

    let record = GeoRiskAdapter::build(&evidence, datasets, output, "geoai-smoke-test", now)
        .expect("GeoRisk Evidence adapter failed");

    let verification = georisk_evidence::verify_record(&record);

    println!("=== GeoRisk Adapter Smoke Test ===");
    println!("Evidence ID: {}", record.evidence_id);
    println!("Status: {}", record.status);
    println!("Schema: {}", record.schema_version);
    println!("Algorithm: {}", record.algorithm.id);
    println!("Model: {:?}", record.model);
    println!("Rust risk: {}", record.parameters["rust_risk"]);
    println!("AI provider: {}", record.parameters["ai_provider"]);
    println!("Verification:");
    println!("{}", json!(verification));

    assert_eq!(verification["hash_match"], true);
    assert_eq!(verification["schema_supported"], true);
    assert_eq!(record.parameters["rust_risk"], "High");
    assert_eq!(record.status, "cannot_judge");

    println!("\nEvidence Integrity: PASS");
    println!("Completeness: cannot_judge (expected)");
}
