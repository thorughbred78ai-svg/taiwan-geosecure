use geo_ai::EvidenceStore;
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
        summary_zh: None,
        summary_en: None,
        analysis_id: None,
        input_datasets: vec![InputDataset {
            dataset_id: "test".into(),
            version: "1.0".into(),
            source_id: None,
            integrity_ref: None,
        }],
        algorithm: ComponentRef {
            id: "cycle-test".into(),
            version: "1.0".into(),
            uri: None,
        },
        model: None,
        model_not_applicable: true,
        parameters: serde_json::json!({}),
        executed_at: None,
        executor: None,
        output_ref: OutputRef {
            id: Some(format!("test-output-{}", title)),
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

    build_record(input, "cycle-test", 1767225600, None)
        .map_err(|e| std::io::Error::other(format!("{:?}", e)).into())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a = make_record(None, "A")?;
    let b = make_record(Some(a.evidence_id.clone()), "B")?;
    let c = make_record(Some(b.evidence_id.clone()), "C")?;

    // 將 A 的前序改成 C，形成 A -> B -> C -> A。
    let mut a_json = serde_json::to_value(&a)?;
    a_json["previous_evidence_id"] = serde_json::Value::String(c.evidence_id.clone());

    let a: georisk_evidence::EvidenceRecord = serde_json::from_value(a_json)?;

    let report = EvidenceStore::audit_chain(&[a, b, c]);

    println!("=== Three-Node Cycle Test ===");
    println!("總紀錄：{}", report.total_records);
    println!("循環節點：{}", report.cycles);

    for issue in &report.issues {
        println!("{} | {}", issue.kind, issue.evidence_id);
    }

    if report.cycles == 3 {
        println!("Three-Node Cycle Test: PASS");
    } else {
        println!("Three-Node Cycle Test: FAIL");
        return Err("三節點循環偵測不完整".into());
    }

    Ok(())
}
