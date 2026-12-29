use geo_ai::EvidenceStore;
use georisk_evidence::{
    BilingualText, ComponentRef, EvidenceInput, InputDataset, OutputRef, Uncertainty,
};
use std::process::Command;

const PATH: &str = "target/geo-risk-evidence-concurrency-test.jsonl";

fn make_record(worker: usize, index: usize) -> Result<(), Box<dyn std::error::Error>> {
    let input = EvidenceInput {
        title_zh: format!("併發測試 {worker}-{index}"),
        title_en: format!("Concurrency test {worker}-{index}"),
        summary_zh: Some("獨立程序併發寫入測試".into()),
        summary_en: Some("Multi-process append test".into()),
        analysis_id: Some(format!("concurrency-{worker}-{index}")),
        input_datasets: vec![InputDataset {
            dataset_id: format!("test-dataset-{worker}-{index}"),
            version: "1.0".into(),
            source_id: Some("synthetic-test".into()),
            integrity_ref: None,
        }],
        algorithm: ComponentRef {
            id: "concurrency-test".into(),
            version: "1.0".into(),
            uri: None,
        },
        model: None,
        model_not_applicable: true,
        parameters: serde_json::json!({
            "worker": worker,
            "index": index
        }),
        executed_at: None,
        executor: Some("concurrency-test".into()),
        output_ref: OutputRef {
            id: Some(format!("output-{worker}-{index}")),
            uri: None,
            sha256: None,
            media_type: None,
        },
        limitations: vec![BilingualText {
            zh: "合成測試資料，非實際分析".into(),
            en: "Synthetic test data, not real analysis".into(),
        }],
        uncertainty: Uncertainty {
            level: "cannot_judge".into(),
            description_zh: Some("測試用途".into()),
            description_en: Some("For testing".into()),
            quantitative: None,
        },
        previous_evidence_id: None,
        demo: true,
    };

    let record = georisk_evidence::build_record(
        input,
        "concurrency-test",
        1_798_466_284 + (worker * 100 + index) as i64,
        None,
    )
    .map_err(|e| {
        std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("Evidence build failed: {:?}", e),
        )
    })?;

    EvidenceStore::append(PATH, &record)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if args.get(1).map(String::as_str) == Some("worker") {
        let worker: usize = args[2].parse()?;
        for index in 0..5 {
            make_record(worker, index)?;
        }
        println!("Worker {worker}: PASS");
        return Ok(());
    }

    let _ = std::fs::remove_file(PATH);

    let exe = std::env::current_exe()?;
    let mut children = Vec::new();

    for worker in 0..4 {
        children.push(
            Command::new(&exe)
                .arg("worker")
                .arg(worker.to_string())
                .spawn()?,
        );
    }

    for mut child in children {
        let status = child.wait()?;
        if !status.success() {
            return Err("Worker process failed".into());
        }
    }

    let records = EvidenceStore::load_all(PATH)?;
    let verifications = EvidenceStore::verify_all(&records);

    let mut ids: Vec<String> = records.iter().map(|r| r.evidence_id.clone()).collect();
    ids.sort();
    ids.dedup();

    let all_valid = verifications.iter().all(|(_id, verification)| {
        verification["hash_match"] == true && verification["schema_supported"] == true
    });

    println!("Total records: {}", records.len());
    println!("Unique IDs: {}", ids.len());
    println!("All integrity checks: {all_valid}");

    if records.len() == 20 && ids.len() == 20 && all_valid {
        println!("Concurrency test: PASS");
    } else {
        println!("Concurrency test: FAIL");
        return Err("Concurrency verification failed".into());
    }

    Ok(())
}
