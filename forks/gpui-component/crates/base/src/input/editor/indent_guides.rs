// lumiStudio: 새 파일 (2026-10-30) — 들여쓰기 안내선 선분 계산(indent.rs `layout_indent_guides`가 쓴다)
//!
//! 예전 계산은 줄마다 **한 행 높이**만 그어, 소프트 줄 바꿈으로 감긴 줄의 이어지는 행에서 안내선이 끊겼다.
//! 공백만 있는 줄(`"    "`, CRLF 의 `"\r"`)은 제 들여쓰기로 셈해 그 줄에서 깊은 안내선이 끊겼고,
//! 코드 렌즈 줄 띠에서도 끊겼다. 여기서는:
//! - 선분은 그 줄의 모든 감긴 행(`rows`)을 덮는다.
//! - 공백·탭·`\r`만 있는 줄은 빈 줄처럼 앞 줄 안내선을 이어 받는다.
//! - 앞 줄에도 같은 x 안내선이 있으면 그 사이 틈(렌즈 줄)까지 이어 긋는다.
//!
//! 2026-11-25: **활성 안내선**(Delphi·VS Code `highlightActiveIndentation`) — 캐럿이 든 블록의 안내선 한 줄기를
//! 다른 색으로 긋는다. 계산은 [`active_guide`], 표시는 [`guide_segments_marked`].
//!
//! 활성 안내선 고르기(캐럿 줄 들여쓰기 `i`, 위·아래 가장 가까운 내용 줄 들여쓰기 `up`·`down`, 칸 `step`):
//! 1. **머리 줄**(`down > i`, 예: `"items": [`·`{`) — 아래 블록의 안내선: 열 = `i` 를 `step` 배수로 올림.
//! 2. **꼬리 줄**(`up > i`, 예: `]`·`},`) — 위 블록의 안내선: 열 = 같은 식.
//! 3. **몸통 줄**(`i > 0`) — 글 바로 왼쪽 안내선: 열 = `i` 보다 작은 가장 큰 `step` 배수.
//! 4. 캐럿 줄이 빈 줄(공백만 포함)이면 `max(up, down)` 을 준 줄을 몸통 줄로 본다. 들여쓰기 0 이면 없음.
//!
//! 고른 열의 안내선이 그 줄(머리 줄이면 아래 내용 줄, 꼬리 줄이면 위 내용 줄)에서 위아래로 끊기지 않고 이어지는
//! 줄 범위가 활성 구간이다(그리기와 같은 규칙: 빈 줄은 앞 내용 줄의 들여쓰기를 이어 받는다). 위아래로 각각
//! [`ACTIVE_SCAN_CAP`] 줄까지만 본다 — 프레임마다 문서 전체를 훑지 않는다(넘으면 거기서 끊는다).

use std::ops::RangeInclusive;

use gpui::Pixels;
use ropey::RopeSlice;

use super::TabSize;

/// 안내선 계산에 넣는 보이는 줄 하나.
#[derive(Debug, Clone, Copy)]
pub(super) struct GuideLine {
    /// 들여쓰기 칸 수. `None` = 빈 줄(공백만 있는 줄 포함) → 앞 줄 안내선을 이어 받는다.
    pub(super) indent: Option<usize>,
    /// 줄 첫 행 위쪽 y.
    pub(super) top: Pixels,
    /// 감긴 행 수(1 이상으로 셈).
    pub(super) rows: usize,
}

impl GuideLine {
    pub(super) fn of(line: &RopeSlice, tab: &TabSize, top: Pixels, rows: usize) -> Self {
        Self { indent: line_indent(line, tab), top, rows }
    }
}

/// 줄 들여쓰기 칸 수. 공백·탭·`\r`만 있는 줄(빈 줄 포함)은 `None`.
pub(super) fn line_indent(line: &RopeSlice, tab: &TabSize) -> Option<usize> {
    let blank = line.chars().all(|c| matches!(c, ' ' | '\t' | '\r'));
    if blank { None } else { Some(tab.indent_count(line)) }
}

/// 안내선 선분 `(x, 위 y, 아래 y)`. x 는 글 영역 왼쪽 기준.
#[cfg(test)]
pub(super) fn guide_segments(
    lines: &[GuideLine],
    tab_size: usize,
    indent_width: Pixels,
    line_height: Pixels,
) -> Vec<(Pixels, Pixels, Pixels)> {
    guide_segments_marked(lines, tab_size, indent_width, line_height, None)
        .into_iter()
        .map(|(x, a, b, _)| (x, a, b))
        .collect()
}

/// 활성 안내선 구간을 `lines` 첨자로 옮긴 것.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ActiveSpan {
    /// 안내선 열(칸 수, `step` 배수).
    pub(super) column: usize,
    /// 활성인 `lines` 첨자 범위.
    pub(super) lines: RangeInclusive<usize>,
}

/// 안내선 선분 `(x, 위 y, 아래 y, 활성)`. `active` 구간의 그 열 선분만 `true` 다.
pub(super) fn guide_segments_marked(
    lines: &[GuideLine],
    tab_size: usize,
    indent_width: Pixels,
    line_height: Pixels,
    active: Option<&ActiveSpan>,
) -> Vec<(Pixels, Pixels, Pixels, bool)> {
    let step = tab_size.max(1);
    let x_of = |column: usize| indent_width * column as f32 / step as f32;
    let hot = |i: usize, column: usize| active.is_some_and(|a| a.column == column && a.lines.contains(&i));
    let mut out = Vec::new();
    let mut last: Vec<usize> = Vec::new();
    let mut prev_bottom: Option<Pixels> = None;
    for (i, line) in lines.iter().enumerate() {
        let bottom = line.top + line_height * line.rows.max(1) as f32;
        let current: Vec<usize> = match line.indent {
            Some(n) => (0..n).step_by(step).collect(),
            None => last.clone(),
        };
        for &column in &current {
            let x = x_of(column);
            let on = hot(i, column);
            let mut top = line.top;
            if let Some(pb) = prev_bottom.filter(|&pb| pb <= line.top && last.contains(&column)) {
                // 틈(렌즈 줄)은 앞 줄과 활성 여부가 같으면 잇고, 다르면 앞 줄 색으로 따로 긋는다.
                let prev_on = i > 0 && hot(i - 1, column);
                if prev_on == on {
                    top = pb;
                } else if pb < line.top {
                    out.push((x, pb, line.top, prev_on));
                }
            }
            out.push((x, top, bottom, on));
        }
        last = current;
        prev_bottom = Some(bottom);
    }
    // 같은 x·같은 활성 여부로 이어지는 선분은 하나로 합친다(경로 크기·이음매 겹침 줄이기).
    let mut merged: Vec<(Pixels, Pixels, Pixels, bool)> = Vec::with_capacity(out.len());
    let mut open: Vec<usize> = Vec::new();
    for seg in out {
        if let Some(&i) =
            open.iter().find(|&&i| merged[i].0 == seg.0 && merged[i].3 == seg.3 && merged[i].2 == seg.1)
        {
            merged[i].2 = seg.2;
        } else {
            open.retain(|&i| !(merged[i].0 == seg.0 && merged[i].3 == seg.3));
            open.push(merged.len());
            merged.push(seg);
        }
    }
    merged
}

/// 활성 안내선을 찾을 때 캐럿에서 위·아래로 각각 보는 최대 줄 수.
pub(super) const ACTIVE_SCAN_CAP: usize = 2000;

/// 활성 안내선(버퍼 줄 기준).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ActiveGuide {
    /// 안내선 열(칸 수, `step` 배수).
    pub(super) column: usize,
    /// 활성 구간(버퍼 줄, 양끝 포함).
    pub(super) rows: RangeInclusive<usize>,
}

/// 캐럿 줄 `caret` 의 활성 안내선(규칙은 파일 머리). `indent_of(줄)` = 들여쓰기 칸 수, 빈 줄은 `None`.
pub(super) fn active_guide(
    line_count: usize,
    caret: usize,
    step: usize,
    cap: usize,
    indent_of: impl Fn(usize) -> Option<usize>,
) -> Option<ActiveGuide> {
    if caret >= line_count {
        return None;
    }
    let step = step.max(1);
    let up = (caret.saturating_sub(cap)..caret).rev().find_map(|l| indent_of(l).map(|n| (l, n)));
    let down = (caret + 1..line_count.min(caret + 1 + cap)).find_map(|l| indent_of(l).map(|n| (l, n)));
    let round_up = |n: usize| n.div_ceil(step) * step;
    let body = |n: usize| (n > 0).then(|| (n - 1) / step * step);
    let (column, anchor) = match indent_of(caret) {
        Some(i) => {
            let c = round_up(i);
            let header = down.filter(|&(_, d)| d > i && c < d).map(|(l, _)| (c, l));
            let footer = || up.filter(|&(_, u)| u > i && c < u).map(|(l, _)| (c, l));
            match header.or_else(footer) {
                Some(found) => found,
                None => (body(i)?, caret),
            }
        }
        None => {
            // 빈 줄: 위·아래 중 더 깊은 내용 줄(같으면 아래)의 몸통 안내선.
            let (l, n) = match (up, down) {
                (Some(u), Some(d)) => if u.1 > d.1 { u } else { d },
                (u, d) => u.or(d)?,
            };
            (body(n)?, l)
        }
    };
    let inside = |n: usize| n > column;
    // 아래로: 빈 줄은 앞 내용 줄(구간 안)을 이어 받으므로 들어간다.
    let mut last = anchor;
    for l in anchor + 1..line_count.min(anchor + 1 + cap) {
        match indent_of(l) {
            Some(n) if !inside(n) => break,
            _ => last = l,
        }
    }
    // 위로: 빈 줄은 그 위 내용 줄이 구간 안일 때만 들어간다.
    let mut first = anchor;
    for l in (anchor.saturating_sub(cap)..anchor).rev() {
        match indent_of(l) {
            None => {}
            Some(n) if inside(n) => first = l,
            Some(_) => break,
        }
    }
    Some(ActiveGuide { column, rows: first..=last })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    const H: f32 = 10.;

    fn line(indent: Option<usize>, top: f32, rows: usize) -> GuideLine {
        GuideLine { indent, top: px(top), rows }
    }

    fn segs(lines: &[GuideLine]) -> Vec<(f32, f32, f32)> {
        guide_segments(lines, 2, px(14.), px(H))
            .into_iter()
            .map(|(x, a, b)| (f32::from(x), f32::from(a), f32::from(b)))
            .collect()
    }

    #[test]
    fn wrapped_rows_are_covered() {
        // 0: "SELECT", 1: "    a," (감김 3행), 2: "    b"
        let s = segs(&[line(Some(0), 0., 1), line(Some(4), 10., 3), line(Some(4), 40., 1)]);
        assert_eq!(s, vec![(0., 10., 50.), (14., 10., 50.)], "감긴 행에서도 끊기지 않는다");
    }

    #[test]
    fn whitespace_only_and_blank_lines_continue() {
        let s = segs(&[
            line(Some(4), 0., 1),
            line(None, 10., 1), // 빈 줄
            line(None, 20., 1), // 공백만
            line(Some(4), 30., 1),
            line(Some(0), 40., 1),
        ]);
        assert_eq!(s, vec![(0., 0., 40.), (14., 0., 40.)]);
    }

    #[test]
    fn lens_gap_is_bridged_only_for_shared_guides() {
        // 1 줄 위에 렌즈 줄(10~20) — 앞 줄과 같은 x 는 잇고, 새 x 는 줄 위쪽부터.
        let s = segs(&[line(Some(2), 0., 1), line(Some(4), 20., 1)]);
        assert_eq!(s, vec![(0., 0., 30.), (14., 20., 30.)]);
    }

    #[test]
    fn blank_detection() {
        let tab = TabSize { tab_size: 2, hard_tabs: false };
        for (text, want) in [("", None), ("   ", None), ("\t \r", None), ("  a", Some(2)), ("\tx", Some(2))] {
            let g = GuideLine::of(&RopeSlice::from(text), &tab, px(0.), 1);
            assert_eq!(g.indent, want, "{text:?}");
        }
    }

    // ── 활성 안내선 ──────────────────────────────────────────────────────────

    /// 화면 캡처(2026-11-25)와 같은 JSON, 2칸 들여쓰기.
    const JSON: &str = "{\n  \"order\": {\n    \"id\": 12345,\n    \"items\": [\n      {\n        \"sku\": \"A-1\",\n        \"qty\": 3\n      },\n      {\n        \"sku\": \"B-7\",\n        \"qty\": 1\n      }\n    ],\n    \"memo\": \"x\"\n  },\n  \"user\": \"admin\"\n}";

    fn active_in(text: &str, caret: usize, tab: TabSize) -> Option<(usize, usize, usize)> {
        let lines: Vec<&str> = text.split('\n').collect();
        active_guide(lines.len(), caret, tab.tab_size, ACTIVE_SCAN_CAP, |l| line_indent(&RopeSlice::from(lines[l]), &tab))
            .map(|g| (g.column, *g.rows.start(), *g.rows.end()))
    }

    fn active(text: &str, caret: usize) -> Option<(usize, usize, usize)> {
        active_in(text, caret, TabSize { tab_size: 2, hard_tabs: false })
    }

    #[test]
    fn active_guide_is_the_enclosing_block_only() {
        // "sku" 줄(8칸): 글 바로 왼쪽 안내선(6칸 = `{ … }` 객체), 그 객체 줄만.
        assert_eq!(active(JSON, 5), Some((6, 5, 6)));
        assert_eq!(active(JSON, 10), Some((6, 9, 10)));
        // "id" 줄(4칸): "order" 객체의 안내선(2칸), 4~13 줄 전체(안쪽 블록 포함).
        assert_eq!(active(JSON, 2), Some((2, 2, 13)));
    }

    #[test]
    fn header_and_closing_lines_take_the_block_they_open_or_close() {
        assert_eq!(active(JSON, 4), Some((6, 5, 6)), "`{{` 머리 줄 → 아래 블록");
        assert_eq!(active(JSON, 7), Some((6, 5, 6)), "`}},` 꼬리 줄 → 위 블록");
        assert_eq!(active(JSON, 3), Some((4, 4, 11)), "\"items\": [ → 배열 안");
        assert_eq!(active(JSON, 12), Some((4, 4, 11)), "], → 배열 안");
        assert_eq!(active(JSON, 0), Some((0, 1, 15)), "맨 위 `{{`");
        assert_eq!(active(JSON, 16), Some((0, 1, 15)), "맨 끝 `}}`");
    }

    #[test]
    fn top_level_caret_has_no_active_guide() {
        assert_eq!(active("SELECT a\nFROM t\nWHERE x", 1), None);
        assert_eq!(active("a\n\nb", 1), None, "들여쓰기 없는 줄 사이 빈 줄");
        assert_eq!(active("a", 5), None, "줄 밖");
    }

    #[test]
    fn blank_lines_inside_a_block_belong_to_it() {
        // 0 SELECT / 1 "    a," / 2 "" / 3 "   " / 4 "    b" / 5 "" / 6 FROM
        let text = "SELECT\n    a,\n\n   \n    b\n\nFROM t";
        let tab = TabSize { tab_size: 4, hard_tabs: false };
        // 몸통 줄: 블록 끝 빈 줄(5)은 그리기처럼 앞 줄을 이어 받아 들어간다.
        assert_eq!(active_in(text, 1, tab), Some((0, 1, 5)));
        // 빈 줄·공백만 있는 줄에 캐럿.
        assert_eq!(active_in(text, 2, tab), Some((0, 1, 5)));
        assert_eq!(active_in(text, 3, tab), Some((0, 1, 5)));
        // SELECT 머리 줄 → 아래 블록.
        assert_eq!(active_in(text, 0, tab), Some((0, 1, 5)));
    }

    #[test]
    fn tabs_count_as_tab_size_columns() {
        let tab = TabSize { tab_size: 4, hard_tabs: true };
        let text = "fn f() {\n\tif x {\n\t\ty();\n\t\tz();\n\t}\n}";
        assert_eq!(active_in(text, 2, tab), Some((4, 2, 3)));
        assert_eq!(active_in(text, 1, tab), Some((4, 2, 3)), "if 머리 줄");
        assert_eq!(active_in(text, 4, tab), Some((4, 2, 3)), "닫는 줄");
        assert_eq!(active_in(text, 0, tab), Some((0, 1, 4)));
    }

    #[test]
    fn scan_is_capped() {
        // 위아래로 cap 줄까지만 본다 — 큰 블록은 거기서 끊는다.
        let mut text = String::from("{\n");
        for _ in 0..50 {
            text.push_str("  x\n");
        }
        text.push('}');
        let lines: Vec<&str> = text.split('\n').collect();
        let tab = TabSize { tab_size: 2, hard_tabs: false };
        let g = active_guide(lines.len(), 25, 2, 5, |l| line_indent(&RopeSlice::from(lines[l]), &tab)).unwrap();
        assert_eq!((g.column, *g.rows.start(), *g.rows.end()), (0, 20, 30));
    }

    fn marked(lines: &[GuideLine], active: Option<&ActiveSpan>) -> Vec<(f32, f32, f32, bool)> {
        guide_segments_marked(lines, 2, px(14.), px(H), active)
            .into_iter()
            .map(|(x, a, b, on)| (f32::from(x), f32::from(a), f32::from(b), on))
            .collect()
    }

    #[test]
    fn only_the_active_span_of_its_column_is_marked() {
        // 0: 0칸, 1~2: 4칸(감긴 줄 포함), 3: 2칸, 4: 0칸
        let lines = [
            line(Some(0), 0., 1),
            line(Some(4), 10., 2),
            line(Some(4), 30., 1),
            line(Some(2), 40., 1),
            line(Some(0), 50., 1),
        ];
        let span = ActiveSpan { column: 2, lines: 1..=2 };
        let s = marked(&lines, Some(&span));
        assert_eq!(s, vec![(0., 10., 50., false), (14., 10., 40., true)], "감긴 행까지 활성, 다른 열은 그대로");
        let span = ActiveSpan { column: 0, lines: 2..=3 };
        let s = marked(&lines, Some(&span));
        assert_eq!(
            s,
            vec![(0., 10., 30., false), (14., 10., 40., false), (0., 30., 50., true)],
            "같은 열이 활성 경계에서 나뉜다"
        );
        assert!(marked(&lines, None).iter().all(|s| !s.3));
    }

    #[test]
    fn lens_gap_takes_the_colour_of_the_line_above() {
        // 1 줄 위에 렌즈 줄(10~20) — 1 줄부터 활성이면 틈은 앞 줄(보통) 색으로.
        let lines = [line(Some(2), 0., 1), line(Some(2), 20., 1)];
        let span = ActiveSpan { column: 0, lines: 1..=1 };
        assert_eq!(marked(&lines, Some(&span)), vec![(0., 0., 20., false), (0., 20., 30., true)]);
    }
}

#[cfg(test)]
#[path = "indent_guides_tests.rs"]
mod ui_tests;
