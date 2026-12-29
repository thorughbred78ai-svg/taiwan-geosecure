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
            dataset_id: "duplicate-test".into(),
            version: "1.0".into(),
            source_id: None,
            integrity_ref: None,
        }],
        algorithm: ComponentRef {
            id: "duplicate-test".into(),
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

    build_record(input, "duplicate-test", 1767225600, None)
        .map_err(|e| std::io::Error::other(format!("{:?}", e)).into())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Evidence Duplicate ID Test ===");

    let a = make_record(None, "A")?;
    let b = make_record(Some(a.evidence_id.clone()), "B")?;

    // 複製 A，形成重複 ID。
    let duplicate_a = a.clone();

    let report = EvidenceStore::audit_chain(&[a, b, duplicate_a]);

    println!("總紀錄：{}", report.total_records);
    println!("重複 ID：{}", report.duplicate_ids);

    for issue in &report.issues {
        println!("{} | {} | {}", issue.kind, issue.evidence_id, issue.message);
    }

    let duplicate_issues = report
        .issues
        .iter()
        .filter(|issue| issue.kind == "duplicate_id")
        .count();

    let ambiguous_issues = report
        .issues
        .iter()
        .filter(|issue| issue.kind == "ambiguous_previous")
        .count();

    if report.duplicate_ids == 1 && duplicate_issues == 2 && ambiguous_issues == 1 {
        println!("Evidence Duplicate ID Test: PASS");
    } else {
        println!("Evidence Duplicate ID Test: FAIL");
        return Err("Duplicate ID audit failed".into());
    }

    Ok(())
}
