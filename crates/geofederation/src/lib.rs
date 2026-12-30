//! GeoFederation: declared-peer registry + checksummed snapshots.
//! GeoFederation：宣告式同儕登錄 + 含 checksum 快照。
//! Creator: HHHuang. License: MIT.
//!
//! Honesty / SSRF rule: registering a peer only records what an
//! operator declared. This crate performs NO network fetch and NO
//! live probe, so a peer's availability, identity, and OGC
//! conformance are always `cannot_judge` / `verified: false` here.
//! Never present a declared peer as trusted or certified.
//! 誠實／SSRF 規則：登錄僅記錄操作者宣告；本 crate 不做任何網路
//! 抓取或即時探測，同儕可用性、身分與 OGC 符合性在此恆為
//! `cannot_judge`／`verified: false`，不得宣稱已信任或認證。
//!
//! Persistence: `snapshot_json` / `import_snapshot` provide a
//! versioned, SHA-256-checksummed JSON snapshot an operator can
//! store in a file and re-import after restart. Import is atomic:
//! every peer is validated before any state changes, and a checksum
//! mismatch rejects the whole snapshot (never partially applied).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub const SNAPSHOT_FORMAT: &str = "geofederation-snapshot/1.0";
pub const MAX_PEERS: usize = 256;

/// Capability vocabulary a peer may declare. Declaration only;
/// presence here does not verify the peer implements it.
pub const CAPABILITIES: &[&str] = &[
    "ogc-features",
    "ogc-records",
    "ogc-processes",
    "ogc-tiles",
    "ogc-connected-systems",
    "ogc-edr",
    "geocatalog",
    "geostream",
    "georisk-evidence",
];

pub const NOTE_EN: &str = "Declared peers only: no live probe is performed (SSRF avoidance), so peer availability, identity, and conformance are cannot_judge and verified=false until independently verified by the operator. Snapshots are checksummed JSON for operator-managed persistence; import is atomic.";
pub const NOTE_ZH: &str = "僅宣告式同儕：不做即時探測（避免 SSRF），同儕可用性、身分與符合性在操作者獨立驗證前為 cannot_judge、verified=false。快照為含 checksum 的 JSON，供操作者自行持久化；匯入為原子操作。";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Peer {
    pub id: String,
    pub name_zh: String,
    pub name_en: String,
    /// https base URL, or http on loopback only (local development).
    pub base_url: String,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FederationError {
    pub code: &'static str,
    pub message_zh: String,
    pub message_en: String,
}

impl FederationError {
    fn new(code: &'static str, zh: impl Into<String>, en: impl Into<String>) -> Self {
        Self {
            code,
            message_zh: zh.into(),
            message_en: en.into(),
        }
    }
    pub fn to_json(&self) -> Value {
        json!({"error": self.code, "message_zh": self.message_zh, "message_en": self.message_en})
    }
}

pub type FederationResult<T> = Result<T, FederationError>;

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

/// Validate and normalize a peer base URL. Rejects userinfo, query,
/// fragment, non-https (except loopback http), and whitespace, so a
/// stored peer can never smuggle credentials or a probe target.
pub fn validate_base_url(raw: &str) -> FederationResult<String> {
    let url = raw.trim().trim_end_matches('/');
    let bad =
        |en: &str| FederationError::new("invalid_base_url", "base_url 不合法", en.to_string());
    if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad("base_url must be a non-empty URL without whitespace"));
    }
    if url.contains(['?', '#', '@']) {
        return Err(bad(
            "base_url must not contain userinfo, query, or fragment",
        ));
    }
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| bad("base_url must start with https:// (http only on loopback)"))?;
    let host_port = rest.split('/').next().unwrap_or("");
    if host_port.is_empty() {
        return Err(bad("base_url host is missing"));
    }
    let host = host_port
        .rsplit_once(':')
        .map(|(h, _)| h)
        .unwrap_or(host_port);
    let loopback = matches!(host, "127.0.0.1" | "localhost" | "[::1]");
    match scheme {
        "https" => Ok(url.to_string()),
        "http" if loopback => Ok(url.to_string()),
        _ => Err(bad(
            "base_url must be https:// (http allowed only for 127.0.0.1/localhost/[::1])",
        )),
    }
}

pub fn validate_peer(peer: &Peer) -> FederationResult<Peer> {
    if !valid_id(&peer.id) {
        return Err(FederationError::new(
            "invalid_id",
            "id 須為小寫英數與連字號",
            "id must be lowercase alphanumerics and hyphens, max 64 chars",
        ));
    }
    if peer.name_zh.trim().is_empty() || peer.name_en.trim().is_empty() {
        return Err(FederationError::new(
            "invalid_name",
            "name_zh 與 name_en 皆必填",
            "name_zh and name_en are both required",
        ));
    }
    if peer.capabilities.is_empty() {
        return Err(FederationError::new(
            "invalid_capabilities",
            "capabilities 至少一項",
            "at least one capability is required",
        ));
    }
    let mut caps: Vec<String> = Vec::new();
    for c in &peer.capabilities {
        if !CAPABILITIES.contains(&c.as_str()) {
            return Err(FederationError::new(
                "unknown_capability",
                format!("未知 capability：{c}"),
                format!(
                    "unknown capability: {c}; allowed: {}",
                    CAPABILITIES.join(", ")
                ),
            ));
        }
        if !caps.contains(c) {
            caps.push(c.clone());
        }
    }
    caps.sort();
    Ok(Peer {
        id: peer.id.clone(),
        name_zh: peer.name_zh.trim().to_string(),
        name_en: peer.name_en.trim().to_string(),
        base_url: validate_base_url(&peer.base_url)?,
        capabilities: caps,
    })
}

pub fn peer_json(peer: &Peer) -> Value {
    json!({
        "id": peer.id, "name_zh": peer.name_zh, "name_en": peer.name_en,
        "base_url": peer.base_url, "capabilities": peer.capabilities,
        "declared_only": true, "verified": false,
        "trust_status": "cannot_judge",
        "conformance_claimed": false,
        "note_en": NOTE_EN, "note_zh": NOTE_ZH,
    })
}

#[derive(Debug, Default)]
pub struct FederationRegistry {
    peers: BTreeMap<String, Peer>,
}

impl FederationRegistry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn len(&self) -> usize {
        self.peers.len()
    }
    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }
    pub fn get(&self, id: &str) -> Option<&Peer> {
        self.peers.get(id)
    }
    pub fn list(&self) -> Vec<Value> {
        self.peers.values().map(peer_json).collect()
    }

    pub fn register(&mut self, peer: Peer) -> FederationResult<Peer> {
        let peer = validate_peer(&peer)?;
        if self.peers.contains_key(&peer.id) {
            return Err(FederationError::new(
                "duplicate_peer",
                format!("同儕 {} 已登錄", peer.id),
                format!("peer {} is already registered", peer.id),
            ));
        }
        if self.peers.len() >= MAX_PEERS {
            return Err(FederationError::new(
                "capacity_exceeded",
                "同儕數達上限",
                "peer capacity exceeded",
            ));
        }
        self.peers.insert(peer.id.clone(), peer.clone());
        Ok(peer)
    }

    pub fn remove(&mut self, id: &str) -> FederationResult<Peer> {
        self.peers.remove(id).ok_or_else(|| {
            FederationError::new(
                "unknown_peer",
                format!("同儕 {id} 未登錄"),
                format!("peer {id} is not registered"),
            )
        })
    }

    /// Checksummed snapshot for operator-managed persistence.
    pub fn snapshot_json(&self, exported_epoch: i64) -> Value {
        let peers: Vec<Value> = self
            .peers
            .values()
            .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
            .collect();
        json!({
            "format": SNAPSHOT_FORMAT,
            "exported_epoch": exported_epoch,
            "peers": peers,
            "checksum_sha256": checksum(&peers),
            "note_en": NOTE_EN, "note_zh": NOTE_ZH,
        })
    }

    /// Atomically import a snapshot. `replace=false` merges and
    /// rejects id collisions; checksum/format/peer validation all
    /// happen before any mutation.
    pub fn import_snapshot(&mut self, snap: &Value, replace: bool) -> FederationResult<usize> {
        if snap.get("format").and_then(Value::as_str) != Some(SNAPSHOT_FORMAT) {
            return Err(FederationError::new(
                "invalid_snapshot_format",
                "快照格式不符",
                format!("snapshot format must be {SNAPSHOT_FORMAT}"),
            ));
        }
        let peers_raw = snap.get("peers").and_then(Value::as_array).ok_or_else(|| {
            FederationError::new(
                "invalid_snapshot",
                "快照缺 peers 陣列",
                "snapshot peers array is missing",
            )
        })?;
        let expected = snap
            .get("checksum_sha256")
            .and_then(Value::as_str)
            .unwrap_or("");
        if expected.is_empty() || checksum(peers_raw) != expected {
            return Err(FederationError::new(
                "checksum_mismatch",
                "快照 checksum 不符，整批拒絕",
                "snapshot checksum mismatch; whole snapshot rejected, nothing imported",
            ));
        }
        if peers_raw.len() > MAX_PEERS {
            return Err(FederationError::new(
                "capacity_exceeded",
                "快照同儕數超過上限",
                "snapshot exceeds peer capacity",
            ));
        }
        let mut validated: Vec<Peer> = Vec::new();
        for raw in peers_raw {
            let peer: Peer = serde_json::from_value(raw.clone()).map_err(|e| {
                FederationError::new(
                    "invalid_peer",
                    "快照同儕欄位不合法",
                    format!("invalid peer in snapshot: {e}"),
                )
            })?;
            let peer = validate_peer(&peer)?;
            if validated.iter().any(|p: &Peer| p.id == peer.id) {
                return Err(FederationError::new(
                    "duplicate_peer",
                    format!("快照內同儕 {} 重複", peer.id),
                    format!("duplicate peer {} inside snapshot", peer.id),
                ));
            }
            if !replace && self.peers.contains_key(&peer.id) {
                return Err(FederationError::new(
                    "duplicate_peer",
                    format!("同儕 {} 已登錄（merge 模式拒絕覆寫）", peer.id),
                    format!(
                        "peer {} already registered; merge import never overwrites",
                        peer.id
                    ),
                ));
            }
            validated.push(peer);
        }
        if !replace && self.peers.len() + validated.len() > MAX_PEERS {
            return Err(FederationError::new(
                "capacity_exceeded",
                "匯入後同儕數超過上限",
                "import would exceed peer capacity",
            ));
        }
        if replace {
            self.peers.clear();
        }
        let n = validated.len();
        for p in validated {
            self.peers.insert(p.id.clone(), p);
        }
        Ok(n)
    }
}

fn checksum(peers: &[Value]) -> String {
    // serde_json::Map preserves insertion order only with the
    // preserve_order feature (off by default), so to_string is a
    // canonical sorted-key encoding for these values.
    let canonical = Value::Array(peers.to_vec()).to_string();
    Sha256::digest(canonical.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(id: &str, url: &str) -> Peer {
        Peer {
            id: id.into(),
            name_zh: "同儕".into(),
            name_en: "Peer".into(),
            base_url: url.into(),
            capabilities: vec!["ogc-features".into()],
        }
    }

    #[test]
    fn register_is_declared_only_cannot_judge() {
        let mut r = FederationRegistry::new();
        r.register(peer("water-hub", "http://127.0.0.1:8936/"))
            .unwrap();
        let v = &r.list()[0];
        assert_eq!(v["trust_status"], "cannot_judge");
        assert_eq!(v["verified"], false);
        assert_eq!(v["base_url"], "http://127.0.0.1:8936");
        assert!(r
            .register(peer("water-hub", "https://example.org"))
            .is_err());
    }

    #[test]
    fn rejects_unsafe_urls_and_unknown_capabilities() {
        for url in [
            "http://example.org",
            "https://user:pass@example.org",
            "https://example.org/?x=1",
            "ftp://example.org",
            "https://",
        ] {
            assert!(validate_base_url(url).is_err(), "{url}");
        }
        assert!(validate_base_url("https://example.org/ogc").is_ok());
        let mut p = peer("a", "https://example.org");
        p.capabilities = vec!["teleport".into()];
        assert_eq!(validate_peer(&p).unwrap_err().code, "unknown_capability");
    }

    #[test]
    fn snapshot_roundtrip_and_tamper_rejected_atomically() {
        let mut r = FederationRegistry::new();
        r.register(peer("a", "https://a.example.org")).unwrap();
        let snap = r.snapshot_json(1_700_000_000);
        let mut r2 = FederationRegistry::new();
        assert_eq!(r2.import_snapshot(&snap, false).unwrap(), 1);
        // Merge collision rejected; replace works.
        assert!(r2.import_snapshot(&snap, false).is_err());
        assert_eq!(r2.import_snapshot(&snap, true).unwrap(), 1);
        // Tampered peer without checksum update: whole import rejected.
        let mut bad = snap.clone();
        bad["peers"][0]["base_url"] = json!("https://evil.example.org");
        let mut r3 = FederationRegistry::new();
        assert_eq!(
            r3.import_snapshot(&bad, true).unwrap_err().code,
            "checksum_mismatch"
        );
        assert!(r3.is_empty());
    }
}
