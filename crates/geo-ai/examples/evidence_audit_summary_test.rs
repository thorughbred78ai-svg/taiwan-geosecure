use geo_ai::EvidenceStore;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "target/geo-risk-evidence.jsonl";

    println!("=== Evidence Audit Summary Test ===");

    let report = EvidenceStore::audit(path)?;
    let summary = report.summary();

    let json = serde_json::to_string_pretty(&summary)?;

    println!("{}", json);

    std::fs::write("target/geo-risk-evidence-summary.json", &json)?;

    if summary.status == "clean"
        && summary.records_checked == summary.verified_records
        && summary.issue_count == 0
    {
        println!("Evidence Audit Summary: PASS");
    } else {
        println!("Evidence Audit Summary: FINDINGS DETECTED");
        return Err("摘要驗證未通過".into());
    }

    Ok(())
}
