//! GeoCatalog: geospatial dataset metadata registry for Taiwan GeoSecure.
//! 資料目錄：資料集 metadata、來源註冊、授權/署名、版本追蹤、
//! 空間/時間 metadata，並與 GeoTrust manifest 整合。
//! Creator: HHHuang. License: MIT.
//!
//! Honesty rules (無法判讀 != 安全): unknown license / spatial / temporal
//! metadata stays `None` and is reported as `cannot_judge`, never filled
//! with a guessed default. A CRS is always stored explicitly as supplied
//! by the registrant; this crate never assumes TWD97 or WGS84.
//! No OGC conformance is claimed by this crate (it is not an OGC API
//! Records implementation).

use geotrust::DatasetManifest;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Registration / validation failure. `code` is stable for API clients;
/// messages are bilingual (zh-TW / English).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CatalogError {
    pub code: &'static str,
    pub message_zh: String,
    pub message_en: String,
}

impl CatalogError {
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

impl std::fmt::Display for CatalogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message_en)
    }
}
impl std::error::Error for CatalogError {}

pub type CatalogResult<T> = Result<T, CatalogError>;

fn require_id(field: &str, value: &str) -> CatalogResult<()> {
    let ok = !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if ok {
        Ok(())
    } else {
        Err(CatalogError::invalid(
            field,
            "須為 1–128 字元的英數字、-、_ 或 .",
            "must be 1-128 chars of [A-Za-z0-9._-]",
        ))
    }
}

fn require_text(field: &str, value: &str) -> CatalogResult<()> {
    if value.trim().is_empty() {
        Err(CatalogError::invalid(
            field,
            "不得為空",
            "must not be empty",
        ))
    } else {
        Ok(())
    }
}

/// Loose ISO-8601 date/datetime check: `YYYY-MM-DD` optionally followed by
/// `Thh:mm[:ss][Z|±hh:mm]`. This validates shape only; it does not claim
/// the instant is real-world correct.
pub fn valid_iso8601(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 10
        || !b[0..4].iter().all(u8::is_ascii_digit)
        || b[4] != b'-'
        || !b[5..7].iter().all(u8::is_ascii_digit)
        || b[7] != b'-'
        || !b[8..10].iter().all(u8::is_ascii_digit)
    {
        return false;
    }
    let month: u32 = s[5..7].parse().unwrap_or(0);
    let day: u32 = s[8..10].parse().unwrap_or(0);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return false;
    }
    b.len() == 10 || b[10] == b'T'
}

/// A registered dataset source (agency, organisation, or demo).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DatasetSource {
    pub id: String,
    pub name_zh: String,
    pub name_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    /// True for sample/demo sources; never present demo as official.
    #[serde(default)]
    pub demo: bool,
}

impl DatasetSource {
    fn validate(&self) -> CatalogResult<()> {
        require_id("source.id", &self.id)?;
        require_text("source.name_zh", &self.name_zh)?;
        require_text("source.name_en", &self.name_en)
    }
}

/// License and attribution metadata. All fields optional: an unknown
/// license is `cannot_judge`, not an assumed open license.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct License {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spdx_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribution_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribution_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl License {
    pub fn is_known(&self) -> bool {
        self.spdx_id.is_some() || self.name_zh.is_some() || self.name_en.is_some()
    }
}

/// Spatial metadata. `crs` is explicit and required whenever spatial
/// metadata is supplied — never assumed (GeoCRS arrives in a later stage).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpatialMetadata {
    /// [min_lon, min_lat, max_lon, max_lat] in the stated CRS axis order
    /// as registered; validated for ordering and, for CRS84/EPSG:4326,
    /// for lon/lat ranges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bbox: Option<[f64; 4]>,
    pub crs: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geometry_type: Option<String>,
}

impl SpatialMetadata {
    fn validate(&self) -> CatalogResult<()> {
        require_text("spatial.crs", &self.crs)?;
        if let Some([min_x, min_y, max_x, max_y]) = self.bbox {
            let finite = [min_x, min_y, max_x, max_y].iter().all(|v| v.is_finite());
            if !finite || min_x > max_x || min_y > max_y {
                return Err(CatalogError::invalid(
                    "spatial.bbox",
                    "須為有限數值且 min <= max",
                    "must be finite with min <= max",
                ));
            }
            let lonlat = matches!(
                self.crs.trim().to_ascii_uppercase().as_str(),
                "CRS84" | "EPSG:4326" | "OGC:CRS84"
            );
            let out_of_range = !(-180.0..=180.0).contains(&min_x)
                || !(-180.0..=180.0).contains(&max_x)
                || !(-90.0..=90.0).contains(&min_y)
                || !(-90.0..=90.0).contains(&max_y);
            if lonlat && out_of_range {
                return Err(CatalogError::invalid(
                    "spatial.bbox",
                    "CRS84/EPSG:4326 經度須在 -180..180、緯度 -90..90",
                    "CRS84/EPSG:4326 lon must be -180..180, lat -90..90",
                ));
            }
        }
        Ok(())
    }
}

/// Temporal metadata; unknown bounds stay `None` (cannot_judge).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TemporalMetadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
    /// e.g. "hourly" / "daily" / "irregular" as registered, not inferred.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_frequency: Option<String>,
}

impl TemporalMetadata {
    fn validate(&self) -> CatalogResult<()> {
        for (field, value) in [("temporal.start", &self.start), ("temporal.end", &self.end)] {
            if let Some(v) = value {
                if !valid_iso8601(v) {
                    return Err(CatalogError::invalid(
                        field,
                        "須為 ISO 8601 日期或日期時間",
                        "must be an ISO 8601 date or datetime",
                    ));
                }
            }
        }
        if let (Some(s), Some(e)) = (&self.start, &self.end) {
            if s > e {
                return Err(CatalogError::invalid(
                    "temporal",
                    "start 不得晚於 end",
                    "start must not be after end",
                ));
            }
        }
        Ok(())
    }
    pub fn is_known(&self) -> bool {
        self.start.is_some() || self.end.is_some() || self.update_frequency.is_some()
    }
}

/// One tracked version of a dataset, optionally bound to a GeoTrust
/// manifest. `manifest_hash` is derived from the manifest, never typed
/// in by hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DatasetVersion {
    pub version: String,
    /// ISO 8601 release date/datetime as registered.
    pub released_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changelog_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manifest: Option<DatasetManifest>,
}

impl DatasetVersion {
    pub fn manifest_hash(&self) -> Option<String> {
        self.manifest.as_ref().map(|m| m.manifest_hash())
    }
    pub fn to_json(&self) -> Value {
        json!({
            "version": self.version,
            "released_at": self.released_at,
            "changelog_zh": self.changelog_zh,
            "changelog_en": self.changelog_en,
            "manifest": self.manifest,
            "manifest_hash": self.manifest_hash(),
            "integrity_status": if self.manifest.is_some() { "manifest_registered" } else { "cannot_judge" },
        })
    }
}

/// Dataset metadata record (without version history; see [`Catalog`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dataset {
    pub id: String,
    pub title_zh: String,
    pub title_en: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_zh: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_en: Option<String>,
    pub source_id: String,
    #[serde(default)]
    pub license: License,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spatial: Option<SpatialMetadata>,
    #[serde(default)]
    pub temporal: TemporalMetadata,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distribution_url: Option<String>,
    #[serde(default)]
    pub demo: bool,
}

impl Dataset {
    fn validate(&self) -> CatalogResult<()> {
        require_id("dataset.id", &self.id)?;
        require_text("dataset.title_zh", &self.title_zh)?;
        require_text("dataset.title_en", &self.title_en)?;
        require_id("dataset.source_id", &self.source_id)?;
        if let Some(spatial) = &self.spatial {
            spatial.validate()?;
        }
        self.temporal.validate()
    }

    /// Metadata completeness, honestly labelled: missing pieces are
    /// `cannot_judge`, never silently "ok".
    pub fn completeness(&self) -> Value {
        json!({
            "license": if self.license.is_known() { "known" } else { "cannot_judge" },
            "attribution": if self.license.attribution_zh.is_some() || self.license.attribution_en.is_some() { "known" } else { "cannot_judge" },
            "spatial": if self.spatial.is_some() { "known" } else { "cannot_judge" },
            "temporal": if self.temporal.is_known() { "known" } else { "cannot_judge" },
        })
    }
}

/// Outcome of verifying dataset bytes against the catalogued manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VerifyOutcome {
    Verified,
    Mismatch,
    /// No manifest registered for that version: cannot judge, not safe.
    CannotJudge,
}

impl VerifyOutcome {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Mismatch => "mismatch",
            Self::CannotJudge => "cannot_judge",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct DatasetEntry {
    dataset: Dataset,
    versions: Vec<DatasetVersion>,
}

/// In-memory catalog registry. Persistence is out of scope for v0.2.0
/// (restart resets to the seeded demo catalog; stated in README).
#[derive(Debug, Default, Clone)]
pub struct Catalog {
    sources: BTreeMap<String, DatasetSource>,
    datasets: BTreeMap<String, DatasetEntry>,
}

impl Catalog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_source(&mut self, source: DatasetSource) -> CatalogResult<()> {
        source.validate()?;
        if self.sources.contains_key(&source.id) {
            return Err(CatalogError::new(
                "duplicate_source",
                format!("來源 {} 已註冊", source.id),
                format!("source {} already registered", source.id),
            ));
        }
        self.sources.insert(source.id.clone(), source);
        Ok(())
    }

    pub fn register_dataset(&mut self, dataset: Dataset) -> CatalogResult<()> {
        dataset.validate()?;
        if !self.sources.contains_key(&dataset.source_id) {
            return Err(CatalogError::new(
                "unknown_source",
                format!("來源 {} 未註冊，請先註冊來源", dataset.source_id),
                format!(
                    "source {} is not registered; register it first",
                    dataset.source_id
                ),
            ));
        }
        if self.datasets.contains_key(&dataset.id) {
            return Err(CatalogError::new(
                "duplicate_dataset",
                format!("資料集 {} 已註冊", dataset.id),
                format!("dataset {} already registered", dataset.id),
            ));
        }
        self.datasets.insert(
            dataset.id.clone(),
            DatasetEntry {
                dataset,
                versions: Vec::new(),
            },
        );
        Ok(())
    }

    /// Add a version. When `data` is supplied a GeoTrust manifest is
    /// created over those exact bytes and chained to the previous
    /// version's manifest hash. When `manifest` is supplied instead it
    /// must name this dataset and version. Supplying both is rejected
    /// unless they agree.
    pub fn add_version(
        &mut self,
        dataset_id: &str,
        mut version: DatasetVersion,
        data: Option<&[u8]>,
    ) -> CatalogResult<DatasetVersion> {
        require_text("version.version", &version.version)?;
        if !valid_iso8601(&version.released_at) {
            return Err(CatalogError::invalid(
                "version.released_at",
                "須為 ISO 8601 日期或日期時間",
                "must be an ISO 8601 date or datetime",
            ));
        }
        let entry = self.datasets.get_mut(dataset_id).ok_or_else(|| {
            CatalogError::new(
                "unknown_dataset",
                format!("資料集 {dataset_id} 未註冊"),
                format!("dataset {dataset_id} is not registered"),
            )
        })?;
        if entry.versions.iter().any(|v| v.version == version.version) {
            return Err(CatalogError::new(
                "duplicate_version",
                format!("資料集 {dataset_id} 版本 {} 已存在", version.version),
                format!(
                    "dataset {dataset_id} version {} already exists",
                    version.version
                ),
            ));
        }
        let previous = entry.versions.last().and_then(|v| v.manifest_hash());
        if let Some(bytes) = data {
            let license_label = entry
                .dataset
                .license
                .spdx_id
                .clone()
                .or_else(|| entry.dataset.license.name_en.clone())
                .unwrap_or_else(|| "cannot_judge".to_string());
            let created = DatasetManifest::create(
                dataset_id,
                &version.version,
                &entry.dataset.source_id,
                &license_label,
                bytes,
                previous,
            );
            if let Some(supplied) = &version.manifest {
                if supplied != &created {
                    return Err(CatalogError::new(
                        "manifest_mismatch",
                        "提供的 manifest 與資料內容計算結果不一致",
                        "supplied manifest does not match the manifest computed from data",
                    ));
                }
            }
            version.manifest = Some(created);
        } else if let Some(manifest) = &version.manifest {
            if manifest.dataset_id != dataset_id || manifest.version != version.version {
                return Err(CatalogError::new(
                    "manifest_mismatch",
                    "manifest 的 dataset_id/version 與目錄紀錄不一致",
                    "manifest dataset_id/version does not match the catalog record",
                ));
            }
        }
        entry.versions.push(version.clone());
        Ok(version)
    }

    /// Verify bytes against a version's manifest (latest when `version`
    /// is `None`). No manifest or no version -> `CannotJudge`.
    pub fn verify(
        &self,
        dataset_id: &str,
        version: Option<&str>,
        data: &[u8],
    ) -> CatalogResult<VerifyOutcome> {
        let entry = self.datasets.get(dataset_id).ok_or_else(|| {
            CatalogError::new(
                "unknown_dataset",
                format!("資料集 {dataset_id} 未註冊"),
                format!("dataset {dataset_id} is not registered"),
            )
        })?;
        let found = match version {
            Some(v) => entry.versions.iter().find(|x| x.version == v),
            None => entry.versions.last(),
        };
        Ok(match found.and_then(|v| v.manifest.as_ref()) {
            None => VerifyOutcome::CannotJudge,
            Some(manifest) if manifest.verify(data) => VerifyOutcome::Verified,
            Some(_) => VerifyOutcome::Mismatch,
        })
    }

    /// Verify the provenance hash chain across all manifest-bearing
    /// versions of a dataset. Fewer than one manifest -> `CannotJudge`.
    pub fn verify_chain(&self, dataset_id: &str) -> CatalogResult<VerifyOutcome> {
        let entry = self.datasets.get(dataset_id).ok_or_else(|| {
            CatalogError::new(
                "unknown_dataset",
                format!("資料集 {dataset_id} 未註冊"),
                format!("dataset {dataset_id} is not registered"),
            )
        })?;
        let manifests: Vec<DatasetManifest> = entry
            .versions
            .iter()
            .filter_map(|v| v.manifest.clone())
            .collect();
        if manifests.is_empty() {
            return Ok(VerifyOutcome::CannotJudge);
        }
        // The first catalogued manifest may itself chain to an external
        // anchor; pass it through so an anchored start still verifies.
        let anchor = manifests[0].previous.clone();
        Ok(if geotrust::verify_chain(&manifests, anchor.as_deref()) {
            VerifyOutcome::Verified
        } else {
            VerifyOutcome::Mismatch
        })
    }

    pub fn sources(&self) -> Vec<&DatasetSource> {
        self.sources.values().collect()
    }

    pub fn source(&self, id: &str) -> Option<&DatasetSource> {
        self.sources.get(id)
    }

    /// Search datasets by free text (id/title/keywords, case-insensitive),
    /// source id, and/or bbox intersection. A dataset with unknown bbox
    /// never matches a bbox query (cannot judge its extent).
    pub fn search(
        &self,
        query: Option<&str>,
        source_id: Option<&str>,
        bbox: Option<[f64; 4]>,
    ) -> Vec<Value> {
        self.datasets
            .values()
            .filter(|entry| {
                let d = &entry.dataset;
                if let Some(s) = source_id {
                    if d.source_id != s {
                        return false;
                    }
                }
                if let Some(q) = query.map(str::trim).filter(|q| !q.is_empty()) {
                    let q = q.to_lowercase();
                    let hit = d.id.to_lowercase().contains(&q)
                        || d.title_zh.to_lowercase().contains(&q)
                        || d.title_en.to_lowercase().contains(&q)
                        || d.keywords.iter().any(|k| k.to_lowercase().contains(&q));
                    if !hit {
                        return false;
                    }
                }
                if let Some([min_x, min_y, max_x, max_y]) = bbox {
                    match d.spatial.as_ref().and_then(|s| s.bbox) {
                        Some([a, b, c, e]) => {
                            if c < min_x || a > max_x || e < min_y || b > max_y {
                                return false;
                            }
                        }
                        None => return false,
                    }
                }
                true
            })
            .map(|entry| self.summary_json(entry))
            .collect()
    }

    fn summary_json(&self, entry: &DatasetEntry) -> Value {
        let d = &entry.dataset;
        let latest = entry.versions.last();
        json!({
            "id": d.id,
            "title_zh": d.title_zh,
            "title_en": d.title_en,
            "description_zh": d.description_zh,
            "description_en": d.description_en,
            "source_id": d.source_id,
            "source": self.sources.get(&d.source_id),
            "license": d.license,
            "spatial": d.spatial,
            "temporal": d.temporal,
            "keywords": d.keywords,
            "format": d.format,
            "distribution_url": d.distribution_url,
            "demo": d.demo,
            "completeness": d.completeness(),
            "version_count": entry.versions.len(),
            "latest_version": latest.map(|v| v.version.clone()),
            "latest_manifest_hash": latest.and_then(|v| v.manifest_hash()),
            "integrity_status": match latest {
                Some(v) if v.manifest.is_some() => "manifest_registered",
                _ => "cannot_judge",
            },
        })
    }

    /// Full record including version history, or `None` if unregistered.
    pub fn dataset_json(&self, id: &str) -> Option<Value> {
        let entry = self.datasets.get(id)?;
        let mut value = self.summary_json(entry);
        value["versions"] = json!(entry
            .versions
            .iter()
            .map(|v| v.to_json())
            .collect::<Vec<_>>());
        value["chain_status"] = json!(self
            .verify_chain(id)
            .map(|o| o.as_str())
            .unwrap_or("cannot_judge"));
        Some(value)
    }

    pub fn dataset_count(&self) -> usize {
        self.datasets.len()
    }
    pub fn source_count(&self) -> usize {
        self.sources.len()
    }
}

// Seeded demo catalog: one clearly-labelled demo source + dataset that
// mirrors the OGC demo collection. Sample data only, not official.
// Temporal extent is unknown on purpose -> `cannot_judge`.

/// Six-module registry (catalog/modules.json) seeded into GeoCatalog:
/// foundation / water / disaster / transport / livelihood / public-works.
/// No repository is deleted; each entry links to its GitHub repo.
pub const MODULES_JSON: &str = include_str!("../../../catalog/modules.json");

fn register_modules(catalog: &mut Catalog) {
    let Ok(v) = serde_json::from_str::<Value>(MODULES_JSON) else {
        return;
    };
    let Some(modules) = v["modules"].as_array() else {
        return;
    };
    for m in modules {
        let (Some(id), Some(zh), Some(en)) = (
            m["id"].as_str(),
            m["name_zh"].as_str(),
            m["name_en"].as_str(),
        ) else {
            continue;
        };
        let _ = catalog.register_source(DatasetSource {
            id: format!("module-{id}"),
            name_zh: format!("六大模組：{zh}"),
            name_en: format!("Six-module group: {en}"),
            organization_zh: Some("創作者 HHHuang".into()),
            organization_en: Some("Creator HHHuang".into()),
            homepage: Some("https://thorughbred78ai-svg.github.io/".into()),
            demo: false,
        });
        let Some(repos) = m["repos"].as_array() else {
            continue;
        };
        for r in repos {
            let (Some(name), Some(url)) = (r["name"].as_str(), r["url"].as_str()) else {
                continue;
            };
            let desc = r["description"].as_str().unwrap_or("");
            let _ = catalog.register_dataset(Dataset {
                id: name.to_string(),
                title_zh: name.to_string(),
                title_en: name.to_string(),
                description_zh: Some(format!("{zh}模組公開 MIT 專案。{desc}")),
                description_en: Some(format!("{en} module public MIT project. {desc}")),
                source_id: format!("module-{id}"),
                license: License {
                    spdx_id: Some("MIT".into()),
                    name_zh: Some("MIT 授權".into()),
                    name_en: Some("MIT License".into()),
                    attribution_zh: Some("創作者 HHHuang".into()),
                    attribution_en: Some("Creator HHHuang".into()),
                    url: None,
                },
                spatial: None,
                temporal: TemporalMetadata::default(),
                keywords: vec![
                    id.to_string(),
                    zh.to_string(),
                    en.to_string(),
                    "module".into(),
                ],
                format: Some("GitHub repository".into()),
                distribution_url: Some(url.to_string()),
                demo: false,
            });
        }
    }
}

pub fn demo_catalog() -> Catalog {
    let mut catalog = Catalog::new();
    let _ = catalog.register_source(DatasetSource {
        id: "demo-source".into(),
        name_zh: "示範來源（範例，非官方機關）".into(),
        name_en: "Demo source (sample, not an official agency)".into(),
        organization_zh: None,
        organization_en: None,
        homepage: None,
        demo: true,
    });
    let _ = catalog.register_dataset(Dataset {
        id: "demo-stations".into(),
        title_zh: "示範站點（範例資料，非官方）".into(),
        title_en: "Demo stations (sample data, not official)".into(),
        description_zh: Some(
            "GeoCatalog 示範資料集，與 OGC 示範 collection 對應；非任何機關即時資料。".into(),
        ),
        description_en: Some(
            "GeoCatalog demo dataset mirroring the OGC demo collection; not live agency data."
                .into(),
        ),
        source_id: "demo-source".into(),
        license: License {
            spdx_id: Some("MIT".into()),
            name_zh: Some("MIT 授權".into()),
            name_en: Some("MIT License".into()),
            attribution_zh: Some("創作者 HHHuang（示範資料）".into()),
            attribution_en: Some("Creator HHHuang (demo data)".into()),
            url: None,
        },
        spatial: Some(SpatialMetadata {
            bbox: Some([119.0, 21.5, 122.5, 25.5]),
            crs: "CRS84".into(),
            geometry_type: Some("Point".into()),
        }),
        temporal: TemporalMetadata::default(),
        keywords: vec!["demo".into(), "stations".into(), "示範".into()],
        format: Some("GeoJSON".into()),
        distribution_url: Some("/ogc/collections/demo-stations/items".into()),
        demo: true,
    });
    let _ = catalog.add_version(
        "demo-stations",
        DatasetVersion {
            version: "1".into(),
            released_at: "2026-12-27".into(),
            changelog_zh: Some("示範版本 1（範例 payload 的 GeoTrust manifest）".into()),
            changelog_en: Some("Demo version 1 (GeoTrust manifest over the sample payload)".into()),
            manifest: None,
        },
        Some(DEMO_PAYLOAD),
    );
    register_modules(&mut catalog);
    catalog
}

/// Exact bytes the demo version-1 manifest covers. Labelled sample data.
pub const DEMO_PAYLOAD: &[u8] = b"demo-stations sample payload v1 (not official data)";

#[cfg(test)]
mod tests {
    use super::*;

    fn source(id: &str) -> DatasetSource {
        DatasetSource {
            id: id.into(),
            name_zh: "測試來源".into(),
            name_en: "Test source".into(),
            organization_zh: None,
            organization_en: None,
            homepage: None,
            demo: false,
        }
    }

    fn dataset(id: &str, source_id: &str) -> Dataset {
        Dataset {
            id: id.into(),
            title_zh: "測試資料集".into(),
            title_en: "Test dataset".into(),
            description_zh: None,
            description_en: None,
            source_id: source_id.into(),
            license: License::default(),
            spatial: None,
            temporal: TemporalMetadata::default(),
            keywords: vec!["flood".into()],
            format: None,
            distribution_url: None,
            demo: false,
        }
    }

    fn version(v: &str) -> DatasetVersion {
        DatasetVersion {
            version: v.into(),
            released_at: "2026-12-27".into(),
            changelog_zh: None,
            changelog_en: None,
            manifest: None,
        }
    }

    #[test]
    fn register_and_duplicate_rules() {
        let mut c = Catalog::new();
        // Dataset before its source is rejected, never auto-created.
        assert_eq!(
            c.register_dataset(dataset("d1", "s1")).unwrap_err().code,
            "unknown_source"
        );
        c.register_source(source("s1")).unwrap();
        assert_eq!(
            c.register_source(source("s1")).unwrap_err().code,
            "duplicate_source"
        );
        c.register_dataset(dataset("d1", "s1")).unwrap();
        assert_eq!(
            c.register_dataset(dataset("d1", "s1")).unwrap_err().code,
            "duplicate_dataset"
        );
        assert_eq!(c.source_count(), 1);
        assert_eq!(c.dataset_count(), 1);
    }

    #[test]
    fn unknown_metadata_is_cannot_judge() {
        let mut c = Catalog::new();
        c.register_source(source("s1")).unwrap();
        c.register_dataset(dataset("d1", "s1")).unwrap();
        let v = c.dataset_json("d1").unwrap();
        assert_eq!(v["completeness"]["license"], "cannot_judge");
        assert_eq!(v["completeness"]["spatial"], "cannot_judge");
        assert_eq!(v["completeness"]["temporal"], "cannot_judge");
        assert_eq!(v["integrity_status"], "cannot_judge");
        assert_eq!(v["chain_status"], "cannot_judge");
        // No version/manifest: verify cannot judge, never "verified".
        assert_eq!(
            c.verify("d1", None, b"x").unwrap(),
            VerifyOutcome::CannotJudge
        );
    }

    #[test]
    fn version_manifest_chain_and_verify() {
        let mut c = Catalog::new();
        c.register_source(source("s1")).unwrap();
        c.register_dataset(dataset("d1", "s1")).unwrap();
        let v1 = c
            .add_version("d1", version("1"), Some(b"payload-1"))
            .unwrap();
        let v2 = c
            .add_version("d1", version("2"), Some(b"payload-2"))
            .unwrap();
        // GeoTrust integration: v2 manifest chains to v1 manifest hash.
        assert_eq!(
            v2.manifest.as_ref().unwrap().previous.as_deref(),
            v1.manifest_hash().as_deref()
        );
        assert_eq!(c.verify_chain("d1").unwrap(), VerifyOutcome::Verified);
        assert_eq!(
            c.verify("d1", Some("1"), b"payload-1").unwrap(),
            VerifyOutcome::Verified
        );
        assert_eq!(
            c.verify("d1", None, b"payload-2").unwrap(),
            VerifyOutcome::Verified
        );
        assert_eq!(
            c.verify("d1", None, b"tampered").unwrap(),
            VerifyOutcome::Mismatch
        );
        assert_eq!(
            c.add_version("d1", version("2"), None).unwrap_err().code,
            "duplicate_version"
        );
        let v = c.dataset_json("d1").unwrap();
        assert_eq!(v["latest_version"], "2");
        assert_eq!(v["version_count"], 2);
        assert_eq!(v["chain_status"], "verified");
    }

    #[test]
    fn supplied_manifest_must_match_record() {
        let mut c = Catalog::new();
        c.register_source(source("s1")).unwrap();
        c.register_dataset(dataset("d1", "s1")).unwrap();
        let mut bad = version("1");
        bad.manifest = Some(DatasetManifest::create(
            "other", "1", "s1", "MIT", b"x", None,
        ));
        assert_eq!(
            c.add_version("d1", bad, None).unwrap_err().code,
            "manifest_mismatch"
        );
        // Data + disagreeing manifest is also rejected.
        let mut bad2 = version("1");
        bad2.manifest = Some(DatasetManifest::create("d1", "1", "s1", "MIT", b"y", None));
        assert_eq!(
            c.add_version("d1", bad2, Some(b"x")).unwrap_err().code,
            "manifest_mismatch"
        );
    }

    #[test]
    fn validation_rejects_bad_spatial_temporal_ids() {
        let mut c = Catalog::new();
        c.register_source(source("s1")).unwrap();
        let mut d = dataset("bad id!", "s1");
        assert_eq!(
            c.register_dataset(d.clone()).unwrap_err().code,
            "invalid_field"
        );
        d.id = "d1".into();
        d.spatial = Some(SpatialMetadata {
            bbox: Some([122.0, 25.0, 121.0, 24.0]),
            crs: "CRS84".into(),
            geometry_type: None,
        });
        assert!(c.register_dataset(d.clone()).is_err());
        d.spatial = Some(SpatialMetadata {
            bbox: Some([121.0, 24.0, 200.0, 25.0]),
            crs: "EPSG:4326".into(),
            geometry_type: None,
        });
        assert!(c.register_dataset(d.clone()).is_err());
        // Projected CRS coordinates are not forced into lon/lat ranges,
        // but the CRS must be stated explicitly.
        d.spatial = Some(SpatialMetadata {
            bbox: Some([250000.0, 2650000.0, 260000.0, 2660000.0]),
            crs: "EPSG:3826".into(),
            geometry_type: None,
        });
        d.temporal = TemporalMetadata {
            start: Some("2026-13-01".into()),
            end: None,
            update_frequency: None,
        };
        assert!(c.register_dataset(d.clone()).is_err());
        d.temporal.start = Some("2026-01-01".into());
        d.temporal.end = Some("2025-01-01".into());
        assert!(c.register_dataset(d.clone()).is_err());
        d.temporal.end = Some("2026-12-31".into());
        c.register_dataset(d).unwrap();
    }

    #[test]
    fn search_filters_text_source_bbox() {
        let c = demo_catalog();
        assert!(c.search(None, None, None).len() > 50);
        assert_eq!(c.search(Some("DEMO"), None, None).len(), 1);
        assert_eq!(c.search(Some("示範"), None, None).len(), 1);
        assert_eq!(c.search(Some("nope"), None, None).len(), 0);
        assert_eq!(c.search(None, Some("demo-source"), None).len(), 1);
        assert_eq!(c.search(None, Some("other"), None).len(), 0);
        assert_eq!(
            c.search(None, None, Some([121.0, 24.5, 122.0, 25.5])).len(),
            1
        );
        assert_eq!(c.search(None, None, Some([0.0, 0.0, 1.0, 1.0])).len(), 0);
    }

    #[test]
    fn demo_catalog_is_labelled_and_verifiable() {
        let c = demo_catalog();
        let v = c.dataset_json("demo-stations").unwrap();
        assert_eq!(v["demo"], true);
        assert_eq!(v["source"]["demo"], true);
        assert_eq!(v["completeness"]["license"], "known");
        assert_eq!(v["completeness"]["temporal"], "cannot_judge");
        assert_eq!(v["integrity_status"], "manifest_registered");
        assert_eq!(
            c.verify("demo-stations", None, DEMO_PAYLOAD).unwrap(),
            VerifyOutcome::Verified
        );
        assert_eq!(
            c.verify("demo-stations", None, b"forged").unwrap(),
            VerifyOutcome::Mismatch
        );
    }

    #[test]
    fn iso8601_shape() {
        assert!(valid_iso8601("2026-12-27"));
        assert!(valid_iso8601("2026-12-27T20:14:47+08:00"));
        assert!(!valid_iso8601("2026/12/27"));
        assert!(!valid_iso8601("2026-13-01"));
        assert!(!valid_iso8601(""));
    }
}
