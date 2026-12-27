// Taiwan GeoSecure / 台灣 GeoSecure 地理空間資料基礎設施
// Creator: HHHuang. License: MIT.
//
// Modules (v0.4.0):
//   - GeoTrust (crates/geotrust): SHA-256 manifests, verification,
//     provenance hash chain.
//   - GeoCatalog (crates/geocatalog): dataset metadata, source
//     registration, license/attribution, spatial/temporal metadata,
//     version tracking bound to GeoTrust manifests.
//   - GeoProcess (crates/geoprocess): intersection, buffer, spatial
//     filtering, point-in-polygon, reproducible records + history.
//   - GeoCRS (crates/geocrs): CRS identification, EPSG metadata and
//     axis-order validation, TWD97 (EPSG:3826) <-> WGS 84
//     (EPSG:4326/CRS84) transformation; unknown/ambiguous CRS is
//     cannot_judge, never guessed.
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
    process_history: Mutex<geoprocess::ProcessHistory>,
}

type Shared = Arc<AppState>;

fn demo_collections() -> Vec<(Collection, Vec<Feature>)> {
    vec![(
        Collection {
            id: "demo-stations".into(),
            title: "示範站點（範例資料，非官方）".into(),
            title_en: "Demo stations (sample data, not official)".into(),
            description: "示範 collection，用於驗證 OGC 查詢；非任何機關即時資料。".into(),
            description_en: "Demo collection for OGC query verification; not live agency data."
                .into(),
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
        "modules": ["geotrust", "geocatalog", "geoprocess", "geocrs", "ogc-features", "security-gateway"],
        "gateway_keys_configured": st.keys.is_configured(),
        "audit_entries": st.audit.len(),
    }))
}

async fn api_info(State(st): State<Shared>) -> Json<Value> {
    Json(json!({
        "service": SERVICE,
        "version": VERSION,
        "description_zh": "Taiwan GeoSecure：GeoTrust 資料完整性、GeoCatalog 資料目錄、GeoProcess 空間分析、GeoCRS 座標系統（TWD97/WGS 84）、OGC API Features、安全閘道。",
        "description_en": "Taiwan GeoSecure: GeoTrust integrity, GeoCatalog dataset metadata registry, GeoProcess spatial analysis, GeoCRS (TWD97/WGS 84), OGC API Features, and Security Gateway.",
        "creator": "HHHuang",
        "license": "MIT",
        "gateway": {
            "keys_configured": st.keys.is_configured(),
            "auth": if st.keys.is_configured() { "x-api-key required for POST /api/catalog/*, POST /api/process/*, POST /api/crs/*, /api/geotrust/verify and /api/gateway/audit" } else { "cannot_judge: GEOSEcure_API_KEYS not configured" },
            "rate_limit": "token bucket burst 60, refill 1/s per identity"
        },
        "catalog": {
            "sources": st.catalog.lock().map(|c| c.source_count()).unwrap_or(0),
            "datasets": st.catalog.lock().map(|c| c.dataset_count()).unwrap_or(0),
            "persistence": "in-memory (restart resets to the seeded demo catalog)",
            "note_en": "Unknown license/spatial/temporal metadata is cannot_judge, never guessed; no OGC Records conformance is claimed.",
            "note_zh": "未知授權/空間/時間 metadata 標示 cannot_judge，絕不臆測；不宣稱 OGC Records 符合性。"
        },
        "process": {
            "operations": ["point_in_polygon", "intersection", "buffer", "spatial_filter"],
            "algorithm_version": geoprocess::ALGORITHM_VERSION,
            "history_entries": st.process_history.lock().map(|h| h.len()).unwrap_or(0),
            "persistence": "in-memory (restart resets processing history)",
            "note_en": "CRS must be explicit (CRS84/EPSG:4326, input lon,lat); convex hole-free clip/target only for intersection/polygon buffer; not OGC API Processes, no conformance claimed.",
            "note_zh": "CRS 必須明示（CRS84/EPSG:4326，輸入 lon,lat）；交集/多邊形緩衝僅支援無洞凸多邊形；非 OGC API Processes，不宣稱符合性。"
        },
        "crs": {
            "supported": ["EPSG:3826", "EPSG:4326", "CRS84"],
            "algorithm_version": geocrs::ALGORITHM_VERSION,
            "accuracy": geocrs::accuracy_json(),
            "note_en": "CRS identification, EPSG metadata/axis-order validation, TWD97<->WGS 84 transform. Unknown or ambiguous CRS (e.g. bare TWD97/WGS84) is cannot_judge/400, never guessed; EPSG:4326 authority order lat,lon, CRS84 lon,lat, EPSG:3826 easting,northing.",
            "note_zh": "CRS 識別、EPSG metadata／軸序驗證、TWD97↔WGS 84 轉換。未知或歧義 CRS（如僅寫 TWD97/WGS84）回 cannot_judge/400，絕不臆測；EPSG:4326 軸序 lat,lon、CRS84 lon,lat、EPSG:3826 easting,northing。"
        },
        "endpoints": ["/", "/healthz", "/api/info", "/ogc", "/ogc/conformance",
            "/ogc/collections", "/ogc/collections/{id}/items",
            "/api/catalog/sources", "POST /api/catalog/sources",
            "/api/catalog/datasets", "POST /api/catalog/datasets",
            "/api/catalog/datasets/{id}",
            "POST /api/catalog/datasets/{id}/versions",
            "POST /api/catalog/datasets/{id}/verify",
            "/api/process", "POST /api/process/point-in-polygon",
            "POST /api/process/intersection", "POST /api/process/buffer",
            "POST /api/process/filter", "/api/process/history",
            "/api/crs", "POST /api/crs/identify", "POST /api/crs/validate",
            "POST /api/crs/transform",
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

// ---- GeoProcess API --------------------------------------------------
// POST operations require the Security Gateway x-api-key (503
// cannot_judge when keys are unconfigured). Every run returns a
// reproducible process record and is kept in bounded in-memory history.

fn process_error(e: geoprocess::ProcessError) -> (StatusCode, Json<Value>) {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({
            "error": e.code,
            "status": if e.code == "unsupported_geometry" { "cannot_judge" } else { "invalid_request" },
            "message_zh": e.message_zh,
            "message_en": e.message_en,
        })),
    )
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[allow(clippy::too_many_arguments)]
fn finish_process(
    st: &Shared,
    identity: &str,
    path: &str,
    operation: &str,
    crs: &str,
    input: &Value,
    parameters: Value,
    mut result: Value,
) -> Json<Value> {
    let record = geoprocess::make_record(operation, crs, input, &result, parameters, now_unix());
    if let Ok(mut h) = st.process_history.lock() {
        h.push(record.clone());
    }
    st.audit.record(identity, "POST", path, "allow");
    if let Some(obj) = result.as_object_mut() {
        obj.insert("process_record".into(), json!(record));
    }
    Json(result)
}

async fn process_info(State(st): State<Shared>) -> Json<Value> {
    Json(json!({
        "module": "geoprocess",
        "algorithm_version": geoprocess::ALGORITHM_VERSION,
        "operations": [
            {"id": "point_in_polygon", "path": "POST /api/process/point-in-polygon",
             "input": {"crs": "CRS84", "point": [121.5, 25.0], "polygon": {"exterior": [[121.0,24.0],[122.0,24.0],[122.0,26.0],[121.0,26.0]], "holes": []}}},
            {"id": "intersection", "path": "POST /api/process/intersection",
             "input": {"crs": "CRS84", "subject": {"exterior": [[0,0],[10,0],[10,10],[0,10]]}, "clip": {"exterior": [[5,5],[15,5],[15,15],[5,15]]}}},
            {"id": "buffer", "path": "POST /api/process/buffer",
             "input": {"crs": "CRS84", "point": [121.5, 25.0], "distance_m": 1000, "segments": 32}},
            {"id": "spatial_filter", "path": "POST /api/process/filter",
             "input": {"crs": "CRS84", "points": [{"id": "a", "coord": [121.5, 25.0]}], "bbox": [121.0, 24.0, 122.0, 26.0]}}
        ],
        "history_entries": st.process_history.lock().map(|h| h.len()).unwrap_or(0),
        "auth": "x-api-key required for POST /api/process/* and GET /api/process/history; 503 cannot_judge when keys unconfigured",
        "limitations_en": "CRS explicit (CRS84/EPSG:4326, input lon,lat); intersection/polygon buffer: convex hole-free clip/target only, otherwise cannot_judge; local equirectangular distance/area approximation; not OGC API Processes, no conformance claimed.",
        "limitations_zh": "CRS 必須明示（CRS84/EPSG:4326，輸入 lon,lat）；交集/多邊形緩衝僅支援無洞凸多邊形，否則 cannot_judge；距離/面積為本地等距圓柱近似；非 OGC API Processes，不宣稱符合性。"
    }))
}

#[derive(Deserialize)]
struct PointInPolygonRequest {
    crs: Option<String>,
    point: geoprocess::Coord,
    polygon: geoprocess::Polygon,
}

async fn process_point_in_polygon(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<PointInPolygonRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/process/point-in-polygon")?;
    let crs = geoprocess::validate_crs(req.crs.as_deref()).map_err(process_error)?;
    let location = geoprocess::point_in_polygon(req.point, &req.polygon).map_err(process_error)?;
    let input = json!({"point": req.point, "polygon": req.polygon});
    Ok(finish_process(
        &st,
        &identity,
        "/api/process/point-in-polygon",
        "point_in_polygon",
        &crs,
        &input,
        json!({}),
        json!({"location": location, "crs": crs}),
    ))
}

#[derive(Deserialize)]
struct IntersectionRequest {
    crs: Option<String>,
    subject: geoprocess::Polygon,
    clip: geoprocess::Polygon,
}

async fn process_intersection(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<IntersectionRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/process/intersection")?;
    let crs = geoprocess::validate_crs(req.crs.as_deref()).map_err(process_error)?;
    let hit = geoprocess::intersection(&req.subject, &req.clip).map_err(process_error)?;
    let area = match &hit {
        Some(p) => Some(geoprocess::polygon_area_m2(p).map_err(process_error)?),
        None => None,
    };
    let input = json!({"subject": req.subject, "clip": req.clip});
    Ok(finish_process(
        &st,
        &identity,
        "/api/process/intersection",
        "intersection",
        &crs,
        &input,
        json!({}),
        json!({"intersects": hit.is_some(), "geometry": hit, "area_m2_approx": area, "crs": crs}),
    ))
}

#[derive(Deserialize)]
struct BufferRequest {
    crs: Option<String>,
    point: Option<geoprocess::Coord>,
    polygon: Option<geoprocess::Polygon>,
    distance_m: f64,
    segments: Option<usize>,
}

async fn process_buffer(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<BufferRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/process/buffer")?;
    let crs = geoprocess::validate_crs(req.crs.as_deref()).map_err(process_error)?;
    let segments = req.segments.unwrap_or(32);
    let geometry = match (&req.point, &req.polygon) {
        (Some(p), None) => geoprocess::buffer_point(*p, req.distance_m, segments),
        (None, Some(poly)) => geoprocess::buffer_polygon(poly, req.distance_m),
        _ => Err(geoprocess::ProcessError {
            code: "invalid_request",
            message_zh: "緩衝區必須恰好提供 point 或 polygon 其中之一".into(),
            message_en: "Buffer requires exactly one of point or polygon".into(),
        }),
    }
    .map_err(process_error)?;
    let area = geoprocess::polygon_area_m2(&geometry).map_err(process_error)?;
    let input = json!({"point": req.point, "polygon": req.polygon});
    Ok(finish_process(
        &st,
        &identity,
        "/api/process/buffer",
        "buffer",
        &crs,
        &input,
        json!({"distance_m": req.distance_m, "segments": segments}),
        json!({"geometry": geometry, "area_m2_approx": area, "crs": crs}),
    ))
}

#[derive(Deserialize)]
struct FilterRequest {
    crs: Option<String>,
    points: Vec<geoprocess::NamedPoint>,
    polygon: Option<geoprocess::Polygon>,
    bbox: Option<[f64; 4]>,
    center: Option<geoprocess::Coord>,
    radius_m: Option<f64>,
}

async fn process_filter(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<FilterRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/process/filter")?;
    let crs = geoprocess::validate_crs(req.crs.as_deref()).map_err(process_error)?;
    let kinds = [
        req.polygon.is_some(),
        req.bbox.is_some(),
        req.center.is_some(),
    ]
    .iter()
    .filter(|b| **b)
    .count();
    let (matched, kind) = match kinds {
        1 if req.polygon.is_some() => (
            geoprocess::filter_in_polygon(&req.points, req.polygon.as_ref().unwrap()),
            "polygon",
        ),
        1 if req.bbox.is_some() => (
            geoprocess::filter_in_bbox(&req.points, req.bbox.unwrap()),
            "bbox",
        ),
        1 => match req.radius_m {
            Some(r) => (
                geoprocess::filter_within_radius(&req.points, req.center.unwrap(), r),
                "radius",
            ),
            None => (
                Err(geoprocess::ProcessError {
                    code: "invalid_request",
                    message_zh: "中心點篩選必須提供 radius_m".into(),
                    message_en: "Center filtering requires radius_m".into(),
                }),
                "radius",
            ),
        },
        _ => (
            Err(geoprocess::ProcessError {
                code: "invalid_request",
                message_zh: "空間篩選必須恰好提供 polygon、bbox 或 center 其中之一".into(),
                message_en: "Spatial filter requires exactly one of polygon, bbox, or center"
                    .into(),
            }),
            "invalid",
        ),
    };
    let matched = matched.map_err(process_error)?;
    let input = json!({"points": req.points, "polygon": req.polygon, "bbox": req.bbox,
        "center": req.center, "radius_m": req.radius_m});
    Ok(finish_process(
        &st,
        &identity,
        "/api/process/filter",
        "spatial_filter",
        &crs,
        &input,
        json!({"filter": kind}),
        json!({"filter": kind, "matched": matched.len(), "points": matched, "crs": crs}),
    ))
}

async fn process_history(
    State(st): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/process/history")?;
    st.audit
        .record(&identity, "GET", "/api/process/history", "allow");
    let guard = st.process_history.lock().unwrap_or_else(|e| e.into_inner());
    Ok(Json(json!({
        "entries": guard.recent(100),
        "total": guard.len(),
        "persistence": "in-memory (restart resets processing history)"
    })))
}

// ---- GeoCRS API -------------------------------------------------------
// GET /api/crs is public (registry + accuracy). POST identify /
// validate / transform require the Security Gateway x-api-key (503
// cannot_judge when keys are unconfigured). Unknown or ambiguous CRS
// is 400 cannot_judge — a coordinate system is never assumed.

fn crs_error(e: geocrs::CrsError) -> (StatusCode, Json<Value>) {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({
            "error": e.code,
            "status": e.status,
            "message_zh": e.message_zh,
            "message_en": e.message_en,
        })),
    )
}

async fn crs_registry() -> Json<Value> {
    Json(json!({
        "module": "geocrs",
        "algorithm_version": geocrs::ALGORITHM_VERSION,
        "supported": geocrs::registry(),
        "accuracy": geocrs::accuracy_json(),
        "auth": "x-api-key required for POST /api/crs/identify|validate|transform; 503 cannot_judge when keys unconfigured",
        "limitations_en": "Only EPSG:3826 (TWD97 / TM2 zone 121), EPSG:4326 (lat,lon) and CRS84 (lon,lat); bare TWD97/WGS84 and EPSG:3825 (zone 119) are cannot_judge, never guessed or substituted; datum step ~1 m class (EPSG:3830 null transformation), not for cadastral/cm surveying.",
        "limitations_zh": "僅支援 EPSG:3826（TWD97 二度分帶 zone 121）、EPSG:4326（lat,lon）、CRS84（lon,lat）；僅寫 TWD97/WGS84 或 EPSG:3825（zone 119）回 cannot_judge，絕不臆測或代替；基準轉換約 1 m 等級（EPSG:3830 零位移），不適用地籍／公分級測量。"
    }))
}

#[derive(Deserialize)]
struct CrsIdentifyRequest {
    identifier: Option<String>,
}

async fn crs_identify(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<CrsIdentifyRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/crs/identify")?;
    let meta = geocrs::identify(req.identifier.as_deref()).map_err(crs_error)?;
    st.audit
        .record(&identity, "POST", "/api/crs/identify", "allow");
    Ok(Json(json!({ "status": "identified", "crs": meta })))
}

async fn crs_validate(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<geocrs::ClaimedMetadata>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/crs/validate")?;
    let report = geocrs::validate_metadata(&req).map_err(crs_error)?;
    st.audit
        .record(&identity, "POST", "/api/crs/validate", "allow");
    Ok(Json(json!(report)))
}

#[derive(Deserialize)]
struct CrsTransformRequest {
    source_crs: Option<String>,
    target_crs: Option<String>,
    coordinates: Vec<[f64; 2]>,
    input_axis_order: Option<String>,
    output_axis_order: Option<String>,
}

async fn crs_transform(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<CrsTransformRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/crs/transform")?;
    let result = geocrs::transform(
        req.source_crs.as_deref(),
        req.target_crs.as_deref(),
        &req.coordinates,
        req.input_axis_order.as_deref(),
        req.output_axis_order.as_deref(),
    )
    .map_err(crs_error)?;
    st.audit
        .record(&identity, "POST", "/api/crs/transform", "allow");
    Ok(Json(json!(result)))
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
        .route("/api/process", get(process_info))
        .route(
            "/api/process/point-in-polygon",
            post(process_point_in_polygon),
        )
        .route("/api/process/intersection", post(process_intersection))
        .route("/api/process/buffer", post(process_buffer))
        .route("/api/process/filter", post(process_filter))
        .route("/api/process/history", get(process_history))
        .route("/api/crs", get(crs_registry))
        .route("/api/crs/identify", post(crs_identify))
        .route("/api/crs/validate", post(crs_validate))
        .route("/api/crs/transform", post(crs_transform))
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
        process_history: Mutex::new(geoprocess::ProcessHistory::default()),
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
            process_history: Mutex::new(geoprocess::ProcessHistory::default()),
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

    #[tokio::test]
    async fn crs_transform_auth_and_unknown_crs() {
        let req = || CrsTransformRequest {
            source_crs: Some("CRS84".into()),
            target_crs: Some("EPSG:3826".into()),
            coordinates: vec![[121.025, 23.565]],
            input_axis_order: None,
            output_axis_order: None,
        };
        // Unconfigured keys: 503 cannot_judge, never silently allowed.
        let err = crs_transform(State(state_with_keys("")), HeaderMap::new(), Json(req()))
            .await
            .unwrap_err();
        assert_eq!(err.0, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(err.1 .0["status"], "cannot_judge");
        // Configured key: transform succeeds with documented accuracy.
        let st = state_with_keys("alice:s3cret");
        let mut h = HeaderMap::new();
        h.insert("x-api-key", "s3cret".parse().unwrap());
        let Json(v) = crs_transform(State(st.clone()), h.clone(), Json(req()))
            .await
            .unwrap();
        assert_eq!(v["source_crs"], "CRS84");
        assert_eq!(v["output_axis_order"], "easting_northing");
        let easting = v["coordinates"][0][0].as_f64().unwrap();
        assert!((easting - 252_552.02).abs() < 0.05);
        // Unknown/ambiguous CRS: 400 cannot_judge, never guessed.
        let bad = CrsTransformRequest {
            source_crs: Some("TWD97".into()),
            ..req()
        };
        let err = crs_transform(State(st), h, Json(bad)).await.unwrap_err();
        assert_eq!(err.0, StatusCode::BAD_REQUEST);
        assert_eq!(err.1 .0["status"], "cannot_judge");
        assert_eq!(err.1 .0["error"], "ambiguous_crs");
    }

    #[test]
    fn router_builds() {
        let _ = router(state_with_keys(""));
    }
}
