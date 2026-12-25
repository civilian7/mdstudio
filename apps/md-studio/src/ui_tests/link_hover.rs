//! 미리보기: 링크 위에 마우스를 올리면 주소를 아래 왼쪽에 보인다(원본 `linkHover`, docs/80 격차 15번).
//! 포크 `Inline` 이 링크 안팎이 바뀔 때 전역 `HoveredLink` 를 갱신하고, 미리보기가 그것을 받아 띄운다.

use super::*;

fn drawn(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> Option<gpui::Bounds<gpui::Pixels>> {
    gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(sel)
}

fn hover(cx: &mut TestAppContext, h: &Harness, at: gpui::Point<gpui::Pixels>) {
    gpui::VisualTestContext::from_window(h.window, cx).simulate_mouse_move(at, None, gpui::Modifiers::none());
    for _ in 0..3 {
        settle(cx, h);
    }
}

#[gpui::test]
fn hovering_a_link_shows_its_address_until_the_mouse_leaves(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    set_text(cx, &h, "[이름이 좀 긴 링크 글](https://example.com/some/page?a=1) 뒤의 보통 글\n\n끝", 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    for _ in 0..3 {
        settle(cx, &h);
    }
    let area = drawn(cx, &h, "md-preview").expect("미리보기");
    assert!(drawn(cx, &h, "md-preview-link-url").is_none(), "마우스가 없으면 주소 없음");

    // 첫 줄 맨 앞 글자들은 링크 글이다(왼쪽 여백 12px + 위 여백 8px 안쪽)
    let on_link = gpui::point(area.left() + gpui::px(30.), area.top() + gpui::px(18.));
    hover(cx, &h, on_link);
    let tip = drawn(cx, &h, "md-preview-link-url").expect("링크 위: 주소 표시");
    assert!(tip.left() <= area.left() + gpui::px(1.) && tip.bottom() >= area.bottom() - gpui::px(1.), "아래 왼쪽: {tip:?} / {area:?}");
    let shown = cx.read(|cx| gpui_kit::component::text::hovered_link(cx));
    assert_eq!(shown.as_deref(), Some("https://example.com/some/page?a=1"));

    // 링크 밖(오른쪽 빈 곳)으로 옮기면 지워진다
    hover(cx, &h, gpui::point(area.right() - gpui::px(20.), area.top() + gpui::px(18.)));
    assert!(drawn(cx, &h, "md-preview-link-url").is_none(), "링크를 벗어나면 주소가 사라진다");
    assert_eq!(cx.read(|cx| gpui_kit::component::text::hovered_link(cx)), None);
}
