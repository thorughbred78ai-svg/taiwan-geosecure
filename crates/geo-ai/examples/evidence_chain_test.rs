use geo_ai::{EvidenceChainReport, EvidenceStore};
use georisk_evidence::{
    build_record, BilingualText, ComponentRef, EvidenceInput, InputDataset, OutputRef, Uncertainty,
};

fn make_record(
    previous: Option<String>,
    title: &str,
) -> Result<georisk_evidence::EvidenceRecord, Box<dyn std::error::Error>> {
    let input = EvidenceInput {
        title_zh: title.into(),
        title_en: title.into(),
        summary_zh: Some("歷史鏈測試".into()),
        summary_en: Some("Chain test".into()),
        analysis_id: Some(title.into()),
        input_datasets: vec![InputDataset {
            dataset_id: "demo-dataset".into(),
            version: "1.0".into(),
            source_id: None,
            integrity_ref: None,
        }],
        algorithm: ComponentRef {
            id: "chain-test".into(),
            version: "1.0".into(),
            uri: None,
        },
        model: None,
        model_not_applicable: true,
        parameters: serde_json::json!({}),
        executed_at: None,
        executor: Some("chain-test".into()),
        output_ref: OutputRef {
            id: Some(title.into()),
            uri: None,
            sha256: None,
            media_type: None,
        },
        limitations: vec![BilingualText {
            zh: "測試資料".into(),
            en: "Test data".into(),
        }],
        uncertainty: Uncertainty {
            level: "cannot_judge".into(),
            description_zh: Some("測試用途".into()),
            description_en: Some("For testing".into()),
            quantitative: None,
        },
        previous_evidence_id: previous,
        demo: true,
    };

    build_record(input, "chain-test", 1_767_225_600, None)
        .map_err(|e| std::io::Error::other(format!("{:?}", e)).into())
}

fn check(name: &str, report: EvidenceChainReport) -> bool {
    println!("\n=== {} ===", name);
    println!("總紀錄：{}", report.total_records);
    println!("已連結：{}", report.linked_records);
    println!("根紀錄：{}", report.root_records);
    println!("缺失前序：{}", report.missing_previous);
    println!("自我引用：{}", report.self_references);
    println!("循環節點：{}", report.cycles);

    for issue in &report.issues {
        println!("{} | {} | {}", issue.kind, issue.evidence_id, issue.message);
    }

    report.is_clean()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Evidence History Chain Test ===");

    // 建立正常鏈 A -> B -> C
    let a = make_record(None, "A")?;
    let b = make_record(Some(a.evidence_id.clone()), "B")?;
    let c = make_record(Some(b.evidence_id.clone()), "C")?;

    let clean = EvidenceStore::audit_chain(&[a.clone(), b.clone(), c.clone()]);

    let clean_pass = check("Normal Chain A-B-C", clean);

    // 缺失前序
    let missing = make_record(
        Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into()),
        "MISSING",
    )?;

    let missing_report = EvidenceStore::audit_chain(&[missing]);
    let missing_pass = missing_report.missing_previous == 1;

    // 自我引用：用現有紀錄的 ID 建立測試資料的引用無法直接改變 hash，
    // 因此使用 JSON 修改方式產生測試紀錄，再交給鏈檢查器。
    let mut self_value = serde_json::to_value(&a)?;
    self_value["previous_evidence_id"] = serde_json::Value::String(a.evidence_id.clone());

    let self_record: georisk_evidence::EvidenceRecord = serde_json::from_value(self_value)?;

    let self_report = EvidenceStore::audit_chain(&[self_record]);
    let self_pass = self_report.self_references == 1;

    // 循環 A -> B -> A，使用 JSON 修改前序欄位。
    let mut cycle_a = serde_json::to_value(&a)?;
    let mut cycle_b = serde_json::to_value(&b)?;

    cycle_a["previous_evidence_id"] = serde_json::Value::String(b.evidence_id.clone());

    cycle_b["previous_evidence_id"] = serde_json::Value::String(a.evidence_id.clone());

    let cycle_a: georisk_evidence::EvidenceRecord = serde_json::from_value(cycle_a)?;

    let cycle_b: georisk_evidence::EvidenceRecord = serde_json::from_value(cycle_b)?;

    let cycle_report = EvidenceStore::audit_chain(&[cycle_a, cycle_b]);

    let cycle_pass = cycle_report.cycles == 2;

    println!("\n=== Final Result ===");

    if clean_pass && missing_pass && self_pass && cycle_pass {
        println!("Evidence Chain Test: PASS");
    } else {
        println!("Evidence Chain Test: FAIL");
        return Err("歷史鏈測試未通過".into());
    }

    Ok(())
}
