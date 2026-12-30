//! GeoStream: modular time-series / sensor integration layer (v0.6.0).
//! GeoStream 時間序列／感測整合層。Creator: HHHuang. License: MIT.
//!
//! Evaluation summary (full text in `docs/GEOSTREAM.md`):
//! - OGC SensorThings API (STA) models Thing / Location / Sensor /
//!   ObservedProperty / Datastream / Observation with OData-style
//!   queries. It is the mature model for station observations, but a
//!   full STA server (OData `$filter`/`$expand`, MQTT, multi-entity
//!   linking, tasking) is far beyond a lightweight loopback service.
//! - OGC API - Connected Systems is the newer OGC API family member:
//!   System / Datastream / Observation resources over plain REST +
//!   GeoJSON, consistent with the rest of GeoSecure. v0.5.0 already
//!   serves demo Connected Systems resources.
//! - Decision: adopt the shared entity vocabulary of both (Thing ~
//!   STA Thing / Connected Systems System; Datastream and Observation
//!   mean the same in both) behind a small explicit REST API, with
//!   normalizers for the time-series shapes already served by local
//!   MIT projects. No proprietary interface is invented where a
//!   standard concept exists, and NO SensorThings or Connected
//!   Systems conformance is claimed: no official conformance test
//!   suite has been run.
//!
//! Honesty rules (無法判讀 != 安全): no observation is ever
//! fabricated, interpolated, or derived from another variable. An
//! empty datastream reports `cannot_judge`; a null result is kept as
//! `cannot_judge` and excluded from statistics (counted, never
//! treated as zero). Unknown locations stay `null`. Demo
//! things/datastreams are labelled demo and carry no observations.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const MAX_THINGS: usize = 1_000;
pub const MAX_DATASTREAMS: usize = 2_000;
pub const MAX_OBSERVATIONS_PER_DATASTREAM: usize = 10_000;
pub const MAX_BATCH: usize = 1_000;

pub const NOT_CERTIFIED_NOTE_EN: &str = "GeoStream adopts the Thing/Datastream/Observation vocabulary shared by OGC SensorThings API and OGC API - Connected Systems, but it is not a SensorThings or Connected Systems implementation and no conformance is claimed; no official conformance test suite has been run.";
pub const NOT_CERTIFIED_NOTE_ZH: &str = "GeoStream 採用 OGC SensorThings API 與 OGC API - Connected Systems 共通的 Thing/Datastream/Observation 詞彙，但並非 SensorThings 或 Connected Systems 實作，不宣稱任何符合性；未執行官方符合性測試套件。";

/// Validation / lookup failure. `code` is stable for API clients;
/// messages are bilingual (zh-TW / English).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StreamError {
    pub code: &'static str,
    pub message_zh: String,
    pub message_en: String,
}

impl StreamError {
    fn new(code: &'static str, zh: impl Into<String>, en: impl Into<String>) -> Self {
        Self {
            code,
            message_zh: zh.into(),
            message_en: en.into(),
        }
    }
    fn invalid(field: &str, zh: &str, en: &str) -> Self {
        Self::new(
            "invalid_field",
            format!("欄位 {field} 無效：{zh}"),
            format!("invalid field {field}: {en}"),
        )
    }
}

impl std::fmt::Display for StreamError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message_en)
    }
}
impl std::error::Error for StreamError {}

pub type StreamResult<T> = Result<T, StreamError>;

fn require_id(field: &str, value: &str) -> StreamResult<()> {
    let ok = !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if ok {
        Ok(())
    } else {
        Err(StreamError::invalid(
            field,
            "須為 1–128 字元的英數字、-、_ 或 .",
            "must be 1-128 chars of [A-Za-z0-9._-]",
        ))
    }
}

fn require_text(field: &str, value: &str) -> StreamResult<()> {
    if value.trim().is_empty() {
        Err(StreamError::invalid(field, "不得為空", "must not be empty"))
    } else {
        Ok(())
    }
}

// ---- Time handling ---------------------------------------------------
// No chrono dependency: civil-date <-> epoch conversion is small and
// well specified (Howard Hinnant's algorithms). Times are stored as
// epoch seconds. Accepted input: epoch integer, RFC 3339 with offset
// or `Z`, `YYYY-MM-DD[Thh:mm[:ss[.fraction]]]`; a naive datetime (no
// offset, as served by taiwan-water-hub) is interpreted as
// Asia/Taipei (+08:00) and that assumption is documented in the API.

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = ((m + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Parse an epoch integer or RFC 3339 / naive datetime into epoch
/// seconds. Naive datetimes are Asia/Taipei (+08:00). Returns `None`
/// for anything unparseable or out of range; callers must not guess.
pub fn parse_time(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(epoch) = s.parse::<i64>() {
        return Some(epoch);
    }
    let b = s.as_bytes();
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    let month: u32 = s.get(5..7)?.parse().ok()?;
    let day: u32 = s.get(8..10)?.parse().ok()?;
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    let mut secs = days_from_civil(year, month, day) * 86_400;
    if b.len() == 10 {
        // Date only: midnight Asia/Taipei.
        return Some(secs - 8 * 3600);
    }
    if b[10] != b'T' && b[10] != b' ' {
        return None;
    }
    let rest = &s[11..];
    let hour: i64 = rest.get(0..2)?.parse().ok()?;
    if rest.as_bytes().get(2) != Some(&b':') {
        return None;
    }
    let minute: i64 = rest.get(3..5)?.parse().ok()?;
    let mut second: i64 = 0;
    let mut idx = 5;
    if rest.as_bytes().get(idx) == Some(&b':') {
        second = rest.get(idx + 1..idx + 3)?.parse().ok()?;
        idx += 3;
        if rest.as_bytes().get(idx) == Some(&b'.') {
            // Fractional seconds: validated as digits, truncated
            // (storage resolution is one second, documented).
            let start = idx + 1;
            let mut end = start;
            while rest.as_bytes().get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            if end == start {
                return None;
            }
            idx = end;
        }
    }
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    secs += hour * 3600 + minute * 60 + second.min(59);
    let tz = &rest[idx..];
    if tz.is_empty() {
        // Naive datetime: Asia/Taipei (+08:00), documented assumption.
        return Some(secs - 8 * 3600);
    }
    if tz == "Z" || tz == "z" {
        return Some(secs);
    }
    let sign = match tz.as_bytes().first() {
        Some(b'+') => 1i64,
        Some(b'-') => -1i64,
        _ => return None,
    };
    let digits: String = tz[1..].chars().filter(|c| *c != ':').collect();
    if digits.len() != 4 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let off_h: i64 = digits[0..2].parse().ok()?;
    let off_m: i64 = digits[2..4].parse().ok()?;
    if off_h > 14 || off_m > 59 {
        return None;
    }
    Some(secs - sign * (off_h * 3600 + off_m * 60))
}

/// Format epoch seconds as RFC 3339 UTC (`...Z`).
pub fn format_time_utc(epoch: i64) -> String {
    let days = epoch.div_euclid(86_400);
    let rem = epoch.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

// ---- Model -----------------------------------------------------------

/// Station / system location (CRS84 lon/lat). Unknown stays `None`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub lon: f64,
    pub lat: f64,
}

/// A sensing station or system (STA Thing / Connected Systems System).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    pub id: String,
    pub name_zh: String,
    pub name_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// Free-form registrant properties, echoed as supplied.
    #[serde(default)]
    pub properties: Value,
    #[serde(default)]
    pub demo: bool,
}

/// One observed property of one Thing over time (STA / Connected
/// Systems Datastream).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Datastream {
    pub id: String,
    pub thing_id: String,
    pub name_zh: String,
    pub name_en: String,
    /// Observed property identifier, e.g. `rainfall`, `river_level`,
    /// `aqi`, `storage_pct` (registrant-defined, echoed as supplied).
    pub observed_property: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_property_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observed_property_en: Option<String>,
    /// Unit symbol as supplied by the source, e.g. `mm`, `m`, `%`.
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensor_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensor_en: Option<String>,
    /// Upstream source label (agency / local MIT service), if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default)]
    pub demo: bool,
}

/// A single observation. `result: None` is an honest cannot_judge
/// point (source reported no value); it is never treated as zero.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Observation {
    pub epoch: i64,
    pub phenomenon_time_utc: String,
    pub result: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
    /// `ok` when a finite result is present, else `cannot_judge`.
    pub status: &'static str,
}

impl Observation {
    pub fn new(epoch: i64, result: Option<f64>, quality: Option<String>) -> Self {
        let result = result.filter(|v| v.is_finite());
        Self {
            epoch,
            phenomenon_time_utc: format_time_utc(epoch),
            result,
            quality,
            status: if result.is_some() {
                "ok"
            } else {
                "cannot_judge"
            },
        }
    }
}

/// Observation write input: `epoch` or `phenomenon_time` (RFC 3339 /
/// naive Asia/Taipei), `result` may be null (= cannot_judge point).
#[derive(Debug, Clone, Deserialize)]
pub struct ObservationInput {
    #[serde(default)]
    pub epoch: Option<i64>,
    #[serde(default)]
    pub phenomenon_time: Option<String>,
    #[serde(default)]
    pub result: Option<f64>,
    #[serde(default)]
    pub quality: Option<String>,
}

impl ObservationInput {
    fn into_observation(self) -> StreamResult<Observation> {
        let epoch = match (self.epoch, &self.phenomenon_time) {
            (Some(e), _) => e,
            (None, Some(t)) => parse_time(t).ok_or_else(|| {
                StreamError::invalid(
                    "phenomenon_time",
                    "須為 epoch 整數或 RFC 3339 時間",
                    "must be an epoch integer or RFC 3339 time",
                )
            })?,
            (None, None) => {
                return Err(StreamError::invalid(
                    "phenomenon_time",
                    "epoch 或 phenomenon_time 至少提供一項",
                    "epoch or phenomenon_time is required",
                ))
            }
        };
        if let Some(v) = self.result {
            if !v.is_finite() {
                return Err(StreamError::invalid(
                    "result",
                    "須為有限數值或 null",
                    "must be a finite number or null",
                ));
            }
        }
        Ok(Observation::new(epoch, self.result, self.quality))
    }
}

/// Summary statistics over a time range. Null fields mean
/// cannot_judge (no valued points), never zero-filled.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stats {
    pub datastream_id: String,
    pub count: usize,
    pub with_value: usize,
    pub without_value: usize,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub mean: Option<f64>,
    pub first: Option<f64>,
    pub last: Option<f64>,
    pub change: Option<f64>,
    pub change_pct: Option<f64>,
    /// `up` / `down` / `stable` / `cannot_judge` (<2 valued points).
    pub trend: &'static str,
    pub first_time_utc: Option<String>,
    pub last_time_utc: Option<String>,
    /// `ok` when at least one valued point exists, else cannot_judge.
    pub status: &'static str,
}

fn compute_stats(datastream_id: &str, points: &[Observation]) -> Stats {
    let valued: Vec<&Observation> = points.iter().filter(|p| p.result.is_some()).collect();
    let with_value = valued.len();
    let (min, max, mean, first, last, change, change_pct, trend) = if with_value == 0 {
        (None, None, None, None, None, None, None, "cannot_judge")
    } else {
        let vals: Vec<f64> = valued.iter().filter_map(|p| p.result).collect();
        let min = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let max = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mean = vals.iter().sum::<f64>() / with_value as f64;
        let first = vals[0];
        let last = vals[with_value - 1];
        let change = last - first;
        let change_pct = if first != 0.0 {
            Some(change / first.abs() * 100.0)
        } else {
            None
        };
        // Stable band: |change| <= max(1e-9, 0.1% of |first|).
        let trend = if with_value < 2 {
            "cannot_judge"
        } else if change.abs() <= (first.abs() * 0.001).max(1e-9) {
            "stable"
        } else if change > 0.0 {
            "up"
        } else {
            "down"
        };
        (
            Some(min),
            Some(max),
            Some(mean),
            Some(first),
            Some(last),
            Some(change),
            change_pct,
            trend,
        )
    };
    Stats {
        datastream_id: datastream_id.to_string(),
        count: points.len(),
        with_value,
        without_value: points.len() - with_value,
        min,
        max,
        mean,
        first,
        last,
        change,
        change_pct,
        trend,
        first_time_utc: points.first().map(|p| p.phenomenon_time_utc.clone()),
        last_time_utc: points.last().map(|p| p.phenomenon_time_utc.clone()),
        status: if with_value > 0 { "ok" } else { "cannot_judge" },
    }
}

// ---- Store -----------------------------------------------------------

/// In-memory GeoStream store. Restart resets to the demo seed;
/// persistence is a later stage (same stance as GeoCatalog).
#[derive(Debug, Default)]
pub struct StreamStore {
    things: BTreeMap<String, Thing>,
    datastreams: BTreeMap<String, Datastream>,
    observations: BTreeMap<String, Vec<Observation>>,
}

impl StreamStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn thing_count(&self) -> usize {
        self.things.len()
    }
    pub fn datastream_count(&self) -> usize {
        self.datastreams.len()
    }
    pub fn observation_count(&self) -> usize {
        self.observations.values().map(Vec::len).sum()
    }

    pub fn add_thing(&mut self, thing: Thing) -> StreamResult<Thing> {
        require_id("id", &thing.id)?;
        require_text("name_zh", &thing.name_zh)?;
        require_text("name_en", &thing.name_en)?;
        if let Some(loc) = thing.location {
            if !loc.lon.is_finite()
                || !loc.lat.is_finite()
                || !(-180.0..=180.0).contains(&loc.lon)
                || !(-90.0..=90.0).contains(&loc.lat)
            {
                return Err(StreamError::invalid(
                    "location",
                    "lon 須在 -180..180、lat 須在 -90..90（CRS84）",
                    "lon must be -180..180 and lat -90..90 (CRS84)",
                ));
            }
        }
        if self.things.contains_key(&thing.id) {
            return Err(StreamError::new(
                "duplicate_thing",
                format!("Thing {} 已註冊", thing.id),
                format!("thing {} is already registered", thing.id),
            ));
        }
        if self.things.len() >= MAX_THINGS {
            return Err(StreamError::new(
                "capacity_exceeded",
                "Thing 數量達上限",
                "thing capacity exceeded",
            ));
        }
        self.things.insert(thing.id.clone(), thing.clone());
        Ok(thing)
    }

    pub fn add_datastream(&mut self, ds: Datastream) -> StreamResult<Value> {
        require_id("id", &ds.id)?;
        require_id("thing_id", &ds.thing_id)?;
        require_text("name_zh", &ds.name_zh)?;
        require_text("name_en", &ds.name_en)?;
        require_text("observed_property", &ds.observed_property)?;
        require_text("unit", &ds.unit)?;
        if !self.things.contains_key(&ds.thing_id) {
            return Err(StreamError::new(
                "unknown_thing",
                format!("Thing {} 未註冊，請先註冊 Thing", ds.thing_id),
                format!("thing {} is not registered; register it first", ds.thing_id),
            ));
        }
        if self.datastreams.contains_key(&ds.id) {
            return Err(StreamError::new(
                "duplicate_datastream",
                format!("Datastream {} 已註冊", ds.id),
                format!("datastream {} is already registered", ds.id),
            ));
        }
        if self.datastreams.len() >= MAX_DATASTREAMS {
            return Err(StreamError::new(
                "capacity_exceeded",
                "Datastream 數量達上限",
                "datastream capacity exceeded",
            ));
        }
        let id = ds.id.clone();
        self.datastreams.insert(id.clone(), ds);
        self.observations.entry(id.clone()).or_default();
        Ok(self.datastream_json(&id).unwrap_or(Value::Null))
    }

    /// Insert observations (upsert by epoch: a re-sent epoch replaces
    /// the previous point, counted as `updated`). Returns
    /// (inserted, updated).
    pub fn add_observations(
        &mut self,
        datastream_id: &str,
        inputs: Vec<ObservationInput>,
    ) -> StreamResult<(usize, usize)> {
        if !self.datastreams.contains_key(datastream_id) {
            return Err(StreamError::new(
                "unknown_datastream",
                format!("Datastream {datastream_id} 未註冊"),
                format!("datastream {datastream_id} is not registered"),
            ));
        }
        if inputs.len() > MAX_BATCH {
            return Err(StreamError::invalid(
                "observations",
                "單批最多 1000 筆",
                "at most 1000 observations per batch",
            ));
        }
        let mut parsed = Vec::with_capacity(inputs.len());
        for input in inputs {
            parsed.push(input.into_observation()?);
        }
        self.insert_observations(datastream_id, parsed)
    }

    pub fn insert_observations(
        &mut self,
        datastream_id: &str,
        parsed: Vec<Observation>,
    ) -> StreamResult<(usize, usize)> {
        if !self.datastreams.contains_key(datastream_id) {
            return Err(StreamError::new(
                "unknown_datastream",
                format!("Datastream {datastream_id} 未註冊"),
                format!("datastream {datastream_id} is not registered"),
            ));
        }
        let series = self
            .observations
            .entry(datastream_id.to_string())
            .or_default();
        let new_epochs = parsed
            .iter()
            .filter(|p| series.binary_search_by_key(&p.epoch, |o| o.epoch).is_err())
            .count();
        if series.len() + new_epochs > MAX_OBSERVATIONS_PER_DATASTREAM {
            return Err(StreamError::new(
                "capacity_exceeded",
                "單一 Datastream 觀測筆數達上限（10000）",
                "observation capacity exceeded for this datastream (10000)",
            ));
        }
        let (mut inserted, mut updated) = (0usize, 0usize);
        for point in parsed {
            match series.binary_search_by_key(&point.epoch, |o| o.epoch) {
                Ok(i) => {
                    series[i] = point;
                    updated += 1;
                }
                Err(i) => {
                    series.insert(i, point);
                    inserted += 1;
                }
            }
        }
        Ok((inserted, updated))
    }

    /// All registered Things (clones), for GeoEDR station building.
    pub fn all_things(&self) -> Vec<Thing> {
        self.things.values().cloned().collect()
    }

    /// All registered Datastreams (clones), for GeoEDR parameters.
    pub fn all_datastreams(&self) -> Vec<Datastream> {
        self.datastreams.values().cloned().collect()
    }

    pub fn thing(&self, id: &str) -> Option<&Thing> {
        self.things.get(id)
    }

    pub fn things(&self, q: Option<&str>) -> Vec<Value> {
        let needle = q.map(|s| s.to_lowercase());
        self.things
            .values()
            .filter(|t| match &needle {
                None => true,
                Some(n) => {
                    t.id.to_lowercase().contains(n)
                        || t.name_zh.to_lowercase().contains(n)
                        || t.name_en.to_lowercase().contains(n)
                }
            })
            .map(|t| self.thing_json(t))
            .collect()
    }

    pub fn thing_json(&self, thing: &Thing) -> Value {
        let datastream_ids: Vec<&str> = self
            .datastreams
            .values()
            .filter(|d| d.thing_id == thing.id)
            .map(|d| d.id.as_str())
            .collect();
        json!({
            "id": thing.id,
            "name_zh": thing.name_zh,
            "name_en": thing.name_en,
            "description_zh": thing.description_zh,
            "description_en": thing.description_en,
            "location": thing.location.map(|l| json!({"lon": l.lon, "lat": l.lat, "crs": "CRS84"})),
            "location_status": if thing.location.is_some() { "known" } else { "cannot_judge" },
            "properties": thing.properties,
            "demo": thing.demo,
            "datastreams": datastream_ids,
            "links": [
                {"href": format!("/api/stream/things/{}", thing.id), "rel": "self", "type": "application/json"},
                {"href": format!("/api/stream/datastreams?thing_id={}", thing.id), "rel": "datastreams", "type": "application/json"}
            ]
        })
    }

    pub fn datastreams(
        &self,
        thing_id: Option<&str>,
        observed_property: Option<&str>,
        q: Option<&str>,
    ) -> Vec<Value> {
        let needle = q.map(|s| s.to_lowercase());
        self.datastreams
            .values()
            .filter(|d| thing_id.is_none_or(|t| d.thing_id == t))
            .filter(|d| observed_property.is_none_or(|p| d.observed_property == p))
            .filter(|d| match &needle {
                None => true,
                Some(n) => {
                    d.id.to_lowercase().contains(n)
                        || d.name_zh.to_lowercase().contains(n)
                        || d.name_en.to_lowercase().contains(n)
                        || d.observed_property.to_lowercase().contains(n)
                }
            })
            .filter_map(|d| self.datastream_json(&d.id))
            .collect()
    }

    pub fn datastream_json(&self, id: &str) -> Option<Value> {
        let ds = self.datastreams.get(id)?;
        let series = self.observations.get(id).map(Vec::as_slice).unwrap_or(&[]);
        let stats = compute_stats(id, series);
        Some(json!({
            "id": ds.id,
            "thing_id": ds.thing_id,
            "name_zh": ds.name_zh,
            "name_en": ds.name_en,
            "observed_property": ds.observed_property,
            "observed_property_zh": ds.observed_property_zh,
            "observed_property_en": ds.observed_property_en,
            "unit": ds.unit,
            "sensor_zh": ds.sensor_zh,
            "sensor_en": ds.sensor_en,
            "source": ds.source,
            "demo": ds.demo,
            "observation_count": series.len(),
            "with_value": stats.with_value,
            "first_time_utc": stats.first_time_utc,
            "last_time_utc": stats.last_time_utc,
            "status": stats.status,
            "note_en": if series.is_empty() { "No observations registered; cannot_judge, never fabricated or interpolated." } else { "Observations as registered/normalized; gaps are not interpolated." },
            "note_zh": if series.is_empty() { "尚無觀測資料；標示 cannot_judge，絕不假造或內插。" } else { "觀測值如註冊/正規化所示；缺口不內插。" },
            "links": [
                {"href": format!("/api/stream/datastreams/{id}"), "rel": "self", "type": "application/json"},
                {"href": format!("/api/stream/datastreams/{id}/observations"), "rel": "observations", "type": "application/json"},
                {"href": format!("/api/stream/datastreams/{id}/stats"), "rel": "stats", "type": "application/json"},
                {"href": format!("/api/stream/datastreams/{id}/observations.csv"), "rel": "csv", "type": "text/csv"}
            ]
        }))
    }

    fn range_points(
        &self,
        datastream_id: &str,
        from: Option<i64>,
        to: Option<i64>,
    ) -> StreamResult<Vec<Observation>> {
        if !self.datastreams.contains_key(datastream_id) {
            return Err(StreamError::new(
                "unknown_datastream",
                format!("Datastream {datastream_id} 未註冊"),
                format!("datastream {datastream_id} is not registered"),
            ));
        }
        if let (Some(f), Some(t)) = (from, to) {
            if f > t {
                return Err(StreamError::invalid(
                    "from/to",
                    "from 不得晚於 to",
                    "from must not be after to",
                ));
            }
        }
        Ok(self
            .observations
            .get(datastream_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .filter(|p| from.is_none_or(|f| p.epoch >= f) && to.is_none_or(|t| p.epoch <= t))
            .cloned()
            .collect())
    }

    pub fn observations(
        &self,
        datastream_id: &str,
        from: Option<i64>,
        to: Option<i64>,
    ) -> StreamResult<Vec<Observation>> {
        self.range_points(datastream_id, from, to)
    }

    pub fn stats(
        &self,
        datastream_id: &str,
        from: Option<i64>,
        to: Option<i64>,
    ) -> StreamResult<Stats> {
        let points = self.range_points(datastream_id, from, to)?;
        Ok(compute_stats(datastream_id, &points))
    }

    /// Data-quality report: null ratio, sampling intervals, and gaps
    /// relative to an operator-declared expected interval. Without a
    /// declared interval (or with <2 points) gap judgement is
    /// cannot_judge — regularity is never assumed, gaps are never
    /// interpolated or filled.
    /// 資料品質報告：null 比例、取樣間隔、相對操作者宣告預期間隔的
    /// 缺口。未宣告間隔或少於 2 點時缺口判讀為 cannot_judge，
    /// 絕不假設規律、絕不內插補值。
    pub fn quality_report(
        &self,
        datastream_id: &str,
        from: Option<i64>,
        to: Option<i64>,
        expected_interval_secs: Option<i64>,
    ) -> StreamResult<Value> {
        if let Some(e) = expected_interval_secs {
            if e <= 0 {
                return Err(StreamError::invalid(
                    "expected_interval_secs",
                    "須為正整數秒",
                    "must be a positive number of seconds",
                ));
            }
        }
        let points = self.range_points(datastream_id, from, to)?;
        let count = points.len();
        let with_value = points.iter().filter(|p| p.result.is_some()).count();
        let intervals: Vec<i64> = points.windows(2).map(|w| w[1].epoch - w[0].epoch).collect();
        let (gap_status, gaps): (&str, Vec<Value>) = match expected_interval_secs {
            Some(expected) if count >= 2 => {
                // Gap = interval strictly greater than 1.5x expected.
                let gaps = points.windows(2)
                    .filter(|w| (w[1].epoch - w[0].epoch) * 2 > expected * 3)
                    .take(100)
                    .map(|w| json!({
                        "from_utc": w[0].phenomenon_time_utc,
                        "to_utc": w[1].phenomenon_time_utc,
                        "interval_secs": w[1].epoch - w[0].epoch,
                        "missing_intervals_approx": ((w[1].epoch - w[0].epoch) as f64 / expected as f64).round() as i64 - 1,
                    }))
                    .collect::<Vec<_>>();
                (
                    if gaps.is_empty() {
                        "no_gap_detected"
                    } else {
                        "gaps_detected"
                    },
                    gaps,
                )
            }
            _ => ("cannot_judge", Vec::new()),
        };
        Ok(json!({
            "datastream_id": datastream_id,
            "status": if with_value > 0 { "ok" } else { "cannot_judge" },
            "count": count,
            "with_value": with_value,
            "without_value": count - with_value,
            "null_ratio": if count > 0 { json!((count - with_value) as f64 / count as f64) } else { Value::Null },
            "first_time_utc": points.first().map(|p| p.phenomenon_time_utc.clone()),
            "last_time_utc": points.last().map(|p| p.phenomenon_time_utc.clone()),
            "interval_secs": {
                "min": intervals.iter().min(),
                "max": intervals.iter().max(),
                "median": median_i64(&intervals),
            },
            "expected_interval_secs": expected_interval_secs,
            "gap_status": gap_status,
            "gaps": gaps,
            "note_en": "Gap judgement needs an operator-declared expected_interval_secs; without it gap_status is cannot_judge. Gaps and nulls are reported, never interpolated or treated as zero/safe.",
            "note_zh": "缺口判讀需操作者宣告 expected_interval_secs；未宣告時 gap_status 為 cannot_judge。缺口與 null 僅呈報，絕不內插、不當作零或安全。",
            "certification": "not_certified",
            "conformance_claimed": false,
        }))
    }

    pub fn observations_csv(
        &self,
        datastream_id: &str,
        from: Option<i64>,
        to: Option<i64>,
    ) -> StreamResult<String> {
        let points = self.range_points(datastream_id, from, to)?;
        let mut out =
            String::from("datastream_id,phenomenon_time_utc,epoch,result,quality,status\n");
        for p in &points {
            let result = p.result.map(|v| v.to_string()).unwrap_or_default();
            let quality = csv_escape(p.quality.as_deref().unwrap_or(""));
            out.push_str(&format!(
                "{},{},{},{},{},{}\n",
                csv_escape(datastream_id),
                p.phenomenon_time_utc,
                p.epoch,
                result,
                quality,
                p.status
            ));
        }
        Ok(out)
    }
}

fn median_i64(values: &[i64]) -> Option<i64> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_unstable();
    Some(v[v.len() / 2])
}

fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Demo seed: labelled demo things/datastreams with NO observations
/// (honest empty cannot_judge), covering rainfall / river level /
/// air quality shapes for future integration.
pub fn demo_store() -> StreamStore {
    let mut store = StreamStore::new();
    let things = [
        Thing {
            id: "demo-rain-gauge-taipei".into(),
            name_zh: "示範雨量站（範例，非官方）".into(),
            name_en: "Demo rain gauge (sample, not official)".into(),
            description_zh: Some("示範 Thing，用於驗證 GeoStream 模型；無即時觀測。".into()),
            description_en: Some(
                "Demo Thing for GeoStream model verification; no live observations.".into(),
            ),
            location: Some(Location {
                lon: 121.5654,
                lat: 25.0330,
            }),
            properties: json!({"demo": true}),
            demo: true,
        },
        Thing {
            id: "demo-river-gauge-taoyuan".into(),
            name_zh: "示範河川水位站（範例，非官方）".into(),
            name_en: "Demo river gauge (sample, not official)".into(),
            description_zh: Some("示範 Thing；河川水位整合形狀範例，無即時觀測。".into()),
            description_en: Some(
                "Demo Thing; river-level integration shape example, no live observations.".into(),
            ),
            location: Some(Location {
                lon: 121.3010,
                lat: 24.9936,
            }),
            properties: json!({"demo": true}),
            demo: true,
        },
        Thing {
            id: "demo-air-station-kaohsiung".into(),
            name_zh: "示範空氣品質站（範例，非官方）".into(),
            name_en: "Demo air-quality station (sample, not official)".into(),
            description_zh: Some("示範 Thing；環境感測整合形狀範例，無即時觀測。".into()),
            description_en: Some(
                "Demo Thing; environmental sensing shape example, no live observations.".into(),
            ),
            location: None,
            properties: json!({"demo": true, "location_status": "cannot_judge"}),
            demo: true,
        },
    ];
    for thing in things {
        let _ = store.add_thing(thing);
    }
    let datastreams = [
        Datastream {
            id: "demo-rainfall".into(),
            thing_id: "demo-rain-gauge-taipei".into(),
            name_zh: "示範降雨量".into(),
            name_en: "Demo rainfall".into(),
            observed_property: "rainfall".into(),
            observed_property_zh: Some("降雨量".into()),
            observed_property_en: Some("Rainfall".into()),
            unit: "mm".into(),
            sensor_zh: None,
            sensor_en: None,
            source: Some("demo".into()),
            demo: true,
        },
        Datastream {
            id: "demo-river-level".into(),
            thing_id: "demo-river-gauge-taoyuan".into(),
            name_zh: "示範河川水位".into(),
            name_en: "Demo river water level".into(),
            observed_property: "river_level".into(),
            observed_property_zh: Some("河川水位".into()),
            observed_property_en: Some("River water level".into()),
            unit: "m".into(),
            sensor_zh: None,
            sensor_en: None,
            source: Some("demo".into()),
            demo: true,
        },
        Datastream {
            id: "demo-aqi".into(),
            thing_id: "demo-air-station-kaohsiung".into(),
            name_zh: "示範空氣品質指標".into(),
            name_en: "Demo air quality index".into(),
            observed_property: "aqi".into(),
            observed_property_zh: Some("空氣品質指標".into()),
            observed_property_en: Some("Air quality index".into()),
            unit: "AQI".into(),
            sensor_zh: None,
            sensor_en: None,
            source: Some("demo".into()),
            demo: true,
        },
    ];
    for ds in datastreams {
        let _ = store.add_datastream(ds);
    }
    store
}

// ---- Integration normalizers -----------------------------------------
// Shapes verified live on Omarchy loopback 2026-12-27 against the
// completed MIT services (see docs/GEOSTREAM.md for counts). A
// normalizer only reshapes what the source actually returned: null /
// missing values stay cannot_judge points or are counted as skipped
// when the timestamp itself is unparseable; nothing is interpolated.

/// Local MIT time-series sources GeoStream can normalize, with the
/// endpoint shape each normalizer expects.
pub const INTEGRATION_SOURCES: &[(&str, &str, &str)] = &[
    (
        "taiwan-water-hub",
        "GET /api/timeseries?category=&id=&metric= -> points[{t,value}], unit",
        "reservoir/effluent/sewer/water-use series; naive t = Asia/Taipei",
    ),
    (
        "taiwan-water-level-alert",
        "GET /api/timeseries?station_id= -> points[{time,epoch,value_m}]",
        "river/drainage water level (m), locally accumulated snapshots",
    ),
    (
        "taiwan-air-quality",
        "GET /api/timeseries?series= -> points[], status/judgement",
        "AQI series; cannot_judge without MOENV key, never good/safe",
    ),
    (
        "taiwan-tdx-status",
        "GET /api/timeseries/{series} -> points[{t(epoch),v}], unit",
        "TDX endpoint probe latency/availability local samples",
    ),
    (
        "generic",
        "points[{phenomenon_time|time|t|epoch, result|value|v|value_m}]",
        "any source already close to the Observation shape",
    ),
];

#[derive(Debug, Clone, Serialize)]
pub struct Normalized {
    pub source: String,
    pub series_id: Option<String>,
    pub name_zh: Option<String>,
    pub name_en: Option<String>,
    pub unit: Option<String>,
    pub observations: Vec<Observation>,
    /// Points dropped because the timestamp was unparseable.
    pub skipped: usize,
    pub stats: Stats,
    /// `ok` / `cannot_judge` (empty or source-declared cannot_judge).
    pub status: &'static str,
    pub note_en: String,
    pub note_zh: String,
}

fn str_field(payload: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|k| payload.get(k).and_then(Value::as_str))
        .map(str::to_string)
}

fn point_epoch(point: &Value) -> Option<i64> {
    for key in ["epoch", "t"] {
        if let Some(n) = point.get(key).and_then(Value::as_i64) {
            return Some(n);
        }
    }
    for key in ["phenomenon_time", "time", "t", "timestamp"] {
        if let Some(s) = point.get(key).and_then(Value::as_str) {
            if let Some(epoch) = parse_time(s) {
                return Some(epoch);
            }
        }
    }
    None
}

fn point_result(point: &Value, preferred: &[&str]) -> Option<f64> {
    preferred
        .iter()
        .find_map(|k| point.get(k).and_then(Value::as_f64))
        .filter(|v| v.is_finite())
}

/// Normalize one upstream time-series payload into Observations.
/// `source` is one of [`INTEGRATION_SOURCES`] ids (aliases
/// `water_hub` / `water_level` / `air_quality` / `tdx_status` also
/// accepted). Unknown source is an error, never a guessed mapping.
pub fn normalize(source: &str, payload: &Value) -> StreamResult<Normalized> {
    let canonical = match source {
        "taiwan-water-hub" | "water_hub" => "taiwan-water-hub",
        "taiwan-water-level-alert" | "water_level" => "taiwan-water-level-alert",
        "taiwan-air-quality" | "air_quality" => "taiwan-air-quality",
        "taiwan-tdx-status" | "tdx_status" => "taiwan-tdx-status",
        "generic" => "generic",
        other => {
            return Err(StreamError::invalid(
                "source",
                "未知來源；支援 taiwan-water-hub、taiwan-water-level-alert、taiwan-air-quality、taiwan-tdx-status、generic",
                &format!("unknown source {other}; supported: taiwan-water-hub, taiwan-water-level-alert, taiwan-air-quality, taiwan-tdx-status, generic"),
            ))
        }
    };
    let value_keys: &[&str] = match canonical {
        "taiwan-water-level-alert" => &["value_m", "value", "result", "v"],
        "taiwan-tdx-status" => &["v", "value", "result"],
        _ => &["value", "result", "v", "value_m"],
    };
    let series_id = match canonical {
        "taiwan-water-hub" => {
            let parts: Vec<String> = ["category", "id", "metric"]
                .iter()
                .filter_map(|k| str_field(payload, &[k]))
                .collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join("/"))
            }
        }
        "taiwan-water-level-alert" => str_field(payload, &["station_id", "id"]),
        _ => str_field(payload, &["series", "id"]),
    };
    let unit = str_field(payload, &["unit"]).or_else(|| {
        if canonical == "taiwan-water-level-alert" {
            Some("m".to_string())
        } else {
            None
        }
    });
    let declared_cannot_judge = ["status", "judgement", "judgment"]
        .iter()
        .any(|k| payload.get(k).and_then(Value::as_str) == Some("cannot_judge"));

    let raw_points = payload.get("points").and_then(Value::as_array);
    let mut observations: Vec<Observation> = Vec::new();
    let mut skipped = 0usize;
    if let Some(points) = raw_points {
        for point in points {
            match point_epoch(point) {
                Some(epoch) => observations.push(Observation::new(
                    epoch,
                    point_result(point, value_keys),
                    str_field(point, &["quality"]),
                )),
                None => skipped += 1,
            }
        }
    }
    observations.sort_by_key(|o| o.epoch);
    // Same-epoch duplicates from one payload: keep the last, count
    // the rest as skipped so counts stay honest.
    let mut deduped: Vec<Observation> = Vec::with_capacity(observations.len());
    for point in observations {
        if let Some(last) = deduped.last_mut() {
            if last.epoch == point.epoch {
                *last = point;
                skipped += 1;
                continue;
            }
        }
        deduped.push(point);
    }
    let stats = compute_stats(series_id.as_deref().unwrap_or(canonical), &deduped);
    let status = if stats.with_value > 0 {
        "ok"
    } else {
        "cannot_judge"
    };
    let (note_en, note_zh) = if raw_points.is_none() {
        (
            "Payload has no points[] (index/metadata only); nothing normalized, cannot_judge."
                .to_string(),
            "Payload 無 points[]（僅索引/metadata）；未正規化任何觀測，標示 cannot_judge。"
                .to_string(),
        )
    } else if deduped.is_empty() && declared_cannot_judge {
        (
            "Source declares cannot_judge with zero points; kept empty, never fabricated and never means safe/good."
                .to_string(),
            "來源宣告 cannot_judge 且零筆觀測；保持空結果，絕不假造，也不代表安全/良好。"
                .to_string(),
        )
    } else if deduped.is_empty() {
        (
            "Zero points in range; honest empty result, cannot_judge.".to_string(),
            "範圍內零筆觀測；誠實空結果，標示 cannot_judge。".to_string(),
        )
    } else {
        (
            "Normalized as returned by the source; gaps are not interpolated and null values stay cannot_judge."
                .to_string(),
            "依來源回傳原樣正規化；缺口不內插，null 值保持 cannot_judge。".to_string(),
        )
    };
    Ok(Normalized {
        source: canonical.to_string(),
        series_id,
        name_zh: str_field(payload, &["name_zh", "station_name", "name"]),
        name_en: str_field(payload, &["name_en", "name"]),
        unit,
        observations: deduped,
        skipped,
        stats,
        status,
        note_en,
        note_zh,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_parse_offsets_naive_and_epoch() {
        // 2026-12-27T20:48:56+08:00 == 2026-12-27T12:48:56Z.
        let a = parse_time("2026-12-27T20:48:56+08:00").unwrap();
        let b = parse_time("2026-12-27T12:48:56Z").unwrap();
        assert_eq!(a, b);
        assert_eq!(format_time_utc(a), "2026-12-27T12:48:56Z");
        // Naive = Asia/Taipei (water-hub shape).
        assert_eq!(parse_time("2026-12-27T20:48:56"), Some(a));
        assert_eq!(parse_time("1798375736"), Some(1_798_375_736));
        assert_eq!(parse_time("2026-02-29T00:00:00Z"), None); // 2026 not leap
        assert_eq!(parse_time("not-a-time"), None);
        assert_eq!(parse_time("2026-13-01"), None);
        // Fractional seconds truncate.
        assert_eq!(parse_time("2026-12-27T12:48:56.182Z"), Some(b));
    }

    #[test]
    fn demo_seed_is_honest_empty() {
        let store = demo_store();
        assert_eq!(store.thing_count(), 3);
        assert_eq!(store.datastream_count(), 3);
        assert_eq!(store.observation_count(), 0);
        let stats = store.stats("demo-rainfall", None, None).unwrap();
        assert_eq!(stats.status, "cannot_judge");
        assert_eq!(stats.trend, "cannot_judge");
        assert_eq!(stats.mean, None);
        let ds = store.datastream_json("demo-aqi").unwrap();
        assert_eq!(ds["status"], "cannot_judge");
        assert_eq!(ds["demo"], true);
        // Unknown location stays null/cannot_judge.
        let things = store.things(None);
        let air = things
            .iter()
            .find(|t| t["id"] == "demo-air-station-kaohsiung")
            .unwrap();
        assert_eq!(air["location"], Value::Null);
        assert_eq!(air["location_status"], "cannot_judge");
    }

    #[test]
    fn register_write_query_stats_csv() {
        let mut store = demo_store();
        let err = store
            .add_datastream(Datastream {
                id: "x".into(),
                thing_id: "missing".into(),
                name_zh: "x".into(),
                name_en: "x".into(),
                observed_property: "rainfall".into(),
                observed_property_zh: None,
                observed_property_en: None,
                unit: "mm".into(),
                sensor_zh: None,
                sensor_en: None,
                source: None,
                demo: false,
            })
            .unwrap_err();
        assert_eq!(err.code, "unknown_thing");

        let inputs = vec![
            ObservationInput {
                epoch: Some(1_700_000_000),
                phenomenon_time: None,
                result: Some(10.0),
                quality: None,
            },
            ObservationInput {
                epoch: Some(1_700_003_600),
                phenomenon_time: None,
                result: None, // cannot_judge point, not zero
                quality: Some("missing".into()),
            },
            ObservationInput {
                epoch: None,
                phenomenon_time: Some("2023-11-15T00:13:20Z".into()),
                result: Some(20.0),
                quality: None,
            },
        ];
        let (inserted, updated) = store.add_observations("demo-rainfall", inputs).unwrap();
        assert_eq!((inserted, updated), (3, 0));
        // Upsert same epoch replaces.
        let (inserted, updated) = store
            .add_observations(
                "demo-rainfall",
                vec![ObservationInput {
                    epoch: Some(1_700_000_000),
                    phenomenon_time: None,
                    result: Some(11.0),
                    quality: None,
                }],
            )
            .unwrap();
        assert_eq!((inserted, updated), (0, 1));

        let stats = store.stats("demo-rainfall", None, None).unwrap();
        assert_eq!(stats.count, 3);
        assert_eq!(stats.with_value, 2);
        assert_eq!(stats.without_value, 1);
        assert_eq!(stats.min, Some(11.0));
        assert_eq!(stats.max, Some(20.0));
        assert_eq!(stats.mean, Some(15.5));
        assert_eq!(stats.trend, "up");

        let ranged = store
            .observations("demo-rainfall", Some(1_700_003_600), None)
            .unwrap();
        assert_eq!(ranged.len(), 2);
        assert!(store
            .observations("demo-rainfall", Some(2), Some(1))
            .is_err());
        assert!(store.observations("nope", None, None).is_err());

        let csv = store.observations_csv("demo-rainfall", None, None).unwrap();
        assert!(csv.starts_with("datastream_id,phenomenon_time_utc,epoch,result,quality,status\n"));
        assert!(csv.contains(",11,"));
        assert!(csv.contains("cannot_judge"));
    }

    #[test]
    fn normalize_local_mit_shapes() {
        // taiwan-water-hub: points[{t naive, value}], unit %
        let hub = normalize(
            "taiwan-water-hub",
            &json!({"category":"reservoir","id":"all","metric":"storage_pct","unit":"%",
                    "name_en":"All reservoirs (mean)","status":"ok",
                    "points":[{"t":"2026-12-26T21:00:00","value":80.8},
                              {"t":"2026-12-26T22:00:00","value":null},
                              {"t":"bad","value":1.0}]}),
        )
        .unwrap();
        assert_eq!(hub.series_id.as_deref(), Some("reservoir/all/storage_pct"));
        assert_eq!(hub.observations.len(), 2);
        assert_eq!(hub.skipped, 1);
        assert_eq!(hub.stats.with_value, 1);
        assert_eq!(hub.stats.without_value, 1);
        assert_eq!(hub.status, "ok");

        // taiwan-water-level-alert: points[{time,epoch,value_m}]
        let wl = normalize(
            "water_level",
            &json!({"station_id":"3764200RV20002","found":true,
                    "points":[{"epoch":1798189925,"time":"2026-12-25T17:12:05+08:00","value_m":0.149},
                              {"epoch":1798375736,"time":"2026-12-27T20:48:56+08:00","value_m":0.115}]}),
        )
        .unwrap();
        assert_eq!(wl.unit.as_deref(), Some("m"));
        assert_eq!(wl.stats.count, 2);
        assert_eq!(wl.stats.trend, "down");

        // taiwan-air-quality without key: honest cannot_judge empty.
        let aq = normalize(
            "taiwan-air-quality",
            &json!({"series":"national_avg_aqi","unit":"AQI","status":"cannot_judge",
                    "judgement":"cannot_judge","points":[]}),
        )
        .unwrap();
        assert_eq!(aq.status, "cannot_judge");
        assert!(aq.observations.is_empty());
        assert_eq!(aq.stats.mean, None);

        // taiwan-tdx-status: points[{t epoch, v}]
        let tdx = normalize(
            "tdx_status",
            &json!({"series":"availability_pct","unit":"%",
                    "points":[{"t":1798262628,"v":62.5},{"t":1798375759,"v":62.5}]}),
        )
        .unwrap();
        assert_eq!(tdx.stats.trend, "stable");
        assert_eq!(tdx.stats.mean, Some(62.5));

        // Index payload without points[] cannot be normalized.
        let index = normalize(
            "taiwan-water-hub",
            &json!({"series":[{"category":"reservoir"}]}),
        )
        .unwrap();
        assert_eq!(index.status, "cannot_judge");
        assert!(index.observations.is_empty());

        assert!(normalize("unknown-source", &json!({})).is_err());
    }

    #[test]
    fn quality_report_gaps_and_cannot_judge() {
        let mut store = demo_store();
        let ds = store.all_datastreams()[0].id.clone();
        // Empty demo series: cannot_judge, null ratio unknown (null).
        let q = store.quality_report(&ds, None, None, Some(3600)).unwrap();
        assert_eq!(q["status"], "cannot_judge");
        assert_eq!(q["gap_status"], "cannot_judge");
        assert!(q["null_ratio"].is_null());
        store
            .insert_observations(
                &ds,
                vec![
                    Observation::new(0, Some(1.0), None),
                    Observation::new(3600, None, None),
                    Observation::new(3600 * 5, Some(2.0), None),
                ],
            )
            .unwrap();
        // No declared interval: gaps cannot be judged.
        let q = store.quality_report(&ds, None, None, None).unwrap();
        assert_eq!(q["gap_status"], "cannot_judge");
        assert_eq!(q["without_value"], 1);
        // Declared hourly: one 4h gap, ~3 missing intervals.
        let q = store.quality_report(&ds, None, None, Some(3600)).unwrap();
        assert_eq!(q["gap_status"], "gaps_detected");
        assert_eq!(q["gaps"].as_array().unwrap().len(), 1);
        assert_eq!(q["gaps"][0]["missing_intervals_approx"], 3);
        assert!(store.quality_report(&ds, None, None, Some(0)).is_err());
    }
}
