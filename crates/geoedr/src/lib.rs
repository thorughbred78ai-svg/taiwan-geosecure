//! GeoEDR environmental data retrieval (v0.9.0, incremental).
//! GeoEDR 環境資料查詢：position / area / radius / cube / trajectory。
//! Creator: HHHuang. License: MIT.
//!
//! Implements the query concepts of OGC API - Environmental Data
//! Retrieval (EDR) over the GeoStream Thing/Datastream/Observation
//! store plus the labelled demo-station collection. Honesty rules:
//! this is an incremental, locally self-tested subset; NO official
//! OGC conformance test suite has been run, so conformance is never
//! claimed (`conformance_claimed: false`, `not_certified`). Empty
//! results and null observation values are `cannot_judge` — never
//! zero, never interpolated, never "safe/good". Unknown station
//! positions are excluded and counted, never fabricated. Only CRS84
//! (lon,lat) WKT coordinates are accepted; any other `crs` value is
//! rejected instead of guessing an axis order. Output is GeoJSON
//! only (no CoverageJSON/NetCDF in this stage).

use serde_json::{json, Value};
use std::collections::BTreeMap;

/// EDR collection backed by the GeoStream store: one station per
/// Thing, one parameter per Datastream observed property.
pub const GEOSTREAM_COLLECTION_ID: &str = "geostream-observations";

/// The five EDR query types implemented in v0.9.0.
pub const QUERY_TYPES: [&str; 5] = ["position", "area", "radius", "cube", "trajectory"];

pub const NOT_CERTIFIED_NOTE_EN: &str = "GeoEDR implements OGC API - Environmental Data Retrieval position/area/radius/cube/trajectory query concepts incrementally over GeoStream observations; self-tested locally only, not certified, conformance_claimed=false, no official OGC conformance test suite has been run. Empty results and null values are cannot_judge, never zero or interpolated.";
pub const NOT_CERTIFIED_NOTE_ZH: &str = "GeoEDR 以 GeoStream 觀測增量實作 OGC API - Environmental Data Retrieval 的 position/area/radius/cube/trajectory 查詢概念；僅經本機自測，未認證，conformance_claimed=false，未執行官方 OGC 符合性測試套件。空結果與 null 測值標示 cannot_judge，絕不當作零或內插。";

/// One observed parameter series of a station.
#[derive(Debug, Clone)]
pub struct Series {
    pub parameter: String,
    pub unit: String,
    pub datastream_id: String,
    pub source: Option<String>,
    pub demo: bool,
    /// (epoch seconds, value) sorted by epoch; `None` = cannot_judge.
    pub observations: Vec<(i64, Option<f64>)>,
}

/// One environmental station (GeoStream Thing or demo station).
#[derive(Debug, Clone)]
pub struct Station {
    pub id: String,
    pub name_zh: String,
    pub name_en: String,
    /// CRS84 (lon, lat); `None` = unknown position (cannot_judge).
    pub lon_lat: Option<(f64, f64)>,
    pub demo: bool,
    pub series: Vec<Series>,
}

/// Query validation error with bilingual messages. Callers map this
/// to HTTP 400 with `status: cannot_judge`.
#[derive(Debug, Clone)]
pub struct EdrError {
    pub code: &'static str,
    pub message_en: String,
    pub message_zh: String,
}

impl EdrError {
    fn new(
        code: &'static str,
        message_en: impl Into<String>,
        message_zh: impl Into<String>,
    ) -> Self {
        Self {
            code,
            message_en: message_en.into(),
            message_zh: message_zh.into(),
        }
    }
    pub fn to_json(&self) -> Value {
        json!({
            "error": self.code,
            "status": "cannot_judge",
            "message_en": self.message_en,
            "message_zh": self.message_zh,
            "conformance_claimed": false,
            "certification": "not_certified"
        })
    }
}

/// Raw query parameters as received over HTTP (EDR parameter names).
#[derive(Debug, Default, Clone)]
pub struct RawQuery {
    pub coords: Option<String>,
    pub bbox: Option<String>,
    pub parameter_name: Option<String>,
    pub datetime: Option<String>,
    pub within: Option<String>,
    pub within_units: Option<String>,
    pub crs: Option<String>,
    pub format: Option<String>,
}

/// Validated query ready to execute.
#[derive(Debug, Clone)]
pub struct ParsedQuery {
    pub kind: &'static str,
    pub point: Option<(f64, f64)>,
    pub polygon: Option<Vec<[f64; 2]>>,
    pub line: Option<Vec<[f64; 2]>>,
    pub bbox: Option<[f64; 4]>,
    /// Radius (radius query) or corridor half-width (trajectory), metres.
    pub within_m: Option<f64>,
    pub parameter_names: Vec<String>,
    /// (from_epoch, to_epoch) inclusive; instant = (Some(t), Some(t)).
    pub time_range: (Option<i64>, Option<i64>),
    pub datetime_raw: Option<String>,
    pub coords_raw: Option<String>,
    pub bbox_raw: Option<String>,
}

fn valid_lon_lat(lon: f64, lat: f64) -> bool {
    lon.is_finite()
        && lat.is_finite()
        && (-180.0..=180.0).contains(&lon)
        && (-90.0..=90.0).contains(&lat)
}

fn parse_coord_pair(raw: &str) -> Option<[f64; 2]> {
    let nums: Vec<f64> = raw
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<f64>().ok())
        .collect::<Option<Vec<_>>>()?;
    if nums.len() != 2 || !valid_lon_lat(nums[0], nums[1]) {
        return None;
    }
    Some([nums[0], nums[1]])
}

/// Parse WKT `POINT(lon lat)` (comma or space separated, CRS84).
pub fn parse_wkt_point(raw: &str) -> Option<(f64, f64)> {
    let inner = raw
        .trim()
        .strip_prefix("POINT")?
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?;
    let p = parse_coord_pair(inner)?;
    Some((p[0], p[1]))
}

/// Parse WKT `POLYGON((lon lat, ...))` exterior ring (CRS84).
pub fn parse_wkt_polygon(raw: &str) -> Option<Vec<[f64; 2]>> {
    let inner = raw
        .trim()
        .strip_prefix("POLYGON")?
        .trim()
        .strip_prefix("((")?
        .strip_suffix("))")?;
    let ring: Vec<[f64; 2]> = inner
        .split(',')
        .map(parse_coord_pair)
        .collect::<Option<Vec<_>>>()?;
    if ring.len() < 4 {
        return None;
    }
    Some(ring)
}

/// Parse WKT `LINESTRING(lon lat, lon lat, ...)` (CRS84, >= 2 points).
pub fn parse_wkt_linestring(raw: &str) -> Option<Vec<[f64; 2]>> {
    let inner = raw
        .trim()
        .strip_prefix("LINESTRING")?
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?;
    let line: Vec<[f64; 2]> = inner
        .split(',')
        .map(parse_coord_pair)
        .collect::<Option<Vec<_>>>()?;
    if line.len() < 2 {
        return None;
    }
    Some(line)
}

/// Parse an EDR `datetime` value: instant, `start/end`, `../end`,
/// or `start/..`. Epoch seconds or RFC 3339; naive = Asia/Taipei
/// (same documented assumption as GeoStream).
pub fn parse_datetime(raw: &str) -> Result<(Option<i64>, Option<i64>), EdrError> {
    let bad = || {
        EdrError::new(
            "invalid_datetime",
            "datetime must be an instant or start/end interval (epoch seconds or RFC 3339; naive = Asia/Taipei; use .. for an open end)",
            "datetime 須為瞬時或 start/end 區間（epoch 秒或 RFC 3339；無時區以 Asia/Taipei 解讀；開放端用 ..）",
        )
    };
    let s = raw.trim();
    if let Some((a, b)) = s.split_once('/') {
        let from = if a.trim() == ".." {
            None
        } else {
            Some(geostream::parse_time(a).ok_or_else(bad)?)
        };
        let to = if b.trim() == ".." {
            None
        } else {
            Some(geostream::parse_time(b).ok_or_else(bad)?)
        };
        if from.is_none() && to.is_none() {
            return Err(bad());
        }
        if let (Some(f), Some(t)) = (from, to) {
            if f > t {
                return Err(EdrError::new(
                    "invalid_datetime",
                    "datetime interval start must not be after end",
                    "datetime 區間起點不得晚於終點",
                ));
            }
        }
        Ok((from, to))
    } else {
        let t = geostream::parse_time(s).ok_or_else(bad)?;
        Ok((Some(t), Some(t)))
    }
}

fn parse_within(raw: &RawQuery, required: bool) -> Result<Option<f64>, EdrError> {
    let Some(within) = raw.within.as_deref() else {
        if required {
            return Err(EdrError::new(
                "missing_within",
                "within is required for radius queries (with within-units=m|km, default m)",
                "radius 查詢須提供 within（within-units=m|km，預設 m）",
            ));
        }
        return Ok(None);
    };
    let value: f64 = within.trim().parse().map_err(|_| {
        EdrError::new(
            "invalid_within",
            "within must be a positive number",
            "within 須為正數",
        )
    })?;
    if !value.is_finite() || value <= 0.0 {
        return Err(EdrError::new(
            "invalid_within",
            "within must be a positive number",
            "within 須為正數",
        ));
    }
    let factor = match raw.within_units.as_deref().map(str::trim) {
        None | Some("m") => 1.0,
        Some("km") => 1000.0,
        Some(other) => {
            return Err(EdrError::new(
                "invalid_within_units",
                format!("within-units '{other}' is not served; use m or km"),
                format!("within-units「{other}」未提供；請用 m 或 km"),
            ))
        }
    };
    Ok(Some(value * factor))
}

/// Validate raw EDR query parameters for one query type.
/// `available_parameters` is the collection's parameter-name set;
/// an unknown parameter-name is rejected, never silently ignored.
pub fn parse_query(
    kind: &'static str,
    raw: &RawQuery,
    available_parameters: &[String],
) -> Result<ParsedQuery, EdrError> {
    if let Some(f) = raw.format.as_deref() {
        if !matches!(f.trim(), "geojson" | "application/geo+json" | "GeoJSON") {
            return Err(EdrError::new(
                "unsupported_format",
                format!("format '{f}' is not served; only GeoJSON (f=geojson) is available, CoverageJSON/NetCDF are cannot_judge in this stage"),
                format!("格式「{f}」未提供；僅提供 GeoJSON（f=geojson），CoverageJSON/NetCDF 本階段為 cannot_judge"),
            ));
        }
    }
    if let Some(crs) = raw.crs.as_deref() {
        if !matches!(
            crs.trim(),
            "CRS84" | "http://www.opengis.net/def/crs/OGC/1.3/CRS84"
        ) {
            return Err(EdrError::new(
                "unsupported_crs",
                format!("crs '{crs}' is not served for EDR coords; only CRS84 (lon,lat) is accepted and axis order is never guessed (EPSG:4326 lat,lon included)"),
                format!("EDR coords 不提供 crs「{crs}」；僅接受 CRS84（lon,lat），絕不臆測軸序（含 EPSG:4326 lat,lon）"),
            ));
        }
    }
    let parameter_names: Vec<String> = raw
        .parameter_name
        .as_deref()
        .map(|p| {
            p.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    for name in &parameter_names {
        if !available_parameters.iter().any(|a| a == name) {
            return Err(EdrError::new(
                "unknown_parameter_name",
                format!(
                    "unknown parameter-name '{name}'; served parameters: {}",
                    available_parameters.join(", ")
                ),
                format!(
                    "未知 parameter-name「{name}」；提供參數：{}",
                    available_parameters.join(", ")
                ),
            ));
        }
    }
    let time_range = match raw.datetime.as_deref() {
        Some(d) => parse_datetime(d)?,
        None => (None, None),
    };
    let mut q = ParsedQuery {
        kind,
        point: None,
        polygon: None,
        line: None,
        bbox: None,
        within_m: None,
        parameter_names,
        time_range,
        datetime_raw: raw.datetime.clone(),
        coords_raw: raw.coords.clone(),
        bbox_raw: raw.bbox.clone(),
    };
    let coords = raw
        .coords
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match kind {
        "position" | "radius" => {
            let coords = coords.ok_or_else(|| {
                EdrError::new(
                    "missing_coords",
                    format!("coords=POINT(lon lat) is required for {kind} queries"),
                    format!("{kind} 查詢須提供 coords=POINT(lon lat)"),
                )
            })?;
            q.point = Some(parse_wkt_point(coords).ok_or_else(|| {
                EdrError::new(
                    "invalid_coords",
                    "invalid coords, expected POINT(lon lat) in CRS84",
                    "coords 無效，預期 CRS84 POINT(lon lat)",
                )
            })?);
            q.within_m = parse_within(raw, kind == "radius")?;
        }
        "area" => {
            let coords = coords.ok_or_else(|| {
                EdrError::new(
                    "missing_coords",
                    "coords=POLYGON((lon lat, ...)) is required for area queries",
                    "area 查詢須提供 coords=POLYGON((lon lat, ...))",
                )
            })?;
            q.polygon = Some(parse_wkt_polygon(coords).ok_or_else(|| {
                EdrError::new(
                    "invalid_coords",
                    "invalid coords, expected POLYGON((lon lat, ...)) in CRS84 with at least 4 positions",
                    "coords 無效，預期 CRS84 POLYGON((lon lat, ...)) 且至少 4 個點",
                )
            })?);
        }
        "cube" => {
            let bbox_raw = raw
                .bbox
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    EdrError::new(
                        "missing_bbox",
                        "bbox=minLon,minLat,maxLon,maxLat is required for cube queries",
                        "cube 查詢須提供 bbox=minLon,minLat,maxLon,maxLat",
                    )
                })?;
            let nums: Vec<f64> = bbox_raw
                .split(',')
                .map(|s| s.trim().parse::<f64>().ok())
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| {
                    EdrError::new("invalid_bbox", "bbox must be numeric", "bbox 須為數值")
                })?;
            if nums.len() == 6 {
                return Err(EdrError::new(
                    "vertical_cannot_judge",
                    "bbox with a vertical (z) dimension is cannot_judge: no vertical data is served, so the z range is not silently ignored",
                    "含垂直（z）維度的 bbox 為 cannot_judge：未提供垂直資料，不默默忽略 z 範圍",
                ));
            }
            if nums.len() != 4
                || !valid_lon_lat(nums[0], nums[1])
                || !valid_lon_lat(nums[2], nums[3])
                || nums[0] > nums[2]
                || nums[1] > nums[3]
            {
                return Err(EdrError::new(
                    "invalid_bbox",
                    "invalid bbox, expected minLon,minLat,maxLon,maxLat in CRS84 with min <= max",
                    "bbox 無效，預期 CRS84 minLon,minLat,maxLon,maxLat 且 min <= max",
                ));
            }
            q.bbox = Some([nums[0], nums[1], nums[2], nums[3]]);
        }
        "trajectory" => {
            let coords = coords.ok_or_else(|| {
                EdrError::new(
                    "missing_coords",
                    "coords=LINESTRING(lon lat, lon lat, ...) is required for trajectory queries",
                    "trajectory 查詢須提供 coords=LINESTRING(lon lat, lon lat, ...)",
                )
            })?;
            q.line = Some(parse_wkt_linestring(coords).ok_or_else(|| {
                EdrError::new(
                    "invalid_coords",
                    "invalid coords, expected LINESTRING(lon lat, ...) in CRS84 with at least 2 points",
                    "coords 無效，預期 CRS84 LINESTRING(lon lat, ...) 且至少 2 個點",
                )
            })?);
            // Corridor half-width; default 0 m = stations on the line
            // only. The caller widens it explicitly with within.
            q.within_m = Some(parse_within(raw, false)?.unwrap_or(0.0));
        }
        _ => {
            return Err(EdrError::new(
                "unknown_query_type",
                format!(
                    "unknown EDR query type '{kind}'; served: {}",
                    QUERY_TYPES.join(", ")
                ),
                format!(
                    "未知 EDR 查詢型別「{kind}」；提供：{}",
                    QUERY_TYPES.join(", ")
                ),
            ))
        }
    }
    Ok(q)
}

/// Approximate point-to-segment distance in metres (local
/// equirectangular projection around the point; labelled approx).
fn point_segment_distance_m(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let kx = 111_320.0 * p[1].to_radians().cos();
    let ky = 110_574.0;
    let proj = |c: [f64; 2]| [(c[0] - p[0]) * kx, (c[1] - p[1]) * ky];
    let (pa, pb) = (proj(a), proj(b));
    let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (-(pa[0] * dx + pa[1] * dy) / len2).clamp(0.0, 1.0)
    };
    let (cx, cy) = (pa[0] + t * dx, pa[1] + t * dy);
    (cx * cx + cy * cy).sqrt()
}

fn station_feature(
    station: &Station,
    q: &ParsedQuery,
    distance_m: Option<f64>,
) -> (Value, usize, usize) {
    let (lon, lat) = station.lon_lat.unwrap_or((0.0, 0.0));
    let mut parameters = Vec::new();
    let (mut total, mut with_value) = (0usize, 0usize);
    for series in &station.series {
        if !q.parameter_names.is_empty()
            && !q.parameter_names.iter().any(|n| n == &series.parameter)
        {
            continue;
        }
        let observations: Vec<Value> = series
            .observations
            .iter()
            .filter(|(epoch, _)| {
                q.time_range.0.is_none_or(|f| *epoch >= f)
                    && q.time_range.1.is_none_or(|t| *epoch <= t)
            })
            .map(|(epoch, value)| {
                total += 1;
                if value.is_some() {
                    with_value += 1;
                }
                json!({
                    "datetime": geostream::format_time_utc(*epoch),
                    "epoch": epoch,
                    "value": value,
                    "status": if value.is_some() { "ok" } else { "cannot_judge" }
                })
            })
            .collect();
        let series_with_value = observations.iter().filter(|o| o["status"] == "ok").count();
        parameters.push(json!({
            "parameter": series.parameter,
            "unit": series.unit,
            "datastream_id": series.datastream_id,
            "source": series.source,
            "demo": series.demo,
            "observation_count": observations.len(),
            "with_value": series_with_value,
            "status": if series_with_value > 0 { "ok" } else { "cannot_judge" },
            "observations": observations
        }));
    }
    let feature = json!({
        "type": "Feature",
        "id": station.id,
        "geometry": {"type": "Point", "coordinates": [lon, lat]},
        "properties": {
            "name_zh": station.name_zh,
            "name_en": station.name_en,
            "demo": station.demo,
            "distance_m_approx": distance_m,
            "parameters": parameters,
            "status": if with_value > 0 { "ok" } else { "cannot_judge" }
        }
    });
    (feature, total, with_value)
}

/// Execute a validated query over a collection's stations.
/// Returns a GeoJSON FeatureCollection plus honesty metadata:
/// `status` is `cannot_judge` when no valued observation matched
/// (including an empty station set) — never safe/good/zero.
pub fn execute(collection_id: &str, stations: &[Station], q: &ParsedQuery) -> Value {
    // With parameter-name set, only stations serving at least one
    // requested parameter are candidates (a nearer station without
    // the parameter must not shadow the data actually asked for).
    let candidates: Vec<&Station> = stations
        .iter()
        .filter(|s| {
            q.parameter_names.is_empty()
                || s.series
                    .iter()
                    .any(|x| q.parameter_names.iter().any(|n| n == &x.parameter))
        })
        .collect();
    let excluded_unknown = candidates.iter().filter(|s| s.lon_lat.is_none()).count();
    let known: Vec<&Station> = candidates
        .into_iter()
        .filter(|s| s.lon_lat.is_some())
        .collect();
    let mut matched: Vec<(&Station, Option<f64>)> = Vec::new();
    match q.kind {
        "position" => {
            let (lon, lat) = q.point.unwrap_or((0.0, 0.0));
            if let Some(nearest) = known.iter().min_by(|a, b| {
                let da = geoprocess::haversine_m(
                    [lon, lat],
                    a.lon_lat.map(|(x, y)| [x, y]).unwrap_or([0.0, 0.0]),
                );
                let db = geoprocess::haversine_m(
                    [lon, lat],
                    b.lon_lat.map(|(x, y)| [x, y]).unwrap_or([0.0, 0.0]),
                );
                da.partial_cmp(&db)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.id.cmp(&b.id))
            }) {
                let (slon, slat) = nearest.lon_lat.unwrap_or((0.0, 0.0));
                matched.push((
                    nearest,
                    Some(geoprocess::haversine_m([lon, lat], [slon, slat])),
                ));
            }
        }
        "area" => {
            let polygon = geoprocess::Polygon {
                exterior: q.polygon.clone().unwrap_or_default(),
                holes: vec![],
            };
            for s in &known {
                let (lon, lat) = s.lon_lat.unwrap_or((0.0, 0.0));
                let inside = geoprocess::point_in_polygon([lon, lat], &polygon)
                    .map(|loc| loc != geoprocess::Location::Outside)
                    .unwrap_or(false);
                if inside {
                    matched.push((s, None));
                }
            }
        }
        "radius" => {
            let (lon, lat) = q.point.unwrap_or((0.0, 0.0));
            let within = q.within_m.unwrap_or(0.0);
            for s in &known {
                let (slon, slat) = s.lon_lat.unwrap_or((0.0, 0.0));
                let d = geoprocess::haversine_m([lon, lat], [slon, slat]);
                if d <= within {
                    matched.push((s, Some(d)));
                }
            }
            matched.sort_by(|a, b| {
                a.1.unwrap_or(f64::MAX)
                    .partial_cmp(&b.1.unwrap_or(f64::MAX))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.0.id.cmp(&b.0.id))
            });
        }
        "cube" => {
            let [min_lon, min_lat, max_lon, max_lat] = q.bbox.unwrap_or([0.0; 4]);
            for s in &known {
                let (lon, lat) = s.lon_lat.unwrap_or((0.0, 0.0));
                if (min_lon..=max_lon).contains(&lon) && (min_lat..=max_lat).contains(&lat) {
                    matched.push((s, None));
                }
            }
        }
        "trajectory" => {
            let line = q.line.clone().unwrap_or_default();
            let corridor = q.within_m.unwrap_or(0.0);
            for s in &known {
                let (lon, lat) = s.lon_lat.unwrap_or((0.0, 0.0));
                let d = line
                    .windows(2)
                    .map(|w| point_segment_distance_m([lon, lat], w[0], w[1]))
                    .fold(f64::INFINITY, f64::min);
                if d <= corridor {
                    matched.push((s, Some(d)));
                }
            }
            matched.sort_by(|a, b| {
                a.1.unwrap_or(f64::MAX)
                    .partial_cmp(&b.1.unwrap_or(f64::MAX))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.0.id.cmp(&b.0.id))
            });
        }
        _ => {}
    }
    let mut features = Vec::new();
    let (mut total_obs, mut valued_obs) = (0usize, 0usize);
    for (station, distance) in &matched {
        let (feature, total, with_value) = station_feature(station, q, *distance);
        total_obs += total;
        valued_obs += with_value;
        features.push(feature);
    }
    let status = if valued_obs > 0 { "ok" } else { "cannot_judge" };
    json!({
        "type": "FeatureCollection",
        "features": features,
        "numberMatched": matched.len(),
        "numberReturned": matched.len(),
        "collection": collection_id,
        "query_type": q.kind,
        "query": {
            "coords": q.coords_raw,
            "bbox": q.bbox_raw,
            "parameter_name": q.parameter_names,
            "datetime": q.datetime_raw,
            "within_m": q.within_m,
            "crs": "CRS84"
        },
        "status": status,
        "observation_count": total_obs,
        "observations_with_value": valued_obs,
        "excluded_unknown_position": excluded_unknown,
        "demo": matched.iter().all(|(s, _)| s.demo) && !matched.is_empty(),
        "note_en": "Stations matched by geometry; observations as registered/normalized in GeoStream, filtered by parameter-name/datetime. Empty or null values are cannot_judge, never zero, interpolated, safe, or good. Distances are haversine/local approximations (distance_m_approx).",
        "note_zh": "依幾何比對站點；觀測值如 GeoStream 註冊/正規化所示，依 parameter-name/datetime 篩選。空結果或 null 測值標示 cannot_judge，絕不當作零、內插、安全或良好。距離為 haversine/本地近似（distance_m_approx）。",
        "links": [{"href": format!("/ogc/edr/collections/{collection_id}/{}", q.kind), "rel": "self", "type": "application/geo+json"}],
        "conformance_claimed": false,
        "certification": "not_certified"
    })
}

/// Parameter names served by a station set (sorted, de-duplicated).
pub fn parameter_names(stations: &[Station]) -> Vec<String> {
    let mut names: Vec<String> = stations
        .iter()
        .flat_map(|s| s.series.iter().map(|x| x.parameter.clone()))
        .collect();
    names.sort();
    names.dedup();
    names
}

/// EDR collection metadata for one collection id + station set.
pub fn collection_json(collection_id: &str, stations: &[Station]) -> Value {
    let mut params: BTreeMap<String, Value> = BTreeMap::new();
    for s in stations {
        for series in &s.series {
            params.entry(series.parameter.clone()).or_insert_with(|| {
                json!({
                    "type": "Parameter",
                    "description": format!("{} ({})", series.parameter, series.unit),
                    "unit": {"symbol": series.unit},
                    "observedProperty": {"label": series.parameter},
                    "source": series.source,
                    "demo": series.demo
                })
            });
        }
    }
    let known: Vec<(f64, f64)> = stations.iter().filter_map(|s| s.lon_lat).collect();
    let bbox = if known.is_empty() {
        Value::Null
    } else {
        let (mut min_lon, mut min_lat, mut max_lon, mut max_lat) =
            (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for (lon, lat) in &known {
            min_lon = min_lon.min(*lon);
            min_lat = min_lat.min(*lat);
            max_lon = max_lon.max(*lon);
            max_lat = max_lat.max(*lat);
        }
        json!([[min_lon, min_lat, max_lon, max_lat]])
    };
    let times: Vec<i64> = stations
        .iter()
        .flat_map(|s| {
            s.series
                .iter()
                .flat_map(|x| x.observations.iter().map(|o| o.0))
        })
        .collect();
    let temporal = if times.is_empty() {
        json!({"interval": [[Value::Null, Value::Null]], "status": "cannot_judge"})
    } else {
        json!({"interval": [[
            geostream::format_time_utc(*times.iter().min().unwrap_or(&0)),
            geostream::format_time_utc(*times.iter().max().unwrap_or(&0))
        ]], "status": "ok"})
    };
    let query_link = |kind: &str, example: &str| {
        json!({"link": {
            "href": format!("/ogc/edr/collections/{collection_id}/{kind}?{example}"),
            "rel": "data", "type": "application/geo+json"
        }})
    };
    let (title_en, title_zh, desc_en, desc_zh) = if collection_id == GEOSTREAM_COLLECTION_ID {
        (
            "GeoStream environmental observations",
            "GeoStream 環境觀測",
            "EDR position/area/radius/cube/trajectory queries over GeoStream Thing/Datastream/Observation data (registered or normalized from local MIT APIs). Empty/null = cannot_judge, never interpolated.",
            "以 GeoStream Thing/Datastream/Observation 資料（註冊或由本機 MIT API 正規化）提供 EDR position/area/radius/cube/trajectory 查詢。空/null 標示 cannot_judge，絕不內插。",
        )
    } else {
        (
            "Demo stations (sample data, not official)",
            "示範站點（範例資料，非官方）",
            "EDR queries over labelled demo stations; no live environmental observations (status cannot_judge).",
            "以標示示範站點提供 EDR 查詢；無即時環境觀測（status cannot_judge）。",
        )
    };
    json!({
        "id": collection_id,
        "title": format!("{title_en} / {title_zh}"),
        "title_en": title_en,
        "title_zh": title_zh,
        "description": desc_en,
        "description_en": desc_en,
        "description_zh": desc_zh,
        "extent": {
            "spatial": {"bbox": bbox, "crs": "CRS84",
                "status": if known.is_empty() { "cannot_judge" } else { "known" }},
            "temporal": temporal
        },
        "crs": ["CRS84"],
        "station_count": stations.len(),
        "stations_with_known_position": known.len(),
        "parameter_names": params,
        "data_queries": {
            "position": query_link("position", "coords=POINT(121.56%2025.03)"),
            "area": query_link("area", "coords=POLYGON((121%2024,122%2024,122%2026,121%2026,121%2024))"),
            "radius": query_link("radius", "coords=POINT(121.56%2025.03)&within=50&within-units=km"),
            "cube": query_link("cube", "bbox=121,24,122,26"),
            "trajectory": query_link("trajectory", "coords=LINESTRING(121.3%2024.99,121.56%2025.03)&within=5000")
        },
        "links": [{"href": format!("/ogc/edr/collections/{collection_id}"), "rel": "self", "type": "application/json"}],
        "conformance_claimed": false,
        "certification": "not_certified"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stations() -> Vec<Station> {
        let series = |parameter: &str, unit: &str, obs: Vec<(i64, Option<f64>)>| Series {
            parameter: parameter.into(),
            unit: unit.into(),
            datastream_id: format!("ds-{parameter}"),
            source: Some("test".into()),
            demo: false,
            observations: obs,
        };
        vec![
            Station {
                id: "taipei".into(),
                name_zh: "台北站".into(),
                name_en: "Taipei".into(),
                lon_lat: Some((121.5654, 25.0330)),
                demo: false,
                series: vec![series(
                    "aqi",
                    "AQI",
                    vec![(1000, Some(42.0)), (2000, None), (3000, Some(50.0))],
                )],
            },
            Station {
                id: "taoyuan".into(),
                name_zh: "桃園站".into(),
                name_en: "Taoyuan".into(),
                lon_lat: Some((121.3010, 24.9936)),
                demo: false,
                series: vec![series("river_level", "m", vec![(1000, Some(1.2))])],
            },
            Station {
                id: "kaohsiung".into(),
                name_zh: "高雄站".into(),
                name_en: "Kaohsiung".into(),
                lon_lat: Some((120.3014, 22.6273)),
                demo: false,
                series: vec![series("aqi", "AQI", vec![])],
            },
            Station {
                id: "unknown".into(),
                name_zh: "未知站".into(),
                name_en: "Unknown".into(),
                lon_lat: None,
                demo: false,
                series: vec![series("aqi", "AQI", vec![(1000, Some(10.0))])],
            },
        ]
    }

    fn raw(coords: &str) -> RawQuery {
        RawQuery {
            coords: Some(coords.into()),
            ..Default::default()
        }
    }

    #[test]
    fn five_query_types_match_and_filter() {
        let st = stations();
        let params = parameter_names(&st);
        assert_eq!(params, vec!["aqi".to_string(), "river_level".to_string()]);

        let q = parse_query("position", &raw("POINT(121.56 25.03)"), &params).unwrap();
        let v = execute(GEOSTREAM_COLLECTION_ID, &st, &q);
        assert_eq!(v["features"][0]["id"], "taipei");
        assert_eq!(v["status"], "ok");
        assert_eq!(v["observation_count"], 3);
        assert_eq!(v["observations_with_value"], 2);
        assert_eq!(v["excluded_unknown_position"], 1);
        assert_eq!(v["conformance_claimed"], false);

        let q = parse_query(
            "area",
            &raw("POLYGON((121 24.5,122 24.5,122 25.5,121 25.5,121 24.5))"),
            &params,
        )
        .unwrap();
        let v = execute(GEOSTREAM_COLLECTION_ID, &st, &q);
        assert_eq!(v["numberMatched"], 2);

        let mut r = raw("POINT(121.5654 25.033)");
        r.within = Some("50".into());
        r.within_units = Some("km".into());
        let q = parse_query("radius", &r, &params).unwrap();
        assert_eq!(q.within_m, Some(50_000.0));
        let v = execute(GEOSTREAM_COLLECTION_ID, &st, &q);
        assert_eq!(v["numberMatched"], 2);
        assert_eq!(v["features"][0]["id"], "taipei");

        let r = RawQuery {
            bbox: Some("121,24.5,122,25.5".into()),
            ..Default::default()
        };
        let q = parse_query("cube", &r, &params).unwrap();
        let v = execute(GEOSTREAM_COLLECTION_ID, &st, &q);
        assert_eq!(v["numberMatched"], 2);

        let mut r = raw("LINESTRING(121.301 24.9936,121.5654 25.033)");
        r.within = Some("1000".into());
        let q = parse_query("trajectory", &r, &params).unwrap();
        let v = execute(GEOSTREAM_COLLECTION_ID, &st, &q);
        assert_eq!(v["numberMatched"], 2);
    }

    #[test]
    fn empty_and_null_are_cannot_judge_never_zero() {
        let st = stations();
        let params = parameter_names(&st);
        // Kaohsiung aqi series is empty: matched station, cannot_judge.
        let mut r = raw("POINT(120.3014 22.6273)");
        r.parameter_name = Some("aqi".into());
        let q = parse_query("position", &r, &params).unwrap();
        let v = execute(GEOSTREAM_COLLECTION_ID, &st, &q);
        assert_eq!(v["features"][0]["id"], "kaohsiung");
        assert_eq!(v["status"], "cannot_judge");
        assert_eq!(v["observation_count"], 0);
        // Datetime instant hitting the null point only.
        let mut r = raw("POINT(121.5654 25.033)");
        r.datetime = Some("2000".into());
        let q = parse_query("position", &r, &params).unwrap();
        let v = execute(GEOSTREAM_COLLECTION_ID, &st, &q);
        assert_eq!(v["status"], "cannot_judge");
        assert_eq!(
            v["features"][0]["properties"]["parameters"][0]["observations"][0]["value"],
            Value::Null
        );
        // Area with no stations: honest empty cannot_judge.
        let q = parse_query(
            "area",
            &raw("POLYGON((119 21,119.5 21,119.5 21.5,119 21.5,119 21))"),
            &params,
        )
        .unwrap();
        let v = execute(GEOSTREAM_COLLECTION_ID, &st, &q);
        assert_eq!(v["numberMatched"], 0);
        assert_eq!(v["status"], "cannot_judge");
        // Interval + open ends.
        assert_eq!(
            parse_datetime("1000/3000").unwrap(),
            (Some(1000), Some(3000))
        );
        assert_eq!(parse_datetime("../3000").unwrap(), (None, Some(3000)));
        assert!(parse_datetime("3000/1000").is_err());
        assert!(parse_datetime("not-a-time").is_err());
    }

    #[test]
    fn validation_rejects_never_guesses() {
        let st = stations();
        let params = parameter_names(&st);
        assert!(parse_query("position", &RawQuery::default(), &params).is_err());
        assert!(parse_query("position", &raw("POINT(999 25)"), &params).is_err());
        assert!(parse_query("radius", &raw("POINT(121.5 25)"), &params).is_err());
        let mut r = raw("POINT(121.5 25)");
        r.within = Some("-5".into());
        assert!(parse_query("radius", &r, &params).is_err());
        r.within = Some("5".into());
        r.within_units = Some("mi".into());
        assert!(parse_query("radius", &r, &params).is_err());
        let mut r = raw("POINT(121.5 25)");
        r.parameter_name = Some("nope".into());
        let err = parse_query("position", &r, &params).unwrap_err();
        assert_eq!(err.code, "unknown_parameter_name");
        let mut r = raw("POINT(121.5 25)");
        r.crs = Some("EPSG:4326".into());
        assert_eq!(
            parse_query("position", &r, &params).unwrap_err().code,
            "unsupported_crs"
        );
        let mut r = raw("POINT(121.5 25)");
        r.format = Some("CoverageJSON".into());
        assert_eq!(
            parse_query("position", &r, &params).unwrap_err().code,
            "unsupported_format"
        );
        let r = RawQuery {
            bbox: Some("121,24,0,122,26,100".into()),
            ..Default::default()
        };
        assert_eq!(
            parse_query("cube", &r, &params).unwrap_err().code,
            "vertical_cannot_judge"
        );
        assert!(parse_query("trajectory", &raw("LINESTRING(121.5 25)"), &params).is_err());
    }

    #[test]
    fn collection_metadata_lists_five_queries() {
        let st = stations();
        let v = collection_json(GEOSTREAM_COLLECTION_ID, &st);
        assert_eq!(v["station_count"], 4);
        assert_eq!(v["stations_with_known_position"], 3);
        assert!(v["parameter_names"].get("aqi").is_some());
        for kind in QUERY_TYPES {
            assert!(v["data_queries"].get(kind).is_some(), "missing {kind}");
        }
        assert_eq!(v["conformance_claimed"], false);
        assert_eq!(v["certification"], "not_certified");
        let empty = collection_json(GEOSTREAM_COLLECTION_ID, &[]);
        assert_eq!(empty["extent"]["spatial"]["status"], "cannot_judge");
        assert_eq!(empty["extent"]["temporal"]["status"], "cannot_judge");
    }
}
