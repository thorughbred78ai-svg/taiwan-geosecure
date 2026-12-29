use crate::engine::hybrid::{AIReviewEvidence, AIReviewStatus, HybridEngine};
use crate::engine::review_job::{ReviewJob, ReviewJobId, ReviewJobStatus};
use crate::engine::review_queue::{ReviewQueue, ReviewQueueError};
use fs2::FileExt;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReviewWorkerError {
    #[error("Queue error: {0}")]
    Queue(#[from] ReviewQueueError),

    #[error("Worker lock I/O error: {0}")]
    Io(#[from] io::Error),

    #[error("Another review worker is already running")]
    WorkerAlreadyRunning,

    #[error("AI review evidence error: {0}")]
    Evidence(String),
}

pub struct ReviewWorker {
    engine: HybridEngine,
    queue: ReviewQueue,
    lock_path: PathBuf,
    audit_path: PathBuf,
}

impl ReviewWorker {
    pub fn new(
        engine: HybridEngine,
        queue: ReviewQueue,
        lock_path: impl AsRef<Path>,
        audit_path: impl AsRef<Path>,
    ) -> Self {
        Self {
            engine,
            queue,
            lock_path: lock_path.as_ref().to_path_buf(),
            audit_path: audit_path.as_ref().to_path_buf(),
        }
    }

    fn acquire_lock(path: &Path) -> Result<File, ReviewWorkerError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)?;

        file.try_lock_exclusive().map_err(|error| {
            if error.kind() == io::ErrorKind::WouldBlock {
                ReviewWorkerError::WorkerAlreadyRunning
            } else {
                ReviewWorkerError::Io(error)
            }
        })?;

        Ok(file)
    }

    fn acquire_worker_lock(&self) -> Result<File, ReviewWorkerError> {
        Self::acquire_lock(&self.lock_path)
    }

    fn append_audit(
        evidence: &AIReviewEvidence,
        audit_path: &Path,
    ) -> Result<(), ReviewWorkerError> {
        evidence
            .append_jsonl_idempotent(audit_path)
            .map(|_| ())
            .map_err(|error| ReviewWorkerError::Evidence(error.to_string()))
    }

    fn review_error(evidence: &AIReviewEvidence) -> String {
        evidence
            .error
            .clone()
            .unwrap_or_else(|| "AI review failed".to_string())
    }

    fn flush_pending_audits(
        queue: &ReviewQueue,
        audit_path: &Path,
    ) -> Result<(), ReviewWorkerError> {
        let jobs = queue.list()?;

        for job in jobs {
            if !Self::is_terminal(&job) || job.audit_written {
                continue;
            }

            let evidence = job.result.ok_or_else(|| {
                ReviewWorkerError::Evidence(format!(
                    "terminal job {} has no review evidence",
                    job.job_id.0
                ))
            })?;

            Self::append_audit(&evidence, audit_path)?;
            queue.mark_audit_written(&job.job_id)?;
        }

        Ok(())
    }

    async fn process_one_locked(&self) -> Result<Option<ReviewJob>, ReviewWorkerError> {
        let Some(job) = self.queue.claim_next()? else {
            return Ok(None);
        };

        let analysis = self.engine.analyze_rules(&job.request);
        let review = self.engine.review(&job.request, &analysis).await;
        let evidence = review.to_evidence(&job.request, &analysis);

        let updated = match evidence.review_status {
            AIReviewStatus::Failed => {
                let error = Self::review_error(&evidence);
                self.queue.fail_with_result(&job.job_id, error, evidence)?
            }

            AIReviewStatus::Completed | AIReviewStatus::NotRequested => {
                self.queue.complete(&job.job_id, evidence)?
            }
        };

        // Queue 已先保存結果。
        // 若稽核寫入失敗，保留 audit_written=false，
        // 下次 Worker 啟動時會再次補寫。
        if let Some(evidence) = &updated.result {
            Self::append_audit(evidence, &self.audit_path)?;
            return Ok(Some(self.queue.mark_audit_written(&updated.job_id)?));
        }

        Ok(Some(updated))
    }

    /// 執行一筆任務。
    /// 本次呼叫持有 Worker 鎖，並在開始時恢復中斷任務。
    pub async fn run_once(&self) -> Result<Option<ReviewJob>, ReviewWorkerError> {
        let _worker_lock = self.acquire_worker_lock()?;

        self.queue.recover_running()?;
        Self::flush_pending_audits(&self.queue, &self.audit_path)?;

        self.process_one_locked().await
    }

    /// 持續處理任務直到 Queue 沒有 Pending 任務。
    /// 整個工作階段只取得一次 Worker 鎖，只恢復一次中斷任務。
    pub async fn run_until_idle(&self) -> Result<Vec<ReviewJob>, ReviewWorkerError> {
        let _worker_lock = self.acquire_worker_lock()?;

        self.queue.recover_running()?;
        Self::flush_pending_audits(&self.queue, &self.audit_path)?;

        let mut completed = Vec::new();

        while let Some(job) = self.process_one_locked().await? {
            completed.push(job);
        }

        Ok(completed)
    }

    pub fn list_jobs(&self) -> Result<Vec<ReviewJob>, ReviewWorkerError> {
        Ok(self.queue.list()?)
    }

    pub fn get_job(&self, id: &ReviewJobId) -> Result<ReviewJob, ReviewWorkerError> {
        Ok(self.queue.get(id)?)
    }

    pub fn is_terminal(job: &ReviewJob) -> bool {
        matches!(
            job.status,
            ReviewJobStatus::Completed | ReviewJobStatus::Failed
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_lock_path() -> PathBuf {
        std::env::temp_dir().join(format!("geo-ai-worker-lock-{}.lock", uuid::Uuid::new_v4()))
    }

    #[test]
    fn prevents_two_workers_from_holding_same_lock() {
        let path = test_lock_path();

        let first = ReviewWorker::acquire_lock(&path).unwrap();

        assert!(matches!(
            ReviewWorker::acquire_lock(&path),
            Err(ReviewWorkerError::WorkerAlreadyRunning)
        ));

        drop(first);

        let second = ReviewWorker::acquire_lock(&path).unwrap();
        drop(second);

        let _ = fs::remove_file(&path);
    }

    fn test_request() -> crate::models::GeoAIRequest {
        crate::models::GeoAIRequest {
            event_id: Some("worker-recovery-test".into()),
            event_type: "flood".into(),
            description: "測試淹水事件".into(),
            latitude: None,
            longitude: None,
            source: Some("unit-test".into()),
        }
    }

    fn test_evidence(status: AIReviewStatus) -> AIReviewEvidence {
        let failed = status == AIReviewStatus::Failed;

        AIReviewEvidence {
            schema_version: "1.0.0".into(),
            event_id: Some("worker-recovery-test".into()),
            review_id: Some(uuid::Uuid::new_v4().to_string()),
            event_type: "flood".into(),
            rust_risk: "High".into(),
            candidate_domains: vec!["flood".into()],
            ai_provider: "LocalQwen".into(),
            model: "test-model".into(),
            escalated: false,
            escalation_reason: None,
            ai_review: if failed {
                None
            } else {
                Some("測試複核完成。".into())
            },
            error: if failed {
                Some("模擬 AI 複核失敗".into())
            } else {
                None
            },
            review_status: status,
            timestamp_unix: 1_800_000_000,
        }
    }

    fn prepare_terminal_job(queue: &ReviewQueue, status: AIReviewStatus) -> ReviewJob {
        let job = ReviewJob::new(test_request());
        queue.enqueue(job.clone()).unwrap();

        let running = queue.claim_next().unwrap().unwrap();
        assert_eq!(running.status, ReviewJobStatus::Running);

        match status {
            AIReviewStatus::Completed | AIReviewStatus::NotRequested => {
                queue.complete(&job.job_id, test_evidence(status)).unwrap()
            }
            AIReviewStatus::Failed => queue
                .fail_with_result(
                    &job.job_id,
                    "模擬 AI 複核失敗".into(),
                    test_evidence(status),
                )
                .unwrap(),
        }
    }

    #[test]
    fn rejects_terminal_job_without_review_evidence() {
        let base = test_lock_path();
        let queue_path = base.with_extension("missing-evidence-queue.jsonl");
        let audit_path = base.with_extension("missing-evidence-audit.jsonl");
        let queue = ReviewQueue::new(&queue_path);

        let job = ReviewJob::new(test_request());
        queue.enqueue(job.clone()).unwrap();

        let running = queue.claim_next().unwrap().unwrap();
        assert_eq!(running.status, ReviewJobStatus::Running);

        queue
            .fail(&job.job_id, "模擬失敗但沒有 Evidence".into())
            .unwrap();

        let error = ReviewWorker::flush_pending_audits(&queue, &audit_path).unwrap_err();

        assert!(matches!(
            error,
            ReviewWorkerError::Evidence(message)
                if message.contains("has no review evidence")
        ));

        let restored = queue.get(&job.job_id).unwrap();
        assert_eq!(restored.status, ReviewJobStatus::Failed);
        assert!(!restored.audit_written);
        assert!(restored.result.is_none());
        assert!(!audit_path.exists());

        let _ = fs::remove_file(&queue_path);
        let _ = fs::remove_file(&audit_path);
    }

    #[test]
    fn audit_conflict_keeps_job_pending_for_audit() {
        let base = test_lock_path();
        let queue_path = base.with_extension("conflict-queue.jsonl");
        let audit_path = base.with_extension("conflict-audit.jsonl");
        let queue = ReviewQueue::new(&queue_path);

        let job = prepare_terminal_job(&queue, AIReviewStatus::Completed);
        let evidence = job.result.as_ref().unwrap();

        let mut conflicting = evidence.clone();
        conflicting.ai_review = Some("不同的 Evidence 內容".to_string());

        conflicting.append_jsonl(&audit_path).unwrap();

        let error = ReviewWorker::flush_pending_audits(&queue, &audit_path).unwrap_err();

        assert!(matches!(error, ReviewWorkerError::Evidence(_)));

        let restored = queue.get(&job.job_id).unwrap();
        assert_eq!(restored.status, ReviewJobStatus::Completed);
        assert!(!restored.audit_written);

        let content = fs::read_to_string(&audit_path).unwrap();
        assert_eq!(content.lines().count(), 1);

        let stored: AIReviewEvidence =
            serde_json::from_str(content.lines().next().unwrap()).unwrap();

        assert_eq!(stored, conflicting);

        let _ = fs::remove_file(&queue_path);
        let _ = fs::remove_file(&audit_path);
    }

    #[test]
    fn recovers_completed_job_audit_after_interruption() {
        let base = test_lock_path();
        let queue_path = base.with_extension("queue.jsonl");
        let audit_path = base.with_extension("audit.jsonl");
        let queue = ReviewQueue::new(&queue_path);

        let job = prepare_terminal_job(&queue, AIReviewStatus::Completed);

        assert!(!job.audit_written);
        assert!(!audit_path.exists());

        ReviewWorker::flush_pending_audits(&queue, &audit_path).unwrap();

        let restored = queue.get(&job.job_id).unwrap();
        assert!(restored.audit_written);
        assert_eq!(restored.status, ReviewJobStatus::Completed);

        let audit = crate::engine::ai_review_audit::audit_ai_review_jsonl(&audit_path).unwrap();
        assert_eq!(audit.valid_records, 1);
        assert!(audit.is_clean());

        // 模擬再次啟動：不得重複追加。
        ReviewWorker::flush_pending_audits(&queue, &audit_path).unwrap();

        let audit = crate::engine::ai_review_audit::audit_ai_review_jsonl(&audit_path).unwrap();
        assert_eq!(audit.records_checked, 1);
        assert!(audit.is_clean());

        let _ = fs::remove_file(&queue_path);
        let _ = fs::remove_file(&audit_path);
    }

    #[test]
    fn recovers_failed_job_audit_after_interruption() {
        let base = test_lock_path();
        let queue_path = base.with_extension("failed-queue.jsonl");
        let audit_path = base.with_extension("failed-audit.jsonl");
        let queue = ReviewQueue::new(&queue_path);

        let job = prepare_terminal_job(&queue, AIReviewStatus::Failed);

        assert!(!job.audit_written);
        assert_eq!(job.status, ReviewJobStatus::Failed);

        ReviewWorker::flush_pending_audits(&queue, &audit_path).unwrap();

        let restored = queue.get(&job.job_id).unwrap();
        assert!(restored.audit_written);
        assert_eq!(restored.status, ReviewJobStatus::Failed);

        let audit = crate::engine::ai_review_audit::audit_ai_review_jsonl(&audit_path).unwrap();
        assert_eq!(audit.valid_records, 1);
        assert!(audit.is_clean());

        ReviewWorker::flush_pending_audits(&queue, &audit_path).unwrap();

        let audit = crate::engine::ai_review_audit::audit_ai_review_jsonl(&audit_path).unwrap();
        assert_eq!(audit.records_checked, 1);
        assert!(audit.is_clean());

        let _ = fs::remove_file(&queue_path);
        let _ = fs::remove_file(&audit_path);
    }

    #[test]
    fn releases_worker_lock_after_file_handle_is_dropped() {
        let path = test_lock_path();

        {
            let _first = ReviewWorker::acquire_lock(&path).unwrap();
        }

        let second = ReviewWorker::acquire_lock(&path).unwrap();
        drop(second);

        let _ = fs::remove_file(&path);
    }
}
