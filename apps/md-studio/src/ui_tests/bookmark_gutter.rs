//! 거터 북마크 칸(줄 번호 위에 겹쳐 그림, 2026-11-06): 실제 마우스 누르기로 북마크가 켜지고 꺼진다.

use super::*;
use gpui::{Modifiers, MouseButton, VisualTestContext};

#[gpui::test]
fn gutter_click_toggles_bookmark_in_the_app_editor(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "l0\nl1\nl2\nl3\nl4\nl5\n", 0..0);
    focus_editor(cx, &h);
    frame(cx, &h);
    let e = editor(cx);
    let lines = |cx: &mut TestAppContext| cx.read(|cx| e.read(cx).bookmarks().iter().map(|b| b.line).collect::<Vec<_>>());
    let at = cx.read(|cx| e.read(cx).bookmark_gutter_point(2)).expect("북마크 칸 자리");
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    frame(cx, &h);
    assert_eq!(lines(cx), [2], "거터를 누르면 그 줄에 북마크");
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(lines(cx).is_empty(), "다시 누르면 꺼진다");
}

/// 북마크 표식이 실제로 그려진다(번호 상자 칠하기가 늘어난다).
#[gpui::test]
fn bookmark_mark_is_painted(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "l0\nl1\nl2\nl3\n", 0..0);
    focus_editor(cx, &h);
    frame(cx, &h);
    let paths = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, _| window.rendered_quads().len()).unwrap();
    let before = paths(cx);
    run_command(cx, &h, "go.bookmark_toggle");
    frame(cx, &h);
    let e = editor(cx);
    let (n, gp) = cx.read(|cx| (e.read(cx).bookmarks().len(), e.read(cx).bookmark_gutter_point(0).is_some()));
    assert!(paths(cx) > before, "북마크 표식이 그려져야 한다({before} → {}, 북마크 {n}개, 거터 {gp})", paths(cx));
}

/// 문서를 읽어 줄 수가 크게 늘어도 거터 너비(글 시작 x)가 변하지 않는다.
#[gpui::test]
fn gutter_width_does_not_change_with_line_count(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "한 줄\n", 0..0);
    focus_editor(cx, &h);
    frame(cx, &h);
    let e = editor(cx);
    let left = |cx: &mut TestAppContext| cx.read(|cx| e.read(cx).text_geometry()).map(|g| g.text_left).expect("기하");
    let small = left(cx);
    let big: String = (0..3000).map(|i| format!("줄 {i}\n")).collect();
    set_text(cx, &h, &big, 0..0);
    frame(cx, &h);
    assert_eq!(left(cx), small, "줄 수가 3,000으로 늘어도 거터 너비는 같다");
}

/// 지금 탭 편집기의 글 시작 x(= 거터 너비).
fn text_left(cx: &mut TestAppContext) -> gpui::Pixels {
    let e = editor(cx);
    cx.read(|cx| e.read(cx).text_geometry()).map(|g| g.text_left).expect("기하")
}

/// 감시 시계(1.5초 틱 — 바깥 변경·자동 저장·복구 사본)가 몇 번 돌게 한다. 프레임마다 거터 너비를 적는다.
fn ticks_widths(cx: &mut TestAppContext, h: &Harness) -> Vec<gpui::Pixels> {
    let mut out = Vec::new();
    for _ in 0..8 {
        cx.executor().advance_clock(std::time::Duration::from_millis(500));
        frame(cx, h);
        out.push(text_left(cx));
    }
    out
}

/// 문서를 열면 첫 프레임의 거터 너비가 감시 틱이 돈 뒤와 같다 — 예전에는 거터 단추 칸(16px, Git 변경 줄 표시 — 2026-11-13 없앰)이
/// 감시 틱이 처음 돌 때 생겨 11줄 문서도 좁았다가 넓어졌다(2026-11-06).
#[gpui::test]
fn gutter_width_is_stable_after_opening_a_file(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let body: String = (1..=11).map(|i| format!("줄 {i}\n")).collect();
    save_to(cx, &h, "a.md", &body);
    let first = text_left(cx);
    let later = ticks_widths(cx, &h);
    assert!(later.iter().all(|w| *w == first), "연 뒤 첫 프레임 {first:?}, 이후 {later:?}");
}

/// 탭을 옮겨도 거터 너비가 그대로다(배경 탭은 고를 때 처음 계산되던 칸이 그때 생겼다).
#[gpui::test]
fn gutter_width_is_stable_across_tab_switch(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    save_to(cx, &h, "a.md", "가\n나\n");
    save_to(cx, &h, "b.md", "다\n라\n");
    let _ = ticks_widths(cx, &h);
    let b = text_left(cx);
    // 앞 탭(a.md)으로 — 이 탭은 아직 지금 탭이었던 적이 거의 없다
    let a = area(cx);
    let n = tab_count(cx);
    for ix in [n - 2, n - 1] {
        cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.select(ix, window, cx))).unwrap();
        frame(cx, &h);
        let first = text_left(cx);
        assert_eq!(first, b, "탭을 옮긴 첫 프레임");
        let later = ticks_widths(cx, &h);
        assert!(later.iter().all(|w| *w == first), "옮긴 뒤 첫 프레임 {first:?}, 이후 {later:?}");
    }
}

/// 이름 없는 새 문서와 파일 문서의 거터 너비가 같다(탭을 옮겨도 글이 옆으로 움직이지 않게).
#[gpui::test]
fn gutter_width_same_for_untitled_and_file(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    frame(cx, &h);
    let untitled = text_left(cx);
    save_to(cx, &h, "a.md", "가\n");
    let _ = ticks_widths(cx, &h);
    assert_eq!(text_left(cx), untitled);
}

/// 미리보기만 보기에서 키보드로 굴러간다(초점이 미리보기로 온다).
#[gpui::test]
fn preview_only_scrolls_with_the_keyboard(cx: &mut TestAppContext) {
    let h = start(cx);
    let doc: String = (0..400).map(|i| format!("## 제목 {i}\n\n문단 {i} 내용입니다.\n\n")).collect();
    set_text(cx, &h, &doc, 0..0);
    run_command(cx, &h, "view.mode_preview");
    wait_until(cx, "미리보기 블록", |cx| {
        let t = active_tab(cx);
        let p = cx.read(|cx| t.read(cx).preview_entity().clone());
        cx.read(|cx| p.read(cx).block_count_for_test(cx)) > 50
    });
    frame(cx, &h);
    let t = active_tab(cx);
    let p = cx.read(|cx| t.read(cx).preview_entity().clone());
    let top = |cx: &mut TestAppContext| cx.read(|cx| p.read(cx).scroll_top_for_test(cx));
    let start = top(cx);
    press(cx, &h, "pagedown");
    frame(cx, &h);
    let after = top(cx);
    assert_ne!(after, start, "PageDown 으로 굴러야 한다({start:?} → {after:?})");
    press(cx, &h, "home");
    frame(cx, &h);
    assert_eq!(top(cx), (0, 0.0), "Home = 맨 위");
}

/// 미리보기만 보기에서 휠로 굴린 자리가 유지된다(2026-12-10 사용자 보고: 원래 자리로 되돌아갔다). 숨은 편집기는 그려지지 않아
/// 맨 윗줄·스크롤 자리가 옛 값에 멈춰 있는데, 맞추기가 그 옛 줄을 "편집기가 움직였다"로 보고 미리보기를 되돌렸다.
#[gpui::test]
fn preview_only_keeps_the_wheel_scroll(cx: &mut TestAppContext) {
    use gpui::{Modifiers, ScrollDelta, ScrollWheelEvent, VisualTestContext, point, px};
    let h = start(cx);
    let doc: String = (0..400).map(|i| format!("## 제목 {i}\n\n문단 {i} 내용입니다.\n\n")).collect();
    set_text(cx, &h, &doc, 0..0);
    frame(cx, &h);
    run_command(cx, &h, "view.mode_preview");
    wait_until(cx, "미리보기 블록", |cx| {
        let t = active_tab(cx);
        let p = cx.read(|cx| t.read(cx).preview_entity().clone());
        cx.read(|cx| p.read(cx).block_count_for_test(cx)) > 50
    });
    frame(cx, &h);
    let t = active_tab(cx);
    let p = cx.read(|cx| t.read(cx).preview_entity().clone());
    let top = |cx: &mut TestAppContext| cx.read(|cx| p.read(cx).scroll_top_for_test(cx));
    let start = top(cx);
    {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        let size = vcx.update(|window, _| window.viewport_size());
        let at = point(size.width / 2., size.height / 2.);
        vcx.simulate_mouse_move(at, None, Modifiers::none());
        for _ in 0..5 {
            vcx.simulate_event(ScrollWheelEvent { position: at, delta: ScrollDelta::Pixels(point(px(0.), px(-300.))), modifiers: Modifiers::none(), ..Default::default() });
            vcx.run_until_parked();
        }
    }
    frame(cx, &h);
    let scrolled = top(cx);
    assert!(scrolled.0 > start.0 + 3, "휠로 굴러야 한다({start:?} → {scrolled:?})");
    // 맞추기 틱이 여러 번 돌아도(조용한 시간 지나서도) 그 자리에 있다
    for _ in 0..10 {
        cx.executor().advance_clock(std::time::Duration::from_millis(200));
        cx.run_until_parked();
        frame(cx, &h);
    }
    let after = top(cx);
    assert!(after.0 + 1 >= scrolled.0, "휠로 굴린 자리에서 되돌아가면 안 된다({scrolled:?} → {after:?})");
}

/// 거터 너비 ≤ 82.5px(UI 13px·배율 1 기준 예전 80.15px): 북마크 14 + 린트 진단 표식 12(2026-11-07) + 줄 번호 5자리 + 접기 12 + 여백 2 + 본문 앞 빈 칸 6(2026-11-08).
/// 단추 칸(16px)을 잡지 않고, 줄 수가 66,510 으로 늘어도 같다.
#[gpui::test]
fn gutter_is_narrow(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "한 줄
", 0..0);
    focus_editor(cx, &h);
    frame(cx, &h);
    let e = editor(cx);
    assert!(cx.read(|cx| !e.read(cx).gutter_actions_enabled()), "거터 단추 칸 없음(Git 변경 줄 표시는 2026-11-13 없앴다)");
    let g = |cx: &mut TestAppContext| cx.read(|cx| e.read(cx).text_geometry()).map(|g| g.gutter_width.as_f32()).expect("기하");
    let small = g(cx);
    eprintln!("GUTTER small = {small}");
    assert!(small <= 82.5, "거터 너비 {small}px");
    let big: String = (0..66510).map(|i| format!("줄 {i}
")).collect();
    set_text(cx, &h, &big, 0..0);
    frame(cx, &h);
    assert_eq!(g(cx), small, "5자리 고정");
}

#[gpui::test]
#[ignore = "측정"]
fn measure_gutter_width(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "한 줄\n", 0..0);
    focus_editor(cx, &h);
    frame(cx, &h);
    let e = editor(cx);
    let g = |cx: &mut TestAppContext| cx.read(|cx| e.read(cx).text_geometry()).map(|g| (g.gutter_width.as_f32(), g.text_left.as_f32() - g.viewport.origin.x.as_f32(), g.cell_width.as_f32())).expect("기하");
    eprintln!("GUTTER small (gutter_width, text_offset, cell) = {:?}", g(cx));
    let big: String = (0..66510).map(|i| format!("줄 {i}\n")).collect();
    set_text(cx, &h, &big, 0..0);
    frame(cx, &h);
    eprintln!("GUTTER 66510줄 (gutter_width, text_offset, cell) = {:?}", g(cx));
}

/// 북마크 칸 위에 마우스를 올리면 그 줄에 흐린 북마크 기호가 보이고(눌러 달 수 있다는 암시), 벗어나면 사라진다.
#[gpui::test]
fn hovering_the_bookmark_column_shows_a_faint_mark(cx: &mut TestAppContext) {
    use gpui::{Modifiers, VisualTestContext};
    let h = start(cx);
    set_text(cx, &h, "a\nb\nc\n", 0..0);
    focus_editor(cx, &h);
    frame(cx, &h);
    let e = editor(cx);
    let at = cx.read(|cx| e.read(cx).bookmark_gutter_point(1)).expect("북마크 칸 자리");
    let count = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, _| window.rendered_paths().len()).unwrap();
    let base = count(cx);
    VisualTestContext::from_window(h.window, cx).simulate_mouse_move(at, None, Modifiers::none());
    frame(cx, &h);
    assert!(count(cx) > base, "칸 위에서 흐린 기호가 그려진다({base} → {})", count(cx));
    VisualTestContext::from_window(h.window, cx).simulate_mouse_move(gpui::point(at.x + gpui::px(300.), at.y), None, Modifiers::none());
    frame(cx, &h);
    assert_eq!(count(cx), base, "벗어나면 사라진다");
}

/// 여러 줄을 선택하면 선택된 줄의 거터 배경이 칠해진다(한 줄 선택에서는 늘지 않는다).
#[gpui::test]
fn multi_line_selection_tints_the_gutter(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "aaa\nbbb\nccc\nddd\n", 1..2);
    focus_editor(cx, &h);
    frame(cx, &h);
    let quads = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, _| window.rendered_quads().len()).unwrap();
    let one = quads(cx);
    set_text(cx, &h, "aaa\nbbb\nccc\nddd\n", 1..10);
    focus_editor(cx, &h);
    frame(cx, &h);
    assert!(quads(cx) >= one + 3, "선택된 세 줄의 거터가 칠해진다({one} → {})", quads(cx));
}
