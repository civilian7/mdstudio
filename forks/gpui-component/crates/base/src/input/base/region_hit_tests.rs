// lumiStudio: 새 파일 (2026-11-06) — 편집기 화면 영역 판정 시험(`state.rs` 시험 모듈 안에 붙는다, region_hit.rs)
use super::*;
use gpui::{TestAppContext, VisualTestContext};

use crate::input::{EditorRegion, EditorScrollbarAxis, GutterPart, ScrollJump};

fn long_text(lines: usize, width: usize) -> String {
    (0..lines).map(|i| format!("{i:04} {}", "x".repeat(width))).collect::<Vec<_>>().join("\n")
}

/// 줄 번호·북마크 거터·접기를 켠 편집기(초점, 캐럿은 0). 창 크기는 시험 창 기본.
fn editor_with(
    cx: &mut TestAppContext,
    text: &str,
    f: impl FnOnce(InputBaseState<EditorMode>) -> InputBaseState<EditorMode> + 'static,
) -> (Entity<InputBaseState<EditorMode>>, VisualTestContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::build_editor(cx, move |s| f(s.line_number(true).bookmark_gutter(true)));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input.clone();
    let text = text.to_string();
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(&text, window, cx);
            state.focus(window, cx);
        });
    });
    cx.run_until_parked();
    (input, cx)
}

#[gpui::test]
fn gutter_parts_text_and_outside(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "a\nb\nc\nd", |s| s);
    input.read_with(&cx, |s, _| {
        for (line, part) in [(0, GutterPart::Bookmark), (2, GutterPart::LineNumber), (3, GutterPart::Margin)] {
            let p = s.region_point(EditorRegion::Gutter { line: Some(line), part }).expect("거터 칸 자리");
            assert_eq!(s.region_at(p), EditorRegion::Gutter { line: Some(line), part });
            // 북마크 칸 판정은 기존 판정과 같은 줄이다
            if part == GutterPart::Bookmark {
                assert_eq!(s.bookmark_gutter_line_at(p), Some(line));
            }
        }
        let t = s.region_point(EditorRegion::Text).expect("글 자리");
        assert_eq!(s.region_at(t), EditorRegion::Text);
        assert_eq!(s.region_at(point(px(-50.), px(-50.))), EditorRegion::Outside);
        // 짧은 글: 스크롤바·미니맵 없음
        assert!(s.region_point(EditorRegion::Scrollbar(EditorScrollbarAxis::Vertical)).is_none());
        assert!(s.region_point(EditorRegion::Minimap).is_none());
    });
    // 거터를 끄면 북마크 칸이 없다
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_bookmark_gutter(false, cx)));
    cx.run_until_parked();
    input.read_with(&cx, |s, _| {
        assert!(s.region_point(EditorRegion::Gutter { line: Some(0), part: GutterPart::Bookmark }).is_none());
        let p = s.region_point(EditorRegion::Gutter { line: Some(1), part: GutterPart::LineNumber }).expect("줄 번호");
        assert_eq!(s.region_at(p), EditorRegion::Gutter { line: Some(1), part: GutterPart::LineNumber });
    });
}

#[gpui::test]
fn fold_column_is_its_own_part(cx: &mut TestAppContext) {
    let (input, cx) = editor_with(cx, "# 제목\n\n본문\n\n## 둘\n\n끝", |s| s.folding(true));
    input.read_with(&cx, |s, _| {
        let p = s.region_point(EditorRegion::Gutter { line: Some(0), part: GutterPart::Fold }).expect("접기 칸");
        assert_eq!(s.region_at(p), EditorRegion::Gutter { line: Some(0), part: GutterPart::Fold });
        // 줄 번호는 접기 칸 왼쪽
        let n = s.region_point(EditorRegion::Gutter { line: Some(0), part: GutterPart::LineNumber }).expect("줄 번호");
        assert!(n.x < p.x);
    });
}

#[gpui::test]
fn scrollbars_and_scroll_only_moves(cx: &mut TestAppContext) {
    let text = long_text(400, 400);
    let (input, mut cx) = editor_with(cx, &text, |s| s.soft_wrap(false));
    let (v, h) = input.read_with(&cx, |s, _| {
        (
            s.region_point(EditorRegion::Scrollbar(EditorScrollbarAxis::Vertical)).expect("세로 스크롤바"),
            s.region_point(EditorRegion::Scrollbar(EditorScrollbarAxis::Horizontal)).expect("가로 스크롤바"),
        )
    });
    let before = input.read_with(&cx, |s, _| (s.cursor(), s.selected_range()));
    // 여기로 스크롤(세로 1/3 자리) — 캐럿·선택은 그대로
    cx.update(|_, cx| input.update(cx, |s, cx| assert!(s.scroll_here(v, cx))));
    cx.run_until_parked();
    let y1 = input.read_with(&cx, |s, _| s.scroll_offset().y);
    assert!(y1 < px(0.), "아래로 스크롤했다: {y1:?}");
    cx.update(|_, cx| input.update(cx, |s, cx| assert!(s.scroll_here(h, cx))));
    cx.run_until_parked();
    assert!(input.read_with(&cx, |s, _| s.scroll_offset().x) < px(0.), "오른쪽으로 스크롤했다");
    for (jump, check) in [
        (ScrollJump::Top, Box::new(|o: Point<Pixels>| o.y == px(0.)) as Box<dyn Fn(Point<Pixels>) -> bool>),
        (ScrollJump::PageDown, Box::new(|o: Point<Pixels>| o.y < px(0.))),
        (ScrollJump::Bottom, Box::new(move |o: Point<Pixels>| o.y < y1)),
        (ScrollJump::Left, Box::new(|o: Point<Pixels>| o.x == px(0.))),
        (ScrollJump::Right, Box::new(|o: Point<Pixels>| o.x < px(0.))),
    ] {
        cx.update(|_, cx| input.update(cx, |s, cx| s.scroll_jump(jump, cx)));
        cx.run_until_parked();
        let o = input.read_with(&cx, |s, _| s.scroll_offset());
        assert!(check(o), "{jump:?} → {o:?}");
    }
    assert_eq!(input.read_with(&cx, |s, _| (s.cursor(), s.selected_range())), before, "스크롤만 한다");
    // 글 영역에서는 여기로 스크롤이 일하지 않는다
    let t = input.read_with(&cx, |s, _| s.region_point(EditorRegion::Text).expect("글"));
    cx.update(|_, cx| input.update(cx, |s, cx| assert!(!s.scroll_here(t, cx))));
}

#[gpui::test]
fn minimap_band_is_its_own_region(cx: &mut TestAppContext) {
    let text = long_text(400, 20);
    let (input, mut cx) = editor_with(cx, &text, |s| s);
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_minimap(true, cx)));
    cx.run_until_parked();
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    let m = input.read_with(&cx, |s, _| s.region_point(EditorRegion::Minimap).expect("미니맵 띠"));
    input.read_with(&cx, |s, _| {
        // 세로 스크롤바는 미니맵 오른쪽 끝
        let v = s.region_point(EditorRegion::Scrollbar(EditorScrollbarAxis::Vertical)).expect("세로 스크롤바");
        assert!(v.x > m.x);
    });
    let before = input.read_with(&cx, |s, _| s.cursor());
    let bottom = input.read_with(&cx, |s, _| s.minimap_stats().unwrap().band.bottom() - px(2.));
    let at = point(m.x, bottom);
    cx.update(|_, cx| input.update(cx, |s, cx| assert!(s.scroll_here(at, cx))));
    cx.run_until_parked();
    assert!(input.read_with(&cx, |s, _| s.scroll_offset().y) < px(0.), "띠 아래쪽으로 이동");
    assert_eq!(input.read_with(&cx, |s, _| s.cursor()), before);
}

fn right_click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    use gpui::{Modifiers, MouseButton};
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn right_click_outside_text_keeps_caret_when_asked(cx: &mut TestAppContext) {
    let (input, mut cx) = editor_with(cx, "a\nbb\nccc\ndddd", |s| s);
    let gutter = input.read_with(&cx, |s, _| {
        s.region_point(EditorRegion::Gutter { line: Some(2), part: GutterPart::LineNumber }).expect("줄 번호")
    });
    // 기본(꺼짐): 예전처럼 누른 자리로 캐럿
    right_click(&mut cx, gutter);
    assert_ne!(input.read_with(&cx, |s, _| s.cursor()), 0, "기본은 캐럿이 옮겨진다");
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_selected_range(3..6, cx)));
    cx.update(|_, cx| input.update(cx, |s, _| s.set_region_context_menus(true)));
    right_click(&mut cx, gutter);
    assert_eq!(input.read_with(&cx, |s, _| s.selected_range()), 3..6, "거터 오른쪽 누르기는 선택을 그대로 둔다");
    // 글 영역은 예전 그대로(선택 밖이면 캐럿이 옮겨진다)
    let text = input.read_with(&cx, |s, _| s.region_point(EditorRegion::Text).expect("글"));
    right_click(&mut cx, text);
    assert!(input.read_with(&cx, |s, _| s.selected_range()).is_empty(), "글 영역은 누른 자리로");
}

#[gpui::test]
fn right_click_on_scrollbar_neither_scrolls_nor_moves_caret_when_asked(cx: &mut TestAppContext) {
    let text = long_text(400, 20);
    let (input, mut cx) = editor_with(cx, &text, |s| s);
    cx.update(|_, cx| input.update(cx, |s, _| s.set_region_context_menus(true)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let v = input.read_with(&cx, |s, _| s.region_point(EditorRegion::Scrollbar(EditorScrollbarAxis::Vertical)).expect("세로 스크롤바"));
    let below = point(v.x, v.y + px(150.));
    right_click(&mut cx, below);
    input.read_with(&cx, |s, _| {
        assert_eq!(s.scroll_offset().y, px(0.), "오른쪽 누르기로 막대가 움직이지 않는다");
        assert_eq!(s.cursor(), 0, "캐럿 그대로");
    });
}
