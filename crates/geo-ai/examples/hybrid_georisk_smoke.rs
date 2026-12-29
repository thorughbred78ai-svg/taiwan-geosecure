use geo_ai::{GeoAIRequest, HybridEngine};
use georisk_evidence::{InputDataset, OutputRef};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Hybrid GeoRisk Integration Test ===");

    let hybrid = HybridEngine::new()?;

    let request = GeoAIRequest {
        event_id: Some("hybrid-georisk-event-001".into()),
        event_type: "道路積淹水".into(),
        description: "桃園地區道路出現積水，部分車道通行受影響。".into(),
        latitude: Some(24.9936),
        longitude: Some(121.3010),
        source: Some("integration-smoke-test".into()),
    };

    let datasets = vec![InputDataset {
        dataset_id: "taoyuan-flood-test".into(),
        version: "test-1.0".into(),
        source_id: Some("integration-test".into()),
        integrity_ref: None,
    }];

    let output = OutputRef {
        id: Some("hybrid-georisk-output-001".into()),
        uri: None,
        sha256: None,
        media_type: Some("application/json".into()),
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs() as i64;

    let (analysis, review, ai_evidence, record) = hybrid
        .analyze_and_record(
            &request,
            datasets,
            output,
            "Taiwan GeoAI Integration Test",
            now,
        )
        .await?;

    let verification = georisk_evidence::verify_record(&record);

    println!(
        "Rust risk: {:?}",
        analysis.rust_report.risk_decision.overall_risk
    );
    println!("AI provider: {:?}", review.provider);
    println!("AI model: {}", review.model);
    println!("Event ID: {:?}", ai_evidence.event_id);
    println!("Evidence ID: {}", record.evidence_id);
    println!("Evidence status: {}", record.status);
    println!("Hash match: {}", verification["hash_match"]);
    println!("Schema supported: {}", verification["schema_supported"]);

    assert_eq!(verification["hash_match"], true);
    assert_eq!(verification["schema_supported"], true);
    assert_eq!(record.parameters["event_id"], json!(ai_evidence.event_id));

    println!("\nHybrid → GeoRisk integration: PASS");

    Ok(())
}
