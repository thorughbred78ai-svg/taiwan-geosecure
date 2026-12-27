// Taiwan GeoSecure / 台灣 GeoSecure 地理空間資料基礎設施
// Creator: HHHuang. License: MIT.
//
// Modules (v0.2.0):
//   - GeoTrust (crates/geotrust): SHA-256 manifests, verification,
//     provenance hash chain.
//   - GeoCatalog (crates/geocatalog): dataset metadata, source
//     registration, license/attribution, spatial/temporal metadata,
//     version tracking bound to GeoTrust manifests.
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
    catalog: Mutex<geocatalog::Catalog>,
}

type Shared = Arc<AppState>;

fn demo_collections() -> Vec<(Collection, Vec<Feature>)> {
    vec![(
        Collection {
            id: "demo-stations".into(),
            title: "示範站點（範例資料，非官方）".into(),
            title_en: "Demo stations (sample data, not official)".into(),
            description: "示範 collection，用於驗證 OGC 查詢；非任何機關即時資料。".into(),
            description_en:
                "Demo collection for OGC query verification; not live agency data.".into(),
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
        "modules": ["geotrust", "geocatalog", "ogc-features", "security-gateway"],
        "gateway_keys_configured": st.keys.is_configured(),
        "audit_entries": st.audit.len(),
    }))
}

async fn api_info(State(st): State<Shared>) -> Json<Value> {
    Json(json!({
        "service": SERVICE,
        "version": VERSION,
        "description_zh": "Taiwan GeoSecure：GeoTrust 資料完整性、GeoCatalog 資料目錄、OGC API Features、安全閘道。",
        "description_en": "Taiwan GeoSecure: GeoTrust integrity, GeoCatalog dataset metadata registry, OGC API Features, and Security Gateway.",
        "creator": "HHHuang",
        "license": "MIT",
        "gateway": {
            "keys_configured": st.keys.is_configured(),
            "auth": if st.keys.is_configured() { "x-api-key required for POST /api/catalog/*, /api/geotrust/verify and /api/gateway/audit" } else { "cannot_judge: GEOSEcure_API_KEYS not configured" },
            "rate_limit": "token bucket burst 60, refill 1/s per identity"
        },
        "catalog": {
            "sources": st.catalog.lock().map(|c| c.source_count()).unwrap_or(0),
            "datasets": st.catalog.lock().map(|c| c.dataset_count()).unwrap_or(0),
            "persistence": "in-memory (restart resets to the seeded demo catalog)",
            "note_en": "Unknown license/spatial/temporal metadata is cannot_judge, never guessed; no OGC Records conformance is claimed.",
            "note_zh": "未知授權/空間/時間 metadata 標示 cannot_judge，絕不臆測；不宣稱 OGC Records 符合性。"
        },
        "endpoints": ["/", "/healthz", "/api/info", "/ogc", "/ogc/conformance",
            "/ogc/collections", "/ogc/collections/{id}/items",
            "/api/catalog/sources", "POST /api/catalog/sources",
            "/api/catalog/datasets", "POST /api/catalog/datasets",
            "/api/catalog/datasets/{id}",
            "POST /api/catalog/datasets/{id}/versions",
            "POST /api/catalog/datasets/{id}/verify",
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

// ---- GeoCatalog API -------------------------------------------------
// Reads are public on loopback; writes require the Security Gateway
// x-api-key (503 cannot_judge when keys are unconfigured). Catalog
// errors carry a stable code plus bilingual messages.

fn catalog_error(e: geocatalog::CatalogError) -> (StatusCode, Json<Value>) {
    let status = match e.code {
        "unknown_source" | "unknown_dataset" => StatusCode::NOT_FOUND,
        "duplicate_source" | "duplicate_dataset" | "duplicate_version" => StatusCode::CONFLICT,
        _ => StatusCode::BAD_REQUEST,
    };
    (
        status,
        Json(json!({
            "error": e.code,
            "message_zh": e.message_zh,
            "message_en": e.message_en,
        })),
    )
}

async fn catalog_sources(State(st): State<Shared>) -> Json<Value> {
    let guard = st.catalog.lock().unwrap_or_else(|e| e.into_inner());
    Json(json!({ "sources": guard.sources() }))
}

#[derive(Deserialize)]
struct CatalogQuery {
    q: Option<String>,
    source: Option<String>,
    bbox: Option<String>,
}

async fn catalog_datasets(
    State(st): State<Shared>,
    Query(q): Query<CatalogQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let bbox = match &q.bbox {
        None => None,
        Some(raw) => Some(Bbox::parse(raw).map(|b| b.0).ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({"error": "invalid bbox, expected minLon,minLat,maxLon,maxLat"})),
            )
        })?),
    };
    let guard = st.catalog.lock().unwrap_or_else(|e| e.into_inner());
    let datasets = guard.search(q.q.as_deref(), q.source.as_deref(), bbox);
    Ok(Json(
        json!({ "datasets": datasets, "count": datasets.len() }),
    ))
}

async fn catalog_dataset(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let guard = st.catalog.lock().unwrap_or_else(|e| e.into_inner());
    guard.dataset_json(&id).map(Json).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "unknown_dataset",
                "message_zh": format!("資料集 {id} 未註冊"),
                "message_en": format!("dataset {id} is not registered"),
            })),
        )
    })
}

async fn catalog_create_source(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(source): Json<geocatalog::DatasetSource>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/catalog/sources")?;
    let id = source.id.clone();
    let mut guard = st.catalog.lock().unwrap_or_else(|e| e.into_inner());
    guard.register_source(source).map_err(catalog_error)?;
    st.audit
        .record(&identity, "POST", "/api/catalog/sources", "allow");
    Ok((
        StatusCode::CREATED,
        Json(json!({ "status": "registered", "source": guard.source(&id) })),
    ))
}

async fn catalog_create_dataset(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(dataset): Json<geocatalog::Dataset>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/catalog/datasets")?;
    let id = dataset.id.clone();
    let mut guard = st.catalog.lock().unwrap_or_else(|e| e.into_inner());
    guard.register_dataset(dataset).map_err(catalog_error)?;
    st.audit
        .record(&identity, "POST", "/api/catalog/datasets", "allow");
    Ok((
        StatusCode::CREATED,
        Json(json!({ "status": "registered", "dataset": guard.dataset_json(&id) })),
    ))
}

#[derive(Deserialize)]
struct AddVersionRequest {
    version: String,
    released_at: String,
    changelog_zh: Option<String>,
    changelog_en: Option<String>,
    /// Optional GeoTrust manifest (must name this dataset + version).
    manifest: Option<geotrust::DatasetManifest>,
    /// Optional UTF-8 payload; when present the server computes the
    /// GeoTrust manifest over these exact bytes and chains it to the
    /// previous version's manifest hash.
    data: Option<String>,
}

async fn catalog_add_version(
    State(st): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<AddVersionRequest>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/catalog/datasets/{id}/versions")?;
    let version = geocatalog::DatasetVersion {
        version: req.version,
        released_at: req.released_at,
        changelog_zh: req.changelog_zh,
        changelog_en: req.changelog_en,
        manifest: req.manifest,
    };
    let mut guard = st.catalog.lock().unwrap_or_else(|e| e.into_inner());
    let added = guard
        .add_version(&id, version, req.data.as_deref().map(str::as_bytes))
        .map_err(catalog_error)?;
    st.audit.record(
        &identity,
        "POST",
        "/api/catalog/datasets/{id}/versions",
        "allow",
    );
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "status": "registered",
            "dataset_id": id,
            "version": added.to_json(),
            "chain_status": guard.verify_chain(&id).map(|o| o.as_str()).unwrap_or("cannot_judge"),
        })),
    ))
}

#[derive(Deserialize)]
struct CatalogVerifyRequest {
    /// Version to verify against; omitted = latest version.
    version: Option<String>,
    /// UTF-8 dataset payload to verify against the catalogued manifest.
    data: String,
}

async fn catalog_verify(
    State(st): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<CatalogVerifyRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/catalog/datasets/{id}/verify")?;
    let guard = st.catalog.lock().unwrap_or_else(|e| e.into_inner());
    let outcome = guard
        .verify(&id, req.version.as_deref(), req.data.as_bytes())
        .map_err(catalog_error)?;
    st.audit.record(
        &identity,
        "POST",
        "/api/catalog/datasets/{id}/verify",
        match outcome {
            geocatalog::VerifyOutcome::Verified => "allow",
            geocatalog::VerifyOutcome::Mismatch => "deny_integrity",
            geocatalog::VerifyOutcome::CannotJudge => "cannot_judge",
        },
    );
    Ok(Json(json!({
        "dataset_id": id,
        "version": req.version,
        "status": outcome.as_str(),
        "verified": outcome == geocatalog::VerifyOutcome::Verified,
        "chain_status": guard.verify_chain(&id).map(|o| o.as_str()).unwrap_or("cannot_judge"),
    })))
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
        .route(
            "/api/catalog/sources",
            get(catalog_sources).post(catalog_create_source),
        )
        .route(
            "/api/catalog/datasets",
            get(catalog_datasets).post(catalog_create_dataset),
        )
        .route("/api/catalog/datasets/{id}", get(catalog_dataset))
        .route(
            "/api/catalog/datasets/{id}/versions",
            post(catalog_add_version),
        )
        .route("/api/catalog/datasets/{id}/verify", post(catalog_verify))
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
        catalog: Mutex::new(geocatalog::demo_catalog()),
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
            catalog: Mutex::new(geocatalog::demo_catalog()),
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

    #[tokio::test]
    async fn catalog_read_and_write_flow() {
        let st = state_with_keys("alice:s3cret");
        // Seeded demo dataset is readable and honestly labelled.
        let Json(v) = catalog_dataset(State(st.clone()), Path("demo-stations".into()))
            .await
            .unwrap();
        assert_eq!(v["demo"], true);
        assert_eq!(v["completeness"]["temporal"], "cannot_judge");
        assert_eq!(v["chain_status"], "verified");
        // Unknown dataset -> 404.
        let err = catalog_dataset(State(st.clone()), Path("nope".into()))
            .await
            .unwrap_err();
        assert_eq!(err.0, StatusCode::NOT_FOUND);
        // Write without key -> 401; unconfigured keys -> 503 cannot_judge.
        let src = || geocatalog::DatasetSource {
            id: "agency".into(),
            name_zh: "測試機關".into(),
            name_en: "Test agency".into(),
            organization_zh: None,
            organization_en: None,
            homepage: None,
            demo: false,
        };
        let err = catalog_create_source(State(st.clone()), HeaderMap::new(), Json(src()))
            .await
            .unwrap_err();
        assert_eq!(err.0, StatusCode::UNAUTHORIZED);
        let err = catalog_create_source(State(state_with_keys("")), HeaderMap::new(), Json(src()))
            .await
            .unwrap_err();
        assert_eq!(err.0, StatusCode::SERVICE_UNAVAILABLE);
        // Authorized flow: source -> dataset -> version(data) -> verify.
        let mut h = HeaderMap::new();
        h.insert("x-api-key", "s3cret".parse().unwrap());
        let (code, _) = catalog_create_source(State(st.clone()), h.clone(), Json(src()))
            .await
            .unwrap();
        assert_eq!(code, StatusCode::CREATED);
        let dataset: geocatalog::Dataset = serde_json::from_value(json!({
            "id": "flood-map", "title_zh": "淹水圖", "title_en": "Flood map",
            "source_id": "agency",
            "license": {"spdx_id": "OGDL-Taiwan-1.0", "attribution_en": "Test agency"},
            "spatial": {"bbox": [121.0, 24.5, 122.0, 25.5], "crs": "CRS84"},
            "temporal": {"start": "2026-01-01", "update_frequency": "daily"}
        }))
        .unwrap();
        let (code, _) = catalog_create_dataset(State(st.clone()), h.clone(), Json(dataset))
            .await
            .unwrap();
        assert_eq!(code, StatusCode::CREATED);
        let (code, Json(v)) = catalog_add_version(
            State(st.clone()),
            h.clone(),
            Path("flood-map".into()),
            Json(AddVersionRequest {
                version: "2026.01".into(),
                released_at: "2026-01-15".into(),
                changelog_zh: None,
                changelog_en: Some("first".into()),
                manifest: None,
                data: Some("flood-bytes".into()),
            }),
        )
        .await
        .unwrap();
        assert_eq!(code, StatusCode::CREATED);
        assert_eq!(v["version"]["integrity_status"], "manifest_registered");
        assert_eq!(v["chain_status"], "verified");
        let Json(v) = catalog_verify(
            State(st.clone()),
            h.clone(),
            Path("flood-map".into()),
            Json(CatalogVerifyRequest {
                version: None,
                data: "flood-bytes".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(v["status"], "verified");
        let Json(v) = catalog_verify(
            State(st),
            h,
            Path("flood-map".into()),
            Json(CatalogVerifyRequest {
                version: None,
                data: "tampered".into(),
            }),
        )
        .await
        .unwrap();
        assert_eq!(v["status"], "mismatch");
        assert_eq!(v["verified"], false);
    }

    #[test]
    fn router_builds() {
        let _ = router(state_with_keys(""));
    }
}
