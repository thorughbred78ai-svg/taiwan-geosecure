use crate::domains::{DomainId, ALL_DOMAINS};
use crate::models::GeoAIRequest;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainCandidate {
    pub domain: DomainId,
    pub matched_keywords: Vec<String>,
}

pub fn detect_domains(request: &GeoAIRequest) -> Vec<DomainCandidate> {
    let text = format!("{} {}", request.event_type, request.description);

    let rules: &[(DomainId, &[&str])] = &[
        (
            DomainId::Civil,
            &["物價", "食品安全", "住宅", "醫療", "社會福利"],
        ),
        (
            DomainId::Water,
            &["水庫", "缺水", "地下水", "再生水", "供水", "水質"],
        ),
        (
            DomainId::Flood,
            &[
                "淹水",
                "積水",
                "洪水",
                "豪雨",
                "河川溢流",
                "土石流",
                "排水",
                "滯洪",
            ],
        ),
        (
            DomainId::Earthquake,
            &["地震", "震度", "餘震", "土壤液化", "地滑"],
        ),
        (
            DomainId::Typhoon,
            &["颱風", "強風", "暴風", "侵襲機率", "氣象警報"],
        ),
        (
            DomainId::Traffic,
            &[
                "交通事故",
                "道路中斷",
                "道路積水",
                "交通壅塞",
                "公車",
                "捷運",
            ],
        ),
        (
            DomainId::Construction,
            &["公共工程", "施工", "工程進度", "工程品質"],
        ),
        (
            DomainId::Population,
            &["人口密度", "避難人口", "撤離", "弱勢族群"],
        ),
        (DomainId::Energy, &["停電", "供電", "電網", "再生能源"]),
        (
            DomainId::Utilities,
            &["自來水", "天然氣", "通信中斷", "公共設施中斷"],
        ),
        (
            DomainId::Environment,
            &["空氣污染", "水污染", "廢棄物", "土壤污染"],
        ),
        (
            DomainId::Economy,
            &["供應鏈", "農業", "能源價格", "物資供應"],
        ),
        (
            DomainId::PublicSafety,
            &["火災", "重大事故", "公共安全", "災害應變"],
        ),
    ];

    let mut candidates = Vec::new();

    for (domain, keywords) in rules {
        let matched: Vec<String> = keywords
            .iter()
            .filter(|keyword| text.contains(**keyword))
            .map(|keyword| keyword.to_string())
            .collect();

        if !matched.is_empty() {
            candidates.push(DomainCandidate {
                domain: *domain,
                matched_keywords: matched,
            });
        }
    }

    // 僅保留已登錄領域，避免產生不存在的領域
    candidates.retain(|candidate| ALL_DOMAINS.iter().any(|info| info.id == candidate.domain));

    candidates
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(description: &str) -> GeoAIRequest {
        GeoAIRequest {
            event_id: None,
            event_type: "事件".into(),
            description: description.into(),
            latitude: None,
            longitude: None,
            source: None,
        }
    }

    #[test]
    fn detects_typhoon_flood_and_traffic() {
        let results = detect_domains(&request("颱風帶來豪雨，下游道路積水"));

        assert!(results.iter().any(|r| r.domain == DomainId::Typhoon));
        assert!(results.iter().any(|r| r.domain == DomainId::Flood));
        assert!(results.iter().any(|r| r.domain == DomainId::Traffic));
    }

    #[test]
    fn detects_energy_and_utilities() {
        let results = detect_domains(&request("颱風造成停電及自來水供應中斷"));

        assert!(results.iter().any(|r| r.domain == DomainId::Energy));
        assert!(results.iter().any(|r| r.domain == DomainId::Utilities));
    }

    #[test]
    fn ignores_unrelated_events() {
        let results = detect_domains(&request("今日天氣晴朗"));

        assert!(results.is_empty());
    }

    #[test]
    fn records_matched_keywords() {
        let results = detect_domains(&request("目前發生淹水"));

        let flood = results
            .iter()
            .find(|r| r.domain == DomainId::Flood)
            .unwrap();

        assert!(flood.matched_keywords.contains(&"淹水".to_string()));
    }
}
