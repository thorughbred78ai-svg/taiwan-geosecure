use crate::engine::hybrid::AIReviewEvidence;
use crate::models::GeoAIRequest;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// 背景複核任務唯一識別碼
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ReviewJobId(pub String);

impl ReviewJobId {
    pub fn new() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }
}

impl Default for ReviewJobId {
    fn default() -> Self {
        Self::new()
    }
}

/// 背景複核任務狀態
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReviewJobStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

/// 取得 Unix timestamp
fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// 背景複核任務
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewJob {
    pub job_id: ReviewJobId,

    /// 原始事件，供程序重啟後重新執行 Rust 分析
    pub request: GeoAIRequest,

    /// 任務目前狀態
    pub status: ReviewJobStatus,

    /// 建立時間
    pub created_at: u64,

    /// 最近更新時間
    pub updated_at: u64,

    /// 已執行次數
    pub attempts: u32,

    /// 最近一次錯誤
    pub last_error: Option<String>,

    /// 最終 AI 複核稽核紀錄
    pub result: Option<AIReviewEvidence>,

    /// AI Review JSONL 是否已成功寫入
    #[serde(default)]
    pub audit_written: bool,
}

impl ReviewJob {
    /// 建立新的背景複核任務
    pub fn new(request: GeoAIRequest) -> Self {
        let now = current_timestamp();

        Self {
            job_id: ReviewJobId::new(),
            request,
            status: ReviewJobStatus::Pending,
            created_at: now,
            updated_at: now,
            attempts: 0,
            last_error: None,
            result: None,
            audit_written: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_request() -> GeoAIRequest {
        GeoAIRequest {
            event_id: Some("job-test-001".to_string()),
            event_type: "flood".to_string(),
            description: "測試淹水事件".to_string(),
            latitude: Some(25.03),
            longitude: Some(121.56),
            source: Some("unit-test".to_string()),
        }
    }

    #[test]
    fn creates_pending_job() {
        let job = ReviewJob::new(sample_request());

        assert_eq!(job.status, ReviewJobStatus::Pending);
        assert_eq!(job.attempts, 0);
        assert!(job.result.is_none());
        assert!(job.last_error.is_none());
        assert!(!job.job_id.0.is_empty());
    }

    #[test]
    fn generates_unique_job_ids() {
        let first = ReviewJobId::new();
        let second = ReviewJobId::new();

        assert_ne!(first, second);
    }

    #[test]
    fn legacy_job_without_audit_written_defaults_to_false() {
        let job = ReviewJob::new(sample_request());
        let mut value = serde_json::to_value(&job).unwrap();

        value.as_object_mut().unwrap().remove("audit_written");

        let restored: ReviewJob = serde_json::from_value(value).unwrap();

        assert!(!restored.audit_written);
    }

    #[test]
    fn serializes_and_deserializes_job() {
        let job = ReviewJob::new(sample_request());

        let json = serde_json::to_string(&job).unwrap();
        let restored: ReviewJob = serde_json::from_str(&json).unwrap();

        assert_eq!(restored.job_id, job.job_id);
        assert_eq!(restored.status, ReviewJobStatus::Pending);
        assert_eq!(restored.request.event_id, job.request.event_id);
        assert_eq!(restored.request.description, job.request.description);
    }
}
