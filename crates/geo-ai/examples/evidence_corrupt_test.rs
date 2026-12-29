use geo_ai::EvidenceStore;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = "target/geo-risk-evidence.jsonl";
    let path = "target/geo-risk-evidence-corrupt-test.jsonl";

    let records = EvidenceStore::load_all(source)?;
    let record = records.first().ok_or("沒有可用的測試紀錄")?;

    let mut content = serde_json::to_string(record)?;
    content.push('\n');
    content.push_str("{broken json\n");

    std::fs::write(path, content)?;

    match EvidenceStore::load_all(path) {
        Err(error) => {
            let message = error.to_string();
            println!("錯誤訊息：{}", message);

            if message.contains("line 2") {
                println!("Corrupt JSONL detection: PASS");
                println!("已正確辨識第 2 行損毀。");
            } else {
                println!("FAIL：錯誤行號不符合預期。");
            }
        }
        Ok(_) => {
            println!("FAIL：損毀的 JSONL 居然被接受。");
        }
    }

    Ok(())
}
