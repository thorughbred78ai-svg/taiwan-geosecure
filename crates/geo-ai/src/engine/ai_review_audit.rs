use crate::engine::hybrid::AIReviewEvidence;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AIReviewEvidenceValidationError {
    pub violations: Vec<String>,
}

/// 驗證 AI Review 狀態與實際紀錄內容是否一致。
///
/// 不修改原始紀錄，也不影響 Rust 風險判定。
pub fn validate_ai_review_evidence(
    evidence: &AIReviewEvidence,
) -> Result<(), AIReviewEvidenceValidationError> {
    let mut violations = Vec::new();

    let provider_valid = matches!(
        evidence.ai_provider.as_str(),
        "LocalQwen" | "GroqCloud" | "None"
    );

    if !provider_valid {
        violations.push("Unknown AI provider".to_string());
    }

    let has_review = evidence
        .ai_review
        .as_deref()
        .is_some_and(|review| !review.trim().is_empty());

    let has_error = evidence
        .error
        .as_deref()
        .is_some_and(|error| !error.trim().is_empty());

    match evidence.review_status {
        crate::engine::hybrid::AIReviewStatus::NotRequested => {
            if evidence.ai_provider != "None" {
                violations.push("NotRequested requires provider None".to_string());
            }

            if evidence.ai_review.is_some() {
                violations.push("NotRequested must not contain an AI review".to_string());
            }

            if evidence.error.is_some() {
                violations.push("NotRequested must not contain an error".to_string());
            }
        }

        crate::engine::hybrid::AIReviewStatus::Completed => {
            if evidence.ai_provider == "None" {
                violations.push("Completed requires an AI provider".to_string());
            }

            if !has_review {
                violations.push("Completed requires a non-empty AI review".to_string());
            }

            // error 可以存在：
            // 例如 Qwen 失敗後 Groq 成功，或 Groq 失敗後保留 Qwen 結果。
        }

        crate::engine::hybrid::AIReviewStatus::Failed => {
            if has_review {
                violations.push("Failed must not contain a valid AI review".to_string());
            }

            if !has_error {
                violations.push("Failed requires a non-empty error".to_string());
            }
        }
    }

    if violations.is_empty() {
        Ok(())
    } else {
        Err(AIReviewEvidenceValidationError { violations })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::hybrid::AIReviewStatus;

    fn evidence(
        status: AIReviewStatus,
        provider: &str,
        review: Option<&str>,
        error: Option<&str>,
    ) -> AIReviewEvidence {
        AIReviewEvidence {
            schema_version: "1.0.0".into(),
            event_id: Some("audit-test-001".into()),
            review_id: Some(uuid::Uuid::new_v4().to_string()),
            event_type: "道路積淹水".into(),
            rust_risk: "High".into(),
            candidate_domains: vec!["Flood".into()],
            ai_provider: provider.into(),
            model: "test-model".into(),
            escalated: false,
            escalation_reason: None,
            ai_review: review.map(str::to_string),
            error: error.map(str::to_string),
            review_status: status,
            timestamp_unix: 1_800_000_000,
        }
    }

    #[test]
    fn accepts_not_requested() {
        let item = evidence(AIReviewStatus::NotRequested, "None", None, None);

        assert!(validate_ai_review_evidence(&item).is_ok());
    }

    #[test]
    fn accepts_completed_review() {
        let item = evidence(
            AIReviewStatus::Completed,
            "LocalQwen",
            Some("目前判斷為高風險。"),
            None,
        );

        assert!(validate_ai_review_evidence(&item).is_ok());
    }

    #[test]
    fn accepts_completed_review_with_fallback_error() {
        let item = evidence(
            AIReviewStatus::Completed,
            "GroqCloud",
            Some("複核完成。"),
            Some("本機 Qwen 失敗，已升級 Groq。"),
        );

        assert!(validate_ai_review_evidence(&item).is_ok());
    }

    #[test]
    fn rejects_completed_without_review() {
        let item = evidence(AIReviewStatus::Completed, "LocalQwen", Some("   "), None);

        assert!(validate_ai_review_evidence(&item).is_err());
    }

    #[test]
    fn accepts_failed_with_error() {
        let item = evidence(
            AIReviewStatus::Failed,
            "None",
            None,
            Some("Qwen 與 Groq 均無法使用。"),
        );

        assert!(validate_ai_review_evidence(&item).is_ok());
    }

    #[test]
    fn rejects_failed_without_error() {
        let item = evidence(AIReviewStatus::Failed, "None", None, None);

        assert!(validate_ai_review_evidence(&item).is_err());
    }

    #[test]
    fn rejects_not_requested_with_review() {
        let item = evidence(
            AIReviewStatus::NotRequested,
            "None",
            Some("不應存在的複核結果"),
            None,
        );

        assert!(validate_ai_review_evidence(&item).is_err());
    }

    #[test]
    fn rejects_not_requested_with_provider() {
        let item = evidence(AIReviewStatus::NotRequested, "LocalQwen", None, None);

        assert!(validate_ai_review_evidence(&item).is_err());
    }

    #[test]
    fn rejects_unknown_provider() {
        let item = evidence(
            AIReviewStatus::Completed,
            "UnknownProvider",
            Some("複核完成。"),
            None,
        );

        assert!(validate_ai_review_evidence(&item).is_err());
    }

    #[test]
    fn rejects_failed_with_review() {
        let item = evidence(
            AIReviewStatus::Failed,
            "LocalQwen",
            Some("複核結果"),
            Some("驗證失敗"),
        );

        assert!(validate_ai_review_evidence(&item).is_err());
    }
}

// ------------------------------------------------------------
// AI Review JSONL Audit
// ------------------------------------------------------------

use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AIReviewAuditIssue {
    pub line: usize,
    pub event_id: Option<String>,
    pub kind: String,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AIReviewAuditReport {
    pub total_lines: usize,
    pub non_empty_lines: usize,
    pub records_checked: usize,
    pub valid_records: usize,
    pub json_errors: usize,
    pub status_failures: usize,
    /// 同一事件出現多筆複核的次數；僅供統計，不視為錯誤。
    pub duplicate_event_ids: usize,
    /// 重複 review_id 的次數；重複複核識別碼屬於稽核錯誤。
    pub duplicate_review_ids: usize,
    /// 缺少 review_id 的舊版 JSONL 紀錄數量。
    pub legacy_records_without_review_id: usize,
    pub issues: Vec<AIReviewAuditIssue>,
}

impl AIReviewAuditReport {
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

/// 逐行稽核 AIReviewEvidence JSONL。
///
/// 此函式只讀取檔案，不修改原始紀錄。
pub fn audit_ai_review_jsonl(path: impl AsRef<Path>) -> std::io::Result<AIReviewAuditReport> {
    use fs2::FileExt;
    use std::fs::OpenOptions;

    let path = path.as_ref();

    // 與 append_jsonl 共用完全相同的 .lock 路徑。
    let mut lock_name = path.as_os_str().to_os_string();
    lock_name.push(".lock");
    let lock_path = std::path::PathBuf::from(lock_name);

    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(lock_path)?;

    // 多個稽核程序可以共享讀取，但會與寫入端獨占鎖互斥。
    FileExt::lock_shared(&lock)?;

    let file = std::fs::File::open(path)?;
    let reader = BufReader::new(file);

    let mut report = AIReviewAuditReport::default();
    let mut event_ids = HashSet::new();
    let mut review_ids = HashSet::new();

    for (index, line_result) in reader.lines().enumerate() {
        let line_number = index + 1;
        report.total_lines += 1;

        let line = line_result?;

        if line.trim().is_empty() {
            continue;
        }

        report.non_empty_lines += 1;

        let evidence: AIReviewEvidence = match serde_json::from_str(&line) {
            Ok(record) => record,
            Err(error) => {
                report.json_errors += 1;
                report.issues.push(AIReviewAuditIssue {
                    line: line_number,
                    event_id: None,
                    kind: "JsonError".into(),
                    message: error.to_string(),
                });
                continue;
            }
        };

        report.records_checked += 1;
        let event_id = evidence.event_id.clone();

        // event_id 是事件識別碼，同一事件允許有多筆 AI 複核。
        // 保留重複次數供統計，但不產生稽核錯誤。
        if let Some(id) = event_id.as_deref().filter(|id| !id.trim().is_empty()) {
            if !event_ids.insert(id.to_string()) {
                report.duplicate_event_ids += 1;
            }
        }

        // review_id 才是每次複核的唯一識別碼。
        match evidence.review_id.as_deref() {
            Some(id) if !id.trim().is_empty() => {
                if !review_ids.insert(id.to_string()) {
                    report.duplicate_review_ids += 1;
                    report.issues.push(AIReviewAuditIssue {
                        line: line_number,
                        event_id: event_id.clone(),
                        kind: "DuplicateReviewId".into(),
                        message: "Duplicate review_id detected".into(),
                    });
                }
            }
            _ => {
                // 舊版 JSONL 沒有 review_id 時，保留讀取相容性。
                report.legacy_records_without_review_id += 1;
            }
        }

        match validate_ai_review_evidence(&evidence) {
            Ok(()) => {
                report.valid_records += 1;
            }
            Err(error) => {
                report.status_failures += 1;
                report.issues.push(AIReviewAuditIssue {
                    line: line_number,
                    event_id,
                    kind: "StatusValidation".into(),
                    message: error.violations.join("; "),
                });
            }
        }
    }

    Ok(report)
}

#[cfg(test)]
mod jsonl_audit_tests {
    use super::*;
    use crate::engine::hybrid::AIReviewStatus;

    fn valid_record(event_id: &str) -> AIReviewEvidence {
        AIReviewEvidence {
            schema_version: "1.0.0".into(),
            event_id: Some(event_id.into()),
            review_id: Some(uuid::Uuid::new_v4().to_string()),
            event_type: "道路積淹水".into(),
            rust_risk: "High".into(),
            candidate_domains: vec!["Flood".into()],
            ai_provider: "LocalQwen".into(),
            model: "qwen3.5:0.8b".into(),
            escalated: false,
            escalation_reason: None,
            ai_review: Some("需要持續監控。".into()),
            error: None,
            review_status: AIReviewStatus::Completed,
            timestamp_unix: 1_800_000_000,
        }
    }

    fn temp_path() -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "geo-ai-review-audit-{}.jsonl",
            uuid::Uuid::new_v4()
        ))
    }

    #[test]
    fn audits_clean_jsonl() {
        let path = temp_path();
        let record = valid_record("event-001");

        std::fs::write(
            &path,
            format!("{}\n", serde_json::to_string(&record).unwrap()),
        )
        .unwrap();

        let report = audit_ai_review_jsonl(&path).unwrap();

        assert!(report.is_clean());
        assert_eq!(report.total_lines, 1);
        assert_eq!(report.records_checked, 1);
        assert_eq!(report.valid_records, 1);
        assert_eq!(report.json_errors, 0);

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn detects_malformed_json_line() {
        let path = temp_path();
        std::fs::write(&path, "{invalid json\n").unwrap();

        let report = audit_ai_review_jsonl(&path).unwrap();

        assert_eq!(report.json_errors, 1);
        assert_eq!(report.issues[0].line, 1);
        assert_eq!(report.issues[0].kind, "JsonError");

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn allows_multiple_reviews_for_same_event() {
        let path = temp_path();
        let first = valid_record("event-multiple-reviews");
        let second = valid_record("event-multiple-reviews");

        assert_ne!(first.review_id, second.review_id);

        let content = format!(
            "{}\n{}\n",
            serde_json::to_string(&first).unwrap(),
            serde_json::to_string(&second).unwrap(),
        );

        std::fs::write(&path, content).unwrap();

        let report = audit_ai_review_jsonl(&path).unwrap();

        assert!(report.is_clean());
        assert_eq!(report.records_checked, 2);
        assert_eq!(report.valid_records, 2);
        assert_eq!(report.duplicate_event_ids, 1);
        assert_eq!(report.duplicate_review_ids, 0);

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn detects_duplicate_review_ids() {
        let path = temp_path();
        let first = valid_record("event-review-001");
        let mut second = valid_record("event-review-002");
        second.review_id = first.review_id.clone();

        let content = format!(
            "{}\n{}\n",
            serde_json::to_string(&first).unwrap(),
            serde_json::to_string(&second).unwrap(),
        );

        std::fs::write(&path, content).unwrap();

        let report = audit_ai_review_jsonl(&path).unwrap();

        assert_eq!(report.records_checked, 2);
        assert_eq!(report.valid_records, 2);
        assert_eq!(report.duplicate_review_ids, 1);
        assert_eq!(report.issues.len(), 1);
        assert_eq!(report.issues[0].line, 2);
        assert_eq!(report.issues[0].kind, "DuplicateReviewId");

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn accepts_legacy_record_without_review_id() {
        let path = temp_path();
        let record = valid_record("event-legacy");

        let mut value = serde_json::to_value(&record).unwrap();
        value.as_object_mut().unwrap().remove("review_id");

        std::fs::write(
            &path,
            format!("{}\n", serde_json::to_string(&value).unwrap()),
        )
        .unwrap();

        let report = audit_ai_review_jsonl(&path).unwrap();

        assert!(report.is_clean());
        assert_eq!(report.records_checked, 1);
        assert_eq!(report.valid_records, 1);
        assert_eq!(report.legacy_records_without_review_id, 1);
        assert_eq!(report.duplicate_review_ids, 0);

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn detects_status_inconsistency() {
        let path = temp_path();
        let mut record = valid_record("event-invalid");

        record.review_status = AIReviewStatus::Failed;
        record.error = None;

        std::fs::write(
            &path,
            format!("{}\n", serde_json::to_string(&record).unwrap()),
        )
        .unwrap();

        let report = audit_ai_review_jsonl(&path).unwrap();

        assert_eq!(report.records_checked, 1);
        assert_eq!(report.status_failures, 1);
        assert_eq!(report.issues[0].kind, "StatusValidation");

        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn reports_correct_line_numbers() {
        let path = temp_path();
        let record = valid_record("event-line-test");

        let content = format!(
            "\n{}\n{{broken}}\n",
            serde_json::to_string(&record).unwrap()
        );

        std::fs::write(&path, content).unwrap();

        let report = audit_ai_review_jsonl(&path).unwrap();

        assert_eq!(report.total_lines, 3);
        assert_eq!(report.non_empty_lines, 2);
        assert_eq!(report.json_errors, 1);
        assert_eq!(report.issues[0].line, 3);

        std::fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod jsonl_audit_lock_tests {
    use super::*;
    use crate::engine::hybrid::AIReviewStatus;
    use fs2::FileExt;
    use std::fs::OpenOptions;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn audit_waits_for_exclusive_writer_lock() {
        let path =
            std::env::temp_dir().join(format!("geo-ai-review-lock-{}.jsonl", uuid::Uuid::new_v4()));

        let record = AIReviewEvidence {
            schema_version: "1.0.0".into(),
            event_id: Some("lock-test-001".into()),
            review_id: Some(uuid::Uuid::new_v4().to_string()),
            event_type: "道路積淹水".into(),
            rust_risk: "High".into(),
            candidate_domains: vec!["Flood".into()],
            ai_provider: "LocalQwen".into(),
            model: "qwen3.5:0.8b".into(),
            escalated: false,
            escalation_reason: None,
            ai_review: Some("鎖定測試完成。".into()),
            error: None,
            review_status: AIReviewStatus::Completed,
            timestamp_unix: 1_800_000_000,
        };

        std::fs::write(
            &path,
            format!("{}\n", serde_json::to_string(&record).unwrap()),
        )
        .unwrap();

        let mut lock_name = path.as_os_str().to_os_string();
        lock_name.push(".lock");
        let lock_path = std::path::PathBuf::from(lock_name);

        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .unwrap();

        // 模擬寫入端持有獨占鎖。
        FileExt::lock_exclusive(&lock).unwrap();

        let audit_path = path.clone();
        let (started_tx, started_rx) = mpsc::channel();
        let (result_tx, result_rx) = mpsc::channel();

        let handle = std::thread::spawn(move || {
            started_tx.send(()).unwrap();

            let result = audit_ai_review_jsonl(&audit_path);
            result_tx.send(result).unwrap();
        });

        started_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("稽核執行緒未啟動");

        // 獨占鎖仍被持有，稽核不應完成。
        let early_result = result_rx.recv_timeout(Duration::from_millis(150));

        // 釋放寫入鎖，讓稽核繼續。
        FileExt::unlock(&lock).unwrap();

        assert!(
            matches!(early_result, Err(mpsc::RecvTimeoutError::Timeout)),
            "稽核沒有等待寫入端釋放獨占鎖"
        );

        let report = result_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("稽核未能在鎖釋放後完成")
            .expect("JSONL 稽核失敗");

        handle.join().expect("稽核執行緒發生 panic");

        assert_eq!(report.records_checked, 1);
        assert_eq!(report.valid_records, 1);
        assert!(report.is_clean());

        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&lock_path).unwrap();
    }
}

#[cfg(test)]
mod jsonl_shared_reader_tests {
    use super::*;
    use crate::engine::hybrid::AIReviewStatus;
    use fs2::FileExt;
    use std::fs::OpenOptions;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn multiple_auditors_can_read_concurrently() {
        let path = std::env::temp_dir().join(format!(
            "geo-ai-review-shared-{}.jsonl",
            uuid::Uuid::new_v4()
        ));

        let record = AIReviewEvidence {
            schema_version: "1.0.0".into(),
            event_id: Some("shared-reader-001".into()),
            review_id: Some(uuid::Uuid::new_v4().to_string()),
            event_type: "道路積淹水".into(),
            rust_risk: "High".into(),
            candidate_domains: vec!["flood".into()],
            ai_provider: "LocalQwen".into(),
            model: "qwen3.5:0.8b".into(),
            escalated: false,
            escalation_reason: None,
            ai_review: Some("共享讀取測試完成。".into()),
            error: None,
            review_status: AIReviewStatus::Completed,
            timestamp_unix: 1_800_000_000,
        };

        std::fs::write(
            &path,
            format!("{}\n", serde_json::to_string(&record).unwrap()),
        )
        .unwrap();

        let mut lock_name = path.as_os_str().to_os_string();
        lock_name.push(".lock");
        let lock_path = std::path::PathBuf::from(lock_name);

        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .unwrap();

        // 主執行緒持有共享鎖；其他稽核者仍應能取得共享鎖。
        FileExt::lock_shared(&lock).unwrap();

        let (result_tx, result_rx) = mpsc::channel();
        let mut handles = Vec::new();

        for reader_id in 0..2 {
            let audit_path = path.clone();
            let tx = result_tx.clone();

            handles.push(std::thread::spawn(move || {
                let result = audit_ai_review_jsonl(&audit_path);
                tx.send((reader_id, result)).unwrap();
            }));
        }

        drop(result_tx);

        let mut completed = 0;

        for _ in 0..2 {
            let (reader_id, result) = result_rx
                .recv_timeout(Duration::from_secs(2))
                .expect("稽核程序互相阻塞，未能在期限內完成");

            let report = result.expect("共享稽核失敗");

            assert_eq!(report.records_checked, 1);
            assert_eq!(report.valid_records, 1);
            assert!(report.is_clean());

            completed += 1;
            println!("稽核程序 {reader_id} 完成");
        }

        for handle in handles {
            handle.join().expect("稽核執行緒發生 panic");
        }

        assert_eq!(completed, 2);

        FileExt::unlock(&lock).unwrap();

        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&lock_path).unwrap();
    }
}
