// lumiStudio: 새 파일 (2026-11-19) — 탭 위치: 모양 잡은 줄에서 탭 하나를 「다음 탭 위치까지 폭」으로(원문 탭은 그대로, 글리프 x 만 민다)
//! Tab stops for shaped lines.
//!
//! Platform shapers give a tab the font's tab glyph advance (often zero or one
//! space). With tab stops on (`TextStyle::tab_size`), a shaped line is moved
//! afterwards: every tab runs from where it starts to the next tab stop, and
//! the glyphs after it move right by the difference. The text keeps its tab
//! characters, so selection, hit testing (`index_for_x`), wrapping and copying
//! all work on the same byte offsets as before — they only see new x positions.
//!
//! Tab stops sit every `tab_size` space widths of the font at the tab, counted
//! from the start of the line (the same rule as the editor's
//! `display_map/tab_stops.rs` in gpui-component).
use super::LineLayout;
use crate::{Pixels, px};

/// Width from `x` (from the start of the line) to the next tab stop. A tab
/// starting on a stop takes a whole tab. `tab` = one tab stop width (space
/// width × tab size); 0 or less means "no stops" and returns 0.
#[inline]
pub fn tab_stop_advance(x: f32, tab: f32) -> f32 {
    if tab <= 0. {
        return 0.;
    }
    // A position a rounding error before a stop (31.9999…) counts as on it.
    let stop = ((x + 0.05) / tab).floor() + 1.0;
    (stop * tab - x).max(0.)
}

/// Moves the glyphs of `layout` (shaped from `text`) so each tab runs to the
/// next tab stop. `tab_width(byte offset of the tab)` gives the stop interval
/// for that tab. Lines whose glyphs are not in text order (right-to-left
/// runs) are left alone. Returns whether anything moved.
///
/// Public for tests outside this crate (gpui's own lib tests do not build in
/// this fork); callers lay text out with `shape_text_tabs` / `layout_line_tabs`.
#[doc(hidden)]
pub fn apply_tab_stops(
    layout: &mut LineLayout,
    text: &str,
    mut tab_width: impl FnMut(usize) -> Pixels,
) -> bool {
    // (index, original x) of every glyph, in visual order.
    let mut glyphs: Vec<(usize, f32)> = Vec::new();
    for run in &layout.runs {
        for glyph in &run.glyphs {
            glyphs.push((glyph.index, f32::from(glyph.position.x)));
        }
    }
    if glyphs.windows(2).any(|pair| pair[1].0 < pair[0].0) {
        return false;
    }
    let width = f32::from(layout.width);
    // (tab byte offset, shift of every glyph after it)
    let mut shifts: Vec<(usize, f32)> = Vec::new();
    let mut shift = 0f32;
    let mut k = 0;
    for (tab, _) in text.match_indices('\t') {
        while k < glyphs.len() && glyphs[k].0 < tab {
            k += 1;
        }
        let start = glyphs.get(k).map_or(width, |g| g.1);
        let mut m = k;
        while m < glyphs.len() && glyphs[m].0 <= tab {
            m += 1;
        }
        let end = glyphs.get(m).map_or(width, |g| g.1);
        let advance = tab_stop_advance(start + shift, f32::from(tab_width(tab)));
        shift += advance - (end - start);
        shifts.push((tab, shift));
    }
    if shifts.iter().all(|(_, s)| *s == 0.) {
        return false;
    }
    let mut next = 0;
    let mut current = 0f32;
    for run in &mut layout.runs {
        for glyph in &mut run.glyphs {
            while next < shifts.len() && shifts[next].0 < glyph.index {
                current = shifts[next].1;
                next += 1;
            }
            glyph.position.x += px(current);
        }
    }
    layout.width = px(width + shift);
    true
}

// Tests: gpui-component `crates/base/src/text/lumi_tab_stops_tests.rs` (gpui's own lib
// tests do not build in this fork).
