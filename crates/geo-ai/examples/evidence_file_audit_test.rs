use geo_ai::EvidenceStore;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "target/geo-risk-evidence.jsonl";

    println!("=== Evidence File Audit Test ===");

    let report = EvidenceStore::audit_file(path)?;

    println!("\n[1] Integrity Audit");
    println!("總行數：{}", report.integrity.total_lines);
    println!("非空行數：{}", report.integrity.non_empty_lines);
    println!("檢查紀錄：{}", report.integrity.records_checked);
    println!("有效紀錄：{}", report.integrity.verified_records);
    println!("JSON 錯誤：{}", report.integrity.json_errors);
    println!("Record 錯誤：{}", report.integrity.record_errors);
    println!("Hash 失敗：{}", report.integrity.hash_failures);
    println!("Schema 失敗：{}", report.integrity.schema_failures);
    println!("重複 ID：{}", report.integrity.duplicate_ids);

    println!("\n[2] History Chain Audit");
    println!("總紀錄：{}", report.chain.total_records);
    println!("連結紀錄：{}", report.chain.linked_records);
    println!("根紀錄：{}", report.chain.root_records);
    println!("缺失前序：{}", report.chain.missing_previous);
    println!("前向引用：{}", report.chain.forward_references);
    println!("自我引用：{}", report.chain.self_references);
    println!("重複 ID：{}", report.chain.duplicate_ids);
    println!("循環節點：{}", report.chain.cycles);

    println!("\n[3] Overall Result");
    println!("完整性乾淨：{}", report.integrity.is_clean());
    println!("歷史鏈乾淨：{}", report.chain.is_clean());
    println!("整體乾淨：{}", report.is_clean());

    Ok(())
}
