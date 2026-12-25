// lumiStudio: 새 파일 (2026-11-08) — Markdown 미리보기 제목·링크 글자색 덮어쓰기(MDStudio 미리보기 P1, docs/80)
//!
//! 원본 LumiMD 는 미리보기(웹 페이지 `setTypography` 의 `markup`)에 소스 편집기와 **같은 제목 1~6·링크 색**을 보냈다(「소스에디터와
//! 미리보기의 색을 맞춰야 한다」). 컴포넌트 `TextViewStyle` 은 구조체 모양이 호환 시험(`theme_compat.rs`)으로 묶여 칸을 더할 수
//! 없으므로, `TextView` 에 따로 얹는다([`super::TextView::lumi_text_colors`]). 비운 칸은 테마 색 그대로다.

use std::sync::Arc;

use gpui::{Hsla, Styled as _};

/// 제목·링크 글자색 덮어쓰기.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LumiTextColors {
    /// 제목 1~6(차례대로) 글자색.
    pub headings: [Option<Hsla>; 6],
    /// 링크 글자색.
    pub link: Option<Hsla>,
}

impl LumiTextColors {
    /// 덮어쓸 것이 하나라도 있나.
    pub fn any(&self) -> bool {
        self.link.is_some() || self.headings.iter().any(Option::is_some)
    }

    /// 풀어 낸 스타일에 얹는다(제목은 기존 제목 규칙 위에 글자색만).
    pub(crate) fn apply(&self, style: gpui_base::TextViewStyle) -> gpui_base::TextViewStyle {
        let mut style = style;
        if let Some(link) = self.link {
            style = style.with_link(link);
        }
        if self.headings.iter().any(Option::is_some) {
            let prev = Arc::new(style.clone());
            let headings = self.headings;
            style = style.with_heading(move |level| {
                let refinement = prev.heading(level);
                match headings.get(usize::from(level.clamp(1, 6)) - 1).copied().flatten() {
                    Some(color) => refinement.text_color(color),
                    None => refinement,
                }
            });
        }
        style
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_apply_only_where_set() {
        let red: Hsla = gpui::rgb(0xff0000).into();
        let blue: Hsla = gpui::rgb(0x0000ff).into();
        let base = gpui_base::TextViewStyle::default();
        let none = LumiTextColors::default();
        assert!(!none.any());
        assert!(none.apply(base.clone()) == base);
        let c = LumiTextColors { headings: [Some(red), None, None, None, None, None], link: Some(blue) };
        let s = c.apply(base.clone());
        assert_eq!(s.link(), blue);
        assert_eq!(s.heading(1).text.color, Some(red));
        assert!(s.heading(2).text.color.is_none());
    }
}
