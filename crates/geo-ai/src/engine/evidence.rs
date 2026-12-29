use fs2::FileExt;
use georisk_evidence::{verify_record, EvidenceRecord};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum EvidenceStoreError {
    Io(std::io::Error),
    Json(serde_json::Error),
    VerificationFailed(String),
    DuplicateEvidenceId(String),
    CorruptLine {
        line: usize,
        source: serde_json::Error,
    },
}

impl std::fmt::Display for EvidenceStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "Evidence I/O error: {e}"),
            Self::Json(e) => write!(f, "Evidence JSON error: {e}"),
            Self::VerificationFailed(id) => {
                write!(f, "Evidence verification failed: {id}")
            }
            Self::DuplicateEvidenceId(id) => {
                write!(f, "Duplicate Evidence ID: {id}")
            }
            Self::CorruptLine { line, source } => {
                write!(f, "Evidence JSONL corrupted at line {line}: {source}")
            }
        }
    }
}

impl std::error::Error for EvidenceStoreError {}

impl From<std::io::Error> for EvidenceStoreError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

impl From<serde_json::Error> for EvidenceStoreError {
    fn from(value: serde_json::Error) -> Self {
        Self::Json(value)
    }
}

/// EvidenceStore 完整性稽核報告
#[derive(Debug, Serialize)]
pub struct EvidenceAuditReport {
    pub total_lines: usize,
    pub non_empty_lines: usize,
    pub records_checked: usize,
    pub verified_records: usize,
    pub json_errors: usize,
    pub record_errors: usize,
    pub hash_failures: usize,
    pub schema_failures: usize,
    pub duplicate_ids: usize,
    pub issues: Vec<EvidenceAuditIssue>,
}

impl EvidenceAuditReport {
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

/// 單筆稽核異常
#[derive(Debug, Serialize)]
pub struct EvidenceAuditIssue {
    pub line: usize,
    pub evidence_id: Option<String>,
    pub kind: String,
    pub message: String,
}

/// Evidence 歷史鏈稽核報告
#[derive(Debug, Serialize)]
pub struct EvidenceChainReport {
    pub total_records: usize,
    pub linked_records: usize,
    pub root_records: usize,
    pub missing_previous: usize,
    pub forward_references: usize,
    pub self_references: usize,
    pub duplicate_ids: usize,
    pub cycles: usize,
    pub issues: Vec<EvidenceChainIssue>,
}

impl EvidenceChainReport {
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

/// Evidence 歷史鏈異常
#[derive(Debug, Serialize)]
pub struct EvidenceChainIssue {
    pub evidence_id: String,
    pub previous_evidence_id: Option<String>,
    pub kind: String,
    pub message: String,
}

/// JSONL Evidence 檔案整合稽核報告。
#[derive(Debug, Serialize)]
pub struct EvidenceFileAuditReport {
    pub integrity: EvidenceAuditReport,
    pub chain: EvidenceChainReport,
}

impl EvidenceFileAuditReport {
    pub fn is_clean(&self) -> bool {
        self.integrity.is_clean() && self.chain.is_clean()
    }
}

#[derive(Debug, Default)]
pub struct EvidenceStore;

impl EvidenceStore {
    fn lock_path(path: &Path) -> PathBuf {
        let mut name = path.as_os_str().to_os_string();
        name.push(".lock");
        PathBuf::from(name)
    }

    fn acquire_lock(path: &Path) -> Result<File, EvidenceStoreError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(Self::lock_path(path))?;

        FileExt::lock_exclusive(&lock)?;

        Ok(lock)
    }

    fn read_unlocked(path: &Path) -> Result<Vec<EvidenceRecord>, EvidenceStoreError> {
        if !path.exists() {
            return Ok(Vec::new());
        }

        let file = File::open(path)?;
        let reader = BufReader::new(file);
        let mut records = Vec::new();

        for (index, line) in reader.lines().enumerate() {
            let line = line?;

            if line.trim().is_empty() {
                continue;
            }

            let record: EvidenceRecord =
                serde_json::from_str(&line).map_err(|source| EvidenceStoreError::CorruptLine {
                    line: index + 1,
                    source,
                })?;

            let verification = verify_record(&record);

            if verification["hash_match"] != true || verification["schema_supported"] != true {
                return Err(EvidenceStoreError::VerificationFailed(
                    record.evidence_id.clone(),
                ));
            }

            records.push(record);
        }

        Ok(records)
    }

    pub fn append(
        path: impl AsRef<Path>,
        record: &EvidenceRecord,
    ) -> Result<(), EvidenceStoreError> {
        let path = path.as_ref();

        let verification = verify_record(record);

        if verification["hash_match"] != true || verification["schema_supported"] != true {
            return Err(EvidenceStoreError::VerificationFailed(
                record.evidence_id.clone(),
            ));
        }

        let _lock = Self::acquire_lock(path)?;
        let records = Self::read_unlocked(path)?;

        if records
            .iter()
            .any(|existing| existing.evidence_id == record.evidence_id)
        {
            return Err(EvidenceStoreError::DuplicateEvidenceId(
                record.evidence_id.clone(),
            ));
        }

        let mut buffer = serde_json::to_vec(record)?;
        buffer.push(b'\n');

        let mut file = OpenOptions::new().create(true).append(true).open(path)?;

        file.write_all(&buffer)?;
        file.sync_all()?;

        Ok(())
    }

    pub fn load_all(path: impl AsRef<Path>) -> Result<Vec<EvidenceRecord>, EvidenceStoreError> {
        let path = path.as_ref();
        let _lock = Self::acquire_lock(path)?;
        Self::read_unlocked(path)
    }

    /// 檢查 Evidence 歷史關聯，不修改原始紀錄。
    pub fn audit_chain(records: &[EvidenceRecord]) -> EvidenceChainReport {
        use std::collections::{HashMap, HashSet};

        let mut report = EvidenceChainReport {
            total_records: records.len(),
            linked_records: 0,
            root_records: 0,
            missing_previous: 0,
            forward_references: 0,
            self_references: 0,
            duplicate_ids: 0,
            cycles: 0,
            issues: Vec::new(),
        };

        let mut positions = HashMap::new();
        let mut id_counts: HashMap<&str, usize> = HashMap::new();

        // 先統計每個 Evidence ID 出現次數。
        for record in records {
            *id_counts.entry(record.evidence_id.as_str()).or_insert(0) += 1;
        }

        for (id, count) in &id_counts {
            if *count > 1 {
                report.duplicate_ids += count - 1;

                for record in records.iter().filter(|r| r.evidence_id == *id) {
                    report.issues.push(EvidenceChainIssue {
                        evidence_id: record.evidence_id.clone(),
                        previous_evidence_id: record.previous_evidence_id.clone(),
                        kind: "duplicate_id".into(),
                        message: "Evidence ID appears more than once".into(),
                    });
                }
            }
        }

        // 只保留唯一 ID 的位置。
        for (index, record) in records.iter().enumerate() {
            let id = record.evidence_id.as_str();

            if id_counts.get(id) == Some(&1) {
                positions.insert(id, index);
            }
        }

        // 檢查前序是否存在、唯一且順序正確。
        for (index, record) in records.iter().enumerate() {
            let previous = record.previous_evidence_id.as_deref();

            match previous {
                None => {
                    report.root_records += 1;
                }
                Some(previous_id) => {
                    report.linked_records += 1;

                    if previous_id == record.evidence_id {
                        report.self_references += 1;
                        report.issues.push(EvidenceChainIssue {
                            evidence_id: record.evidence_id.clone(),
                            previous_evidence_id: Some(previous_id.into()),
                            kind: "self_reference".into(),
                            message: "Evidence cannot reference itself".into(),
                        });
                    } else {
                        match positions.get(previous_id) {
                            None if id_counts.contains_key(previous_id) => {
                                report.issues.push(EvidenceChainIssue {
                                    evidence_id: record.evidence_id.clone(),
                                    previous_evidence_id: Some(previous_id.into()),
                                    kind: "ambiguous_previous".into(),
                                    message: "Previous Evidence ID is duplicated".into(),
                                });
                            }
                            None => {
                                report.missing_previous += 1;
                                report.issues.push(EvidenceChainIssue {
                                    evidence_id: record.evidence_id.clone(),
                                    previous_evidence_id: Some(previous_id.into()),
                                    kind: "missing_previous".into(),
                                    message: "Previous Evidence does not exist".into(),
                                });
                            }
                            Some(&previous_index) if previous_index >= index => {
                                report.forward_references += 1;
                                report.issues.push(EvidenceChainIssue {
                                    evidence_id: record.evidence_id.clone(),
                                    previous_evidence_id: Some(previous_id.into()),
                                    kind: "forward_reference".into(),
                                    message: "Previous Evidence appears after the current record"
                                        .into(),
                                });
                            }
                            Some(_) => {}
                        }
                    }
                }
            }
        }

        // 建立唯一 ID 的原始引用圖。
        // 保留前向引用，讓 DFS 仍能偵測跨越紀錄順序的循環。
        let mut unique_previous: HashMap<&str, Option<&str>> = HashMap::new();

        for record in records {
            let id = record.evidence_id.as_str();

            if id_counts.get(id) == Some(&1) {
                let previous = record
                    .previous_evidence_id
                    .as_deref()
                    .filter(|previous| *previous != id);

                unique_previous.insert(id, previous);
            }
        }

        // 只建立唯一 ID 的合法歷史前序關係，用於時序檢查。
        let mut valid_previous: HashMap<&str, Option<&str>> = HashMap::new();

        for (index, record) in records.iter().enumerate() {
            let id = record.evidence_id.as_str();

            if id_counts.get(id) != Some(&1) {
                continue;
            }

            let previous = record.previous_evidence_id.as_deref().filter(|previous| {
                previous != &id
                    && positions
                        .get(*previous)
                        .is_some_and(|previous_index| *previous_index < index)
            });

            valid_previous.insert(id, previous);
        }

        // 使用三色 DFS 檢查唯一節點的原始引用圖。
        // 0 = 未訪問，1 = 正在訪問，2 = 已完成
        let mut state: HashMap<&str, u8> = HashMap::new();
        let mut cycle_nodes = HashSet::new();

        fn visit<'a>(
            id: &'a str,
            by_id: &HashMap<&'a str, Option<&'a str>>,
            state: &mut HashMap<&'a str, u8>,
            stack: &mut Vec<&'a str>,
            cycle_nodes: &mut HashSet<&'a str>,
        ) {
            state.insert(id, 1);
            stack.push(id);

            if let Some(Some(previous)) = by_id.get(id) {
                if by_id.contains_key(previous) {
                    match state.get(previous).copied().unwrap_or(0) {
                        0 => visit(previous, by_id, state, stack, cycle_nodes),
                        1 => {
                            if let Some(pos) = stack.iter().position(|node| node == previous) {
                                cycle_nodes.extend(stack[pos..].iter().copied());
                            }
                        }
                        _ => {}
                    }
                }
            }

            stack.pop();
            state.insert(id, 2);
        }

        let mut stack = Vec::new();

        for id in unique_previous.keys().copied() {
            if state.get(id).copied().unwrap_or(0) == 0 {
                visit(
                    id,
                    &unique_previous,
                    &mut state,
                    &mut stack,
                    &mut cycle_nodes,
                );
            }
        }

        report.cycles = cycle_nodes.len();

        for id in cycle_nodes {
            report.issues.push(EvidenceChainIssue {
                evidence_id: id.to_string(),
                previous_evidence_id: unique_previous
                    .get(id)
                    .copied()
                    .flatten()
                    .map(str::to_string),
                kind: "cycle_detected".into(),
                message: "Evidence belongs to a circular history chain".into(),
            });
        }

        report
    }

    /// 逐行稽核 JSONL，不因單筆異常而中止。
    /// 本方法不修改、不修復原始證據。
    pub fn audit(path: impl AsRef<Path>) -> Result<EvidenceAuditReport, EvidenceStoreError> {
        let path = path.as_ref();
        let _lock = Self::acquire_lock(path)?;

        let mut report = EvidenceAuditReport {
            total_lines: 0,
            non_empty_lines: 0,
            records_checked: 0,
            verified_records: 0,
            json_errors: 0,
            record_errors: 0,
            hash_failures: 0,
            schema_failures: 0,
            duplicate_ids: 0,
            issues: Vec::new(),
        };

        if !path.exists() {
            return Ok(report);
        }

        let file = File::open(path)?;
        let reader = BufReader::new(file);
        let mut seen_ids = HashSet::new();

        for (index, line_result) in reader.lines().enumerate() {
            let line_number = index + 1;
            report.total_lines += 1;

            let line = line_result?;

            if line.trim().is_empty() {
                continue;
            }

            report.non_empty_lines += 1;

            let value: Value = match serde_json::from_str(&line) {
                Ok(value) => value,
                Err(error) => {
                    report.json_errors += 1;
                    report.issues.push(EvidenceAuditIssue {
                        line: line_number,
                        evidence_id: None,
                        kind: "json_error".into(),
                        message: error.to_string(),
                    });
                    continue;
                }
            };

            let record: EvidenceRecord = match serde_json::from_value(value) {
                Ok(record) => record,
                Err(error) => {
                    report.record_errors += 1;
                    report.issues.push(EvidenceAuditIssue {
                        line: line_number,
                        evidence_id: None,
                        kind: "record_error".into(),
                        message: error.to_string(),
                    });
                    continue;
                }
            };

            report.records_checked += 1;

            let id = record.evidence_id.clone();

            if !seen_ids.insert(id.clone()) {
                report.duplicate_ids += 1;
                report.issues.push(EvidenceAuditIssue {
                    line: line_number,
                    evidence_id: Some(id.clone()),
                    kind: "duplicate_id".into(),
                    message: "Duplicate Evidence ID".into(),
                });
            }

            let verification = verify_record(&record);
            let hash_match = verification["hash_match"] == true;
            let schema_supported = verification["schema_supported"] == true;

            if !hash_match {
                report.hash_failures += 1;
                report.issues.push(EvidenceAuditIssue {
                    line: line_number,
                    evidence_id: Some(id.clone()),
                    kind: "hash_mismatch".into(),
                    message: "Evidence hash verification failed".into(),
                });
            }

            if !schema_supported {
                report.schema_failures += 1;
                report.issues.push(EvidenceAuditIssue {
                    line: line_number,
                    evidence_id: Some(id.clone()),
                    kind: "unsupported_schema".into(),
                    message: "Evidence schema is not supported".into(),
                });
            }

            if hash_match && schema_supported {
                report.verified_records += 1;
            }
        }

        Ok(report)
    }

    /// 整合稽核整份 JSONL Evidence 檔案。
    ///
    /// 同一把檔案鎖、同一次讀取完成格式與歷史鏈稽核。
    /// 不修改、不修復原始檔案。
    pub fn audit_file(
        path: impl AsRef<Path>,
    ) -> Result<EvidenceFileAuditReport, EvidenceStoreError> {
        let path = path.as_ref();
        let _lock = Self::acquire_lock(path)?;

        let mut integrity = EvidenceAuditReport {
            total_lines: 0,
            non_empty_lines: 0,
            records_checked: 0,
            verified_records: 0,
            json_errors: 0,
            record_errors: 0,
            hash_failures: 0,
            schema_failures: 0,
            duplicate_ids: 0,
            issues: Vec::new(),
        };

        let mut valid_records = Vec::new();
        let mut seen_ids = HashSet::new();

        if path.exists() {
            let file = File::open(path)?;
            let reader = BufReader::new(file);

            for (index, line_result) in reader.lines().enumerate() {
                let line_number = index + 1;
                integrity.total_lines += 1;

                let line = line_result?;

                if line.trim().is_empty() {
                    continue;
                }

                integrity.non_empty_lines += 1;

                let value: Value = match serde_json::from_str(&line) {
                    Ok(value) => value,
                    Err(error) => {
                        integrity.json_errors += 1;
                        integrity.issues.push(EvidenceAuditIssue {
                            line: line_number,
                            evidence_id: None,
                            kind: "json_error".into(),
                            message: error.to_string(),
                        });
                        continue;
                    }
                };

                let record: EvidenceRecord = match serde_json::from_value(value) {
                    Ok(record) => record,
                    Err(error) => {
                        integrity.record_errors += 1;
                        integrity.issues.push(EvidenceAuditIssue {
                            line: line_number,
                            evidence_id: None,
                            kind: "record_error".into(),
                            message: error.to_string(),
                        });
                        continue;
                    }
                };

                integrity.records_checked += 1;

                let id = record.evidence_id.clone();

                if !seen_ids.insert(id.clone()) {
                    integrity.duplicate_ids += 1;
                    integrity.issues.push(EvidenceAuditIssue {
                        line: line_number,
                        evidence_id: Some(id.clone()),
                        kind: "duplicate_id".into(),
                        message: "Duplicate Evidence ID".into(),
                    });
                }

                let verification = verify_record(&record);
                let hash_match = verification["hash_match"] == true;
                let schema_supported = verification["schema_supported"] == true;

                if !hash_match {
                    integrity.hash_failures += 1;
                    integrity.issues.push(EvidenceAuditIssue {
                        line: line_number,
                        evidence_id: Some(id.clone()),
                        kind: "hash_mismatch".into(),
                        message: "Evidence hash verification failed".into(),
                    });
                }

                if !schema_supported {
                    integrity.schema_failures += 1;
                    integrity.issues.push(EvidenceAuditIssue {
                        line: line_number,
                        evidence_id: Some(id.clone()),
                        kind: "unsupported_schema".into(),
                        message: "Evidence schema is not supported".into(),
                    });
                }

                if hash_match && schema_supported {
                    integrity.verified_records += 1;
                    valid_records.push(record);
                }
            }
        }

        let chain = Self::audit_chain(&valid_records);

        Ok(EvidenceFileAuditReport { integrity, chain })
    }

    pub fn verify_all(records: &[EvidenceRecord]) -> Vec<(String, Value)> {
        records
            .iter()
            .map(|record| (record.evidence_id.clone(), verify_record(record)))
            .collect()
    }

    pub fn find_by_id<'a>(
        records: &'a [EvidenceRecord],
        evidence_id: &str,
    ) -> Option<&'a EvidenceRecord> {
        records
            .iter()
            .find(|record| record.evidence_id == evidence_id)
    }
}

// Evidence Audit Summary API
#[derive(Debug, serde::Serialize)]
pub struct EvidenceAuditSummary {
    pub schema_version: String,
    pub status: String,
    pub total_lines: usize,
    pub non_empty_lines: usize,
    pub records_checked: usize,
    pub verified_records: usize,
    pub json_errors: usize,
    pub record_errors: usize,
    pub hash_failures: usize,
    pub schema_failures: usize,
    pub duplicate_ids: usize,
    pub issue_count: usize,
}

impl EvidenceAuditReport {
    /// 將完整稽核報告轉換成輕量化摘要
    pub fn summary(&self) -> EvidenceAuditSummary {
        EvidenceAuditSummary {
            schema_version: "geoai-evidence-audit/1.0".to_string(),
            status: if self.is_clean() {
                "clean".to_string()
            } else {
                "findings_detected".to_string()
            },
            total_lines: self.total_lines,
            non_empty_lines: self.non_empty_lines,
            records_checked: self.records_checked,
            verified_records: self.verified_records,
            json_errors: self.json_errors,
            record_errors: self.record_errors,
            hash_failures: self.hash_failures,
            schema_failures: self.schema_failures,
            duplicate_ids: self.duplicate_ids,
            issue_count: self.issues.len(),
        }
    }
}
