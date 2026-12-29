use geo_ai::{GeoAIRequest, HybridEngine};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = HybridEngine::new()?;

    let request = GeoAIRequest {
        event_id: Some("hybrid-smoke-event-001".to_string()),
        event_type: "道路積淹水".to_string(),
        description: "桃園市某地區道路積淹水，可能影響交通通行。".to_string(),
        latitude: None,
        longitude: None,
        source: Some("hybrid_smoke_test".to_string()),
    };

    println!("=== Taiwan GeoAI Hybrid Engine ===");

    // 第一階段：立即取得 Rust 結果
    let analysis = engine.analyze_rules(&request);

    println!("\n[1] Rust 即時風險判斷");
    println!(
        "整體風險：{:?}",
        analysis.rust_report.risk_decision.overall_risk
    );

    println!(
        "候選領域數：{}",
        analysis.rust_report.candidate_domains.len()
    );

    println!("\n[2] Rust 結果已可供警示系統使用，不等待 AI。");

    // 第二階段：獨立執行 Qwen 複核
    println!("\n[3] 正在執行 Hybrid AI 複核...");

    let review = engine.review(&request, &analysis).await;

    let evidence = review.to_evidence(&request, &analysis);

    let evidence_path = "target/geo-ai-evidence.jsonl";
    evidence.append_jsonl(evidence_path)?;
    println!("JSONL 稽核紀錄已保存：{}", evidence_path);

    println!("\n[5] AI 複核稽核紀錄");
    println!("事件編號：{:?}", evidence.event_id);
    println!("事件類型：{}", evidence.event_type);
    println!("Rust 風險：{}", evidence.rust_risk);
    println!("候選領域：{:?}", evidence.candidate_domains);
    println!("AI 來源：{}", evidence.ai_provider);
    println!("模型：{}", evidence.model);
    println!("升級狀態：{}", evidence.escalated);
    println!("升級原因：{:?}", evidence.escalation_reason);
    println!("AI 意見已記錄：{}", evidence.ai_review.is_some());
    println!("錯誤資訊：{:?}", evidence.error);
    println!("紀錄時間：{}", evidence.timestamp_unix);

    println!("複核來源：{:?}", review.provider);
    println!("模型：{}", review.model);
    println!("是否升級 Groq：{}", review.escalated);

    match review.review {
        Some(content) => println!("AI 意見：{content}"),
        None => println!(
            "AI 複核失敗：{}",
            review.error.unwrap_or_else(|| "未知錯誤".to_string())
        ),
    }

    println!("\n[4] Rust 原始風險判斷完整保留。");

    Ok(())
}
