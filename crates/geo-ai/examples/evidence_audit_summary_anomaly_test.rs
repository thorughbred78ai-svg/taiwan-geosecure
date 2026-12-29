use geo_ai::EvidenceStore;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "target/geo-risk-evidence-anomaly-test.jsonl";

    println!("=== Evidence Audit Summary Anomaly Test ===");

    let report = EvidenceStore::audit(path)?;
    let summary = report.summary();

    let json = serde_json::to_string_pretty(&summary)?;
    println!("{}", json);

    std::fs::write("target/geo-risk-evidence-anomaly-summary.json", &json)?;

    if summary.status == "findings_detected"
        && summary.issue_count > 0
        && summary.hash_failures > 0
        && summary.duplicate_ids > 0
        && summary.json_errors > 0
    {
        println!("Anomaly Summary: PASS");
    } else {
        println!("Anomaly Summary: FAIL");
        return Err("異常摘要驗證失敗".into());
    }

    Ok(())
}
