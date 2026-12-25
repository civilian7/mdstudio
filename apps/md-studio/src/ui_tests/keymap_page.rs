//! 설정 > 「단축키」 쪽(2026-11-07, 독립 대화상자에서 옮김): 도구 > 단축키 설정... 이 설정을 그 쪽으로 열고, 목록은 보이는 줄만
//! 그리며(가상화) 공용 스크롤바로 굴러가고, 패널 자체는 스크롤하지 않는다(이중 스크롤 없음). 찾기·범주·정렬, 키 지정·겹침 확인·
//! 키 지우기·기본값이 `keymap.toml` 에 바로 반영된다.

use super::*;
use gpui::{Bounds, Modifiers, Pixels, ScrollDelta, ScrollWheelEvent, VisualTestContext, point, px};
use lumi_shell::keymap as km;

use crate::ext::settings_ui::{Page, SettingsDialogHandle};
use crate::manage::keymap_ui::{DEBOUNCE, KeymapPage, KeymapPageHandle, Sort};

fn open_page(cx: &mut TestAppContext, h: &Harness) -> Entity<KeymapPage> {
    run_command(cx, h, "tools.keymap");
    settle(cx, h);
    assert!(dialog_open(cx, h), "설정 대화상자");
    let d = cx.read(|cx| cx.global::<SettingsDialogHandle>().0.upgrade().expect("설정 대화상자"));
    assert_eq!(cx.read(|cx| d.read(cx).page_for_test()), Page::Keymap, "도구 > 단축키 설정... = 설정 「단축키」 쪽");
    frame(cx, h);
    frame(cx, h);
    cx.read(|cx| cx.try_global::<KeymapPageHandle>().and_then(|k| k.0.upgrade())).expect("단축키 쪽")
}

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Option<Bounds<Pixels>> {
    VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(sel.to_string().into_boxed_str()))
}

fn drawn_rows(cx: &mut TestAppContext, h: &Harness, total: usize) -> Vec<usize> {
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    (0..total).filter(|i| vcx.debug_bounds(Box::leak(format!("mdkm-row-{i}").into_boxed_str())).is_some()).collect()
}

fn overrides_file(cx: &mut TestAppContext) -> String {
    let path = cx.read(crate::ext::keymap_file::path);
    std::fs::read_to_string(path).unwrap_or_default()
}

/// 메뉴 명령이 설정 「단축키」 쪽을 열고, 목록이 가상화되고(보이는 줄만), 목록만 굴러가며(공용 스크롤바), 패널은 스크롤·가로 넘침이 없다.
#[gpui::test]
fn keymap_page_opens_from_the_menu_and_virtualizes_the_list(cx: &mut TestAppContext) {
    let h = start(cx);
    let page = open_page(cx, &h);
    let stack: Vec<String> = cx.update_window(h.window, |_, window, _| window.context_stack()).unwrap().iter().map(|c| format!("{c:?}")).collect();
    assert!(stack.iter().any(|c| c.contains("HelpSettings")), "{stack:?}");
    let total = cx.read(|cx| page.read(cx).total());
    assert!(total > 200, "명령이 수백 개: {total}");
    let list = bounds(cx, &h, "mdkm-list").expect("목록");
    let pg = bounds(cx, &h, "mdkm-page").expect("쪽");
    let dialog = bounds(cx, &h, "dialog-0").expect("대화상자");
    assert!(pg.bottom() <= dialog.bottom() && pg.right() <= dialog.right(), "쪽이 대화상자 안: {pg:?} {dialog:?}");
    // 가상화: 그린 줄 ≤ 한 화면 + 여유
    let row_h = cx.read(|cx| lumi_theme::layout::row_h(cx));
    let drawn = drawn_rows(cx, &h, total);
    let per_screen = (list.size.height / row_h).ceil() as usize;
    assert!(!drawn.is_empty() && drawn.len() <= per_screen + 2 && drawn.len() < total, "그린 줄 {} / 화면 {per_screen} / 전체 {total}", drawn.len());
    // 패널(설정 틀)은 세로·가로로 굴러가지 않는다 — 목록만 굴러간다
    let d = cx.read(|cx| cx.global::<SettingsDialogHandle>().0.upgrade().unwrap());
    let max = cx.read(|cx| d.read(cx).frame.body_scroll().max_offset());
    assert_eq!((max.x, max.y), (px(0.), px(0.)), "설정 패널 스크롤 없음(이중 스크롤 없음)");
    let body = cx.read(|cx| d.read(cx).frame.body_bounds()).expect("패널");
    let over = cx
        .update_window(h.window, |_, window, _| {
            let quads: Vec<_> = window.rendered_quads().into_iter().map(|q| (q.bounds, q.content_mask.bounds)).collect();
            lumi_shell::settings_dialog::horizontal_overflow(body, window.scale_factor(), quads)
        })
        .unwrap();
    assert!(over.is_empty(), "가로로 넘친 칸 {over:?}");
    let scroll = cx.read(|cx| page.read(cx).list_scroll());
    let content_room = scroll.0.borrow().base_handle.max_offset().y;
    assert!(content_room > px(100.), "목록이 굴러갈 높이가 있다: {content_room:?}");
    // 휠로 굴리면 첫 줄이 사라지고 뒤 줄이 그려진다
    {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_event(ScrollWheelEvent { position: list.center(), delta: ScrollDelta::Pixels(point(px(0.), px(-600.))), modifiers: Modifiers::none(), ..Default::default() });
        vcx.run_until_parked();
    }
    frame(cx, &h);
    let after = drawn_rows(cx, &h, total);
    assert!(!after.contains(&0) && after.iter().min() > drawn.iter().min(), "굴린 뒤 그린 줄 {after:?}");
    assert!(scroll.0.borrow().base_handle.offset().y < px(0.), "목록이 굴러감");
    // 스크롤바: 목록 오른쪽 띠 안에 세로로 긴 손잡이(줄 바탕은 목록 왼쪽 끝에서 시작한다)
    let thumb = cx
        .update_window(h.window, |_, window, _| {
            let s = window.scale_factor();
            let l = list.scale(s);
            window.rendered_quads().into_iter().map(|q| q.bounds).any(|b| {
                b.origin.x > l.origin.x + l.size.width * 0.9
                    && b.origin.x + b.size.width <= l.origin.x + l.size.width + gpui::ScaledPixels(1.)
                    && b.origin.y >= l.origin.y
                    && b.origin.y + b.size.height <= l.origin.y + l.size.height + gpui::ScaledPixels(1.)
                    && b.size.height > b.size.width * 2.
                    && b.size.height < l.size.height
            })
        })
        .unwrap();
    assert!(thumb, "목록 오른쪽에 스크롤바 손잡이를 그린다");
    close_dialog(cx, &h);
}

/// 찾기(입력 디바운스 + 배경 거르기), 범주·정렬·키 있는 것만, 목록에서 친 글자는 찾기 칸으로.
#[gpui::test]
fn keymap_page_search_filters_and_sorts(cx: &mut TestAppContext) {
    let h = start(cx);
    let page = open_page(cx, &h);
    let total = cx.read(|cx| page.read(cx).total());
    // 찾기 칸에 치면 멈춘 뒤 거른다
    let search = cx.read(|cx| page.read(cx).search_focus(cx));
    cx.update_window(h.window, |_, window, cx| search.focus(window, cx)).unwrap();
    cx.simulate_input(h.window, "format.bold");
    assert_eq!(cx.read(|cx| page.read(cx).visible_ids().len()), total, "디바운스 전에는 그대로");
    cx.executor().advance_clock(DEBOUNCE * 2);
    cx.run_until_parked();
    let ids = cx.read(|cx| page.read(cx).visible_ids());
    assert!(ids.contains(&"format.bold".to_string()) && ids.len() < 10, "{ids:?}");
    // 키 글로도 찾는다(보이는 표기)
    // (Windows `ctrl+b`, 맥 `⌘b` — 이 OS 표기)
    let shown = key_display(&cmd_key(cx, "format.bold")).to_lowercase();
    cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.set_query_now(&shown, window, cx))).unwrap();
    let ids = cx.read(|cx| page.read(cx).visible_ids());
    assert!(ids.contains(&"format.bold".to_string()), "{ids:?}");
    // 없는 말 = 빈 상태
    cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.set_query_now("zzqqxx-없는-명령", window, cx))).unwrap();
    frame(cx, &h);
    assert!(bounds(cx, &h, "mdkm-empty").is_some(), "빈 상태");
    // 범주·정렬·키 있는 것만
    cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.set_query_now("", window, cx))).unwrap();
    cx.update(|cx| page.update(cx, |p, cx| p.set_options_for_test(None, Sort::Menu, true, cx)));
    let keyed = cx.read(|cx| page.read(cx).visible_ids());
    assert!(!keyed.is_empty() && keyed.len() < total);
    assert!(keyed.iter().all(|id| cx.read(|cx| !km::current_keystrokes(cx, id).is_empty())), "키 있는 것만");
    cx.update(|cx| page.update(cx, |p, cx| p.set_options_for_test(None, Sort::KeyedFirst, false, cx)));
    let sorted = cx.read(|cx| page.read(cx).visible_ids());
    let first_without = sorted.iter().position(|id| cx.read(|cx| km::current_keystrokes(cx, id).is_empty())).unwrap();
    assert!(sorted[first_without..].iter().all(|id| cx.read(|cx| km::current_keystrokes(cx, id).is_empty())), "키 있는 것 먼저");
    let cat = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("format.bold").and_then(|s| s.menu_placement()).map(|m| m.path.split('/').next().unwrap().to_string()));
    cx.update(|cx| page.update(cx, |p, cx| p.set_options_for_test(cat.as_deref(), Sort::Name, false, cx)));
    let in_cat = cx.read(|cx| page.read(cx).visible_ids());
    assert!(in_cat.contains(&"format.bold".to_string()) && in_cat.len() < total);
    // 목록에서 친 글자는 찾기 칸으로 간다
    cx.update(|cx| page.update(cx, |p, cx| p.set_options_for_test(None, Sort::Menu, false, cx)));
    frame(cx, &h);
    let row = bounds(cx, &h, "mdkm-row-0").expect("첫 줄");
    VisualTestContext::from_window(h.window, cx).simulate_click(row.center(), Modifiers::none());
    frame(cx, &h);
    cx.simulate_keystrokes(h.window, "q");
    frame(cx, &h);
    assert!(cx.update_window(h.window, |_, window, cx| search.is_focused(window) && page.read(cx).visible_ids().len() == total).unwrap(), "글자 → 찾기 칸(디바운스 대기)");
    close_dialog(cx, &h);
}

/// 키 지정(Enter → 녹화 → 바꾸기) → 겹침 확인 → 교체 · Delete 로 지우기 · 기본값 · 모두 기본값이 `keymap.toml` 에 바로 쓰인다.
/// 녹화 중 Esc 는 녹화만 풀고 대화상자는 그대로, 쪽을 옮기면 녹화가 풀린다.
#[gpui::test]
fn keymap_page_assigns_keys_and_writes_the_file(cx: &mut TestAppContext) {
    let h = start(cx);
    let page = open_page(cx, &h);
    let pick = |cx: &mut TestAppContext, id: &str| {
        cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.search_and_select(id, window, cx))).unwrap();
        frame(cx, &h);
        let ix = cx.read(|cx| page.read(cx).visible_ids().iter().position(|v| v == id)).expect(id);
        let at = bounds(cx, &h, &format!("mdkm-row-{ix}")).expect("줄");
        VisualTestContext::from_window(h.window, cx).simulate_click(at.center(), Modifiers::none());
        frame(cx, &h);
        assert_eq!(cx.read(|cx| page.read(cx).selected_id()), Some(id.to_string()));
    };
    let key = "ctrl-alt-f11";
    // Enter = 녹화, Esc = 녹화만 취소(대화상자는 열린 채)
    pick(cx, "format.bold");
    press(cx, &h, "enter");
    assert!(cx.read(|cx| page.read(cx).is_recording()), "Enter = 키 지정");
    press(cx, &h, "escape");
    assert!(!cx.read(|cx| page.read(cx).is_recording()) && dialog_open(cx, &h), "Esc 는 녹화만 푼다");
    // 녹화 → 바꾸기
    press(cx, &h, "enter");
    press(cx, &h, key);
    assert!(!cx.read(|cx| page.read(cx).is_recording()));
    cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.apply_captured(km::Assign::Replace, window, cx))).unwrap();
    frame(cx, &h);
    assert_eq!(cx.read(|cx| km::current_keystrokes(cx, "format.bold")), vec![key.to_string()]);
    assert!(overrides_file(cx).contains("\"format.bold\" = [\"ctrl-alt-f11\"]") || overrides_file(cx).contains("format.bold"), "{}", overrides_file(cx));
    // 같은 키를 다른 명령에 = 겹침 확인 → 교체하면 앞 명령에서 빠진다
    pick(cx, "format.italic");
    press(cx, &h, "enter");
    press(cx, &h, key);
    cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.apply_captured(km::Assign::Replace, window, cx))).unwrap();
    frame(cx, &h);
    assert_ne!(cx.read(|cx| km::current_keystrokes(cx, "format.italic")), vec![key.to_string()], "확인 전에는 바꾸지 않는다");
    confirm_yes(cx, &h);
    assert_eq!(cx.read(|cx| km::current_keystrokes(cx, "format.italic")), vec![key.to_string()]);
    assert!(!cx.read(|cx| km::current_keystrokes(cx, "format.bold")).contains(&key.to_string()), "교체하면 앞 명령에서 뺀다");
    assert!(overrides_file(cx).contains("format.italic"), "{}", overrides_file(cx));
    // Delete = 키 지우기(확인)
    pick(cx, "format.italic");
    press(cx, &h, "delete");
    // 처음 초점은 취소: Enter 는 닫기만 한다(P1 안전)
    wait_until(cx, "지우기 확인", |cx| bounds(cx, &h, "destructive-ok").is_some());
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(!cx.read(|cx| km::current_keystrokes(cx, "format.italic")).is_empty(), "Enter 로는 지우지 않는다");
    press(cx, &h, "delete");
    confirm_yes(cx, &h);
    assert!(cx.read(|cx| km::current_keystrokes(cx, "format.italic")).is_empty(), "Delete → 지우기");
    assert!(dialog_open(cx, &h), "설정 대화상자는 그대로");
    // 녹화 중에 쪽을 옮기면 녹화가 풀린다
    pick(cx, "format.bold");
    press(cx, &h, "enter");
    assert!(cx.read(|cx| page.read(cx).is_recording()));
    let general = bounds(cx, &h, "lumi-settings-cat-mdset.page.general").expect("일반 범주");
    VisualTestContext::from_window(h.window, cx).simulate_click(general.center(), Modifiers::none());
    frame(cx, &h);
    assert!(!cx.read(|cx| page.read(cx).is_recording()), "쪽을 옮기면 녹화 해제");
    // 다시 단축키 쪽으로, 모두 기본값으로(확인)
    let kp = bounds(cx, &h, "lumi-settings-cat-mdkm.page").expect("단축키 범주");
    VisualTestContext::from_window(h.window, cx).simulate_click(kp.center(), Modifiers::none());
    frame(cx, &h);
    assert!(cx.read(|cx| !km::current_overrides(cx).is_empty()));
    cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.reset_all_for_test(window, cx))).unwrap();
    frame(cx, &h);
    confirm_yes(cx, &h);
    assert!(cx.read(|cx| km::current_overrides(cx).is_empty()), "모두 기본값");
    assert!(cx.read(|cx| km::current_keystrokes(cx, "format.bold")).iter().any(|k| k != key), "굵게 기본 키로");
    assert!(!overrides_file(cx).contains("format."), "{}", overrides_file(cx));
    // [취소]로 닫아도 단축키 저장은 남는다(즉시 저장) — 여기서는 빈 재정의 그대로
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
}

/// 측정: 줄 만들기·거르기·한 화면 그리기 시간(`cargo test -p md-studio --bin MDStudio keymap_page_timing -- --ignored --nocapture`).
#[gpui::test]
#[ignore]
fn keymap_page_timing(cx: &mut TestAppContext) {
    let h = start(cx);
    let page = open_page(cx, &h);
    let total = cx.read(|cx| page.read(cx).total());
    let t = Instant::now();
    for _ in 0..20 {
        let _ = cx.read(crate::manage::keymap_ui::build_rows);
    }
    let build = t.elapsed() / 20;
    let rows = cx.read(crate::manage::keymap_ui::build_rows);
    let t = Instant::now();
    for i in 0..200 {
        let q = crate::manage::keymap_ui::Query { text: ["b", "bo", "bol", "ctrl", "파일"][i % 5].into(), ..Default::default() };
        let _ = crate::manage::keymap_ui::filter_rows(&rows, &q);
    }
    let filter = t.elapsed() / 200;
    let t = Instant::now();
    for _ in 0..20 {
        frame(cx, &h);
    }
    let draw = t.elapsed() / 20;
    println!("단축키 쪽: 명령 {total}개 · 줄 만들기 {build:?} · 거르기 {filter:?} · 한 화면 그리기(앱 전체) {draw:?}");
    close_dialog(cx, &h);
}

/// 수정 키만 누르면 녹화는 계속하고 안내가 뜬다. 「추가」도 겹치는 다른 명령에서 그 키를 뺀다.
#[gpui::test]
fn keymap_page_modifier_only_hint_and_add_takes_key_from_others(cx: &mut TestAppContext) {
    let h = start(cx);
    let page = open_page(cx, &h);
    let pick = |cx: &mut TestAppContext, id: &str| {
        cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.search_and_select(id, window, cx))).unwrap();
        frame(cx, &h);
        let ix = cx.read(|cx| page.read(cx).visible_ids().iter().position(|v| v == id)).expect(id);
        let at = bounds(cx, &h, &format!("mdkm-row-{ix}")).expect("줄");
        VisualTestContext::from_window(h.window, cx).simulate_click(at.center(), Modifiers::none());
        frame(cx, &h);
    };
    let key = "ctrl-alt-f10";
    pick(cx, "format.bold");
    press(cx, &h, "enter");
    cx.update_window(h.window, |_, window, cx| {
        page.update(cx, |p, cx| p.capture_for_test(gpui::Keystroke::parse("shift").unwrap(), window, cx))
    })
    .unwrap();
    assert!(cx.read(|cx| page.read(cx).is_recording()), "수정 키만으로는 녹화를 풀지 않는다");
    let note = cx.read(|cx| page.read(cx).message_for_test()).expect("안내");
    assert!(note.contains("수정 키") || note.to_lowercase().contains("modifier"), "{note}");
    // 먼저 굵게에 키를 단다(Add)
    // (녹화는 아직 계속 중이다 — 본 키가 바로 들어간다)
    press(cx, &h, key);
    cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.apply_captured(km::Assign::Add, window, cx))).unwrap();
    frame(cx, &h);
    assert!(cx.read(|cx| km::current_keystrokes(cx, "format.bold")).contains(&key.to_string()));
    // 같은 키를 기울임에 「추가」 = 확인 후 굵게에서 빠진다
    pick(cx, "format.italic");
    press(cx, &h, "enter");
    press(cx, &h, key);
    cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.apply_captured(km::Assign::Add, window, cx))).unwrap();
    confirm_yes(cx, &h);
    assert!(cx.read(|cx| km::current_keystrokes(cx, "format.italic")).contains(&key.to_string()));
    assert!(!cx.read(|cx| km::current_keystrokes(cx, "format.bold")).contains(&key.to_string()), "추가도 앞 명령에서 뺀다");
    cx.update_window(h.window, |_, window, cx| page.update(cx, |p, cx| p.reset_all_for_test(window, cx))).unwrap();
    frame(cx, &h);
    confirm_yes(cx, &h);
}

/// 파괴 확인 대화상자의 [예]: 2단계 확인이라 첫 누르기는 무장, 다시 누르면 실행.
fn confirm_yes(cx: &mut TestAppContext, h: &Harness) {
    wait_until(cx, "확인 대화상자", |cx| bounds(cx, h, "destructive-ok").is_some());
    for _ in 0..2 {
        let b = bounds(cx, h, "destructive-ok").expect("[예]");
        let mut v = VisualTestContext::from_window(h.window, cx);
        v.simulate_mouse_move(b.center(), None, Modifiers::none());
        v.simulate_mouse_down(b.center(), gpui::MouseButton::Left, Modifiers::none());
        v.simulate_mouse_up(b.center(), gpui::MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        frame(cx, h);
    }
    settle(cx, h);
}
