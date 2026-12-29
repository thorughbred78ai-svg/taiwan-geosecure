#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewValidationError {
    EmptyResponse,
    ResponseTooLong,
    ContainsControlCharacters,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewValidation {
    pub accepted: bool,
    pub error: Option<ReviewValidationError>,
    pub normalized: Option<String>,
}

const MAX_REVIEW_LENGTH: usize = 2000;

/// 驗證 AI 複核文字。
///
/// 此函式只驗證輸出格式，不判斷 AI 意見是否正確，
/// 也不允許 AI 修改 Rust 風險決策。
pub fn validate_review(input: &str) -> ReviewValidation {
    let normalized = input.trim();

    if normalized.is_empty() {
        return rejected(ReviewValidationError::EmptyResponse);
    }

    if normalized.chars().count() > MAX_REVIEW_LENGTH {
        return rejected(ReviewValidationError::ResponseTooLong);
    }

    if normalized
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
    {
        return rejected(ReviewValidationError::ContainsControlCharacters);
    }

    ReviewValidation {
        accepted: true,
        error: None,
        normalized: Some(normalized.to_string()),
    }
}

fn rejected(error: ReviewValidationError) -> ReviewValidation {
    ReviewValidation {
        accepted: false,
        error: Some(error),
        normalized: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_review() {
        let result = validate_review("  此事件屬於水災風險。  ");

        assert!(result.accepted);
        assert_eq!(result.normalized.as_deref(), Some("此事件屬於水災風險。"));
    }

    #[test]
    fn rejects_empty_review() {
        let result = validate_review(" \n\t ");

        assert!(!result.accepted);
        assert_eq!(result.error, Some(ReviewValidationError::EmptyResponse));
    }

    #[test]
    fn rejects_oversized_review() {
        let input = "甲".repeat(MAX_REVIEW_LENGTH + 1);
        let result = validate_review(&input);

        assert!(!result.accepted);
        assert_eq!(result.error, Some(ReviewValidationError::ResponseTooLong));
    }

    #[test]
    fn rejects_control_characters() {
        let result = validate_review("正常文字\u{0007}異常文字");

        assert!(!result.accepted);
        assert_eq!(
            result.error,
            Some(ReviewValidationError::ContainsControlCharacters)
        );
    }

    #[test]
    fn preserves_multiline_traditional_chinese() {
        let result = validate_review("第一行：水災風險。\n第二行：需要持續觀察。");

        assert!(result.accepted);
        assert_eq!(
            result.normalized.as_deref(),
            Some("第一行：水災風險。\n第二行：需要持續觀察。")
        );
    }
}
