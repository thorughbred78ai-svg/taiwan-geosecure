use std::future::Future;
use std::pin::Pin;

use super::{GroqProvider, OllamaProvider};

pub type ReviewFuture<'a> = Pin<Box<dyn Future<Output = Result<String, String>> + Send + 'a>>;

/// GeoAI 複核 Provider 共用介面
pub trait ReviewCompletion: Send + Sync {
    fn complete_review<'a>(
        &'a self,
        system_prompt: &'a str,
        user_prompt: &'a str,
    ) -> ReviewFuture<'a>;
}

impl ReviewCompletion for OllamaProvider {
    fn complete_review<'a>(
        &'a self,
        system_prompt: &'a str,
        user_prompt: &'a str,
    ) -> ReviewFuture<'a> {
        Box::pin(async move {
            OllamaProvider::complete_with_system(self, system_prompt, user_prompt)
                .await
                .map_err(|error| error.to_string())
        })
    }
}

impl ReviewCompletion for GroqProvider {
    fn complete_review<'a>(
        &'a self,
        system_prompt: &'a str,
        user_prompt: &'a str,
    ) -> ReviewFuture<'a> {
        Box::pin(async move {
            GroqProvider::complete_with_system(self, system_prompt, user_prompt)
                .await
                .map_err(|error| error.to_string())
        })
    }
}
