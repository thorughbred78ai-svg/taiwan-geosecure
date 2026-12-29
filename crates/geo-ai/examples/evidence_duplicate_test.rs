use geo_ai::EvidenceStore;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "target/geo-risk-evidence.jsonl";

    let records = EvidenceStore::load_all(path)?;
    let record = records.last().ok_or("找不到測試 Evidence")?;

    println!("測試 Evidence ID：{}", record.evidence_id);

    match EvidenceStore::append(path, record) {
        Err(error) => {
            let message = error.to_string();

            if message.contains("Duplicate Evidence ID") {
                println!("Duplicate protection: PASS");
                println!("重複紀錄已成功拒絕。");
                Ok(())
            } else {
                Err(error.into())
            }
        }
        Ok(()) => Err("錯誤：重複 Evidence ID 居然被寫入！".into()),
    }
}
