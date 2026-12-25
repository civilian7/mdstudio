//! (2026-11-07) 목차 창 정리 + 문제 도구 창 + 편집기 린트 표시:
//! - 편집기 린트 진단(물결 밑줄·거터·스크롤바·카드)이 실제로 걸리고, 편집을 따라 다시 검사되고, 설정을 끄면 지워진다.
//! - 아래 「문제」 탭: 지금 문서 문제 목록·심각도 거르기·누르면 그 줄로·배지.
//! - 목차 찾기: 찾은 줄과 조상만, 지우면 접힘 복원.
//! - 목차 문맥 메뉴: 줄 종류별 묶음·흐림·제목 수준 내리기·절 삭제 확인.

use super::*;
use gpui::{Modifiers, MouseButton, VisualTestContext};

fn diag_rules(cx: &mut TestAppContext) -> Vec<(String, u32)> {
    let e = editor(cx);
    cx.read(|cx| {
        e.read(cx)
            .diagnostics()
            .map(|set| set.iter().filter(|d| d.source.as_deref() == Some(crate::lint_marks::LINT_SOURCE)).map(|d| (d.code.as_ref().map(|c| c.to_string()).unwrap_or_default(), d.diagnostic.range.start.line)).collect())
            .unwrap_or_default()
    })
}

fn problems_panel(cx: &mut TestAppContext) -> Entity<crate::problems_panel::ProblemsPanel> {
    cx.read(|cx| cx.try_global::<crate::problems_panel::ProblemsHandle>().and_then(|h| h.0.upgrade())).expect("문제 창")
}

fn caret_line(cx: &mut TestAppContext) -> usize {
    let e = editor(cx);
    cx.read(|cx| {
        let s = e.read(cx);
        s.value()[..s.cursor()].matches('\n').count()
    })
}

fn click_at(cx: &mut TestAppContext, h: &Harness, sel: &'static str, button: MouseButton) {
    frame(cx, h);
    frame(cx, h);
    let at = VisualTestContext::from_window(h.window, cx).debug_bounds(sel).unwrap_or_else(|| panic!("화면에 없음: {sel}")).center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, button, Modifiers::none());
    vcx.simulate_mouse_up(at, button, Modifiers::none());
    frame(cx, h);
}

const LINTY: &str = "# 제목\n#붙은제목\n\n본문 \n";

/// 린트 진단이 편집기에 실제로 걸린다(예전에는 목차 「문제」 목록에만 갔다): 규칙·줄, 거터 표식 켬, 편집하면 다시 검사,
/// 설정을 끄면 지운다.
#[gpui::test]
fn lint_reaches_the_editor_and_follows_edits(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, LINTY, 0..0);
    wait_until(cx, "린트 진단", |cx| diag_rules(cx).iter().any(|(r, l)| r == "MD018" && *l == 1));
    let rules = diag_rules(cx);
    assert!(rules.contains(&("MD009".into(), 3)), "끝 공백: {rules:?}");
    let e = editor(cx);
    let sources: Vec<String> = cx.read(|cx| e.read(cx).diagnostics().map(|d| d.iter().filter_map(|x| x.source.as_ref().map(|s| s.to_string())).collect()).unwrap_or_default());
    assert!(sources.iter().all(|s| s == crate::lint_marks::LINT_SOURCE), "{sources:?}");
    assert!(cx.read(|cx| e.read(cx).diagnostics().is_some()), "코드 편집기 모드라 진단 집합이 있다");
    // 고치면 그 진단은 사라진다(쉼 뒤 배경 검사)
    set_text(cx, &h, "# 제목\n\n## 붙은제목\n\n본문\n", 0..0);
    wait_until(cx, "고친 뒤 진단 없음", |cx| diag_rules(cx).is_empty());
    // 다시 문제를 만들고 설정을 끄면 지운다
    set_text(cx, &h, LINTY, 0..0);
    wait_until(cx, "다시 진단", |cx| !diag_rules(cx).is_empty());
    cx.update(|cx| {
        crate::manage::editor_prefs::update(cx, |e| e.lint = false);
        crate::manage::editor_prefs::apply_all(cx);
    });
    wait_until(cx, "끄면 지움", |cx| diag_rules(cx).is_empty());
}

/// 아래 「문제」 탭: 목록·거르기·누르면 그 줄로·배지.
#[gpui::test]
fn problems_tool_window_lists_filters_and_jumps(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, LINTY, 0..0);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::problems_panel::PROBLEMS_TAB));
    let p = problems_panel(cx);
    wait_until(cx, "문제 목록", |cx| {
        frame(cx, &h);
        cx.read(|cx| p.read(cx).visible(cx).len()) >= 2
    });
    let all = cx.read(|cx| p.read(cx).visible(cx));
    assert!(all.iter().any(|x| x.rule == "MD018" && x.fixable), "고칠 수 있는 규칙 표시: {all:?}");
    assert!(VisualTestContext::from_window(h.window, cx).debug_bounds("md-problems-badge").is_some(), "탭 배지");
    // 정보 거르기 → 정보 문제가 빠진다
    let infos = all.iter().filter(|x| crate::problems_panel::level_of(x.severity) == crate::problems_panel::Level::Info).count();
    assert!(infos > 0);
    click_at(cx, &h, "md-problems-infos", MouseButton::Left);
    let after = cx.read(|cx| p.read(cx).visible(cx).len());
    assert_eq!(after, all.len() - infos, "정보 숨김");
    click_at(cx, &h, "md-problems-infos", MouseButton::Left);
    // 첫 줄(MD018 경고, 1줄)을 누르면 캐럿이 그 줄로
    let first = cx.read(|cx| p.read(cx).visible(cx))[0].clone();
    click_at(cx, &h, "md-problem-row-0", MouseButton::Left);
    assert_eq!(caret_line(cx), first.line, "누르면 그 줄로");
    assert_eq!(cx.read(|cx| p.read(cx).selected_rule()), Some(first.rule.clone()));
    // 다음 문제(Ctrl+F8)는 진단 자리로 가며 카드를 띄운다
    run_command(cx, &h, "go.problem_next");
    let e = editor(cx);
    wait_until(cx, "다음 문제 카드", |cx| cx.read(|cx| e.read(cx).is_diagnostic_card_pinned()));
}

/// 목차 찾기: 찾은 줄과 그 조상만, 지우면 접힘이 그대로 돌아온다.
#[gpui::test]
fn outline_search_filters_and_restores_folds(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# A\n## A1\n### 깊은곳\n## A2\n# B\n![고양이](cat.png)\n", 0..0);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    let o = outline(cx);
    wait_until(cx, "목차", |cx| {
        frame(cx, &h);
        cx.read(|cx| o.read(cx).visible_titles().contains(&"A1".to_string()))
    });
    // A 를 접는다(목차 묶음 0 다음 줄 1)
    click_at(cx, &h, "md-outline-fold-1", MouseButton::Left);
    let folded = cx.read(|cx| o.read(cx).visible_titles());
    assert!(!folded.contains(&"A1".to_string()), "{folded:?}");
    // 찾기 칸에 입력 → 접힌 안쪽의 일치 항목과 조상이 보인다
    let q = cx.read(|cx| o.read(cx).query_for_test());
    cx.update_window(h.window, |_, window, cx| q.update(cx, |s, cx| s.focus(window, cx))).unwrap();
    cx.simulate_input(h.window, "깊은");
    wait_until(cx, "찾기", |cx| {
        frame(cx, &h);
        cx.read(|cx| o.read(cx).found_count()) == Some(1)
    });
    assert_eq!(cx.read(|cx| o.read(cx).visible_titles()), vec!["@headings", "A", "A1", "깊은곳"]);
    // 없는 말 → 빈 상태
    cx.simulate_input(h.window, "없음");
    wait_until(cx, "찾은 것 없음", |cx| {
        frame(cx, &h);
        VisualTestContext::from_window(h.window, cx).debug_bounds("md-outline-no-match").is_some()
    });
    // 지우면 원래 접힘
    cx.update_window(h.window, |_, window, cx| q.update(cx, |s, cx| s.clean(window, cx))).unwrap();
    frame(cx, &h);
    frame(cx, &h);
    assert_eq!(cx.read(|cx| o.read(cx).visible_titles()), folded, "접힘 복원");
}

/// 목차 문맥 메뉴: 줄 종류별 묶음·흐림, 제목 수준 내리기(하위 함께, 실행 취소 한 번), 그림 주소, 절 삭제는 확인.
#[gpui::test]
fn outline_context_menu_by_row_kind(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# A\n## A1\n본문\n# B\n![고양이](img/cat.png)\n\n| 이름 | 값 |\n|---|---|\n| a | 1 |\n", 0..0);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    let o = outline(cx);
    wait_until(cx, "목차", |cx| {
        frame(cx, &h);
        cx.read(|cx| o.read(cx).visible_titles().len()) >= 7
    });
    let enabled = |cx: &mut TestAppContext, id: &str| cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).is_some_and(|s| s.is_enabled(cx)));
    // 제목 A(줄 1): 접기 가능, 올리기 불가(1단계), 내리기 가능
    click_at(cx, &h, "md-outline-row-1", MouseButton::Right);
    assert_eq!(cx.read(crate::outline_menu::target_group), Some(crate::outline_menu::HEADING_POPUP));
    assert!(enabled(cx, "outline.fold") && !enabled(cx, "outline.unfold"));
    assert!(!enabled(cx, "outline.promote") && enabled(cx, "outline.demote"));
    assert!(!enabled(cx, "outline.open_image") && !enabled(cx, "outline.edit_table"));
    // 메뉴가 떴다면 닫는다(Esc)
    press(cx, &h, "escape");
    run_command(cx, &h, "outline.demote");
    assert!(text(cx).starts_with("## A\n### A1\n"), "하위 함께 내림: {:?}", text(cx));
    // 그림 줄: 주소가 있고 그림 항목만 켜짐
    wait_until(cx, "다시 훑기", |cx| {
        frame(cx, &h);
        cx.read(|cx| o.read(cx).visible_titles().iter().any(|t| t == "고양이"))
    });
    let fig = cx.read(|cx| o.read(cx).visible_titles().iter().position(|t| t == "고양이")).unwrap();
    let sel: &'static str = Box::leak(format!("md-outline-row-{fig}").into_boxed_str());
    click_at(cx, &h, sel, MouseButton::Right);
    press(cx, &h, "escape");
    let t = cx.read(crate::outline_menu::target_for_test).unwrap();
    assert_eq!(t.image.as_deref(), Some("img/cat.png"));
    assert_eq!(cx.read(crate::outline_menu::target_group), Some(crate::outline_menu::FIGURE_POPUP));
    assert!(enabled(cx, "outline.copy_image_url") && !enabled(cx, "outline.delete_section"));
    // 묶음 머리 줄(0): 묶음 메뉴
    click_at(cx, &h, "md-outline-row-0", MouseButton::Right);
    press(cx, &h, "escape");
    assert_eq!(cx.read(crate::outline_menu::target_group), Some(crate::outline_menu::GROUP_POPUP));
    assert!(!enabled(cx, "outline.go"));
    // 제목 B 삭제는 확인 대화상자(Enter 처음 초점 = 취소 → 글 그대로)
    let b = cx.read(|cx| o.read(cx).visible_titles().iter().position(|t| t == "B")).unwrap();
    let sel: &'static str = Box::leak(format!("md-outline-row-{b}").into_boxed_str());
    click_at(cx, &h, sel, MouseButton::Right);
    press(cx, &h, "escape");
    let before = text(cx);
    run_command(cx, &h, "outline.delete_section");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "삭제 확인");
    close_dialog(cx, &h);
    assert_eq!(text(cx), before, "취소면 그대로");
}

/// 줄 바꿈(자동)이 켜진 긴 줄의 문제는 한 번만 목록에 나오고, 행을 누르면 고른다.
#[gpui::test]
fn wrapped_long_line_problem_is_listed_once_and_selectable(cx: &mut TestAppContext) {
    let h = start(cx);
    let long = "가나다라 마바사 ".repeat(120);
    let doc = format!("# 제목\n\n{long}\n\n둘째 문단 \n");
    set_text(cx, &h, &doc, 0..0);
    wait_until(cx, "진단", |cx| !diag_rules(cx).is_empty());
    let rules = diag_rules(cx);
    eprintln!("RULES {rules:?}");
    cx.update(|cx| lumi_shell::show_tool(cx, crate::problems_panel::PROBLEMS_TAB));
    let p = problems_panel(cx);
    wait_until(cx, "문제 목록", |cx| {
        frame(cx, &h);
        cx.read(|cx| p.read(cx).visible(cx).len()) >= 2
    });
    assert_eq!(rules.iter().filter(|(r, _)| r == "MD009").count(), 2, "끝 공백 문제는 줄마다 하나씩: {rules:?}");
    click_at(cx, &h, "md-problem-row-0", MouseButton::Left);
    let sel = cx.read(|cx| p.read(cx).selected_rule());
    assert!(sel.is_some(), "행을 누르면 고른다");
}

/// 문제 탭 찾기: 메시지·규칙·위치에서 낱말이 모두 든 문제만 보이고, 지우면 모두 돌아온다.
#[gpui::test]
fn problems_search_filters_rows(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, LINTY, 0..0);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::problems_panel::PROBLEMS_TAB));
    let p = problems_panel(cx);
    wait_until(cx, "문제 목록", |cx| {
        frame(cx, &h);
        cx.read(|cx| p.read(cx).visible(cx).len()) >= 2
    });
    let all = cx.read(|cx| p.read(cx).visible(cx).len());
    cx.update_window(h.window, |_, window, cx| p.update(cx, |p, cx| p.set_query_for_test("md018", window, cx))).unwrap();
    wait_until(cx, "찾기 거름", |cx| {
        frame(cx, &h);
        cx.read(|cx| p.read(cx).visible(cx).len()) == 1
    });
    assert_eq!(cx.read(|cx| p.read(cx).visible(cx)[0].rule.clone()), "MD018");
    cx.update_window(h.window, |_, window, cx| p.update(cx, |p, cx| p.set_query_for_test("", window, cx))).unwrap();
    wait_until(cx, "지우면 복원", |cx| {
        frame(cx, &h);
        cx.read(|cx| p.read(cx).visible(cx).len()) == all
    });
}

/// 문제가 상한(`lint_marks::MAX_ISSUES`)을 넘는 문서: 편집기에는 상한만큼만 걸리고(글자마다 진단 전체를 옮기지 않게), 문제 창이
/// 「더 있다」고 알린다. 상한 아래 문서에는 안내 줄이 없다.
#[gpui::test]
fn problems_are_capped_and_the_panel_says_so(cx: &mut TestAppContext) {
    use crate::lint_marks::MAX_ISSUES;
    let h = start(cx);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::problems_panel::PROBLEMS_TAB));
    let capped = |cx: &mut TestAppContext| gpui::VisualTestContext::from_window(h.window, cx).debug_bounds("md-problems-capped").is_some();
    // 줄 끝 공백(MD009)이 상한보다 많은 문서
    let mut body = String::from("# 제목\n\n");
    for i in 0..MAX_ISSUES + 500 {
        body.push_str(&format!("줄 {i} \n"));
    }
    set_text(cx, &h, &body, 0..0);
    let e = editor(cx);
    wait_until(cx, "상한만큼 걸린 문제", |cx| {
        frame(cx, &h);
        cx.read(|cx| e.read(cx).diagnostics().map_or(0, |d| d.len())) == MAX_ISSUES
    });
    wait_until(cx, "안내 줄", |cx| {
        frame(cx, &h);
        capped(cx)
    });
    // 문제가 적은 문서로 바꾸면 안내 줄이 사라진다
    set_text(cx, &h, "# 제목\n\n줄 \n", 0..0);
    wait_until(cx, "안내 줄 없음", |cx| {
        frame(cx, &h);
        !capped(cx) && cx.read(|cx| e.read(cx).diagnostics().map_or(0, |d| d.len())) < MAX_ISSUES
    });
}

/// 단건 교정(2026-11-12 사용자 요청 「문제에서 단건 교정도 넣어 줘」): 줄의 렌치를 누르면 **그 문제 하나만** 고쳐지고(다른 줄의 같은
/// 문제는 그대로), 실행 취소 한 번으로 돌아온다. 도구 줄 「선택 교정」은 고른 문제를 고친다.
#[gpui::test]
fn problems_panel_fixes_one_problem(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::problems_panel::PROBLEMS_TAB));
    // 줄 끝 공백(MD009)이 두 줄에
    let body = "# 제목\n\n첫 줄 \n\n둘째 줄 \n";
    set_text(cx, &h, body, 0..0);
    let e = editor(cx);
    wait_until(cx, "문제 둘", |cx| {
        frame(cx, &h);
        cx.read(|cx| e.read(cx).diagnostics().map_or(0, |d| d.len())) == 2
    });
    let click = |cx: &mut TestAppContext, selector: &'static str| {
        frame(cx, &h);
        let b = gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(selector).unwrap_or_else(|| panic!("화면에 없다: {selector}"));
        let mut v = gpui::VisualTestContext::from_window(h.window, cx);
        v.simulate_mouse_move(b.center(), None, gpui::Modifiers::none());
        v.simulate_mouse_down(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
        v.simulate_mouse_up(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
        cx.run_until_parked();
        frame(cx, &h);
    };
    // 고른 것이 없으면 「선택 교정」을 눌러도 아무 일도 없다
    click(cx, "md-problems-fix-one");
    assert_eq!(text(cx), body, "고른 문제가 없으면 그대로");
    // 첫 문제를 고르고 「선택 교정」: 첫 줄만 고쳐진다
    let panel = cx.read(|cx| cx.try_global::<crate::problems_panel::ProblemsHandle>().and_then(|p| p.0.upgrade())).expect("문제 창");
    cx.update(|cx| panel.update(cx, |p, cx| p.select_for_test(0, cx)));
    click(cx, "md-problems-fix-one");
    assert_eq!(text(cx), "# 제목\n\n첫 줄\n\n둘째 줄 \n", "고른 문제 하나만 교정");
    run_command(cx, &h, "edit.undo");
    assert_eq!(text(cx), body, "실행 취소 한 번");
}
