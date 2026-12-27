//! OGC API Features core types (OGC 17-069r3, Part 1: Core).
//! OGC API Features 核心型別：collections、GeoJSON features、bbox/分頁查詢。
//! Creator: HHHuang. License: MIT.
//!
//! Conformance is claimed only for what is implemented here: Core,
//! GeoJSON, and the landing/collections/items resources built on these
//! types in the server crate. Axis order is lon,lat (CRS84) throughout.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const CONFORMANCE: &[&str] = &[
    "http://www.opengis.net/spec/ogcapi-features-1/1.0/conf/core",
    "http://www.opengis.net/spec/ogcapi-features-1/1.0/conf/oas30",
    "http://www.opengis.net/spec/ogcapi-features-1/1.0/conf/geojson",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collection {
    pub id: String,
    pub title: String,
    pub title_en: String,
    pub description: String,
    pub description_en: String,
    /// [min_lon, min_lat, max_lon, max_lat] in CRS84, if known.
    pub extent_bbox: Option<[f64; 4]>,
}

impl Collection {
    pub fn to_json(&self, base: &str) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "title_en": self.title_en,
            "description": self.description,
            "description_en": self.description_en,
            "itemType": "feature",
            "crs": ["http://www.opengis.net/def/crs/OGC/1.3/CRS84"],
            "extent": self.extent_bbox.map(|b| json!({"spatial": {"bbox": [b]}})),
            "links": [{
                "href": format!("{base}/ogc/collections/{}/items", self.id),
                "rel": "items",
                "type": "application/geo+json"
            }]
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Feature {
    pub id: String,
    /// GeoJSON geometry object, or null when coordinates are unknown
    /// (never fabricate a position).
    pub geometry: Value,
    pub properties: Value,
}

impl Feature {
    pub fn point(id: &str, lon: f64, lat: f64, properties: Value) -> Self {
        Self {
            id: id.into(),
            geometry: json!({"type": "Point", "coordinates": [lon, lat]}),
            properties,
        }
    }
    pub fn to_json(&self) -> Value {
        json!({
            "type": "Feature",
            "id": self.id,
            "geometry": self.geometry,
            "properties": self.properties
        })
    }
    pub fn lon_lat(&self) -> Option<(f64, f64)> {
        let c = self.geometry.get("coordinates")?.as_array()?;
        Some((c.first()?.as_f64()?, c.get(1)?.as_f64()?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bbox(pub [f64; 4]);

impl Bbox {
    /// Parse "minLon,minLat,maxLon,maxLat"; rejects inverted ranges.
    pub fn parse(raw: &str) -> Option<Self> {
        let parts: Vec<f64> = raw
            .split(',')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        if parts.len() != 4 {
            return None;
        }
        let b = [parts[0], parts[1], parts[2], parts[3]];
        if b[0] > b[2] || b[1] > b[3] {
            return None;
        }
        Some(Self(b))
    }
    pub fn contains(&self, lon: f64, lat: f64) -> bool {
        lon >= self.0[0] && lon <= self.0[2] && lat >= self.0[1] && lat <= self.0[3]
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PageQuery {
    pub limit: usize,
    pub offset: usize,
    pub bbox: Option<Bbox>,
}

impl PageQuery {
    pub fn new(limit: Option<usize>, offset: Option<usize>, bbox: Option<Bbox>) -> Self {
        Self {
            limit: limit.unwrap_or(100).clamp(1, 1000),
            offset: offset.unwrap_or(0),
            bbox,
        }
    }
}

/// Filter by bbox (features without geometry are excluded from bbox
/// queries, included otherwise), then paginate. Returns
/// (page, number_matched).
pub fn query_features<'a>(features: &'a [Feature], q: &PageQuery) -> (Vec<&'a Feature>, usize) {
    let filtered: Vec<&Feature> = features
        .iter()
        .filter(|f| match q.bbox {
            None => true,
            Some(b) => f
                .lon_lat()
                .map(|(lon, lat)| b.contains(lon, lat))
                .unwrap_or(false),
        })
        .collect();
    let matched = filtered.len();
    let page = filtered.into_iter().skip(q.offset).take(q.limit).collect();
    (page, matched)
}

pub fn feature_collection_json(
    page: &[&Feature],
    matched: usize,
    base: &str,
    collection: &str,
    q: &PageQuery,
) -> Value {
    let mut links = vec![json!({
        "href": format!("{base}/ogc/collections/{collection}/items"),
        "rel": "self", "type": "application/geo+json"
    })];
    if q.offset + page.len() < matched {
        links.push(json!({
            "href": format!("{base}/ogc/collections/{collection}/items?limit={}&offset={}", q.limit, q.offset + q.limit),
            "rel": "next", "type": "application/geo+json"
        }));
    }
    json!({
        "type": "FeatureCollection",
        "features": page.iter().map(|f| f.to_json()).collect::<Vec<_>>(),
        "numberMatched": matched,
        "numberReturned": page.len(),
        "links": links
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feats() -> Vec<Feature> {
        vec![
            Feature::point("a", 121.5, 25.0, json!({"name": "Taipei"})),
            Feature::point("b", 120.9, 23.5, json!({"name": "Chiayi"})),
            Feature {
                id: "c".into(),
                geometry: Value::Null,
                properties: json!({}),
            },
        ]
    }

    #[test]
    fn bbox_parse_and_filter() {
        assert!(Bbox::parse("121,24,122,26").is_some());
        assert!(Bbox::parse("122,24,121,26").is_none());
        assert!(Bbox::parse("x,y").is_none());
        let q = PageQuery::new(None, None, Bbox::parse("121,24,122,26"));
        let f = feats();
        let (page, matched) = query_features(&f, &q);
        assert_eq!(matched, 1);
        assert_eq!(page[0].id, "a");
    }

    #[test]
    fn pagination_and_null_geometry() {
        let q = PageQuery::new(Some(2), Some(2), None);
        let f = feats();
        let (page, matched) = query_features(&f, &q);
        assert_eq!(matched, 3);
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].id, "c");
        let v = feature_collection_json(&page, matched, "", "demo", &q);
        assert_eq!(v["numberMatched"], 3);
        assert_eq!(v["features"][0]["geometry"], Value::Null);
    }

    #[test]
    fn limit_clamped() {
        assert_eq!(PageQuery::new(Some(99999), None, None).limit, 1000);
        assert_eq!(PageQuery::new(Some(0), None, None).limit, 1);
    }
}
