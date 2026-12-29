use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

const OLLAMA_API_URL: &str = "http://localhost:11434/api/chat";

const DEFAULT_MODEL: &str = "qwen3.5:0.8b";

#[derive(Debug, thiserror::Error)]
pub enum OllamaError {
    #[error("HTTP 請求錯誤：{0}")]
    Request(#[from] reqwest::Error),

    #[error("Ollama API 回傳 HTTP {status}: {body}")]
    Api { status: u16, body: String },

    #[error("API 回應格式錯誤：{0}")]
    Parse(#[from] serde_json::Error),

    #[error("模型沒有回傳有效內容")]
    EmptyResponse,
}

#[derive(Debug)]
pub struct OllamaProvider {
    client: Client,
    model: String,
}

#[derive(Debug, Deserialize)]
struct OllamaResponse {
    message: OllamaMessage,
}

#[derive(Debug, Deserialize)]
struct OllamaMessage {
    #[serde(default)]
    content: String,
}

impl OllamaProvider {
    /// 建立預設本機 Qwen Provider
    pub fn new() -> Result<Self, OllamaError> {
        let model = std::env::var("OLLAMA_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string());

        let client = Client::builder().timeout(Duration::from_secs(30)).build()?;

        Ok(Self { client, model })
    }

    /// 使用指定模型建立 Provider
    pub fn with_model(model: impl Into<String>) -> Result<Self, OllamaError> {
        let client = Client::builder().timeout(Duration::from_secs(30)).build()?;

        Ok(Self {
            client,
            model: model.into(),
        })
    }

    /// 舊版單一 Prompt 呼叫介面，保留 Smoke Test 相容性
    pub async fn complete(&self, prompt: &str) -> Result<String, OllamaError> {
        self.complete_with_system(
            "你是 GeoAI 語意複核助手。請只分析使用者提供的資料。",
            prompt,
        )
        .await
    }

    /// 使用獨立 System / User Messages 呼叫 Ollama
    pub async fn complete_with_system(
        &self,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, OllamaError> {
        let response = self
            .client
            .post(OLLAMA_API_URL)
            .json(&json!({
                "model": self.model,
                "messages": super::build_chat_messages(system_prompt, user_prompt),
                "think": false,
                "stream": false,
                "options": {
                    "temperature": 0.1,
                    "num_predict": 100
                }
            }))
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(OllamaError::Api {
                status: status.as_u16(),
                body: body.chars().take(1000).collect(),
            });
        }

        let result: OllamaResponse = serde_json::from_str(&body)?;
        let content = result.message.content.trim().to_string();

        if content.is_empty() {
            return Err(OllamaError::EmptyResponse);
        }

        Ok(content)
    }
}
