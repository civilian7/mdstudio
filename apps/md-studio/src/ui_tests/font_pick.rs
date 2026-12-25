//! 설정 > 편집기 글꼴 칸의 [글꼴 선택...] 창(`src/font_picker.rs`): 설치 글꼴 목록·찾기·고정폭 거르기·기본 글꼴·키.
//! 시험 플랫폼에는 글꼴이 없어 이름은 `TestFontNames` 로, 고정폭 판정은 캐시(`lumi_theme::set_cached_monospace`)로 넣는다.
//! 판정 함수 자체는 `lumi-theme` 의 `font_check` 시험이 실제 플랫폼 글꼴(D2Coding·Consolas·Segoe UI …)로 본다.

use super::*;
use crate::font_picker::{FontKind, FontPicker, FontPickerHandle, TestFontNames};
use gpui::{Modifiers, VisualTestContext};

const NAMES: [&str; 5] = ["Alpha Mono", "Beta Sans", "가나 고정폭", "Zeta", "@Vertical"];

fn seed(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(TestFontNames(NAMES.iter().map(|s| s.to_string()).collect()));
        lumi_theme::set_cached_monospace(cx, "Alpha Mono", true);
        lumi_theme::set_cached_monospace(cx, "Beta Sans", false);
        lumi_theme::set_cached_monospace(cx, "가나 고정폭", true);
        // Zeta 는 판정하지 않은 채 — 열 때 배경 판정이 채운다(시험 플랫폼에서는 고정폭 아님)
    });
}

fn open_editor_page(cx: &mut TestAppContext, h: &Harness) {
    cx.update_window(h.window, |_, window, cx| crate::ext::settings_ui::open_page(crate::ext::settings_ui::Page::General, window, cx)).unwrap();
    settle(cx, h);
}

fn click(cx: &mut TestAppContext, h: &Harness, sel: &'static str) {
    frame(cx, h);
    let at = VisualTestContext::from_window(h.window, cx).debug_bounds(sel).unwrap_or_else(|| panic!("{sel}"));
    VisualTestContext::from_window(h.window, cx).simulate_click(at.center(), Modifiers::none());
    frame(cx, h);
}

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> Option<gpui::Bounds<gpui::Pixels>> {
    VisualTestContext::from_window(h.window, cx).debug_bounds(sel)
}

fn picker(cx: &mut TestAppContext) -> Option<Entity<FontPicker>> {
    cx.read(|cx| cx.try_global::<FontPickerHandle>().and_then(|p| p.0.upgrade()))
}

fn visible(cx: &mut TestAppContext) -> Vec<String> {
    let p = picker(cx).expect("글꼴 고르기 창");
    cx.read(|cx| p.read(cx).visible_values())
}

fn picker_open(cx: &mut TestAppContext, h: &Harness) -> bool {
    frame(cx, h);
    bounds(cx, h, "mdset-fontpick-list").is_some()
}

fn fields(cx: &mut TestAppContext) -> (String, String) {
    let d = cx.read(|cx| cx.global::<crate::ext::settings_ui::SettingsDialogHandle>().0.upgrade().unwrap());
    cx.read(|cx| d.read(cx).font_fields_for_test(cx))
}

fn editor_family(cx: &mut TestAppContext) -> String {
    cx.read(|cx| lumi_shell::shell_prefs(cx).appearance.editor_font_family.clone())
}

/// 편집기 글꼴 창: 고정폭 거르기(기본 켬)·끄면 모두·찾기·Enter = 칸과 `[appearance]` 설정이 바뀜·기본 글꼴 줄.
#[gpui::test]
fn editor_font_picker_filters_monospace_and_picks(cx: &mut TestAppContext) {
    let h = start(cx);
    seed(cx);
    open_editor_page(cx, &h);
    click(cx, &h, "mdset-editor-font-pick");
    assert!(picker_open(cx, &h), "글꼴 고르기 창이 열린다");
    let p = picker(cx).unwrap();
    assert_eq!(cx.read(|cx| p.read(cx).kind()), FontKind::Editor);
    assert_eq!(cx.read(|cx| p.read(cx).font_count()), 4, "세로쓰기(@) 글꼴은 뺀다");
    assert!(bounds(cx, &h, "mdset-fontpick-mono").is_some(), "편집기 창에는 고정폭 체크 상자");
    // 판정하지 않은 Zeta 는 배경 판정이 끝나면 캐시에 들어간다(시험 플랫폼 = 고정폭 아님)
    wait_until(cx, "고정폭 판정", |cx| cx.read(|cx| lumi_theme::cached_monospace(cx, "Zeta").is_some()));
    frame(cx, &h);
    assert_eq!(visible(cx), vec!["", "Alpha Mono", "가나 고정폭"], "기본 켬: 고정폭만(맨 위 = 기본 글꼴)");
    // 지금 칸이 비어 있으면 기본 글꼴 줄이 골라져 있다
    assert_eq!(cx.read(|cx| p.read(cx).selected_value()), Some(String::new()));

    // 체크를 끄면 비고정폭도 보이고, 다시 켜면 사라진다
    click(cx, &h, "mdset-fontpick-mono");
    assert_eq!(visible(cx), vec!["", "Alpha Mono", "Beta Sans", "Zeta", "가나 고정폭"]);
    click(cx, &h, "mdset-fontpick-mono");
    assert_eq!(visible(cx), vec!["", "Alpha Mono", "가나 고정폭"]);

    // 찾기(부분 일치, 한글) → Enter = 선택하고 닫기
    cx.simulate_input(h.window, "고정");
    frame(cx, &h);
    assert_eq!(visible(cx), vec!["가나 고정폭"]);
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(!picker_open(cx, &h), "선택하면 고르기 창만 닫힌다");
    assert!(dialog_open(cx, &h), "설정 대화상자는 열린 채");
    assert_eq!(fields(cx).1, "가나 고정폭", "칸 값이 바뀐다");
    assert_eq!(editor_family(cx), "가나 고정폭", "[appearance] editor_font_family");

    // 다시 열면 지금 글꼴이 골라져 있고, 맨 위 기본 글꼴 줄을 두 번 누르면 빈 값(기본)
    click(cx, &h, "mdset-editor-font-pick");
    let p = picker(cx).unwrap();
    assert_eq!(cx.read(|cx| p.read(cx).selected_value()), Some("가나 고정폭".to_string()));
    let at = bounds(cx, &h, "mdset-fontpick-row-0").expect("기본 글꼴 줄");
    VisualTestContext::from_window(h.window, cx).simulate_click(at.center(), Modifiers::none());
    frame(cx, &h);
    assert_eq!(cx.read(|cx| p.read(cx).selected_value()), Some(String::new()), "한 번 누르기 = 고르기만");
    assert!(picker_open(cx, &h));
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_event(gpui::MouseDownEvent { position: at.center(), modifiers: Modifiers::none(), button: gpui::MouseButton::Left, click_count: 2, first_mouse: false });
    vcx.simulate_event(gpui::MouseUpEvent { position: at.center(), modifiers: Modifiers::none(), button: gpui::MouseButton::Left, click_count: 2 });
    settle(cx, &h);
    assert!(!picker_open(cx, &h), "두 번 누르기 = 선택하고 닫기");
    assert_eq!(fields(cx).1, "");
    assert_eq!(editor_family(cx), "", "기본 글꼴 = 빈 값");
}

/// UI 글꼴 창: 고정폭 체크 상자 없이 모든 글꼴, ↑↓ 로 고르기, Esc = 고르기 창만 닫고 칸은 그대로, 목록 Enter.
#[gpui::test]
fn ui_font_picker_lists_all_and_keys_work(cx: &mut TestAppContext) {
    let h = start(cx);
    seed(cx);
    open_editor_page(cx, &h);
    let before = fields(cx).0;
    click(cx, &h, "mdset-ui-font-pick");
    assert!(picker_open(cx, &h));
    assert!(bounds(cx, &h, "mdset-fontpick-mono").is_none(), "UI 글꼴 창에는 고정폭 체크 상자가 없다");
    assert_eq!(visible(cx), vec!["", "Alpha Mono", "Beta Sans", "Zeta", "가나 고정폭"], "모든 글꼴");
    let p = picker(cx).unwrap();
    // 찾기 칸에서 ↓ = 목록으로(고른 줄 그대로), 목록에서 ↓↓ = 두 줄 아래
    press(cx, &h, "down");
    press(cx, &h, "down down");
    assert_eq!(cx.read(|cx| p.read(cx).selected_value()), Some("Beta Sans".to_string()));
    press(cx, &h, "end");
    assert_eq!(cx.read(|cx| p.read(cx).selected_value()), Some("가나 고정폭".to_string()));
    press(cx, &h, "home");
    assert_eq!(cx.read(|cx| p.read(cx).selected_value()), Some(String::new()));
    // 목록에서 친 글자는 찾기 칸으로
    press(cx, &h, "z");
    assert_eq!(visible(cx), vec!["Zeta"]);
    // Esc: 찾기 칸 글을 지우고 → 다시 Esc 면 고르기 창만 닫힌다(설정 대화상자·칸 그대로)
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(picker_open(cx, &h), "첫 Esc 는 찾기 글만 지운다");
    assert_eq!(visible(cx).len(), 5);
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(!picker_open(cx, &h), "Esc 로 닫힌다");
    assert!(dialog_open(cx, &h), "설정 대화상자는 열린 채");
    assert_eq!(fields(cx).0, before, "취소하면 칸 그대로");

    // 목록에서 Enter = 선택하고 닫기
    click(cx, &h, "mdset-ui-font-pick");
    press(cx, &h, "down");
    press(cx, &h, "down");
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(!picker_open(cx, &h));
    assert_eq!(fields(cx).0, "Alpha Mono");
    assert_eq!(cx.read(|cx| lumi_shell::shell_prefs(cx).appearance.ui_font_family.clone()), "Alpha Mono");
}
