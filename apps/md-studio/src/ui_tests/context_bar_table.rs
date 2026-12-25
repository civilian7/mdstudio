//! (2026-11-14) 표 문맥 툴바(편집·행·열 …)가 표 글을 가리지 않는다. 사용자 보고 「커서가 표 안에 있으면 뜨는 도구 줄이 편집기만
//! 보기에서 표 머리 줄을 덮고, 분할 보기에서도 표 위 줄을 덮는다」. 툴바 자리는 표 오른쪽 → 아래 → 위 차례로 표 글을 덮지 않는
//! 첫 자리(`context_bar::table_spot`), 없으면 띄우지 않는다.

use super::*;
use gpui::{Bounds, Pixels, VisualTestContext};
use gpui_kit::component::input::RopeExt as _;

/// 표가 든 글을 넣고 캐럿을 `caret_line` 줄(0부터)에 두고(화면이 그 줄로 굴러간다) 툴바가 뜰 때까지 기다린다.
fn show(cx: &mut TestAppContext, h: &Harness, text: &str, caret_line: usize) {
    set_text(cx, h, text, 0..0);
    let t = active_tab(cx);
    cx.update_window(h.window, |_, window, cx| {
        let editor = t.read(cx).editor().clone();
        editor.update(cx, |s, cx| {
            let pos = s.text().offset_to_position(s.text().line_start_offset(caret_line) + 2);
            s.set_cursor_position(pos, window, cx);
        });
    })
    .unwrap();
    frame(cx, h);
    // 선택이 멈춘 뒤(0.3초) 띄운다
    cx.executor().advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    frame(cx, h);
    frame(cx, h);
}

fn bar(cx: &mut TestAppContext, h: &Harness) -> Option<Bounds<Pixels>> {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds("md-context-bar")
}

/// `lines`(0부터) 줄들의 보이는 사각형(화면 밖은 뺀다 — 편집기가 첫 보이는 줄 자리로 돌려주는 것도 실제로 보이는 줄이다).
fn line_rects(cx: &mut TestAppContext, lines: std::ops::Range<usize>) -> Vec<(usize, Bounds<Pixels>)> {
    let e = editor(cx);
    cx.read(|cx| {
        let s = e.read(cx);
        let rope = s.text();
        lines
            .filter_map(|l| {
                let (a, b) = (rope.line_start_offset(l), rope.line_end_offset(l));
                s.range_to_bounds(&(a..b)).map(|r| (l, r))
            })
            .collect()
    })
}

fn overlaps(a: &Bounds<Pixels>, b: &Bounds<Pixels>) -> bool {
    a.left() < b.right() && b.left() < a.right() && a.top() < b.bottom() && b.top() < a.bottom()
}

/// 툴바가 떴으면 `lines` 줄들의 글(빈 줄은 빼고)과 겹치지 않는다. 겹친 줄 번호들을 돌려준다.
fn covered(cx: &mut TestAppContext, h: &Harness, lines: std::ops::Range<usize>, text: &str) -> Vec<usize> {
    let Some(b) = bar(cx, h) else { return Vec::new() };
    let src: Vec<&str> = text.lines().collect();
    line_rects(cx, lines).into_iter().filter(|(l, r)| !src[*l].trim().is_empty() && overlaps(&b, r)).map(|(l, _)| l).collect()
}

fn table(rows: usize, cell: &str) -> String {
    let mut s = format!("| 항목 | 내용 |\n| ---- | {} |\n", "-".repeat(cell.chars().count().max(3)));
    for i in 0..rows {
        s.push_str(&format!("| {i:>4} | {cell} |\n"));
    }
    s
}

#[gpui::test]
fn table_toolbar_never_covers_the_table_or_the_line_above(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let mut problems = Vec::new();

    // ① 문서 맨 위 표(머리 줄 = 첫 줄)
    let t1 = table(3, "짧은 값");
    show(cx, &h, &t1, 2);
    let b1 = bar(cx, &h);
    assert!(b1.is_some(), "좁은 표면 툴바가 뜬다(표 오른쪽)");
    problems.extend(covered(cx, &h, 0..5, &t1).into_iter().map(|l| format!("맨 위 표: {l}줄을 덮음")));

    // ② 글 아래 표: 머리 줄과 그 위 줄 모두 덮지 않는다
    let t2 = format!("# 제목\n\n앞 문단이 표 바로 위에 있습니다.\n{}\n뒤 문단\n", table(3, "값"));
    show(cx, &h, &t2, 6);
    assert!(bar(cx, &h).is_some());
    problems.extend(covered(cx, &h, 0..9, &t2).into_iter().map(|l| format!("글 아래 표: {l}줄을 덮음")));

    // ③ 긴 표를 굴려 머리 줄이 화면 위로 지나간 채(캐럿은 표 가운데)
    let t3 = format!("머리말\n\n{}\n끝\n", table(300, "값"));
    show(cx, &h, &t3, 250);
    problems.extend(covered(cx, &h, 0..t3.lines().count(), &t3).into_iter().map(|l| format!("긴 표: {l}줄을 덮음")));
    assert!(bar(cx, &h).is_some(), "긴 좁은 표도 오른쪽에 뜬다");

    // ④ 편집기보다 넓은 표: 오른쪽 자리가 없으면 아래·위 또는 띄우지 않음 — 어느 쪽이든 표 글은 덮지 않는다
    let wide = "가".repeat(400);
    let t4 = format!("앞\n\n{}\n뒤\n", table(3, &wide));
    show(cx, &h, &t4, 4);
    problems.extend(covered(cx, &h, 2..7, &t4).into_iter().map(|l| format!("넓은 표: {l}줄을 덮음")));

    // ⑤ 분할 보기(편집기 + 미리보기)
    run_command(cx, &h, "view.mode_split");
    show(cx, &h, &t2, 6);
    problems.extend(covered(cx, &h, 0..9, &t2).into_iter().map(|l| format!("분할 보기: {l}줄을 덮음")));

    assert!(problems.is_empty(), "{problems:#?}");
}

/// 자리 고르기 규칙(순수 계산): 오른쪽 → 아래 → 위, 모두 안 되면 `None`.
#[gpui::test]
fn table_spot_prefers_right_then_below_then_above(_cx: &mut TestAppContext) {
    use crate::context_bar::{TableRows, table_spot};
    use gpui::{point, px, size};
    let line = |y: f32, w: f32| Bounds::new(point(px(10.), px(y)), size(px(w), px(20.)));
    let view = Bounds::new(point(px(0.), px(0.)), size(px(600.), px(400.)));
    let bar = size(px(150.), px(28.));
    let gap = px(4.);
    let rows = TableRows { lines: vec![line(100., 200.), line(120., 200.), line(140., 200.)], head: true, tail: true };
    let (x, y) = table_spot(&rows, view, bar, gap).unwrap();
    assert!(x >= px(210.) && y == px(100.), "오른쪽, 머리 줄 높이: {x:?} {y:?}");
    let wide = TableRows { lines: vec![line(100., 560.), line(120., 560.), line(140., 560.)], head: true, tail: true };
    let (_, y) = table_spot(&wide, view, bar, gap).unwrap();
    assert_eq!(y, px(164.), "넓으면 아래");
    let wide_bottom = TableRows { lines: vec![line(330., 560.), line(350., 560.), line(370., 560.)], head: true, tail: true };
    let (_, y) = table_spot(&wide_bottom, view, bar, gap).unwrap();
    assert_eq!(y, px(330. - 28. - 4.), "아래 자리가 없으면 위");
    let full = TableRows { lines: (0..20).map(|i| line(i as f32 * 20., 560.)).collect(), head: false, tail: false };
    assert_eq!(table_spot(&full, view, bar, gap), None, "자리가 없으면 띄우지 않는다");
}
