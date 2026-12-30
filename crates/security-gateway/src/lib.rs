//! Security Gateway: hashed API keys, rate limiting, audit log.
//! 安全閘道：API 金鑰雜湊儲存、token bucket 限流、稽核紀錄。
//! Creator: HHHuang. License: MIT.
//!
//! Keys are stored only as SHA-256 hashes; plaintext keys come from the
//! environment (mode 600 file) and never enter the repo or logs. Audit
//! entries record key id (never the key), path, and decision.
//!
//! Key rotation: `id:key` is the current key; `id~prev:key@<epoch>` is
//! the previous key accepted only until that Unix epoch (overlap
//! window), and `id~next:key` is a staged next key accepted
//! immediately so operators can roll clients over before retiring the
//! current key. Expired previous keys never authenticate.
//! 金鑰輪替：`id:key` 現行；`id~prev:key@<epoch>` 前一把僅接受至該
//! epoch（重疊期）；`id~next:key` 預佈下一把，立即接受以便客戶端
//! 先切換再退役現行金鑰。過期前鑰永不通過。
//!
//! Audit entries form a SHA-256 hash chain (seq + prev_hash +
//! entry_hash). When the ring drops old entries it keeps an anchor
//! (dropped count + last dropped hash) so the retained suffix stays
//! verifiable; truncation is reported, never hidden.
//! 稽核紀錄形成 SHA-256 hash chain；ring 淘汰舊紀錄時保留 anchor
//! （淘汰數＋最後淘汰 hash），保留段仍可驗證，截斷明示不隱藏。

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub fn hash_key(key: &str) -> String {
    let mut h = Sha256::new();
    h.update(key.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Constant-time equality for equal-length hex digests.
fn ct_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes()
        .zip(b.bytes())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

#[derive(Debug, Clone)]
struct KeyEntry {
    id: String,
    hash: String,
    /// current | next | prev
    role: &'static str,
    /// Previous keys stop authenticating after this epoch.
    not_after: Option<i64>,
}

#[derive(Debug, Default)]
pub struct ApiKeys {
    entries: Vec<KeyEntry>,
}

impl ApiKeys {
    /// Parse "id1:key1,id2~prev:oldkey@1893456000,id2~next:newkey"
    /// from environment. Empty = no keys configured (gateway reports
    /// cannot_judge, never fake-auth). Malformed pairs are ignored.
    pub fn from_env_value(raw: &str) -> Self {
        let mut entries = Vec::new();
        for pair in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let Some((id_role, key_part)) = pair.split_once(':') else {
                continue;
            };
            let (id, role) = match id_role.trim().split_once('~') {
                Some((id, "prev")) => (id.trim(), "prev"),
                Some((id, "next")) => (id.trim(), "next"),
                Some(_) => continue,
                None => (id_role.trim(), "current"),
            };
            let (key, not_after) = if role == "prev" {
                match key_part.trim().rsplit_once('@') {
                    Some((k, epoch)) => match epoch.trim().parse::<i64>() {
                        Ok(e) => (k.trim(), Some(e)),
                        Err(_) => continue,
                    },
                    // A previous key without an expiry is a rotation
                    // mistake; refuse it rather than accept forever.
                    None => continue,
                }
            } else {
                (key_part.trim(), None)
            };
            if !id.is_empty() && !key.is_empty() {
                entries.push(KeyEntry {
                    id: id.to_string(),
                    hash: hash_key(key),
                    role,
                    not_after,
                });
            }
        }
        Self { entries }
    }
    pub fn is_configured(&self) -> bool {
        !self.entries.is_empty()
    }
    /// Key ids and roles only (never hashes or plaintext), for
    /// operator rotation status. Sorted for stable output.
    pub fn key_status(&self) -> Vec<(String, &'static str, Option<i64>)> {
        let mut v: Vec<_> = self
            .entries
            .iter()
            .map(|e| (e.id.clone(), e.role, e.not_after))
            .collect();
        v.sort();
        v
    }
    pub fn authenticate(&self, presented: &str) -> Option<String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.authenticate_at(presented, now)
    }
    /// Returns the key_id when the presented key matches a current,
    /// staged-next, or not-yet-expired previous key.
    pub fn authenticate_at(&self, presented: &str, epoch: i64) -> Option<String> {
        if presented.is_empty() {
            return None;
        }
        let digest = hash_key(presented);
        self.entries
            .iter()
            .filter(|e| e.not_after.is_none_or(|exp| epoch <= exp))
            .find(|e| ct_eq(&e.hash, &digest))
            .map(|e| e.id.clone())
    }
}

/// Token bucket per identity. Default: burst 60, refill 1/sec.
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, (f64, Instant)>>,
    pub capacity: f64,
    pub refill_per_sec: f64,
}

impl RateLimiter {
    pub fn new(capacity: f64, refill_per_sec: f64) -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
            capacity,
            refill_per_sec,
        }
    }
    pub fn allow(&self, identity: &str) -> bool {
        self.allow_at(identity, Instant::now())
    }
    pub fn allow_at(&self, identity: &str, now: Instant) -> bool {
        let mut map = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        let (tokens, last) = map
            .entry(identity.to_string())
            .or_insert((self.capacity, now));
        let elapsed = now.duration_since(*last).as_secs_f64();
        *tokens = (*tokens + elapsed * self.refill_per_sec).min(self.capacity);
        *last = now;
        if *tokens >= 1.0 {
            *tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new(60.0, 1.0)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AuditEntry {
    pub seq: u64,
    pub epoch: i64,
    pub identity: String,
    pub method: String,
    pub path: String,
    pub decision: String, // allow | deny_auth | deny_rate | cannot_judge
    pub prev_hash: String,
    pub entry_hash: String,
}

fn audit_hash(
    seq: u64,
    epoch: i64,
    identity: &str,
    method: &str,
    path: &str,
    decision: &str,
    prev_hash: &str,
) -> String {
    hash_key(&format!(
        "{seq}|{epoch}|{identity}|{method}|{path}|{decision}|{prev_hash}"
    ))
}

struct AuditInner {
    entries: VecDeque<AuditEntry>,
    next_seq: u64,
    dropped: u64,
    anchor_hash: String, // hash of last dropped entry; "" before any drop
}

pub struct AuditLog {
    inner: Mutex<AuditInner>,
    capacity: usize,
}

impl AuditLog {
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Mutex::new(AuditInner {
                entries: VecDeque::new(),
                next_seq: 1,
                dropped: 0,
                anchor_hash: String::new(),
            }),
            capacity: capacity.max(1),
        }
    }
    pub fn record(&self, identity: &str, method: &str, path: &str, decision: &str) {
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        self.record_at(epoch, identity, method, path, decision);
    }
    pub fn record_at(&self, epoch: i64, identity: &str, method: &str, path: &str, decision: &str) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        while g.entries.len() >= self.capacity {
            if let Some(old) = g.entries.pop_front() {
                g.dropped += 1;
                g.anchor_hash = old.entry_hash;
            } else {
                break;
            }
        }
        let seq = g.next_seq;
        g.next_seq += 1;
        let prev_hash = g
            .entries
            .back()
            .map(|e| e.entry_hash.clone())
            .unwrap_or_else(|| g.anchor_hash.clone());
        let entry_hash = audit_hash(seq, epoch, identity, method, path, decision, &prev_hash);
        g.entries.push_back(AuditEntry {
            seq,
            epoch,
            identity: identity.into(),
            method: method.into(),
            path: path.into(),
            decision: decision.into(),
            prev_hash,
            entry_hash,
        });
    }
    /// Newest first.
    pub fn recent(&self, limit: usize) -> Vec<AuditEntry> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.entries.iter().rev().take(limit).cloned().collect()
    }
    /// Chronological export for operator persistence / verification.
    pub fn export(&self) -> Vec<AuditEntry> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.entries.iter().cloned().collect()
    }
    /// (dropped_count, anchor_hash) describing ring truncation.
    pub fn anchor(&self) -> (u64, String) {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        (g.dropped, g.anchor_hash.clone())
    }
    /// Verify the retained chain links back to the anchor and every
    /// entry hash recomputes. Proves non-alteration of retained
    /// entries only; dropped history is cannot_judge beyond anchor.
    pub fn verify_chain(&self) -> bool {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        verify_entries(
            &g.entries.iter().cloned().collect::<Vec<_>>(),
            &g.anchor_hash,
        )
    }
    pub fn len(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entries
            .len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Verify an exported chronological entry list against an anchor hash
/// ("" when nothing was dropped).
pub fn verify_entries(entries: &[AuditEntry], anchor_hash: &str) -> bool {
    let mut prev = anchor_hash.to_string();
    let mut prev_seq: Option<u64> = None;
    for e in entries {
        if e.prev_hash != prev {
            return false;
        }
        if prev_seq.is_some_and(|s| e.seq != s + 1) {
            return false;
        }
        if audit_hash(
            e.seq,
            e.epoch,
            &e.identity,
            &e.method,
            &e.path,
            &e.decision,
            &e.prev_hash,
        ) != e.entry_hash
        {
            return false;
        }
        prev = e.entry_hash.clone();
        prev_seq = Some(e.seq);
    }
    true
}

pub const DEFAULT_AUDIT_CAPACITY: usize = 500;

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn keys_hashed_and_authenticate() {
        let keys = ApiKeys::from_env_value("alice:s3cret,bob:hunter2");
        assert!(keys.is_configured());
        assert_eq!(keys.authenticate("s3cret").as_deref(), Some("alice"));
        assert!(keys.authenticate("wrong").is_none());
        assert!(!ApiKeys::from_env_value("").is_configured());
        assert!(!ApiKeys::from_env_value("no-colon").is_configured());
    }

    #[test]
    fn rate_limit_burst_then_refill() {
        let rl = RateLimiter::new(2.0, 1.0);
        let t0 = Instant::now();
        assert!(rl.allow_at("ip", t0));
        assert!(rl.allow_at("ip", t0));
        assert!(!rl.allow_at("ip", t0));
        assert!(rl.allow_at("other", t0));
        assert!(rl.allow_at("ip", t0 + Duration::from_secs(1)));
    }

    #[test]
    fn key_rotation_overlap_and_expiry() {
        let keys = ApiKeys::from_env_value(
            "alice:newkey,alice~prev:oldkey@2000,alice~next:staged,bob~prev:noexpiry",
        );
        assert_eq!(
            keys.authenticate_at("newkey", 3000).as_deref(),
            Some("alice")
        );
        assert_eq!(
            keys.authenticate_at("staged", 3000).as_deref(),
            Some("alice")
        );
        assert_eq!(
            keys.authenticate_at("oldkey", 2000).as_deref(),
            Some("alice")
        );
        assert!(
            keys.authenticate_at("oldkey", 2001).is_none(),
            "expired prev must not authenticate"
        );
        assert!(
            keys.authenticate_at("noexpiry", 1000).is_none(),
            "prev without expiry refused"
        );
        assert_eq!(keys.key_status().len(), 3);
    }

    #[test]
    fn audit_hash_chain_and_anchor_after_truncation() {
        let log = AuditLog::new(2);
        log.record_at(100, "a", "GET", "/ogc", "allow");
        log.record_at(101, "a", "GET", "/api", "deny_auth");
        log.record_at(102, "b", "POST", "/api", "allow");
        assert!(log.verify_chain());
        let (dropped, anchor) = log.anchor();
        assert_eq!(dropped, 1);
        assert!(!anchor.is_empty());
        let mut exported = log.export();
        assert!(verify_entries(&exported, &anchor));
        exported[0].decision = "allow".into(); // tamper
        assert!(!verify_entries(&exported, &anchor));
    }

    #[test]
    fn audit_ring_caps_and_orders() {
        let log = AuditLog::new(2);
        log.record("a", "GET", "/ogc", "allow");
        log.record("a", "GET", "/api", "deny_auth");
        log.record("b", "POST", "/api", "allow");
        assert_eq!(log.len(), 2);
        assert_eq!(log.recent(1)[0].identity, "b");
    }
}
