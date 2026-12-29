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
            dataset_id: "order-test".into(),
            version: "1.0".into(),
            source_id: None,
            integrity_ref: None,
        }],
        algorithm: ComponentRef {
            id: "order-test".into(),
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

    build_record(input, "order-test", 1767225600, None)
        .map_err(|e| std::io::Error::other(format!("{:?}", e)).into())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Evidence Chain Order Test ===");

    // 建立 A 作為根紀錄。
    let a = make_record(None, "A")?;

    // 建立 B 指向 A。
    let b = make_record(Some(a.evidence_id.clone()), "B")?;

    // 反向排列：B 出現在 A 前面。
    let forward = EvidenceStore::audit_chain(&[b.clone(), a.clone()]);
    println!("\nForward reference count: {}", forward.forward_references);

    // 不存在的前序。
    let missing_record = make_record(
        Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into()),
        "MISSING",
    )?;

    let missing = EvidenceStore::audit_chain(&[missing_record]);
    println!("Missing previous count: {}", missing.missing_previous);

    // 正常順序。
    let normal = EvidenceStore::audit_chain(&[a.clone(), b.clone()]);
    println!("Normal chain clean: {}", normal.is_clean());

    if forward.forward_references != 1 || missing.missing_previous != 1 || !normal.is_clean() {
        return Err("Evidence Chain Order Test FAILED".into());
    }

    println!("\nEvidence Chain Order Test: PASS");
    Ok(())
}
