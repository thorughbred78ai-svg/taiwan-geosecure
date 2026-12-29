use geo_ai::EvidenceStore;
use georisk_evidence::{
    build_record, BilingualText, ComponentRef, EvidenceInput, InputDataset, OutputRef, Uncertainty,
};
use std::fs::{self, File};
use std::io::Write;

fn make_record(
    previous: Option<String>,
    title: &str,
) -> Result<georisk_evidence::EvidenceRecord, Box<dyn std::error::Error>> {
    let input = EvidenceInput {
        title_zh: title.into(),
        title_en: title.into(),
        summary_zh: None,
        summary_en: None,
        analysis_id: None,
        input_datasets: vec![InputDataset {
            dataset_id: "file-audit-test".into(),
            version: "1.0".into(),
            source_id: None,
            integrity_ref: None,
        }],
        algorithm: ComponentRef {
            id: "file-audit-test".into(),
            version: "1.0".into(),
            uri: None,
        },
        model: None,
        model_not_applicable: true,
        parameters: serde_json::json!({}),
        executed_at: None,
        executor: None,
        output_ref: OutputRef {
            id: Some(format!("output-{}", title)),
            uri: None,
            sha256: None,
            media_type: None,
        },
        limitations: vec![BilingualText {
            zh: "測試".into(),
            en: "Test".into(),
        }],
        uncertainty: Uncertainty {
            level: "cannot_judge".into(),
            description_zh: None,
            description_en: None,
            quantitative: None,
        },
        previous_evidence_id: previous,
        demo: true,
    };

    build_record(input, "file-audit-test", 1767225600, None)
        .map_err(|e| std::io::Error::other(format!("{:?}", e)).into())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "target/geo-risk-evidence-file-anomaly-test.jsonl";

    let a = make_record(None, "A")?;
    let b = make_record(Some(a.evidence_id.clone()), "B")?;
    let duplicate_a = a.clone();

    // 建立 Hash 不一致的紀錄：修改內容，但保留原 Evidence ID。
    let mut tampered = make_record(None, "TAMPERED")?;
    tampered.title_zh = "內容遭到修改".into();

    // 建立獨立測試檔，不碰正式 JSONL。
    let _ = fs::remove_file(path);
    let mut file = File::create(path)?;

    // 第 1 行：正常根紀錄 A
    writeln!(file, "{}", serde_json::to_string(&a)?)?;

    // 第 2 行：正常紀錄 B，引用 A
    writeln!(file, "{}", serde_json::to_string(&b)?)?;

    // 第 3 行：重複 A
    writeln!(file, "{}", serde_json::to_string(&duplicate_a)?)?;

    // 第 4 行：Hash 不一致
    writeln!(file, "{}", serde_json::to_string(&tampered)?)?;

    // 第 5 行：JSON 格式錯誤
    writeln!(file, "{{ invalid json")?;

    file.sync_all()?;
    drop(file);

    println!("=== Evidence File Audit Anomaly Test ===");

    let report = EvidenceStore::audit_file(path)?;

    println!("\n[1] Integrity Audit");
    println!("總行數：{}", report.integrity.total_lines);
    println!("檢查紀錄：{}", report.integrity.records_checked);
    println!("有效紀錄：{}", report.integrity.verified_records);
    println!("JSON 錯誤：{}", report.integrity.json_errors);
    println!("Hash 失敗：{}", report.integrity.hash_failures);
    println!("重複 ID：{}", report.integrity.duplicate_ids);

    println!("\n[2] History Chain Audit");
    println!("總紀錄：{}", report.chain.total_records);
    println!("重複 ID：{}", report.chain.duplicate_ids);
    println!("缺失前序：{}", report.chain.missing_previous);

    println!("\n[3] Overall Result");
    println!("完整性乾淨：{}", report.integrity.is_clean());
    println!("歷史鏈乾淨：{}", report.chain.is_clean());
    println!("整體乾淨：{}", report.is_clean());

    let json_errors = report.integrity.json_errors == 1;
    let hash_failures = report.integrity.hash_failures == 1;
    let verified_records = report.integrity.verified_records == 3;
    let chain_records = report.chain.total_records == 3;
    let chain_duplicates = report.chain.duplicate_ids == 1;

    let ambiguous_previous = report
        .chain
        .issues
        .iter()
        .any(|issue| issue.kind == "ambiguous_previous");

    let pass = json_errors
        && hash_failures
        && verified_records
        && chain_records
        && chain_duplicates
        && ambiguous_previous
        && !report.is_clean();

    if pass {
        println!("\nEvidence File Audit Anomaly Test: PASS");
    } else {
        println!("\nEvidence File Audit Anomaly Test: FAIL");
        return Err("整合異常稽核結果不符合預期".into());
    }

    Ok(())
}
