//! GeoRisk Evidence: standardized, auditable analysis-result records
//! for Taiwan GeoSecure.
//! GeoRisk Evidence：標準化、可稽核的分析結果紀錄。
//! Creator: HHHuang. License: MIT.
//!
//! One record binds everything a reviewer needs to re-check an
//! analysis claim: input dataset ids + versions + integrity refs
//! (GeoTrust manifest hash / SHA-256), algorithm id + version, model
//! id + version (or an explicit not-applicable declaration),
//! parameters, execution timestamp, output reference, bilingual
//! limitations, and uncertainty. The record itself is content-hashed
//! (SHA-256 over canonical sorted-key JSON) so any later edit is
//! detectable.
//!
//! Honesty rules (無法判讀 != 安全): a record that is missing
//! integrity refs, a model version, output hash, limitations, a
//! usable uncertainty statement, or a caller-supplied execution
//! timestamp is still stored, but its status is `cannot_judge` —
//! never "verified", "safe", or "good". Verification only proves the
//! record was not altered after hashing and reports completeness; it
//! does NOT prove the inputs exist, the output is correct, or the
//! analysis conclusion is sound. Nothing here fabricates a verdict.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

pub const SCHEMA_VERSION: &str = "georisk-evidence/1.0";
pub const MAX_RECORDS: usize = 1_000;
pub const MAX_INPUT_DATASETS: usize = 100;
pub const MAX_LIMITATIONS: usize = 50;
pub const MAX_CANONICAL_BYTES: usize = 64 * 1024;

pub const NOTE_EN: &str = "GeoRisk Evidence records are auditable claims, not verdicts: verification proves a record was not altered after hashing and reports completeness only; it does not prove inputs exist, outputs are correct, or conclusions are sound. Missing integrity refs, model version, output hash, limitations, uncertainty, or execution timestamp make the record cannot_judge, never safe/good.";
pub const NOTE_ZH: &str = "GeoRisk Evidence 紀錄是可稽核的主張、不是判定：驗證僅證明紀錄在雜湊後未被竄改並回報完整性，不證明輸入存在、輸出正確或結論成立。缺完整性參照、模型版本、輸出雜湊、限制、不確定性或執行時間戳者標示 cannot_judge，絕不代表安全/良好。";

#[derive(Debug, Clone)]
pub struct EvidenceError {
    pub code: &'static str,
    pub message_zh: String,
    pub message_en: String,
}

impl EvidenceError {
    fn new(code: &'static str, zh: &str, en: &str) -> Self {
        Self {
            code,
            message_zh: zh.into(),
            message_en: en.into(),
        }
    }
    fn invalid(field: &str) -> Self {
        Self {
            code: "invalid_evidence",
            message_zh: format!("欄位無效或缺失：{field}"),
            message_en: format!("invalid or missing field: {field}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BilingualText {
    pub zh: String,
    pub en: String,
}

/// Integrity reference for an input dataset or the output: a GeoTrust
/// manifest hash and/or a plain SHA-256 of the exact bytes, plus an
/// optional locator. A locator alone is not integrity evidence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntegrityRef {
    /// e.g. "geotrust_manifest", "sha256", "uri".
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
}

impl IntegrityRef {
    fn has_hash(&self) -> bool {
        self.sha256.is_some() || self.manifest_hash.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputDataset {
    pub dataset_id: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integrity_ref: Option<IntegrityRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentRef {
    pub id: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutputRef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuantitativeUncertainty {
    pub metric: String,
    pub value: f64,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Uncertainty {
    /// low | medium | high | cannot_judge
    pub level: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantitative: Option<QuantitativeUncertainty>,
}

impl Default for Uncertainty {
    fn default() -> Self {
        Self {
            level: "cannot_judge".into(),
            description_zh: None,
            description_en: None,
            quantitative: None,
        }
    }
}

/// Caller-supplied evidence claim (POST body). Structural problems
/// (empty ids/versions, bad hashes/timestamps) are rejected;
/// evidentiary gaps are accepted but downgrade the record to
/// `cannot_judge` (see module docs).
#[derive(Debug, Clone, Deserialize)]
pub struct EvidenceInput {
    pub title_zh: String,
    pub title_en: String,
    #[serde(default)]
    pub summary_zh: Option<String>,
    #[serde(default)]
    pub summary_en: Option<String>,
    /// Caller's own analysis/run identifier, if any.
    #[serde(default)]
    pub analysis_id: Option<String>,
    pub input_datasets: Vec<InputDataset>,
    pub algorithm: ComponentRef,
    #[serde(default)]
    pub model: Option<ComponentRef>,
    /// Explicit declaration that no model was used. Without either a
    /// model or this declaration, completeness is cannot_judge.
    #[serde(default)]
    pub model_not_applicable: bool,
    /// Must be a JSON object; recorded verbatim (canonicalized for
    /// hashing). An empty object is an explicit "no parameters".
    pub parameters: Value,
    /// RFC 3339 execution time. Omitted = server receipt time is
    /// recorded and labelled as such; execution time stays
    /// cannot_judge rather than being fabricated.
    #[serde(default)]
    pub executed_at: Option<String>,
    #[serde(default)]
    pub executor: Option<String>,
    pub output_ref: OutputRef,
    #[serde(default)]
    pub limitations: Vec<BilingualText>,
    #[serde(default)]
    pub uncertainty: Uncertainty,
    /// evidence_id of a previous record this one supersedes/extends.
    #[serde(default)]
    pub previous_evidence_id: Option<String>,
    #[serde(default)]
    pub demo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletenessCheck {
    pub field: String,
    /// ok | cannot_judge
    pub status: String,
    pub note_zh: String,
    pub note_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceRecord {
    pub schema_version: String,
    /// SHA-256 content hash (see `integrity`); identical claims hash
    /// to the same id regardless of submitter or receipt time.
    pub evidence_id: String,
    /// recorded | cannot_judge
    pub status: String,
    pub demo: bool,
    pub title_zh: String,
    pub title_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis_id: Option<String>,
    pub input_datasets: Vec<InputDataset>,
    pub algorithm: ComponentRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ComponentRef>,
    pub model_not_applicable: bool,
    pub parameters: Value,
    pub execution: Execution,
    pub output_ref: OutputRef,
    pub limitations: Vec<BilingualText>,
    pub uncertainty: Uncertainty,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_evidence_id: Option<String>,
    pub completeness: Completeness,
    pub integrity: Integrity,
    /// Server receipt time (RFC 3339 UTC); excluded from the hash.
    pub recorded_at: String,
    /// API-key identity that submitted the record; excluded from hash.
    pub recorded_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Execution {
    pub executed_at: String,
    /// caller_supplied | server_receipt
    pub timestamp_source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Completeness {
    /// complete | cannot_judge
    pub status: String,
    pub checks: Vec<CompletenessCheck>,
    /// Stable codes of the cannot_judge checks, for filtering.
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Integrity {
    pub algorithm: String,
    pub canonicalization: String,
    pub content_hash: String,
}

pub const CANONICALIZATION: &str = "sha256 of canonical JSON (object keys sorted recursively, compact separators) over schema_version, demo, title_zh/en, summary_zh/en, analysis_id, input_datasets, algorithm, model, model_not_applicable, parameters, execution, output_ref, limitations, uncertainty, previous_evidence_id; excludes evidence_id, status, completeness, integrity, recorded_at, recorded_by";

fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn non_empty(s: &str) -> bool {
    !s.trim().is_empty()
}

fn check_integrity_ref(r: &IntegrityRef, field: &str) -> Result<(), EvidenceError> {
    if !non_empty(&r.kind) {
        return Err(EvidenceError::invalid(field));
    }
    for h in [&r.sha256, &r.manifest_hash].into_iter().flatten() {
        if !is_sha256_hex(h) {
            return Err(EvidenceError::new(
                "invalid_hash",
                "完整性雜湊必須是 64 位小寫十六進位 SHA-256",
                "integrity hash must be 64 lowercase hex chars (SHA-256)",
            ));
        }
    }
    Ok(())
}

/// Validate an RFC 3339 timestamp (date, T, time, Z or ±HH:MM
/// offset; fractional seconds allowed). Naive timestamps are
/// rejected here: an execution time without a timezone is ambiguous
/// evidence, so it is never silently interpreted.
pub fn valid_rfc3339(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 20 {
        return false;
    }
    let digits = |from: usize, to: usize| b[from..to].iter().all(u8::is_ascii_digit);
    let num = |from: usize, to: usize| -> u32 { s[from..to].parse().unwrap_or(u32::MAX) };
    if !(digits(0, 4)
        && b[4] == b'-'
        && digits(5, 7)
        && b[7] == b'-'
        && digits(8, 10)
        && (b[10] == b'T' || b[10] == b't')
        && digits(11, 13)
        && b[13] == b':'
        && digits(14, 16)
        && b[16] == b':'
        && digits(17, 19))
    {
        return false;
    }
    let (year, month, day) = (num(0, 4), num(5, 7), num(8, 10));
    let (hh, mm, ss) = (num(11, 13), num(14, 16), num(17, 19));
    if !(1..=12).contains(&month) || hh > 23 || mm > 59 || ss > 60 {
        return false;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_month = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ][(month - 1) as usize];
    if day == 0 || day > days_in_month {
        return false;
    }
    let rest = &s[19..];
    let rest = if let Some(frac) = rest.strip_prefix('.') {
        let n = frac.bytes().take_while(u8::is_ascii_digit).count();
        if n == 0 {
            return false;
        }
        &frac[n..]
    } else {
        rest
    };
    if rest == "Z" || rest == "z" {
        return true;
    }
    let rb = rest.as_bytes();
    rb.len() == 6
        && (rb[0] == b'+' || rb[0] == b'-')
        && rb[1..3].iter().all(u8::is_ascii_digit)
        && rb[3] == b':'
        && rb[4..6].iter().all(u8::is_ascii_digit)
        && num_offset(rest) <= 23 * 60 + 59
}

fn num_offset(rest: &str) -> u32 {
    let h: u32 = rest[1..3].parse().unwrap_or(99);
    let m: u32 = rest[4..6].parse().unwrap_or(99);
    h * 60 + m
}

/// Unix seconds → RFC 3339 UTC (civil-from-days algorithm).
pub fn rfc3339_utc(unix_secs: i64) -> String {
    let days = unix_secs.div_euclid(86_400);
    let secs = unix_secs.rem_euclid(86_400);
    let (hh, mm, ss) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    // Howard Hinnant's civil_from_days, epoch shifted to 0000-03-01.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Canonical JSON: object keys sorted recursively, compact form.
pub fn canonical_json(v: &Value) -> String {
    match v {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .iter()
                .map(|k| {
                    format!(
                        "{}:{}",
                        serde_json::to_string(k).unwrap_or_default(),
                        canonical_json(&map[*k])
                    )
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(canonical_json).collect();
            format!("[{}]", parts.join(","))
        }
        other => serde_json::to_string(other).unwrap_or_else(|_| "null".into()),
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// The exact content covered by the content hash, as a JSON value.
fn content_value(r: &EvidenceRecord) -> Value {
    json!({
        "schema_version": r.schema_version,
        "demo": r.demo,
        "title_zh": r.title_zh,
        "title_en": r.title_en,
        "summary_zh": r.summary_zh,
        "summary_en": r.summary_en,
        "analysis_id": r.analysis_id,
        "input_datasets": r.input_datasets,
        "algorithm": r.algorithm,
        "model": r.model,
        "model_not_applicable": r.model_not_applicable,
        "parameters": r.parameters,
        "execution": r.execution,
        "output_ref": r.output_ref,
        "limitations": r.limitations,
        "uncertainty": r.uncertainty,
        "previous_evidence_id": r.previous_evidence_id,
    })
}

pub fn content_hash(r: &EvidenceRecord) -> String {
    sha256_hex(canonical_json(&content_value(r)).as_bytes())
}

fn validate_input(input: &EvidenceInput) -> Result<(), EvidenceError> {
    if !non_empty(&input.title_zh) || !non_empty(&input.title_en) {
        return Err(EvidenceError::invalid("title_zh/title_en"));
    }
    if input.input_datasets.is_empty() || input.input_datasets.len() > MAX_INPUT_DATASETS {
        return Err(EvidenceError::invalid("input_datasets"));
    }
    let mut seen = std::collections::HashSet::new();
    for d in &input.input_datasets {
        if !non_empty(&d.dataset_id) || !non_empty(&d.version) {
            return Err(EvidenceError::invalid(
                "input_datasets[].dataset_id/version",
            ));
        }
        if !seen.insert((d.dataset_id.clone(), d.version.clone())) {
            return Err(EvidenceError::new(
                "duplicate_input_dataset",
                "輸入資料集 id+version 重複",
                "duplicate input dataset id+version",
            ));
        }
        if let Some(r) = &d.integrity_ref {
            check_integrity_ref(r, "input_datasets[].integrity_ref")?;
        }
    }
    if !non_empty(&input.algorithm.id) || !non_empty(&input.algorithm.version) {
        return Err(EvidenceError::invalid("algorithm.id/version"));
    }
    if let Some(m) = &input.model {
        if !non_empty(&m.id) || !non_empty(&m.version) {
            return Err(EvidenceError::invalid("model.id/version"));
        }
    }
    if input.model.is_some() && input.model_not_applicable {
        return Err(EvidenceError::new(
            "conflicting_model_declaration",
            "model 與 model_not_applicable 不可同時宣告",
            "model and model_not_applicable cannot both be declared",
        ));
    }
    if !input.parameters.is_object() {
        return Err(EvidenceError::invalid("parameters (must be a JSON object)"));
    }
    if let Some(t) = &input.executed_at {
        if !valid_rfc3339(t) {
            return Err(EvidenceError::new(
                "invalid_executed_at",
                "executed_at 必須是含時區的 RFC 3339 時間戳",
                "executed_at must be an RFC 3339 timestamp with timezone",
            ));
        }
    }
    let out = &input.output_ref;
    if out.id.as_deref().map(non_empty) != Some(true)
        && out.uri.as_deref().map(non_empty) != Some(true)
    {
        return Err(EvidenceError::invalid("output_ref.id/uri"));
    }
    if let Some(h) = &out.sha256 {
        if !is_sha256_hex(h) {
            return Err(EvidenceError::new(
                "invalid_hash",
                "output_ref.sha256 必須是 64 位小寫十六進位 SHA-256",
                "output_ref.sha256 must be 64 lowercase hex chars (SHA-256)",
            ));
        }
    }
    if input.limitations.len() > MAX_LIMITATIONS {
        return Err(EvidenceError::invalid("limitations"));
    }
    for l in &input.limitations {
        if !non_empty(&l.zh) || !non_empty(&l.en) {
            return Err(EvidenceError::invalid("limitations[].zh/en"));
        }
    }
    let u = &input.uncertainty;
    if !matches!(u.level.as_str(), "low" | "medium" | "high" | "cannot_judge") {
        return Err(EvidenceError::invalid(
            "uncertainty.level (low|medium|high|cannot_judge)",
        ));
    }
    if let Some(q) = &u.quantitative {
        if !non_empty(&q.metric) || !non_empty(&q.unit) || !q.value.is_finite() || q.value < 0.0 {
            return Err(EvidenceError::invalid("uncertainty.quantitative"));
        }
    }
    if let Some(p) = &input.previous_evidence_id {
        if !is_sha256_hex(p) {
            return Err(EvidenceError::invalid("previous_evidence_id"));
        }
    }
    Ok(())
}

struct CompletenessInputs<'a> {
    input_datasets: &'a [InputDataset],
    model: &'a Option<ComponentRef>,
    model_not_applicable: bool,
    execution: &'a Execution,
    output_ref: &'a OutputRef,
    limitations: &'a [BilingualText],
    uncertainty: &'a Uncertainty,
    previous_known: Option<bool>,
}

fn completeness(ci: &CompletenessInputs) -> Completeness {
    let CompletenessInputs {
        input_datasets,
        model,
        model_not_applicable,
        execution,
        output_ref,
        limitations,
        uncertainty,
        previous_known,
    } = *ci;
    let mut checks = Vec::new();
    let mut push = |field: &str, ok: bool, zh: &str, en: &str| {
        checks.push(CompletenessCheck {
            field: field.into(),
            status: if ok { "ok" } else { "cannot_judge" }.into(),
            note_zh: zh.into(),
            note_en: en.into(),
        });
    };
    let inputs_hashed = input_datasets
        .iter()
        .all(|d| d.integrity_ref.as_ref().map(|r| r.has_hash()) == Some(true));
    push(
        "input_integrity_refs",
        inputs_hashed,
        "每個輸入資料集皆附 SHA-256／GeoTrust manifest 雜湊",
        "every input dataset carries a SHA-256 / GeoTrust manifest hash",
    );
    push(
        "model_version",
        model.is_some() || model_not_applicable,
        "已宣告模型 id+版本，或明示不適用模型",
        "model id+version declared, or model explicitly not applicable",
    );
    push(
        "execution_timestamp",
        execution.timestamp_source == "caller_supplied",
        "執行時間由呼叫端提供（含時區 RFC 3339）",
        "execution timestamp supplied by caller (RFC 3339 with timezone)",
    );
    push(
        "output_integrity",
        output_ref.sha256.is_some(),
        "輸出附 SHA-256 雜湊",
        "output carries a SHA-256 hash",
    );
    push(
        "limitations",
        !limitations.is_empty(),
        "已列出雙語限制",
        "bilingual limitations listed",
    );
    let uncertainty_ok = uncertainty.level != "cannot_judge"
        && uncertainty.description_zh.as_deref().map(non_empty) == Some(true)
        && uncertainty.description_en.as_deref().map(non_empty) == Some(true);
    push(
        "uncertainty",
        uncertainty_ok,
        "不確定性等級與雙語說明齊全",
        "uncertainty level and bilingual description present",
    );
    if let Some(known) = previous_known {
        push(
            "previous_evidence_link",
            known,
            "previous_evidence_id 指向本儲存中既有紀錄",
            "previous_evidence_id resolves to a record in this store",
        );
    }
    let warnings: Vec<String> = checks
        .iter()
        .filter(|c| c.status == "cannot_judge")
        .map(|c| c.field.clone())
        .collect();
    Completeness {
        status: if warnings.is_empty() {
            "complete"
        } else {
            "cannot_judge"
        }
        .into(),
        checks,
        warnings,
    }
}

/// Build a record from a claim. `now_unix` is the server receipt
/// time; `previous_known` is `Some(bool)` when a previous link was
/// checked against a store, `None` for store-less validation.
pub fn build_record(
    input: EvidenceInput,
    recorded_by: &str,
    now_unix: i64,
    previous_known: Option<bool>,
) -> Result<EvidenceRecord, EvidenceError> {
    validate_input(&input)?;
    let (executed_at, timestamp_source) = match &input.executed_at {
        Some(t) => (t.clone(), "caller_supplied"),
        None => (rfc3339_utc(now_unix), "server_receipt"),
    };
    let execution = Execution {
        executed_at,
        timestamp_source: timestamp_source.into(),
        executor: input.executor.clone(),
    };
    let comp = completeness(&CompletenessInputs {
        input_datasets: &input.input_datasets,
        model: &input.model,
        model_not_applicable: input.model_not_applicable,
        execution: &execution,
        output_ref: &input.output_ref,
        limitations: &input.limitations,
        uncertainty: &input.uncertainty,
        previous_known,
    });
    let mut record = EvidenceRecord {
        schema_version: SCHEMA_VERSION.into(),
        evidence_id: String::new(),
        status: if comp.status == "complete" {
            "recorded"
        } else {
            "cannot_judge"
        }
        .into(),
        demo: input.demo,
        title_zh: input.title_zh,
        title_en: input.title_en,
        summary_zh: input.summary_zh,
        summary_en: input.summary_en,
        analysis_id: input.analysis_id,
        input_datasets: input.input_datasets,
        algorithm: input.algorithm,
        model: input.model,
        model_not_applicable: input.model_not_applicable,
        parameters: input.parameters,
        execution,
        output_ref: input.output_ref,
        limitations: input.limitations,
        uncertainty: input.uncertainty,
        previous_evidence_id: input.previous_evidence_id,
        completeness: comp,
        integrity: Integrity {
            algorithm: "sha256".into(),
            canonicalization: CANONICALIZATION.into(),
            content_hash: String::new(),
        },
        recorded_at: rfc3339_utc(now_unix),
        recorded_by: recorded_by.into(),
    };
    let canonical = canonical_json(&content_value(&record));
    if canonical.len() > MAX_CANONICAL_BYTES {
        return Err(EvidenceError::new(
            "record_too_large",
            "紀錄 canonical JSON 超過 64 KiB 上限",
            "record canonical JSON exceeds the 64 KiB limit",
        ));
    }
    let hash = sha256_hex(canonical.as_bytes());
    record.evidence_id = hash.clone();
    record.integrity.content_hash = hash;
    Ok(record)
}

/// Verify a submitted record: recompute the content hash and the
/// completeness assessment. Proves non-alteration + completeness
/// only — never that the analysis is correct (see NOTE_EN/ZH).
pub fn verify_record(record: &EvidenceRecord) -> Value {
    let recomputed = content_hash(record);
    let hash_match =
        recomputed == record.evidence_id && recomputed == record.integrity.content_hash;
    let comp = completeness(&CompletenessInputs {
        input_datasets: &record.input_datasets,
        model: &record.model,
        model_not_applicable: record.model_not_applicable,
        execution: &record.execution,
        output_ref: &record.output_ref,
        limitations: &record.limitations,
        uncertainty: &record.uncertainty,
        previous_known: None,
    });
    let schema_ok = record.schema_version == SCHEMA_VERSION;
    json!({
        "evidence_id": record.evidence_id,
        "schema_version": record.schema_version,
        "schema_supported": schema_ok,
        "hash_match": hash_match,
        "recomputed_content_hash": recomputed,
        "completeness_status": comp.status,
        "warnings": comp.warnings,
        "checks": comp.checks,
        "status": if hash_match && schema_ok && comp.status == "complete" {
            "verified_complete"
        } else if hash_match && schema_ok {
            "cannot_judge"
        } else {
            "mismatch"
        },
        "note_en": NOTE_EN,
        "note_zh": NOTE_ZH,
    })
}

impl EvidenceRecord {
    pub fn summary_json(&self) -> Value {
        json!({
            "evidence_id": self.evidence_id,
            "status": self.status,
            "demo": self.demo,
            "title_zh": self.title_zh,
            "title_en": self.title_en,
            "analysis_id": self.analysis_id,
            "input_dataset_count": self.input_datasets.len(),
            "input_datasets": self.input_datasets.iter()
                .map(|d| json!({"dataset_id": d.dataset_id, "version": d.version}))
                .collect::<Vec<_>>(),
            "algorithm": {"id": self.algorithm.id, "version": self.algorithm.version},
            "model": self.model.as_ref().map(|m| json!({"id": m.id, "version": m.version})),
            "model_not_applicable": self.model_not_applicable,
            "executed_at": self.execution.executed_at,
            "timestamp_source": self.execution.timestamp_source,
            "uncertainty_level": self.uncertainty.level,
            "completeness_status": self.completeness.status,
            "warnings": self.completeness.warnings,
            "recorded_at": self.recorded_at,
        })
    }
}

/// Bounded in-memory store. Restart resets to the demo seed;
/// persistence is a later stage (same stance as catalog/stream).
#[derive(Default)]
pub struct EvidenceStore {
    records: Vec<EvidenceRecord>,
    index: HashMap<String, usize>,
}

impl EvidenceStore {
    pub fn len(&self) -> usize {
        self.records.len()
    }
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
    pub fn get(&self, id: &str) -> Option<&EvidenceRecord> {
        self.index.get(id).map(|&i| &self.records[i])
    }
    pub fn contains(&self, id: &str) -> bool {
        self.index.contains_key(id)
    }
    pub fn cannot_judge_count(&self) -> usize {
        self.records
            .iter()
            .filter(|r| r.status == "cannot_judge")
            .count()
    }

    /// Insert; identical claims are idempotent (returns the existing
    /// record with `created=false`) because the id is the content
    /// hash. A previous-link that does not resolve downgrades the
    /// stored completeness to cannot_judge.
    pub fn insert(
        &mut self,
        input: EvidenceInput,
        recorded_by: &str,
        now_unix: i64,
    ) -> Result<(EvidenceRecord, bool), EvidenceError> {
        let previous_known = input
            .previous_evidence_id
            .as_deref()
            .map(|p| self.contains(p));
        let record = build_record(input, recorded_by, now_unix, previous_known)?;
        if let Some(existing) = self.get(&record.evidence_id) {
            return Ok((existing.clone(), false));
        }
        if self.records.len() >= MAX_RECORDS {
            return Err(EvidenceError::new(
                "capacity_exceeded",
                "證據紀錄已達容量上限",
                "evidence record capacity exceeded",
            ));
        }
        self.index
            .insert(record.evidence_id.clone(), self.records.len());
        self.records.push(record.clone());
        Ok((record, true))
    }

    pub fn list(&self, status: Option<&str>, q: Option<&str>) -> Vec<Value> {
        let q = q.map(|s| s.to_lowercase());
        self.records
            .iter()
            .filter(|r| status.map(|s| r.status == s).unwrap_or(true))
            .filter(|r| match &q {
                None => true,
                Some(q) => {
                    r.title_zh.to_lowercase().contains(q)
                        || r.title_en.to_lowercase().contains(q)
                        || r.evidence_id.contains(q.as_str())
                        || r.algorithm.id.to_lowercase().contains(q)
                        || r.input_datasets
                            .iter()
                            .any(|d| d.dataset_id.to_lowercase().contains(q))
                }
            })
            .map(|r| r.summary_json())
            .collect()
    }
}

/// One clearly-labelled demo record: format example only, status
/// cannot_judge, no real analysis behind it.
pub fn demo_store() -> EvidenceStore {
    let mut store = EvidenceStore::default();
    let input = EvidenceInput {
        title_zh: "示範證據紀錄（格式範例，非真實分析）".into(),
        title_en: "Demo evidence record (format example, not a real analysis)".into(),
        summary_zh: Some("僅示範欄位格式；無真實輸入、輸出或結論。".into()),
        summary_en: Some("Field-format example only; no real input, output, or conclusion.".into()),
        analysis_id: Some("demo".into()),
        input_datasets: vec![InputDataset {
            dataset_id: "demo-stations".into(),
            version: "demo".into(),
            source_id: None,
            integrity_ref: None,
        }],
        algorithm: ComponentRef {
            id: "demo-algorithm".into(),
            version: "0.0.0-demo".into(),
            uri: None,
        },
        model: None,
        model_not_applicable: false,
        parameters: json!({}),
        executed_at: None,
        executor: None,
        output_ref: OutputRef {
            id: Some("demo-output".into()),
            uri: None,
            sha256: None,
            media_type: None,
        },
        limitations: vec![BilingualText {
            zh: "示範資料，不可用於任何判定。".into(),
            en: "Demo data; must not be used for any judgement.".into(),
        }],
        uncertainty: Uncertainty::default(),
        previous_evidence_id: None,
        demo: true,
    };
    // Fixed receipt time keeps the demo id stable across restarts.
    let _ = store.insert(input, "demo-seed", 1_767_225_600);
    store
}

/// Machine-readable format description (GET /api/evidence/schema).
pub fn schema_json() -> Value {
    let mut fields = Map::new();
    let mut add = |name: &str, required: bool, zh: &str, en: &str| {
        fields.insert(
            name.into(),
            json!({"required": required, "description_zh": zh, "description_en": en}),
        );
    };
    add("title_zh/title_en", true, "雙語標題", "bilingual title");
    add(
        "summary_zh/summary_en",
        false,
        "雙語結果摘要（主張，非判定）",
        "bilingual result summary (a claim, not a verdict)",
    );
    add(
        "analysis_id",
        false,
        "呼叫端分析/執行識別碼",
        "caller analysis/run identifier",
    );
    add(
        "input_datasets[]",
        true,
        "dataset_id + version 必填；integrity_ref（sha256/manifest_hash）缺失則 cannot_judge",
        "dataset_id + version required; missing integrity_ref hash => cannot_judge",
    );
    add(
        "algorithm",
        true,
        "演算法 id + version",
        "algorithm id + version",
    );
    add(
        "model / model_not_applicable",
        false,
        "模型 id + version，或明示不適用；皆缺則 cannot_judge",
        "model id + version, or explicit not-applicable; neither => cannot_judge",
    );
    add(
        "parameters",
        true,
        "參數 JSON 物件（可為空物件表示無參數）",
        "parameters JSON object (empty object = explicitly none)",
    );
    add("executed_at", false, "含時區 RFC 3339 執行時間；缺失以伺服器接收時間標示且 cannot_judge", "RFC 3339 execution time with timezone; omitted => server receipt time labelled, cannot_judge");
    add(
        "executor",
        false,
        "執行者識別（非金鑰）",
        "executor identifier (never a key)",
    );
    add(
        "output_ref",
        true,
        "輸出 id 或 uri；sha256 缺失則 cannot_judge",
        "output id or uri; missing sha256 => cannot_judge",
    );
    add(
        "limitations[]",
        false,
        "雙語限制清單；空清單則 cannot_judge",
        "bilingual limitations; empty => cannot_judge",
    );
    add("uncertainty", false, "level low/medium/high/cannot_judge + 雙語說明 + 可選量化值；不齊全則 cannot_judge", "level low/medium/high/cannot_judge + bilingual description + optional quantitative value; incomplete => cannot_judge");
    add(
        "previous_evidence_id",
        false,
        "前一筆紀錄 evidence_id（鏈結）；無法解析則 cannot_judge",
        "previous record evidence_id (chain link); unresolvable => cannot_judge",
    );
    add("demo", false, "示範資料標記", "demo-data marker");
    json!({
        "schema_version": SCHEMA_VERSION,
        "fields": fields,
        "record_fields": ["schema_version", "evidence_id", "status", "demo",
            "title_zh", "title_en", "summary_zh", "summary_en", "analysis_id",
            "input_datasets", "algorithm", "model", "model_not_applicable",
            "parameters", "execution", "output_ref", "limitations",
            "uncertainty", "previous_evidence_id", "completeness",
            "integrity", "recorded_at", "recorded_by"],
        "status_values": ["recorded", "cannot_judge"],
        "completeness_checks": ["input_integrity_refs", "model_version",
            "execution_timestamp", "output_integrity", "limitations",
            "uncertainty", "previous_evidence_link"],
        "canonicalization": CANONICALIZATION,
        "limits": {
            "max_records": MAX_RECORDS,
            "max_input_datasets": MAX_INPUT_DATASETS,
            "max_limitations": MAX_LIMITATIONS,
            "max_canonical_bytes": MAX_CANONICAL_BYTES,
            "persistence": "in-memory (restart resets to the demo seed)",
        },
        "note_en": NOTE_EN,
        "note_zh": NOTE_ZH,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const HASH_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn complete_input() -> EvidenceInput {
        EvidenceInput {
            title_zh: "桃園淹水風險分析".into(),
            title_en: "Taoyuan flood risk analysis".into(),
            summary_zh: Some("範例摘要".into()),
            summary_en: Some("Example summary".into()),
            analysis_id: Some("run-1".into()),
            input_datasets: vec![InputDataset {
                dataset_id: "flood-potential".into(),
                version: "2026-12".into(),
                source_id: Some("demo-source".into()),
                integrity_ref: Some(IntegrityRef {
                    kind: "geotrust_manifest".into(),
                    sha256: Some(HASH_A.into()),
                    manifest_hash: Some(HASH_B.into()),
                    uri: None,
                }),
            }],
            algorithm: ComponentRef {
                id: "flood-overlay".into(),
                version: "1.2.0".into(),
                uri: None,
            },
            model: Some(ComponentRef {
                id: "rainfall-runoff".into(),
                version: "3.0".into(),
                uri: None,
            }),
            model_not_applicable: false,
            parameters: json!({"threshold_mm": 50, "crs": "CRS84"}),
            executed_at: Some("2026-12-27T10:00:00+08:00".into()),
            executor: Some("analyst-1".into()),
            output_ref: OutputRef {
                id: Some("output-1".into()),
                uri: None,
                sha256: Some(HASH_B.into()),
                media_type: Some("application/geo+json".into()),
            },
            limitations: vec![BilingualText {
                zh: "僅供整備參考。".into(),
                en: "Preparedness reference only.".into(),
            }],
            uncertainty: Uncertainty {
                level: "medium".into(),
                description_zh: Some("雨量站密度有限。".into()),
                description_en: Some("Limited rain-gauge density.".into()),
                quantitative: Some(QuantitativeUncertainty {
                    metric: "rmse".into(),
                    value: 0.35,
                    unit: "m".into(),
                }),
            },
            previous_evidence_id: None,
            demo: false,
        }
    }

    #[test]
    fn complete_record_is_recorded_and_verifies() {
        let r = build_record(complete_input(), "key-1", 1_767_225_600, None).unwrap();
        assert_eq!(r.status, "recorded");
        assert_eq!(r.completeness.status, "complete");
        assert!(r.completeness.warnings.is_empty());
        assert_eq!(r.evidence_id, r.integrity.content_hash);
        assert!(is_sha256_hex(&r.evidence_id));
        let v = verify_record(&r);
        assert_eq!(v["status"], "verified_complete");
        assert_eq!(v["hash_match"], true);
    }

    #[test]
    fn hash_is_key_order_and_submitter_independent() {
        let mut a = complete_input();
        a.parameters = json!({"b": 2, "a": {"y": 1, "x": 2}});
        let mut b = complete_input();
        b.parameters = json!({"a": {"x": 2, "y": 1}, "b": 2});
        let ra = build_record(a, "key-1", 100, None).unwrap();
        let rb = build_record(b, "key-2", 200, None).unwrap();
        assert_eq!(ra.evidence_id, rb.evidence_id);
        assert_ne!(ra.recorded_at, rb.recorded_at);
    }

    #[test]
    fn tampering_breaks_verification() {
        let mut r = build_record(complete_input(), "k", 100, None).unwrap();
        r.title_en = "Edited after the fact".into();
        let v = verify_record(&r);
        assert_eq!(v["hash_match"], false);
        assert_eq!(v["status"], "mismatch");
    }

    #[test]
    fn missing_evidence_is_cannot_judge_never_safe() {
        let mut input = complete_input();
        input.input_datasets[0].integrity_ref = None;
        input.model = None;
        input.executed_at = None;
        input.output_ref.sha256 = None;
        input.limitations = vec![];
        input.uncertainty = Uncertainty::default();
        let r = build_record(input, "k", 1_767_225_600, None).unwrap();
        assert_eq!(r.status, "cannot_judge");
        assert_eq!(r.execution.timestamp_source, "server_receipt");
        for w in [
            "input_integrity_refs",
            "model_version",
            "execution_timestamp",
            "output_integrity",
            "limitations",
            "uncertainty",
        ] {
            assert!(r.completeness.warnings.iter().any(|x| x == w), "{w}");
        }
        let v = verify_record(&r);
        assert_eq!(v["hash_match"], true);
        assert_eq!(v["status"], "cannot_judge");
    }

    #[test]
    fn model_not_applicable_satisfies_model_check() {
        let mut input = complete_input();
        input.model = None;
        input.model_not_applicable = true;
        let r = build_record(input, "k", 100, None).unwrap();
        assert_eq!(r.status, "recorded");
        let mut bad = complete_input();
        bad.model_not_applicable = true;
        assert_eq!(
            build_record(bad, "k", 100, None).unwrap_err().code,
            "conflicting_model_declaration"
        );
    }

    #[test]
    fn structural_problems_are_rejected() {
        let mut input = complete_input();
        input.input_datasets = vec![];
        assert!(build_record(input, "k", 0, None).is_err());
        let mut input = complete_input();
        input.algorithm.version = " ".into();
        assert!(build_record(input, "k", 0, None).is_err());
        let mut input = complete_input();
        input.parameters = json!([1, 2]);
        assert!(build_record(input, "k", 0, None).is_err());
        let mut input = complete_input();
        input.output_ref = OutputRef {
            id: None,
            uri: None,
            sha256: None,
            media_type: None,
        };
        assert!(build_record(input, "k", 0, None).is_err());
        let mut input = complete_input();
        input.input_datasets[0]
            .integrity_ref
            .as_mut()
            .unwrap()
            .sha256 = Some("XYZ".into());
        assert_eq!(
            build_record(input, "k", 0, None).unwrap_err().code,
            "invalid_hash"
        );
        let mut input = complete_input();
        input.uncertainty.level = "safe".into();
        assert!(build_record(input, "k", 0, None).is_err());
        let mut input = complete_input();
        input.uncertainty.quantitative.as_mut().unwrap().value = -1.0;
        assert!(build_record(input, "k", 0, None).is_err());
    }

    #[test]
    fn rfc3339_validation() {
        assert!(valid_rfc3339("2026-12-27T10:00:00+08:00"));
        assert!(valid_rfc3339("2024-02-29T23:59:60Z"));
        assert!(valid_rfc3339("2026-12-27T10:00:00.123Z"));
        assert!(!valid_rfc3339("2026-12-27T10:00:00")); // naive: ambiguous
        assert!(!valid_rfc3339("2023-02-29T10:00:00Z")); // not a leap year
        assert!(!valid_rfc3339("2026-13-01T10:00:00Z"));
        assert!(!valid_rfc3339("2026-12-27 10:00:00Z"));
        assert!(!valid_rfc3339("not-a-time"));
    }

    #[test]
    fn rfc3339_utc_conversion() {
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(1_767_225_600), "2026-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(-1), "1969-12-31T23:59:59Z");
    }

    #[test]
    fn store_idempotent_and_chain_link() {
        let mut store = EvidenceStore::default();
        let (r1, created) = store.insert(complete_input(), "k", 100).unwrap();
        assert!(created);
        let (r2, created) = store.insert(complete_input(), "other", 200).unwrap();
        assert!(!created);
        assert_eq!(r1.evidence_id, r2.evidence_id);
        assert_eq!(store.len(), 1);

        let mut next = complete_input();
        next.analysis_id = Some("run-2".into());
        next.previous_evidence_id = Some(r1.evidence_id.clone());
        let (r3, _) = store.insert(next, "k", 300).unwrap();
        assert_eq!(r3.status, "recorded");

        let mut orphan = complete_input();
        orphan.analysis_id = Some("run-3".into());
        orphan.previous_evidence_id = Some(HASH_A.into());
        let (r4, _) = store.insert(orphan, "k", 400).unwrap();
        assert_eq!(r4.status, "cannot_judge");
        assert!(r4
            .completeness
            .warnings
            .iter()
            .any(|w| w == "previous_evidence_link"));
    }

    #[test]
    fn demo_seed_is_labelled_cannot_judge() {
        let store = demo_store();
        assert_eq!(store.len(), 1);
        assert_eq!(store.cannot_judge_count(), 1);
        let items = store.list(None, None);
        assert_eq!(items[0]["demo"], true);
        assert_eq!(items[0]["status"], "cannot_judge");
        // Stable id across restarts (fixed receipt time, hash excludes it).
        assert_eq!(
            demo_store().list(None, None)[0]["evidence_id"],
            items[0]["evidence_id"]
        );
    }

    #[test]
    fn canonical_json_sorts_keys() {
        assert_eq!(
            canonical_json(&json!({"b": [2, {"d": 1, "c": 2}], "a": 1})),
            "{\"a\":1,\"b\":[2,{\"c\":2,\"d\":1}]}"
        );
    }
}
