//! (2026-11-07) 린트 빠른 수정: 진단 카드 링크·Ctrl+. 메뉴·문제 창 「빠른 수정...」이 같은 공급자(`lint_fixes::MdLintFixes`).
//! - MD057 깨진 링크 → 「링크 풀기」(`[글](x)` → `글`), 실행 취소 한 번에 원래대로.
//! - MD009 「이 줄 교정」은 그 줄만 고친다(다른 줄 끝 공백은 그대로).
//! - 카드 옵션에 빠른 수정 이름이 걸리고 공급자가 편집기에 달려 있다.

use super::*;

fn lint_codes(cx: &mut TestAppContext) -> Vec<(String, usize)> {
    let e = editor(cx);
    cx.read(|cx| {
        e.read(cx)
            .diagnostics()
            .map(|set| {
                set.iter()
                    .filter(|d| d.source.as_deref() == Some(crate::lint_marks::LINT_SOURCE))
                    .map(|d| (d.code.as_ref().map(|c| c.to_string()).unwrap_or_default(), d.range.start))
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// 진단 하나의 범위로 공급자에게 묻는다(카드가 묻는 것과 같은 길).
fn actions_at(cx: &mut TestAppContext, h: &Harness, code: &str) -> (gpui_kit::SharedString, Vec<lsp_types::CodeAction>) {
    let e = editor(cx);
    let range = cx.read(|cx| {
        e.read(cx)
            .diagnostics()
            .and_then(|set| set.iter().find(|d| d.code.as_deref() == Some(code)).map(|d| d.range.clone()))
            .unwrap_or_else(|| panic!("진단 없음: {code}"))
    });
    let (id, task) = cx
        .update_window(h.window, |_, window, cx| {
            let provider = e.read(cx).lsp().code_action_providers.iter().find(|p| p.id().as_ref() == "md-lint-fixes").cloned().expect("공급자");
            (provider.id(), provider.code_actions(e.clone(), range, window, cx))
        })
        .unwrap();
    (id, cx.foreground_executor().block_on(task).unwrap())
}

fn perform(cx: &mut TestAppContext, h: &Harness, id: gpui_kit::SharedString, action: lsp_types::CodeAction) {
    let e = editor(cx);
    let item = gpui_kit::component::input::CodeActionItem { provider_id: id, action };
    cx.update_window(h.window, |_, window, cx| e.update(cx, |s, cx| s.perform_code_action(&item, window, cx))).unwrap();
    frame(cx, h);
}

#[gpui::test]
fn broken_link_quick_fix_unlinks_and_undoes_once(cx: &mut TestAppContext) {
    let h = start(cx);
    save_to(cx, &h, "qf.md", "# 제목\n\n앞 [글](없는파일.md) 뒤\n");
    wait_until(cx, "MD057 진단", |cx| lint_codes(cx).iter().any(|(c, _)| c == "MD057"));
    // 카드 옵션·공급자 연결
    let e = editor(cx);
    let (label, providers) = cx.read(|cx| {
        let s = e.read(cx);
        (s.lsp().diagnostic_card.quick_fix_label.clone(), s.lsp().code_action_providers.iter().map(|p| p.id().to_string()).collect::<Vec<_>>())
    });
    assert!(label.is_some(), "카드에 빠른 수정 이름");
    assert!(providers.iter().any(|p| p == "md-lint-fixes"), "{providers:?}");

    let (id, actions) = actions_at(cx, &h, "MD057");
    let titles: Vec<&str> = actions.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(titles, ["링크 해제(텍스트만 남김): 없는파일.md"], "{titles:?}");
    perform(cx, &h, id, actions[0].clone());
    assert_eq!(text(cx), "# 제목\n\n앞 글 뒤\n");
    // 캐럿은 푼 글 뒤
    let caret = cx.read(|cx| e.read(cx).cursor());
    assert_eq!(caret, "# 제목\n\n앞 글".len());
    focus_editor(cx, &h);
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), "# 제목\n\n앞 [글](없는파일.md) 뒤\n", "실행 취소 한 번에 원래대로");
}

#[gpui::test]
fn line_fix_changes_only_that_line_and_offers_f7(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n\n첫 줄 \n둘째 줄 \n", 0..0);
    wait_until(cx, "MD009 둘", |cx| lint_codes(cx).iter().filter(|(c, _)| c == "MD009").count() == 2);
    let (id, actions) = actions_at(cx, &h, "MD009");
    let titles: Vec<&str> = actions.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(titles, ["이 줄 수정(MD009)", "문서 전체 자동 수정(F7)"], "{titles:?}");
    perform(cx, &h, id, actions[0].clone());
    assert_eq!(text(cx), "# 제목\n\n첫 줄\n둘째 줄 \n", "다른 줄은 그대로");
    focus_editor(cx, &h);
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), "# 제목\n\n첫 줄 \n둘째 줄 \n");
}

/// 편집기 코드 동작 메뉴(ToggleCodeActions)도 같은 항목을 낸다(캐럿이 진단에 걸칠 때).
#[gpui::test]
fn code_action_menu_lists_the_fixes(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n\n#붙은\n", 0..0);
    wait_until(cx, "MD018", |cx| lint_codes(cx).iter().any(|(c, _)| c == "MD018"));
    let at = "# 제목\n\n#붙".len();
    let e = editor(cx);
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    focus_editor(cx, &h);
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    // MDStudio 는 Ctrl+. 을 기호 삽입(`insert.symbol`)에 쓴다 — 코드 동작 메뉴는 액션으로 연다(문제 창 「빠른 수정...」과 같은 길)
    let fired = press_cmd(cx, &h, "insert.symbol");
    assert_eq!(fired, ["md_insert::InsertSymbol"], "Ctrl+. 은 기호 삽입 그대로");
    if dialog_open(cx, &h) {
        close_dialog(cx, &h);
    }
    focus_editor(cx, &h);
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    cx.update_window(h.window, |_, window, cx| {
        use gpui_kit::Focusable as _;
        let f = e.read(cx).focus_handle(cx);
        f.dispatch_action(&gpui_kit::component::input::ToggleCodeActions, window, cx);
    })
    .unwrap();
    let menu_of = |cx: &mut TestAppContext| -> Vec<String> { cx.read(|cx| e.read(cx).code_action_menu_state().items.iter().map(|i| i.action.title.clone()).collect()) };
    let mut n = 0;
    while menu_of(cx).is_empty() && n < 20 {
        frame(cx, &h);
        n += 1;
    }
    let menu = menu_of(cx);
    assert!(!menu.is_empty(), "메뉴 비어 있음, 일어난 액션: {fired:?}");
    assert_eq!(menu, ["이 줄 수정(MD018)", "문서 전체 자동 수정(F7)"]);
}

/// 문제 창 문맥 메뉴 「빠른 수정...」: 그 문제로 가서 편집기 코드 동작 메뉴를 연다.
#[gpui::test]
fn problems_panel_quick_fix_opens_the_menu(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목

본문 
", 0..0);
    wait_until(cx, "MD009", |cx| lint_codes(cx).iter().any(|(c, _)| c == "MD009"));
    cx.update(|cx| lumi_shell::show_tool(cx, crate::problems_panel::PROBLEMS_TAB));
    frame(cx, &h);
    let at = lint_codes(cx).into_iter().find(|(c, _)| c == "MD009").unwrap().1;
    cx.update(|cx| crate::problems_panel::select_problem(at, true, cx));
    frame(cx, &h);
    frame(cx, &h);
    cx.update_window(h.window, |_, window, cx| window.dispatch_action(Box::new(crate::problems_panel::QuickFix), cx)).unwrap();
    let e = editor(cx);
    let mut n = 0;
    let menu_of = |cx: &mut TestAppContext| -> Vec<String> { cx.read(|cx| e.read(cx).code_action_menu_state().items.iter().map(|i| i.action.title.clone()).collect()) };
    while menu_of(cx).is_empty() && n < 20 {
        frame(cx, &h);
        n += 1;
    }
    assert_eq!(menu_of(cx), ["이 줄 수정(MD009)", "문서 전체 자동 수정(F7)"]);
}

/// 맨 URL(MD034) 빠른 수정: 그 줄의 URL 을 `<…>`로 감싸고(끝 마침표·바로 붙은 한글은 밖에), 「문서 전체 자동 수정」도 낸다.
#[gpui::test]
fn bare_url_quick_fix_wraps_the_urls_on_that_line(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n\n주소는https://a.com에서, 또 https://b.com/x.\n\n다른 줄 https://c.com\n", 0..0);
    wait_until(cx, "MD034 둘", |cx| lint_codes(cx).iter().filter(|(c, _)| c == "MD034").count() == 2);
    let (id, actions) = actions_at(cx, &h, "MD034");
    let titles: Vec<&str> = actions.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(titles, ["이 줄 수정(MD034)", "문서 전체 자동 수정(F7)"], "{titles:?}");
    perform(cx, &h, id, actions[0].clone());
    assert_eq!(text(cx), "# 제목\n\n주소는<https://a.com>에서, 또 <https://b.com/x>.\n\n다른 줄 https://c.com\n", "다른 줄은 그대로");
    focus_editor(cx, &h);
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), "# 제목\n\n주소는https://a.com에서, 또 https://b.com/x.\n\n다른 줄 https://c.com\n");
}

/// F7: 규칙 여럿이 섞인 문서를 한 번에 고치고(남는 F7 규칙 문제 없음), 실행 취소 한 번에 돌아온다.
#[gpui::test]
fn f7_fixes_several_rules_at_once(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "#소개.\n본문 https://a.com 참고\n## 둘:\n```text\nx https://b.com\n```\n\n\n\n끝";
    set_text(cx, &h, src, 0..0);
    focus_editor(cx, &h);
    run_command(cx, &h, "tools.autofix");
    let out = text(cx);
    assert_eq!(out, "# 소개\n\n본문 <https://a.com> 참고\n\n## 둘\n\n```text\nx https://b.com\n```\n\n\n끝\n");
    let fixable: Vec<String> = {
        wait_until(cx, "다시 검사", |cx| !lint_codes(cx).iter().any(|(c, _)| c == "MD034"));
        lint_codes(cx).into_iter().map(|(c, _)| c).filter(|c| crate::lint_marks::is_fixable(Some(crate::lint_marks::LINT_SOURCE), Some(c))).collect()
    };
    assert!(fixable.is_empty(), "F7 뒤에 남은 문제: {fixable:?}");
    focus_editor(cx, &h);
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), src, "실행 취소 한 번");
}

/// F7 이 하지 않는 규칙(MD001·MD025)은 빠른 수정으로 그 제목 하나만 고친다.
#[gpui::test]
fn structure_quick_fixes_change_one_problem(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 가\n\n#### 라\n\n# 나\n", 0..0);
    wait_until(cx, "MD001·MD025", |cx| {
        let c = lint_codes(cx);
        c.iter().any(|(c, _)| c == "MD001") && c.iter().any(|(c, _)| c == "MD025")
    });
    let (id, actions) = actions_at(cx, &h, "MD001");
    let titles: Vec<&str> = actions.iter().map(|a| a.title.as_str()).collect();
    assert_eq!(titles, ["제목 수준을 H2로 변경(MD001)"], "F7 항목은 없다: {titles:?}");
    perform(cx, &h, id, actions[0].clone());
    assert_eq!(text(cx), "# 가\n\n## 라\n\n# 나\n");
    wait_until(cx, "MD001 사라짐", |cx| !lint_codes(cx).iter().any(|(c, _)| c == "MD001"));
    let (id, actions) = actions_at(cx, &h, "MD025");
    assert_eq!(actions.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), ["제목 수준을 H2로 변경(MD025)"]);
    perform(cx, &h, id, actions[0].clone());
    assert_eq!(text(cx), "# 가\n\n## 라\n\n## 나\n");
}

/// 깨진 링크·그림 찾기 결과 목록: 방향키로 줄을 고르고 Enter 로 그 줄로 간다(창은 닫힌다) — 마우스 없이 쓸 수 있다.
#[gpui::test]
fn broken_links_list_moves_with_arrow_keys_and_enter_goes(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = "# 제목\n\n[가](없음1.md)\n\n글\n\n![나](없음2.png)\n";
    save_to(cx, &h, "bl.md", body);
    run_command(cx, &h, "insert.check_links");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "결과 창");
    // 처음에는 첫 줄이 골라져 있다 — 아래로 한 칸, 끝을 넘지 않는다
    press(cx, &h, "down down");
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "Enter 로 닫힌다");
    let e = editor(cx);
    let caret = cx.read(|cx| e.read(cx).cursor());
    let line = body[..caret].matches('\n').count();
    assert_eq!(line, 6, "둘째 결과(그림 줄)로 간다");
}
