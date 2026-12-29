use geo_ai::EvidenceStore;
use serde_json::Value;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = "target/geo-risk-evidence.jsonl";
    let test_path = "target/geo-risk-evidence-anomaly-test.jsonl";

    let records = EvidenceStore::load_all(source)?;
    let record = records.first().ok_or("找不到正式測試紀錄")?;

    let valid = serde_json::to_string(record)?;

    // 建立一筆內容被竄改、但保留原始完整性資訊的紀錄
    let mut tampered: Value = serde_json::to_value(record)?;
    let title = tampered.get_mut("title_zh").ok_or("找不到 title_zh 欄位")?;

    *title = Value::String("人為竄改測試".into());

    let tampered_json = serde_json::to_string(&tampered)?;

    let content = format!("{}\n{}\n{}\n{{broken json\n", valid, valid, tampered_json);

    std::fs::write(test_path, content)?;

    println!("=== Evidence Audit Anomaly Test ===");

    let report = EvidenceStore::audit(test_path)?;

    println!("總行數：{}", report.total_lines);
    println!("檢查紀錄：{}", report.records_checked);
    println!("有效紀錄：{}", report.verified_records);
    println!("JSON 錯誤：{}", report.json_errors);
    println!("Hash 失敗：{}", report.hash_failures);
    println!("重複 ID：{}", report.duplicate_ids);
    println!("異常項目：{}", report.issues.len());

    for issue in &report.issues {
        println!("Line {} | {} | {}", issue.line, issue.kind, issue.message);
    }

    let has_duplicate = report
        .issues
        .iter()
        .any(|i| i.kind == "duplicate_id" && i.line == 2);

    let has_hash_error = report
        .issues
        .iter()
        .any(|i| i.kind == "hash_mismatch" && i.line == 3);

    let has_json_error = report
        .issues
        .iter()
        .any(|i| i.kind == "json_error" && i.line == 4);

    if has_duplicate && has_hash_error && has_json_error {
        println!("Anomaly detection: PASS");
    } else {
        println!("Anomaly detection: FAIL");
        return Err("異常偵測結果不符合預期".into());
    }

    Ok(())
}
