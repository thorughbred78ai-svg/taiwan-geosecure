use reqwest::Client;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

const GROQ_API_URL: &str = "https://api.groq.com/openai/v1/chat/completions";

const DEFAULT_MODEL: &str = "qwen/qwen3.8-27b";

#[derive(Debug, thiserror::Error)]
pub enum GroqError {
    #[error("找不到 GROQ_API_KEY 環境變數")]
    MissingApiKey,

    #[error("HTTP 請求錯誤：{0}")]
    Request(#[from] reqwest::Error),

    #[error("Groq API 回傳 HTTP {status}: {body}")]
    Api { status: u16, body: String },

    #[error("API 回應格式錯誤：{0}")]
    Parse(#[from] serde_json::Error),

    #[error("模型沒有回傳有效內容")]
    EmptyResponse,
}

pub struct GroqProvider {
    client: Client,
    api_key: String,
    model: String,
}

impl std::fmt::Debug for GroqProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GroqProvider")
            .field("model", &self.model)
            .field("api_key", &"[REDACTED]")
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Deserialize)]
struct GroqResponse {
    choices: Vec<GroqChoice>,
}

#[derive(Debug, Deserialize)]
struct GroqChoice {
    message: GroqMessage,
}

#[derive(Debug, Deserialize)]
struct GroqMessage {
    content: String,
}

impl GroqProvider {
    pub fn new() -> Result<Self, GroqError> {
        let api_key = std::env::var("GROQ_API_KEY").map_err(|_| GroqError::MissingApiKey)?;

        let model = std::env::var("GROQ_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.to_string());

        let client = Client::builder().timeout(Duration::from_secs(30)).build()?;

        Ok(Self {
            client,
            api_key,
            model,
        })
    }

    /// 舊版單一 Prompt 呼叫介面，保留 Smoke Test 相容性
    pub async fn complete(&self, prompt: &str) -> Result<String, GroqError> {
        self.complete_with_system(
            "你是 GeoAI 語意複核助手。請只分析使用者提供的資料。",
            prompt,
        )
        .await
    }

    /// 使用獨立 System / User Messages 呼叫 Groq
    pub async fn complete_with_system(
        &self,
        system_prompt: &str,
        user_prompt: &str,
    ) -> Result<String, GroqError> {
        let response = self
            .client
            .post(GROQ_API_URL)
            .bearer_auth(&self.api_key)
            .json(&json!({
                "model": self.model,
                "messages": super::build_chat_messages(system_prompt, user_prompt),
                "temperature": 0.2,
                "max_tokens": 300
            }))
            .send()
            .await?;

        let status = response.status();
        let body = response.text().await?;

        if !status.is_success() {
            return Err(GroqError::Api {
                status: status.as_u16(),
                body: body.chars().take(1000).collect(),
            });
        }

        let result: GroqResponse = serde_json::from_str(&body)?;

        let content = result
            .choices
            .first()
            .map(|choice| choice.message.content.trim().to_string())
            .filter(|content| !content.is_empty())
            .ok_or(GroqError::EmptyResponse)?;

        Ok(content)
    }
}
