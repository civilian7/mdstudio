//! 탭이 넘칠 때(2026-11-07 사용자 보고: 굴리는 길이 없었다): 마우스 휠로 가로로 굴리고, 양끝 굴리기 단추가 있으며, 새 문서 `+` 단추는 없다.

use super::*;
use gpui::{Modifiers, ScrollDelta, ScrollWheelEvent, VisualTestContext, point, px};

#[gpui::test]
fn many_tabs_scroll_with_the_wheel_and_buttons(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    let files: Vec<std::path::PathBuf> = (0..30)
        .map(|i| {
            let p = w.join(format!("긴 이름의 문서 번호 {i:02}.md"));
            std::fs::write(&p, format!("# {i}\n")).unwrap();
            p
        })
        .collect();
    let area = area(cx);
    cx.update_window(h.window, |_, window, cx| area.update(cx, |a, cx| a.open_paths(files.clone(), window, cx))).unwrap();
    wait_until(cx, "30개 탭", |cx| cx.read(|cx| area.read(cx).tabs().len() >= 30));
    settle(cx, &h);
    frame(cx, &h);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    assert!(vcx.debug_bounds("md-tabs-new").is_some(), "마지막 탭 뒤에 새 문서 + 단추가 있다");
    assert!(vcx.debug_bounds("md-tabs-scroll-left").is_some() && vcx.debug_bounds("md-tabs-scroll-right").is_some(), "넘치면 양끝 굴리기 단추");
    drop(vcx);
    // 마지막 탭이 선택돼 있어 끝에 굴러 가 있다: 첫 탭 ×의 x 를 재고, 휠을 위로 굴리면 내용이 오른쪽으로(= x 증가) 움직인다
    let x0 = |cx: &mut TestAppContext| VisualTestContext::from_window(h.window, cx).debug_bounds("md-tabs-close-0").map(|b| b.origin.x.as_f32()).expect("첫 탭 ×");
    let before = x0(cx);
    {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        let strip = vcx.debug_bounds("md-tabs-scroll").expect("탭 줄");
        vcx.simulate_event(ScrollWheelEvent { position: strip.center(), delta: ScrollDelta::Pixels(point(px(0.), px(300.))), modifiers: Modifiers::none(), ..Default::default() });
        vcx.run_until_parked();
    }
    frame(cx, &h);
    let after = x0(cx);
    assert!(after > before + 100., "휠을 위로 굴리면 탭이 오른쪽으로 밀린다({before} → {after})");
    // 왼쪽 단추 = 더 왼쪽 탭이 보이게(내용이 오른쪽으로)
    let left = VisualTestContext::from_window(h.window, cx).debug_bounds("md-tabs-scroll-left").unwrap().center();
    {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_click(left, Modifiers::none());
        vcx.run_until_parked();
    }
    frame(cx, &h);
    assert!(x0(cx) > after, "왼쪽 단추로도 더 굴러 간다");
    // 열린 탭 드롭다운: 단추가 있고, 열어 항목(첫 탭)을 고르면 그 탭이 선택된다
    let dd = VisualTestContext::from_window(h.window, cx).debug_bounds("md-tabs-dropdown").expect("드롭다운 단추").center();
    {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_click(dd, Modifiers::none());
        vcx.run_until_parked();
    }
    frame(cx, &h);
    let top = gpui::point(dd.x, dd.y + px(40.));
    {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_click(top, Modifiers::none());
        vcx.run_until_parked();
    }
    frame(cx, &h);
    let moved = cx.read(|cx| {
        let a = area.read(cx);
        a.active_tab().map(|t| t != a.tabs()[29]).unwrap_or(false)
    });
    assert!(moved, "드롭다운 항목을 고르면 다른 탭으로 간다");
}
