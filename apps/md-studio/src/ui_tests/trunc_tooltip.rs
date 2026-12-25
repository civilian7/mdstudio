//! 목차의 이름이 좁은 칸에서 말줄임(…)으로 잘려 보이면(탐색기는 2026-11-11 부터 자르지 않고 가로 스크롤) 마우스를 올렸을 때 전체 이름 툴팁이 뜨고, 다 보이는 이름은 뜨지 않는다
//! (`lumi_shell::trunc_tip`, 포크 `tooltip_when`). 실제 마우스 이동 + 툴팁 지연.

use super::*;
use gpui::{Modifiers, VisualTestContext};

/// `sel` 요소 위로 마우스를 옮기고 툴팁 지연이 지나도록 기다린 뒤 `trunc-tip-{full}` 툴팁이 그려졌는지.
fn hover_shows_tip(cx: &mut TestAppContext, h: &Harness, sel: &str, full: &str) -> bool {
    frame(cx, h);
    frame(cx, h);
    let b = VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(sel.to_string().into_boxed_str())).unwrap_or_else(|| panic!("화면에 없음: {sel}"));
    // 다른 곳에서 들어오듯: 먼저 줄 밖, 그다음 줄 가운데
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(gpui::point(b.center().x, b.top() - gpui::px(400.)), None, Modifiers::none());
    vcx.simulate_mouse_move(b.center(), None, Modifiers::none());
    for _ in 0..4 {
        cx.executor().advance_clock(std::time::Duration::from_millis(500));
        frame(cx, h);
    }
    let tip = format!("trunc-tip-{full}");
    VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(tip.into_boxed_str())).is_some()
}

/// 탐색기: 긴 파일 이름을 잘라 보이지 않는다 — 목록이 가장 긴 줄만큼 넓어지고 가로 스크롤로 본다(2026-11-11). 그래서 잘림 툴팁도 없다.
#[gpui::test]
fn explorer_long_name_is_not_truncated_and_the_list_scrolls_sideways(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    let long = format!("{}.md", "아주긴파일이름_".repeat(20));
    std::fs::write(w.join(&long), "# a
").unwrap();
    std::fs::write(w.join("b.md"), "# b
").unwrap();
    cx.update(|cx| crate::explorer::add_folder(w.clone(), cx));
    settle(cx, &h);
    assert!(!hover_shows_tip(cx, &h, &format!("file-row-{long}"), &long), "이름을 자르지 않으니 잘림 툴팁이 없다");
    assert!(!hover_shows_tip(cx, &h, "file-row-b.md", "b.md"), "다 보이는 이름은 툴팁 없음");
    // 가로로 스크롤할 수 있다(가장 긴 줄만큼)
    frame(cx, &h);
    let ex = cx.read(|cx| crate::explorer::panel(cx)).expect("탐색기");
    let max = cx.read(|cx| ex.read(cx).max_scroll());
    assert!(max.x > gpui::px(200.), "가로 스크롤 범위 {:?}", max.x);
}

/// 목차: 긴 제목(인라인 코드 포함, 보이는 글 그대로)은 툴팁에 전체 제목, 짧은 제목은 툴팁 없음.
#[gpui::test]
fn outline_truncated_heading_shows_full_text_tooltip(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    frame(cx, &h);
    let long = format!("셸 (`bash` · `sh` · `shell`) {}", "아주 긴 제목 ".repeat(20).trim_end());
    set_text(cx, &h, &format!("# 짧음\n## {long}\n"), 0..0);
    let o = outline(cx);
    wait_until(cx, "목차", |cx| {
        frame(cx, &h);
        cx.read(|cx| o.read(cx).visible_titles().len() == 3)
    });
    let titles = cx.read(|cx| o.read(cx).visible_titles());
    let shown = titles[2].clone();
    assert!(shown.contains("bash") && shown.ends_with("아주 긴 제목"), "목차 줄 글: {shown}");
    assert!(hover_shows_tip(cx, &h, "md-outline-row-2", &shown), "잘린 긴 제목은 툴팁에 보이는 글 전체");
    assert!(!hover_shows_tip(cx, &h, "md-outline-row-1", &titles[1]), "다 보이는 제목은 툴팁 없음");
}
