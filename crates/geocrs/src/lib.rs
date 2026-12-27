//! GeoCRS: coordinate reference system identification, EPSG metadata
//! and axis-order validation, and TWD97 / WGS 84 transformation.
//! 座標參考系統識別、EPSG metadata 與軸序驗證、TWD97／WGS 84 轉換。
//! Creator: HHHuang. License: MIT.
//!
//! Supported CRS (registry — anything else is `cannot_judge`, never
//! guessed): EPSG:3826 (TWD97 / TM2 zone 121, projected, metres,
//! easting/northing), EPSG:4326 (WGS 84 geographic, authority axis
//! order latitude/longitude), CRS84 (WGS 84 geographic, axis order
//! longitude/latitude). Bare names such as "TWD97" or "WGS84" are
//! ambiguous (projected vs geographic, axis order) and are refused.
//!
//! Accuracy (documented, not overstated): the Transverse Mercator
//! series (EPSG Guidance Note 7-2 formulas, GRS 1980 ellipsoid) is
//! accurate to well under 1 mm inside the EPSG:3826 area of use.
//! The TWD97 <-> WGS 84 datum step is the EPSG null transformation
//! (EPSG:3830, stated accuracy 1 m): TWD97 and WGS 84 coordinates are
//! treated as identical, with no epoch/plate-motion or local
//! distortion model. Overall results are therefore ~1 m class —
//! suitable for GIS display/analysis, NOT for cadastral or
//! centimetre-level surveying. 無法判讀 != 安全.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const ALGORITHM_VERSION: &str = "geocrs-0.4.0";
pub const MAX_COORDINATES: usize = 1000;

// EPSG:3826 projection parameters (EPSG dataset, TWD97 / TM2 zone 121).
const GRS80_A: f64 = 6_378_137.0;
const GRS80_INV_F: f64 = 298.257222101;
const WGS84_INV_F: f64 = 298.257223563;
const CENTRAL_MERIDIAN_DEG: f64 = 121.0;
const SCALE_FACTOR: f64 = 0.9999;
const FALSE_EASTING_M: f64 = 250_000.0;
const FALSE_NORTHING_M: f64 = 0.0;
/// EPSG:3826 area of use bbox [min_lon, min_lat, max_lon, max_lat].
const AREA_3826: [f64; 4] = [119.99, 20.41, 122.06, 26.72];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrsId {
    Epsg3826,
    Epsg4326,
    Crs84,
}

impl CrsId {
    pub fn canonical(self) -> &'static str {
        match self {
            CrsId::Epsg3826 => "EPSG:3826",
            CrsId::Epsg4326 => "EPSG:4326",
            CrsId::Crs84 => "CRS84",
        }
    }
    pub fn is_projected(self) -> bool {
        matches!(self, CrsId::Epsg3826)
    }
    /// Authority axis order: EPSG:4326 is lat,lon (the classic trap);
    /// CRS84 is lon,lat; EPSG:3826 is easting,northing.
    pub fn authority_axis_order(self) -> AxisOrder {
        match self {
            CrsId::Epsg3826 => AxisOrder::EastingNorthing,
            CrsId::Epsg4326 => AxisOrder::LatLon,
            CrsId::Crs84 => AxisOrder::LonLat,
        }
    }
    pub fn all() -> [CrsId; 3] {
        [CrsId::Epsg3826, CrsId::Epsg4326, CrsId::Crs84]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AxisOrder {
    LonLat,
    LatLon,
    EastingNorthing,
    NorthingEasting,
}

impl AxisOrder {
    pub fn as_str(self) -> &'static str {
        match self {
            AxisOrder::LonLat => "lon_lat",
            AxisOrder::LatLon => "lat_lon",
            AxisOrder::EastingNorthing => "easting_northing",
            AxisOrder::NorthingEasting => "northing_easting",
        }
    }
    pub fn axes(self) -> [&'static str; 2] {
        match self {
            AxisOrder::LonLat => ["longitude", "latitude"],
            AxisOrder::LatLon => ["latitude", "longitude"],
            AxisOrder::EastingNorthing => ["easting", "northing"],
            AxisOrder::NorthingEasting => ["northing", "easting"],
        }
    }
    fn parse(raw: &str) -> Option<AxisOrder> {
        match normalize_token(raw).as_str() {
            "lon_lat" | "longitude_latitude" | "lonlat" => Some(AxisOrder::LonLat),
            "lat_lon" | "latitude_longitude" | "latlon" => Some(AxisOrder::LatLon),
            "easting_northing" | "en" | "xy" => Some(AxisOrder::EastingNorthing),
            "northing_easting" | "ne" | "yx" => Some(AxisOrder::NorthingEasting),
            _ => None,
        }
    }
    fn fits(self, crs: CrsId) -> bool {
        if crs.is_projected() {
            matches!(
                self,
                AxisOrder::EastingNorthing | AxisOrder::NorthingEasting
            )
        } else {
            matches!(self, AxisOrder::LonLat | AxisOrder::LatLon)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrsError {
    pub code: &'static str,
    /// "cannot_judge" (unknown/ambiguous CRS — never guessed) or
    /// "invalid_request" (known CRS, bad coordinate/axis order).
    pub status: &'static str,
    pub message_zh: String,
    pub message_en: String,
}

impl CrsError {
    fn cannot_judge(code: &'static str, zh: &str, en: &str) -> Self {
        Self {
            code,
            status: "cannot_judge",
            message_zh: zh.into(),
            message_en: en.into(),
        }
    }
    fn invalid(code: &'static str, zh: &str, en: &str) -> Self {
        Self {
            code,
            status: "invalid_request",
            message_zh: zh.into(),
            message_en: en.into(),
        }
    }
}

impl std::fmt::Display for CrsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message_en)
    }
}
impl std::error::Error for CrsError {}

type Result<T> = std::result::Result<T, CrsError>;

fn normalize_token(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .replace(['-', ' ', ','], "_")
}

/// Identify a CRS from an explicit identifier. Accepted forms per CRS:
/// short code (`EPSG:3826`), OGC URN, OGC URL, and the registered
/// name. Missing, ambiguous ("TWD97", "WGS84") or unsupported
/// identifiers are `cannot_judge` — a coordinate system is never
/// assumed from coordinate values.
pub fn identify_id(identifier: Option<&str>) -> Result<CrsId> {
    let raw = match identifier.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => s,
        None => {
            return Err(CrsError::cannot_judge(
                "crs_required",
                "必須明示 CRS 識別碼（EPSG:3826、EPSG:4326 或 CRS84），不臆測座標系統",
                "CRS identifier is required (EPSG:3826, EPSG:4326 or CRS84); coordinate systems are never assumed",
            ))
        }
    };
    let lower = raw.to_ascii_lowercase();
    match lower.as_str() {
        "epsg:3826"
        | "urn:ogc:def:crs:epsg::3826"
        | "urn:ogc:def:crs:epsg:0:3826"
        | "http://www.opengis.net/def/crs/epsg/0/3826"
        | "https://www.opengis.net/def/crs/epsg/0/3826"
        | "twd97 / tm2 zone 121"
        | "twd97/tm2 zone 121" => Ok(CrsId::Epsg3826),
        "epsg:4326"
        | "urn:ogc:def:crs:epsg::4326"
        | "urn:ogc:def:crs:epsg:0:4326"
        | "http://www.opengis.net/def/crs/epsg/0/4326"
        | "https://www.opengis.net/def/crs/epsg/0/4326"
        | "wgs 84 (epsg:4326)" => Ok(CrsId::Epsg4326),
        "crs84"
        | "crs:84"
        | "ogc:crs84"
        | "urn:ogc:def:crs:ogc:1.3:crs84"
        | "http://www.opengis.net/def/crs/ogc/1.3/crs84"
        | "https://www.opengis.net/def/crs/ogc/1.3/crs84" => Ok(CrsId::Crs84),
        "twd97" | "twd 97" | "taiwan datum 1997" | "twd97 / tm2" => {
            Err(CrsError::cannot_judge(
                "ambiguous_crs",
                "「TWD97」不明確：可能是地理座標 EPSG:3824 或投影座標 EPSG:3826（zone 121）／EPSG:3825（zone 119），請明示 EPSG 代碼",
                "\"TWD97\" is ambiguous: geographic EPSG:3824 or projected EPSG:3826 (zone 121) / EPSG:3825 (zone 119); state the EPSG code",
            ))
        }
        "wgs84" | "wgs 84" | "wgs-84" => Err(CrsError::cannot_judge(
            "ambiguous_crs",
            "「WGS84」軸序不明確：EPSG:4326 為 lat,lon、CRS84 為 lon,lat，請明示識別碼",
            "\"WGS84\" axis order is ambiguous: EPSG:4326 is lat,lon, CRS84 is lon,lat; state the identifier",
        )),
        "epsg:3825" | "urn:ogc:def:crs:epsg::3825" => Err(CrsError::cannot_judge(
            "unsupported_crs",
            "EPSG:3825（TWD97 / TM2 zone 119，澎湖／金門／馬祖）尚未支援，不以 zone 121 代替計算",
            "EPSG:3825 (TWD97 / TM2 zone 119, Penghu/Kinmen/Matsu) is not supported yet; zone 121 is never substituted",
        )),
        _ => Err(CrsError::cannot_judge(
            "unknown_crs",
            "未知或不支援的 CRS 識別碼；僅支援 EPSG:3826、EPSG:4326、CRS84，不臆測座標系統",
            "Unknown or unsupported CRS identifier; only EPSG:3826, EPSG:4326 and CRS84 are supported, and coordinate systems are never assumed",
        )),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Ellipsoid {
    pub name: &'static str,
    pub semi_major_axis_m: f64,
    pub inverse_flattening: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Projection {
    pub method: &'static str,
    pub latitude_of_origin_deg: f64,
    pub central_meridian_deg: f64,
    pub scale_factor: f64,
    pub false_easting_m: f64,
    pub false_northing_m: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CrsMetadata {
    pub identifier: &'static str,
    pub aliases: Vec<&'static str>,
    pub name_en: &'static str,
    pub name_zh: &'static str,
    /// "projected" or "geographic_2d"
    pub kind: &'static str,
    pub datum_en: &'static str,
    pub datum_zh: &'static str,
    pub ellipsoid: Ellipsoid,
    /// Authority axis order, e.g. ["latitude", "longitude"].
    pub axis_order: [&'static str; 2],
    pub axis_order_code: &'static str,
    pub units: &'static str,
    pub area_of_use_en: &'static str,
    pub area_of_use_zh: &'static str,
    /// [min_lon, min_lat, max_lon, max_lat] where defined.
    pub area_bbox_lon_lat: Option<[f64; 4]>,
    pub projection: Option<Projection>,
    pub accuracy_en: &'static str,
    pub accuracy_zh: &'static str,
}

pub fn metadata(id: CrsId) -> CrsMetadata {
    match id {
        CrsId::Epsg3826 => CrsMetadata {
            identifier: "EPSG:3826",
            aliases: vec![
                "urn:ogc:def:crs:EPSG::3826",
                "http://www.opengis.net/def/crs/EPSG/0/3826",
                "TWD97 / TM2 zone 121",
            ],
            name_en: "TWD97 / TM2 zone 121",
            name_zh: "TWD97 二度分帶 zone 121（臺灣本島）",
            kind: "projected",
            datum_en: "Taiwan Datum 1997",
            datum_zh: "1997 臺灣大地基準（TWD97）",
            ellipsoid: Ellipsoid {
                name: "GRS 1980",
                semi_major_axis_m: GRS80_A,
                inverse_flattening: GRS80_INV_F,
            },
            axis_order: ["easting", "northing"],
            axis_order_code: "easting_northing",
            units: "metre",
            area_of_use_en: "Taiwan, Republic of China - between 120°E and 122°E, onshore and offshore - Taiwan Island",
            area_of_use_zh: "臺灣本島（東經 120°–122°）陸域與近海",
            area_bbox_lon_lat: Some(AREA_3826),
            projection: Some(Projection {
                method: "Transverse Mercator",
                latitude_of_origin_deg: 0.0,
                central_meridian_deg: CENTRAL_MERIDIAN_DEG,
                scale_factor: SCALE_FACTOR,
                false_easting_m: FALSE_EASTING_M,
                false_northing_m: FALSE_NORTHING_M,
            }),
            accuracy_en: "Projection series <1 mm in area of use; TWD97<->WGS 84 datum step is the EPSG null transformation (EPSG:3830, 1 m), so overall ~1 m class, not for cadastral/cm surveying",
            accuracy_zh: "投影級數於適用範圍內誤差 <1 mm；TWD97↔WGS 84 基準轉換為 EPSG 零位移轉換（EPSG:3830，1 m），整體約 1 m 等級，不適用地籍／公分級測量",
        },
        CrsId::Epsg4326 => CrsMetadata {
            identifier: "EPSG:4326",
            aliases: vec![
                "urn:ogc:def:crs:EPSG::4326",
                "http://www.opengis.net/def/crs/EPSG/0/4326",
            ],
            name_en: "WGS 84",
            name_zh: "WGS 84 經緯度（EPSG 軸序 lat,lon）",
            kind: "geographic_2d",
            datum_en: "World Geodetic System 1984",
            datum_zh: "1984 世界大地測量系統（WGS 84）",
            ellipsoid: Ellipsoid {
                name: "WGS 84",
                semi_major_axis_m: GRS80_A,
                inverse_flattening: WGS84_INV_F,
            },
            axis_order: ["latitude", "longitude"],
            axis_order_code: "lat_lon",
            units: "degree",
            area_of_use_en: "World",
            area_of_use_zh: "全球",
            area_bbox_lon_lat: Some([-180.0, -90.0, 180.0, 90.0]),
            projection: None,
            accuracy_en: "Authority axis order is latitude,longitude; use CRS84 for longitude,latitude. TWD97 datum step ~1 m class (EPSG:3830 null transformation)",
            accuracy_zh: "權威軸序為 lat,lon；lon,lat 請用 CRS84。TWD97 基準轉換約 1 m 等級（EPSG:3830 零位移）",
        },
        CrsId::Crs84 => CrsMetadata {
            identifier: "CRS84",
            aliases: vec![
                "OGC:CRS84",
                "urn:ogc:def:crs:OGC:1.3:CRS84",
                "http://www.opengis.net/def/crs/OGC/1.3/CRS84",
            ],
            name_en: "WGS 84 (CRS84, longitude/latitude)",
            name_zh: "WGS 84 經緯度（CRS84 軸序 lon,lat）",
            kind: "geographic_2d",
            datum_en: "World Geodetic System 1984",
            datum_zh: "1984 世界大地測量系統（WGS 84）",
            ellipsoid: Ellipsoid {
                name: "WGS 84",
                semi_major_axis_m: GRS80_A,
                inverse_flattening: WGS84_INV_F,
            },
            axis_order: ["longitude", "latitude"],
            axis_order_code: "lon_lat",
            units: "degree",
            area_of_use_en: "World",
            area_of_use_zh: "全球",
            area_bbox_lon_lat: Some([-180.0, -90.0, 180.0, 90.0]),
            projection: None,
            accuracy_en: "Axis order longitude,latitude (GeoJSON/OGC convention). TWD97 datum step ~1 m class (EPSG:3830 null transformation)",
            accuracy_zh: "軸序 lon,lat（GeoJSON／OGC 慣例）。TWD97 基準轉換約 1 m 等級（EPSG:3830 零位移）",
        },
    }
}

pub fn registry() -> Vec<CrsMetadata> {
    CrsId::all().into_iter().map(metadata).collect()
}

pub fn identify(identifier: Option<&str>) -> Result<CrsMetadata> {
    identify_id(identifier).map(metadata)
}

/// Accuracy statement shared by transform responses and docs.
pub fn accuracy_json() -> Value {
    json!({
        "projection_series": "Transverse Mercator (EPSG Guidance Note 7-2 series, GRS 1980); <1 mm inside EPSG:3826 area of use",
        "datum_transformation": "EPSG:3830 TWD97 to WGS 84 (1): null transformation, stated accuracy 1 m; no epoch/plate-motion or local distortion model",
        "overall_class": "~1 m; suitable for GIS display/analysis, not cadastral or centimetre-level surveying",
        "overall_class_zh": "約 1 m 等級；適用 GIS 顯示／分析，不適用地籍或公分級測量",
        "algorithm_version": ALGORITHM_VERSION,
    })
}

// ---- EPSG metadata validation ----------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ClaimedMetadata {
    pub identifier: Option<String>,
    pub epsg_code: Option<u32>,
    pub name: Option<String>,
    pub datum: Option<String>,
    pub ellipsoid: Option<String>,
    pub axis_order: Option<Vec<String>>,
    pub units: Option<String>,
    pub semi_major_axis_m: Option<f64>,
    pub inverse_flattening: Option<f64>,
    pub central_meridian_deg: Option<f64>,
    pub scale_factor: Option<f64>,
    pub false_easting_m: Option<f64>,
    pub false_northing_m: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Mismatch {
    pub field: &'static str,
    pub expected: Value,
    pub claimed: Value,
    pub message_zh: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidationReport {
    /// "valid" or "invalid" (unknown CRS is an error, cannot_judge).
    pub status: &'static str,
    pub valid: bool,
    pub crs: &'static str,
    pub checked_fields: Vec<&'static str>,
    pub mismatches: Vec<Mismatch>,
    pub warnings: Vec<String>,
    pub metadata: CrsMetadata,
}

fn norm_name(s: &str) -> String {
    s.trim()
        .to_ascii_lowercase()
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn name_matches(claimed: &str, accepted: &[&str]) -> bool {
    let c = norm_name(claimed);
    accepted.iter().any(|a| norm_name(a) == c)
}

fn axis_token(raw: &str) -> Option<&'static str> {
    match normalize_token(raw).as_str() {
        "longitude" | "lon" | "lng" | "long" => Some("longitude"),
        "latitude" | "lat" => Some("latitude"),
        "easting" | "east" | "x" | "e" => Some("easting"),
        "northing" | "north" | "y" | "n" => Some("northing"),
        _ => None,
    }
}

/// Validate claimed EPSG metadata against the registry. Unknown or
/// ambiguous identifiers return `cannot_judge`; known CRS with wrong
/// fields returns a report with `valid: false` and every mismatch.
pub fn validate_metadata(claimed: &ClaimedMetadata) -> Result<ValidationReport> {
    let id = match (&claimed.identifier, claimed.epsg_code) {
        (Some(s), _) => identify_id(Some(s))?,
        (None, Some(code)) => identify_id(Some(&format!("EPSG:{code}")))?,
        (None, None) => identify_id(None)?,
    };
    let meta = metadata(id);
    let mut checked: Vec<&'static str> = vec!["identifier"];
    let mut mismatches: Vec<Mismatch> = Vec::new();
    let mut push = |field: &'static str, expected: Value, claimed_v: Value, zh: &str, en: &str| {
        mismatches.push(Mismatch {
            field,
            expected,
            claimed: claimed_v,
            message_zh: zh.into(),
            message_en: en.into(),
        });
    };

    if let Some(code) = claimed.epsg_code {
        checked.push("epsg_code");
        let expected = match id {
            CrsId::Epsg3826 => Some(3826),
            CrsId::Epsg4326 => Some(4326),
            CrsId::Crs84 => None,
        };
        if expected != Some(code) {
            push(
                "epsg_code",
                json!(expected),
                json!(code),
                "EPSG 代碼與識別碼不一致（CRS84 無 EPSG 代碼）",
                "EPSG code does not match the identifier (CRS84 has no EPSG code)",
            );
        }
    }
    if let Some(name) = &claimed.name {
        checked.push("name");
        let mut accepted = vec![meta.name_en, meta.name_zh];
        accepted.extend(meta.aliases.iter().copied());
        if !name_matches(name, &accepted) {
            push(
                "name",
                json!(meta.name_en),
                json!(name),
                "CRS 名稱與註冊表不一致",
                "CRS name does not match the registry",
            );
        }
    }
    if let Some(datum) = &claimed.datum {
        checked.push("datum");
        let accepted: &[&str] = match id {
            CrsId::Epsg3826 => &["Taiwan Datum 1997", "TWD97", "1997 臺灣大地基準（TWD97）"],
            _ => &["World Geodetic System 1984", "WGS 84", "WGS84"],
        };
        if !name_matches(datum, accepted) {
            push(
                "datum",
                json!(meta.datum_en),
                json!(datum),
                "大地基準與註冊表不一致",
                "Datum does not match the registry",
            );
        }
    }
    if let Some(ell) = &claimed.ellipsoid {
        checked.push("ellipsoid");
        let accepted: &[&str] = match id {
            CrsId::Epsg3826 => &["GRS 1980", "GRS80", "GRS 80"],
            _ => &["WGS 84", "WGS84"],
        };
        if !name_matches(ell, accepted) {
            push(
                "ellipsoid",
                json!(meta.ellipsoid.name),
                json!(ell),
                "橢球體與註冊表不一致",
                "Ellipsoid does not match the registry",
            );
        }
    }
    if let Some(axes) = &claimed.axis_order {
        checked.push("axis_order");
        let normalized: Vec<Option<&str>> = axes.iter().map(|a| axis_token(a)).collect();
        let expected: Vec<Option<&str>> = meta.axis_order.iter().map(|a| Some(*a)).collect();
        if normalized != expected {
            push(
                "axis_order",
                json!(meta.axis_order),
                json!(axes),
                "軸序與權威定義不一致（EPSG:4326 為 lat,lon；CRS84 為 lon,lat；EPSG:3826 為 easting,northing）",
                "Axis order does not match the authority definition (EPSG:4326 lat,lon; CRS84 lon,lat; EPSG:3826 easting,northing)",
            );
        }
    }
    if let Some(units) = &claimed.units {
        checked.push("units");
        let accepted: &[&str] = if id.is_projected() {
            &["metre", "meter", "metres", "meters", "m"]
        } else {
            &["degree", "degrees", "deg", "°"]
        };
        if !name_matches(units, accepted) {
            push(
                "units",
                json!(meta.units),
                json!(units),
                "單位與註冊表不一致",
                "Units do not match the registry",
            );
        }
    }
    let check_num = |field: &'static str,
                         claimed_v: Option<f64>,
                         expected: Option<f64>,
                         tol: f64,
                         mismatches: &mut Vec<Mismatch>,
                         checked: &mut Vec<&'static str>| {
        if let Some(v) = claimed_v {
            checked.push(field);
            let ok = match expected {
                Some(e) => v.is_finite() && (v - e).abs() <= tol,
                None => false,
            };
            if !ok {
                mismatches.push(Mismatch {
                    field,
                    expected: json!(expected),
                    claimed: json!(v),
                    message_zh: "數值與 EPSG 註冊參數不一致（或該 CRS 無此參數）".into(),
                    message_en:
                        "Value does not match the EPSG registry parameter (or parameter does not apply to this CRS)"
                            .into(),
                });
            }
        }
    };
    check_num(
        "semi_major_axis_m",
        claimed.semi_major_axis_m,
        Some(meta.ellipsoid.semi_major_axis_m),
        1e-6,
        &mut mismatches,
        &mut checked,
    );
    check_num(
        "inverse_flattening",
        claimed.inverse_flattening,
        Some(meta.ellipsoid.inverse_flattening),
        1e-6,
        &mut mismatches,
        &mut checked,
    );
    let proj = meta.projection.as_ref();
    check_num(
        "central_meridian_deg",
        claimed.central_meridian_deg,
        proj.map(|p| p.central_meridian_deg),
        1e-9,
        &mut mismatches,
        &mut checked,
    );
    check_num(
        "scale_factor",
        claimed.scale_factor,
        proj.map(|p| p.scale_factor),
        1e-12,
        &mut mismatches,
        &mut checked,
    );
    check_num(
        "false_easting_m",
        claimed.false_easting_m,
        proj.map(|p| p.false_easting_m),
        1e-6,
        &mut mismatches,
        &mut checked,
    );
    check_num(
        "false_northing_m",
        claimed.false_northing_m,
        proj.map(|p| p.false_northing_m),
        1e-6,
        &mut mismatches,
        &mut checked,
    );

    let mut warnings = Vec::new();
    if checked.len() == 1 {
        warnings.push(
            "only the identifier was checked; supply datum/ellipsoid/axis_order/projection fields for a full metadata validation / 僅驗證識別碼；完整驗證請提供 datum/ellipsoid/axis_order/投影參數"
                .to_string(),
        );
    }
    let valid = mismatches.is_empty();
    Ok(ValidationReport {
        status: if valid { "valid" } else { "invalid" },
        valid,
        crs: id.canonical(),
        checked_fields: checked,
        mismatches,
        warnings,
        metadata: meta,
    })
}

// ---- Transverse Mercator (EPSG:3826) ---------------------------------

fn tm_forward(lat_deg: f64, lon_deg: f64) -> [f64; 2] {
    let f = 1.0 / GRS80_INV_F;
    let e2 = f * (2.0 - f);
    let ep2 = e2 / (1.0 - e2);
    let phi = lat_deg.to_radians();
    let dlam = (lon_deg - CENTRAL_MERIDIAN_DEG).to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();
    let tan_phi = phi.tan();
    let n = GRS80_A / (1.0 - e2 * sin_phi * sin_phi).sqrt();
    let t = tan_phi * tan_phi;
    let c = ep2 * cos_phi * cos_phi;
    let a = dlam * cos_phi;
    let m = GRS80_A
        * ((1.0 - e2 / 4.0 - 3.0 * e2.powi(2) / 64.0 - 5.0 * e2.powi(3) / 256.0) * phi
            - (3.0 * e2 / 8.0 + 3.0 * e2.powi(2) / 32.0 + 45.0 * e2.powi(3) / 1024.0)
                * (2.0 * phi).sin()
            + (15.0 * e2.powi(2) / 256.0 + 45.0 * e2.powi(3) / 1024.0) * (4.0 * phi).sin()
            - (35.0 * e2.powi(3) / 3072.0) * (6.0 * phi).sin());
    let x = FALSE_EASTING_M
        + SCALE_FACTOR
            * n
            * (a + (1.0 - t + c) * a.powi(3) / 6.0
                + (5.0 - 18.0 * t + t * t + 72.0 * c - 58.0 * ep2) * a.powi(5) / 120.0);
    let y = FALSE_NORTHING_M
        + SCALE_FACTOR
            * (m + n
                * tan_phi
                * (a * a / 2.0
                    + (5.0 - t + 9.0 * c + 4.0 * c * c) * a.powi(4) / 24.0
                    + (61.0 - 58.0 * t + t * t + 600.0 * c - 330.0 * ep2) * a.powi(6) / 720.0));
    [x, y]
}

fn tm_inverse(easting: f64, northing: f64) -> [f64; 2] {
    // Returns [lon_deg, lat_deg].
    let f = 1.0 / GRS80_INV_F;
    let e2 = f * (2.0 - f);
    let ep2 = e2 / (1.0 - e2);
    let m = (northing - FALSE_NORTHING_M) / SCALE_FACTOR;
    let mu = m / (GRS80_A * (1.0 - e2 / 4.0 - 3.0 * e2.powi(2) / 64.0 - 5.0 * e2.powi(3) / 256.0));
    let e1 = (1.0 - (1.0 - e2).sqrt()) / (1.0 + (1.0 - e2).sqrt());
    let phi1 = mu
        + (3.0 * e1 / 2.0 - 27.0 * e1.powi(3) / 32.0) * (2.0 * mu).sin()
        + (21.0 * e1.powi(2) / 16.0 - 55.0 * e1.powi(4) / 32.0) * (4.0 * mu).sin()
        + (151.0 * e1.powi(3) / 96.0) * (6.0 * mu).sin()
        + (1097.0 * e1.powi(4) / 512.0) * (8.0 * mu).sin();
    let (sin1, cos1) = phi1.sin_cos();
    let tan1 = phi1.tan();
    let c1 = ep2 * cos1 * cos1;
    let t1 = tan1 * tan1;
    let n1 = GRS80_A / (1.0 - e2 * sin1 * sin1).sqrt();
    let r1 = GRS80_A * (1.0 - e2) / (1.0 - e2 * sin1 * sin1).powf(1.5);
    let d = (easting - FALSE_EASTING_M) / (n1 * SCALE_FACTOR);
    let lat = phi1
        - (n1 * tan1 / r1)
            * (d * d / 2.0
                - (5.0 + 3.0 * t1 + 10.0 * c1 - 4.0 * c1 * c1 - 9.0 * ep2) * d.powi(4) / 24.0
                + (61.0 + 90.0 * t1 + 298.0 * c1 + 45.0 * t1 * t1 - 252.0 * ep2 - 3.0 * c1 * c1)
                    * d.powi(6)
                    / 720.0);
    let lon = CENTRAL_MERIDIAN_DEG.to_radians()
        + (d - (1.0 + 2.0 * t1 + c1) * d.powi(3) / 6.0
            + (5.0 - 2.0 * c1 + 28.0 * t1 - 8.0 * c1 * c1 + 8.0 * ep2 + 24.0 * t1 * t1)
                * d.powi(5)
                / 120.0)
            / cos1;
    let mut lon_deg = lon.to_degrees();
    while lon_deg > 180.0 {
        lon_deg -= 360.0;
    }
    while lon_deg < -180.0 {
        lon_deg += 360.0;
    }
    [lon_deg, lat.to_degrees()]
}

// ---- Transform ---------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct TransformWarning {
    pub code: &'static str,
    pub index: usize,
    pub message_zh: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TransformResult {
    pub source_crs: &'static str,
    pub target_crs: &'static str,
    pub input_axis_order: &'static str,
    pub output_axis_order: &'static str,
    /// Coordinates in `output_axis_order`.
    pub coordinates: Vec<[f64; 2]>,
    /// Same coordinates with explicit field names (unambiguous).
    pub named_coordinates: Vec<Value>,
    pub warnings: Vec<TransformWarning>,
    pub accuracy: Value,
    pub algorithm_version: &'static str,
}

fn resolve_axis_order(raw: Option<&str>, crs: CrsId, field: &str) -> Result<AxisOrder> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(crs.authority_axis_order()),
        Some(s) => {
            let order = AxisOrder::parse(s).ok_or_else(|| {
                CrsError::invalid(
                    "invalid_axis_order",
                    "軸序值無效：地理座標用 lon_lat/lat_lon，投影座標用 easting_northing/northing_easting",
                    "Invalid axis order value: use lon_lat/lat_lon for geographic, easting_northing/northing_easting for projected",
                )
            })?;
            if !order.fits(crs) {
                return Err(CrsError::invalid(
                    "axis_order_mismatch",
                    &format!(
                        "{field} 軸序 {} 與 CRS {} 類型不符",
                        order.as_str(),
                        crs.canonical()
                    ),
                    &format!(
                        "{field} axis order {} does not fit CRS {}",
                        order.as_str(),
                        crs.canonical()
                    ),
                ));
            }
            Ok(order)
        }
    }
}

/// Convert one input coordinate to canonical [lon, lat] degrees,
/// validating axis order and ranges. Projected input that looks
/// swapped (northing-sized first value) is refused, not reinterpreted.
fn to_lon_lat(crs: CrsId, coord: [f64; 2], order: AxisOrder) -> Result<[f64; 2]> {
    if !coord[0].is_finite() || !coord[1].is_finite() {
        return Err(CrsError::invalid(
            "invalid_coordinate",
            "座標必須為有限數值",
            "Coordinates must be finite numbers",
        ));
    }
    if crs.is_projected() {
        let (easting, northing) = match order {
            AxisOrder::EastingNorthing => (coord[0], coord[1]),
            AxisOrder::NorthingEasting => (coord[1], coord[0]),
            _ => unreachable!("axis order validated against CRS kind"),
        };
        // Taiwan TM2: easting ~1.4e5..3.7e5, northing ~2.2e6..3.0e6.
        // A northing-sized easting with an easting-sized northing is
        // almost certainly swapped input — refuse rather than guess.
        if easting > 1_000_000.0 && (0.0..=600_000.0).contains(&northing) {
            return Err(CrsError::invalid(
                "axis_order_suspected",
                "座標疑似軸序顛倒：EPSG:3826 應為 easting（約 14–37 萬）,northing（約 220–300 萬）；請確認軸序後以 input_axis_order 明示，不自動交換",
                "Coordinates look axis-swapped: EPSG:3826 expects easting (~140k-370k),northing (~2.2M-3.0M); confirm and state input_axis_order, values are never auto-swapped",
            ));
        }
        if !(-1_000_000.0..=2_000_000.0).contains(&easting)
            || !(-1_000_000.0..=10_000_000.0).contains(&northing)
        {
            return Err(CrsError::invalid(
                "invalid_coordinate",
                "EPSG:3826 座標超出合理範圍（公尺）",
                "EPSG:3826 coordinate outside plausible range (metres)",
            ));
        }
        Ok(tm_inverse(easting, northing))
    } else {
        let (lon, lat) = match order {
            AxisOrder::LonLat => (coord[0], coord[1]),
            AxisOrder::LatLon => (coord[1], coord[0]),
            _ => unreachable!("axis order validated against CRS kind"),
        };
        if !(-180.0..=180.0).contains(&lon) || !(-90.0..=90.0).contains(&lat) {
            return Err(CrsError::invalid(
                "invalid_coordinate",
                "經緯度超出範圍：lon -180..180、lat -90..90；若軸序相反請以 input_axis_order 明示，不自動交換",
                "Lon/lat out of range: lon -180..180, lat -90..90; if axes are swapped state input_axis_order, values are never auto-swapped",
            ));
        }
        Ok([lon, lat])
    }
}

fn from_lon_lat(crs: CrsId, lon_lat: [f64; 2], order: AxisOrder) -> ([f64; 2], Value) {
    if crs.is_projected() {
        let [easting, northing] = tm_forward(lon_lat[1], lon_lat[0]);
        let coord = match order {
            AxisOrder::NorthingEasting => [northing, easting],
            _ => [easting, northing],
        };
        (coord, json!({"easting_m": easting, "northing_m": northing}))
    } else {
        let coord = match order {
            AxisOrder::LatLon => [lon_lat[1], lon_lat[0]],
            _ => lon_lat,
        };
        (
            coord,
            json!({"longitude": lon_lat[0], "latitude": lon_lat[1]}),
        )
    }
}

/// Transform coordinates between supported CRS. Source/target must be
/// explicit identifiers; unknown/ambiguous CRS is `cannot_judge`.
/// Axis orders default to each CRS authority order and may be
/// declared explicitly; they are echoed in the result.
pub fn transform(
    source: Option<&str>,
    target: Option<&str>,
    coordinates: &[[f64; 2]],
    input_axis_order: Option<&str>,
    output_axis_order: Option<&str>,
) -> Result<TransformResult> {
    let source_id = identify_id(source)?;
    let target_id = identify_id(target)?;
    if coordinates.is_empty() || coordinates.len() > MAX_COORDINATES {
        return Err(CrsError::invalid(
            "invalid_coordinates",
            &format!("coordinates 須為 1..={MAX_COORDINATES} 筆"),
            &format!("coordinates must contain 1..={MAX_COORDINATES} entries"),
        ));
    }
    let in_order = resolve_axis_order(input_axis_order, source_id, "input_axis_order")?;
    let out_order = resolve_axis_order(output_axis_order, target_id, "output_axis_order")?;

    let mut out = Vec::with_capacity(coordinates.len());
    let mut named = Vec::with_capacity(coordinates.len());
    let mut warnings = Vec::new();
    let involves_3826 = source_id.is_projected() || target_id.is_projected();
    for (i, coord) in coordinates.iter().enumerate() {
        let lon_lat = to_lon_lat(source_id, *coord, in_order)?;
        if involves_3826 && !(AREA_3826[0]..=AREA_3826[2]).contains(&lon_lat[0])
            || involves_3826 && !(AREA_3826[1]..=AREA_3826[3]).contains(&lon_lat[1])
        {
            warnings.push(TransformWarning {
                code: "out_of_area_of_use",
                index: i,
                message_zh: "座標位於 EPSG:3826 適用範圍（臺灣本島）之外，投影變形增大，結果僅供參考；澎湖／金門／馬祖應使用 EPSG:3825（尚未支援）".into(),
                message_en: "Coordinate is outside the EPSG:3826 area of use (Taiwan Island); projection distortion grows and the result is indicative only. Penghu/Kinmen/Matsu belong to EPSG:3825 (not yet supported)".into(),
            });
        }
        let (converted, named_coord) = from_lon_lat(target_id, lon_lat, out_order);
        out.push(converted);
        named.push(named_coord);
    }
    Ok(TransformResult {
        source_crs: source_id.canonical(),
        target_crs: target_id.canonical(),
        input_axis_order: in_order.as_str(),
        output_axis_order: out_order.as_str(),
        coordinates: out,
        named_coordinates: named,
        warnings,
        accuracy: accuracy_json(),
        algorithm_version: ALGORITHM_VERSION,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn identify_aliases_and_refusals() {
        assert_eq!(identify_id(Some("EPSG:3826")).unwrap(), CrsId::Epsg3826);
        assert_eq!(
            identify_id(Some("urn:ogc:def:crs:EPSG::3826")).unwrap(),
            CrsId::Epsg3826
        );
        assert_eq!(
            identify_id(Some("http://www.opengis.net/def/crs/EPSG/0/4326")).unwrap(),
            CrsId::Epsg4326
        );
        assert_eq!(
            identify_id(Some("urn:ogc:def:crs:OGC:1.3:CRS84")).unwrap(),
            CrsId::Crs84
        );
        // Ambiguous / unknown / missing: cannot_judge, never guessed.
        for bad in [
            None,
            Some(""),
            Some("TWD97"),
            Some("WGS84"),
            Some("EPSG:3857"),
            Some("EPSG:3825"),
            Some("random"),
        ] {
            let e = identify_id(bad).unwrap_err();
            assert_eq!(e.status, "cannot_judge", "{bad:?}");
        }
        assert_eq!(
            identify_id(Some("TWD97")).unwrap_err().code,
            "ambiguous_crs"
        );
        assert_eq!(
            identify_id(Some("EPSG:3825")).unwrap_err().code,
            "unsupported_crs"
        );
    }

    #[test]
    fn metadata_registry_axis_orders() {
        assert_eq!(
            metadata(CrsId::Epsg4326).axis_order,
            ["latitude", "longitude"]
        );
        assert_eq!(metadata(CrsId::Crs84).axis_order, ["longitude", "latitude"]);
        assert_eq!(
            metadata(CrsId::Epsg3826).axis_order,
            ["easting", "northing"]
        );
        let p = metadata(CrsId::Epsg3826).projection.unwrap();
        assert_eq!(p.central_meridian_deg, 121.0);
        assert_eq!(p.scale_factor, 0.9999);
        assert_eq!(p.false_easting_m, 250_000.0);
    }

    #[test]
    fn validate_metadata_ok_and_mismatches() {
        let ok: ClaimedMetadata = serde_json::from_value(json!({
            "identifier": "EPSG:3826", "epsg_code": 3826,
            "name": "TWD97 / TM2 zone 121", "datum": "Taiwan Datum 1997",
            "ellipsoid": "GRS80", "axis_order": ["easting", "northing"],
            "units": "metre", "central_meridian_deg": 121.0,
            "scale_factor": 0.9999, "false_easting_m": 250000.0,
            "false_northing_m": 0.0, "semi_major_axis_m": 6378137.0,
            "inverse_flattening": 298.257222101
        }))
        .unwrap();
        let report = validate_metadata(&ok).unwrap();
        assert!(report.valid, "{:?}", report.mismatches);

        // EPSG:4326 claimed with lon,lat axis order must fail.
        let bad: ClaimedMetadata = serde_json::from_value(json!({
            "identifier": "EPSG:4326", "axis_order": ["lon", "lat"],
            "units": "metre", "central_meridian_deg": 121.0
        }))
        .unwrap();
        let report = validate_metadata(&bad).unwrap();
        assert!(!report.valid);
        let fields: Vec<&str> = report.mismatches.iter().map(|m| m.field).collect();
        assert!(fields.contains(&"axis_order"));
        assert!(fields.contains(&"units"));
        assert!(fields.contains(&"central_meridian_deg"));

        // Unknown CRS: cannot_judge error, not a report.
        let unknown: ClaimedMetadata =
            serde_json::from_value(json!({"identifier": "EPSG:3857"})).unwrap();
        assert_eq!(
            validate_metadata(&unknown).unwrap_err().status,
            "cannot_judge"
        );
    }

    #[test]
    fn forward_known_vectors() {
        // Area-of-use centre cross-checked against EPSG:3826 definition.
        let r = transform(
            Some("CRS84"),
            Some("EPSG:3826"),
            &[[121.025, 23.565]],
            None,
            None,
        )
        .unwrap();
        assert!(
            approx(r.coordinates[0][0], 252_552.02, 0.05),
            "{:?}",
            r.coordinates
        );
        assert!(approx(r.coordinates[0][1], 2_606_849.70, 0.05));
        assert_eq!(r.input_axis_order, "lon_lat");
        assert_eq!(r.output_axis_order, "easting_northing");
        assert!(r.warnings.is_empty());
        // Central meridian: easting is exactly the false easting.
        let r = transform(
            Some("CRS84"),
            Some("EPSG:3826"),
            &[[121.0, 23.5]],
            None,
            None,
        )
        .unwrap();
        assert!(approx(r.coordinates[0][0], 250_000.0, 1e-6));
    }

    #[test]
    fn roundtrip_taiwan_points() {
        let pts = [
            [121.564468, 25.033964], // Taipei
            [121.3010, 24.9936],     // Taoyuan
            [120.3014, 22.6273],     // Kaohsiung
            [121.0, 23.5],
            [120.2, 24.8],
            [121.9, 24.9],
        ];
        let fwd = transform(Some("CRS84"), Some("EPSG:3826"), &pts, None, None).unwrap();
        let back = transform(
            Some("EPSG:3826"),
            Some("CRS84"),
            &fwd.coordinates,
            None,
            None,
        )
        .unwrap();
        for (orig, rt) in pts.iter().zip(back.coordinates.iter()) {
            assert!(approx(orig[0], rt[0], 1e-9), "{orig:?} vs {rt:?}");
            assert!(approx(orig[1], rt[1], 1e-9), "{orig:?} vs {rt:?}");
        }
    }

    #[test]
    fn axis_order_semantics() {
        // EPSG:4326 authority order is lat,lon.
        let r = transform(
            Some("EPSG:4326"),
            Some("CRS84"),
            &[[25.033964, 121.564468]],
            None,
            None,
        )
        .unwrap();
        assert_eq!(r.input_axis_order, "lat_lon");
        assert!(approx(r.coordinates[0][0], 121.564468, 1e-12));
        assert!(approx(r.coordinates[0][1], 25.033964, 1e-12));
        // Explicit declaration overrides the default interpretation.
        let r = transform(
            Some("EPSG:4326"),
            Some("EPSG:3826"),
            &[[121.564468, 25.033964]],
            Some("lon_lat"),
            Some("northing_easting"),
        )
        .unwrap();
        assert_eq!(r.output_axis_order, "northing_easting");
        assert!(r.coordinates[0][0] > 2_000_000.0);
        assert!(approx(
            r.named_coordinates[0]["easting_m"].as_f64().unwrap(),
            306_962.32,
            0.05
        ));
        // Axis order that does not fit the CRS kind is refused.
        let e = transform(
            Some("CRS84"),
            Some("EPSG:3826"),
            &[[121.5, 25.0]],
            Some("easting_northing"),
            None,
        )
        .unwrap_err();
        assert_eq!(e.code, "axis_order_mismatch");
    }

    #[test]
    fn invalid_and_swapped_coordinates_refused() {
        // Swapped TWD97 (northing first, undeclared): refused.
        let e = transform(
            Some("EPSG:3826"),
            Some("CRS84"),
            &[[2_769_658.0, 306_962.0]],
            None,
            None,
        )
        .unwrap_err();
        assert_eq!(e.code, "axis_order_suspected");
        // ...but works when the order is declared explicitly.
        let r = transform(
            Some("EPSG:3826"),
            Some("CRS84"),
            &[[2_769_658.223, 306_962.32]],
            Some("northing_easting"),
            None,
        )
        .unwrap();
        assert!(approx(r.coordinates[0][0], 121.564468, 1e-6));
        // Lat out of range / non-finite / empty / oversized batch.
        assert_eq!(
            transform(
                Some("CRS84"),
                Some("EPSG:3826"),
                &[[121.5, 95.0]],
                None,
                None
            )
            .unwrap_err()
            .code,
            "invalid_coordinate"
        );
        assert!(transform(
            Some("CRS84"),
            Some("EPSG:3826"),
            &[[f64::NAN, 25.0]],
            None,
            None
        )
        .is_err());
        assert!(transform(Some("CRS84"), Some("EPSG:3826"), &[], None, None).is_err());
        let big = vec![[121.5, 25.0]; MAX_COORDINATES + 1];
        assert!(transform(Some("CRS84"), Some("EPSG:3826"), &big, None, None).is_err());
        // Unknown CRS in transform: cannot_judge.
        assert_eq!(
            transform(Some("TWD97"), Some("CRS84"), &[[1.0, 2.0]], None, None)
                .unwrap_err()
                .status,
            "cannot_judge"
        );
    }

    #[test]
    fn out_of_area_warns_not_rejects() {
        let r = transform(
            Some("CRS84"),
            Some("EPSG:3826"),
            &[[130.0, 30.0]],
            None,
            None,
        )
        .unwrap();
        assert_eq!(r.warnings.len(), 1);
        assert_eq!(r.warnings[0].code, "out_of_area_of_use");
        // Geographic-to-geographic never warns about 3826 area.
        let r = transform(
            Some("CRS84"),
            Some("EPSG:4326"),
            &[[130.0, 30.0]],
            None,
            None,
        )
        .unwrap();
        assert!(r.warnings.is_empty());
    }
}
