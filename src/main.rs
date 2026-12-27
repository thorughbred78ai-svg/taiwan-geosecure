// Taiwan GeoSecure / 台灣 GeoSecure 地理空間資料基礎設施
// Creator: HHHuang. License: MIT.
//
// Foundation modules (v0.1.0):
//   - GeoTrust (crates/geotrust): SHA-256 manifests, verification,
//     provenance hash chain.
//   - OGC API Features (crates/ogc-features): landing page,
//     conformance, collections, items (bbox + pagination, CRS84).
//   - Security Gateway (crates/security-gateway): hashed API keys,
//     token-bucket rate limiting, audit ring buffer.
// Server: axum, mimalloc, systemd socket activation (fd 3) or direct
// bind BIND_ADDR > PORT > 127.0.0.1:8937, idle exit 600s, graceful
// shutdown, bind failure exits 1 (no panic/SIGABRT coredump).
// Demo collections are labelled demo/sample; no fabricated official
// data. 無法判讀 != 安全: unconfigured keys report cannot_judge.

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::Html,
    routing::{get, post},
    Json, Router,
};
use ogc_features::{feature_collection_json, query_features, Bbox, Collection, Feature, PageQuery};
use security_gateway::{ApiKeys, AuditLog, RateLimiter, DEFAULT_AUDIT_CAPACITY};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const SERVICE: &str = "taiwan-geosecure";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_PORT: u16 = 8937;
const INDEX: &str = include_str!("index.html");

struct AppState {
    started: Instant,
    activity: Mutex<Instant>,
    keys: ApiKeys,
    limiter: RateLimiter,
    audit: AuditLog,
    collections: Vec<(Collection, Vec<Feature>)>,
}

type Shared = Arc<AppState>;

fn demo_collections() -> Vec<(Collection, Vec<Feature>)> {
    vec![(
        Collection {
            id: "demo-stations".into(),
            title: "示範站點（範例資料，非官方）".into(),
            title_en: "Demo stations (sample data, not official)".into(),
            description: "v0.1.0 示範 collection，用於驗證 OGC 查詢；非任何機關即時資料。".into(),
            description_en:
                "v0.1.0 demo collection for OGC query verification; not live agency data.".into(),
            extent_bbox: Some([119.0, 21.5, 122.5, 25.5]),
        },
        vec![
            Feature::point(
                "demo-taipei",
                121.5654,
                25.0330,
                json!({"name_zh":"示範站-台北","name_en":"Demo Taipei","demo":true}),
            ),
            Feature::point(
                "demo-taoyuan",
                121.3010,
                24.9936,
                json!({"name_zh":"示範站-桃園","name_en":"Demo Taoyuan","demo":true}),
            ),
            Feature::point(
                "demo-kaohsiung",
                120.3014,
                22.6273,
                json!({"name_zh":"示範站-高雄","name_en":"Demo Kaohsiung","demo":true}),
            ),
            Feature {
                id: "demo-unknown".into(),
                geometry: Value::Null,
                properties: json!({"name_zh":"示範站-座標未知","name_en":"Demo unknown position","demo":true,"status":"cannot_judge"}),
            },
        ],
    )]
}

fn resolve_bind(bind_addr: Option<&str>, port: Option<&str>, default_port: u16) -> String {
    if let Some(addr) = bind_addr.map(str::trim).filter(|s| !s.is_empty()) {
        return addr.to_string();
    }
    let port = port
        .map(str::trim)
        .and_then(|s| s.parse::<u16>().ok())
        .filter(|p| *p != 0)
        .unwrap_or(default_port);
    format!("127.0.0.1:{port}")
}

fn idle_secs() -> u64 {
    std::env::var("IDLE_TIMEOUT_SECS")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(600)
}

async fn index() -> Html<&'static str> {
    Html(INDEX)
}

async fn healthz(State(st): State<Shared>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": SERVICE,
        "version": VERSION,
        "uptime_secs": st.started.elapsed().as_secs(),
        "modules": ["geotrust", "ogc-features", "security-gateway"],
        "gateway_keys_configured": st.keys.is_configured(),
        "audit_entries": st.audit.len(),
    }))
}

async fn api_info(State(st): State<Shared>) -> Json<Value> {
    Json(json!({
        "service": SERVICE,
        "version": VERSION,
        "description_zh": "Taiwan GeoSecure：GeoTrust 資料完整性、OGC API Features、安全閘道三基礎模組。",
        "description_en": "Taiwan GeoSecure: GeoTrust integrity, OGC API Features, and Security Gateway foundation modules.",
        "creator": "HHHuang",
        "license": "MIT",
        "gateway": {
            "keys_configured": st.keys.is_configured(),
            "auth": if st.keys.is_configured() { "x-api-key required for /api/geotrust/verify and /api/gateway/audit" } else { "cannot_judge: GEOSEcure_API_KEYS not configured" },
            "rate_limit": "token bucket burst 60, refill 1/s per identity"
        },
        "endpoints": ["/", "/healthz", "/api/info", "/ogc", "/ogc/conformance",
            "/ogc/collections", "/ogc/collections/{id}/items",
            "POST /api/geotrust/verify", "/api/gateway/audit"]
    }))
}

async fn ogc_landing() -> Json<Value> {
    Json(json!({
        "title": "Taiwan GeoSecure OGC API",
        "description": "OGC API Features foundation service / OGC API Features 基礎服務",
        "links": [
            {"href": "/ogc", "rel": "self", "type": "application/json"},
            {"href": "/ogc/conformance", "rel": "conformance", "type": "application/json"},
            {"href": "/ogc/collections", "rel": "data", "type": "application/json"}
        ]
    }))
}

async fn ogc_conformance() -> Json<Value> {
    Json(json!({ "conformsTo": ogc_features::CONFORMANCE }))
}

async fn ogc_collections(State(st): State<Shared>) -> Json<Value> {
    Json(json!({
        "collections": st.collections.iter().map(|(c, _)| c.to_json("")).collect::<Vec<_>>(),
        "links": [{"href": "/ogc/collections", "rel": "self", "type": "application/json"}]
    }))
}

#[derive(Deserialize)]
struct ItemsQuery {
    limit: Option<usize>,
    offset: Option<usize>,
    bbox: Option<String>,
}

async fn ogc_items(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<ItemsQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let bbox = match &q.bbox {
        None => None,
        Some(raw) => Some(Bbox::parse(raw).ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": "invalid bbox, expected minLon,minLat,maxLon,maxLat"})),
            )
        })?),
    };
    let (_, features) = st
        .collections
        .iter()
        .find(|(c, _)| c.id == id)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({"error": "collection not found", "id": id})),
            )
        })?;
    let page_q = PageQuery::new(q.limit, q.offset, bbox);
    let (page, matched) = query_features(features, &page_q);
    Ok(Json(feature_collection_json(
        &page, matched, "", &id, &page_q,
    )))
}

/// Auth gate for write/audit endpoints. When no keys are configured the
/// decision is cannot_judge and the request is refused (503), never
/// silently allowed.
fn authorize(
    st: &Shared,
    headers: &HeaderMap,
    path: &str,
) -> Result<String, (StatusCode, Json<Value>)> {
    if !st.keys.is_configured() {
        st.audit.record("anonymous", "POST", path, "cannot_judge");
        return Err((
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status": "cannot_judge",
                "error": "GEOSEcure_API_KEYS not configured; set id:key pairs in a mode-600 env file"})),
        ));
    }
    let presented = headers
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    match st.keys.authenticate(presented) {
        Some(id) => Ok(id),
        None => {
            st.audit.record("anonymous", "POST", path, "deny_auth");
            Err((
                StatusCode::UNAUTHORIZED,
                Json(json!({"error": "invalid or missing x-api-key"})),
            ))
        }
    }
}

#[derive(Deserialize)]
struct VerifyRequest {
    manifest: geotrust::DatasetManifest,
    /// UTF-8 dataset payload to verify against the manifest.
    data: String,
}

async fn geotrust_verify(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<VerifyRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/geotrust/verify")?;
    let ok = req.manifest.verify(req.data.as_bytes());
    st.audit.record(
        &identity,
        "POST",
        "/api/geotrust/verify",
        if ok { "allow" } else { "deny_integrity" },
    );
    Ok(Json(json!({
        "dataset_id": req.manifest.dataset_id,
        "version": req.manifest.version,
        "verified": ok,
        "manifest_hash": req.manifest.manifest_hash(),
        "status": if ok { "verified" } else { "mismatch" }
    })))
}

async fn gateway_audit(
    State(st): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/gateway/audit")?;
    st.audit
        .record(&identity, "GET", "/api/gateway/audit", "allow");
    Ok(Json(json!({ "entries": st.audit.recent(100) })))
}

fn router(state: Shared) -> Router {
    let mw_state = state.clone();
    Router::new()
        .route("/", get(index))
        .route("/healthz", get(healthz))
        .route("/api/health", get(healthz))
        .route("/api/info", get(api_info))
        .route("/ogc", get(ogc_landing))
        .route("/ogc/conformance", get(ogc_conformance))
        .route("/ogc/collections", get(ogc_collections))
        .route("/ogc/collections/{id}/items", get(ogc_items))
        .route("/api/geotrust/verify", post(geotrust_verify))
        .route("/api/gateway/audit", get(gateway_audit))
        .layer(axum::middleware::from_fn(
            move |req: axum::extract::Request, next: axum::middleware::Next| {
                let st = mw_state.clone();
                async move {
                    if let Ok(mut g) = st.activity.lock() {
                        *g = Instant::now();
                    }
                    let path = req.uri().path().to_string();
                    let method = req.method().to_string();
                    // Identity: authenticated key id when presented and
                    // valid, else anonymous (rate limited as one bucket
                    // on loopback; per-IP needs ConnectInfo behind proxy).
                    let identity = req
                        .headers()
                        .get("x-api-key")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|k| st.keys.authenticate(k))
                        .unwrap_or_else(|| "anonymous".to_string());
                    if !st.limiter.allow(&identity) {
                        st.audit.record(&identity, &method, &path, "deny_rate");
                        return axum::response::Response::builder()
                            .status(StatusCode::TOO_MANY_REQUESTS)
                            .header("content-type", "application/json")
                            .body(axum::body::Body::from(
                                json!({"error": "rate limit exceeded"}).to_string(),
                            ))
                            .unwrap_or_else(|_| {
                                axum::response::Response::new(axum::body::Body::empty())
                            });
                    }
                    next.run(req).await
                }
            },
        ))
        .with_state(state)
}

#[cfg(unix)]
fn socket_activated_listener() -> Option<Result<tokio::net::TcpListener, String>> {
    if std::env::var("LISTEN_FDS")
        .map(|v| v == "0")
        .unwrap_or(true)
    {
        return None;
    }
    use std::os::unix::io::FromRawFd;
    // SAFETY: systemd guarantees fd 3 is the listening socket when
    // LISTEN_FDS >= 1; ownership transfers exactly once.
    let std_listener = unsafe { std::net::TcpListener::from_raw_fd(3) };
    Some(
        std_listener
            .set_nonblocking(true)
            .map_err(|e| format!("socket-activation listener: {e}"))
            .and_then(|()| {
                tokio::net::TcpListener::from_std(std_listener)
                    .map_err(|e| format!("socket-activation listener: {e}"))
            }),
    )
}

#[cfg(not(unix))]
fn socket_activated_listener() -> Option<Result<tokio::net::TcpListener, String>> {
    None
}

async fn shutdown_signal(state: Shared, idle: u64) {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    let idle_fut = async {
        if idle == 0 {
            std::future::pending::<()>().await;
        }
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let last = state
                .activity
                .lock()
                .map(|g| *g)
                .unwrap_or_else(|e| *e.into_inner());
            if last.elapsed() > Duration::from_secs(idle) {
                eprintln!("idle {idle}s, graceful exit for socket activation");
                return;
            }
        }
    };
    tokio::select! {
        _ = ctrl_c => eprintln!("Ctrl-C received, graceful shutdown"),
        _ = terminate => eprintln!("SIGTERM received, graceful shutdown"),
        _ = idle_fut => {}
    }
}

#[tokio::main]
async fn main() {
    let state: Shared = Arc::new(AppState {
        started: Instant::now(),
        activity: Mutex::new(Instant::now()),
        keys: ApiKeys::from_env_value(&std::env::var("GEOSEcure_API_KEYS").unwrap_or_default()),
        limiter: RateLimiter::default(),
        audit: AuditLog::new(DEFAULT_AUDIT_CAPACITY),
        collections: demo_collections(),
    });
    let app = router(state.clone());
    let listener = match socket_activated_listener() {
        Some(Ok(l)) => l,
        Some(Err(e)) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        None => {
            let addr = resolve_bind(
                std::env::var("BIND_ADDR").ok().as_deref(),
                std::env::var("PORT").ok().as_deref(),
                DEFAULT_PORT,
            );
            match tokio::net::TcpListener::bind(&addr).await {
                Ok(l) => l,
                Err(e) => {
                    eprintln!(
                        "error: cannot bind {addr}: {e} (address already in use or invalid; \
                         if a systemd .socket holds this port, use the running service or \
                         stop the .socket unit; otherwise set BIND_ADDR or PORT)"
                    );
                    std::process::exit(1);
                }
            }
        }
    };
    eprintln!(
        "{SERVICE} {VERSION} listening on {:?}",
        listener.local_addr()
    );
    let idle = idle_secs();
    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(state, idle))
        .await
    {
        eprintln!("error: server failed: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with_keys(raw: &str) -> Shared {
        Arc::new(AppState {
            started: Instant::now(),
            activity: Mutex::new(Instant::now()),
            keys: ApiKeys::from_env_value(raw),
            limiter: RateLimiter::default(),
            audit: AuditLog::new(10),
            collections: demo_collections(),
        })
    }

    #[test]
    fn bind_precedence() {
        assert_eq!(
            resolve_bind(Some("0.0.0.0:1"), Some("2"), 8937),
            "0.0.0.0:1"
        );
        assert_eq!(resolve_bind(None, Some("9000"), 8937), "127.0.0.1:9000");
        assert_eq!(resolve_bind(None, Some("bad"), 8937), "127.0.0.1:8937");
        assert_eq!(resolve_bind(Some(" "), None, 8937), "127.0.0.1:8937");
    }

    #[tokio::test]
    async fn ogc_items_bbox_and_404() {
        let st = state_with_keys("");
        let q = ItemsQuery {
            limit: None,
            offset: None,
            bbox: Some("121,24.5,122,25.5".into()),
        };
        let Json(v) = ogc_items(State(st.clone()), Path("demo-stations".into()), Query(q))
            .await
            .unwrap();
        assert_eq!(v["numberMatched"], 2);
        let q2 = ItemsQuery {
            limit: None,
            offset: None,
            bbox: None,
        };
        let err = ogc_items(State(st), Path("nope".into()), Query(q2))
            .await
            .unwrap_err();
        assert_eq!(err.0, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn verify_requires_configured_key() {
        let manifest = geotrust::DatasetManifest::create("d", "1", "s", "MIT", b"data", None);
        let req = || VerifyRequest {
            manifest: manifest.clone(),
            data: "data".into(),
        };
        // Unconfigured: cannot_judge 503, never silently allowed.
        let err = geotrust_verify(State(state_with_keys("")), HeaderMap::new(), Json(req()))
            .await
            .unwrap_err();
        assert_eq!(err.0, StatusCode::SERVICE_UNAVAILABLE);
        // Wrong key: 401.
        let mut h = HeaderMap::new();
        h.insert("x-api-key", "wrong".parse().unwrap());
        let err = geotrust_verify(State(state_with_keys("alice:s3cret")), h, Json(req()))
            .await
            .unwrap_err();
        assert_eq!(err.0, StatusCode::UNAUTHORIZED);
        // Correct key: verified.
        let mut h = HeaderMap::new();
        h.insert("x-api-key", "s3cret".parse().unwrap());
        let Json(v) = geotrust_verify(State(state_with_keys("alice:s3cret")), h, Json(req()))
            .await
            .unwrap();
        assert_eq!(v["verified"], true);
    }

    #[test]
    fn index_bilingual_no_logo() {
        assert!(INDEX.contains("繁體中文") && INDEX.contains("English"));
        assert!(!INDEX.to_lowercase().contains("logo"));
    }

    #[test]
    fn router_builds() {
        let _ = router(state_with_keys(""));
    }
}
