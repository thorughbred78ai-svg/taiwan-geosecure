use geo_ai::{EvidenceStore, GeoAIRequest, HybridEngine};
use georisk_evidence::{InputDataset, OutputRef};
use std::time::{SystemTime, UNIX_EPOCH};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "target/geo-risk-evidence.jsonl";

    println!("=== Hybrid Evidence Persistent Store Test ===");

    let hybrid = HybridEngine::new()?;

    let request = GeoAIRequest {
        event_id: Some("hybrid-evidence-store-event-001".into()),
        event_type: "道路積淹水".into(),
        description: "桃園地區道路出現積水，部分車道通行受影響。".into(),
        latitude: Some(24.9936),
        longitude: Some(121.3010),
        source: Some("evidence-store-smoke-test".into()),
    };

    let datasets = vec![InputDataset {
        dataset_id: "taoyuan-flood-test".into(),
        version: "test-1.0".into(),
        source_id: Some("integration-test".into()),
        integrity_ref: None,
    }];

    let output = OutputRef {
        id: Some("hybrid-evidence-store-test".into()),
        uri: None,
        sha256: None,
        media_type: Some("application/json".into()),
    };

    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64;

    let (analysis, review, ai_evidence, record) = hybrid
        .analyze_record_and_store(
            &request,
            datasets,
            output,
            "Taiwan GeoAI Evidence Store Test",
            now,
            path,
        )
        .await?;

    println!(
        "Rust risk: {:?}",
        analysis.rust_report.risk_decision.overall_risk
    );
    println!("AI provider: {:?}", review.provider);
    println!("Event ID: {:?}", ai_evidence.event_id);
    println!("Evidence ID: {}", record.evidence_id);
    println!("Evidence status: {}", record.status);

    let records = EvidenceStore::load_all(path)?;
    println!("Stored records: {}", records.len());

    let verification = EvidenceStore::verify_all(&records);

    for (id, result) in &verification {
        println!(
            "Evidence: {} | Hash match: {} | Schema: {}",
            id, result["hash_match"], result["schema_supported"]
        );

        assert_eq!(result["hash_match"], true);
        assert_eq!(result["schema_supported"], true);
    }

    let found = EvidenceStore::find_by_id(&records, &record.evidence_id);
    assert!(found.is_some());

    println!("\nEvidence append: PASS");
    println!("Evidence reload: PASS");
    println!("Evidence integrity: PASS");
    println!("Evidence lookup: PASS");

    Ok(())
}
