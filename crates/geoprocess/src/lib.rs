//! GeoProcess: spatial analysis for Taiwan GeoSecure.
//! 空間分析：交集、緩衝區、空間篩選、點在多邊形內、可重現處理紀錄。
//! Creator: HHHuang. License: MIT.
//!
//! Honest limits (never fake): coordinates are lon,lat degrees and the
//! CRS must be stated explicitly (CRS84 or EPSG:4326, input order
//! lon,lat); polygon intersection/buffer require a convex clip/target
//! polygon without holes — anything else is an explicit error, not a
//! silently wrong result. Distances/areas use a local equirectangular
//! approximation documented in every process record. This is not an
//! OGC API Processes implementation and claims no conformance.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;

pub const ALGORITHM_VERSION: &str = "geoprocess-0.3.0";
pub const DEFAULT_HISTORY_CAPACITY: usize = 500;
const EARTH_RADIUS_M: f64 = 6_371_008.8;
const EPS: f64 = 1e-12;

/// Longitude, latitude in degrees (CRS84 axis order).
pub type Coord = [f64; 2];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Polygon {
    pub exterior: Vec<Coord>,
    #[serde(default)]
    pub holes: Vec<Vec<Coord>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedPoint {
    pub id: String,
    pub coord: Coord,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Location {
    Inside,
    Outside,
    Boundary,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessError {
    pub code: &'static str,
    pub message_zh: String,
    pub message_en: String,
}

impl ProcessError {
    fn new(code: &'static str, zh: &str, en: &str) -> Self {
        Self {
            code,
            message_zh: zh.into(),
            message_en: en.into(),
        }
    }
}

impl std::fmt::Display for ProcessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message_en)
    }
}
impl std::error::Error for ProcessError {}

type Result<T> = std::result::Result<T, ProcessError>;

/// CRS must be explicit — never silently assumed. Input order is
/// always lon,lat; EPSG:4326 is accepted only with that stated order
/// (its official axis order is lat,lon, so callers must not swap).
pub fn validate_crs(crs: Option<&str>) -> Result<String> {
    match crs.map(str::trim) {
        Some("CRS84") => Ok("CRS84".into()),
        Some("EPSG:4326") => Ok("EPSG:4326".into()),
        Some(_) => Err(ProcessError::new(
            "unsupported_crs",
            "不支援的 CRS；目前僅接受 CRS84 或 EPSG:4326（輸入順序 lon,lat）",
            "Unsupported CRS; only CRS84 or EPSG:4326 (input order lon,lat) are accepted",
        )),
        None => Err(ProcessError::new(
            "crs_required",
            "必須明示 CRS（CRS84 或 EPSG:4326），不臆測座標系統",
            "CRS is required (CRS84 or EPSG:4326); coordinate systems are never assumed",
        )),
    }
}

pub fn validate_coord(c: Coord) -> Result<Coord> {
    if c[0].is_finite()
        && c[1].is_finite()
        && (-180.0..=180.0).contains(&c[0])
        && (-90.0..=90.0).contains(&c[1])
    {
        Ok(c)
    } else {
        Err(ProcessError::new(
            "invalid_coordinate",
            "座標無效：lon 須在 -180..180、lat 須在 -90..90 且為有限值",
            "Invalid coordinate: lon must be -180..180, lat -90..90, both finite",
        ))
    }
}

/// Normalize a ring: validate, drop a duplicated closing point, require
/// at least 3 distinct vertices. Returned ring is open (not closed).
fn normalize_ring(ring: &[Coord]) -> Result<Vec<Coord>> {
    let mut pts: Vec<Coord> = ring
        .iter()
        .map(|c| validate_coord(*c))
        .collect::<Result<_>>()?;
    if pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    pts.dedup();
    if pts.len() < 3 {
        return Err(ProcessError::new(
            "invalid_polygon",
            "多邊形環至少需要 3 個不同頂點",
            "A polygon ring needs at least 3 distinct vertices",
        ));
    }
    Ok(pts)
}

fn signed_area_deg2(ring: &[Coord]) -> f64 {
    let mut sum = 0.0;
    for i in 0..ring.len() {
        let a = ring[i];
        let b = ring[(i + 1) % ring.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum / 2.0
}

/// Exterior CCW, holes CW (GeoJSON right-hand rule), rings closed.
pub fn normalize_polygon(p: &Polygon) -> Result<Polygon> {
    let mut exterior = normalize_ring(&p.exterior)?;
    if signed_area_deg2(&exterior) < 0.0 {
        exterior.reverse();
    }
    let mut holes = Vec::new();
    for hole in &p.holes {
        let mut h = normalize_ring(hole)?;
        if signed_area_deg2(&h) > 0.0 {
            h.reverse();
        }
        holes.push(close_ring(h));
    }
    Ok(Polygon {
        exterior: close_ring(exterior),
        holes,
    })
}

fn close_ring(mut ring: Vec<Coord>) -> Vec<Coord> {
    if let Some(first) = ring.first().copied() {
        ring.push(first);
    }
    ring
}

fn open_ring(ring: &[Coord]) -> Vec<Coord> {
    let mut pts = ring.to_vec();
    if pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    pts
}

fn on_segment(p: Coord, a: Coord, b: Coord) -> bool {
    let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    if cross.abs() > 1e-9 {
        return false;
    }
    let dot = (p[0] - a[0]) * (p[0] - b[0]) + (p[1] - a[1]) * (p[1] - b[1]);
    dot <= EPS
}

fn ring_location(point: Coord, ring: &[Coord]) -> Location {
    let pts = open_ring(ring);
    let mut inside = false;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        if on_segment(point, a, b) {
            return Location::Boundary;
        }
        if (a[1] > point[1]) != (b[1] > point[1]) {
            let x = a[0] + (point[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            if point[0] < x {
                inside = !inside;
            }
        }
    }
    if inside {
        Location::Inside
    } else {
        Location::Outside
    }
}

pub fn point_in_polygon(point: Coord, polygon: &Polygon) -> Result<Location> {
    validate_coord(point)?;
    let poly = normalize_polygon(polygon)?;
    match ring_location(point, &poly.exterior) {
        Location::Inside => {
            for hole in &poly.holes {
                match ring_location(point, hole) {
                    Location::Inside => return Ok(Location::Outside),
                    Location::Boundary => return Ok(Location::Boundary),
                    Location::Outside => {}
                }
            }
            Ok(Location::Inside)
        }
        other => Ok(other),
    }
}

fn is_convex(ring: &[Coord]) -> bool {
    let pts = open_ring(ring);
    if pts.len() < 3 {
        return false;
    }
    let mut sign = 0.0f64;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        let c = pts[(i + 2) % pts.len()];
        let cross = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        if cross.abs() <= EPS {
            continue;
        }
        if sign == 0.0 {
            sign = cross;
        } else if cross.signum() != sign.signum() {
            return false;
        }
    }
    true
}

fn require_convex_no_holes(p: &Polygon, role_zh: &str, role_en: &str) -> Result<Polygon> {
    let poly = normalize_polygon(p)?;
    if !poly.holes.is_empty() || !is_convex(&poly.exterior) {
        return Err(ProcessError::new(
            "unsupported_geometry",
            &format!("{role_zh}必須為無洞凸多邊形；非凸或有洞幾何目前標示無法判讀，不產生可能錯誤的結果"),
            &format!("The {role_en} must be a convex polygon without holes; non-convex or holed geometry is cannot_judge for now, never a possibly-wrong result"),
        ));
    }
    Ok(poly)
}

/// Polygon intersection (Sutherland–Hodgman). The clip polygon must be
/// convex without holes; the subject must have no holes. Empty result
/// is `None` (disjoint), never a fabricated geometry.
pub fn intersection(subject: &Polygon, clip: &Polygon) -> Result<Option<Polygon>> {
    let subject = normalize_polygon(subject)?;
    if !subject.holes.is_empty() {
        return Err(ProcessError::new(
            "unsupported_geometry",
            "交集主體多邊形有洞，目前標示無法判讀",
            "Subject polygon has holes; intersection is cannot_judge for now",
        ));
    }
    let clip = require_convex_no_holes(clip, "裁切多邊形", "clip polygon")?;
    let clip_pts = open_ring(&clip.exterior); // CCW
    let mut output = open_ring(&subject.exterior);
    for i in 0..clip_pts.len() {
        if output.is_empty() {
            break;
        }
        let a = clip_pts[i];
        let b = clip_pts[(i + 1) % clip_pts.len()];
        let inside =
            |p: Coord| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= -EPS;
        let intersect = |p: Coord, q: Coord| -> Coord {
            let d1 = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            let d2 = (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
            let t = if (d1 - d2).abs() <= EPS {
                0.0
            } else {
                d1 / (d1 - d2)
            };
            [p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]
        };
        let input = output.clone();
        output = Vec::new();
        for j in 0..input.len() {
            let cur = input[j];
            let prev = input[(j + input.len() - 1) % input.len()];
            match (inside(prev), inside(cur)) {
                (true, true) => output.push(cur),
                (true, false) => output.push(intersect(prev, cur)),
                (false, true) => {
                    output.push(intersect(prev, cur));
                    output.push(cur);
                }
                (false, false) => {}
            }
        }
    }
    output.dedup();
    if output.len() < 3 || signed_area_deg2(&output).abs() <= EPS {
        return Ok(None);
    }
    Ok(Some(normalize_polygon(&Polygon {
        exterior: output,
        holes: vec![],
    })?))
}

/// Approximate area in m² (local equirectangular scaling at centroid
/// latitude; holes subtracted). Documented approximation, not geodesic.
pub fn polygon_area_m2(polygon: &Polygon) -> Result<f64> {
    let poly = normalize_polygon(polygon)?;
    let ring_area = |ring: &[Coord]| -> f64 {
        let pts = open_ring(ring);
        let lat0 = pts.iter().map(|c| c[1]).sum::<f64>() / pts.len() as f64;
        let kx = EARTH_RADIUS_M * lat0.to_radians().cos() * std::f64::consts::PI / 180.0;
        let ky = EARTH_RADIUS_M * std::f64::consts::PI / 180.0;
        let mut sum = 0.0;
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            sum += (a[0] * kx) * (b[1] * ky) - (b[0] * kx) * (a[1] * ky);
        }
        (sum / 2.0).abs()
    };
    let mut area = ring_area(&poly.exterior);
    for hole in &poly.holes {
        area -= ring_area(hole);
    }
    Ok(area.max(0.0))
}

pub fn haversine_m(a: Coord, b: Coord) -> f64 {
    let (lat1, lat2) = (a[1].to_radians(), b[1].to_radians());
    let dlat = (b[1] - a[1]).to_radians();
    let dlon = (b[0] - a[0]).to_radians();
    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.sqrt().min(1.0).asin()
}

fn validate_distance(distance_m: f64) -> Result<f64> {
    if distance_m.is_finite() && distance_m > 0.0 && distance_m <= 1_000_000.0 {
        Ok(distance_m)
    } else {
        Err(ProcessError::new(
            "invalid_distance",
            "距離須為有限正值且不超過 1,000,000 公尺",
            "Distance must be finite, positive, and at most 1,000,000 m",
        ))
    }
}

/// Point buffer as a regular polygon approximation (segments 8–128).
pub fn buffer_point(center: Coord, distance_m: f64, segments: usize) -> Result<Polygon> {
    validate_coord(center)?;
    validate_distance(distance_m)?;
    if !(8..=128).contains(&segments) {
        return Err(ProcessError::new(
            "invalid_segments",
            "緩衝區邊數須在 8..128",
            "Buffer segments must be within 8..128",
        ));
    }
    let dlat = distance_m / EARTH_RADIUS_M * 180.0 / std::f64::consts::PI;
    let cos_lat = center[1].to_radians().cos();
    if cos_lat.abs() < 1e-6 {
        return Err(ProcessError::new(
            "unsupported_geometry",
            "極區點緩衝目前無法判讀",
            "Point buffer near the poles is cannot_judge for now",
        ));
    }
    let dlon = dlat / cos_lat;
    let mut ring = Vec::with_capacity(segments);
    for i in 0..segments {
        let theta = 2.0 * std::f64::consts::PI * i as f64 / segments as f64;
        ring.push(validate_coord([
            center[0] + dlon * theta.cos(),
            center[1] + dlat * theta.sin(),
        ])?);
    }
    normalize_polygon(&Polygon {
        exterior: ring,
        holes: vec![],
    })
}

/// Convex polygon buffer by outward edge offset (miter joins) in a
/// local metric projection around the centroid.
pub fn buffer_polygon(polygon: &Polygon, distance_m: f64) -> Result<Polygon> {
    validate_distance(distance_m)?;
    let poly = require_convex_no_holes(polygon, "緩衝目標多邊形", "buffer target polygon")?;
    let pts = open_ring(&poly.exterior); // CCW
    let centroid = [
        pts.iter().map(|c| c[0]).sum::<f64>() / pts.len() as f64,
        pts.iter().map(|c| c[1]).sum::<f64>() / pts.len() as f64,
    ];
    let kx = EARTH_RADIUS_M * centroid[1].to_radians().cos() * std::f64::consts::PI / 180.0;
    let ky = EARTH_RADIUS_M * std::f64::consts::PI / 180.0;
    if kx.abs() < 1e-6 {
        return Err(ProcessError::new(
            "unsupported_geometry",
            "極區多邊形緩衝目前無法判讀",
            "Polygon buffer near the poles is cannot_judge for now",
        ));
    }
    let local: Vec<[f64; 2]> = pts
        .iter()
        .map(|c| [(c[0] - centroid[0]) * kx, (c[1] - centroid[1]) * ky])
        .collect();
    // Offset each edge outward (right side for CCW), intersect neighbours.
    let n = local.len();
    let mut lines: Vec<([f64; 2], [f64; 2])> = Vec::with_capacity(n); // point, direction
    for i in 0..n {
        let a = local[i];
        let b = local[(i + 1) % n];
        let d = [b[0] - a[0], b[1] - a[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if len <= EPS {
            return Err(ProcessError::new(
                "invalid_polygon",
                "多邊形有零長度邊",
                "Polygon has a zero-length edge",
            ));
        }
        let outward = [d[1] / len, -d[0] / len];
        lines.push((
            [
                a[0] + outward[0] * distance_m,
                a[1] + outward[1] * distance_m,
            ],
            [d[0] / len, d[1] / len],
        ));
    }
    let mut ring = Vec::with_capacity(n);
    for i in 0..n {
        let (p1, d1) = lines[(i + n - 1) % n];
        let (p2, d2) = lines[i];
        let denom = d1[0] * d2[1] - d1[1] * d2[0];
        if denom.abs() <= EPS {
            return Err(ProcessError::new(
                "unsupported_geometry",
                "緩衝區偏移線平行，無法判讀",
                "Buffer offset lines are parallel; cannot_judge",
            ));
        }
        let t = ((p2[0] - p1[0]) * d2[1] - (p2[1] - p1[1]) * d2[0]) / denom;
        let x = p1[0] + t * d1[0];
        let y = p1[1] + t * d1[1];
        ring.push(validate_coord([
            centroid[0] + x / kx,
            centroid[1] + y / ky,
        ])?);
    }
    normalize_polygon(&Polygon {
        exterior: ring,
        holes: vec![],
    })
}

fn validate_points(points: &[NamedPoint]) -> Result<()> {
    if points.len() > 10_000 {
        return Err(ProcessError::new(
            "too_many_points",
            "單次空間篩選最多 10,000 點",
            "Spatial filtering accepts at most 10,000 points per request",
        ));
    }
    for p in points {
        validate_coord(p.coord)?;
        if p.id.trim().is_empty() {
            return Err(ProcessError::new(
                "invalid_point",
                "每個點都必須有非空 id",
                "Every point needs a non-empty id",
            ));
        }
    }
    Ok(())
}

pub fn filter_in_polygon(points: &[NamedPoint], polygon: &Polygon) -> Result<Vec<NamedPoint>> {
    validate_points(points)?;
    let mut out = Vec::new();
    for p in points {
        if point_in_polygon(p.coord, polygon)? != Location::Outside {
            out.push(p.clone());
        }
    }
    Ok(out)
}

/// bbox = [min_lon, min_lat, max_lon, max_lat], inclusive.
pub fn filter_in_bbox(points: &[NamedPoint], bbox: [f64; 4]) -> Result<Vec<NamedPoint>> {
    validate_points(points)?;
    validate_coord([bbox[0], bbox[1]])?;
    validate_coord([bbox[2], bbox[3]])?;
    if bbox[0] > bbox[2] || bbox[1] > bbox[3] {
        return Err(ProcessError::new(
            "invalid_bbox",
            "bbox 須為 minLon,minLat,maxLon,maxLat 且 min 不大於 max",
            "bbox must be minLon,minLat,maxLon,maxLat with min <= max",
        ));
    }
    Ok(points
        .iter()
        .filter(|p| {
            p.coord[0] >= bbox[0]
                && p.coord[0] <= bbox[2]
                && p.coord[1] >= bbox[1]
                && p.coord[1] <= bbox[3]
        })
        .cloned()
        .collect())
}

pub fn filter_within_radius(
    points: &[NamedPoint],
    center: Coord,
    radius_m: f64,
) -> Result<Vec<NamedPoint>> {
    validate_points(points)?;
    validate_coord(center)?;
    validate_distance(radius_m)?;
    Ok(points
        .iter()
        .filter(|p| haversine_m(center, p.coord) <= radius_m)
        .cloned()
        .collect())
}

/// Reproducible processing metadata. `record_id` hashes operation +
/// algorithm version + CRS + canonical input/parameters, so the same
/// request always yields the same id regardless of execution time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessRecord {
    pub record_id: String,
    pub operation: String,
    pub algorithm_version: String,
    pub crs: String,
    pub input_order: String,
    pub input_sha256: String,
    pub output_sha256: String,
    pub parameters: Value,
    pub executed_at_unix: i64,
    pub limitations_zh: String,
    pub limitations_en: String,
}

pub fn make_record(
    operation: &str,
    crs: &str,
    input: &Value,
    output: &Value,
    parameters: Value,
    executed_at_unix: i64,
) -> ProcessRecord {
    let input_canonical = serde_json::to_string(input).unwrap_or_default();
    let output_canonical = serde_json::to_string(output).unwrap_or_default();
    let input_sha256 = geotrust::sha256_hex(input_canonical.as_bytes());
    let output_sha256 = geotrust::sha256_hex(output_canonical.as_bytes());
    let id_canonical = format!(
        "{operation}\n{ALGORITHM_VERSION}\n{crs}\n{input_sha256}\n{}",
        serde_json::to_string(&parameters).unwrap_or_default()
    );
    ProcessRecord {
        record_id: geotrust::sha256_hex(id_canonical.as_bytes()),
        operation: operation.into(),
        algorithm_version: ALGORITHM_VERSION.into(),
        crs: crs.into(),
        input_order: "lon,lat".into(),
        input_sha256,
        output_sha256,
        parameters,
        executed_at_unix,
        limitations_zh: "距離/面積為本地等距圓柱近似；交集與多邊形緩衝僅支援無洞凸多邊形（裁切/目標）；非 OGC API Processes 實作，不宣稱符合性。".into(),
        limitations_en: "Distances/areas use a local equirectangular approximation; intersection and polygon buffer support convex hole-free clip/target polygons only; not an OGC API Processes implementation, no conformance claimed.".into(),
    }
}

/// Bounded in-memory processing history (restart resets; documented).
#[derive(Debug)]
pub struct ProcessHistory {
    capacity: usize,
    entries: VecDeque<ProcessRecord>,
}

impl Default for ProcessHistory {
    fn default() -> Self {
        Self::new(DEFAULT_HISTORY_CAPACITY)
    }
}

impl ProcessHistory {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            entries: VecDeque::new(),
        }
    }
    pub fn push(&mut self, record: ProcessRecord) {
        if self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(record);
    }
    pub fn recent(&self, limit: usize) -> Vec<ProcessRecord> {
        self.entries.iter().rev().take(limit).cloned().collect()
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn square(min: f64, max: f64) -> Polygon {
        Polygon {
            exterior: vec![[min, min], [max, min], [max, max], [min, max]],
            holes: vec![],
        }
    }

    #[test]
    fn crs_must_be_explicit() {
        assert!(validate_crs(None).is_err());
        assert!(validate_crs(Some("TWD97")).is_err());
        assert_eq!(validate_crs(Some("CRS84")).unwrap(), "CRS84");
    }

    #[test]
    fn point_in_polygon_inside_outside_boundary_hole() {
        let mut p = square(0.0, 10.0);
        assert_eq!(point_in_polygon([5.0, 5.0], &p).unwrap(), Location::Inside);
        assert_eq!(
            point_in_polygon([15.0, 5.0], &p).unwrap(),
            Location::Outside
        );
        assert_eq!(
            point_in_polygon([0.0, 5.0], &p).unwrap(),
            Location::Boundary
        );
        p.holes = vec![vec![[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0]]];
        assert_eq!(point_in_polygon([5.0, 5.0], &p).unwrap(), Location::Outside);
        assert_eq!(point_in_polygon([2.0, 5.0], &p).unwrap(), Location::Inside);
    }

    #[test]
    fn intersection_overlap_disjoint_and_nonconvex_clip() {
        let a = square(0.0, 10.0);
        let b = square(5.0, 15.0);
        let hit = intersection(&a, &b).unwrap().expect("overlap");
        let area = polygon_area_m2(&hit).unwrap();
        let quarter = polygon_area_m2(&square(5.0, 10.0)).unwrap();
        assert!((area - quarter).abs() / quarter < 0.01);
        assert!(intersection(&a, &square(20.0, 30.0)).unwrap().is_none());
        let nonconvex = Polygon {
            exterior: vec![
                [0.0, 0.0],
                [10.0, 0.0],
                [10.0, 10.0],
                [5.0, 5.0],
                [0.0, 10.0],
            ],
            holes: vec![],
        };
        assert_eq!(
            intersection(&a, &nonconvex).unwrap_err().code,
            "unsupported_geometry"
        );
    }

    #[test]
    fn buffers_expand_and_contain() {
        let buf = buffer_point([121.5, 25.0], 1000.0, 32).unwrap();
        assert_eq!(
            point_in_polygon([121.5, 25.0], &buf).unwrap(),
            Location::Inside
        );
        let area = polygon_area_m2(&buf).unwrap();
        let circle = std::f64::consts::PI * 1000.0 * 1000.0;
        assert!((area - circle).abs() / circle < 0.05);
        let small = Polygon {
            exterior: vec![
                [121.0, 25.0],
                [121.01, 25.0],
                [121.01, 25.01],
                [121.0, 25.01],
            ],
            holes: vec![],
        };
        let grown = buffer_polygon(&small, 500.0).unwrap();
        assert!(polygon_area_m2(&grown).unwrap() > polygon_area_m2(&small).unwrap());
        assert_eq!(
            point_in_polygon([121.005, 25.005], &grown).unwrap(),
            Location::Inside
        );
    }

    #[test]
    fn spatial_filters() {
        let pts = vec![
            NamedPoint {
                id: "a".into(),
                coord: [121.5, 25.0],
            },
            NamedPoint {
                id: "b".into(),
                coord: [120.3, 22.6],
            },
        ];
        assert_eq!(
            filter_in_bbox(&pts, [121.0, 24.0, 122.0, 26.0])
                .unwrap()
                .len(),
            1
        );
        let poly = Polygon {
            exterior: vec![[121.0, 24.0], [122.0, 24.0], [122.0, 26.0], [121.0, 26.0]],
            holes: vec![],
        };
        assert_eq!(filter_in_polygon(&pts, &poly).unwrap()[0].id, "a");
        assert_eq!(
            filter_within_radius(&pts, [121.5, 25.0], 1000.0)
                .unwrap()
                .len(),
            1
        );
        assert!(filter_in_bbox(&pts, [122.0, 24.0, 121.0, 26.0]).is_err());
    }

    #[test]
    fn record_id_reproducible_and_history_bounded() {
        let input = json!({"point": [121.5, 25.0]});
        let output = json!({"location": "inside"});
        let r1 = make_record("point_in_polygon", "CRS84", &input, &output, json!({}), 100);
        let r2 = make_record("point_in_polygon", "CRS84", &input, &output, json!({}), 999);
        assert_eq!(r1.record_id, r2.record_id);
        assert_ne!(r1.executed_at_unix, r2.executed_at_unix);
        let mut h = ProcessHistory::new(2);
        h.push(r1.clone());
        h.push(r2);
        h.push(r1);
        assert_eq!(h.len(), 2);
        assert_eq!(h.recent(1).len(), 1);
    }
}
