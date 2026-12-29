use geo_ai::GroqProvider;
use std::error::Error;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let provider = GroqProvider::new()?;

    let answer = provider
        .complete("請用繁體中文簡短說明豪雨期間三項水災風險。")
        .await?;

    println!("=== GeoAI Groq 測試結果 ===");
    println!("{answer}");

    Ok(())
}
