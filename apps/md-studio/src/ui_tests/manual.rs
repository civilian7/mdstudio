//! 설명서 대조(`--dump-ui`, 원본 `ManualInventory`): 메뉴 명령·설정 칸이 사용 설명서에 얼마나 나오는지 잰다.
//! 대조율은 지금 값보다 떨어지면 안 된다(새 명령을 더하면 설명서에도 적는다). 이 시험이 실패하면 설명서 쪽을 고친다.

use super::*;

pub(super) fn inventory(locale: &str) -> crate::manual_inventory::Inventory {
    let i18n = lumi_i18n::I18n::new(locale);
    for (l, n, t) in lumi_shell::SHELL_CATALOGS.iter().copied().chain(crate::app_catalogs()) {
        i18n.add_ftl(l, n, t).unwrap();
    }
    let reg = crate::build_registry().unwrap();
    let defaults = serde_json::to_value(Prefs::default()).unwrap();
    let pages = if locale == "en" { crate::ext::help::pages_for("en") } else { crate::ext::help::pages_for("ko") };
    crate::manual_inventory::build(&reg, &i18n, locale, pages, &defaults)
}

#[test]
fn dump_ui_lists_menus_settings_and_dialogs() {
    let inv = inventory("ko");
    assert!(inv.menus.len() > 100, "메뉴 명령 {}", inv.menus.len());
    assert!(inv.menus.iter().any(|m| m.id == "file.save" && m.keys.iter().any(|k| k.contains('S'))), "단축키");
    assert!(inv.menus.iter().all(|m| !m.caption.contains('&')), "접근 키 표시를 뗀다");
    assert!(inv.settings.iter().any(|s| s.key == "document.tab_width"), "설정 칸");
    assert_eq!(inv.dialogs.len(), crate::ext::help::DIALOG_PAGES.len());
    let md = crate::manual_inventory::to_markdown(&inv);
    assert!(md.contains("| `file.save` |") && md.contains("## 설정 칸"));
    let json = serde_json::to_value(&inv).unwrap();
    assert!(json["menus"].as_array().is_some_and(|a| !a.is_empty()));
}

/// 대조율 바닥(측정값, 2026-11-04). 오르면 올려 둔다.
#[test]
fn manual_coverage_does_not_drop() {
    for (locale, menu_floor) in [("ko", MENU_FLOOR_KO), ("en", MENU_FLOOR_EN)] {
        let inv = inventory(locale);
        let (hit, total) = inv.menu_coverage();
        let missing: Vec<String> = inv.menus.iter().filter(|m| !m.in_manual).map(|m| format!("{} ({})", m.caption, m.id)).collect();
        assert!(hit * 100 >= total * menu_floor, "{locale}: 메뉴 대조율 {hit}/{total} < {menu_floor}% — 설명서에 없는 명령: {missing:?}");
    }
}

// 측정: ko 124/164, en 121/164(2026-11-22 설명서 보완 뒤)
// 측정: ko 97/142, en 91/142(2026-11-16, 설명서 1묶음 시작하기 3쪽 뒤 — 설정 칸은 키 이름이라 설명서가 칸 이름으로 적어 거의 0, 바닥 없음)
const MENU_FLOOR_KO: usize = 75;
const MENU_FLOOR_EN: usize = 73;

/// 측정용: `cargo test -p md-studio --bin MDStudio manual_coverage_report -- --ignored --nocapture`
#[test]
#[ignore]
fn manual_coverage_report() {
    for locale in ["ko", "en"] {
        let inv = inventory(locale);
        println!("{locale}: menus {:?} settings {:?}", inv.menu_coverage(), inv.setting_coverage());
    }
}

/// F1 창 목차의 부 머리글: 쪽 번호의 십 단위로 부가 바뀌는 첫 쪽 위에만 머리글이 나오고(부록 단축키 쪽은 머리글 없이 끝에),
/// 머리글이 끼어도 쪽 누르기는 그대로 그 쪽을 연다.
#[gpui::test]
fn help_toc_has_part_headings_and_pages_still_select(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "help.manual");
    settle(cx, &h);
    assert_eq!(cx.read(|cx| crate::ext::help::open_page_for_test(cx)), Some(0), "첫 쪽");
    let win = cx.read(|cx| crate::ext::help::window_for_test(cx)).expect("도움말 창");
    let pages = crate::ext::help::pages_for("ko");
    // 부가 바뀌는 쪽 = 머리글이 있어야 할 쪽
    let want: Vec<usize> = (0..pages.len())
        .filter(|&i| i == 0 || crate::ext::help::group_of(pages[i].0) != crate::ext::help::group_of(pages[i - 1].0))
        .collect();
    assert_eq!(want.len(), 8, "지금 쪽들은 8부(01·04 따라하기·10·20·30·40·50·60): {want:?}");
    let mut v = gpui::VisualTestContext::from_window(win, cx);
    v.run_until_parked();
    for i in 0..=pages.len() {
        let sel: &'static str = Box::leak(format!("help-group-{i}").into_boxed_str());
        assert_eq!(v.debug_bounds(sel).is_some(), want.contains(&i), "{sel}");
        let page: &'static str = Box::leak(format!("help-page-{i}").into_boxed_str());
        assert!(v.debug_bounds(page).is_some(), "{page}");
    }
    // 머리글은 그 부의 첫 쪽 바로 위(둘째 부의 첫 쪽 — 쪽이 늘어도 번호를 고치지 않게 `want` 에서 읽는다)
    let second = want[1];
    let head = v.debug_bounds(Box::leak(format!("help-group-{second}").into_boxed_str())).unwrap();
    let first = v.debug_bounds(Box::leak(format!("help-page-{second}").into_boxed_str())).unwrap();
    assert!(head.bottom() <= first.top() + gpui::px(1.), "머리글 {head:?} / 쪽 {first:?}");
    // 쪽 누르기(머리글 아래 쪽)
    let b = v.debug_bounds(Box::leak(format!("help-page-{}", second + 1).into_boxed_str())).unwrap();
    v.simulate_mouse_move(b.center(), None, gpui::Modifiers::none());
    v.simulate_mouse_down(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    v.simulate_mouse_up(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
    v.run_until_parked();
    assert_eq!(cx.read(|cx| crate::ext::help::open_page_for_test(cx)), Some(second + 1), "누른 쪽이 열린다");
    cx.update(|cx| crate::ext::help::close_for_test(cx));
    settle(cx, &h);
}
