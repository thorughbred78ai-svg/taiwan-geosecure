use geo_ai::EvidenceStore;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "target/geo-risk-evidence.jsonl";

    println!("=== EvidenceStore v0.3 Integrity Audit ===");

    let report = EvidenceStore::audit(path)?;

    println!("總行數：{}", report.total_lines);
    println!("非空行數：{}", report.non_empty_lines);
    println!("檢查紀錄：{}", report.records_checked);
    println!("有效紀錄：{}", report.verified_records);
    println!("JSON 錯誤：{}", report.json_errors);
    println!("Record 錯誤：{}", report.record_errors);
    println!("Hash 失敗：{}", report.hash_failures);
    println!("Schema 失敗：{}", report.schema_failures);
    println!("重複 ID：{}", report.duplicate_ids);
    println!("異常項目：{}", report.issues.len());

    println!("\n=== Audit Issues ===");

    for issue in &report.issues {
        println!(
            "Line {} | {} | {:?} | {}",
            issue.line, issue.kind, issue.evidence_id, issue.message
        );
    }

    let json = serde_json::to_string_pretty(&report)?;
    std::fs::write("target/geo-risk-evidence-audit.json", json)?;

    println!("\n稽核報告：target/geo-risk-evidence-audit.json");

    if report.is_clean() {
        println!("Evidence Audit: PASS");
    } else {
        println!("Evidence Audit: FINDINGS DETECTED");
    }

    Ok(())
}
