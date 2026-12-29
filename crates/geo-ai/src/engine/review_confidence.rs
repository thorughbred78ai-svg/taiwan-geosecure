/// 本機 AI 複核的語意信心訊號
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalReviewSignal {
    /// 複核內容清楚，沒有明確的不確定訊號
    Clear,

    /// 明確表示資訊不足
    InsufficientInformation,

    /// 明確表示無法判斷
    UnableToDetermine,

    /// 明確表示需要更多資料
    MoreDataRequired,
}

/// 評估本機模型複核文字。
///
/// 這是保守的字詞規則，不代表完整中文語意理解。
/// 只接受已通過 validate_review() 的文字。
pub fn assess_local_review(text: &str) -> LocalReviewSignal {
    let normalized = text.trim();

    if normalized.is_empty() {
        return LocalReviewSignal::InsufficientInformation;
    }

    if ["資訊不足", "資料不足", "缺乏足夠資訊", "缺少必要資料"]
        .iter()
        .any(|keyword| normalized.contains(keyword))
    {
        return LocalReviewSignal::InsufficientInformation;
    }

    if ["無法確認", "無法判斷", "尚無法判定", "目前不能判斷"]
        .iter()
        .any(|keyword| normalized.contains(keyword))
    {
        return LocalReviewSignal::UnableToDetermine;
    }

    if ["需要更多資料", "需要補充資料", "仍需進一步調查"]
        .iter()
        .any(|keyword| normalized.contains(keyword))
    {
        return LocalReviewSignal::MoreDataRequired;
    }

    LocalReviewSignal::Clear
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_insufficient_information() {
        assert_eq!(
            assess_local_review("目前資訊不足，無法確認事件狀況。"),
            LocalReviewSignal::InsufficientInformation
        );
    }

    #[test]
    fn detects_unable_to_determine() {
        assert_eq!(
            assess_local_review("目前無法判斷實際災害程度。"),
            LocalReviewSignal::UnableToDetermine
        );
    }

    #[test]
    fn detects_need_for_more_data() {
        assert_eq!(
            assess_local_review("需要更多資料才能完成複核。"),
            LocalReviewSignal::MoreDataRequired
        );
    }

    #[test]
    fn accepts_clear_response_with_possible() {
        assert_eq!(
            assess_local_review("可能持續降雨，已有監測資料支持。"),
            LocalReviewSignal::Clear
        );
    }

    #[test]
    fn accepts_normal_response() {
        assert_eq!(
            assess_local_review("此事件屬於水災風險，建議持續監控。"),
            LocalReviewSignal::Clear
        );
    }

    #[test]
    fn handles_empty_text_conservatively() {
        assert_eq!(
            assess_local_review("   "),
            LocalReviewSignal::InsufficientInformation
        );
    }
}
