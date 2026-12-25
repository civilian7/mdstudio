//! (2026-11-10) 마우스로만 닿는 것 — 화면 캡처로는 볼 수 없어 머리 없는 창에서 마우스를 흉내 내 확인한다.
//! - 미리보기 다이어그램 「그림으로 복사」 단추(그림 위에 머무를 때만 보인다)
//! - AI 에이전트 권한 카드([취소] 에 처음 초점, Enter 로 시작하지 않음, [시작] 을 눌러야 시작)

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Modifiers, MouseButton, VisualTestContext};

use super::*;

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> Option<gpui::Bounds<gpui::Pixels>> {
    VisualTestContext::from_window(h.window, cx).debug_bounds(sel)
}

fn click_at(cx: &mut TestAppContext, h: &Harness, at: gpui::Point<gpui::Pixels>) {
    let mut v = VisualTestContext::from_window(h.window, cx);
    v.simulate_mouse_move(at, None, Modifiers::none());
    v.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    v.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    frame(cx, h);
}

/// 다이어그램을 다 구우면 그림 오른쪽 위에 복사 단추가 놓이고, 누르면 그림(PNG)이 클립보드에 담긴다.
#[gpui::test]
fn diagram_copy_button_puts_the_picture_on_the_clipboard(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "머리\n\n```dot\ndigraph { a -> b }\n```\n\n끝\n", 0..0);
    let preview = {
        let t = active_tab(cx);
        cx.read(|cx| t.read(cx).preview_entity().clone())
    };
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    wait_until(cx, "다이어그램 복사 단추", |cx| {
        frame(cx, &h);
        bounds(cx, &h, "md-preview-diagram-copy").is_some()
    });
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("이전 글".into()));
    let b = bounds(cx, &h, "md-preview-diagram-copy").unwrap();
    assert!(b.size.width > gpui::px(8.) && b.size.height > gpui::px(8.), "{b:?}");
    click_at(cx, &h, b.center());
    let item = cx.read_from_clipboard().expect("클립보드");
    assert!(item.entries().iter().any(|e| matches!(e, gpui::ClipboardEntry::Image(_))), "그림이 담긴다: {:?}", item.text());
}

/// 권한 카드: 뜨면 [취소] 가 기본이라 Enter 로는 시작하지 않는다. [시작] 을 눌러야 `on_start` 가 불리고 카드가 닫힌다.
#[gpui::test]
fn agent_permission_card_starts_only_on_click(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 문서\n\n글\n", 0..0);
    let started: Rc<Cell<Option<bool>>> = Rc::new(Cell::new(None));
    let s = started.clone();
    cx.update_window(h.window, |_, window, cx| {
        crate::ext::ai_agent::ask_permission(Default::default(), window, cx, move |all, _, _| s.set(Some(all)));
    })
    .unwrap();
    cx.run_until_parked();
    frame(cx, &h);
    let open = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, cx| gpui_kit::component::WindowExt::has_active_dialog(window, cx)).unwrap();
    assert!(open(cx), "권한 카드가 뜬다");
    assert!(bounds(cx, &h, "aiagent-start").is_some() && bounds(cx, &h, "aiagent-cancel").is_some());
    // Enter 로 시작하지 않는다
    VisualTestContext::from_window(h.window, cx).simulate_keystrokes("enter");
    cx.run_until_parked();
    frame(cx, &h);
    assert_eq!(started.get(), None, "Enter 로 시작하면 안 된다");
    // 카드가 Enter 로 닫혔으면([취소]) 다시 띄워 [시작] 을 누른다
    if !open(cx) {
        let s = started.clone();
        cx.update_window(h.window, |_, window, cx| {
            crate::ext::ai_agent::ask_permission(Default::default(), window, cx, move |all, _, _| s.set(Some(all)));
        })
        .unwrap();
        cx.run_until_parked();
        frame(cx, &h);
    }
    let b = bounds(cx, &h, "aiagent-start").expect("[시작] 단추");
    click_at(cx, &h, b.center());
    assert_eq!(started.get(), Some(false), "지금 문서만(기본)으로 시작");
    assert!(!open(cx), "시작하면 카드가 닫힌다");
    assert_eq!(text(cx), "# 문서\n\n글\n");
}
