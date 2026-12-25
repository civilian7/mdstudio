//! 재진입: 메뉴의 `enabled_when`·`checked`·`dynamic_label`은 메뉴를 다시 만들 때마다 불리고, 그 시점이 탭 영역·탭·편집기를
//! 갱신하는 도중일 수 있다(처리기 안에서 `refresh_menus`, 팝업 메뉴 채우기). 그때 그 엔터티를 `read`하면 GPUI 가
//! "already being updated" 로 패닉한다. 그래서 판정은 전역 사본(`has_docs` 꼴)만 읽어야 한다.
//!
//! 이 시험은 영역·탭·편집기를 각각 갱신하는 도중에 메뉴 막대와 모든 팝업 묶음을 만들어 본다.

use super::*;
#[allow(unused_imports)]
use gpui::AppContext as _;

/// 모든 명령의 판정 함수(`enabled_when`·`checked`·`dynamic_label`·팔레트 제목)를 하나씩 불러, 패닉하는 명령 ID 를 모은다.
/// (패닉은 엔터티를 빌리기 전 `read` 검사에서 나므로 잡아도 GPUI 상태가 깨지지 않는다.)
fn panicking_specs(cx: &mut gpui::App) -> Vec<String> {
    let ids: Vec<String> = lumi_shell::ActionRegistry::global(cx).specs().iter().map(|s| s.id().to_string()).collect();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut bad = Vec::new();
    for id in ids {
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let reg = lumi_shell::ActionRegistry::global(cx);
            let s = reg.get(&id).unwrap();
            let _ = (s.is_enabled(cx), s.is_checked(cx), s.dynamic_title(cx), s.dynamic_palette_title(cx), s.is_menu_visible(cx));
        }))
        .is_ok();
        if !ok {
            bad.push(id);
        }
    }
    std::panic::set_hook(hook);
    bad
}

/// 메뉴 막대 + 모든 팝업 묶음을 실제로 만든다(판정 함수가 모두 안전할 때).
fn build_all_menus(cx: &mut gpui::App) -> Vec<String> {
    let bad = panicking_specs(cx);
    if bad.is_empty() {
        lumi_shell::refresh_menus(cx);
        for g in lumi_shell::ActionRegistry::global(cx).popup_groups() {
            let reg = lumi_shell::ActionRegistry::global(cx);
            let _ = reg.popup_entries(&g, lumi_i18n::global(), &|s| s.is_checked(cx), &|s| s.is_enabled(cx));
        }
    }
    bad
}

/// 문서 둘(하나는 고친 상태·고른 글 있음)을 열어 판정 함수가 갈 수 있는 길을 넓힌다.
fn two_docs(cx: &mut TestAppContext, h: &Harness) {
    let path = h.work().join("re.md");
    std::fs::write(&path, "# a\n\nbody\n").unwrap();
    let a = area(cx);
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![path], window, cx))).unwrap();
    frame(cx, h);
    set_text(cx, h, "# a\n\nbody changed\n", 0..3);
}

#[gpui::test]
fn menus_build_while_area_is_updating(cx: &mut TestAppContext) {
    let h = start(cx);
    two_docs(cx, &h);
    let a = area(cx);
    let bad = cx.update(|cx| a.update(cx, |_, cx| build_all_menus(cx)));
    assert!(bad.is_empty(), "탭 영역 갱신 중 판정 함수가 패닉: {bad:?}");
    frame(cx, &h);
}

#[gpui::test]
fn menus_build_while_tab_is_updating(cx: &mut TestAppContext) {
    let h = start(cx);
    two_docs(cx, &h);
    let t = active_tab(cx);
    let bad = cx.update(|cx| t.update(cx, |_, cx| build_all_menus(cx)));
    assert!(bad.is_empty(), "탭 갱신 중 판정 함수가 패닉: {bad:?}");
    frame(cx, &h);
}

#[gpui::test]
fn menus_build_while_editor_is_updating(cx: &mut TestAppContext) {
    let h = start(cx);
    two_docs(cx, &h);
    let e = editor(cx);
    let bad = cx.update(|cx| e.update(cx, |_, cx| build_all_menus(cx)));
    assert!(bad.is_empty(), "편집기 갱신 중 판정 함수가 패닉: {bad:?}");
    frame(cx, &h);
}
