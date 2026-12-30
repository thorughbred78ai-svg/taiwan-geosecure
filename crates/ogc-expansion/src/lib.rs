//! OGC API expansion foundation types (v0.5.0, incremental).
//! OGC API 擴充基礎型別：Common / Records / Processes / Tiles /
//! Connected Systems / EDR。Creator: HHHuang. License: MIT.
//!
//! Honesty rule: this crate implements foundation endpoints and
//! self-tests them, but NO official OGC conformance test suite has
//! been run, so no conformance is claimed for the expansion
//! standards. `conformsTo` lists only the previously implemented
//! OGC API Features classes; the expansion standards appear under
//! `implemented_incremental` with `conformance_claimed: false`.
//! Demo systems/datastreams/EDR stations are sample data, labelled
//! demo, never presented as live agency data. Unknown positions
//! stay `geometry: null` / `cannot_judge`, never fabricated.

use serde_json::{json, Value};

/// Standards implemented incrementally in v0.5.0 and covered by
/// local self-tests only (not official OGC certification).
pub const INCREMENTAL_STANDARDS: &[(&str, &str)] = &[
    ("OGC API - Common", "/ogc, /ogc/conformance, /ogc/api"),
    ("OGC API - Records", "/ogc/records/collections/{id}/items"),
    ("OGC API - Processes", "/ogc/processes"),
    ("OGC API - Tiles", "/ogc/tileMatrixSets"),
    ("OGC API - Connected Systems", "/ogc/systems"),
    (
        "OGC API - Environmental Data Retrieval (EDR)",
        "/ogc/edr/collections",
    ),
];

pub const NOT_CERTIFIED_NOTE_EN: &str = "Incremental foundation implementation, self-tested locally only; not certified and no official OGC conformance test suite has been run. conformsTo lists only the OGC API Features classes implemented since v0.1.0; expansion standards are listed under implemented_incremental with conformance_claimed=false.";
pub const NOT_CERTIFIED_NOTE_ZH: &str = "增量基礎實作，僅經本機自測；未通過官方 OGC 符合性測試套件，不宣稱認證。conformsTo 僅列 v0.1.0 起已實作的 OGC API Features 類別；擴充標準列於 implemented_incremental 且 conformance_claimed=false。";

/// Common landing page (links to every implemented resource).
pub fn landing_json() -> Value {
    json!({
        "title": "Taiwan GeoSecure OGC API",
        "description": "OGC API Features plus incremental Common/Records/Processes/Tiles/Connected Systems/EDR foundation endpoints (self-tested, not certified) / OGC API Features 與增量 Common/Records/Processes/Tiles/Connected Systems/EDR 基礎端點（本機自測，未認證）",
        "links": [
            {"href": "/ogc", "rel": "self", "type": "application/json", "title": "Landing page"},
            {"href": "/ogc/conformance", "rel": "conformance", "type": "application/json", "title": "Conformance (incremental, not certified)"},
            {"href": "/ogc/api", "rel": "service-desc", "type": "application/vnd.oai.openapi+json;version=3.0", "title": "OpenAPI description"},
            {"href": "/ogc/collections", "rel": "data", "type": "application/json", "title": "Feature collections"},
            {"href": "/ogc/records/collections", "rel": "data", "type": "application/json", "title": "Records collections (GeoCatalog datasets)"},
            {"href": "/ogc/processes", "rel": "data", "type": "application/json", "title": "Processes (GeoProcess, sync execution)"},
            {"href": "/ogc/tileMatrixSets", "rel": "data", "type": "application/json", "title": "Tile matrix sets"},
            {"href": "/ogc/systems", "rel": "data", "type": "application/geo+json", "title": "Connected Systems (demo systems)"},
            {"href": "/ogc/edr/collections", "rel": "data", "type": "application/json", "title": "EDR collections (GeoEDR position/area/radius/cube/trajectory, not certified)"}
        ],
        "certification": "not_certified",
        "conformance_claimed": false,
        "note_en": NOT_CERTIFIED_NOTE_EN,
        "note_zh": NOT_CERTIFIED_NOTE_ZH
    })
}

/// Conformance document. `features_conformance` is the existing
/// OGC API Features list from the ogc-features crate; expansion
/// standards are explicitly NOT claimed.
pub fn conformance_json(features_conformance: &[&str]) -> Value {
    json!({
        "conformsTo": features_conformance,
        "implemented_incremental": INCREMENTAL_STANDARDS.iter().map(|(name, path)| json!({
            "standard": name,
            "endpoints": path,
            "self_tested": true,
            "conformance_claimed": false,
            "certification": "not_certified"
        })).collect::<Vec<_>>(),
        "certification": "not_certified",
        "conformance_claimed": false,
        "checklist": "/ogc/conformance/checklist",
        "note_en": NOT_CERTIFIED_NOTE_EN,
        "note_zh": NOT_CERTIFIED_NOTE_ZH
    })
}

/// Per-standard conformance checklist (self-assessment only).
/// 每標準符合性清單（僅自我評估）。
///
/// Status vocabulary: `implemented_self_tested` (endpoint exists and
/// local tests cover it), `partial`, `missing`, and
/// `not_run_official` for the official OGC test suite. Nothing here
/// upgrades any claim: `conformance_claimed` stays false for every
/// expansion standard until official tests pass. Features classes in
/// `conformsTo` are the pre-existing v0.1.0 claim, also not
/// re-certified by this checklist.
pub fn conformance_checklist_json() -> Value {
    let item = |req: &str, status: &str, note_en: &str, note_zh: &str| {
        json!({
            "requirement": req, "status": status,
            "note_en": note_en, "note_zh": note_zh,
        })
    };
    let std_json = |name: &str, items: Vec<Value>| {
        json!({
            "standard": name,
            "conformance_claimed": false,
            "certification": "not_certified",
            "official_test_suite": "not_run_official",
            "items": items,
        })
    };
    json!({
        "checklist_version": "geosecure-ogc-checklist/1.0",
        "certification": "not_certified",
        "conformance_claimed": false,
        "note_en": "Self-assessment against implemented endpoints only; the official OGC conformance test suites have not been run, so no expansion standard is claimed conformant. Gaps are listed as partial/missing, never hidden.",
        "note_zh": "僅依已實作端點自我評估；未執行官方 OGC 符合性測試套件，擴充標準皆不宣稱符合。缺口以 partial/missing 明列，不隱藏。",
        "standards": [
            std_json("OGC API - Common", vec![
                item("landing page with links", "implemented_self_tested", "GET /ogc", "GET /ogc"),
                item("conformance document", "implemented_self_tested", "GET /ogc/conformance; expansion standards not claimed", "GET /ogc/conformance；擴充標準不宣稱"),
                item("OpenAPI service description", "partial", "GET /ogc/api summary paths only; docs/API.md is normative here", "GET /ogc/api 僅摘要路徑；以 docs/API.md 為準"),
                item("HTML representation / content negotiation (f=html)", "missing", "JSON/GeoJSON only", "僅 JSON/GeoJSON"),
                item("exceptions in RFC 7807 problem+json", "missing", "project JSON error shape", "專案自有 JSON 錯誤格式"),
            ]),
            std_json("OGC API - Features", vec![
                item("collections + items, bbox, limit/offset pagination", "implemented_self_tested", "CRS84 demo collection; pre-existing v0.1.0 conformsTo claim, not re-certified here", "CRS84 示範 collection；既有 v0.1.0 conformsTo 宣稱，本清單未重新認證"),
                item("single feature by id", "missing", "items list only", "僅 items 清單"),
                item("datetime / CRS query parameters, CQL2 filter", "missing", "bbox + pagination only", "僅 bbox＋分頁"),
                item("HTML encoding", "missing", "GeoJSON only", "僅 GeoJSON"),
            ]),
            std_json("OGC API - Records", vec![
                item("records collections + items search (q/bbox/pagination)", "implemented_self_tested", "GeoCatalog datasets; unknown geometry null/cannot_judge", "GeoCatalog 資料集；未知幾何 null/cannot_judge"),
                item("queryables / sortby / filter (CQL2)", "missing", "q/source/type/bbox only", "僅 q/source/type/bbox"),
                item("record catalogue transactions (create/update/delete)", "missing", "read-only Records view; writes via GeoCatalog API", "Records 唯讀；寫入經 GeoCatalog API"),
            ]),
            std_json("OGC API - Processes", vec![
                item("process list/describe + synchronous execution", "implemented_self_tested", "4 GeoProcess operations; x-api-key required", "4 個 GeoProcess 運算；需 x-api-key"),
                item("asynchronous jobs (POST job, status, results, dismiss)", "missing", "sync-execute only", "僅同步執行"),
                item("callbacks / subscriber, job list pagination", "missing", "not implemented", "未實作"),
            ]),
            std_json("OGC API - Tiles", vec![
                item("tileMatrixSets + tileset metadata + tile retrieval", "partial", "WorldCRS84Quad only, GeoJSON vector tiles, point features only", "僅 WorldCRS84Quad、GeoJSON 向量圖磚、僅點圖徵"),
                item("MVT vector tiles (WebMercatorQuad XYZ, /tiles/{id}/{z}/{x}/{y}.mvt + TileJSON)", "partial", "MVT 2.1 self-tested incl. independent decoder; no clipping/simplification; raster tiles and other tile matrix sets not implemented", "MVT 2.1 自測含獨立解碼器驗證；未裁切/簡化；raster 圖磚與其他 tile matrix set 未實作"),
                item("STAC 1.0 / GeoParquet 1.1 / 3D Tiles 1.1 (geo-formats crate)", "partial", "STAC catalog/collections/items/search, GeoParquet WKB export, 3D Tiles tileset + GLB points; self-tested only, not certified, unknowns cannot_judge", "STAC 目錄/集合/項目/搜尋、GeoParquet WKB 匯出、3D Tiles tileset + GLB 點；僅自測未認證，未知 cannot_judge"),
                item("tile set style / vector tile style resources", "missing", "not implemented", "未實作"),
            ]),
            std_json("OGC API - Connected Systems", vec![
                item("systems / datastreams read resources", "partial", "demo systems only; GeoStream is the live integration layer, neither claims conformance", "僅示範 systems；GeoStream 為實際整合層，兩者皆不宣稱符合"),
                item("system/datastream/observation CRUD, control streams, MQTT", "missing", "read-only demo surface", "唯讀示範介面"),
                item("SensorThings API conformance", "missing", "vocabulary adopted only", "僅採用詞彙"),
            ]),
            std_json("OGC API - Environmental Data Retrieval (EDR)", vec![
                item("collections + position/area/radius/cube/trajectory", "implemented_self_tested", "GeoJSON only, CRS84 lon,lat only; empty/null cannot_judge", "僅 GeoJSON、CRS84 lon,lat；空/null 為 cannot_judge"),
                item("locations / instances / corridors query types", "missing", "not implemented", "未實作"),
                item("CoverageJSON / NetCDF encodings, vertical (z) dimension", "missing", "rejected explicitly; z is cannot_judge, never ignored", "明示拒絕；z 為 cannot_judge，絕不忽略"),
                item("custom CRS (crs parameter beyond CRS84)", "missing", "other crs rejected 400; axis order never guessed", "其他 crs 回 400；絕不臆測軸序"),
            ]),
        ]
    })
}

/// Minimal OpenAPI 3.0 description of the OGC surface (Common
/// service-desc). Paths are summaries; docs/API.md is normative
/// for this project.
pub fn openapi_json(version: &str) -> Value {
    let get = |summary: &str| json!({"get": {"summary": summary, "responses": {"200": {"description": "OK"}}}});
    json!({
        "openapi": "3.0.3",
        "info": {
            "title": "Taiwan GeoSecure OGC API (incremental, not certified)",
            "version": version,
            "description": NOT_CERTIFIED_NOTE_EN,
            "license": {"name": "MIT"}
        },
        "servers": [{"url": "http://127.0.0.1:8937"}],
        "paths": {
            "/ogc": get("Common landing page"),
            "/ogc/conformance": get("Conformance (incremental, not certified)"),
            "/ogc/conformance/checklist": get("Per-standard self-assessment checklist (not certified, official suite not run)"),
            "/ogc/api": get("This OpenAPI description"),
            "/ogc/collections": get("Feature collections"),
            "/ogc/collections/{id}/items": get("Feature items (bbox, limit, offset)"),
            "/ogc/records/collections": get("Records collections"),
            "/ogc/records/collections/{id}/items": get("Records search over GeoCatalog datasets (q, bbox, limit, offset)"),
            "/ogc/records/collections/{id}/items/{recordId}": get("Single record"),
            "/ogc/processes": get("Process list"),
            "/ogc/processes/{id}": get("Process description"),
            "/ogc/processes/{id}/execution": {"post": {"summary": "Synchronous execution (x-api-key required; 503 cannot_judge when keys unconfigured)", "responses": {"200": {"description": "Outputs"}, "401": {"description": "Invalid or missing x-api-key"}, "503": {"description": "cannot_judge: keys not configured"}}}},
            "/ogc/tileMatrixSets": get("Tile matrix sets"),
            "/ogc/tileMatrixSets/{id}": get("Tile matrix set definition"),
            "/ogc/collections/{id}/tiles": get("Collection tilesets metadata"),
            "/ogc/collections/{id}/tiles/{tileMatrixSetId}/{tileMatrix}/{tileRow}/{tileCol}": get("GeoJSON vector tile"),
            "/ogc/systems": get("Connected Systems demo systems"),
            "/ogc/systems/{id}": get("Demo system"),
            "/ogc/systems/{id}/datastreams": get("Demo datastreams (sample metadata, no live observations)"),
            "/ogc/edr/collections": get("EDR collections (demo-stations + geostream-observations; GeoEDR, not certified)"),
            "/ogc/edr/collections/{id}": get("EDR collection metadata (parameter_names, data_queries)"),
            "/ogc/edr/collections/{id}/position": get("EDR position query: coords=POINT(lon lat), parameter-name, datetime"),
            "/ogc/edr/collections/{id}/area": get("EDR area query: coords=POLYGON((lon lat,...)), parameter-name, datetime"),
            "/ogc/edr/collections/{id}/radius": get("EDR radius query: coords=POINT(lon lat), within, within-units=m|km"),
            "/ogc/edr/collections/{id}/cube": get("EDR cube query: bbox=minLon,minLat,maxLon,maxLat (vertical z = cannot_judge)"),
            "/ogc/edr/collections/{id}/trajectory": get("EDR trajectory query: coords=LINESTRING(lon lat,...), within corridor metres")
        }
    })
}

// ---- Records ---------------------------------------------------------

pub const RECORDS_COLLECTION_ID: &str = "geocatalog-datasets";

pub fn records_collection_json(record_count: usize) -> Value {
    json!({
        "id": RECORDS_COLLECTION_ID,
        "title": "GeoCatalog datasets as records / GeoCatalog 資料集 records",
        "title_en": "GeoCatalog datasets as records",
        "description": "Records view over the GeoCatalog dataset registry; unknown metadata stays cannot_judge. Incremental Records foundation, not certified.",
        "description_en": "Records view over the GeoCatalog dataset registry; unknown metadata stays cannot_judge. Incremental Records foundation, not certified.",
        "itemType": "record",
        "record_count": record_count,
        "crs": ["http://www.opengis.net/def/crs/OGC/1.3/CRS84"],
        "links": [
            {"href": format!("/ogc/records/collections/{RECORDS_COLLECTION_ID}"), "rel": "self", "type": "application/json"},
            {"href": format!("/ogc/records/collections/{RECORDS_COLLECTION_ID}/items"), "rel": "items", "type": "application/geo+json"}
        ]
    })
}

/// Convert one GeoCatalog dataset summary Value into a Records
/// GeoJSON Feature. Geometry is the registered bbox polygon, or
/// null when spatial metadata is unknown (never fabricated).
pub fn record_feature(dataset: &Value) -> Value {
    let bbox = dataset
        .get("spatial")
        .and_then(|s| s.get("bbox"))
        .and_then(|b| b.as_array())
        .filter(|b| b.len() == 4);
    let geometry = match bbox {
        Some(b) => {
            let (min_x, min_y, max_x, max_y) = (
                b[0].as_f64().unwrap_or(0.0),
                b[1].as_f64().unwrap_or(0.0),
                b[2].as_f64().unwrap_or(0.0),
                b[3].as_f64().unwrap_or(0.0),
            );
            json!({"type": "Polygon", "coordinates": [[
                [min_x, min_y], [max_x, min_y], [max_x, max_y],
                [min_x, max_y], [min_x, min_y]
            ]]})
        }
        None => Value::Null,
    };
    let id = dataset.get("id").cloned().unwrap_or(Value::Null);
    json!({
        "type": "Feature",
        "id": id,
        "geometry": geometry,
        "properties": {
            "type": "dataset",
            "title": dataset.get("title_en").cloned().unwrap_or(Value::Null),
            "title_zh": dataset.get("title_zh").cloned().unwrap_or(Value::Null),
            "title_en": dataset.get("title_en").cloned().unwrap_or(Value::Null),
            "description_zh": dataset.get("description_zh").cloned().unwrap_or(Value::Null),
            "description_en": dataset.get("description_en").cloned().unwrap_or(Value::Null),
            "keywords": dataset.get("keywords").cloned().unwrap_or(json!([])),
            "source_id": dataset.get("source_id").cloned().unwrap_or(Value::Null),
            "license": dataset.get("license").cloned().unwrap_or(Value::Null),
            "temporal": dataset.get("temporal").cloned().unwrap_or(Value::Null),
            "completeness": dataset.get("completeness").cloned().unwrap_or(Value::Null),
            "latest_version": dataset.get("latest_version").cloned().unwrap_or(Value::Null),
            "integrity_status": dataset.get("integrity_status").cloned().unwrap_or(json!("cannot_judge")),
            "demo": dataset.get("demo").cloned().unwrap_or(json!(false)),
            "spatial_status": if geometry.is_null() { "cannot_judge" } else { "known" }
        },
        "links": [
            {"href": format!("/ogc/records/collections/{RECORDS_COLLECTION_ID}/items/{}", id.as_str().unwrap_or("")), "rel": "self", "type": "application/geo+json"},
            {"href": format!("/api/catalog/datasets/{}", id.as_str().unwrap_or("")), "rel": "describedby", "type": "application/json"}
        ]
    })
}

// ---- Processes -------------------------------------------------------

/// (id, geoprocess operation, title_en, title_zh, description_en)
pub const PROCESSES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "point-in-polygon",
        "point_in_polygon",
        "Point in polygon",
        "點在多邊形內",
        "Classify a CRS84 point as inside/outside/boundary of a polygon (holes supported).",
    ),
    (
        "intersection",
        "intersection",
        "Polygon intersection",
        "多邊形交集",
        "Intersect a subject polygon with a convex hole-free clip polygon; otherwise cannot_judge.",
    ),
    (
        "buffer",
        "buffer",
        "Buffer",
        "緩衝區",
        "Buffer a point (segments) or convex hole-free polygon by distance_m.",
    ),
    (
        "spatial-filter",
        "spatial_filter",
        "Spatial filter",
        "空間篩選",
        "Filter named points by polygon, bbox, or center+radius_m.",
    ),
];

pub fn process_summary(id: &str) -> Option<Value> {
    PROCESSES
        .iter()
        .find(|p| p.0 == id)
        .map(|(pid, op, title_en, title_zh, desc)| {
            json!({
                "id": pid,
                "title": title_en,
                "title_zh": title_zh,
                "title_en": title_en,
                "description": desc,
                "version": "0.5.0",
                "jobControlOptions": ["sync-execute"],
                "outputTransmission": ["value"],
                "geoprocess_operation": op,
                "links": [
                    {"href": format!("/ogc/processes/{pid}"), "rel": "self", "type": "application/json"},
                    {"href": format!("/ogc/processes/{pid}/execution"), "rel": "execute", "type": "application/json"}
                ]
            })
        })
}

pub fn process_description(id: &str) -> Option<Value> {
    let mut v = process_summary(id)?;
    let inputs = match id {
        "point-in-polygon" => json!({
            "crs": {"title": "CRS (explicit, CRS84/EPSG:4326, input lon,lat)", "schema": {"type": "string"}},
            "point": {"title": "Point [lon, lat]", "schema": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}},
            "polygon": {"title": "Polygon {exterior, holes?}", "schema": {"type": "object"}}
        }),
        "intersection" => json!({
            "crs": {"title": "CRS (explicit)", "schema": {"type": "string"}},
            "subject": {"title": "Subject polygon", "schema": {"type": "object"}},
            "clip": {"title": "Convex hole-free clip polygon", "schema": {"type": "object"}}
        }),
        "buffer" => json!({
            "crs": {"title": "CRS (explicit)", "schema": {"type": "string"}},
            "point": {"title": "Point [lon, lat] (exactly one of point/polygon)", "schema": {"type": "array"}},
            "polygon": {"title": "Convex hole-free polygon", "schema": {"type": "object"}},
            "distance_m": {"title": "Buffer distance in metres", "schema": {"type": "number"}},
            "segments": {"title": "Point buffer segments (default 32)", "schema": {"type": "integer"}}
        }),
        _ => json!({
            "crs": {"title": "CRS (explicit)", "schema": {"type": "string"}},
            "points": {"title": "Named points [{id, coord}]", "schema": {"type": "array"}},
            "bbox": {"title": "Exactly one of polygon/bbox/center+radius_m", "schema": {"type": "array"}},
            "polygon": {"title": "Filter polygon", "schema": {"type": "object"}},
            "center": {"title": "Center [lon, lat]", "schema": {"type": "array"}},
            "radius_m": {"title": "Radius in metres", "schema": {"type": "number"}}
        }),
    };
    if let Some(obj) = v.as_object_mut() {
        obj.insert("inputs".into(), inputs);
        obj.insert(
            "outputs".into(),
            json!({"result": {"title": "GeoProcess result with reproducible process_record", "schema": {"type": "object"}}}),
        );
        obj.insert(
            "execution".into(),
            json!({
                "method": "POST",
                "href": format!("/ogc/processes/{id}/execution"),
                "body": {"inputs": "same fields as the matching POST /api/process/* endpoint"},
                "auth": "x-api-key required; 503 cannot_judge when keys unconfigured, 401 on bad key",
                "mode": "synchronous only (no async jobs in v0.5.0)"
            }),
        );
    }
    Some(v)
}

// ---- Tiles -----------------------------------------------------------

pub const TILE_MATRIX_SET_ID: &str = "WorldCRS84Quad";
pub const MAX_TILE_LEVEL: u32 = 18;

/// WorldCRS84Quad definition (OGC Two Dimensional Tile Matrix Set):
/// CRS84, top-left origin (-180, 90), 256px tiles, level z has
/// matrixWidth 2^(z+1), matrixHeight 2^z.
pub fn tile_matrix_set_json() -> Value {
    let matrices: Vec<Value> = (0..=MAX_TILE_LEVEL)
        .map(|z| {
            let width = 1u64 << (z + 1);
            let height = 1u64 << z;
            // cellSize in degrees: 360 / (matrixWidth * tileWidth).
            let cell = 360.0 / (width as f64 * 256.0);
            json!({
                "id": z.to_string(),
                "scaleDenominator": cell * 111_319.490_793_273_57 / 0.000_28,
                "cellSize": cell,
                "pointOfOrigin": [-180.0, 90.0],
                "tileWidth": 256,
                "tileHeight": 256,
                "matrixWidth": width,
                "matrixHeight": height
            })
        })
        .collect();
    json!({
        "id": TILE_MATRIX_SET_ID,
        "title": "World CRS84 Quad / 全球 CRS84 四叉樹",
        "crs": "http://www.opengis.net/def/crs/OGC/1.3/CRS84",
        "wellKnownScaleSet": "http://www.opengis.net/def/wkss/OGC/1.0/GoogleCRS84Quad",
        "tileMatrices": matrices,
        "links": [{"href": format!("/ogc/tileMatrixSets/{TILE_MATRIX_SET_ID}"), "rel": "self", "type": "application/json"}]
    })
}

/// Tile bbox [minLon, minLat, maxLon, maxLat] or None when the
/// level/row/col are out of range (caller returns 400).
pub fn tile_bbox(level: u32, row: u64, col: u64) -> Option<[f64; 4]> {
    if level > MAX_TILE_LEVEL {
        return None;
    }
    let width = 1u64 << (level + 1);
    let height = 1u64 << level;
    if col >= width || row >= height {
        return None;
    }
    let lon_span = 360.0 / width as f64;
    let lat_span = 180.0 / height as f64;
    let min_lon = -180.0 + col as f64 * lon_span;
    let max_lat = 90.0 - row as f64 * lat_span;
    Some([min_lon, max_lat - lat_span, min_lon + lon_span, max_lat])
}

// ---- Connected Systems (demo) ---------------------------------------

/// Demo systems derived from the demo stations. Explicitly sample
/// data; the unknown-position system keeps geometry null.
pub fn demo_systems() -> Vec<Value> {
    let mk = |id: &str, name_zh: &str, name_en: &str, geom: Value| {
        json!({
            "type": "Feature",
            "id": id,
            "geometry": geom,
            "properties": {
                "name": name_en,
                "name_zh": name_zh,
                "name_en": name_en,
                "demo": true,
                "status": if geom.is_null() { "cannot_judge" } else { "demo" },
                "note_en": "Demo system (sample data, not a live sensor); no live observations are served.",
                "note_zh": "示範系統（範例資料，非即時感測器）；不提供即時觀測值。"
            },
            "links": [
                {"href": format!("/ogc/systems/{id}"), "rel": "self", "type": "application/geo+json"},
                {"href": format!("/ogc/systems/{id}/datastreams"), "rel": "datastreams", "type": "application/json"}
            ]
        })
    };
    vec![
        mk(
            "demo-taipei",
            "示範系統-台北",
            "Demo system Taipei",
            json!({"type": "Point", "coordinates": [121.5654, 25.0330]}),
        ),
        mk(
            "demo-taoyuan",
            "示範系統-桃園",
            "Demo system Taoyuan",
            json!({"type": "Point", "coordinates": [121.3010, 24.9936]}),
        ),
        mk(
            "demo-kaohsiung",
            "示範系統-高雄",
            "Demo system Kaohsiung",
            json!({"type": "Point", "coordinates": [120.3014, 22.6273]}),
        ),
        mk(
            "demo-unknown",
            "示範系統-座標未知",
            "Demo system unknown position",
            Value::Null,
        ),
    ]
}

pub fn demo_datastreams(system_id: &str) -> Option<Vec<Value>> {
    if !demo_systems()
        .iter()
        .any(|s| s.get("id").and_then(|v| v.as_str()) == Some(system_id))
    {
        return None;
    }
    Some(vec![json!({
        "id": format!("{system_id}-demo-observation"),
        "name": "Demo observation datastream (sample metadata only)",
        "name_zh": "示範觀測 datastream（僅範例 metadata）",
        "name_en": "Demo observation datastream (sample metadata only)",
        "system_id": system_id,
        "demo": true,
        "observedProperty": {"name": "demo_property", "definition": "urn:geosecure:demo:property"},
        "resultType": "measure",
        "observations_status": "cannot_judge",
        "note_en": "Sample metadata only; no live or fabricated observation values are served.",
        "note_zh": "僅範例 metadata；不提供即時或捏造的觀測值。",
        "links": [
            {"href": format!("/ogc/systems/{system_id}/datastreams"), "rel": "self", "type": "application/json"},
            {"href": format!("/ogc/systems/{system_id}/datastreams/{system_id}-demo-observation/observations"), "rel": "observations", "type": "application/json"}
        ]
    })])
}

// ---- EDR -------------------------------------------------------------

pub const EDR_COLLECTION_ID: &str = "demo-stations";

pub fn edr_collection_json() -> Value {
    json!({
        "id": EDR_COLLECTION_ID,
        "title": "Demo stations (sample data, not official) / 示範站點（範例資料，非官方）",
        "title_en": "Demo stations (sample data, not official)",
        "description": "GeoEDR queries (position/area/radius/cube/trajectory, incremental, not certified) over labelled demo stations; no live environmental observations, status cannot_judge. Real observations: geostream-observations collection.",
        "description_en": "GeoEDR queries (position/area/radius/cube/trajectory, incremental, not certified) over labelled demo stations; no live environmental observations, status cannot_judge. Real observations: geostream-observations collection.",
        "description_zh": "以標示示範站點提供 GeoEDR 查詢（position/area/radius/cube/trajectory，增量，未認證）；無即時環境觀測，status cannot_judge。真實觀測見 geostream-observations collection。",
        "extent": {"spatial": {"bbox": [[119.0, 21.5, 122.5, 25.5]], "crs": "CRS84"}},
        "crs": ["CRS84"],
        "parameter_names": {
            "demo_station": {"type": "Parameter", "description": "Demo station identity (sample data)", "observedProperty": {"label": "demo_station"}}
        },
        "data_queries": {
            "position": {"link": {"href": format!("/ogc/edr/collections/{EDR_COLLECTION_ID}/position?coords=POINT(121.5%2025.0)"), "rel": "data", "type": "application/geo+json"}},
            "area": {"link": {"href": format!("/ogc/edr/collections/{EDR_COLLECTION_ID}/area?coords=POLYGON((121%2024,122%2024,122%2026,121%2026,121%2024))"), "rel": "data", "type": "application/geo+json"}},
            "radius": {"link": {"href": format!("/ogc/edr/collections/{EDR_COLLECTION_ID}/radius?coords=POINT(121.5%2025.0)&within=50&within-units=km"), "rel": "data", "type": "application/geo+json"}},
            "cube": {"link": {"href": format!("/ogc/edr/collections/{EDR_COLLECTION_ID}/cube?bbox=121,24,122,26"), "rel": "data", "type": "application/geo+json"}},
            "trajectory": {"link": {"href": format!("/ogc/edr/collections/{EDR_COLLECTION_ID}/trajectory?coords=LINESTRING(121.3%2024.99,121.56%2025.03)&within=5000"), "rel": "data", "type": "application/geo+json"}}
        },
        "links": [{"href": format!("/ogc/edr/collections/{EDR_COLLECTION_ID}"), "rel": "self", "type": "application/json"}]
    })
}

/// Parse WKT `POINT(lon lat)` (comma or space separated).
pub fn parse_wkt_point(raw: &str) -> Option<(f64, f64)> {
    let inner = raw
        .trim()
        .strip_prefix("POINT")?
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?;
    let nums: Vec<f64> = inner
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if nums.len() != 2 || !(-180.0..=180.0).contains(&nums[0]) || !(-90.0..=90.0).contains(&nums[1])
    {
        return None;
    }
    Some((nums[0], nums[1]))
}

/// Parse WKT `POLYGON((lon lat, lon lat, ...))` exterior ring.
pub fn parse_wkt_polygon(raw: &str) -> Option<Vec<[f64; 2]>> {
    let inner = raw
        .trim()
        .strip_prefix("POLYGON")?
        .trim()
        .strip_prefix("((")?
        .strip_suffix("))")?;
    let mut ring = Vec::new();
    for pair in inner.split(',') {
        let nums: Vec<f64> = pair
            .split_whitespace()
            .map(|s| s.parse::<f64>().ok())
            .collect::<Option<Vec<_>>>()?;
        if nums.len() != 2
            || !(-180.0..=180.0).contains(&nums[0])
            || !(-90.0..=90.0).contains(&nums[1])
        {
            return None;
        }
        ring.push([nums[0], nums[1]]);
    }
    if ring.len() < 4 {
        return None;
    }
    Some(ring)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conformance_never_claims_expansion() {
        let v = conformance_json(&["http://www.opengis.net/spec/ogcapi-features-1/1.0/conf/core"]);
        assert_eq!(v["conformsTo"].as_array().unwrap().len(), 1);
        assert_eq!(v["certification"], "not_certified");
        for item in v["implemented_incremental"].as_array().unwrap() {
            assert_eq!(item["conformance_claimed"], false);
            assert_eq!(item["self_tested"], true);
        }
        assert_eq!(v["implemented_incremental"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn landing_and_openapi_cover_expansion() {
        let landing = landing_json().to_string();
        for needle in [
            "/ogc/api",
            "/ogc/records/collections",
            "/ogc/processes",
            "/ogc/tileMatrixSets",
            "/ogc/systems",
            "/ogc/edr/collections",
        ] {
            assert!(landing.contains(needle), "landing missing {needle}");
        }
        let api = openapi_json("0.5.0");
        assert_eq!(api["openapi"], "3.0.3");
        assert!(api["paths"].get("/ogc/processes/{id}/execution").is_some());
    }

    #[test]
    fn record_feature_bbox_and_null() {
        let known = record_feature(&json!({
            "id": "d1", "title_en": "T", "title_zh": "題",
            "spatial": {"bbox": [121.0, 24.0, 122.0, 25.0], "crs": "CRS84"},
            "demo": true
        }));
        assert_eq!(known["geometry"]["type"], "Polygon");
        assert_eq!(known["properties"]["type"], "dataset");
        let unknown = record_feature(&json!({"id": "d2", "title_en": "T2"}));
        assert_eq!(unknown["geometry"], Value::Null);
        assert_eq!(unknown["properties"]["spatial_status"], "cannot_judge");
    }

    #[test]
    fn processes_listed_and_described() {
        assert_eq!(PROCESSES.len(), 4);
        for (id, ..) in PROCESSES {
            let d = process_description(id).unwrap();
            assert_eq!(d["jobControlOptions"][0], "sync-execute");
            assert!(d["inputs"].is_object());
        }
        assert!(process_description("nope").is_none());
    }

    #[test]
    fn tile_math_world_crs84_quad() {
        // Level 0: 2x1 tiles; col 1,row 0 is the eastern hemisphere.
        assert_eq!(tile_bbox(0, 0, 1), Some([0.0, -90.0, 180.0, 90.0]));
        // Taipei (121.5654, 25.033) at level 10.
        let z = 10u32;
        let width = 1u64 << (z + 1);
        let height = 1u64 << z;
        let col = ((121.5654 + 180.0) / 360.0 * width as f64) as u64;
        let row = ((90.0 - 25.0330) / 180.0 * height as f64) as u64;
        let b = tile_bbox(z, row, col).unwrap();
        assert!(b[0] <= 121.5654 && 121.5654 <= b[2] && b[1] <= 25.0330 && 25.0330 <= b[3]);
        assert!(tile_bbox(19, 0, 0).is_none());
        assert!(tile_bbox(2, 4, 0).is_none());
        assert!(tile_bbox(2, 0, 8).is_none());
        let tms = tile_matrix_set_json();
        assert_eq!(tms["tileMatrices"].as_array().unwrap().len(), 19);
        assert_eq!(tms["tileMatrices"][0]["matrixWidth"], 2);
    }

    #[test]
    fn demo_systems_labelled_no_fake_observations() {
        let systems = demo_systems();
        assert_eq!(systems.len(), 4);
        assert!(systems.iter().all(|s| s["properties"]["demo"] == true));
        assert_eq!(systems[3]["geometry"], Value::Null);
        assert_eq!(systems[3]["properties"]["status"], "cannot_judge");
        let ds = demo_datastreams("demo-taipei").unwrap();
        assert_eq!(ds[0]["observations_status"], "cannot_judge");
        assert!(demo_datastreams("nope").is_none());
    }

    #[test]
    fn wkt_parse_and_reject() {
        assert_eq!(parse_wkt_point("POINT(121.5 25.0)"), Some((121.5, 25.0)));
        assert_eq!(parse_wkt_point("POINT(121.5,25.0)"), Some((121.5, 25.0)));
        assert!(parse_wkt_point("POINT(999 25)").is_none());
        assert!(parse_wkt_point("POINT(x y)").is_none());
        let ring = parse_wkt_polygon("POLYGON((121 24,122 24,122 26,121 26,121 24))").unwrap();
        assert_eq!(ring.len(), 5);
        assert!(parse_wkt_polygon("POLYGON((121 24,122 24))").is_none());
        assert!(parse_wkt_polygon("POINT(121 24)").is_none());
    }

    #[test]
    fn checklist_never_claims_and_lists_gaps() {
        let v = conformance_checklist_json();
        assert_eq!(v["conformance_claimed"], false);
        let stds = v["standards"].as_array().unwrap();
        assert_eq!(stds.len(), 7);
        for st in stds {
            assert_eq!(st["conformance_claimed"], false);
            assert_eq!(st["official_test_suite"], "not_run_official");
            assert!(
                st["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i["status"] == "missing" || i["status"] == "partial"),
                "every standard must list its gaps honestly"
            );
        }
        let conf = conformance_json(&["x"]);
        assert_eq!(conf["checklist"], "/ogc/conformance/checklist");
    }
}
