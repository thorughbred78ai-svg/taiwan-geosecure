pub mod ai_review_audit;
pub mod analysis;
pub mod classifier;
pub mod confidence;
pub mod core;
pub mod decision;
pub mod detection;
pub mod evidence;
pub mod hybrid;
pub mod registry;
pub mod review_confidence;
pub mod review_validation;
pub mod router;
pub mod rules;

pub use classifier::{DomainClassifier, DomainRuleResult};
pub use core::GeoAIEngine;
pub use registry::{DomainRegistry, RegistryError};

pub use analysis::AnalysisReport;
pub use hybrid::{
    AIReview, AIReviewEvidence, AIReviewProvider, AIReviewStatus, EscalationReason, HybridAnalysis,
    HybridEngine, HybridError,
};
pub use router::{ReviewRoute, ReviewRouter, RouterConfig};

pub use evidence::{
    EvidenceAuditIssue, EvidenceAuditReport, EvidenceAuditSummary, EvidenceChainIssue,
    EvidenceChainReport, EvidenceFileAuditReport, EvidenceStore, EvidenceStoreError,
};

pub use ai_review_audit::{
    audit_ai_review_jsonl, validate_ai_review_evidence, AIReviewAuditIssue, AIReviewAuditReport,
    AIReviewEvidenceValidationError,
};

pub mod review_job;

pub use review_job::{ReviewJob, ReviewJobId, ReviewJobStatus};

pub mod review_queue;

pub use review_queue::{ReviewQueue, ReviewQueueError};

pub mod review_worker;
pub use review_worker::{ReviewWorker, ReviewWorkerError};
