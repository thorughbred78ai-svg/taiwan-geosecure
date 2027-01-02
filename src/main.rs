// Taiwan GeoSecure / 台灣 GeoSecure 地理空間資料基礎設施
// Creator: HHHuang. License: MIT.
//
// Modules (v0.9.0):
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
//   - OGC expansion (crates/ogc-expansion, v0.5.0): incremental
//     Common/Records/Processes/Tiles/Connected Systems/EDR
//     foundation endpoints, self-tested only, NOT certified; no
//     conformance claimed beyond OGC API Features.
//   - GeoStream (crates/geostream, v0.6.0): Thing/Datastream/
//     Observation time-series and sensor integration layer adopting
//     the vocabulary shared by OGC SensorThings API and OGC API -
//     Connected Systems (neither conformance claimed), statistics,
//     CSV export, and normalizers for local MIT time-series APIs;
//     empty series are cannot_judge, never interpolated.
//   - GeoRisk Evidence (crates/georisk-evidence, v0.7.0):
//     standardized auditable analysis-result records (input dataset
//     ids/versions/integrity refs, algorithm/model versions,
//     parameters, execution timestamp, output ref, bilingual
//     limitations + uncertainty, SHA-256 content hash); missing
//     evidence is cannot_judge, never a verdict.
//   - GeoEDR (crates/geoedr, v0.9.0): OGC API - Environmental Data
//     Retrieval position/area/radius/cube/trajectory query concepts
//     over GeoStream observations + demo stations (incremental, NOT
//     certified, conformance_claimed=false); empty/null observations
//     are cannot_judge, never zero or interpolated.
//   - GeoFederation (crates/geofederation): declared-peer registry,
//     capability allowlist, checksummed snapshot persistence; no
//     live probe (SSRF avoidance), trust cannot_judge.
//   - Security Gateway (crates/security-gateway): hashed API keys
//     with rotation overlap (prev/next), token-bucket rate limiting,
//     SHA-256 hash-chained audit log with truncation anchor.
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
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use ogc_features::{feature_collection_json, query_features, Bbox, Collection, Feature, PageQuery};
use security_gateway::{ApiKeys, AuditLog, RateLimiter, DEFAULT_AUDIT_CAPACITY};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

mod ai_feature;
mod ai_status;
mod edge_ai;
mod pmtiles;
mod telemetry;
mod vision;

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
    stream: Mutex<geostream::StreamStore>,
    evidence: Mutex<georisk_evidence::EvidenceStore>,
    federation: Mutex<geofederation::FederationRegistry>,
    /// Operator-set snapshot path (GEOSEcure_FEDERATION_SNAPSHOT);
    /// None = in-memory only, reported honestly in /api/federation.
    federation_snapshot_path: Option<String>,
    /// Local-AI feature gate (start/stop buttons); does not control
    /// the shared Ollama daemon. Default on; AI_ENABLED=0 starts off.
    ai_enabled: AtomicBool,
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
        "modules": ["geotrust", "geocatalog", "geoprocess", "geocrs", "ogc-features", "ogc-expansion", "geostream", "georisk-evidence", "geoedr", "geofederation", "security-gateway"],
        "gateway_keys_configured": st.keys.is_configured(),
        "audit_entries": st.audit.len(),
    }))
}


// ---- Local AI status card: start/stop gate + load-adaptive params ----
async fn ai_status_h(State(st): State<Shared>) -> Json<Value> {
    Json(ai_feature::status(st.ai_enabled.load(Ordering::Relaxed), "127.0.0.1:11434"))
}

async fn ai_task_h(State(st): State<Shared>, Json(req): Json<Value>) -> Json<Value> {
    let enabled = st.ai_enabled.load(Ordering::Relaxed);
    let v = tokio::task::spawn_blocking(move || {
        ai_feature::run_task(enabled, &req, "Taiwan GeoSecure geospatial security", "127.0.0.1:11434")
    }).await.unwrap_or_else(|_| json!({"status":"cannot_judge","cannot_judge":true,"reason":"task_panicked"}));
    Json(v)
}

async fn ai_start_h(State(st): State<Shared>) -> Json<Value> {
    st.ai_enabled.store(true, Ordering::Relaxed);
    Json(ai_feature::status(true, "127.0.0.1:11434"))
}

async fn ai_stop_h(State(st): State<Shared>) -> Json<Value> {
    st.ai_enabled.store(false, Ordering::Relaxed);
    Json(ai_feature::status(false, "127.0.0.1:11434"))
}

async fn api_info(State(st): State<Shared>) -> Json<Value> {
    Json(json!({
        "service": SERVICE,
        "version": VERSION,
        "description_zh": "Taiwan GeoSecure：GeoTrust 資料完整性、GeoCatalog 資料目錄、GeoProcess 空間分析、GeoCRS 座標系統（TWD97/WGS 84）、OGC API Features、OGC 擴充（Common/Records/Processes/Tiles/Connected Systems/EDR 增量基礎端點，未認證）、GeoStream 時間序列/感測整合（Thing/Datastream/Observation，未認證）、GeoRisk Evidence 可稽核分析結果紀錄、GeoEDR 環境資料查詢（position/area/radius/cube/trajectory，未認證）、安全閘道。",
        "description_en": "Taiwan GeoSecure: GeoTrust integrity, GeoCatalog dataset metadata registry, GeoProcess spatial analysis, GeoCRS (TWD97/WGS 84), OGC API Features, OGC expansion (incremental Common/Records/Processes/Tiles/Connected Systems/EDR foundation, not certified), GeoStream time-series/sensor integration (Thing/Datastream/Observation, not certified), GeoRisk Evidence auditable analysis-result records, GeoEDR environmental data retrieval (position/area/radius/cube/trajectory, not certified), and Security Gateway.",
        "creator": "HHHuang",
        "license": "MIT",
        "gateway": {
            "keys_configured": st.keys.is_configured(),
            "auth": if st.keys.is_configured() { "x-api-key required for POST /api/catalog/*, POST /api/process/*, POST /api/crs/*, POST /api/stream/*, POST /api/evidence/*, /api/geotrust/verify and /api/gateway/audit" } else { "cannot_judge: GEOSEcure_API_KEYS not configured" },
            "rate_limit": "token bucket burst 60, refill 1/s per identity"
        },
        "catalog": {
            "sources": st.catalog.lock().map(|c| c.source_count()).unwrap_or(0),
            "datasets": st.catalog.lock().map(|c| c.dataset_count()).unwrap_or(0),
            "persistence": "in-memory (restart resets to the seeded demo catalog)",
            "note_en": "Unknown license/spatial/temporal metadata is cannot_judge, never guessed; Records view is incremental and not certified; no OGC Records conformance is claimed.",
            "note_zh": "未知授權/空間/時間 metadata 標示 cannot_judge，絕不臆測；Records 檢視為增量基礎實作未認證，不宣稱 OGC Records 符合性。"
        },
        "process": {
            "operations": ["point_in_polygon", "intersection", "buffer", "spatial_filter"],
            "algorithm_version": geoprocess::ALGORITHM_VERSION,
            "history_entries": st.process_history.lock().map(|h| h.len()).unwrap_or(0),
            "persistence": "in-memory (restart resets processing history)",
            "note_en": "CRS must be explicit (CRS84/EPSG:4326, input lon,lat); convex hole-free clip/target only for intersection/polygon buffer; OGC Processes sync execution wraps these operations incrementally (not certified); no conformance claimed.",
            "note_zh": "CRS 必須明示（CRS84/EPSG:4326，輸入 lon,lat）；交集/多邊形緩衝僅支援無洞凸多邊形；OGC Processes 同步執行增量包裝此四運算（未認證），不宣稱符合性。"
        },
        "crs": {
            "supported": ["EPSG:3826", "EPSG:4326", "CRS84"],
            "algorithm_version": geocrs::ALGORITHM_VERSION,
            "accuracy": geocrs::accuracy_json(),
            "note_en": "CRS identification, EPSG metadata/axis-order validation, TWD97<->WGS 84 transform. Unknown or ambiguous CRS (e.g. bare TWD97/WGS84) is cannot_judge/400, never guessed; EPSG:4326 authority order lat,lon, CRS84 lon,lat, EPSG:3826 easting,northing.",
            "note_zh": "CRS 識別、EPSG metadata／軸序驗證、TWD97↔WGS 84 轉換。未知或歧義 CRS（如僅寫 TWD97/WGS84）回 cannot_judge/400，絕不臆測；EPSG:4326 軸序 lat,lon、CRS84 lon,lat、EPSG:3826 easting,northing。"
        },
        "ogc_expansion": {
            "standards": ["Common", "Records", "Processes", "Tiles", "Connected Systems", "EDR"],
            "certification": "not_certified",
            "note_en": ogc_expansion::NOT_CERTIFIED_NOTE_EN,
            "note_zh": ogc_expansion::NOT_CERTIFIED_NOTE_ZH,
            "processes_auth": "POST /ogc/processes/{id}/execution requires x-api-key; 503 cannot_judge when keys unconfigured",
            "demo_note_en": "Connected Systems systems/datastreams and EDR stations are demo/sample data; no live observations are served.",
            "demo_note_zh": "Connected Systems systems/datastreams 與 EDR 站點為示範範例資料；不提供即時觀測值。"
        },
        "geostream": {
            "things": st.stream.lock().map(|g| g.thing_count()).unwrap_or(0),
            "datastreams": st.stream.lock().map(|g| g.datastream_count()).unwrap_or(0),
            "observations": st.stream.lock().map(|g| g.observation_count()).unwrap_or(0),
            "persistence": "in-memory (restart resets to the seeded demo store with zero observations)",
            "certification": "not_certified",
            "note_en": geostream::NOT_CERTIFIED_NOTE_EN,
            "note_zh": geostream::NOT_CERTIFIED_NOTE_ZH,
            "integration_sources": geostream::INTEGRATION_SOURCES.iter().map(|(id, shape, note)| json!({"id": id, "shape": shape, "note": note})).collect::<Vec<_>>(),
            "honesty_en": "Empty series and null results are cannot_judge (never safe/good, never zero); gaps are never interpolated; naive datetimes are Asia/Taipei (+08:00).",
            "honesty_zh": "空歷線與 null 測值標示 cannot_judge（不代表安全/良好，也不當作零）；缺口絕不內插；無時區時間以 Asia/Taipei（+08:00）解讀。"
        },
        "georisk_evidence": {
            "schema_version": georisk_evidence::SCHEMA_VERSION,
            "records": st.evidence.lock().map(|g| g.len()).unwrap_or(0),
            "cannot_judge_records": st.evidence.lock().map(|g| g.cannot_judge_count()).unwrap_or(0),
            "persistence": "in-memory (restart resets to the seeded demo record)",
            "auth": "POST /api/evidence/records|validate|verify require x-api-key; 503 cannot_judge when keys unconfigured; reads public",
            "note_en": georisk_evidence::NOTE_EN,
            "note_zh": georisk_evidence::NOTE_ZH
        },
        "geoedr": {
            "query_types": geoedr::QUERY_TYPES,
            "collections": [ogc_expansion::EDR_COLLECTION_ID, geoedr::GEOSTREAM_COLLECTION_ID],
            "certification": "not_certified",
            "conformance_claimed": false,
            "note_en": geoedr::NOT_CERTIFIED_NOTE_EN,
            "note_zh": geoedr::NOT_CERTIFIED_NOTE_ZH,
            "auth_en": "EDR queries are public reads; observations enter via GeoStream writes (POST /api/stream/*, x-api-key, 503 cannot_judge when keys unconfigured, 401 wrong key).",
            "auth_zh": "EDR 查詢為公開讀取；觀測經 GeoStream 寫入（POST /api/stream/*，需 x-api-key，未設回 503 cannot_judge，錯鑰 401）。"
        },
        "federation": {
            "peers": st.federation.lock().map(|g| g.len()).unwrap_or(0),
            "trust_status": "cannot_judge",
            "verified": false,
            "persistence": if st.federation_snapshot_path.is_some() { "snapshot file (GEOSEcure_FEDERATION_SNAPSHOT, checksummed, atomic write-through)" } else { "in-memory (set GEOSEcure_FEDERATION_SNAPSHOT to a file path for snapshot persistence; restart resets)" },
            "note_en": geofederation::NOTE_EN,
            "note_zh": geofederation::NOTE_ZH,
            "auth": "POST/DELETE /api/federation/* writes and snapshot export/import require x-api-key; 503 cannot_judge when keys unconfigured; peer list read public"
        },
        "endpoints": ["/", "/healthz", "/api/info", "/api/edr", "/ogc", "/ogc/conformance", "/ogc/conformance/checklist", "/ogc/api",
            "/ogc/records/collections", "/ogc/records/collections/{id}/items",
            "/ogc/records/collections/{id}/items/{recordId}",
            "/ogc/processes", "/ogc/processes/{id}", "POST /ogc/processes/{id}/execution",
            "/ogc/tileMatrixSets", "/ogc/tileMatrixSets/{id}",
            "/ogc/collections/{id}/tiles",
            "/ogc/collections/{id}/tiles/{tileMatrixSetId}/{tileMatrix}/{tileRow}/{tileCol}",
            "/ogc/systems", "/ogc/systems/{id}", "/ogc/systems/{id}/datastreams",
            "/ogc/edr/collections", "/ogc/edr/collections/{id}",
            "/ogc/edr/collections/{id}/position", "/ogc/edr/collections/{id}/area",
            "/ogc/edr/collections/{id}/radius", "/ogc/edr/collections/{id}/cube",
            "/ogc/edr/collections/{id}/trajectory",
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
            "/api/stream", "/api/stream/things", "POST /api/stream/things",
            "/api/stream/things/{id}", "/api/stream/datastreams",
            "POST /api/stream/datastreams", "/api/stream/datastreams/{id}",
            "/api/stream/datastreams/{id}/observations",
            "POST /api/stream/datastreams/{id}/observations",
            "/api/stream/datastreams/{id}/stats",
            "/api/stream/datastreams/{id}/observations.csv",
            "POST /api/stream/normalize",
            "/api/evidence", "/api/evidence/schema", "/api/evidence/records",
            "POST /api/evidence/records", "/api/evidence/records/{id}",
            "POST /api/evidence/validate", "POST /api/evidence/verify",
            "/api/stream/datastreams/{id}/quality",
            "/api/federation", "POST /api/federation/peers",
            "DELETE /api/federation/peers/{id}",
            "/api/federation/snapshot", "POST /api/federation/snapshot/import",
            "POST /api/geotrust/verify", "/api/gateway/audit"]
    }))
}

async fn ogc_landing() -> Json<Value> {
    Json(ogc_expansion::landing_json())
}

async fn ogc_conformance() -> Json<Value> {
    Json(ogc_expansion::conformance_json(ogc_features::CONFORMANCE))
}

async fn ogc_conformance_checklist() -> Json<Value> {
    Json(ogc_expansion::conformance_checklist_json())
}

async fn ogc_api() -> Json<Value> {
    Json(ogc_expansion::openapi_json(VERSION))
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
    let (dropped, anchor_hash) = st.audit.anchor();
    Ok(Json(json!({
        "entries": st.audit.recent(100),
        "chain_verified": st.audit.verify_chain(),
        "dropped_entries": dropped,
        "anchor_hash": anchor_hash,
        "truncation_note_en": "Entries form a SHA-256 hash chain; dropped_entries>0 means older history was ring-truncated and is cannot_judge beyond anchor_hash.",
        "truncation_note_zh": "紀錄形成 SHA-256 hash chain；dropped_entries>0 表示舊紀錄已被 ring 截斷，anchor_hash 之前為 cannot_judge。",
        "key_status": st.keys.key_status().iter().map(|(id, role, not_after)| json!({"id": id, "role": role, "not_after_epoch": not_after})).collect::<Vec<_>>(),
        "key_rotation_en": "GEOSEcure_API_KEYS: id:key current, id~next:key staged, id~prev:key@<epoch> previous accepted only until epoch. Key material/hashes are never returned.",
        "key_rotation_zh": "GEOSEcure_API_KEYS：id:key 現行、id~next:key 預佈、id~prev:key@<epoch> 前鑰僅接受至 epoch。永不回傳金鑰或其 hash。"
    })))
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
        "limitations_en": "CRS explicit (CRS84/EPSG:4326, input lon,lat); intersection/polygon buffer: convex hole-free clip/target only, otherwise cannot_judge; local equirectangular distance/area approximation; OGC Processes sync execution wraps these operations incrementally (not certified); no conformance claimed.",
        "limitations_zh": "CRS 必須明示（CRS84/EPSG:4326，輸入 lon,lat）；交集/多邊形緩衝僅支援無洞凸多邊形，否則 cannot_judge；距離/面積為本地等距圓柱近似；OGC Processes 同步執行增量包裝此四運算（未認證），不宣稱符合性。"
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

// ---- OGC expansion API (v0.5.0, incremental, not certified) ----------
// Common/Records/Processes/Tiles/Connected Systems/EDR foundation
// endpoints. Self-tested locally only; no official OGC conformance
// is claimed (see /ogc/conformance). Records read the GeoCatalog
// registry; Processes sync-execute wraps the four GeoProcess
// operations behind the Security Gateway x-api-key (503
// cannot_judge when keys unconfigured); Tiles serve GeoJSON vector
// tiles (WorldCRS84Quad); Connected Systems and EDR serve labelled
// demo data only, never live or fabricated observations.

fn ogc_not_found(what: &str, id: &str) -> (StatusCode, Json<Value>) {
    (
        StatusCode::NOT_FOUND,
        Json(json!({"error": format!("{what} not found"), "id": id})),
    )
}

fn ogc_bad_request(message: &str) -> (StatusCode, Json<Value>) {
    (StatusCode::BAD_REQUEST, Json(json!({"error": message})))
}

// Records: GeoCatalog datasets as a records collection.
async fn ogc_records_collections(State(st): State<Shared>) -> Json<Value> {
    let count = st.catalog.lock().map(|c| c.dataset_count()).unwrap_or(0);
    Json(json!({
        "collections": [ogc_expansion::records_collection_json(count)],
        "links": [{"href": "/ogc/records/collections", "rel": "self", "type": "application/json"}],
        "certification": "not_certified"
    }))
}

async fn ogc_records_collection(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if id != ogc_expansion::RECORDS_COLLECTION_ID {
        return Err(ogc_not_found("records collection", &id));
    }
    let count = st.catalog.lock().map(|c| c.dataset_count()).unwrap_or(0);
    Ok(Json(ogc_expansion::records_collection_json(count)))
}

#[derive(Deserialize)]
struct RecordsQuery {
    q: Option<String>,
    source: Option<String>,
    bbox: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
    #[serde(rename = "type")]
    record_type: Option<String>,
}

async fn ogc_records_items(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<RecordsQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if id != ogc_expansion::RECORDS_COLLECTION_ID {
        return Err(ogc_not_found("records collection", &id));
    }
    let bbox = match &q.bbox {
        None => None,
        Some(raw) => Some(Bbox::parse(raw).map(|b| b.0).ok_or_else(|| {
            ogc_bad_request("invalid bbox, expected minLon,minLat,maxLon,maxLat")
        })?),
    };
    let guard = st.catalog.lock().unwrap_or_else(|e| e.into_inner());
    let mut datasets = guard.search(q.q.as_deref(), q.source.as_deref(), bbox);
    if let Some(t) = q.record_type.as_deref() {
        if t != "dataset" {
            datasets.clear();
        }
    }
    let matched = datasets.len();
    let page_q = PageQuery::new(q.limit, q.offset, None);
    let features: Vec<Value> = datasets
        .iter()
        .skip(page_q.offset)
        .take(page_q.limit)
        .map(ogc_expansion::record_feature)
        .collect();
    let mut links = vec![json!({
        "href": format!("/ogc/records/collections/{id}/items"),
        "rel": "self", "type": "application/geo+json"
    })];
    if page_q.offset + features.len() < matched {
        links.push(json!({
            "href": format!("/ogc/records/collections/{id}/items?limit={}&offset={}", page_q.limit, page_q.offset + page_q.limit),
            "rel": "next", "type": "application/geo+json"
        }));
    }
    Ok(Json(json!({
        "type": "FeatureCollection",
        "features": features,
        "numberMatched": matched,
        "numberReturned": features.len(),
        "links": links,
        "certification": "not_certified"
    })))
}

async fn ogc_records_item(
    State(st): State<Shared>,
    Path((id, record_id)): Path<(String, String)>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if id != ogc_expansion::RECORDS_COLLECTION_ID {
        return Err(ogc_not_found("records collection", &id));
    }
    let guard = st.catalog.lock().unwrap_or_else(|e| e.into_inner());
    let dataset = guard
        .dataset_json(&record_id)
        .ok_or_else(|| ogc_not_found("record", &record_id))?;
    Ok(Json(ogc_expansion::record_feature(&dataset)))
}

// Processes: list/describe/sync-execute the four GeoProcess ops.
async fn ogc_processes() -> Json<Value> {
    Json(json!({
        "processes": ogc_expansion::PROCESSES.iter()
            .filter_map(|p| ogc_expansion::process_summary(p.0)).collect::<Vec<_>>(),
        "links": [{"href": "/ogc/processes", "rel": "self", "type": "application/json"}],
        "certification": "not_certified"
    }))
}

async fn ogc_process_describe(
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    ogc_expansion::process_description(&id)
        .map(Json)
        .ok_or_else(|| ogc_not_found("process", &id))
}

async fn ogc_process_execute(
    State(st): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if ogc_expansion::process_summary(&id).is_none() {
        return Err(ogc_not_found("process", &id));
    }
    let path = format!("/ogc/processes/{id}/execution");
    let identity = authorize(&st, &headers, &path)?;
    // OGC body is {"inputs": {...}}; bare inputs are also accepted
    // and documented in docs/API.md.
    let inputs = body.get("inputs").cloned().unwrap_or_else(|| body.clone());
    fn parse<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, (StatusCode, Json<Value>)> {
        serde_json::from_value(v)
            .map_err(|e| ogc_bad_request(&format!("invalid process inputs: {e}")))
    }
    let Json(result) = match id.as_str() {
        "point-in-polygon" => {
            let req: PointInPolygonRequest = parse(inputs)?;
            let crs = geoprocess::validate_crs(req.crs.as_deref()).map_err(process_error)?;
            let location =
                geoprocess::point_in_polygon(req.point, &req.polygon).map_err(process_error)?;
            let input = json!({"point": req.point, "polygon": req.polygon});
            finish_process(
                &st,
                &identity,
                &path,
                "point_in_polygon",
                &crs,
                &input,
                json!({}),
                json!({"location": location, "crs": crs}),
            )
        }
        "intersection" => {
            let req: IntersectionRequest = parse(inputs)?;
            let crs = geoprocess::validate_crs(req.crs.as_deref()).map_err(process_error)?;
            let hit = geoprocess::intersection(&req.subject, &req.clip).map_err(process_error)?;
            let area = match &hit {
                Some(p) => Some(geoprocess::polygon_area_m2(p).map_err(process_error)?),
                None => None,
            };
            let input = json!({"subject": req.subject, "clip": req.clip});
            finish_process(
                &st,
                &identity,
                &path,
                "intersection",
                &crs,
                &input,
                json!({}),
                json!({"intersects": hit.is_some(), "geometry": hit, "area_m2_approx": area, "crs": crs}),
            )
        }
        "buffer" => {
            let req: BufferRequest = parse(inputs)?;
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
            finish_process(
                &st,
                &identity,
                &path,
                "buffer",
                &crs,
                &input,
                json!({"distance_m": req.distance_m, "segments": segments}),
                json!({"geometry": geometry, "area_m2_approx": area, "crs": crs}),
            )
        }
        _ => {
            // spatial-filter (only remaining known id)
            let req: FilterRequest = parse(inputs)?;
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
                        message_en:
                            "Spatial filter requires exactly one of polygon, bbox, or center".into(),
                    }),
                    "invalid",
                ),
            };
            let matched = matched.map_err(process_error)?;
            let input = json!({"points": req.points, "polygon": req.polygon, "bbox": req.bbox,
                "center": req.center, "radius_m": req.radius_m});
            finish_process(
                &st,
                &identity,
                &path,
                "spatial_filter",
                &crs,
                &input,
                json!({"filter": kind}),
                json!({"filter": kind, "matched": matched.len(), "points": matched, "crs": crs}),
            )
        }
    };
    Ok(Json(json!({
        "process_id": id,
        "status": "successful",
        "mode": "sync-execute",
        "outputs": {"result": result},
        "certification": "not_certified"
    })))
}

// Tiles: WorldCRS84Quad metadata + GeoJSON vector tiles.
async fn ogc_tile_matrix_sets() -> Json<Value> {
    Json(json!({
        "tileMatrixSets": [{
            "id": ogc_expansion::TILE_MATRIX_SET_ID,
            "title": "World CRS84 Quad",
            "crs": "http://www.opengis.net/def/crs/OGC/1.3/CRS84",
            "links": [{"href": format!("/ogc/tileMatrixSets/{}", ogc_expansion::TILE_MATRIX_SET_ID), "rel": "self", "type": "application/json"}]
        }],
        "links": [{"href": "/ogc/tileMatrixSets", "rel": "self", "type": "application/json"}],
        "certification": "not_certified"
    }))
}

async fn ogc_tile_matrix_set(
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if id != ogc_expansion::TILE_MATRIX_SET_ID {
        return Err(ogc_not_found("tileMatrixSet", &id));
    }
    Ok(Json(ogc_expansion::tile_matrix_set_json()))
}

async fn ogc_collection_tiles(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (collection, _) = st
        .collections
        .iter()
        .find(|(c, _)| c.id == id)
        .ok_or_else(|| ogc_not_found("collection", &id))?;
    Ok(Json(json!({
        "tilesets": [{
            "title": format!("{} tiles (WorldCRS84Quad, GeoJSON)", collection.title_en),
            "dataType": "vector",
            "crs": "http://www.opengis.net/def/crs/OGC/1.3/CRS84",
            "tileMatrixSetId": ogc_expansion::TILE_MATRIX_SET_ID,
            "tileMatrixSetLimits": [],
            "extent": collection.extent_bbox.map(|b| json!({"spatial": {"bbox": [b]}})),
            "links": [
                {"href": format!("/ogc/tileMatrixSets/{}", ogc_expansion::TILE_MATRIX_SET_ID), "rel": "http://www.opengis.net/def/rel/ogc/1.0/tiling-scheme", "type": "application/json"},
                {"href": format!("/ogc/collections/{id}/tiles/{}/{{tileMatrix}}/{{tileRow}}/{{tileCol}}", ogc_expansion::TILE_MATRIX_SET_ID), "rel": "item", "type": "application/geo+json", "templated": true}
            ]
        }],
        "links": [{"href": format!("/ogc/collections/{id}/tiles"), "rel": "self", "type": "application/json"}],
        "certification": "not_certified"
    })))
}

async fn ogc_collection_tile(
    State(st): State<Shared>,
    Path((id, tms, level, row, col)): Path<(String, String, u32, u64, u64)>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if tms != ogc_expansion::TILE_MATRIX_SET_ID {
        return Err(ogc_not_found("tileMatrixSet", &tms));
    }
    let bbox = ogc_expansion::tile_bbox(level, row, col).ok_or_else(|| {
        ogc_bad_request("tileMatrix/tileRow/tileCol out of range for WorldCRS84Quad (levels 0-18)")
    })?;
    let (_, features) = st
        .collections
        .iter()
        .find(|(c, _)| c.id == id)
        .ok_or_else(|| ogc_not_found("collection", &id))?;
    // Point features inside the tile; unknown geometry is excluded
    // (its tile cannot be judged), never placed arbitrarily.
    let in_tile: Vec<Value> = features
        .iter()
        .filter(|f| {
            f.lon_lat()
                .map(|(lon, lat)| {
                    lon >= bbox[0] && lon <= bbox[2] && lat >= bbox[1] && lat <= bbox[3]
                })
                .unwrap_or(false)
        })
        .map(|f| f.to_json())
        .collect();
    Ok(Json(json!({
        "type": "FeatureCollection",
        "features": in_tile,
        "numberMatched": in_tile.len(),
        "numberReturned": in_tile.len(),
        "tile": {"tileMatrixSetId": tms, "tileMatrix": level, "tileRow": row, "tileCol": col, "bbox": bbox, "crs": "CRS84"},
        "links": [{"href": format!("/ogc/collections/{id}/tiles/{tms}/{level}/{row}/{col}"), "rel": "self", "type": "application/geo+json"}]
    })))
}

// ---- Geo formats batch 1: STAC / MVT / GeoParquet / 3D Tiles -------
// crates/geo-formats (vendored from taiwan-shared-crates). Self-tested
// only, not certified; unknowns are cannot_judge. Demo data only here.
fn geo_meta(c: &Collection, features: &[Feature]) -> geo_formats::CollectionMeta {
    let mut m = geo_formats::CollectionMeta::new(
        &c.id,
        format!("{} / {}", c.title_en, c.title),
        format!("{} / {}", c.description_en, c.description),
    );
    m.bbox = c.extent_bbox;
    m.license = Some("MIT".into()); // labelled demo data, this repo
    m.item_count = Some(features.len());
    m
}
fn geo_lookup<'a>(st: &'a Shared, id: &str) -> Option<(&'a Collection, &'a Vec<Feature>)> {
    st.collections
        .iter()
        .find(|(c, _)| c.id == id)
        .map(|(c, f)| (c, f))
}
fn geo_json_features(features: &[Feature]) -> Vec<Value> {
    features.iter().map(|f| f.to_json()).collect()
}
fn geo_bbox_filter(features: Vec<Value>, bbox: &Option<String>) -> Result<Vec<Value>, Response> {
    let Some(raw) = bbox else { return Ok(features) };
    let bb = Bbox::parse(raw).map(|b| b.0).ok_or_else(|| {
        (StatusCode::BAD_REQUEST,
         Json(json!({"code": "InvalidParameterValue", "description": "invalid bbox, expected minLon,minLat,maxLon,maxLat", "judgeable": false})))
            .into_response()
    })?;
    Ok(features
        .into_iter()
        .filter(|f| {
            f.get("geometry")
                .and_then(geo_formats::geometry_bbox)
                .map(|b| geo_formats::bbox_intersects(b, bb))
                .unwrap_or(false)
        })
        .collect())
}
fn geo_not_found(id: &str) -> Response {
    (StatusCode::NOT_FOUND,
     Json(json!({"code": "NotFound", "description": "unknown collection", "id": id, "judgeable": false})))
        .into_response()
}
fn geo_binary(content_type: &'static str, bytes: Vec<u8>, extra: Vec<(&'static str, String)>) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(header::CONTENT_TYPE, content_type.parse().unwrap());
    for (k, v) in extra {
        if let Ok(v) = v.parse() {
            headers.insert(header::HeaderName::from_static(k), v);
        }
    }
    (headers, bytes).into_response()
}
#[derive(Deserialize, Default)]
struct StacSearchQ {
    collections: Option<String>,
    bbox: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
}
async fn stac_catalog_h(State(st): State<Shared>) -> Json<Value> {
    let metas: Vec<_> = st.collections.iter().map(|(c, f)| geo_meta(c, f)).collect();
    Json(geo_formats::stac_catalog(
        "taiwan-geosecure",
        "Taiwan GeoSecure STAC / 台灣 GeoSecure STAC 目錄",
        "Labelled demo collections as STAC. Self-tested only, not certified; unknown values are cannot_judge. / 示範 collection 的 STAC 目錄；僅自測未認證，未知值 cannot_judge。",
        &metas,
    ))
}
async fn stac_collections_h(State(st): State<Shared>) -> Json<Value> {
    let metas: Vec<_> = st.collections.iter().map(|(c, f)| geo_meta(c, f)).collect();
    Json(geo_formats::stac_collections(&metas))
}
async fn stac_collection_h(State(st): State<Shared>, Path(id): Path<String>) -> Response {
    match geo_lookup(&st, &id) {
        Some((c, f)) => Json(geo_formats::stac_collection(&geo_meta(c, f))).into_response(),
        None => geo_not_found(&id),
    }
}
async fn stac_items_h(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<ItemsQuery>,
) -> Response {
    let Some((_, features)) = geo_lookup(&st, &id) else {
        return geo_not_found(&id);
    };
    let rows = match geo_bbox_filter(geo_json_features(features), &q.bbox) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let matched = rows.len();
    let limit = q.limit.unwrap_or(100).clamp(1, 1000);
    let offset = q.offset.unwrap_or(0);
    let items: Vec<Value> = rows
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|f| geo_formats::stac_item(&f, &id))
        .collect();
    let next = (offset + items.len() < matched).then(|| {
        format!(
            "/stac/collections/{id}/items?limit={limit}&offset={}",
            offset + items.len()
        )
    });
    Json(geo_formats::stac_item_collection(
        items,
        matched,
        &format!("/stac/collections/{id}/items?limit={limit}&offset={offset}"),
        next,
    ))
    .into_response()
}
async fn stac_search_h(State(st): State<Shared>, Query(q): Query<StacSearchQ>) -> Response {
    let wanted: Option<Vec<String>> = q.collections.as_ref().map(|s| {
        s.split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect()
    });
    let mut rows: Vec<Value> = Vec::new();
    for (c, features) in &st.collections {
        if wanted.as_ref().map(|w| !w.contains(&c.id)).unwrap_or(false) {
            continue;
        }
        for f in geo_json_features(features) {
            rows.push(geo_formats::stac_item(&f, &c.id));
        }
    }
    let rows = match geo_bbox_filter(rows, &q.bbox) {
        Ok(r) => r,
        Err(e) => return e,
    };
    let matched = rows.len();
    let limit = q.limit.unwrap_or(100).clamp(1, 1000);
    let offset = q.offset.unwrap_or(0);
    let items: Vec<Value> = rows.into_iter().skip(offset).take(limit).collect();
    let next = (offset + items.len() < matched)
        .then(|| format!("/stac/search?limit={limit}&offset={}", offset + items.len()));
    Json(geo_formats::stac_item_collection(
        items,
        matched,
        &format!("/stac/search?limit={limit}&offset={offset}"),
        next,
    ))
    .into_response()
}
async fn tilejson_h(State(st): State<Shared>, Path(id): Path<String>) -> Response {
    match geo_lookup(&st, &id) {
        Some((c, _)) => {
            Json(geo_formats::tilejson(&id, &c.title_en, c.extent_bbox)).into_response()
        }
        None => geo_not_found(&id),
    }
}

// ---- PMTiles v3 (batch1 2026-12-31) ----
// GET /pmtiles/{id}.pmtiles?max_zoom=10  single-file MVT archive,
// generated on demand; Range supported for pmtiles.js/MapLibre.
// GET /api/pmtiles  endpoint documentation + collection list.
// No geometry / too many tiles / bad zoom => cannot_judge JSON,
// never an empty or guessed archive.
#[derive(Deserialize, Default)]
struct PmtilesQ { max_zoom: Option<u32> }

fn pmtiles_cannot_judge(msg: &str) -> Response {
    (StatusCode::UNPROCESSABLE_ENTITY,
     Json(json!({"code": "cannot_judge", "judgeable": false, "status": "cannot_judge",
                 "description": msg})))
        .into_response()
}

fn pmtiles_archive(id: &str, features: &[Value], q: &PmtilesQ, headers: &HeaderMap) -> Response {
    let max_zoom = q.max_zoom.unwrap_or(pmtiles::PMTILES_DEFAULT_MAX_ZOOM);
    if max_zoom > pmtiles::PMTILES_MAX_ZOOM {
        return pmtiles_cannot_judge("max_zoom out of range (0-14); cannot_judge");
    }
    let Some(bbox) = geo_formats::features_bbox(features) else {
        return pmtiles_cannot_judge(
            "collection has no geometry to tile; cannot_judge (not empty/safe)");
    };
    let feat_bboxes: Vec<[f64; 4]> = features.iter()
        .filter_map(|f| f.get("geometry").and_then(geo_formats::geometry_bbox))
        .collect();
    let mut candidates = 0usize;
    for z in 0..=max_zoom {
        let (x0, y0, x1, y1) = pmtiles::tile_range(bbox, z);
        candidates += ((x1 - x0 + 1) * (y1 - y0 + 1)) as usize;
    }
    if candidates > pmtiles::PMTILES_MAX_TILES {
        return pmtiles_cannot_judge(
            "tile count would exceed cap; retry with a lower max_zoom; cannot_judge");
    }
    let mut tiles = Vec::new();
    for z in 0..=max_zoom {
        let (x0, y0, x1, y1) = pmtiles::tile_range(bbox, z);
        for x in x0..=x1 {
            for y in y0..=y1 {
                let Some(tb) = geo_formats::mercator_tile_bbox(z, x, y) else { continue };
                if !feat_bboxes.iter().any(|fb| geo_formats::bbox_intersects(*fb, tb)) {
                    continue;
                }
                if let Some(bytes) = geo_formats::encode_mvt(id, features, z, x, y) {
                    tiles.push((z, x, y, bytes));
                }
            }
        }
    }
    if tiles.is_empty() {
        return pmtiles_cannot_judge("no tiles generated; cannot_judge (not empty/safe)");
    }
    let metadata = json!({
        "name": id, "format": "pbf", "type": "overlay",
        "description": "Generated on demand from live collection features. \
            Features without geometry are excluded and never guessed; \
            missing data is cannot_judge, never safe. Not certified.",
        "vector_layers": [{"id": id, "fields": {}}],
        "languages": ["zh-TW", "en", "ja", "ko", "fr", "de"],
        "i18n_note": "Homepage main copy translated into six languages; \
            untranslated content remains zh-TW/en (partial, labelled in UI).",
    }).to_string();
    let archive = pmtiles::build_pmtiles(tiles, &metadata, bbox, 0, max_zoom);
    pmtiles::pmtiles_response(archive, &format!("{id}.pmtiles"), headers)
}

fn pmtiles_info_json(service: &str, collections: Vec<String>) -> Value {
    json!({
        "service": service,
        "format": "PMTiles v3 (MVT, uncompressed, generated on demand)",
        "endpoint": "/pmtiles/{collection}.pmtiles?max_zoom=10",
        "max_zoom_range": [0, pmtiles::PMTILES_MAX_ZOOM],
        "range_requests": "supported (single range, 206)",
        "collections": collections,
        "languages": ["zh-TW", "en", "ja", "ko", "fr", "de"],
        "limitations": "Features without geometry are excluded and never guessed; \
            no-geometry / over-cap requests return cannot_judge, never an empty \
            archive. Geometry is not clipped/simplified beyond the MVT encoder. \
            Self-tested locally only, not certified.",
        "judgeable": true,
    })
}

async fn pmtiles_h(State(st): State<Shared>, Path(id): Path<String>,
                   Query(q): Query<PmtilesQ>, headers: HeaderMap) -> Response {
    let id = id.strip_suffix(".pmtiles").unwrap_or(&id).to_string();
    let Some((_, features)) = geo_lookup(&st, &id) else {
        return geo_not_found(&id);
    };
    pmtiles_archive(&id, &geo_json_features(features), &q, &headers)
}
async fn pmtiles_info_h(State(st): State<Shared>) -> Json<Value> {
    Json(pmtiles_info_json("taiwan-geosecure",
        st.collections.iter().map(|(c, _)| c.id.clone()).collect()))
}

async fn tile_mvt_h(
    State(st): State<Shared>,
    Path((id, z, x, y)): Path<(String, u32, u32, String)>,
) -> Response {
    let Some((_, features)) = geo_lookup(&st, &id) else {
        return geo_not_found(&id);
    };
    let Some(y) = y.strip_suffix(".mvt").and_then(|s| s.parse::<u32>().ok()) else {
        return (StatusCode::BAD_REQUEST,
                Json(json!({"code": "InvalidParameterValue", "description": "tile path must end .mvt with numeric y", "judgeable": false})))
            .into_response();
    };
    match geo_formats::encode_mvt(&id, &geo_json_features(features), z, x, y) {
        Some(bytes) => geo_binary("application/vnd.mapbox-vector-tile", bytes, vec![]),
        None => (StatusCode::BAD_REQUEST,
                 Json(json!({"code": "InvalidParameterValue", "description": "z/x/y out of range (z 0-18)", "judgeable": false})))
            .into_response(),
    }
}
async fn geoparquet_h(State(st): State<Shared>, Path(id): Path<String>) -> Response {
    let Some((_, features)) = geo_lookup(&st, &id) else {
        return geo_not_found(&id);
    };
    let (bytes, written, excluded) = geo_formats::write_geoparquet(&geo_json_features(features));
    geo_binary(
        "application/vnd.apache.parquet",
        bytes,
        vec![
            ("x-geoparquet-written", written.to_string()),
            ("x-geoparquet-excluded-no-geometry", excluded.to_string()),
        ],
    )
}
async fn tileset_h(State(st): State<Shared>, Path(id): Path<String>) -> Response {
    let Some((c, features)) = geo_lookup(&st, &id) else {
        return geo_not_found(&id);
    };
    let pts = geo_json_features(features);
    let count = pts
        .iter()
        .filter(|f| f.pointer("/geometry/type").and_then(Value::as_str) == Some("Point"))
        .count();
    Json(geo_formats::tileset_json(
        c.extent_bbox,
        "points.glb",
        count,
    ))
    .into_response()
}
async fn glb_h(State(st): State<Shared>, Path(id): Path<String>) -> Response {
    let Some((_, features)) = geo_lookup(&st, &id) else {
        return geo_not_found(&id);
    };
    match geo_formats::glb_points(&geo_json_features(features)) {
        Some(bytes) => geo_binary("model/gltf-binary", bytes, vec![]),
        None => (StatusCode::NOT_FOUND,
                 Json(json!({"code": "CannotJudge", "description": "no point features; no 3D content fabricated", "judgeable": false})))
            .into_response(),
    }
}

// Connected Systems: labelled demo systems/datastreams only.
async fn ogc_systems() -> Json<Value> {
    let systems = ogc_expansion::demo_systems();
    Json(json!({
        "type": "FeatureCollection",
        "features": systems,
        "numberMatched": systems.len(),
        "numberReturned": systems.len(),
        "demo": true,
        "note_en": "Demo systems (sample data, not live sensors); no live observations are served.",
        "note_zh": "示範系統（範例資料，非即時感測器）；不提供即時觀測值。",
        "links": [{"href": "/ogc/systems", "rel": "self", "type": "application/geo+json"}],
        "certification": "not_certified"
    }))
}

async fn ogc_system(Path(id): Path<String>) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    ogc_expansion::demo_systems()
        .into_iter()
        .find(|s| s.get("id").and_then(|v| v.as_str()) == Some(id.as_str()))
        .map(Json)
        .ok_or_else(|| ogc_not_found("system", &id))
}

async fn ogc_system_datastreams(
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let datastreams =
        ogc_expansion::demo_datastreams(&id).ok_or_else(|| ogc_not_found("system", &id))?;
    Ok(Json(json!({
        "items": datastreams,
        "numberMatched": datastreams.len(),
        "numberReturned": datastreams.len(),
        "demo": true,
        "links": [{"href": format!("/ogc/systems/{id}/datastreams"), "rel": "self", "type": "application/json"}],
        "certification": "not_certified"
    })))
}

async fn ogc_datastream_observations(
    Path((id, datastream_id)): Path<(String, String)>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let datastreams =
        ogc_expansion::demo_datastreams(&id).ok_or_else(|| ogc_not_found("system", &id))?;
    if !datastreams
        .iter()
        .any(|d| d.get("id").and_then(|v| v.as_str()) == Some(datastream_id.as_str()))
    {
        return Err(ogc_not_found("datastream", &datastream_id));
    }
    // Honest empty result: demo metadata only, no fabricated values.
    Ok(Json(json!({
        "items": [],
        "numberMatched": 0,
        "numberReturned": 0,
        "status": "cannot_judge",
        "demo": true,
        "note_en": "Demo datastream: no live or fabricated observation values are served.",
        "note_zh": "示範 datastream：不提供即時或捏造的觀測值。",
        "links": [{"href": format!("/ogc/systems/{id}/datastreams/{datastream_id}/observations"), "rel": "self", "type": "application/json"}]
    })))
}

// GeoEDR (v0.9.0): OGC API - Environmental Data Retrieval query
// concepts (position/area/radius/cube/trajectory) over two
// collections: demo-stations (labelled sample, no observations)
// and geostream-observations (GeoStream Things/Datastreams/
// Observations, incl. series normalized from local MIT APIs).
// Incremental and NOT certified (conformance_claimed=false).
// Queries are public reads; data enters only via GeoStream writes
// behind x-api-key (503 cannot_judge unconfigured, 401 bad key).

#[derive(Deserialize, Default)]
struct EdrQuery {
    coords: Option<String>,
    bbox: Option<String>,
    #[serde(rename = "parameter-name")]
    parameter_name: Option<String>,
    datetime: Option<String>,
    within: Option<String>,
    #[serde(rename = "within-units")]
    within_units: Option<String>,
    crs: Option<String>,
    f: Option<String>,
}

impl EdrQuery {
    fn raw(&self) -> geoedr::RawQuery {
        geoedr::RawQuery {
            coords: self.coords.clone(),
            bbox: self.bbox.clone(),
            parameter_name: self.parameter_name.clone(),
            datetime: self.datetime.clone(),
            within: self.within.clone(),
            within_units: self.within_units.clone(),
            crs: self.crs.clone(),
            format: self.f.clone(),
        }
    }
}

/// Build GeoEDR stations for one collection; `None` = unknown id.
fn edr_stations(st: &Shared, id: &str) -> Option<Vec<geoedr::Station>> {
    if id == ogc_expansion::EDR_COLLECTION_ID {
        let (_, features) = st.collections.iter().find(|(c, _)| c.id == id)?;
        return Some(
            features
                .iter()
                .map(|f| geoedr::Station {
                    id: f.id.clone(),
                    name_zh: f
                        .properties
                        .get("name_zh")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&f.id)
                        .to_string(),
                    name_en: f
                        .properties
                        .get("name_en")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&f.id)
                        .to_string(),
                    lon_lat: f.lon_lat(),
                    demo: true,
                    series: vec![geoedr::Series {
                        parameter: "demo_station".into(),
                        unit: "demo".into(),
                        datastream_id: format!("{}-demo-station", f.id),
                        source: Some("demo".into()),
                        demo: true,
                        observations: vec![],
                    }],
                })
                .collect(),
        );
    }
    if id == geoedr::GEOSTREAM_COLLECTION_ID {
        let guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
        let datastreams = guard.all_datastreams();
        let stations = guard
            .all_things()
            .into_iter()
            .map(|thing| {
                let series = datastreams
                    .iter()
                    .filter(|d| d.thing_id == thing.id)
                    .map(|d| geoedr::Series {
                        parameter: d.observed_property.clone(),
                        unit: d.unit.clone(),
                        datastream_id: d.id.clone(),
                        source: d.source.clone(),
                        demo: d.demo,
                        observations: guard
                            .observations(&d.id, None, None)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|o| (o.epoch, o.result))
                            .collect(),
                    })
                    .collect();
                geoedr::Station {
                    id: thing.id,
                    name_zh: thing.name_zh,
                    name_en: thing.name_en,
                    lon_lat: thing.location.map(|l| (l.lon, l.lat)),
                    demo: thing.demo,
                    series,
                }
            })
            .collect();
        return Some(stations);
    }
    None
}

fn edr_collection_value(st: &Shared, id: &str) -> Option<Value> {
    let stations = edr_stations(st, id)?;
    // Demo collection keeps the ogc-expansion metadata shape,
    // enriched with live station/parameter counts from geoedr.
    if id == ogc_expansion::EDR_COLLECTION_ID {
        let mut v = ogc_expansion::edr_collection_json();
        let live = geoedr::collection_json(id, &stations);
        if let (Some(obj), Some(live_obj)) = (v.as_object_mut(), live.as_object()) {
            for key in [
                "station_count",
                "stations_with_known_position",
                "parameter_names",
                "extent",
                "conformance_claimed",
                "certification",
            ] {
                if let Some(val) = live_obj.get(key) {
                    obj.insert(key.into(), val.clone());
                }
            }
        }
        return Some(v);
    }
    Some(geoedr::collection_json(id, &stations))
}

async fn ogc_edr_landing(State(st): State<Shared>) -> Json<Value> {
    let collections: Vec<Value> = [
        ogc_expansion::EDR_COLLECTION_ID,
        geoedr::GEOSTREAM_COLLECTION_ID,
    ]
    .iter()
    .filter_map(|id| edr_collection_value(&st, id))
    .collect();
    Json(json!({
        "title": "Taiwan GeoSecure GeoEDR (environmental data retrieval, incremental, not certified)",
        "title_zh": "Taiwan GeoSecure GeoEDR（環境資料查詢，增量，未認證）",
        "query_types": geoedr::QUERY_TYPES,
        "collections": collections,
        "links": [
            {"href": "/ogc/edr", "rel": "self", "type": "application/json"},
            {"href": "/ogc/edr/collections", "rel": "data", "type": "application/json"},
            {"href": "/api/edr", "rel": "describedby", "type": "application/json"},
            {"href": "/ogc/conformance", "rel": "conformance", "type": "application/json"}
        ],
        "note_en": geoedr::NOT_CERTIFIED_NOTE_EN,
        "note_zh": geoedr::NOT_CERTIFIED_NOTE_ZH,
        "conformance_claimed": false,
        "certification": "not_certified"
    }))
}

async fn ogc_edr_collections(State(st): State<Shared>) -> Json<Value> {
    let collections: Vec<Value> = [
        ogc_expansion::EDR_COLLECTION_ID,
        geoedr::GEOSTREAM_COLLECTION_ID,
    ]
    .iter()
    .filter_map(|id| edr_collection_value(&st, id))
    .collect();
    Json(json!({
        "collections": collections,
        "links": [{"href": "/ogc/edr/collections", "rel": "self", "type": "application/json"}],
        "conformance_claimed": false,
        "certification": "not_certified"
    }))
}

async fn ogc_edr_collection(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    edr_collection_value(&st, &id)
        .map(Json)
        .ok_or_else(|| ogc_not_found("EDR collection", &id))
}

async fn edr_query(
    st: Shared,
    id: String,
    kind: &'static str,
    q: EdrQuery,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let stations = edr_stations(&st, &id).ok_or_else(|| ogc_not_found("EDR collection", &id))?;
    let params = geoedr::parameter_names(&stations);
    let parsed = geoedr::parse_query(kind, &q.raw(), &params)
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(e.to_json())))?;
    let mut result = geoedr::execute(&id, &stations, &parsed);
    if kind == "position" {
        if let Some(nearest) = result["features"][0]["id"].as_str().map(str::to_string) {
            if let Some(query) = result.get_mut("query").and_then(|v| v.as_object_mut()) {
                query.insert("nearest_station".into(), json!(nearest));
                // Backwards-compatible v0.5.0 field name.
                query.insert("nearest_demo_station".into(), json!(nearest));
            }
        }
    }
    Ok(Json(result))
}

async fn ogc_edr_position(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<EdrQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    edr_query(st, id, "position", q).await
}

async fn ogc_edr_area(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<EdrQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    edr_query(st, id, "area", q).await
}

async fn ogc_edr_radius(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<EdrQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    edr_query(st, id, "radius", q).await
}

async fn ogc_edr_cube(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<EdrQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    edr_query(st, id, "cube", q).await
}

async fn ogc_edr_trajectory(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<EdrQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    edr_query(st, id, "trajectory", q).await
}

async fn edr_info(State(st): State<Shared>) -> Json<Value> {
    let collections: Vec<Value> = [
        ogc_expansion::EDR_COLLECTION_ID,
        geoedr::GEOSTREAM_COLLECTION_ID,
    ]
    .iter()
    .filter_map(|id| {
        let stations = edr_stations(&st, id)?;
        Some(json!({
            "id": id,
            "stations": stations.len(),
            "stations_with_known_position": stations.iter().filter(|s| s.lon_lat.is_some()).count(),
            "parameters": geoedr::parameter_names(&stations),
            "observations": stations.iter().flat_map(|s| s.series.iter()).map(|x| x.observations.len()).sum::<usize>(),
            "observations_with_value": stations.iter().flat_map(|s| s.series.iter()).flat_map(|x| x.observations.iter()).filter(|o| o.1.is_some()).count()
        }))
    })
    .collect();
    Json(json!({
        "module": "geoedr",
        "version": VERSION,
        "query_types": geoedr::QUERY_TYPES,
        "collections": collections,
        "parameters_en": "coords WKT POINT/POLYGON/LINESTRING (CRS84 lon,lat only; other crs rejected, axis order never guessed); cube bbox=minLon,minLat,maxLon,maxLat (vertical z = cannot_judge); radius/trajectory within + within-units=m|km (trajectory corridor half-width, default 0); parameter-name comma list (unknown rejected); datetime instant or start/end with .. open ends (epoch or RFC 3339, naive = Asia/Taipei, exact/range match, never interpolated); f=geojson only.",
        "parameters_zh": "coords 為 WKT POINT/POLYGON/LINESTRING（僅 CRS84 lon,lat；其他 crs 拒絕，絕不臆測軸序）；cube bbox=minLon,minLat,maxLon,maxLat（垂直 z 為 cannot_judge）；radius/trajectory within + within-units=m|km（trajectory 為走廊半寬，預設 0）；parameter-name 逗號清單（未知拒絕）；datetime 瞬時或 start/end（.. 為開放端；epoch 或 RFC 3339，無時區以 Asia/Taipei 解讀，精確/區間比對，絕不內插）；僅 f=geojson。",
        "honesty_en": "Empty results and null values are cannot_judge (never zero, safe, or good); unknown-position stations are excluded and counted; demo-stations carry no observations. EDR queries are public reads; observations enter via GeoStream writes (x-api-key, 503 cannot_judge when keys unconfigured, 401 wrong key).",
        "honesty_zh": "空結果與 null 測值標示 cannot_judge（絕不當作零、安全或良好）；座標未知站點排除並計數；demo-stations 無觀測值。EDR 查詢為公開讀取；觀測經 GeoStream 寫入（需 x-api-key，未設回 503 cannot_judge，錯鑰 401）。",
        "note_en": geoedr::NOT_CERTIFIED_NOTE_EN,
        "note_zh": geoedr::NOT_CERTIFIED_NOTE_ZH,
        "conformance_claimed": false,
        "certification": "not_certified",
        "endpoints": ["/ogc/edr", "/ogc/edr/collections", "/ogc/edr/collections/{id}",
            "/ogc/edr/collections/{id}/position", "/ogc/edr/collections/{id}/area",
            "/ogc/edr/collections/{id}/radius", "/ogc/edr/collections/{id}/cube",
            "/ogc/edr/collections/{id}/trajectory"]
    }))
}

// ---- GeoStream API (v0.6.0) ------------------------------------------
// Reads are public on loopback; writes and normalize require the
// Security Gateway x-api-key (503 cannot_judge when keys are
// unconfigured). Thing/Datastream/Observation vocabulary follows OGC
// SensorThings / Connected Systems concepts; no conformance claimed.

fn stream_error(e: geostream::StreamError) -> (StatusCode, Json<Value>) {
    let status = match e.code {
        "unknown_thing" | "unknown_datastream" => StatusCode::NOT_FOUND,
        "duplicate_thing" | "duplicate_datastream" => StatusCode::CONFLICT,
        "capacity_exceeded" => StatusCode::PAYLOAD_TOO_LARGE,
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

async fn stream_info(State(st): State<Shared>) -> Json<Value> {
    let guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    Json(json!({
        "module": "geostream",
        "version": VERSION,
        "model": ["Thing", "Datastream", "Observation"],
        "evaluation_en": "SensorThings API offers the mature Thing/Sensor/ObservedProperty/Datastream/Observation model with OData queries and MQTT; Connected Systems is the OGC API family member (System/Datastream/Observation over REST+GeoJSON). GeoStream adopts their shared vocabulary behind a small explicit REST API and normalizers for local MIT time-series shapes; full STA (OData $filter/$expand, MQTT, tasking) is out of scope for this lightweight loopback service. See docs/GEOSTREAM.md.",
        "evaluation_zh": "SensorThings API 提供成熟的 Thing/Sensor/ObservedProperty/Datastream/Observation 模型與 OData 查詢、MQTT；Connected Systems 為 OGC API 家族成員（System/Datastream/Observation，REST+GeoJSON）。GeoStream 採用兩者共通詞彙，以小型明確 REST API 與本機 MIT 時間序列正規化器實作；完整 STA（OData $filter/$expand、MQTT、tasking）超出本輕量 loopback 服務範圍。詳見 docs/GEOSTREAM.md。",
        "certification": "not_certified",
        "note_en": geostream::NOT_CERTIFIED_NOTE_EN,
        "note_zh": geostream::NOT_CERTIFIED_NOTE_ZH,
        "things": guard.thing_count(),
        "datastreams": guard.datastream_count(),
        "observations": guard.observation_count(),
        "persistence": "in-memory (restart resets to the seeded demo store with zero observations)",
        "time_en": "from/to and phenomenon_time accept epoch seconds or RFC 3339; naive datetimes are Asia/Taipei (+08:00); stored at one-second resolution, reported as phenomenon_time_utc.",
        "time_zh": "from/to 與 phenomenon_time 接受 epoch 秒或 RFC 3339；無時區時間以 Asia/Taipei（+08:00）解讀；儲存解析度一秒，以 phenomenon_time_utc 回報。",
        "honesty_en": "Empty series and null results are cannot_judge (never safe/good, never zero); gaps are never interpolated or derived from another variable; demo datastreams carry no observations.",
        "honesty_zh": "空歷線與 null 測值標示 cannot_judge（不代表安全/良好，也不當作零）；缺口絕不內插、不由其他變數推導；示範 datastream 無觀測值。",
        "integration_sources": geostream::INTEGRATION_SOURCES.iter().map(|(id, shape, note)| json!({"id": id, "shape": shape, "note": note})).collect::<Vec<_>>(),
        "endpoints": ["/api/stream/things", "/api/stream/datastreams",
            "/api/stream/datastreams/{id}/observations?from=&to=&limit=&offset=",
            "/api/stream/datastreams/{id}/stats?from=&to=",
            "/api/stream/datastreams/{id}/observations.csv?from=&to=",
            "POST /api/stream/things", "POST /api/stream/datastreams",
            "POST /api/stream/datastreams/{id}/observations",
            "POST /api/stream/normalize"]
    }))
}

#[derive(Deserialize)]
struct StreamListQuery {
    q: Option<String>,
    thing_id: Option<String>,
    observed_property: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
}

fn page<T>(items: Vec<T>, limit: Option<usize>, offset: Option<usize>) -> (Vec<T>, usize) {
    let total = items.len();
    let offset = offset.unwrap_or(0).min(total);
    let limit = limit.unwrap_or(500).clamp(1, 5000);
    (items.into_iter().skip(offset).take(limit).collect(), total)
}

async fn stream_things(State(st): State<Shared>, Query(q): Query<StreamListQuery>) -> Json<Value> {
    let guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    let (things, total) = page(guard.things(q.q.as_deref()), q.limit, q.offset);
    Json(json!({ "things": things, "count": things.len(), "total": total }))
}

async fn stream_thing(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    guard
        .thing(&id)
        .map(|t| Json(guard.thing_json(t)))
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({
                    "error": "unknown_thing",
                    "message_zh": format!("Thing {id} 未註冊"),
                    "message_en": format!("thing {id} is not registered"),
                })),
            )
        })
}

async fn stream_create_thing(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(thing): Json<geostream::Thing>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/stream/things")?;
    let mut guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    let created = guard.add_thing(thing).map_err(stream_error)?;
    st.audit
        .record(&identity, "POST", "/api/stream/things", "allow");
    Ok((StatusCode::CREATED, Json(guard.thing_json(&created))))
}

async fn stream_datastreams(
    State(st): State<Shared>,
    Query(q): Query<StreamListQuery>,
) -> Json<Value> {
    let guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    let all = guard.datastreams(
        q.thing_id.as_deref(),
        q.observed_property.as_deref(),
        q.q.as_deref(),
    );
    let (datastreams, total) = page(all, q.limit, q.offset);
    Json(json!({ "datastreams": datastreams, "count": datastreams.len(), "total": total }))
}

async fn stream_datastream(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    guard.datastream_json(&id).map(Json).ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": "unknown_datastream",
                "message_zh": format!("Datastream {id} 未註冊"),
                "message_en": format!("datastream {id} is not registered"),
            })),
        )
    })
}

async fn stream_create_datastream(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(ds): Json<geostream::Datastream>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/stream/datastreams")?;
    let mut guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    let created = guard.add_datastream(ds).map_err(stream_error)?;
    st.audit
        .record(&identity, "POST", "/api/stream/datastreams", "allow");
    Ok((StatusCode::CREATED, Json(created)))
}

#[derive(Deserialize)]
struct StreamRangeQuery {
    from: Option<String>,
    to: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
    expected_interval_secs: Option<i64>,
}

type StreamRange = (Option<i64>, Option<i64>);

fn parse_range(q: &StreamRangeQuery) -> Result<StreamRange, (StatusCode, Json<Value>)> {
    let parse = |raw: &Option<String>, field: &str| {
        match raw {
        None => Ok(None),
        Some(v) => geostream::parse_time(v).map(Some).ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": "invalid_field",
                    "message_zh": format!("欄位 {field} 無效：須為 epoch 秒或 RFC 3339 時間"),
                    "message_en": format!("invalid field {field}: must be epoch seconds or RFC 3339 time"),
                })),
            )
        }),
    }
    };
    Ok((parse(&q.from, "from")?, parse(&q.to, "to")?))
}

async fn stream_observations(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<StreamRangeQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (from, to) = parse_range(&q)?;
    let guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    let all = guard.observations(&id, from, to).map_err(stream_error)?;
    let stats = guard.stats(&id, from, to).map_err(stream_error)?;
    let (points, total) = page(all, q.limit, q.offset);
    Ok(Json(json!({
        "datastream_id": id,
        "observations": points,
        "count": points.len(),
        "total": total,
        "status": stats.status,
        "note_en": "Gaps are not interpolated; null results are cannot_judge, never zero.",
        "note_zh": "缺口不內插；null 測值標示 cannot_judge，絕不當作零。"
    })))
}

async fn stream_add_observations(
    State(st): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let path = format!("/api/stream/datastreams/{id}/observations");
    let identity = authorize(&st, &headers, &path)?;
    let raw: Vec<Value> = if let Some(arr) = body.as_array() {
        arr.clone()
    } else if let Some(arr) = body.get("observations").and_then(Value::as_array) {
        arr.clone()
    } else {
        vec![body]
    };
    let mut inputs = Vec::with_capacity(raw.len());
    for item in raw {
        inputs.push(
            serde_json::from_value::<geostream::ObservationInput>(item).map_err(|e| {
                (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "error": "invalid_field",
                        "message_zh": format!("觀測格式無效：{e}"),
                        "message_en": format!("invalid observation: {e}"),
                    })),
                )
            })?,
        );
    }
    let mut guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    let (inserted, updated) = guard.add_observations(&id, inputs).map_err(stream_error)?;
    let stats = guard.stats(&id, None, None).map_err(stream_error)?;
    st.audit.record(&identity, "POST", &path, "allow");
    Ok(Json(json!({
        "datastream_id": id,
        "inserted": inserted,
        "updated": updated,
        "stats": stats,
    })))
}

async fn stream_stats(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<StreamRangeQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (from, to) = parse_range(&q)?;
    let guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    let stats = guard.stats(&id, from, to).map_err(stream_error)?;
    Ok(Json(json!({
        "stats": stats,
        "trend_rule_en": "trend compares last vs first valued point; stable within max(1e-9, 0.1% of |first|); fewer than 2 valued points is cannot_judge.",
        "trend_rule_zh": "趨勢比較最後與第一個有值觀測；變化在 max(1e-9, |first| 的 0.1%) 內為 stable；有值觀測少於 2 筆標示 cannot_judge。"
    })))
}

async fn stream_quality(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<StreamRangeQuery>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let (from, to) = parse_range(&q)?;
    let guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    let report = guard
        .quality_report(&id, from, to, q.expected_interval_secs)
        .map_err(stream_error)?;
    Ok(Json(report))
}

async fn stream_observations_csv(
    State(st): State<Shared>,
    Path(id): Path<String>,
    Query(q): Query<StreamRangeQuery>,
) -> Result<axum::response::Response, (StatusCode, Json<Value>)> {
    let (from, to) = parse_range(&q)?;
    let guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
    let csv = guard
        .observations_csv(&id, from, to)
        .map_err(stream_error)?;
    Ok((
        [
            (
                axum::http::header::CONTENT_TYPE,
                "text/csv; charset=utf-8".to_string(),
            ),
            (
                axum::http::header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{id}-observations.csv\""),
            ),
        ],
        csv,
    )
        .into_response())
}

#[derive(Deserialize)]
struct NormalizeRequest {
    source: String,
    payload: Value,
    /// When set, normalized observations are ingested into this
    /// existing datastream; otherwise this is a dry-run reshape.
    #[serde(default)]
    datastream_id: Option<String>,
}

async fn stream_normalize(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<NormalizeRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/stream/normalize")?;
    let normalized = geostream::normalize(&req.source, &req.payload).map_err(stream_error)?;
    let mut ingested = Value::Null;
    if let Some(ds_id) = &req.datastream_id {
        let mut guard = st.stream.lock().unwrap_or_else(|e| e.into_inner());
        let (inserted, updated) = guard
            .insert_observations(ds_id, normalized.observations.clone())
            .map_err(stream_error)?;
        ingested = json!({"datastream_id": ds_id, "inserted": inserted, "updated": updated});
    }
    st.audit
        .record(&identity, "POST", "/api/stream/normalize", "allow");
    Ok(Json(json!({
        "normalized": normalized,
        "dry_run": req.datastream_id.is_none(),
        "ingested": ingested,
    })))
}

// ---- GeoRisk Evidence API -------------------------------------------
// Standardized auditable analysis-result records. Reads public;
// create/validate/verify require x-api-key (503 cannot_judge when
// keys unconfigured). A record with evidentiary gaps is stored as
// cannot_judge, never presented as verified/safe; verification
// proves non-alteration + completeness only, not correctness.

fn evidence_error(e: georisk_evidence::EvidenceError) -> (StatusCode, Json<Value>) {
    let status = match e.code {
        "capacity_exceeded" | "record_too_large" => StatusCode::PAYLOAD_TOO_LARGE,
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

async fn evidence_info(State(st): State<Shared>) -> Json<Value> {
    let guard = st.evidence.lock().unwrap_or_else(|e| e.into_inner());
    Json(json!({
        "module": "georisk-evidence",
        "version": VERSION,
        "schema_version": georisk_evidence::SCHEMA_VERSION,
        "records": guard.len(),
        "cannot_judge_records": guard.cannot_judge_count(),
        "persistence": "in-memory (restart resets to the seeded demo record, status cannot_judge)",
        "auth": "POST /api/evidence/records|validate|verify require x-api-key; 503 cannot_judge when keys unconfigured; reads public",
        "format_en": "Each record binds input dataset ids/versions/integrity refs (SHA-256 / GeoTrust manifest hash), algorithm id+version, model id+version (or explicit not-applicable), parameters, execution timestamp (RFC 3339 with timezone; omitted = server receipt time labelled as such), output ref (+SHA-256), bilingual limitations, and uncertainty (level + bilingual description + optional quantitative value). evidence_id is the SHA-256 content hash over canonical sorted-key JSON; identical claims are idempotent.",
        "format_zh": "每筆紀錄綁定輸入資料集 id/版本/完整性參照（SHA-256／GeoTrust manifest 雜湊）、演算法 id+版本、模型 id+版本（或明示不適用）、參數、執行時間戳（含時區 RFC 3339；缺失以伺服器接收時間標示）、輸出參照（+SHA-256）、雙語限制與不確定性（等級+雙語說明+可選量化值）。evidence_id 為 canonical 排序鍵 JSON 的 SHA-256 內容雜湊；相同主張冪等。",
        "note_en": georisk_evidence::NOTE_EN,
        "note_zh": georisk_evidence::NOTE_ZH,
        "endpoints": ["/api/evidence/schema", "/api/evidence/records",
            "POST /api/evidence/records", "/api/evidence/records/{id}",
            "POST /api/evidence/validate", "POST /api/evidence/verify"]
    }))
}

async fn evidence_schema() -> Json<Value> {
    Json(georisk_evidence::schema_json())
}

#[derive(Deserialize)]
struct EvidenceListQuery {
    status: Option<String>,
    q: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
}

async fn evidence_records(
    State(st): State<Shared>,
    Query(q): Query<EvidenceListQuery>,
) -> Json<Value> {
    let guard = st.evidence.lock().unwrap_or_else(|e| e.into_inner());
    let items = guard.list(q.status.as_deref(), q.q.as_deref());
    let (items, total) = page(items, q.limit, q.offset);
    Json(json!({ "records": items, "count": items.len(), "total": total }))
}

async fn evidence_record(
    State(st): State<Shared>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let guard = st.evidence.lock().unwrap_or_else(|e| e.into_inner());
    match guard.get(&id) {
        Some(r) => Ok(Json(serde_json::to_value(r).unwrap_or(Value::Null))),
        None => Err((
            StatusCode::NOT_FOUND,
            Json(json!({"error": "evidence record not found", "id": id,
                "status": "cannot_judge"})),
        )),
    }
}

async fn evidence_create(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<georisk_evidence::EvidenceInput>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/evidence/records")?;
    let mut guard = st.evidence.lock().unwrap_or_else(|e| e.into_inner());
    let (record, created) = guard
        .insert(req, &identity, now_unix())
        .map_err(evidence_error)?;
    st.audit.record(
        &identity,
        "POST",
        "/api/evidence/records",
        if created { "allow" } else { "allow_duplicate" },
    );
    Ok((
        if created {
            StatusCode::CREATED
        } else {
            StatusCode::OK
        },
        Json(json!({
            "created": created,
            "record": serde_json::to_value(&record).unwrap_or(Value::Null),
        })),
    ))
}

/// Dry-run: build the record (hash + completeness) without storing.
async fn evidence_validate(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<georisk_evidence::EvidenceInput>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/evidence/validate")?;
    let previous_known = req
        .previous_evidence_id
        .as_deref()
        .map(|p| st.evidence.lock().map(|g| g.contains(p)).unwrap_or(false));
    let record = georisk_evidence::build_record(req, &identity, now_unix(), previous_known)
        .map_err(evidence_error)?;
    st.audit
        .record(&identity, "POST", "/api/evidence/validate", "allow");
    Ok(Json(json!({
        "valid": true,
        "stored": false,
        "record": serde_json::to_value(&record).unwrap_or(Value::Null),
    })))
}

/// Verify a submitted record's content hash + completeness.
async fn evidence_verify(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<georisk_evidence::EvidenceRecord>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/evidence/verify")?;
    let result = georisk_evidence::verify_record(&req);
    st.audit.record(
        &identity,
        "POST",
        "/api/evidence/verify",
        if result["hash_match"] == true {
            "allow"
        } else {
            "deny_integrity"
        },
    );
    Ok(Json(result))
}

// ---- GeoFederation API ----------------------------------------------
// Declared peers only; no live probe (SSRF avoidance), trust is
// cannot_judge / verified=false. Writes + snapshot export/import
// require x-api-key. Optional snapshot-file persistence via
// GEOSEcure_FEDERATION_SNAPSHOT (atomic tmp+rename write-through).
fn federation_error(e: geofederation::FederationError) -> (StatusCode, Json<Value>) {
    let status = match e.code {
        "unknown_peer" => StatusCode::NOT_FOUND,
        "duplicate_peer" => StatusCode::CONFLICT,
        _ => StatusCode::BAD_REQUEST,
    };
    (status, Json(e.to_json()))
}

fn persist_federation(st: &Shared) -> &'static str {
    let Some(path) = &st.federation_snapshot_path else {
        return "in_memory_only";
    };
    let epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let snap = match st.federation.lock() {
        Ok(g) => g.snapshot_json(epoch),
        Err(_) => return "cannot_judge",
    };
    let tmp = format!("{path}.tmp");
    let write = std::fs::write(&tmp, snap.to_string()).and_then(|()| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        std::fs::rename(&tmp, path)
    });
    if write.is_ok() {
        "snapshot_written"
    } else {
        "cannot_judge"
    }
}

async fn federation_info(State(st): State<Shared>) -> Json<Value> {
    let guard = st.federation.lock().unwrap_or_else(|e| e.into_inner());
    Json(json!({
        "peers": guard.list(),
        "peer_count": guard.len(),
        "capabilities_vocabulary": geofederation::CAPABILITIES,
        "snapshot_format": geofederation::SNAPSHOT_FORMAT,
        "trust_status": "cannot_judge",
        "verified": false,
        "conformance_claimed": false,
        "persistence": if st.federation_snapshot_path.is_some() { "snapshot_file" } else { "in_memory" },
        "note_en": geofederation::NOTE_EN,
        "note_zh": geofederation::NOTE_ZH,
    }))
}

async fn federation_register(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(peer): Json<geofederation::Peer>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/federation/peers")?;
    let created = {
        let mut guard = st.federation.lock().unwrap_or_else(|e| e.into_inner());
        guard.register(peer).map_err(federation_error)?
    };
    let persistence = persist_federation(&st);
    st.audit
        .record(&identity, "POST", "/api/federation/peers", "allow");
    Ok((
        StatusCode::CREATED,
        Json(json!({
            "peer": geofederation::peer_json(&created),
            "persistence_status": persistence,
        })),
    ))
}

async fn federation_remove(
    State(st): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/federation/peers")?;
    let removed = {
        let mut guard = st.federation.lock().unwrap_or_else(|e| e.into_inner());
        guard.remove(&id).map_err(federation_error)?
    };
    let persistence = persist_federation(&st);
    st.audit
        .record(&identity, "DELETE", "/api/federation/peers", "allow");
    Ok(Json(json!({
        "removed": geofederation::peer_json(&removed),
        "persistence_status": persistence,
    })))
}

async fn federation_snapshot(
    State(st): State<Shared>,
    headers: HeaderMap,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/federation/snapshot")?;
    let epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let snap = st
        .federation
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .snapshot_json(epoch);
    st.audit
        .record(&identity, "GET", "/api/federation/snapshot", "allow");
    Ok(Json(snap))
}

#[derive(Deserialize)]
struct FederationImport {
    snapshot: Value,
    #[serde(default)]
    replace: bool,
}

async fn federation_import(
    State(st): State<Shared>,
    headers: HeaderMap,
    Json(req): Json<FederationImport>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let identity = authorize(&st, &headers, "/api/federation/snapshot/import")?;
    let imported = {
        let mut guard = st.federation.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .import_snapshot(&req.snapshot, req.replace)
            .map_err(federation_error)?
    };
    let persistence = persist_federation(&st);
    st.audit.record(
        &identity,
        "POST",
        "/api/federation/snapshot/import",
        "allow",
    );
    Ok(Json(json!({
        "imported": imported,
        "replace": req.replace,
        "trust_status": "cannot_judge",
        "verified": false,
        "persistence_status": persistence,
    })))
}

/// Load the operator snapshot file at startup. Missing/invalid file
/// starts empty and logs cannot_judge — peers are never fabricated.
fn load_federation_snapshot() -> geofederation::FederationRegistry {
    let mut registry = geofederation::FederationRegistry::new();
    let Ok(path) = std::env::var("GEOSEcure_FEDERATION_SNAPSHOT") else {
        return registry;
    };
    let path = path.trim();
    if path.is_empty() {
        return registry;
    }
    match std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|raw| serde_json::from_str::<Value>(&raw).map_err(|e| e.to_string()))
        .and_then(|snap| {
            registry
                .import_snapshot(&snap, true)
                .map_err(|e| e.code.to_string())
        }) {
        Ok(n) => eprintln!("federation snapshot loaded: {n} declared peers (trust cannot_judge)"),
        Err(e) => eprintln!("federation snapshot cannot_judge ({e}); starting with empty registry"),
    }
    registry
}

fn router(state: Shared) -> Router {
    let mw_state = state.clone();
    Router::new()
        .route("/", get(index))
        .route("/healthz", get(healthz))
        .route("/api/health", get(healthz))
        .route("/api/ai/status", get(ai_status_h))
        .route("/api/ai/start", post(ai_start_h))
        .route("/api/ai/stop", post(ai_stop_h))
        .route("/api/ai/task", post(ai_task_h))
        .route("/api/edge/decide", post(edge_ai::api))
        .route("/api/edge/anomaly", post(edge_ai::anomaly_api))
        .route("/api/edge/integrity/verify", post(edge_ai::integrity_api))
        .route("/api/edge/vision", get(vision::info_api))
        .route("/api/edge/vision/frigate-event", post(vision::frigate_event_api))
        .route("/api/edge/vision/models", get(vision::models_api))
        .route("/api/edge/vision/sources", get(vision::sources_api))
        .route("/api/edge/vision/detect", post(vision::detect_api))
        .route("/api/info", get(api_info))
        .route("/ogc", get(ogc_landing))
        .route("/ogc/conformance", get(ogc_conformance))
        .route("/ogc/conformance/checklist", get(ogc_conformance_checklist))
        .route("/ogc/api", get(ogc_api))
        .route("/ogc/collections", get(ogc_collections))
        .route("/ogc/collections/{id}/items", get(ogc_items))
        .route("/ogc/records", get(ogc_records_collections))
        .route("/ogc/records/collections", get(ogc_records_collections))
        .route("/ogc/records/collections/{id}", get(ogc_records_collection))
        .route(
            "/ogc/records/collections/{id}/items",
            get(ogc_records_items),
        )
        .route(
            "/ogc/records/collections/{id}/items/{record_id}",
            get(ogc_records_item),
        )
        .route("/ogc/processes", get(ogc_processes))
        .route("/ogc/processes/{id}", get(ogc_process_describe))
        .route("/ogc/processes/{id}/execution", post(ogc_process_execute))
        .route("/ogc/tileMatrixSets", get(ogc_tile_matrix_sets))
        .route("/ogc/tileMatrixSets/{id}", get(ogc_tile_matrix_set))
        .route("/ogc/collections/{id}/tiles", get(ogc_collection_tiles))
        .route(
            "/ogc/collections/{id}/tiles/{tms}/{level}/{row}/{col}",
            get(ogc_collection_tile),
        )
        .route("/stac", get(stac_catalog_h))
        .route("/stac/collections", get(stac_collections_h))
        .route("/stac/collections/{id}", get(stac_collection_h))
        .route("/stac/collections/{id}/items", get(stac_items_h))
        .route("/stac/search", get(stac_search_h))
        .route("/tilejson/{id}", get(tilejson_h))
        .route("/tiles/{id}/{z}/{x}/{y}", get(tile_mvt_h))
        .route("/ogc/collections/{id}/items.parquet", get(geoparquet_h))
        .route("/3dtiles/{id}/tileset.json", get(tileset_h))
        .route("/3dtiles/{id}/points.glb", get(glb_h))
        .route("/pmtiles/{id}", get(pmtiles_h))
        .route("/api/pmtiles", get(pmtiles_info_h))
        .route("/ogc/systems", get(ogc_systems))
        .route("/ogc/systems/{id}", get(ogc_system))
        .route("/ogc/systems/{id}/datastreams", get(ogc_system_datastreams))
        .route(
            "/ogc/systems/{id}/datastreams/{datastream_id}/observations",
            get(ogc_datastream_observations),
        )
        .route("/ogc/edr", get(ogc_edr_landing))
        .route("/ogc/edr/collections", get(ogc_edr_collections))
        .route("/ogc/edr/collections/{id}", get(ogc_edr_collection))
        .route("/ogc/edr/collections/{id}/position", get(ogc_edr_position))
        .route("/ogc/edr/collections/{id}/area", get(ogc_edr_area))
        .route("/ogc/edr/collections/{id}/radius", get(ogc_edr_radius))
        .route("/ogc/edr/collections/{id}/cube", get(ogc_edr_cube))
        .route(
            "/ogc/edr/collections/{id}/trajectory",
            get(ogc_edr_trajectory),
        )
        .route("/api/edr", get(edr_info))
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
        .route("/api/stream", get(stream_info))
        .route(
            "/api/stream/things",
            get(stream_things).post(stream_create_thing),
        )
        .route("/api/stream/things/{id}", get(stream_thing))
        .route(
            "/api/stream/datastreams",
            get(stream_datastreams).post(stream_create_datastream),
        )
        .route("/api/stream/datastreams/{id}", get(stream_datastream))
        .route(
            "/api/stream/datastreams/{id}/observations",
            get(stream_observations).post(stream_add_observations),
        )
        .route("/api/stream/datastreams/{id}/stats", get(stream_stats))
        .route(
            "/api/stream/datastreams/{id}/observations.csv",
            get(stream_observations_csv),
        )
        .route("/api/stream/datastreams/{id}/quality", get(stream_quality))
        .route("/api/stream/normalize", post(stream_normalize))
        .route("/api/evidence", get(evidence_info))
        .route("/api/evidence/schema", get(evidence_schema))
        .route(
            "/api/evidence/records",
            get(evidence_records).post(evidence_create),
        )
        .route("/api/evidence/records/{id}", get(evidence_record))
        .route("/api/evidence/validate", post(evidence_validate))
        .route("/api/evidence/verify", post(evidence_verify))
        .route("/api/federation", get(federation_info))
        .route("/api/federation/peers", post(federation_register))
        .route("/api/federation/peers/{id}", delete(federation_remove))
        .route("/api/federation/snapshot", get(federation_snapshot))
        .route("/api/federation/snapshot/import", post(federation_import))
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
    telemetry::init(SERVICE);
    let state: Shared = Arc::new(AppState {
        started: Instant::now(),
        activity: Mutex::new(Instant::now()),
        keys: ApiKeys::from_env_value(&std::env::var("GEOSEcure_API_KEYS").unwrap_or_default()),
        limiter: RateLimiter::default(),
        audit: AuditLog::new(DEFAULT_AUDIT_CAPACITY),
        collections: demo_collections(),
        catalog: Mutex::new(geocatalog::demo_catalog()),
        process_history: Mutex::new(geoprocess::ProcessHistory::default()),
        stream: Mutex::new(geostream::demo_store()),
        evidence: Mutex::new(georisk_evidence::demo_store()),
        federation: Mutex::new(load_federation_snapshot()),
        federation_snapshot_path: std::env::var("GEOSEcure_FEDERATION_SNAPSHOT")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()),
        ai_enabled: AtomicBool::new(
            std::env::var("AI_ENABLED").map(|v| v.trim() != "0").unwrap_or(true),
        ),
    });
    vision::spawn_mqtt_bridge();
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
            stream: Mutex::new(geostream::demo_store()),
            evidence: Mutex::new(georisk_evidence::demo_store()),
            federation: Mutex::new(geofederation::FederationRegistry::new()),
            federation_snapshot_path: None,
            ai_enabled: AtomicBool::new(true),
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

    #[tokio::test]
    async fn ogc_expansion_records_processes_tiles_systems_edr() {
        let st = state_with_keys("alice:s3cret");
        // Records: GeoCatalog demo dataset searchable, single record.
        let Json(v) = ogc_records_items(
            State(st.clone()),
            Path("geocatalog-datasets".into()),
            Query(RecordsQuery {
                q: Some("demo".into()),
                source: None,
                bbox: None,
                limit: None,
                offset: None,
                record_type: None,
            }),
        )
        .await
        .unwrap();
        assert_eq!(v["type"], "FeatureCollection");
        assert_eq!(v["numberMatched"], 1);
        assert_eq!(v["features"][0]["properties"]["type"], "dataset");
        assert_eq!(v["certification"], "not_certified");
        let Json(rec) = ogc_records_item(
            State(st.clone()),
            Path(("geocatalog-datasets".into(), "demo-stations".into())),
        )
        .await
        .unwrap();
        assert_eq!(rec["geometry"]["type"], "Polygon");
        assert!(ogc_records_item(
            State(st.clone()),
            Path(("geocatalog-datasets".into(), "nope".into())),
        )
        .await
        .is_err());
        // Processes: list/describe + sync execution auth gates.
        let Json(list) = ogc_processes().await;
        assert_eq!(list["processes"].as_array().unwrap().len(), 4);
        let body = || {
            json!({"inputs": {"crs": "CRS84", "point": [121.5, 25.0],
                "polygon": {"exterior": [[121.0,24.0],[122.0,24.0],[122.0,26.0],[121.0,26.0]], "holes": []}}})
        };
        // Unconfigured keys: 503 cannot_judge, never silently allowed.
        let err = ogc_process_execute(
            State(state_with_keys("")),
            HeaderMap::new(),
            Path("point-in-polygon".into()),
            Json(body()),
        )
        .await
        .unwrap_err();
        assert_eq!(err.0, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(err.1 .0["status"], "cannot_judge");
        // Wrong key: 401. Correct key: successful sync execution.
        let mut bad = HeaderMap::new();
        bad.insert("x-api-key", "wrong".parse().unwrap());
        let err = ogc_process_execute(
            State(st.clone()),
            bad,
            Path("point-in-polygon".into()),
            Json(body()),
        )
        .await
        .unwrap_err();
        assert_eq!(err.0, StatusCode::UNAUTHORIZED);
        let mut h = HeaderMap::new();
        h.insert("x-api-key", "s3cret".parse().unwrap());
        let Json(v) = ogc_process_execute(
            State(st.clone()),
            h.clone(),
            Path("buffer".into()),
            Json(json!({"inputs": {"crs": "CRS84", "point": [121.5, 25.0], "distance_m": 1000}})),
        )
        .await
        .unwrap();
        assert_eq!(v["status"], "successful");
        assert!(v["outputs"]["result"]["process_record"]["record_id"].is_string());
        assert!(
            ogc_process_execute(State(st.clone()), h, Path("nope".into()), Json(body()),)
                .await
                .is_err()
        );
        // Tiles: Taipei tile at z10 contains demo-taipei only.
        let (level, row, col) = (10u32, 369u64, 1715u64);
        let bbox = ogc_expansion::tile_bbox(level, row, col).unwrap();
        assert!(bbox[0] <= 121.5654 && 121.5654 <= bbox[2]);
        let Json(tile) = ogc_collection_tile(
            State(st.clone()),
            Path((
                "demo-stations".into(),
                "WorldCRS84Quad".into(),
                level,
                row,
                col,
            )),
        )
        .await
        .unwrap();
        assert_eq!(tile["type"], "FeatureCollection");
        assert!(tile["features"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["id"] == "demo-taipei"));
        assert!(ogc_collection_tile(
            State(st.clone()),
            Path(("demo-stations".into(), "WorldCRS84Quad".into(), 2, 99, 0)),
        )
        .await
        .is_err());
        // Connected Systems demo + honest empty observations.
        let Json(systems) = ogc_systems().await;
        assert_eq!(systems["numberMatched"], 4);
        assert_eq!(systems["demo"], true);
        let Json(obs) = ogc_datastream_observations(Path((
            "demo-taipei".into(),
            "demo-taipei-demo-observation".into(),
        )))
        .await
        .unwrap();
        assert_eq!(obs["numberMatched"], 0);
        assert_eq!(obs["status"], "cannot_judge");
        // EDR position nearest + area filter + bad coords.
        let Json(pos) = ogc_edr_position(
            State(st.clone()),
            Path("demo-stations".into()),
            Query(EdrQuery {
                coords: Some("POINT(121.56 25.03)".into()),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        assert_eq!(pos["query"]["nearest_demo_station"], "demo-taipei");
        assert_eq!(pos["status"], "cannot_judge");
        assert_eq!(pos["conformance_claimed"], false);
        let Json(area) = ogc_edr_area(
            State(st.clone()),
            Path("demo-stations".into()),
            Query(EdrQuery {
                coords: Some("POLYGON((121 24.5,122 24.5,122 25.5,121 25.5,121 24.5))".into()),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        assert_eq!(area["numberMatched"], 2);
        assert!(ogc_edr_position(
            State(st),
            Path("demo-stations".into()),
            Query(EdrQuery {
                coords: Some("POINT(x y)".into()),
                ..Default::default()
            }),
        )
        .await
        .is_err());
        // Conformance: expansion never claimed.
        let Json(conf) = ogc_conformance().await;
        assert_eq!(conf["certification"], "not_certified");
        assert!(conf["implemented_incremental"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["conformance_claimed"] == false));
    }

    #[tokio::test]
    async fn geoedr_five_queries_over_geostream_and_demo() {
        let st = state_with_keys("alice:s3cret");
        // Seed one real-shaped station + series directly in GeoStream
        // (ingest path itself is covered by the GeoStream test).
        {
            let mut guard = st.stream.lock().unwrap();
            guard
                .add_thing(geostream::Thing {
                    id: "mit-taipei".into(),
                    name_zh: "MIT 台北站".into(),
                    name_en: "MIT Taipei station".into(),
                    description_zh: None,
                    description_en: None,
                    location: Some(geostream::Location {
                        lon: 121.5654,
                        lat: 25.0330,
                    }),
                    properties: json!({}),
                    demo: false,
                })
                .unwrap();
            guard
                .add_datastream(geostream::Datastream {
                    id: "mit-taipei-aqi".into(),
                    thing_id: "mit-taipei".into(),
                    name_zh: "AQI".into(),
                    name_en: "AQI".into(),
                    observed_property: "aqi".into(),
                    observed_property_zh: None,
                    observed_property_en: None,
                    unit: "AQI".into(),
                    sensor_zh: None,
                    sensor_en: None,
                    source: Some("test-mit".into()),
                    demo: false,
                })
                .unwrap();
            guard
                .insert_observations(
                    "mit-taipei-aqi",
                    vec![
                        geostream::Observation::new(1000, Some(42.0), None),
                        geostream::Observation::new(2000, None, None),
                    ],
                )
                .unwrap();
        }
        let coll = "geostream-observations".to_string();
        let q = |coords: &str| EdrQuery {
            coords: Some(coords.into()),
            ..Default::default()
        };
        // position: nearest station with valued + null observations.
        let Json(v) = ogc_edr_position(
            State(st.clone()),
            Path(coll.clone()),
            Query(EdrQuery {
                parameter_name: Some("aqi".into()),
                ..q("POINT(121.56 25.03)")
            }),
        )
        .await
        .unwrap();
        assert_eq!(v["features"][0]["id"], "mit-taipei");
        assert_eq!(v["status"], "ok");
        assert_eq!(v["observation_count"], 2);
        assert_eq!(v["observations_with_value"], 1);
        assert_eq!(v["conformance_claimed"], false);
        assert_eq!(v["certification"], "not_certified");
        // area / cube / radius / trajectory all match the station.
        let Json(v) = ogc_edr_area(
            State(st.clone()),
            Path(coll.clone()),
            Query(q("POLYGON((121 24.5,122 24.5,122 25.5,121 25.5,121 24.5))")),
        )
        .await
        .unwrap();
        assert!(v["numberMatched"].as_u64().unwrap() >= 1);
        let Json(v) = ogc_edr_cube(
            State(st.clone()),
            Path(coll.clone()),
            Query(EdrQuery {
                bbox: Some("121,24.5,122,25.5".into()),
                ..Default::default()
            }),
        )
        .await
        .unwrap();
        assert!(v["numberMatched"].as_u64().unwrap() >= 1);
        let Json(v) = ogc_edr_radius(
            State(st.clone()),
            Path(coll.clone()),
            Query(EdrQuery {
                within: Some("10".into()),
                within_units: Some("km".into()),
                parameter_name: Some("aqi".into()),
                ..q("POINT(121.5654 25.033)")
            }),
        )
        .await
        .unwrap();
        assert_eq!(v["features"][0]["id"], "mit-taipei");
        let Json(v) = ogc_edr_trajectory(
            State(st.clone()),
            Path(coll.clone()),
            Query(EdrQuery {
                within: Some("5000".into()),
                ..q("LINESTRING(121.301 24.9936,121.5654 25.033)")
            }),
        )
        .await
        .unwrap();
        assert!(v["features"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["id"] == "mit-taipei"));
        // datetime instant on the null point: cannot_judge, not zero.
        let Json(v) = ogc_edr_position(
            State(st.clone()),
            Path(coll.clone()),
            Query(EdrQuery {
                datetime: Some("2000".into()),
                ..q("POINT(121.5654 25.033)")
            }),
        )
        .await
        .unwrap();
        assert_eq!(v["status"], "cannot_judge");
        // Errors: unknown collection 404, unknown parameter 400,
        // missing within 400, vertical cube 400.
        assert_eq!(
            ogc_edr_position(
                State(st.clone()),
                Path("nope".into()),
                Query(q("POINT(121.5 25)"))
            )
            .await
            .unwrap_err()
            .0,
            StatusCode::NOT_FOUND
        );
        let err = ogc_edr_position(
            State(st.clone()),
            Path(coll.clone()),
            Query(EdrQuery {
                parameter_name: Some("nope".into()),
                ..q("POINT(121.5 25)")
            }),
        )
        .await
        .unwrap_err();
        assert_eq!(err.0, StatusCode::BAD_REQUEST);
        assert_eq!(err.1 .0["status"], "cannot_judge");
        assert!(ogc_edr_radius(
            State(st.clone()),
            Path(coll.clone()),
            Query(q("POINT(121.5 25)"))
        )
        .await
        .is_err());
        assert!(ogc_edr_cube(
            State(st.clone()),
            Path(coll.clone()),
            Query(EdrQuery {
                bbox: Some("121,24,0,122,26,100".into()),
                ..Default::default()
            }),
        )
        .await
        .is_err());
        // Collections + info list both collections, never certified.
        let Json(cols) = ogc_edr_collections(State(st.clone())).await;
        assert_eq!(cols["collections"].as_array().unwrap().len(), 2);
        let Json(info) = edr_info(State(st)).await;
        assert_eq!(info["module"], "geoedr");
        assert_eq!(info["conformance_claimed"], false);
    }

    #[tokio::test]
    async fn geostream_read_write_normalize_flow() {
        // Public reads: demo seed is honest empty cannot_judge.
        let st = state_with_keys("");
        let Json(info) = stream_info(State(st.clone())).await;
        assert_eq!(info["things"], 3);
        assert_eq!(info["datastreams"], 3);
        assert_eq!(info["observations"], 0);
        assert_eq!(info["certification"], "not_certified");
        let Json(obs) = stream_observations(
            State(st.clone()),
            Path("demo-rainfall".into()),
            Query(StreamRangeQuery {
                from: None,
                to: None,
                limit: None,
                offset: None,
                expected_interval_secs: None,
            }),
        )
        .await
        .unwrap();
        assert_eq!(obs["total"], 0);
        assert_eq!(obs["status"], "cannot_judge");
        // Write without configured keys: 503 cannot_judge.
        let err = stream_add_observations(
            State(st),
            HeaderMap::new(),
            Path("demo-rainfall".into()),
            Json(json!({"observations": [{"epoch": 1700000000, "result": 1.0}]})),
        )
        .await
        .unwrap_err();
        assert_eq!(err.0, StatusCode::SERVICE_UNAVAILABLE);

        // With a key: register, ingest, stats, normalize dry-run.
        let st = state_with_keys("alice:testonly");
        let mut h = HeaderMap::new();
        h.insert("x-api-key", "testonly".parse().unwrap());
        let (status, Json(created)) = stream_create_thing(
            State(st.clone()),
            h.clone(),
            Json(geostream::Thing {
                id: "gauge-1".into(),
                name_zh: "測試站".into(),
                name_en: "Test gauge".into(),
                description_zh: None,
                description_en: None,
                location: None,
                properties: json!({}),
                demo: false,
            }),
        )
        .await
        .unwrap();
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(created["location_status"], "cannot_judge");
        let (_, Json(ds)) = stream_create_datastream(
            State(st.clone()),
            h.clone(),
            Json(geostream::Datastream {
                id: "gauge-1-rain".into(),
                thing_id: "gauge-1".into(),
                name_zh: "測試降雨".into(),
                name_en: "Test rainfall".into(),
                observed_property: "rainfall".into(),
                observed_property_zh: None,
                observed_property_en: None,
                unit: "mm".into(),
                sensor_zh: None,
                sensor_en: None,
                source: None,
                demo: false,
            }),
        )
        .await
        .unwrap();
        assert_eq!(ds["status"], "cannot_judge");
        let Json(added) = stream_add_observations(
            State(st.clone()),
            h.clone(),
            Path("gauge-1-rain".into()),
            Json(json!({"observations": [
                {"phenomenon_time": "2026-12-27T20:00:00+08:00", "result": 2.0},
                {"phenomenon_time": "2026-12-27T21:00:00+08:00", "result": null},
                {"phenomenon_time": "2026-12-27T22:00:00+08:00", "result": 5.0}
            ]})),
        )
        .await
        .unwrap();
        assert_eq!(added["inserted"], 3);
        assert_eq!(added["stats"]["with_value"], 2);
        assert_eq!(added["stats"]["trend"], "up");
        let Json(norm) = stream_normalize(
            State(st.clone()),
            h,
            Json(NormalizeRequest {
                source: "taiwan-air-quality".into(),
                payload: json!({"series": "national_avg_aqi", "unit": "AQI",
                                "status": "cannot_judge", "points": []}),
                datastream_id: None,
            }),
        )
        .await
        .unwrap();
        assert_eq!(norm["dry_run"], true);
        assert_eq!(norm["normalized"]["status"], "cannot_judge");
        // Unknown datastream: 404.
        let err = stream_stats(
            State(st),
            Path("nope".into()),
            Query(StreamRangeQuery {
                from: None,
                to: None,
                limit: None,
                offset: None,
                expected_interval_secs: None,
            }),
        )
        .await
        .unwrap_err();
        assert_eq!(err.0, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn evidence_create_validate_verify_flow() {
        let claim = || -> georisk_evidence::EvidenceInput {
            serde_json::from_value(json!({
                "title_zh": "測試分析", "title_en": "Test analysis",
                "input_datasets": [{"dataset_id": "ds-1", "version": "v1",
                    "integrity_ref": {"kind": "sha256",
                        "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}}],
                "algorithm": {"id": "algo", "version": "1.0"},
                "model_not_applicable": true,
                "parameters": {"threshold": 10},
                "executed_at": "2026-12-27T10:00:00+08:00",
                "output_ref": {"id": "out-1",
                    "sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},
                "limitations": [{"zh": "僅供參考。", "en": "Reference only."}],
                "uncertainty": {"level": "low",
                    "description_zh": "誤差小。", "description_en": "Small error."}
            }))
            .unwrap()
        };
        // Unconfigured keys: 503 cannot_judge, never silently allowed.
        let err = evidence_create(State(state_with_keys("")), HeaderMap::new(), Json(claim()))
            .await
            .unwrap_err();
        assert_eq!(err.0, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(err.1 .0["status"], "cannot_judge");
        // Wrong key: 401.
        let st = state_with_keys("alice:s3cret");
        let mut bad = HeaderMap::new();
        bad.insert("x-api-key", "wrong".parse().unwrap());
        let err = evidence_create(State(st.clone()), bad, Json(claim()))
            .await
            .unwrap_err();
        assert_eq!(err.0, StatusCode::UNAUTHORIZED);
        // Demo seed is listed publicly and labelled cannot_judge.
        let Json(v) = evidence_records(
            State(st.clone()),
            Query(EvidenceListQuery {
                status: Some("cannot_judge".into()),
                q: None,
                limit: None,
                offset: None,
            }),
        )
        .await;
        assert_eq!(v["total"], 1);
        assert_eq!(v["records"][0]["demo"], true);
        // Validate is a dry run; create stores; re-create is idempotent.
        let mut h = HeaderMap::new();
        h.insert("x-api-key", "s3cret".parse().unwrap());
        let Json(v) = evidence_validate(State(st.clone()), h.clone(), Json(claim()))
            .await
            .unwrap();
        assert_eq!(v["stored"], false);
        assert_eq!(v["record"]["status"], "recorded");
        let (code, Json(v)) = evidence_create(State(st.clone()), h.clone(), Json(claim()))
            .await
            .unwrap();
        assert_eq!(code, StatusCode::CREATED);
        assert_eq!(v["created"], true);
        let id = v["record"]["evidence_id"].as_str().unwrap().to_string();
        let (code, Json(v)) = evidence_create(State(st.clone()), h.clone(), Json(claim()))
            .await
            .unwrap();
        assert_eq!(code, StatusCode::OK);
        assert_eq!(v["created"], false);
        // Public read by id; unknown id is 404 cannot_judge.
        let Json(v) = evidence_record(State(st.clone()), Path(id.clone()))
            .await
            .unwrap();
        assert_eq!(v["evidence_id"], id);
        let err = evidence_record(State(st.clone()), Path("nope".into()))
            .await
            .unwrap_err();
        assert_eq!(err.0, StatusCode::NOT_FOUND);
        // Verify: intact record verifies; tampered copy mismatches.
        let record: georisk_evidence::EvidenceRecord = serde_json::from_value(v.clone()).unwrap();
        let Json(v) = evidence_verify(State(st.clone()), h.clone(), Json(record.clone()))
            .await
            .unwrap();
        assert_eq!(v["status"], "verified_complete");
        let mut tampered = record;
        tampered.title_en = "Edited".into();
        let Json(v) = evidence_verify(State(st), h, Json(tampered)).await.unwrap();
        assert_eq!(v["status"], "mismatch");
        assert_eq!(v["hash_match"], false);
    }

    #[test]
    fn router_builds() {
        let _ = router(state_with_keys(""));
    }

    #[tokio::test]
    async fn federation_declared_only_and_auth_gated() {
        let peer = geofederation::Peer {
            id: "water-hub".into(),
            name_zh: "水資源中心".into(),
            name_en: "Water Hub".into(),
            base_url: "http://127.0.0.1:8936".into(),
            capabilities: vec!["ogc-features".into()],
        };
        let err = federation_register(
            State(state_with_keys("")),
            HeaderMap::new(),
            Json(peer.clone()),
        )
        .await
        .unwrap_err();
        assert_eq!(err.0, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(err.1 .0["status"], "cannot_judge");
        let st = state_with_keys("alice:s3cret,alice~prev:old@9999999999");
        let mut h = HeaderMap::new();
        h.insert("x-api-key", "s3cret".parse().unwrap());
        let (code, Json(v)) = federation_register(State(st.clone()), h.clone(), Json(peer))
            .await
            .unwrap();
        assert_eq!(code, StatusCode::CREATED);
        assert_eq!(v["peer"]["trust_status"], "cannot_judge");
        assert_eq!(v["peer"]["verified"], false);
        assert_eq!(v["persistence_status"], "in_memory_only");
        let Json(snap) = federation_snapshot(State(st.clone()), h.clone())
            .await
            .unwrap();
        let st2 = state_with_keys("alice:s3cret");
        let Json(imp) = federation_import(
            State(st2.clone()),
            h.clone(),
            Json(FederationImport {
                snapshot: snap,
                replace: false,
            }),
        )
        .await
        .unwrap();
        assert_eq!(imp["imported"], 1);
        let Json(info) = federation_info(State(st2)).await;
        assert_eq!(info["peer_count"], 1);
        assert_eq!(info["trust_status"], "cannot_judge");
        let Json(audit) = gateway_audit(State(st), h).await.unwrap();
        assert_eq!(audit["chain_verified"], true);
        assert!(!audit.to_string().contains("s3cret"));
        let Json(check) = ogc_conformance_checklist().await;
        assert_eq!(check["conformance_claimed"], false);
    }
}
