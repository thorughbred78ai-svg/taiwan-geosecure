use geo_ai::OllamaProvider;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let provider = OllamaProvider::new()?;

    let prompt = r#"
你是台灣地理災害快速判別助手。

判斷以下事件：
桃園市某地區發生道路積淹水，可能影響交通。

只用繁體中文回答，最多兩句話。
不要輸出思考過程。
"#;

    println!("正在呼叫本機 Qwen3.5 0.8B...");

    let result = provider.complete(prompt).await?;

    println!("\n=== Ollama 判斷結果 ===");
    println!("{result}");

    Ok(())
}
