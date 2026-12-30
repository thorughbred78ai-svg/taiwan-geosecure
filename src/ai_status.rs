// Local AI status / load-adaptive parameters (next-stage batch).
// Creator: HHHuang. License: MIT.
//
// Honest scope: start/stop toggles this service's AI feature gate only;
// it does NOT start or stop the shared Ollama daemon, so other local
// services are never killed from this page. Status probing is a bare
// TCP connect to the Ollama port (no model is loaded, no inference
// runs, no cloud quota is consumed). Load comes from /proc; unreadable
// load is cannot_judge, never reported as idle/safe.

use serde_json::{json, Value};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

pub struct LoadSnapshot {
    pub load1: f64,
    pub load5: f64,
    pub cpus: usize,
    pub mem_total_kb: u64,
    pub mem_available_kb: u64,
}

pub fn load_snapshot() -> Option<LoadSnapshot> {
    let loadavg = std::fs::read_to_string("/proc/loadavg").ok()?;
    let mut it = loadavg.split_whitespace();
    let load1: f64 = it.next()?.parse().ok()?;
    let load5: f64 = it.next()?.parse().ok()?;
    let meminfo = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kb = |key: &str| -> Option<u64> {
        meminfo.lines().find_map(|l| {
            l.strip_prefix(key)?
                .trim()
                .trim_end_matches("kB")
                .trim()
                .parse()
                .ok()
        })
    };
    Some(LoadSnapshot {
        load1,
        load5,
        cpus: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1),
        mem_total_kb: kb("MemTotal:")?,
        mem_available_kb: kb("MemAvailable:")?,
    })
}

/// (tier, model, concurrency, timeout_secs, cloud_escalation_allowed)
pub fn tier_for(load_ratio: f64, mem_available_ratio: f64) -> (&'static str, &'static str, u32, u64, bool) {
    if load_ratio >= 1.0 || mem_available_ratio < 0.15 {
        // Overloaded: defer local inference, never burn cloud quota to
        // compensate; caller should queue and retry (cannot_judge now).
        ("overloaded", "none-deferred", 0, 0, false)
    } else if load_ratio >= 0.5 || mem_available_ratio < 0.30 {
        ("busy", "qwen3.5:0.8b", 1, 30, false)
    } else {
        ("normal", "qwen3.5:2b", 2, 60, true)
    }
}

pub fn ollama_reachable() -> bool {
    let addr: SocketAddr = std::env::var("OLLAMA_ADDR")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or_else(|| "127.0.0.1:11434".parse().expect("static addr"));
    TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

pub fn status_json(enabled: bool) -> Value {
    let reachable = ollama_reachable();
    let (load_json, tier, model, concurrency, timeout, cloud) = match load_snapshot() {
        Some(s) => {
            let load_ratio = s.load1 / s.cpus.max(1) as f64;
            let mem_ratio = if s.mem_total_kb > 0 {
                s.mem_available_kb as f64 / s.mem_total_kb as f64
            } else {
                0.0
            };
            let (tier, model, conc, timeout, cloud) = tier_for(load_ratio, mem_ratio);
            (
                json!({
                    "status": "measured",
                    "load1": s.load1, "load5": s.load5, "cpus": s.cpus,
                    "load_ratio": (load_ratio * 100.0).round() / 100.0,
                    "mem_available_ratio": (mem_ratio * 100.0).round() / 100.0,
                }),
                tier, model, conc, timeout, cloud,
            )
        }
        None => (
            json!({"status": "cannot_judge", "note_zh": "無法讀取系統負載，不代表閒置或安全", "note_en": "System load unreadable; this does not mean idle or safe"}),
            "cannot_judge", "cannot_judge", 0, 0, false,
        ),
    };
    let (model, concurrency, timeout, cloud) = if enabled {
        (model, concurrency, timeout, cloud)
    } else {
        ("none-stopped", 0, 0, false)
    };
    let effective = if !enabled {
        "stopped"
    } else if tier == "overloaded" || tier == "cannot_judge" {
        "deferred"
    } else if !reachable {
        "cannot_judge"
    } else {
        "ready"
    };
    json!({
        "ai_enabled": enabled,
        "effective_state": effective,
        "ollama_reachable": reachable,
        "ollama_probe": "tcp-connect-only-no-inference",
        "load": load_json,
        "load_tier": tier,
        "auto_params": {
            "model": model,
            "max_concurrency": concurrency,
            "timeout_secs": timeout,
            "cloud_escalation_allowed": cloud,
            "confidence_threshold": 0.80,
            "confidential_never_escalates": true,
        },
        "start_stop_scope_zh": "啟動/停止僅切換本服務 AI 功能閘門，不啟停共用 Ollama daemon，避免影響其他本機服務",
        "start_stop_scope_en": "Start/stop toggles this service's AI feature gate only; it does not start or stop the shared Ollama daemon",
        "quota_note_zh": "負載過高時延後本機推論且不升級雲端，避免系統過載與雲端額度消耗；機密資料永不升級雲端",
        "quota_note_en": "When overloaded, local inference is deferred and cloud escalation stays off, avoiding overload and cloud-quota burn; confidential data never escalates",
        "cannot_judge_note": "cannot_judge 不代表安全/良好；AI 輸出需專家最終判斷",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_adapt_to_load_and_memory() {
        assert_eq!(tier_for(0.2, 0.6).0, "normal");
        assert_eq!(tier_for(0.2, 0.6).1, "qwen3.5:2b");
        assert!(tier_for(0.2, 0.6).4);
        assert_eq!(tier_for(0.7, 0.6).0, "busy");
        assert_eq!(tier_for(0.7, 0.6).1, "qwen3.5:0.8b");
        assert!(!tier_for(0.7, 0.6).4);
        assert_eq!(tier_for(0.2, 0.2).0, "busy");
        assert_eq!(tier_for(1.5, 0.6).0, "overloaded");
        assert_eq!(tier_for(1.5, 0.6).2, 0);
        assert_eq!(tier_for(0.2, 0.1).0, "overloaded");
    }

    #[test]
    fn status_shape_is_honest() {
        let v = status_json(false);
        assert_eq!(v["ai_enabled"], false);
        assert_eq!(v["effective_state"], "stopped");
        assert_eq!(v["auto_params"]["confidential_never_escalates"], true);
    }
}
