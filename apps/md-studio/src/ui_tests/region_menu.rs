//! 편집기 문맥 메뉴가 누른 영역(본체 · 거터 · 미니맵 · 스크롤바)에 맞게 바뀐다(src/editor_region_menu.rs, 2026-11-06).
//! 실제 마우스 오른쪽 누르기로 연다. 거터·미니맵·스크롤바 누르기는 캐럿·선택을 옮기지 않는다.

use super::*;
use gpui::{Modifiers, MouseButton, VisualTestContext};
use gpui_kit::base::input::{EditorRegion, EditorScrollbarAxis, GutterPart};

use crate::editor_region_menu::last_region;

fn right_click(cx: &mut TestAppContext, h: &Harness, at: gpui::Point<gpui::Pixels>) {
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    vcx.run_until_parked();
    frame(cx, h);
}

fn point_of(cx: &mut TestAppContext, region: EditorRegion) -> gpui::Point<gpui::Pixels> {
    let e = editor(cx);
    cx.read(|cx| e.read(cx).region_point(region)).unwrap_or_else(|| panic!("{region:?} 자리"))
}

fn selection(cx: &mut TestAppContext) -> std::ops::Range<usize> {
    let e = editor(cx);
    cx.read(|cx| e.read(cx).selected_range())
}

fn long_doc(lines: usize) -> String {
    (0..lines).map(|i| format!("줄 {i} {}\n", "가나다라 ".repeat(30))).collect()
}

#[gpui::test]
fn gutter_right_click_shows_line_menu_and_keeps_caret(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "l0\nl1\nl2\nl3\nl4\n", 0..1);
    focus_editor(cx, &h);
    let gutter = EditorRegion::Gutter { line: Some(3), part: GutterPart::LineNumber };
    let at = point_of(cx, gutter);
    right_click(cx, &h, at);
    assert_eq!(cx.read(last_region), Some(gutter), "줄 번호 위 = 거터 메뉴");
    assert_eq!(selection(cx), 0..1, "거터 오른쪽 누르기는 선택을 옮기지 않는다");
    // 메뉴 모양(묶음 구분선 셋 · 북마크 / 이 줄 / 표시)
    let shape = popup_shape(cx, crate::editor_region_menu::GUTTER_POPUP);
    let names: Vec<&str> = shape.iter().map(|s| s.split('(').next().unwrap_or(s).trim()).collect();
    assert_eq!(
        names,
        ["이 줄 북마크 설정/해제", "다음 북마크", "이전 북마크", "북마크 모두 지우기", "---", "이 줄로 이동", "이 줄 선택", "이 줄 복사", "이 줄 복제", "이 줄 지우기", "---", "줄 번호"],
        "{shape:?}"
    );
    // 첫 항목 = 누른 줄(3)에 북마크(캐럿 줄 0 이 아니다)
    press(cx, &h, "down");
    press(cx, &h, "enter");
    let e = editor(cx);
    wait_until(cx, "누른 줄에 북마크", |cx| cx.read(|cx| e.read(cx).bookmarks().iter().map(|b| b.line).collect::<Vec<_>>()) == vec![3]);
    assert_eq!(selection(cx), 0..1, "북마크를 달아도 선택은 그대로");

    // 북마크 칸도 같은 거터 메뉴, 「이 줄 선택」은 그 줄을 고른다(명시 명령)
    let at = point_of(cx, EditorRegion::Gutter { line: Some(1), part: GutterPart::Bookmark });
    right_click(cx, &h, at);
    assert!(matches!(cx.read(last_region), Some(EditorRegion::Gutter { line: Some(1), .. })));
    run_command(cx, &h, "editor.gutter_select");
    wait_until(cx, "그 줄 선택", |cx| selection(cx) == (3..6));
}

#[gpui::test]
fn body_right_click_keeps_the_editor_menu(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "첫 줄 글\n둘째 줄\n", 0..0);
    focus_editor(cx, &h);
    let at = point_of(cx, EditorRegion::Text);
    right_click(cx, &h, at);
    assert_eq!(cx.read(last_region), None, "본체는 기존 편집기 메뉴");
    assert_ne!(selection(cx), 0..0, "본체 오른쪽 누르기는 예전처럼 누른 자리로 캐럿");
    let shape = popup_shape(cx, crate::editor_menu::EDITOR_POPUP);
    assert!(shape.iter().any(|s| s.starts_with("실행 취소")), "{shape:?}");
}

#[gpui::test]
fn scrollbar_right_click_scrolls_without_moving_the_caret(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, &long_doc(400), 0..0);
    focus_editor(cx, &h);
    let region = EditorRegion::Scrollbar(EditorScrollbarAxis::Vertical);
    let at = point_of(cx, region);
    right_click(cx, &h, at);
    assert_eq!(cx.read(last_region), Some(region));
    assert_eq!(selection(cx), 0..0, "스크롤바 오른쪽 누르기는 캐럿을 옮기지 않는다");
    let shape = popup_shape(cx, crate::editor_region_menu::VSCROLL_POPUP);
    assert_eq!(shape.len(), 7, "여기로 | 맨 위·맨 아래 | 한 쪽 위·아래: {shape:?}");
    // 첫 항목 = 여기로 스크롤
    press(cx, &h, "down");
    press(cx, &h, "enter");
    let e = editor(cx);
    wait_until(cx, "아래로 스크롤", |cx| cx.read(|cx| e.read(cx).scroll_offset().y) < gpui::px(0.));
    run_command(cx, &h, "editor.scroll_top");
    wait_until(cx, "맨 위", |cx| cx.read(|cx| e.read(cx).scroll_offset().y) == gpui::px(0.));
    assert_eq!(selection(cx), 0..0, "스크롤만 한다");
}

#[gpui::test]
fn minimap_right_click_shows_minimap_menu(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, &long_doc(300), 0..0);
    focus_editor(cx, &h);
    let e = editor(cx);
    if !cx.read(|cx| e.read(cx).minimap()) {
        run_command(cx, &h, "view.minimap");
    }
    frame(cx, &h);
    frame(cx, &h);
    let e = editor(cx);
    assert!(cx.read(|cx| e.read(cx).minimap()), "미니맵 켜짐");
    let at = point_of(cx, EditorRegion::Minimap);
    right_click(cx, &h, at);
    assert_eq!(cx.read(last_region), Some(EditorRegion::Minimap));
    assert_eq!(selection(cx), 0..0, "미니맵 오른쪽 누르기는 캐럿을 옮기지 않는다");
    let shape = popup_shape(cx, crate::editor_region_menu::MINIMAP_POPUP);
    assert!(shape.last().is_some_and(|s| s.starts_with("미니맵")), "끝 항목 = 미니맵 표시: {shape:?}");
    // 미니맵 끄기(체크 항목)
    run_command(cx, &h, "view.minimap");
    let e = editor(cx);
    assert!(!cx.read(|cx| e.read(cx).minimap()), "미니맵 꺼짐");
}

#[gpui::test]
fn fold_column_right_click_folds_that_section(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "# 제목

본문 1
본문 2

## 둘

끝
", 0..0);
    focus_editor(cx, &h);
    // 구문 트리(접기 후보)가 준비될 때까지
    let e = editor(cx);
    wait_until(cx, "접기 후보", |cx| cx.read(|cx| e.read(cx).fold_state_at_line(0)).is_some());
    frame(cx, &h);
    let region = EditorRegion::Gutter { line: Some(0), part: GutterPart::Fold };
    let at = point_of(cx, region);
    right_click(cx, &h, at);
    assert_eq!(cx.read(last_region), Some(region), "접기 칸 = 접기 메뉴");
    assert_eq!(selection(cx), 0..0);
    let shape = popup_shape(cx, crate::editor_region_menu::FOLD_POPUP);
    assert!(shape[0].starts_with("이 구역 접기") && !shape[0].ends_with('~'), "{shape:?}");
    // 펼친 구역이면 펼치기는 나오지 않는다(해당 없는 항목은 흐리게 두지 않고 숨긴다, 2026-11-13)
    assert!(!shape.iter().any(|s| s.starts_with("이 구역 펼치기")), "{shape:?}");
    assert!(shape.iter().any(|s| s.starts_with("[제목 수준까지 접기")), "{shape:?}");
    run_command(cx, &h, "editor.gutter_fold");
    wait_until(cx, "접힘", |cx| cx.read(|cx| e.read(cx).fold_state_at_line(0)) == Some(true));
}

/// 영역 메뉴의 읽기 항목은 읽기 전용 편집기에서도 흐리지 않는다. 글을 고치는 「이 줄 복제·지우기」(2026-11-12)만 흐린다.
#[gpui::test]
fn region_menus_stay_enabled_when_read_only(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "l0
l1
l2
", 0..0);
    run_command(cx, &h, "view.read_only");
    focus_editor(cx, &h);
    let at = point_of(cx, EditorRegion::Gutter { line: Some(1), part: GutterPart::LineNumber });
    right_click(cx, &h, at);
    let shape = popup_shape(cx, crate::editor_region_menu::GUTTER_POPUP);
    let writes = |s: &&String| s.contains("이 줄 복제") || s.contains("이 줄 지우기");
    assert!(shape.iter().filter(|s| s.contains("이 줄") && !writes(s)).all(|s| !s.ends_with('~')), "{shape:?}");
    assert!(shape.iter().filter(writes).count() == 2 && shape.iter().filter(writes).all(|s| s.ends_with('~')), "고치는 항목은 흐림: {shape:?}");
    run_command(cx, &h, "view.read_only");
}

/// 줄 바꿈을 끄면 가로 스크롤바 메뉴(여기로 | 맨 왼쪽·맨 오른쪽).
#[gpui::test]
fn horizontal_scrollbar_right_click_shows_horizontal_menu(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let wide: String = (0..60).map(|i| format!("{i} {}\n", "abcdefghij".repeat(60))).collect();
    set_text(cx, &h, &wide, 0..0);
    focus_editor(cx, &h);
    let e = editor(cx);
    if cx.read(|cx| e.read(cx).soft_wrap_enabled()) {
        run_command(cx, &h, "view.word_wrap");
    }
    frame(cx, &h);
    frame(cx, &h);
    let region = EditorRegion::Scrollbar(EditorScrollbarAxis::Horizontal);
    let at = point_of(cx, region);
    right_click(cx, &h, at);
    assert_eq!(cx.read(last_region), Some(region));
    assert_eq!(selection(cx), 0..0);
    run_command(cx, &h, "editor.scroll_right");
    let e = editor(cx);
    wait_until(cx, "오른쪽 끝", |cx| cx.read(|cx| e.read(cx).scroll_offset().x) < gpui::px(0.));
    run_command(cx, &h, "editor.scroll_left");
    wait_until(cx, "왼쪽 끝", |cx| cx.read(|cx| e.read(cx).scroll_offset().x) == gpui::px(0.));
}

/// 나눈 편집기: 둘째 칸 거터를 누르면 그 칸이 대상(북마크는 누른 줄에).
#[gpui::test]
fn split_pane_gutter_menu_targets_the_pressed_pane(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "l0\nl1\nl2\nl3\n", 0..0);
    focus_editor(cx, &h);
    run_command(cx, &h, "view.split_right");
    frame(cx, &h);
    let tab = active_tab(cx);
    let panes = cx.read(|cx| tab.read(cx).panes());
    assert_eq!(panes.len(), 2, "나뉘었다");
    let region = EditorRegion::Gutter { line: Some(2), part: GutterPart::LineNumber };
    for pane in &panes {
        let at = cx.read(|cx| pane.read(cx).region_point(region)).expect("칸마다 거터");
        right_click(cx, &h, at);
        assert_eq!(cx.read(last_region), Some(region));
    }
    run_command(cx, &h, "editor.gutter_bookmark");
    let p = panes[0].clone();
    wait_until(cx, "누른 줄에 북마크", |cx| cx.read(|cx| p.read(cx).bookmarks().iter().map(|b| b.line).collect::<Vec<_>>()) == vec![2]);
}

/// 새 창 편집기: 거터 오른쪽 누르기 = 거터 메뉴(새 창의 그 칸이 대상), 본체는 편집기 자체 메뉴(영역 메뉴 아님).
#[gpui::test]
fn doc_window_gutter_menu_targets_its_pane(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "l0\nl1\nl2\nl3\n", 0..0);
    run_command(cx, &h, "window.move_to_new_window");
    cx.run_until_parked();
    let (win, _, view) = cx.read(|cx| cx.global::<crate::doc_window::DocWindows>().0.first().cloned()).expect("편집기 창");
    let view = view.upgrade().expect("편집기 창 뿌리");
    let s = cx.read(|cx| view.read(cx).secondary_for_test());
    let draw = |cx: &mut TestAppContext| {
        cx.update_window(win, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    draw(cx);
    draw(cx);
    let click = |cx: &mut TestAppContext, at: gpui::Point<gpui::Pixels>| {
        let mut vcx = VisualTestContext::from_window(win, cx);
        vcx.simulate_mouse_move(at, None, Modifiers::none());
        vcx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        vcx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        vcx.run_until_parked();
    };
    let region = EditorRegion::Gutter { line: Some(1), part: GutterPart::LineNumber };
    let at = cx.read(|cx| s.read(cx).region_point(region)).expect("새 창 거터");
    click(cx, at);
    draw(cx);
    assert_eq!(cx.read(last_region), Some(region), "새 창 거터 = 거터 메뉴");
    run_command(cx, &h, "editor.gutter_bookmark");
    wait_until(cx, "새 창 칸에 북마크", |cx| cx.read(|cx| s.read(cx).bookmarks().iter().map(|b| b.line).collect::<Vec<_>>()) == vec![1]);
    let body = cx.read(|cx| s.read(cx).region_point(EditorRegion::Text)).expect("새 창 본체");
    click(cx, body);
    assert_eq!(cx.read(last_region), None, "본체는 영역 메뉴가 아니다");
}
