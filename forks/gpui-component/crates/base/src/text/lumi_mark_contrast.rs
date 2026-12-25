// lumiStudio: 새 파일 (2026-11-08) — 형광펜(`<mark>`·`==x==`) 위 글자색을 바탕 밝기로 고른다(MDStudio 미리보기, docs/80)
//!
//! 형광펜 바탕은 늘 밝은 노랑인데 글자색을 테마에서 물려받으면 어두운 테마에서 밝은 바탕 위 밝은 글자가 되어 읽히지 않는다.
//! 원본 LumiMD 미리보기(`style.css` `.md-view mark`)가 글자를 어둡게 못박은 것과 같은 뜻으로, 바탕이 밝으면 어두운 글자,
//! 어두우면 밝은 글자를 쓴다.

use gpui::{Hsla, Rgba};

/// 바탕 `bg` 위에 읽히는 글자색.
pub(crate) fn text_on(bg: Hsla) -> Hsla {
    let c = Rgba::from(bg);
    let lin = |v: f32| if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let luminance = 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
    if luminance > 0.18 { gpui::rgb(0x1a1a1a).into() } else { gpui::rgb(0xf5f5f5).into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_marks_get_dark_text() {
        let dark: Hsla = gpui::rgb(0x1a1a1a).into();
        assert_eq!(text_on(gpui::rgb(0xfef08a).into()), dark);
        assert_eq!(text_on(gpui::rgb(0xffffff).into()), dark);
        assert_ne!(text_on(gpui::rgb(0x202020).into()), dark);
    }
}
