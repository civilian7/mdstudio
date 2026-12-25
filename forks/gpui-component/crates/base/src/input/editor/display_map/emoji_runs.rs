// lumiStudio: 새 파일 (2026-11-19) — 이모지 표현 자소(VS16·ZWJ·키캡)를 이모지 글꼴로 따로 모양 잡는 칸(줄 나눔·그리기가 같은 규칙)
//! Emoji presentation runs for the editor.
//!
//! With a monospace editor font (D2Coding) and DirectWrite some emoji come out
//! as monochrome or broken glyphs (MDStudio docs/98 6.5, docs/99 「편집기 이모지」):
//! - a variation selector VS16 (`U+2764 U+FE0F`): the editor font has a text
//!   glyph for the base character, so no fallback to the color font happens;
//! - a keycap (`1 U+FE0F U+20E3`): the digit stays in the editor font and only
//!   `U+20E3` falls back, so the two overlap;
//! - a ZWJ sequence (`U+1F468 U+200D U+1F469 …`): next to Hangul DirectWrite
//!   itemizes the emoji with the Hangul script and the sequence falls apart,
//!   even when the font is switched for that range inside the same line.
//!
//! Such a grapheme is laid out as an inline element (like a tab or an inline
//! box) whose text is shaped on its own with the platform color emoji font.
//! The wrapper (`text_wrapper.rs`) and the painter (`conceal.rs` `layout_line`)
//! use the same ranges and the same font, so the caret, selection, clicks,
//! soft wrap and tab stops agree with what is drawn.
//!
//! Single code point emoji (`😀`) and skin tone modifiers (`👍🏽`) already fall
//! back to the color font and stay on the ordinary path. Lines without the
//! marker bytes (VS16 `EF B8 8F`, ZWJ `E2 80 8D`, keycap `E2 83 A3`) pay one
//! byte scan, and lines longer than [`EMOJI_LINE_LIMIT`] are left alone (the
//! lazy-row path of very long lines).
//!
//! The rule is the same as MDStudio's preview (`md-studio-preview` `emoji.rs`
//! `needs_emoji_font`); the app checks both agree.
use gpui::{Font, Pixels};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation as _;

/// Longest line (bytes) whose emoji are laid out with the emoji font.
pub(crate) const EMOJI_LINE_LIMIT: usize = 64 * 1024;

/// Platform color emoji font family.
#[cfg(target_os = "windows")]
pub const EMOJI_FONT_FAMILY: &str = "Segoe UI Emoji";
/// Platform color emoji font family.
#[cfg(target_os = "macos")]
pub const EMOJI_FONT_FAMILY: &str = "Apple Color Emoji";
/// Platform color emoji font family.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub const EMOJI_FONT_FAMILY: &str = "Noto Color Emoji";

/// The font emoji graphemes are shaped with.
pub(crate) fn emoji_font() -> Font {
    gpui::font(EMOJI_FONT_FAMILY)
}

/// Pictographic code point (an approximation of Extended_Pictographic, kept
/// wide on purpose: [`needs_emoji_font`] also requires VS16, ZWJ or a keycap).
fn is_pictographic(c: char) -> bool {
    matches!(c as u32,
        0xA9 | 0xAE | 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x24C2 | 0x2934 | 0x2935 | 0x3030 | 0x303D | 0x3297 | 0x3299
        | 0x2190..=0x21FF | 0x2300..=0x23FF | 0x25A0..=0x25FF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x1F000..=0x1FAFF)
}

/// Whether one grapheme must be shaped on its own with the emoji font:
/// a pictographic character followed by VS16 / ZWJ / keycap, or `[0-9#*]`
/// with a keycap. A single code point, a skin tone pair, a flag, VS15 or a
/// bare `❤` (text presentation by default) is not.
pub fn needs_emoji_font(grapheme: &str) -> bool {
    let mut chars = grapheme.chars();
    let Some(first) = chars.next() else { return false };
    let rest = chars.as_str();
    if rest.is_empty() {
        return false;
    }
    if matches!(first, '0'..='9' | '#' | '*') {
        return rest.contains('\u{20E3}');
    }
    is_pictographic(first) && rest.chars().any(|c| matches!(c, '\u{FE0F}' | '\u{200D}' | '\u{20E3}'))
}

/// Quick check: does `line` (not longer than [`EMOJI_LINE_LIMIT`]) contain the
/// UTF-8 bytes of VS16, ZWJ or the keycap mark?
#[inline]
pub(crate) fn has_presentation_marks(line: &str) -> bool {
    let b = line.as_bytes();
    if b.len() < 3 || b.len() > EMOJI_LINE_LIMIT {
        return false;
    }
    let mut i = 0;
    while let Some(p) = b[i..b.len() - 2].iter().position(|&c| c == 0xE2 || c == 0xEF) {
        let j = i + p;
        if matches!(&b[j..j + 3], [0xEF, 0xB8, 0x8F] | [0xE2, 0x80, 0x8D] | [0xE2, 0x83, 0xA3]) {
            return true;
        }
        i = j + 1;
    }
    false
}

/// Byte ranges of the graphemes of `line` to shape with the emoji font
/// ([`needs_emoji_font`]). Empty right away for lines without marker bytes.
pub(crate) fn emoji_ranges(line: &str) -> Vec<Range<usize>> {
    if !has_presentation_marks(line) {
        return Vec::new();
    }
    line.grapheme_indices(true)
        .filter(|(_, g)| needs_emoji_font(g))
        .map(|(at, g)| at..at + g.len())
        .collect()
}

/// Moves `offset` (in `line`) out of an emoji grapheme it falls inside of —
/// to its end when `forward`, else to its start — so the caret never sits
/// inside a grapheme drawn as one glyph (`❤|️`, `👨|‍👩‍👧`). Other offsets are
/// returned as is.
pub(crate) fn snap_out_of_emoji(line: &str, offset: usize, forward: bool) -> usize {
    for r in emoji_ranges(line) {
        if r.start < offset && offset < r.end {
            return if forward { r.end } else { r.start };
        }
        if r.start >= offset {
            break;
        }
    }
    offset
}

/// Merges emoji elements `(range, width)` into `elements` (sorted by start,
/// not overlapping). An emoji overlapping an element (a concealed range or an
/// inline box) is part of that element and is dropped. The result is sorted.
pub(crate) fn with_emoji(
    elements: &[(Range<usize>, Pixels)],
    emoji: impl IntoIterator<Item = (Range<usize>, Pixels)>,
) -> Vec<(Range<usize>, Pixels)> {
    let mut out: Vec<(Range<usize>, Pixels)> = elements.to_vec();
    let before = out.len();
    for (r, w) in emoji {
        let at = elements.partition_point(|(e, _)| e.end <= r.start);
        if elements.get(at).is_some_and(|(e, _)| e.start < r.end) {
            continue;
        }
        out.push((r, w));
    }
    if out.len() != before {
        out.sort_by_key(|(r, _)| r.start);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    /// MDStudio 미리보기(`md-studio-preview` emoji.rs)와 같은 판정.
    #[test]
    fn emoji_presentation_graphemes() {
        assert!(needs_emoji_font("\u{2764}\u{FE0F}"));
        assert!(needs_emoji_font("\u{26A0}\u{FE0F}"));
        assert!(needs_emoji_font("\u{A9}\u{FE0F}"));
        assert!(!needs_emoji_font("\u{2764}"));
        assert!(!needs_emoji_font("\u{2764}\u{FE0E}"));
        assert!(needs_emoji_font("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"));
        assert!(needs_emoji_font("\u{1F469}\u{1F3FD}\u{200D}\u{1F4BB}"));
        assert!(needs_emoji_font("\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}"));
        assert!(needs_emoji_font("1\u{FE0F}\u{20E3}"));
        assert!(needs_emoji_font("#\u{20E3}"));
        assert!(!needs_emoji_font("1\u{FE0F}"));
        assert!(!needs_emoji_font("\u{1F600}"));
        assert!(!needs_emoji_font("\u{1F44D}\u{1F3FD}"));
        assert!(!needs_emoji_font("\u{1F1F0}\u{1F1F7}"));
        assert!(!needs_emoji_font("a\u{200D}"));
        assert!(!needs_emoji_font("\u{0915}\u{094D}\u{200D}"));
        assert!(!needs_emoji_font("\u{AC00}\u{FE0F}"));
        assert!(!needs_emoji_font(""));
        assert!(!needs_emoji_font("\u{AC00}"));
    }

    #[test]
    fn ranges_and_quick_check() {
        let text = "\u{D558}\u{D2B8} \u{2764}\u{FE0F} \u{AC00}\u{C871} \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} \u{1F44D}\u{1F3FD} 1\u{FE0F}\u{20E3}\u{1F600} \u{2764}";
        let got: Vec<&str> = emoji_ranges(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(got, ["\u{2764}\u{FE0F}", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}", "1\u{FE0F}\u{20E3}"]);
        assert!(emoji_ranges("\u{D55C}\u{AE00} English 123 \u{1F600} \u{2764}").is_empty());
        assert!(!has_presentation_marks("\u{D55C}\u{AE00} English \u{1F600}"));
        assert!(has_presentation_marks("\u{26A0}\u{FE0F}"));
        assert!(has_presentation_marks("ab\u{200D}"));
        assert!(!has_presentation_marks("ab"));
        assert!(!has_presentation_marks("\u{2764}"));
        // 마지막 두 바이트만 걸친 표식 조각은 아니다
        assert!(!has_presentation_marks("abc\u{2019}"));
        // 아주 긴 줄은 건드리지 않는다
        let long = format!("\u{2764}\u{FE0F}{}", "a".repeat(EMOJI_LINE_LIMIT));
        assert!(emoji_ranges(&long).is_empty());
    }

    #[test]
    fn caret_snaps_out_of_emoji() {
        let fam = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        let line = format!("a{fam}b\u{2764}\u{FE0F}");
        let end = 1 + fam.len();
        assert_eq!(snap_out_of_emoji(&line, 5, true), end);
        assert_eq!(snap_out_of_emoji(&line, 5, false), 1);
        assert_eq!(snap_out_of_emoji(&line, 1, true), 1, "경계는 그대로");
        assert_eq!(snap_out_of_emoji(&line, end, false), end);
        assert_eq!(snap_out_of_emoji(&line, end + 4, true), line.len(), "❤|️");
        assert_eq!(snap_out_of_emoji("a\u{1F600}b", 3, true), 3, "표식 없는 줄은 그대로");
    }

    #[test]
    fn emoji_merge_into_elements() {
        // 감춘 `**`(0..2, 6..8) 사이 이모지(2..6) — 겹치지 않으니 넣는다
        let hidden = [(0..2, px(0.)), (6..8, px(0.))];
        assert_eq!(
            with_emoji(&hidden, [(2..6, px(17.))]),
            vec![(0..2, px(0.)), (2..6, px(17.)), (6..8, px(0.))]
        );
        // 덧그림 칸 안 이모지는 칸 몫
        let boxes = [(0..10, px(30.))];
        assert_eq!(with_emoji(&boxes, [(3..7, px(17.))]), vec![(0..10, px(30.))]);
        // 요소 없음
        assert_eq!(with_emoji(&[], [(4..8, px(17.)), (9..12, px(17.))]), vec![(4..8, px(17.)), (9..12, px(17.))]);
    }
}
