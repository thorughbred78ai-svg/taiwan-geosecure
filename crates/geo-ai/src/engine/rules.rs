use crate::models::{GeoAIRequest, RiskLevel};

#[derive(Debug, Clone)]
pub struct RuleResult {
    pub risk_level: RiskLevel,
    pub classification: String,
    pub reasoning: String,
    pub confidence: f32,
}

// 將文字切分成獨立語句，避免否定語意跨句影響
fn split_clauses(text: &str) -> Vec<&str> {
    text.split(|c| {
        matches!(
            c,
            '，' | ',' | '。' | '；' | ';' | '！' | '!' | '？' | '?' | '\n'
        )
    })
    .collect()
}

// 判斷關鍵字是否受到前方否定語意影響
fn contains_unnegated(text: &str, keywords: &[&str]) -> bool {
    let negations = [
        "尚未發生",
        "尚未出現",
        "未發生",
        "未發現",
        "未出現",
        "未見",
        "並未",
        "沒有",
        "並無",
        "無",
    ];

    split_clauses(text).iter().any(|clause| {
        keywords.iter().any(|keyword| {
            clause.match_indices(keyword).any(|(index, _)| {
                let prefix = &clause[..index];

                !negations.iter().any(|negation| prefix.contains(negation))
            })
        })
    })
}

pub fn classify(request: &GeoAIRequest) -> Option<RuleResult> {
    let text = format!("{} {}", request.event_type, request.description).to_lowercase();

    // Critical：重大災害及生命安全風險
    let critical_keywords = ["潰堤", "堤防破裂", "嚴重淹水", "危及生命", "大量撤離"];

    if contains_unnegated(&text, &critical_keywords) {
        return Some(RuleResult {
            risk_level: RiskLevel::Critical,
            classification: "critical_flood".into(),
            reasoning: "偵測到重大水災或生命安全風險".into(),
            confidence: 0.95,
        });
    }

    // High：高度水災風險
    let high_keywords = [
        "河川溢流",
        "洪水",
        "土石流",
        "山崩",
        "淹水",
        "積淹水",
        "積水",
        "道路積水",
        "路面積水",
        "排水不及",
    ];

    if contains_unnegated(&text, &high_keywords) {
        return Some(RuleResult {
            risk_level: RiskLevel::High,
            classification: "high_flood_risk".into(),
            reasoning: "偵測到高度水災風險描述".into(),
            confidence: 0.85,
        });
    }

    // Medium：潛在水災風險
    let medium_keywords = ["豪雨", "大雨", "強降雨", "水位上升", "排水異常", "低窪地區"];

    if contains_unnegated(&text, &medium_keywords) {
        return Some(RuleResult {
            risk_level: RiskLevel::Medium,
            classification: "potential_flood_risk".into(),
            reasoning: "偵測到可能形成水災的環境條件".into(),
            confidence: 0.70,
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(description: &str) -> GeoAIRequest {
        GeoAIRequest {
            event_id: None,
            event_type: String::new(),
            description: description.into(),
            latitude: None,
            longitude: None,
            source: None,
        }
    }

    #[test]
    fn detects_critical_flood() {
        let result = classify(&request("堤防破裂，危及生命"));
        assert!(matches!(result.unwrap().risk_level, RiskLevel::Critical));
    }

    #[test]
    fn detects_high_flood_risk() {
        let result = classify(&request("目前發生河川溢流"));
        assert!(matches!(result.unwrap().risk_level, RiskLevel::High));
    }

    #[test]
    fn detects_medium_flood_risk() {
        let result = classify(&request("目前持續豪雨"));
        assert!(matches!(result.unwrap().risk_level, RiskLevel::Medium));
    }

    #[test]
    fn ignores_unrelated_events() {
        assert!(classify(&request("今日天氣晴朗")).is_none());
    }

    #[test]
    fn ignores_negated_flood() {
        assert!(classify(&request("目前沒有淹水")).is_none());
    }

    #[test]
    fn ignores_negated_river_overflow() {
        assert!(classify(&request("尚未發生河川溢流")).is_none());
    }

    #[test]
    fn ignores_negated_landslide() {
        assert!(classify(&request("未發現土石流")).is_none());
    }

    #[test]
    fn detects_positive_event_after_negated_clause() {
        let result = classify(&request("目前沒有淹水，但下游道路積水"));

        assert!(matches!(result.unwrap().risk_level, RiskLevel::High));
    }
}
