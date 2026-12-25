//! 「파일 > 템플릿으로 새 문서...」 한 창(2026-11-14): 고르기 + 관리(새 템플릿·복제·이름 바꾸기·삭제), 도구 메뉴에는 매니저가 없고
//! 옛 명령 ID(`file.manage_templates`)는 같은 창을 연다.

use super::*;
use crate::manage::template_manager::tests_support::{self, Row};
use md_studio_manage::templates::{Kind, NodeKind};

fn view(cx: &mut TestAppContext) -> Entity<crate::manage::template_manager::TemplateManager> {
    tests_support::view().expect("템플릿 창")
}

fn rows(cx: &mut TestAppContext) -> Vec<Row> {
    let v = view(cx);
    cx.read(|cx| v.read(cx).rows_for_test(cx))
}

fn flags(cx: &mut TestAppContext) -> [bool; 6] {
    let v = view(cx);
    cx.read(|cx| v.read(cx).flags_for_test())
}

fn open_window(cx: &mut TestAppContext, h: &Harness, cmd: &str) {
    run_command(cx, h, cmd);
    settle(cx, h);
    assert!(dialog_open(cx, h), "{cmd}: 창이 열려야 한다");
}

fn select(cx: &mut TestAppContext, name: &str, shipped: bool) {
    let v = view(cx);
    assert!(cx.update(|cx| v.update(cx, |m, cx| {
        let ok = m.select_for_test(name, shipped);
        cx.notify();
        ok
    })), "{name} 를 찾아야 한다");
}

fn first_shipped_file(cx: &mut TestAppContext) -> String {
    rows(cx).into_iter().find(|r| r.1 && r.2 == NodeKind::File).expect("배포본 템플릿").0
}

/// 도구 메뉴에는 템플릿 매니저가 없고, 파일 메뉴에 「템플릿으로 새 문서」 하나만 있다. 옛 명령 ID 는 같은 창을 연다.
#[gpui::test]
fn manager_is_not_in_menus_and_old_command_opens_same_window(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(lumi_shell::refresh_menus);
    frame(cx, &h);
    let menus = app_menus(cx);
    let all: Vec<String> = menus.iter().flat_map(|(_, items)| items.iter().map(|(n, _)| n.replace('&', ""))).collect();
    assert!(!all.iter().any(|n| n.contains("템플릿 관리") || n.contains("템플릿 매니저")), "{all:?}");
    assert_eq!(all.iter().filter(|n| n.contains("템플릿으로 새 문서")).count(), 1, "{all:?}");
    // 옛 ID = 같은 창(템플릿 갈래)
    open_window(cx, &h, "file.manage_templates");
    let v = view(cx);
    assert_eq!(cx.read(|cx| v.read(cx).kind_for_test()), Kind::Document);
    assert!(!rows(cx).is_empty());
    close_dialog(cx, &h);
}

/// 창에서 템플릿을 고르고 Enter(찾기 칸 초점) = [만들기] → 새 탭.
#[gpui::test]
fn pick_and_create_opens_a_new_tab(cx: &mut TestAppContext) {
    let h = start(cx);
    let before = tab_count(cx);
    open_window(cx, &h, "file.new_from_template");
    let name = first_shipped_file(cx);
    select(cx, &name, true);
    assert!(flags(cx)[0], "배포본 템플릿은 만들 수 있다");
    press(cx, &h, "enter");
    settle(cx, &h);
    wait_until(cx, "새 탭", |cx| tab_count(cx) == before + 1);
    assert!(!dialog_open(cx, &h), "만들면 창이 닫힌다");
}

/// 같은 창에서 새 템플릿·이름 바꾸기·복제·삭제가 되고 목록이 바로 갱신된다. 배포본은 편집·이름 바꾸기·삭제(숨기기 아님 = 복제만) 규칙.
#[gpui::test]
fn manage_in_the_same_window(cx: &mut TestAppContext) {
    let h = start(cx);
    open_window(cx, &h, "file.new_from_template");
    let v = view(cx);

    // 배포본: 만들기·복제만(편집·이름 바꾸기 꺼짐)
    let shipped = first_shipped_file(cx);
    select(cx, &shipped, true);
    let f = flags(cx);
    assert!(f[0] && !f[1] && f[2] && !f[3], "배포본 단추 {f:?}");

    // 새 템플릿 → 내 것에 생기고 고른 채
    cx.update(|cx| v.update(cx, |m, cx| m.new_template_for_test("시험 서식", cx))).unwrap();
    assert!(rows(cx).iter().any(|r| r.0 == "시험 서식" && !r.1 && r.3), "{:?}", rows(cx));
    let f = flags(cx);
    assert!(f[0] && f[1] && !f[2] && f[3] && f[4], "내 템플릿 단추 {f:?}");

    // 이름 바꾸기
    cx.update(|cx| v.update(cx, |m, cx| m.rename_for_test("바뀐 서식", cx))).unwrap();
    let r = rows(cx);
    assert!(r.iter().any(|r| r.0 == "바뀐 서식" && !r.1) && !r.iter().any(|r| r.0 == "시험 서식"), "{r:?}");

    // 배포본 복제 → 내 것에 같은 이름
    select(cx, &shipped, true);
    cx.update_window(h.window, |_, window, cx| v.update(cx, |m, cx| m.copy_for_test(window, cx))).unwrap();
    assert!(rows(cx).iter().any(|r| r.0 == shipped && !r.1 && r.3), "복제본이 고른 채로 생긴다: {:?}", rows(cx));

    // 삭제는 묻는다: 아니요(Esc)면 그대로, 확인을 거치면 목록에서 사라지고 창은 그대로
    select(cx, "바뀐 서식", false);
    cx.update_window(h.window, |_, window, cx| v.update(cx, |m, cx| m.delete_for_test(window, cx))).unwrap();
    settle(cx, &h);
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(rows(cx).iter().any(|r| r.0 == "바뀐 서식"), "묻기만 하고 지우지 않는다");
    select(cx, "바뀐 서식", false);
    cx.update(|cx| v.update(cx, |m, cx| m.delete_confirmed_for_test(cx))).unwrap();
    assert!(!rows(cx).iter().any(|r| r.0 == "바뀐 서식"));
    // 복제본도 지워 시험 자료를 남기지 않는다
    select(cx, &shipped, false);
    cx.update(|cx| v.update(cx, |m, cx| m.delete_confirmed_for_test(cx))).unwrap();
    assert!(!rows(cx).iter().any(|r| r.0 == shipped && !r.1));
}

/// 배포본 템플릿의 「삭제」는 파일을 지우지 않고 숨긴다 — 줄 문맥 메뉴 글도 「숨기기」(확인 상자 제목·단추와 같은 말). 내 템플릿은 「삭제」.
#[gpui::test]
fn shipped_template_menu_says_hide_not_delete(cx: &mut TestAppContext) {
    let h = start(cx);
    open_window(cx, &h, "file.new_from_template");
    let v = view(cx);
    let shipped = first_shipped_file(cx);
    select(cx, &shipped, true);
    assert_eq!(cx.read(|cx| v.read(cx).delete_label_for_test()), lumi_i18n::t("mdman.tpl.hide"));
    cx.update(|cx| v.update(cx, |m, cx| m.new_template_for_test("숨기기 시험", cx))).unwrap();
    assert_eq!(cx.read(|cx| v.read(cx).delete_label_for_test()), lumi_i18n::t("mdman.tpl.delete_short"));
    cx.update(|cx| v.update(cx, |m, cx| m.delete_confirmed_for_test(cx))).unwrap();
}

/// 스니펫 삽입도 같은 창(갈래 스니펫)이고, 갈래 칩으로 템플릿과 오간다.
#[gpui::test]
fn snippet_command_opens_same_window_and_kind_switches(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "본문", 0..0);
    open_window(cx, &h, "edit.insert_snippet_file");
    let v = view(cx);
    assert_eq!(cx.read(|cx| v.read(cx).kind_for_test()), Kind::Snippet);
    cx.update(|cx| v.update(cx, |m, cx| m.set_kind_for_test(Kind::Document, cx)));
    assert_eq!(cx.read(|cx| v.read(cx).kind_for_test()), Kind::Document);
    close_dialog(cx, &h);
}

/// 떠 있는 값 입력 창(토큰 이름, 입력란).
fn values_dialog(cx: &mut TestAppContext) -> Option<(Vec<String>, Vec<Entity<gpui_kit::component::input::InputState>>, lumi_shell::dialog_kit::FormSubmit)> {
    cx.update(|cx| {
        cx.has_global::<crate::template_values::ValuesDialogForTest>().then(|| {
            let g = cx.remove_global::<crate::template_values::ValuesDialogForTest>();
            (g.inputs.iter().map(|(n, _)| n.clone()).collect(), g.inputs.into_iter().map(|(_, s)| s).collect(), g.submit)
        })
    })
}

/// 떠 있는 값 입력 창의 여러 줄 칸까지(한 줄 칸 이름, 여러 줄 칸 (이름, 필드, 상태), 확인).
#[allow(clippy::type_complexity)]
fn values_dialog_rows(
    cx: &mut TestAppContext,
) -> Option<(Vec<String>, Vec<(String, Vec<String>, Entity<gpui_kit::component::input::TextareaState>)>, lumi_shell::dialog_kit::FormSubmit)> {
    cx.update(|cx| {
        cx.has_global::<crate::template_values::ValuesDialogForTest>().then(|| {
            let g = cx.remove_global::<crate::template_values::ValuesDialogForTest>();
            (g.inputs.iter().map(|(n, _)| n.clone()).collect(), g.areas, g.submit)
        })
    })
}

/// 고른 템플릿·스니펫(내 것)을 Enter 로 쓴다.
fn use_mine(cx: &mut TestAppContext, h: &Harness, cmd: &str, name: &str) {
    open_window(cx, h, cmd);
    let row = rows(cx).into_iter().find(|r| !r.1 && r.0.contains(name)).unwrap_or_else(|| panic!("{name}: {:?}", rows(cx))).0;
    select(cx, &row, false);
    press(cx, h, "enter");
    settle(cx, h);
}

/// (2026-11-20) 사용자 정의 토큰이 있는 템플릿: [만들기] 뒤 값 입력 창(토큰마다 한 칸, 처음 나온 차례) → 채운 칸만 바뀌고 비운 칸은
/// `{{이름}}` 그대로, 코드 울타리 안은 묻지도 바꾸지도 않는다. [취소]는 아무것도 만들지 않는다. 토큰이 없는 템플릿은 묻지 않는다.
/// 스니펫도 같은 창을 거쳐 캐럿 자리에 들어간다.
#[gpui::test]
fn custom_tokens_ask_for_values_before_inserting(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = "# {{고객}} 회의\n일시: {{날짜}} / 장소: {{장소}}\n\n```\n{{코드 안}}\n```\n";
    super::mcp_review::write_user_template(cx, "값창", body);
    let before = tab_count(cx);
    use_mine(cx, &h, "file.new_from_template", "값창");
    let (names, inputs, submit) = values_dialog(cx).expect("값 입력 창");
    assert!(dialog_open(cx, &h));
    assert_eq!(names, ["고객", "장소"], "코드 울타리 안 토큰은 묻지 않는다");
    assert_eq!(tab_count(cx), before, "값을 넣기 전에는 만들지 않는다");
    let first = inputs[0].clone();
    cx.update_window(h.window, |_, window, cx| first.update(cx, |s, cx| s.set_value("ACME", window, cx))).unwrap();
    cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
    settle(cx, &h);
    wait_until(cx, "새 탭", |cx| tab_count(cx) == before + 1);
    assert!(!dialog_open(cx, &h));
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    assert_eq!(text(cx), format!("# ACME 회의\n일시: {today} / 장소: {{{{장소}}}}\n\n```\n{{{{코드 안}}}}\n```\n"));

    // [취소] = 아무것도 만들지 않는다
    let before = tab_count(cx);
    use_mine(cx, &h, "file.new_from_template", "값창");
    assert!(values_dialog(cx).is_some() && dialog_open(cx, &h));
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert_eq!(tab_count(cx), before, "취소하면 새 탭이 없다");

    // 스니펫: 같은 창을 거쳐 캐럿 자리에
    set_text(cx, &h, "앞\n", 4..4);
    use_mine(cx, &h, "edit.insert_snippet_file", "값창");
    let (_, inputs, submit) = values_dialog(cx).expect("값 입력 창");
    let second = inputs[1].clone();
    cx.update_window(h.window, |_, window, cx| second.update(cx, |s, cx| s.set_value("3층", window, cx))).unwrap();
    cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
    settle(cx, &h);
    assert!(text(cx).starts_with("앞\n# {{고객}} 회의\n") && text(cx).contains("장소: 3층"), "{}", text(cx));

    // 토큰이 없는 템플릿은 묻지 않는다(값이 필요 없는 조건 블록만 있어도)
    super::mcp_review::write_user_template(cx, "값없음", "# {{커서}}\n{{date}}{{#if 이메일}} {{이메일}}{{/if}}\n");
    let before = tab_count(cx);
    use_mine(cx, &h, "file.new_from_template", "값없음");
    wait_until(cx, "새 탭", |cx| tab_count(cx) == before + 1);
    assert!(values_dialog(cx).is_none() && !dialog_open(cx, &h), "묻지 않고 바로 만든다");
}

/// (2026-11-20, docs/101) 반복·조건 블록 템플릿: 값 입력 창에 반복 블록마다 여러 줄 칸(필드 이름 안내), 한 줄 = 한 항목이고 필드는
/// 탭(엑셀 붙여 넣기)·`|` 로 나뉘어 표 행이 된다(채운 뒤 표 맞추기). 비운 조건 칸은 절을 뺀다. [취소]는 아무것도 하지 않는다.
#[gpui::test]
fn repeat_blocks_ask_for_rows_in_a_multiline_field(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = "# {{고객}}\n\n| 번호 | 품목 | 수량 |\n|---|---|---|\n{{#each 품목}}\n| {{@번호}} | {{이름}} | {{수량}} |\n{{/each}}\n{{#if 비고}}\n비고: {{비고}}\n{{/if}}\n참석: {{#each 참석자}}{{this}}{{#unless @last}}, {{/unless}}{{/each}}\n";
    super::mcp_review::write_user_template(cx, "반복창", body);
    let before = tab_count(cx);
    use_mine(cx, &h, "file.new_from_template", "반복창");
    assert!(dialog_open(cx, &h));
    let has_global = cx.read(|cx| cx.has_global::<crate::template_values::ValuesDialogForTest>());
    assert!(has_global, "값 입력 창");
    let inputs = cx.read(|cx| cx.global::<crate::template_values::ValuesDialogForTest>().inputs.clone());
    let (names, areas, submit) = values_dialog_rows(cx).expect("값 입력 창");
    assert_eq!(names, ["고객", "비고"], "토큰·조건 이름은 한 줄 칸");
    let shape: Vec<(String, Vec<String>)> = areas.iter().map(|(n, f, _)| (n.clone(), f.clone())).collect();
    assert_eq!(shape, [("품목".to_string(), vec!["이름".to_string(), "수량".to_string()]), ("참석자".to_string(), vec![])], "반복 블록은 여러 줄 칸");
    assert_eq!(tab_count(cx), before);
    let (first, items, people) = (inputs[0].1.clone(), areas[0].2.clone(), areas[1].2.clone());
    cx.update_window(h.window, |_, window, cx| {
        first.update(cx, |s, cx| s.set_value("ACME", window, cx));
        items.update(cx, |s, cx| s.set_value("키보드\t2\n| 마우스 | 1 |\n\n펜|3", window, cx));
        people.update(cx, |s, cx| s.set_value("김민수\n이영희\n", window, cx));
    })
    .unwrap();
    cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
    settle(cx, &h);
    wait_until(cx, "새 탭", |cx| tab_count(cx) == before + 1);
    assert!(!dialog_open(cx, &h));
    let raw = "# ACME\n\n| 번호 | 품목 | 수량 |\n|---|---|---|\n| 1 | 키보드 | 2 |\n| 2 | 마우스 | 1 |\n| 3 | 펜 | 3 |\n참석: 김민수, 이영희\n";
    assert_eq!(text(cx), crate::templates_ui::realigned(raw.into(), None).0, "행 반복·표 맞추기·조건 절 빠짐");

    // [취소] = 아무것도 만들지 않는다
    let before = tab_count(cx);
    use_mine(cx, &h, "file.new_from_template", "반복창");
    assert!(values_dialog_rows(cx).is_some() && dialog_open(cx, &h));
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert_eq!(tab_count(cx), before, "취소하면 새 탭이 없다");

    // 항목이 500개를 넘으면 창을 닫지 않는다
    use_mine(cx, &h, "file.new_from_template", "반복창");
    let (_, areas, submit) = values_dialog_rows(cx).expect("값 입력 창");
    let many: String = (0..=md_studio_files::tokens::MAX_ITEMS).map(|i| format!("p{i}|{i}\n")).collect();
    let items = areas[0].2.clone();
    cx.update_window(h.window, |_, window, cx| items.update(cx, |s, cx| s.set_value(many.clone(), window, cx))).unwrap();
    cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "너무 많으면 그대로 둔다");
    assert_eq!(tab_count(cx), before);
    press(cx, &h, "escape");
    settle(cx, &h);
}
