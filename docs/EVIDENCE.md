# GeoRisk Evidence (v0.7.0) / 可稽核分析結果紀錄

GeoRisk Evidence is a standardized, auditable format for recording
*what an analysis claim rests on*, so a reviewer can re-check it
later: input dataset ids + versions + integrity refs, algorithm
id + version, model id + version (or an explicit not-applicable
declaration), parameters, execution timestamp, output reference,
bilingual limitations, and uncertainty. It records claims; it never
issues a safety verdict.

GeoRisk Evidence 是標準化、可稽核的格式，記錄「分析主張依據什麼」，
供日後複核：輸入資料集 id＋版本＋完整性參照、演算法 id＋版本、
模型 id＋版本（或明示不適用）、參數、執行時間戳、輸出參照、
雙語限制與不確定性。它記錄主張，絕不發出安全判定。

## Record format / 紀錄格式 (`georisk-evidence/1.0`)

| Field | Required | Notes |
|---|---|---|
| `title_zh` / `title_en` | yes | bilingual title |
| `summary_zh` / `summary_en` | no | bilingual result summary (a claim, not a verdict) |
| `analysis_id` | no | caller's analysis/run identifier |
| `input_datasets[]` | yes | `dataset_id` + `version` required; `source_id` optional; `integrity_ref` = `{kind, sha256?, manifest_hash?, uri?}` (GeoTrust manifest hash and/or SHA-256 of exact bytes) |
| `algorithm` | yes | `{id, version, uri?}` |
| `model` / `model_not_applicable` | one of | model `{id, version, uri?}`, or explicit `model_not_applicable: true`; neither ⇒ cannot_judge; both ⇒ 400 |
| `parameters` | yes | JSON object, recorded verbatim; `{}` = explicitly no parameters |
| `executed_at` | no | RFC 3339 **with timezone**; naive timestamps are rejected (400), never interpreted. Omitted ⇒ server receipt time recorded with `timestamp_source: "server_receipt"` and completeness cannot_judge — execution time is never fabricated |
| `executor` | no | executor identifier (never a key) |
| `output_ref` | yes | `{id? , uri?, sha256?, media_type?}`; id or uri required |
| `limitations[]` | no | bilingual `{zh, en}` entries; empty ⇒ cannot_judge |
| `uncertainty` | no | `{level: low\|medium\|high\|cannot_judge, description_zh, description_en, quantitative?: {metric, value ≥ 0, unit}}`; incomplete ⇒ cannot_judge |
| `previous_evidence_id` | no | chain link to a prior record; unresolvable in this store ⇒ cannot_judge |
| `demo` | no | demo-data marker |

Server-added fields: `schema_version`, `evidence_id`, `status`
(`recorded` | `cannot_judge`), `execution {executed_at,
timestamp_source, executor}`, `completeness {status, checks[],
warnings[]}`, `integrity {algorithm, canonicalization,
content_hash}`, `recorded_at` (server receipt, RFC 3339 UTC),
`recorded_by` (API-key identity, never the key).

`evidence_id` is the SHA-256 content hash over canonical JSON
(object keys sorted recursively, compact separators) of the claim
fields, excluding `evidence_id`, `status`, `completeness`,
`integrity`, `recorded_at`, and `recorded_by`. Identical claims
therefore hash to the same id regardless of submitter or receipt
time, and re-submitting one is idempotent (`200`, `created:false`;
first submission `201`).

## Completeness / 完整性 (cannot_judge, never safe)

Structural problems are rejected with 400 (empty ids/versions, no
input datasets, duplicate dataset id+version, malformed SHA-256,
non-object parameters, naive/invalid `executed_at`, output ref
without id/uri, unknown uncertainty level, negative quantitative
uncertainty, one-language limitation). Evidentiary gaps are
accepted but stored as `status: "cannot_judge"` with stable warning
codes — never "verified", "safe", or "good":

- `input_integrity_refs` — some input lacks a sha256/manifest_hash
- `model_version` — neither model nor not-applicable declared
- `execution_timestamp` — `executed_at` omitted (server receipt only)
- `output_integrity` — output has no sha256
- `limitations` — empty limitations list
- `uncertainty` — level cannot_judge or missing bilingual description
- `previous_evidence_link` — previous id not in this store

## API

Reads are public on loopback; writes require `x-api-key`
(503 `cannot_judge` when keys are unconfigured, 401 wrong key):

| Method | Path | Notes |
|---|---|---|
| GET | `/api/evidence` | module info, counts, format summary (bilingual) |
| GET | `/api/evidence/schema` | machine-readable format description |
| GET | `/api/evidence/records?status=&q=&limit=&offset=` | summaries |
| GET | `/api/evidence/records/{id}` | full record; unknown id ⇒ 404 cannot_judge |
| POST | `/api/evidence/records` | create (201) or idempotent re-submit (200) |
| POST | `/api/evidence/validate` | dry-run: hash + completeness, not stored |
| POST | `/api/evidence/verify` | submit a record ⇒ `verified_complete` / `cannot_judge` / `mismatch` |

## Honest limits / 誠實限制

- Verification proves only that a record was not altered after
  hashing and reports its completeness. It does **not** prove the
  input datasets exist, the output matches its hash, the algorithm
  ran, or the conclusion is sound — reviewers must still check
  those against GeoCatalog/GeoTrust and the output itself.
- 驗證僅證明紀錄在雜湊後未被竄改並回報完整性；不證明輸入資料集
  存在、輸出與雜湊相符、演算法確實執行或結論成立——複核者仍須
  對照 GeoCatalog/GeoTrust 與輸出本身查證。
- In-memory store (max 1,000 records, canonical record ≤ 64 KiB);
  restart resets to one labelled demo record (status
  `cannot_judge`, no real analysis). Persistence/federation are
  later stages. 記憶體內儲存（上限 1,000 筆、canonical 紀錄
  ≤ 64 KiB）；重啟回復一筆標示示範紀錄（cannot_judge，非真實
  分析）。持久化/聯邦為後續階段。
- No external standard or certification is claimed; the format is
  this project's own (`georisk-evidence/1.0`), designed to compose
  with GeoTrust manifests and GeoCatalog dataset versions.
  不宣稱任何外部標準或認證；格式為本專案自訂
  （`georisk-evidence/1.0`），設計上與 GeoTrust manifest 及
  GeoCatalog 資料集版本互通。
