//! 열 너비 자동 추정: 머리글과 앞쪽 값 몇 개의 글자 칸 수(동아시아 문자는 2칸) × 고정폭 글자 너비.

use unicode_width::UnicodeWidthStr;

/// 자동 너비 계산에 볼 앞쪽 행 수.
pub const SAMPLE_ROWS: usize = 200;

/// 너비 추정 설정(px).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WidthRules {
    /// 셀 글꼴(고정폭)의 한 칸 너비.
    pub char_width: f32,
    /// 머리글 글꼴의 한 칸 너비(비례 글꼴은 평균 근사).
    pub header_char_width: f32,
    /// 셀 좌우 여백 합.
    pub padding: f32,
    /// 머리글 정렬 표시 자리.
    pub header_extra: f32,
    pub min: f32,
    pub max: f32,
}

impl Default for WidthRules {
    fn default() -> Self {
        Self {
            char_width: 8.0,
            header_char_width: 7.5,
            padding: 16.0,
            header_extra: 18.0,
            min: 40.0,
            max: 400.0,
        }
    }
}

/// 글자 칸 수(탭·제어 문자는 1칸으로 본다).
pub fn display_columns(s: &str) -> usize {
    UnicodeWidthStr::width(s).max(s.chars().count().min(1))
}

/// 머리글(이름 + 타입 표시)과 값 표본으로 너비를 정한다. `min..=max`로 자른다.
pub fn estimate_width<'a>(
    header: &str,
    type_label: &str,
    samples: impl IntoIterator<Item = &'a str>,
    rules: &WidthRules,
) -> f32 {
    let label_cols = if type_label.is_empty() {
        0
    } else {
        display_columns(type_label) + 1
    };
    let head = (display_columns(header) + label_cols) as f32 * rules.header_char_width
        + rules.padding
        + rules.header_extra;
    let body = samples
        .into_iter()
        .map(display_columns)
        .max()
        .map_or(0.0, |w| w as f32 * rules.char_width + rules.padding);
    head.max(body).clamp(rules.min, rules.max).ceil()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_or_values_whichever_wider_and_capped() {
        let r = WidthRules::default();
        // 머리글 "id"(2칸) + "int"(3+1칸) = 6 × 7.5 + 16 + 18 = 79
        assert_eq!(estimate_width("id", "int", ["1", "22"], &r), 79.0);
        // 값 20칸 × 8 + 16 = 176
        assert_eq!(estimate_width("id", "", ["x".repeat(20).as_str()], &r), 176.0);
        // 한글은 2칸: 10글자 = 20칸
        assert_eq!(estimate_width("n", "", ["가".repeat(10).as_str()], &r), 176.0);
        // 상한
        assert_eq!(estimate_width("n", "", ["x".repeat(500).as_str()], &r), 400.0);
        // 하한
        assert_eq!(estimate_width("", "", std::iter::empty(), &r), 40.0);
    }
}
