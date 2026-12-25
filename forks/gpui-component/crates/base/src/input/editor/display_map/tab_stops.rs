// lumiStudio: 새 파일 (2026-11-19) — 탭 칸: 탭 하나를 「다음 탭 위치까지 폭」을 가진 칸으로(줄 나눔·그리기가 같은 규칙)
//! Tab stops for the editor.
//!
//! A tab is laid out as an inline element (the same mechanism as a concealed
//! range or an inline box) whose width runs from where it starts to the next
//! tab stop. Tab stops sit every `tab_size` space widths from the start of the
//! *logical* line (soft-wrapped continuation rows keep the width the tab got on
//! the unwrapped line), measured with the real widths of the text before the
//! tab, so a tab after a wide character still lands on the next stop.
//!
//! Lines longer than [`TAB_LINE_LIMIT`] keep the font's tab glyph (one space):
//! measuring every segment of a multi-megabyte line on each frame would undo
//! the lazy-row path of very long lines.
use gpui::{Pixels, px};
use std::ops::Range;

/// Longest line (bytes) whose tabs are laid out to tab stops.
pub(crate) const TAB_LINE_LIMIT: usize = 64 * 1024;

/// Whether `line` has tabs to lay out to tab stops.
#[inline]
pub(crate) fn has_tabs(line: &str) -> bool {
    line.len() <= TAB_LINE_LIMIT && line.as_bytes().contains(&b'\t')
}

/// Width from `x` (from the start of the logical line) to the next tab stop.
/// A tab starting on a stop takes a whole tab. `tab` = one tab stop width
/// (space width × tab size); 0 or less means "no stops" and returns 0.
#[inline]
pub(crate) fn tab_advance(x: f32, tab: f32) -> f32 {
    if tab <= 0. {
        return 0.;
    }
    // 반올림 오차로 탭 위치 바로 앞에 선 x(31.1999…)도 그 위치로 본다
    let stop = ((x + 0.05) / tab).floor() + 1.0;
    (stop * tab - x).max(0.)
}

/// The tabs of `line` as inline elements `(byte range, width)`, merged with
/// `elements` (sorted by start, not overlapping), in start order. A tab inside
/// an element is part of that element and gets no width of its own. Text
/// between elements and tabs is measured with `measure(byte range)`.
pub(crate) fn with_tabs(
    line: &str,
    elements: &[(Range<usize>, Pixels)],
    tab: Pixels,
    mut measure: impl FnMut(Range<usize>) -> Pixels,
) -> Vec<(Range<usize>, Pixels)> {
    let tab = f32::from(tab);
    let mut out = Vec::with_capacity(elements.len() + 4);
    let mut x = 0f32;
    let mut at = 0usize;
    let mut next = 0usize;
    for (ix, _) in line.match_indices('\t') {
        while next < elements.len() && elements[next].0.start <= ix {
            let (r, w) = &elements[next];
            if at < r.start {
                x += f32::from(measure(at..r.start));
            }
            x += f32::from(*w);
            at = at.max(r.end);
            out.push((r.clone(), *w));
            next += 1;
        }
        if ix < at {
            continue;
        }
        if at < ix {
            x += f32::from(measure(at..ix));
        }
        let w = tab_advance(x, tab);
        out.push((ix..ix + 1, px(w)));
        x += w;
        at = ix + 1;
    }
    out.extend(elements[next..].iter().cloned());
    out
}

/// Width of `line` with its tabs laid out to tab stops (`measure(byte range)`
/// for the text between them). For a line without tabs this is `measure(0..len)`.
pub(crate) fn line_width(line: &str, tab: Pixels, mut measure: impl FnMut(Range<usize>) -> Pixels) -> Pixels {
    let tabs = with_tabs(line, &[], tab, &mut measure);
    let mut width = px(0.);
    let mut at = 0;
    for (r, w) in &tabs {
        if at < r.start {
            width += measure(at..r.start);
        }
        width += *w;
        at = r.end;
    }
    if at < line.len() {
        width += measure(at..line.len());
    }
    width
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 고정폭: 좁은 글자 10px, 넓은 글자(한글) 20px
    fn mono(line: &str) -> impl FnMut(Range<usize>) -> Pixels + '_ {
        move |r| px(line[r].chars().map(|c| if (c as u32) < 0x1100 { 10. } else { 20. }).sum())
    }

    #[test]
    fn advance_goes_to_the_next_stop() {
        assert_eq!(tab_advance(0., 40.), 40.);
        assert_eq!(tab_advance(10., 40.), 30.);
        assert_eq!(tab_advance(39., 40.), 1.);
        // 위치 위에서 시작하면 한 탭 전체(반올림 오차 포함)
        assert_eq!(tab_advance(40., 40.), 40.);
        assert!((tab_advance(39.99, 40.) - 40.01).abs() < 0.001);
        assert_eq!(tab_advance(5., 0.), 0.);
    }

    #[test]
    fn tabs_become_elements_up_to_the_next_stop() {
        let tab = px(40.);
        let line = "\tX";
        assert_eq!(with_tabs(line, &[], tab, mono(line)), vec![(0..1, px(40.))]);
        let line = "\t\tX";
        assert_eq!(with_tabs(line, &[], tab, mono(line)), vec![(0..1, px(40.)), (1..2, px(40.))]);
        let line = "a\tX";
        assert_eq!(with_tabs(line, &[], tab, mono(line)), vec![(1..2, px(30.))]);
        // 한글(20px) 뒤 탭: 다음 위치 40까지 20
        let line = "가\tX";
        assert_eq!(with_tabs(line, &[], tab, mono(line)), vec![(3..4, px(20.))]);
        // 네 칸을 채운 뒤 탭은 한 탭 전체
        let line = "abcd\tX";
        assert_eq!(with_tabs(line, &[], tab, mono(line)), vec![(4..5, px(40.))]);
        assert_eq!(line_width("a\tX", tab, mono("a\tX")), px(50.));
        assert_eq!(line_width("abc", tab, mono("abc")), px(30.));
    }

    #[test]
    fn tabs_mix_with_inline_elements() {
        let tab = px(40.);
        // `**a**\tX`: 감춘 `**`(폭 0) 둘 — 탭은 a(10) 뒤라 30
        let line = "**a**\tX";
        let hidden = [(0..2, px(0.)), (3..5, px(0.))];
        assert_eq!(
            with_tabs(line, &hidden, tab, mono(line)),
            vec![(0..2, px(0.)), (3..5, px(0.)), (5..6, px(30.))]
        );
        // 덧그림 칸(폭 25) 뒤 탭: 다음 위치 40까지 15, 뒤 요소는 그대로
        let line = "[x]\tY[z]";
        let boxes = [(0..3, px(25.)), (5..8, px(12.))];
        assert_eq!(
            with_tabs(line, &boxes, tab, mono(line)),
            vec![(0..3, px(25.)), (3..4, px(15.)), (5..8, px(12.))]
        );
        // 요소 안의 탭은 요소 몫
        let line = "a[\t]\tb";
        let boxes = [(1..4, px(30.))];
        assert_eq!(with_tabs(line, &boxes, tab, mono(line)), vec![(1..4, px(30.)), (4..5, px(40.))]);
    }

    #[test]
    fn long_lines_keep_the_glyph() {
        assert!(has_tabs("a\tb"));
        assert!(!has_tabs("ab"));
        let long = format!("\t{}", "a".repeat(TAB_LINE_LIMIT));
        assert!(!has_tabs(&long));
    }
}
