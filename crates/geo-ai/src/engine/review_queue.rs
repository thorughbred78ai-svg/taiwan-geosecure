use crate::engine::hybrid::{AIReviewEvidence, AIReviewStatus};
use crate::engine::review_job::{ReviewJob, ReviewJobId, ReviewJobStatus};
use fs2::FileExt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReviewQueueError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Corrupt queue record at line {line}: {source}")]
    CorruptLine {
        line: usize,
        source: serde_json::Error,
    },

    #[error("Duplicate job ID: {0}")]
    DuplicateJobId(String),

    #[error("Job not found: {0}")]
    JobNotFound(String),

    #[error("Invalid job status for operation: {0}")]
    InvalidStatus(String),
}

/// JSONL 持久化背景複核佇列
///
/// 每次狀態變更追加一筆完整快照。
/// 同一 job_id 的最後一筆紀錄代表目前狀態。
pub struct ReviewQueue {
    path: PathBuf,
}

impl ReviewQueue {
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
        }
    }

    fn lock_path(&self) -> PathBuf {
        let mut name = self.path.as_os_str().to_os_string();
        name.push(".lock");
        PathBuf::from(name)
    }

    fn acquire_lock(&self) -> Result<File, ReviewQueueError> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.lock_path())?;

        FileExt::lock_exclusive(&lock)?;

        Ok(lock)
    }

    fn read_latest_unlocked(&self) -> Result<Vec<ReviewJob>, ReviewQueueError> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }

        let mut file = File::open(&self.path)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;

        let mut jobs: Vec<ReviewJob> = Vec::new();
        let mut line_number = 0usize;
        let mut offset = 0usize;

        while offset < bytes.len() {
            let remaining = &bytes[offset..];
            let has_newline = remaining.contains(&b'\n');

            let line_end = remaining
                .iter()
                .position(|byte| *byte == b'\n')
                .map(|position| offset + position)
                .unwrap_or(bytes.len());

            let line = &bytes[offset..line_end];
            line_number += 1;

            if line.iter().any(|byte| !byte.is_ascii_whitespace()) {
                match serde_json::from_slice::<ReviewJob>(line) {
                    Ok(job) => {
                        if let Some(existing) = jobs
                            .iter_mut()
                            .find(|existing| existing.job_id == job.job_id)
                        {
                            *existing = job;
                        } else {
                            jobs.push(job);
                        }
                    }
                    Err(source) => {
                        if !has_newline && source.is_eof() {
                            // 僅在 JSON 解析器判定輸入提前結束時才修復尾端。
                            let tail = &bytes[offset..];

                            let timestamp = SystemTime::now()
                                .duration_since(UNIX_EPOCH)
                                .unwrap_or_default()
                                .as_nanos();

                            let filename =
                                self.path.file_name().unwrap_or_default().to_string_lossy();

                            let backup_path = self
                                .path
                                .with_file_name(format!("{}.corrupt-tail.{}", filename, timestamp));

                            // create_new 防止覆蓋既有損毀紀錄備份。
                            let mut backup = OpenOptions::new()
                                .write(true)
                                .create_new(true)
                                .open(&backup_path)?;

                            backup.write_all(tail)?;
                            backup.sync_all()?;
                            drop(backup);

                            // 備份完成後才允許截斷原始 Queue。
                            drop(file);

                            let repair = OpenOptions::new().write(true).open(&self.path)?;

                            repair.set_len(offset as u64)?;
                            repair.sync_all()?;

                            return Ok(jobs);
                        }

                        return Err(ReviewQueueError::CorruptLine {
                            line: line_number,
                            source,
                        });
                    }
                }
            }

            offset = if has_newline {
                line_end + 1
            } else {
                bytes.len()
            };
        }

        Ok(jobs)
    }

    fn append_unlocked(&self, job: &ReviewJob) -> Result<(), ReviewQueueError> {
        let mut buffer = serde_json::to_vec(job)?;
        buffer.push(b'\n');

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;

        file.write_all(&buffer)?;
        file.sync_all()?;

        Ok(())
    }

    /// 新增任務
    pub fn enqueue(&self, job: ReviewJob) -> Result<(), ReviewQueueError> {
        let _lock = self.acquire_lock()?;
        let jobs = self.read_latest_unlocked()?;

        if jobs.iter().any(|existing| existing.job_id == job.job_id) {
            return Err(ReviewQueueError::DuplicateJobId(job.job_id.0.clone()));
        }

        if job.status != ReviewJobStatus::Pending {
            return Err(ReviewQueueError::InvalidStatus(
                "new job must be Pending".to_string(),
            ));
        }

        if job.result.is_some()
            || job.audit_written
            || job.last_error.is_some()
            || job.attempts != 0
        {
            return Err(ReviewQueueError::InvalidStatus(
                "new Pending job must not contain previous execution state".to_string(),
            ));
        }

        if job.job_id.0.trim().is_empty() {
            return Err(ReviewQueueError::InvalidStatus(
                "job ID must not be empty".to_string(),
            ));
        }

        self.append_unlocked(&job)
    }

    /// 取得所有任務的最新狀態
    pub fn list(&self) -> Result<Vec<ReviewJob>, ReviewQueueError> {
        let _lock = self.acquire_lock()?;
        self.read_latest_unlocked()
    }

    /// 取得指定任務
    pub fn get(&self, id: &ReviewJobId) -> Result<ReviewJob, ReviewQueueError> {
        let _lock = self.acquire_lock()?;

        self.read_latest_unlocked()?
            .into_iter()
            .find(|job| &job.job_id == id)
            .ok_or_else(|| ReviewQueueError::JobNotFound(id.0.clone()))
    }

    /// 取得下一筆 Pending 任務並標記為 Running。
    ///
    /// 單一 Worker 應循序呼叫此方法。
    pub fn claim_next(&self) -> Result<Option<ReviewJob>, ReviewQueueError> {
        let _lock = self.acquire_lock()?;
        let mut jobs = self.read_latest_unlocked()?;

        let Some(job) = jobs
            .iter_mut()
            .find(|job| job.status == ReviewJobStatus::Pending)
        else {
            return Ok(None);
        };

        job.status = ReviewJobStatus::Running;
        job.attempts = job.attempts.saturating_add(1);
        job.updated_at = current_timestamp();

        let claimed = job.clone();
        self.append_unlocked(&claimed)?;

        Ok(Some(claimed))
    }

    /// 完成任務並保存 AI 複核結果
    pub fn complete(
        &self,
        id: &ReviewJobId,
        result: AIReviewEvidence,
    ) -> Result<ReviewJob, ReviewQueueError> {
        if !matches!(
            result.review_status,
            AIReviewStatus::Completed | AIReviewStatus::NotRequested
        ) {
            return Err(ReviewQueueError::InvalidStatus(
                "complete requires Completed or NotRequested evidence".to_string(),
            ));
        }

        self.update_running_job(id, |job| {
            job.status = ReviewJobStatus::Completed;
            job.last_error = None;
            job.result = Some(result);
        })
    }

    /// 標記任務失敗
    pub fn fail(&self, id: &ReviewJobId, error: String) -> Result<ReviewJob, ReviewQueueError> {
        self.update_running_job(id, |job| {
            job.status = ReviewJobStatus::Failed;
            job.last_error = Some(error);
            job.result = None;
        })
    }

    /// 標記任務失敗，同時保存 AI 複核稽核紀錄
    pub fn fail_with_result(
        &self,
        id: &ReviewJobId,
        error: String,
        result: AIReviewEvidence,
    ) -> Result<ReviewJob, ReviewQueueError> {
        if result.review_status != AIReviewStatus::Failed {
            return Err(ReviewQueueError::InvalidStatus(
                "fail_with_result requires Failed evidence".to_string(),
            ));
        }

        self.update_running_job(id, |job| {
            job.status = ReviewJobStatus::Failed;
            job.last_error = Some(error);
            job.result = Some(result);
        })
    }

    /// 標記任務的 AI Review JSONL 稽核紀錄已成功寫入。
    pub fn mark_audit_written(&self, id: &ReviewJobId) -> Result<ReviewJob, ReviewQueueError> {
        let _lock = self.acquire_lock()?;
        let mut jobs = self.read_latest_unlocked()?;

        let job = jobs
            .iter_mut()
            .find(|job| &job.job_id == id)
            .ok_or_else(|| ReviewQueueError::JobNotFound(id.0.clone()))?;

        if !matches!(
            job.status,
            ReviewJobStatus::Completed | ReviewJobStatus::Failed
        ) {
            return Err(ReviewQueueError::InvalidStatus(format!(
                "job {} is not terminal",
                id.0
            )));
        }

        if job.result.is_none() {
            return Err(ReviewQueueError::InvalidStatus(format!(
                "job {} has no review evidence",
                id.0
            )));
        }

        job.audit_written = true;
        job.updated_at = current_timestamp();

        let updated = job.clone();
        self.append_unlocked(&updated)?;

        Ok(updated)
    }

    fn update_running_job(
        &self,
        id: &ReviewJobId,
        update: impl FnOnce(&mut ReviewJob),
    ) -> Result<ReviewJob, ReviewQueueError> {
        let _lock = self.acquire_lock()?;
        let mut jobs = self.read_latest_unlocked()?;

        let job = jobs
            .iter_mut()
            .find(|job| &job.job_id == id)
            .ok_or_else(|| ReviewQueueError::JobNotFound(id.0.clone()))?;

        if job.status != ReviewJobStatus::Running {
            return Err(ReviewQueueError::InvalidStatus(format!(
                "job {} is not Running",
                id.0
            )));
        }

        update(job);
        job.updated_at = current_timestamp();

        let updated = job.clone();
        self.append_unlocked(&updated)?;

        Ok(updated)
    }

    /// 程序重啟後，將中斷時仍處於 Running 的任務恢復為 Pending。
    pub(crate) fn recover_running(&self) -> Result<usize, ReviewQueueError> {
        let _lock = self.acquire_lock()?;
        let mut jobs = self.read_latest_unlocked()?;
        let mut recovered = 0;

        for job in &mut jobs {
            if job.status == ReviewJobStatus::Running {
                job.status = ReviewJobStatus::Pending;
                job.updated_at = current_timestamp();
                job.last_error = Some("Recovered after worker interruption".to_string());

                self.append_unlocked(job)?;
                recovered += 1;
            }
        }

        Ok(recovered)
    }
}

fn current_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::hybrid::{AIReviewEvidence, AIReviewStatus};
    use crate::models::GeoAIRequest;

    fn test_path() -> PathBuf {
        std::env::temp_dir().join(format!(
            "geo-ai-review-queue-{}.jsonl",
            uuid::Uuid::new_v4()
        ))
    }

    fn sample_request() -> GeoAIRequest {
        GeoAIRequest {
            event_id: Some("queue-test-001".to_string()),
            event_type: "flood".to_string(),
            description: "測試淹水事件".to_string(),
            latitude: Some(25.03),
            longitude: Some(121.56),
            source: Some("unit-test".to_string()),
        }
    }

    #[test]
    fn enqueue_and_load_job() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let job = ReviewJob::new(sample_request());
        let id = job.job_id.clone();

        queue.enqueue(job).unwrap();

        let restored = queue.get(&id).unwrap();

        assert_eq!(restored.status, ReviewJobStatus::Pending);
        assert_eq!(restored.request.event_id.as_deref(), Some("queue-test-001"));

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn rejects_pending_job_with_existing_result() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let mut job = ReviewJob::new(sample_request());

        job.result = Some(sample_evidence(AIReviewStatus::Completed));

        let result = queue.enqueue(job);

        assert!(matches!(result, Err(ReviewQueueError::InvalidStatus(_))));

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn rejects_pending_job_already_marked_audited() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let mut job = ReviewJob::new(sample_request());

        job.audit_written = true;

        let result = queue.enqueue(job);

        assert!(matches!(result, Err(ReviewQueueError::InvalidStatus(_))));

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn rejects_empty_job_id() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let mut job = ReviewJob::new(sample_request());

        job.job_id = ReviewJobId(String::new());

        let result = queue.enqueue(job);

        assert!(matches!(result, Err(ReviewQueueError::InvalidStatus(_))));

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn duplicate_job_is_rejected() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let job = ReviewJob::new(sample_request());

        queue.enqueue(job.clone()).unwrap();

        assert!(matches!(
            queue.enqueue(job),
            Err(ReviewQueueError::DuplicateJobId(_))
        ));

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn claim_next_marks_job_running() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let job = ReviewJob::new(sample_request());

        queue.enqueue(job).unwrap();

        let claimed = queue.claim_next().unwrap().unwrap();

        assert_eq!(claimed.status, ReviewJobStatus::Running);
        assert_eq!(claimed.attempts, 1);
        assert!(queue.claim_next().unwrap().is_none());

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn recovery_returns_running_job_to_pending() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let job = ReviewJob::new(sample_request());

        queue.enqueue(job).unwrap();
        let claimed = queue.claim_next().unwrap().unwrap();

        assert_eq!(claimed.status, ReviewJobStatus::Running);
        assert_eq!(queue.recover_running().unwrap(), 1);

        let restored = queue.get(&claimed.job_id).unwrap();

        assert_eq!(restored.status, ReviewJobStatus::Pending);
        assert_eq!(restored.attempts, 1);
        assert!(restored.last_error.is_some());

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    fn sample_evidence(status: AIReviewStatus) -> AIReviewEvidence {
        let (review, error, provider) = match status {
            AIReviewStatus::Completed => (
                Some("測試複核完成".to_string()),
                None,
                "LocalQwen".to_string(),
            ),
            AIReviewStatus::Failed => (
                None,
                Some("測試複核失敗".to_string()),
                "LocalQwen".to_string(),
            ),
            AIReviewStatus::NotRequested => (None, None, "None".to_string()),
        };

        AIReviewEvidence {
            schema_version: "1.0.0".to_string(),
            event_id: Some("queue-test-001".to_string()),
            review_id: Some(uuid::Uuid::new_v4().to_string()),
            event_type: "flood".to_string(),
            rust_risk: "High".to_string(),
            candidate_domains: vec!["flood".to_string()],
            ai_provider: provider,
            model: "test-model".to_string(),
            escalated: false,
            escalation_reason: None,
            ai_review: review,
            error,
            review_status: status,
            timestamp_unix: current_timestamp(),
        }
    }

    #[test]
    fn complete_rejects_failed_evidence() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let job = ReviewJob::new(sample_request());
        let id = job.job_id.clone();

        queue.enqueue(job).unwrap();
        queue.claim_next().unwrap();

        let result = queue.complete(&id, sample_evidence(AIReviewStatus::Failed));

        assert!(matches!(result, Err(ReviewQueueError::InvalidStatus(_))));

        let restored = queue.get(&id).unwrap();
        assert_eq!(restored.status, ReviewJobStatus::Running);
        assert!(restored.result.is_none());

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn fail_with_result_rejects_completed_evidence() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let job = ReviewJob::new(sample_request());
        let id = job.job_id.clone();

        queue.enqueue(job).unwrap();
        queue.claim_next().unwrap();

        let result = queue.fail_with_result(
            &id,
            "測試複核失敗".to_string(),
            sample_evidence(AIReviewStatus::Completed),
        );

        assert!(matches!(result, Err(ReviewQueueError::InvalidStatus(_))));

        let restored = queue.get(&id).unwrap();
        assert_eq!(restored.status, ReviewJobStatus::Running);
        assert!(restored.result.is_none());

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn marks_completed_job_audit_written() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let job = ReviewJob::new(sample_request());
        let id = job.job_id.clone();

        queue.enqueue(job).unwrap();
        queue.claim_next().unwrap();

        queue
            .complete(&id, sample_evidence(AIReviewStatus::Completed))
            .unwrap();

        let updated = queue.mark_audit_written(&id).unwrap();

        assert_eq!(updated.status, ReviewJobStatus::Completed);
        assert!(updated.audit_written);
        assert!(updated.result.is_some());

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn marks_failed_job_audit_written() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);
        let job = ReviewJob::new(sample_request());
        let id = job.job_id.clone();

        queue.enqueue(job).unwrap();
        queue.claim_next().unwrap();

        queue
            .fail_with_result(
                &id,
                "測試複核失敗".to_string(),
                sample_evidence(AIReviewStatus::Failed),
            )
            .unwrap();

        let updated = queue.mark_audit_written(&id).unwrap();

        assert_eq!(updated.status, ReviewJobStatus::Failed);
        assert!(updated.audit_written);
        assert!(updated.result.is_some());

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn queue_reopens_and_restores_latest_state() {
        let path = test_path();

        let id = {
            let queue = ReviewQueue::new(&path);
            let job = ReviewJob::new(sample_request());
            let id = job.job_id.clone();

            queue.enqueue(job).unwrap();
            queue.claim_next().unwrap();

            id
        };

        let reopened = ReviewQueue::new(&path);
        let restored = reopened.get(&id).unwrap();

        assert_eq!(restored.status, ReviewJobStatus::Running);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn incomplete_tail_is_backed_up_before_repair() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);

        let job = ReviewJob::new(sample_request());
        queue.enqueue(job).unwrap();

        let damaged_tail = b"{\"job_id\":";
        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(damaged_tail).unwrap();
        file.sync_all().unwrap();
        drop(file);

        let restored = queue.list().unwrap();
        assert_eq!(restored.len(), 1);

        let filename = path.file_name().unwrap().to_string_lossy();
        let prefix = format!("{}.corrupt-tail.", filename);

        let backups: Vec<PathBuf> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
            .map(|entry| entry.path())
            .collect();

        assert_eq!(backups.len(), 1);
        assert_eq!(fs::read(&backups[0]).unwrap(), damaged_tail);

        let repaired = fs::read(&path).unwrap();
        assert!(repaired.ends_with(b"\n"));

        for backup in backups {
            let _ = fs::remove_file(backup);
        }

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn incomplete_tail_does_not_remove_previous_jobs() {
        let path = test_path();
        let queue = ReviewQueue::new(&path);

        let first = ReviewJob::new(sample_request());
        let first_id = first.job_id.clone();
        queue.enqueue(first).unwrap();

        let second = ReviewJob::new(sample_request());
        let second_id = second.job_id.clone();
        queue.enqueue(second).unwrap();

        let mut file = OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"{\"job_id\":").unwrap();
        file.sync_all().unwrap();
        drop(file);

        let restored = queue.list().unwrap();

        assert_eq!(restored.len(), 2);
        assert!(restored.iter().any(|job| job.job_id == first_id));
        assert!(restored.iter().any(|job| job.job_id == second_id));

        let filename = path.file_name().unwrap().to_string_lossy();
        let prefix = format!("{}.corrupt-tail.", filename);

        for entry in fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
        {
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                let _ = fs::remove_file(entry.path());
            }
        }

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn complete_json_without_trailing_newline_is_readable() {
        let path = test_path();
        let job = ReviewJob::new(sample_request());
        let expected_id = job.job_id.clone();

        let bytes = serde_json::to_vec(&job).unwrap();
        fs::write(&path, bytes).unwrap();

        let queue = ReviewQueue::new(&path);
        let restored = queue.list().unwrap();

        assert_eq!(restored.len(), 1);
        assert_eq!(restored[0].job_id, expected_id);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn corrupted_middle_line_is_not_automatically_repaired() {
        let path = test_path();

        let mut contents = b"{broken}\n".to_vec();
        let job = ReviewJob::new(sample_request());
        contents.extend(serde_json::to_vec(&job).unwrap());
        contents.push(b'\n');

        fs::write(&path, &contents).unwrap();

        let queue = ReviewQueue::new(&path);
        let result = queue.list();

        assert!(matches!(
            result,
            Err(ReviewQueueError::CorruptLine { line: 1, .. })
        ));

        assert_eq!(fs::read(&path).unwrap(), contents);

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }

    #[test]
    fn malformed_unterminated_tail_is_not_automatically_repaired() {
        let path = test_path();
        let contents = b"{broken}".to_vec();

        fs::write(&path, &contents).unwrap();

        let queue = ReviewQueue::new(&path);
        let result = queue.list();

        assert!(matches!(
            result,
            Err(ReviewQueueError::CorruptLine { line: 1, .. })
        ));

        // 原始損毀資料必須完整保留。
        assert_eq!(fs::read(&path).unwrap(), contents);

        // 不應產生自動修復備份。
        let filename = path.file_name().unwrap().to_string_lossy();
        let prefix = format!("{}.corrupt-tail.", filename);

        let backups: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
            .collect();

        assert!(backups.is_empty());

        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(format!("{}.lock", path.display()));
    }
}
