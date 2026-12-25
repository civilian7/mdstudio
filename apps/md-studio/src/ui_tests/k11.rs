//! 11차 감사 보강: 문서 안 찾기 와일드카드·정규식·하나 바꾸기(원본 FindInDocFrame·SourceFind), 「문서를 여는 중…」(원본 BusyForm),
//! 암호 HWPX 들여오기(원본 PasswordForm), MCP 앱 도구 확인 창·app.quit 막기(McpToolsApp), 탭 메뉴(SavableTab·DocWindow),
//! 미리보기 표 도구·끌어오기 문구(preview_more).

use super::*;
use gpui::{Modifiers, MouseButton, VisualTestContext};
use gpui_kit::component::WindowExt as _;

fn find_panel(cx: &mut TestAppContext) -> Entity<crate::find_panel::FindPanel> {
    cx.read(|cx| cx.try_global::<crate::find_panel::FindHandle>().and_then(|h| h.0.upgrade())).expect("찾기 도구 창")
}

fn click(cx: &mut TestAppContext, h: &Harness, selector: &'static str) {
    frame(cx, h);
    let at = {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} 이 보이지 않는다")).center()
    };
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_click(at, Modifiers::none());
    vcx.run_until_parked();
    frame(cx, h);
}

/// 원본 FindInDocFrame 의 세 갈래(그대로·와일드카드·정규식): `*`=`.*`, `?`=`.?`(0개 또는 1개), 그 밖 글자는 와일드카드에서 글자 그대로.
#[gpui::test]
fn document_find_modes_plain_wildcard_and_regex(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = "보고서 제안서\nfile1.txt file22.txt\n(a+b) [x]\n";
    set_text(cx, &h, body, 0..0);
    let panel = find_panel(cx);
    let run = |cx: &mut TestAppContext, q: &'static str, wildcard: bool, regex: bool| -> Vec<(usize, String)> {
        cx.update_window(h.window, |_, window, cx| panel.update(cx, |p, cx| p.run_document_for_test(q, wildcard, regex, window, cx))).unwrap();
        cx.read(|cx| panel.read(cx).document_hits_for_test(body))
    };
    assert_eq!(run(cx, "제*서", true, false), [(0, "제안서".to_string())], "* = 아무 글자 여럿(한 줄 안)");
    assert_eq!(run(cx, "file?.txt", true, false), [(1, "file1.txt".to_string())], "? = 한 글자 또는 없음 — file22.txt 는 아니다");
    assert_eq!(run(cx, "(a+b)", true, false), [(2, "(a+b)".to_string())], "와일드카드에서 + ( ) 는 글자");
    assert_eq!(run(cx, "[x]", true, false), [(2, "[x]".to_string())], "[ ] 도 글자(원본 엔진은 풀지 않아 정규식 뜻이 샜다)");
    assert_eq!(run(cx, "(a+b)", false, false), [(2, "(a+b)".to_string())], "그대로");
    assert!(run(cx, "(a+b)", false, true).is_empty(), "정규식이면 a+b 는 「a 여럿 + b」 — 없다");
    assert_eq!(run(cx, r"file\d{2}", false, true), [(1, "file22".to_string())]);
    run(cx, "[x", false, true);
    assert!(matches!(cx.read(|cx| panel.read(cx).state_for_test().0), crate::find_panel::RunState::Failed(_)), "틀린 정규식은 까닭을 알린다");
    // 단추: 정규식·와일드카드는 서로 배타(원본 ModeChanged)
    cx.update(|cx| lumi_shell::show_tool(cx, crate::find_panel::FIND_TAB));
    run(cx, "x", false, false);
    click(cx, &h, "md-find-wildcard");
    assert_eq!(cx.read(|cx| panel.read(cx).mode_flags_for_test()), (true, false));
    click(cx, &h, "md-find-regex");
    assert_eq!(cx.read(|cx| panel.read(cx).mode_flags_for_test()), (false, true), "정규식을 켜면 와일드카드가 꺼진다");
    click(cx, &h, "md-find-wildcard");
    assert_eq!(cx.read(|cx| panel.read(cx).mode_flags_for_test()), (true, false), "와일드카드를 켜면 정규식이 꺼진다");
}

/// 하나 바꾸기(원본 MdSourceReplace AAll=False): 고른 글의 머리부터 다음 일치 하나, 끝이면 처음으로 돌고, 편집 한 번씩.
#[gpui::test]
fn document_replace_one_steps_and_wraps(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "a1 a2 a3", 3..3);
    let panel = find_panel(cx);
    cx.update_window(h.window, |_, window, cx| panel.update(cx, |p, cx| p.run_document_for_test("a?", true, false, window, cx))).unwrap();
    let one = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, cx| panel.update(cx, |p, cx| p.replace_one_for_test("X", window, cx))).unwrap();
    assert_eq!(one(cx), 1);
    assert_eq!(text(cx), "a1 X a3", "캐럿(3) 뒤 첫 일치 a2");
    assert_eq!(one(cx), 1);
    assert_eq!(text(cx), "a1 X X");
    assert_eq!(one(cx), 1);
    assert_eq!(text(cx), "X X X", "끝에 닿으면 처음부터");
    assert_eq!(one(cx), 0, "더 없으면 0");
    assert_eq!(cx.read(|cx| panel.read(cx).document_hits_for_test("X X X")).len(), 0, "바꾼 뒤 결과 목록을 다시 찾는다");
    focus_editor(cx, &h);
    run_command(cx, &h, "edit.undo");
    assert_eq!(text(cx), "a1 X X", "하나 바꾸기 = 실행 취소 한 번");
}

/// 원본 BusyForm: 읽기가 문턱(원본 ≈0.33초)을 넘으면 탭 영역 위에 「문서를 여는 중…」, 다 읽으면 내리고 탭을 연다.
/// 그 사이 들어온 열기는 차례대로 뒤에 붙는다. 빠른 열기는 표식 없이 곧바로(동기) 끝난다.
#[gpui::test]
fn slow_open_shows_opening_strip_then_tab(cx: &mut TestAppContext) {
    let h = start(cx);
    let work = h.work();
    let (slow, next) = (work.join("느린.md"), work.join("다음.md"));
    std::fs::write(&slow, "# 느린 문서\n").unwrap();
    std::fs::write(&next, "# 다음 문서\n").unwrap();
    let a = area(cx);
    let before = tab_count(cx);
    // 빠른 열기: 곧바로 탭(표식 없음)
    {
        let p = next.clone();
        cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    }
    assert_eq!(tab_count(cx), before + 1);
    assert!(cx.read(|cx| a.read(cx).opening_name().is_none()));
    run_command(cx, &h, "file.close");
    let before = tab_count(cx);
    // 느린 열기
    crate::area::BUSY_AFTER_FOR_TEST.with(|c| c.set(80));
    crate::area::READ_DELAY_FOR_TEST.with(|c| c.set(600));
    {
        let p = slow.clone();
        cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    }
    crate::area::READ_DELAY_FOR_TEST.with(|c| c.set(0));
    assert_eq!(tab_count(cx), before, "아직 탭이 없다");
    assert_eq!(cx.read(|cx| a.read(cx).opening_name().map(str::to_string)), Some("느린.md".to_string()));
    frame(cx, &h);
    assert!(VisualTestContext::from_window(h.window, cx).debug_bounds("md-opening").is_some(), "여는 중 띠가 보인다");
    // 그 사이 들어온 열기는 뒤에 줄을 선다
    {
        let p = next.clone();
        cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    }
    assert_eq!(tab_count(cx), before);
    wait_until(cx, "느린 열기 끝", |cx| cx.read(|cx| a.read(cx).opening_name().is_none()) && tab_count(cx) == before + 2);
    crate::area::BUSY_AFTER_FOR_TEST.with(|c| c.set(10_000));
    frame(cx, &h);
    assert!(VisualTestContext::from_window(h.window, cx).debug_bounds("md-opening").is_none(), "다 열면 띠를 내린다");
    let titles: Vec<String> = cx.read(|cx| a.read(cx).tabs().iter().map(|t| t.read(cx).title()).collect());
    let (i_slow, i_next) = (titles.iter().position(|t| t.contains("느린")).unwrap(), titles.iter().position(|t| t.contains("다음")).unwrap());
    assert!(i_slow < i_next, "차례 유지: {titles:?}");
    assert!(text(cx).contains("다음 문서"), "마지막에 연 문서가 지금 탭");
}

fn plain_hwpx(body: &str) -> Vec<u8> {
    // 우리 내보내기가 짓는 HWPX(한글이 읽는 꼴)
    md_studio_export::hwpx::render(&format!("# 제목\n\n{body}\n"), "t").unwrap().bytes
}

/// 원본 PasswordForm(kordoc 암호 갈래): 암호 HWPX 도 PDF 처럼 암호를 묻고, 틀리면 다시 묻고, 맞으면 .md 를 쓴다.
#[gpui::test]
fn locked_hwpx_import_asks_for_the_password(cx: &mut TestAppContext) {
    let h = start(cx);
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("잠긴.md");
    let bytes = md_studio_export::doc_crypt::hwpx_encrypt(&plain_hwpx("잠긴 한글 본문"), "1234", &["Contents/header.xml", "Contents/section0.xml"], 1000).unwrap();
    {
        let (b, t) = (bytes.clone(), target.clone());
        cx.update_window(h.window, move |_, window, cx| crate::hwp_import::convert(b, t, String::new(), window, cx)).unwrap();
    }
    wait_until(cx, "암호 창", |cx| cx.read(|cx| cx.has_global::<crate::hwp_import::PasswordInput>()));
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    let enter = |cx: &mut TestAppContext, pw: &'static str| {
        let (input, go) = cx.read(|cx| {
            let g = cx.global::<crate::hwp_import::PasswordInput>();
            (g.0.clone(), g.1.clone())
        });
        cx.update_window(h.window, |_, window, cx| {
            input.update(cx, |s, cx| s.set_value(pw, window, cx));
            if go(window, cx) {
                window.close_dialog(cx);
            }
        })
        .unwrap();
        cx.update(|cx| cx.remove_global::<crate::hwp_import::PasswordInput>());
    };
    enter(cx, "0000");
    wait_until(cx, "다시 묻는 암호 창", |cx| cx.read(|cx| cx.has_global::<crate::hwp_import::PasswordInput>()));
    assert!(!target.exists());
    enter(cx, "1234");
    wait_until(cx, "들여온 파일", |_| target.exists());
    let md = std::fs::read_to_string(&target).unwrap();
    assert!(md.contains("잠긴 한글 본문"), "{md}");
}

fn mcp_call(cx: &mut TestAppContext, h: &Harness, tool: &str, args: serde_json::Value) -> tokio::sync::oneshot::Receiver<Result<serde_json::Value, String>> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let tool = tool.to_string();
    cx.update_window(h.window, move |_, window, cx| crate::ext::mcp_tools_app::handle(tool, args, tx, window, cx)).unwrap();
    settle(cx, h);
    rx
}

/// McpToolsApp: 쓰기·실행 도구는 확인 창 — Enter 로 허락되지 않고(처음 초점 [거절]), Esc = 거절. 허락해도 app.quit 은 거절,
/// 목록(list_commands)에도 없다. 읽기 도구는 묻지 않는다.
#[gpui::test]
fn mcp_app_tools_confirm_and_never_quit(cx: &mut TestAppContext) {
    let h = start(cx);
    let mut rx = mcp_call(cx, &h, "run_command", serde_json::json!({ "command": "app.quit" }));
    assert!(dialog_open(cx, &h), "실행 도구는 확인 창");
    assert!(cx.read(|cx| cx.has_global::<crate::ext::mcp_tools_app::ConfirmForTest>()));
    // 거절 = 거절 답, 또는 답 없이 닫힌 통로(서버가 「declined or timed out」으로 돌려준다, mcp_ui APP_TIMEOUT 갈래)
    let refused = |r: Result<Result<serde_json::Value, String>, tokio::sync::oneshot::error::TryRecvError>| match r {
        Ok(Err(e)) => e == "the user declined",
        Err(tokio::sync::oneshot::error::TryRecvError::Closed) => true,
        _ => false,
    };
    // 처음 초점이 대화상자 안([거절]) — 예전에는 `Button::track_focus` 가 단추 자신의 초점 핸들에 밀려 초점이 아무 데도 없었고
    // Esc·F1 이 닿지 않았다(11차 감사에서 찾아 `with_focus_handle` 로 고침)
    let stack: Vec<String> = cx.update_window(h.window, |_, window, _| window.context_stack()).unwrap().iter().map(|c| format!("{c:?}")).collect();
    assert!(stack.iter().any(|c| c.contains("HelpMcp")), "{stack:?}");
    press(cx, &h, "enter");
    settle(cx, &h);
    match rx.try_recv() {
        Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {
            assert!(dialog_open(cx, &h), "Enter 로 허락되지 않는다");
            let stack: Vec<String> = cx.update_window(h.window, |_, window, _| window.context_stack()).unwrap().iter().map(|c| format!("{c:?}")).collect();
            let got = press(cx, &h, "escape");
            settle(cx, &h);
            let r = rx.try_recv();
            assert!(refused(r.clone()), "Esc = 거절: {r:?} · 열림 {} · 문맥 {stack:?} · 액션 {got:?}", dialog_open(cx, &h));
        }
        r => assert!(refused(r.clone()), "Enter 는 처음 초점 [거절]만 누를 수 있다: {r:?}"),
    }
    assert!(!dialog_open(cx, &h));
    // 허락해도 끝내기는 하지 않는다
    let mut rx = mcp_call(cx, &h, "run_command", serde_json::json!({ "command": "app.quit" }));
    let submit = cx.read(|cx| cx.global::<crate::ext::mcp_tools_app::ConfirmForTest>().0.clone());
    cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
    settle(cx, &h);
    assert!(rx.try_recv().ok().is_some_and(|r| r.is_err_and(|e| e.contains("not available over MCP"))), "끝내기는 막혀 있다");
    assert!(cx.update_window(h.window, |_, _, _| ()).is_ok(), "창이 살아 있다");
    // 읽기는 묻지 않고, 목록에 app.quit 이 없다
    let mut rx = mcp_call(cx, &h, "list_commands", serde_json::json!({}));
    assert!(!dialog_open(cx, &h));
    let list = rx.try_recv().unwrap().unwrap();
    let names: Vec<&str> = list["commands"].as_array().unwrap().iter().filter_map(|c| c["name"].as_str()).collect();
    assert!(names.len() > 20 && names.contains(&"file.new"), "{names:?}");
    assert!(!names.contains(&"app.quit"));
    // 저장 안 한 문서 닫기는 허락해도 거절
    set_text(cx, &h, "고친 글", 0..0);
    let mut rx = mcp_call(cx, &h, "close_document", serde_json::json!({}));
    let submit = cx.read(|cx| cx.global::<crate::ext::mcp_tools_app::ConfirmForTest>().0.clone());
    cx.update_window(h.window, |_, window, cx| submit.run(window, cx)).unwrap();
    settle(cx, &h);
    let r = rx.try_recv().unwrap();
    assert!(r.as_ref().is_err_and(|e| e.contains("unsaved")), "{r:?}");
    assert!(tab_count(cx) >= 1);
}

/// 탭 문맥 메뉴(SavableTab·DocWindow): 고정 탭은 여러 탭 닫기에서 빠지고, 오른쪽 탭 닫기·저장한 탭 닫기·경로 복사·없는 최근 파일 빼기.
#[gpui::test]
fn tab_menu_close_many_pin_copy_and_recent(cx: &mut TestAppContext) {
    let h = start(cx);
    let shape = popup_shape(cx, "md_tabs");
    assert!(shape.len() >= 8, "{shape:?}");
    let a = area(cx);
    let select = |cx: &mut TestAppContext, ix: usize| cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.select(ix, window, cx))).unwrap();
    run_command(cx, &h, "file.new");
    run_command(cx, &h, "file.new");
    assert_eq!(tab_count(cx), 3);
    select(cx, 1);
    run_command(cx, &h, "tabs.pin");
    select(cx, 0);
    run_command(cx, &h, "tabs.close_others");
    assert_eq!(tab_count(cx), 2, "고정 탭은 남는다");
    select(cx, 0);
    run_command(cx, &h, "tabs.close_all");
    assert_eq!(tab_count(cx), 1, "모두 닫기도 고정 탭은 남긴다");
    assert!(cx.read(|cx| active_tab_pinned(cx)));
    run_command(cx, &h, "tabs.pin");
    assert!(!cx.read(|cx| active_tab_pinned(cx)), "고정 풀기");
    // 오른쪽 탭 닫기
    run_command(cx, &h, "file.new");
    run_command(cx, &h, "file.new");
    let n = tab_count(cx);
    select(cx, n - 3);
    run_command(cx, &h, "tabs.close_right");
    assert_eq!(tab_count(cx), n - 2);
    // 저장한 탭 닫기: 고친 탭은 남는다
    run_command(cx, &h, "file.new");
    set_text(cx, &h, "고침", 0..0);
    run_command(cx, &h, "tabs.close_saved");
    assert_eq!(tab_count(cx), 1);
    assert!(tab_dirty(cx));
    // 경로 복사
    let path = save_to(cx, &h, "경로.md", "# 경로\n");
    run_command(cx, &h, "tabs.copy_path");
    assert_eq!(cx.read_from_clipboard().and_then(|c| c.text()), Some(path.display().to_string()));
    // 없어진 최근 파일은 누르면 목록에서 빠진다
    let gone = h.work().join("없음.md").display().to_string();
    {
        let g = gone.clone();
        cx.update(|cx| lumi_shell::update_app_prefs::<Prefs>(cx, move |p| p.files.recent = vec![g.clone()]));
    }
    let tabs_before = tab_count(cx);
    run_command(cx, &h, "file.recent_0");
    assert_eq!(tab_count(cx), tabs_before);
    assert!(cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).is_some_and(|p| !p.files.recent.contains(&gone))));
}

/// 고정 탭의 핀 단추(설명서 24-tabs-windows「한 번 더 선택하면 고정이 풀립니다」·doc_tabs `on_unpin`): 누르면 고정이 풀린다.
/// 전에는 편집 그룹 탭 줄이 `on_unpin` 을 걸지 않아 눌러도 아무 일이 없었다.
#[gpui::test]
fn pinned_tab_pin_button_unpins(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "file.new");
    run_command(cx, &h, "tabs.pin");
    assert!(cx.read(|cx| active_tab_pinned(cx)));
    frame(cx, &h);
    let at = {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        (0..4).find_map(|ix| vcx.debug_bounds(Box::leak(format!("md-tabs-pin-{ix}").into_boxed_str()))).expect("고정 탭의 핀 단추").center()
    };
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_click(at, Modifiers::none());
    vcx.run_until_parked();
    frame(cx, &h);
    assert!(!cx.read(|cx| active_tab_pinned(cx)), "핀 단추로 고정이 풀린다");
    assert_eq!(tab_count(cx), 2, "탭은 닫히지 않는다");
}

fn active_tab_pinned(cx: &gpui::App) -> bool {
    crate::area::docs_state(cx).active_pinned
}

/// 미리보기 표 아래 도구 「정렬」(preview_more::table_tools → Preview::sort_table): 원문 행을 정렬(편집 한 번), 이미 정렬이면 그대로,
/// 미리보기가 따라오기 전(원문과 다름)이면 고치지 않는다. 끌어오기 못 한 까닭 문구는 이름을 담는다.
#[gpui::test]
fn preview_table_sort_and_embed_problem_texts(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "| 이름 | 값 |\n| --- | --- |\n| 나 | 2 |\n| 가 | 1 |\n";
    set_text(cx, &h, src, 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    // 미리보기 갱신(디바운스 뒤 refresh)을 곧바로 돌린다
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    assert_eq!(cx.read(|cx| preview.read(cx).shown_for_test().to_string()), src, "미리보기가 원문을 따라왔다");
    let sort = |cx: &mut TestAppContext, desc: bool| cx.update_window(h.window, |_, window, cx| preview.update(cx, |p, cx| p.sort_table(0, 0, desc, window, cx))).unwrap();
    sort(cx, false);
    let sorted = text(cx);
    assert!(sorted != src && sorted.find('가').unwrap() < sorted.find('나').unwrap(), "{sorted}");
    focus_editor(cx, &h);
    run_command(cx, &h, "edit.undo");
    assert_eq!(text(cx), src, "정렬 = 실행 취소 한 번");
    // 미리보기가 아직 옛 글이면 고치지 않는다
    set_text(cx, &h, &format!("{src}끝\n"), 0..0);
    let stale = text(cx);
    if cx.read(|cx| preview.read(cx).shown_for_test() != stale) {
        sort(cx, false);
        assert_eq!(text(cx), stale);
    }
    use md_studio_preview::embed::Problem;
    for p in [
        Problem::Outside("밖.md".into()),
        Problem::NotFound("없는.md".into()),
        Problem::NoAnchor("앵커.md".into()),
        Problem::Cycle("돌기.md".into()),
        Problem::TooDeep("깊음.md".into()),
    ] {
        let s = crate::preview_more::problem_text(&p);
        let name = match &p {
            Problem::Outside(n) | Problem::NotFound(n) | Problem::NoAnchor(n) | Problem::Cycle(n) | Problem::TooDeep(n) => n.clone(),
            _ => unreachable!(),
        };
        assert!(s.contains(&name) && !s.starts_with("prv"), "{p:?} → {s}");
    }
    for p in [Problem::NoFolder, Problem::TooMany] {
        let s = crate::preview_more::problem_text(&p);
        assert!(!s.is_empty() && !s.starts_with("prv"), "{s}");
    }
    let _ = (MouseButton::Left, h);
}

fn tab_text_of(cx: &mut TestAppContext, path: &std::path::Path) -> String {
    let a = area(cx);
    cx.read(|cx| {
        let tab = a.read(cx).tabs().iter().find(|t| t.read(cx).path() == Some(path)).cloned().expect("그 파일의 탭");
        tab.read(cx).editor().read(cx).text().to_string()
    })
}

/// 파일에서 바꾸기(docs/94 속도 1·안정성 L4): 열려 있지 않은 파일은 **탭을 열지 않고** 디스크에 바로 쓴다(BOM·줄 끝 그대로),
/// 열린 탭은 편집기 편집으로(저장하지 않는다 · 실행 취소 한 번), 읽기 전용 탭은 건너뛰고 그 수를 알린다.
/// 미리 보기 창은 디스크에 바로 쓰는 파일이 있으면 실행 취소가 안 된다고 알린다.
#[gpui::test]
fn replace_in_files_writes_closed_files_to_disk_and_edits_open_tabs(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    let (closed, closed_bom) = (w.join("닫힌.md"), w.join("닫힌-bom.md"));
    std::fs::write(&closed, "old 닫힌\nold 둘째 줄\n").unwrap();
    std::fs::write(&closed_bom, "\u{FEFF}# 제목\r\nold 한글 old\r\n").unwrap();
    let open = save_to(cx, &h, "열린.md", "old 열린\n");
    let locked = save_to(cx, &h, "읽기전용.md", "old 잠금\n");
    run_command(cx, &h, "view.read_only");
    let tabs_before = tab_count(cx);
    let file = |p: &std::path::Path| (p.to_path_buf(), p.file_name().unwrap().to_string_lossy().into_owned());
    let spec = crate::find_replace::Spec {
        pattern: "old".into(),
        with: "new".into(),
        case: true,
        word: false,
        mode: md_studio_nav::replace::SearchMode::Plain,
        query: Default::default(),
        files: vec![file(&closed), file(&closed_bom), file(&open), file(&locked)],
    };
    cx.update_window(h.window, |_, window, cx| crate::find_replace::open(spec, window, cx)).unwrap();
    // 파일 읽기·계획은 배경에서 — 끝나면 창이 뜬다
    wait_until(cx, "바꾸기 미리 보기", |cx| cx.read(|cx| crate::find_replace::preview_for_test(cx).is_some()));
    frame(cx, &h);
    assert!(dialog_open(cx, &h));
    // 파일 넷(머리 줄) + 바뀌는 줄 다섯 × (전·후) = 14줄, 열린 탭 둘 · 디스크 둘 · 뺀 파일 없음
    assert_eq!(cx.read(|cx| crate::find_replace::preview_for_test(cx)), Some((14, 2, 2, 0)));
    {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        assert!(vcx.debug_bounds("md-replace-disk-note").is_some(), "디스크에 바로 쓴다는 알림이 보인다");
        assert!(vcx.debug_bounds("md-replace-list").is_some());
    }
    // 닫힌 파일의 둘째 줄은 끈다
    cx.update(|cx| crate::find_replace::uncheck_for_test(0, 1, cx));
    cx.update_window(h.window, |_, window, cx| crate::find_replace::submit_for_test(window, cx)).unwrap();
    wait_until(cx, "바꾸기 결과", |cx| cx.read(|cx| crate::find_replace::report_for_test(cx).is_some()));
    settle(cx, &h);
    // (열린 탭 1, 디스크 2, 바꾼 곳 1 + 2 + 1, 건너뛴 파일 1 = 읽기 전용 탭)
    assert_eq!(cx.read(|cx| crate::find_replace::report_for_test(cx)), Some((1, 2, 4, 1)));
    assert_eq!(tab_count(cx), tabs_before, "열려 있지 않은 파일을 탭으로 열지 않는다");
    assert_eq!(std::fs::read_to_string(&closed).unwrap(), "new 닫힌\nold 둘째 줄\n", "끈 줄은 그대로");
    assert_eq!(std::fs::read_to_string(&closed_bom).unwrap(), "\u{FEFF}# 제목\r\nnew 한글 new\r\n", "BOM·CRLF 그대로");
    // 열린 탭: 편집기만 바뀌고 디스크는 그대로(저장은 사람이 한다)
    assert_eq!(tab_text_of(cx, &open), "new 열린\n");
    assert_eq!(std::fs::read_to_string(&open).unwrap(), "old 열린\n");
    // 읽기 전용 탭은 그대로
    assert_eq!(tab_text_of(cx, &locked), "old 잠금\n");
    assert_eq!(std::fs::read_to_string(&locked).unwrap(), "old 잠금\n");
}

fn replace_spec(files: Vec<std::path::PathBuf>) -> crate::find_replace::Spec {
    crate::find_replace::Spec {
        pattern: "old".into(),
        with: "new".into(),
        case: true,
        word: false,
        mode: md_studio_nav::replace::SearchMode::Plain,
        query: Default::default(),
        files: files.into_iter().map(|p| (p.clone(), p.file_name().unwrap().to_string_lossy().into_owned())).collect(),
    }
}

/// 재점검 4(2026-11-15): 찾기 결과의 경로는 뿌리를 풀어 낸 **실제 경로**이고 탭 경로는 연 그대로다(이 PC 는 `E:\works` 로 열지만
/// 폴더는 `E:\Works`). 표기가 달라도 같은 탭으로 보아야 한다 — 예전에는 글자 그대로 견주어 탭을 못 찾았고, 저장 안 한 편집을
/// 무시한 채 열린 문서 밑의 파일을 디스크에 썼다.
#[cfg(windows)]
#[gpui::test]
fn replace_finds_the_open_tab_under_another_spelling_of_its_path(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    std::fs::write(w.join("Spelling.md"), "old 디스크\n").unwrap();
    // 탭은 대문자 표기로 연다
    let shouted = w.join("SPELLING.MD");
    open_paths(cx, &h, vec![shouted.clone()]);
    wait_until(cx, "탭 열림", |cx| {
        let a = area(cx);
        cx.read(|cx| a.read(cx).active_tab().is_some_and(|t| t.read(cx).path().is_some_and(|p| p.file_name() == shouted.file_name())))
    });
    frame(cx, &h);
    // 저장 안 한 편집
    set_text(cx, &h, "old 편집 중\nold 둘째\n", 0..0);
    // 찾기 결과의 표기: 풀어 낸 실제 경로(`\\?\` 는 뗀다 — dunce)
    let canon = std::fs::canonicalize(&w).unwrap().join("Spelling.md");
    let found = std::path::PathBuf::from(canon.to_string_lossy().trim_start_matches(r"\\?\").to_string());
    assert_ne!(found, shouted, "두 표기는 글자로는 다르다");
    cx.update_window(h.window, |_, window, cx| crate::find_replace::open(replace_spec(vec![found.clone()]), window, cx)).unwrap();
    wait_until(cx, "바꾸기 미리 보기", |cx| cx.read(|cx| crate::find_replace::preview_for_test(cx).is_some()));
    // 탭의 지금 글(두 줄)로 미리 본다 — 열린 탭 하나, 디스크 파일 없음
    assert_eq!(cx.read(|cx| crate::find_replace::preview_for_test(cx)), Some((5, 1, 0, 0)));
    cx.update_window(h.window, |_, window, cx| crate::find_replace::submit_for_test(window, cx)).unwrap();
    wait_until(cx, "바꾸기 결과", |cx| cx.read(|cx| crate::find_replace::report_for_test(cx).is_some()));
    settle(cx, &h);
    assert_eq!(cx.read(|cx| crate::find_replace::report_for_test(cx)), Some((1, 0, 2, 0)));
    assert_eq!(text(cx), "new 편집 중\nnew 둘째\n");
    assert_eq!(std::fs::read_to_string(&found).unwrap(), "old 디스크\n", "열린 문서 밑의 파일은 건드리지 않는다");
}

/// 재점검 4(2026-11-15): 미리 본 뒤 탭의 글이 바뀌면(줄이 밀린다) 그 탭은 바꾸지 않고 건너뛴 수에 넣는다 — 예전에는 지금 글에
/// 미리 본 줄 번호를 그대로 써서, 체크를 끈 줄이 바뀌었다.
#[gpui::test]
fn replace_skips_tabs_edited_after_the_preview(cx: &mut TestAppContext) {
    let h = start(cx);
    let open = save_to(cx, &h, "고친.md", "old 1\nold 2\nold 3\n");
    cx.update_window(h.window, |_, window, cx| crate::find_replace::open(replace_spec(vec![open.clone()]), window, cx)).unwrap();
    wait_until(cx, "바꾸기 미리 보기", |cx| cx.read(|cx| crate::find_replace::preview_for_test(cx).is_some()));
    assert_eq!(cx.read(|cx| crate::find_replace::preview_for_test(cx)), Some((7, 1, 0, 0)));
    // 둘째 줄은 끈다
    cx.update(|cx| crate::find_replace::uncheck_for_test(0, 1, cx));
    // 미리 본 뒤 맨 위에 한 줄이 들어간다(창은 모달이 아니다 — 스크립트·MCP·다른 창이 고칠 수 있다)
    set_text(cx, &h, "새 줄\nold 1\nold 2\nold 3\n", 0..0);
    cx.update_window(h.window, |_, window, cx| crate::find_replace::submit_for_test(window, cx)).unwrap();
    wait_until(cx, "바꾸기 결과", |cx| cx.read(|cx| crate::find_replace::report_for_test(cx).is_some()));
    settle(cx, &h);
    assert_eq!(text(cx), "새 줄\nold 1\nold 2\nold 3\n", "미리 본 글이 아니면 바꾸지 않는다");
    // (열린 탭 0, 디스크 0, 바꾼 곳 0, 건너뛴 파일 1)
    assert_eq!(cx.read(|cx| crate::find_replace::report_for_test(cx)), Some((0, 0, 0, 1)));
}

// ── docs/94 「문서 열기」 결함 보강(2026-11-15) ───────────────────────────────────────────────────

fn open_paths(cx: &mut TestAppContext, h: &Harness, paths: Vec<std::path::PathBuf>) {
    let a = area(cx);
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(paths, window, cx))).unwrap();
}

/// M7: 늦은 열기는 「여는 중」 띠의 × 로 그만둘 수 있고, 줄을 서 있던 다음 문서로 넘어간다. 그만둔 문서는 뒤늦게 열리지 않는다.
#[gpui::test]
fn slow_open_can_be_cancelled_and_the_queue_moves_on(cx: &mut TestAppContext) {
    let h = start(cx);
    let work = h.work();
    let (slow, next) = (work.join("끊긴.md"), work.join("다음.md"));
    std::fs::write(&slow, "# 끊긴 드라이브의 문서\n").unwrap();
    std::fs::write(&next, "# 다음 문서\n").unwrap();
    let a = area(cx);
    let before = tab_count(cx);
    crate::area::BUSY_AFTER_FOR_TEST.with(|c| c.set(80));
    crate::area::READ_DELAY_FOR_TEST.with(|c| c.set(1500));
    open_paths(cx, &h, vec![slow.clone()]);
    crate::area::READ_DELAY_FOR_TEST.with(|c| c.set(0));
    assert_eq!(cx.read(|cx| a.read(cx).opening_name().map(str::to_string)), Some("끊긴.md".to_string()));
    // 그 사이 들어온 열기는 뒤에 줄을 선다
    open_paths(cx, &h, vec![next.clone()]);
    assert_eq!(tab_count(cx), before);
    // 뒷일도 줄이 빌 때까지 기다린다
    let settled = std::rc::Rc::new(std::cell::Cell::new(false));
    let set = settled.clone();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.when_opened(Box::new(move |_, _, _| set.set(true)), window, cx))).unwrap();
    assert!(!settled.get(), "늦은 열기가 끝나기 전에는 부르지 않는다");
    // 취소
    click(cx, &h, "md-opening-cancel");
    crate::area::BUSY_AFTER_FOR_TEST.with(|c| c.set(10_000));
    wait_until(cx, "다음 문서", |cx| tab_count(cx) == before + 1);
    assert!(cx.read(|cx| a.read(cx).opening_name().is_none()), "띠를 내린다");
    assert!(settled.get(), "줄이 비었으니 뒷일을 부른다");
    assert!(tab_title(cx).contains("다음"));
    // 그만둔 문서는 읽기가 끝나도 열리지 않는다
    std::thread::sleep(std::time::Duration::from_millis(1700));
    settle(cx, &h);
    assert_eq!(tab_count(cx), before + 1);
    assert!(!cx.read(|cx| a.read(cx).tabs().iter().any(|t| t.read(cx).title().contains("끊긴"))));
}

/// M2·속도 3: 세션 복원 중 열기가 늦어도 탭 상태(고정·캐럿·고른 탭)가 빠지지 않고, 뒷일(복구 사본 되살리기)은 탭이 다 생긴 뒤에 불린다.
/// 그동안은 세션 파일을 쓰지 않는다(반쯤 열린 탭 목록이 지난 세션을 덮지 않게). 읽기는 나란히 돌아 탭 셋이 한 번의 지연 안에 열린다.
#[gpui::test]
fn late_opens_during_session_restore_keep_tab_state(cx: &mut TestAppContext) {
    use md_studio_files::session::{Snapshot, TabState};
    let h = start(cx);
    let work = h.work();
    let paths: Vec<std::path::PathBuf> = ["하나.md", "둘.md", "셋.md"].iter().map(|n| work.join(n)).collect();
    for p in &paths {
        std::fs::write(p, "# 제목\n\n본문 한 줄\n").unwrap();
    }
    let tab = |i: usize, caret: usize, active: bool, pinned: bool| TabState { path: paths[i].display().to_string(), caret, active, pinned, ..Default::default() };
    let snap = Snapshot { tabs: vec![tab(0, 3, false, true), tab(1, 5, true, false), tab(2, 7, false, true)], ..Default::default() };
    let a = area(cx);
    let before = tab_count(cx);
    crate::area::BUSY_AFTER_FOR_TEST.with(|c| c.set(80));
    crate::area::READ_DELAY_FOR_TEST.with(|c| c.set(700));
    let started = std::time::Instant::now();
    let recovered_at = std::rc::Rc::new(std::cell::Cell::new(None));
    let set = recovered_at.clone();
    cx.update_window(h.window, |_, window, cx| {
        a.update(cx, |a, cx| {
            a.restore(&snap, window, cx);
            // main.rs 가 복구 사본 되살리기를 거는 자리
            a.when_opened(Box::new(move |a, _, _| set.set(Some(a.tabs().len()))), window, cx);
        })
    })
    .unwrap();
    crate::area::READ_DELAY_FOR_TEST.with(|c| c.set(0));
    assert_eq!(tab_count(cx), before, "아직 탭이 없다");
    assert!(recovered_at.get().is_none(), "탭이 생기기 전에는 되살리지 않는다");
    assert!(cx.read(|cx| a.read(cx).restore_pending()));
    // 복원 중에는 세션을 쓰지 않는다
    let session = crate::data_dir().unwrap().join(md_studio_files::session::SESSION_FILE);
    let _ = std::fs::remove_file(&session);
    cx.update(|cx| crate::area::save_session_now(cx));
    assert!(!session.exists(), "반쯤 열린 세션을 쓰지 않는다");
    wait_until(cx, "복원 끝", |_| recovered_at.get().is_some());
    crate::area::BUSY_AFTER_FOR_TEST.with(|c| c.set(10_000));
    assert!(started.elapsed() < std::time::Duration::from_millis(700 * 3), "읽기가 나란히 돌았다(차례로였다면 2.1초 이상)");
    assert_eq!(recovered_at.get(), Some(before + 3), "뒷일은 탭이 다 생긴 뒤에");
    assert!(!cx.read(|cx| a.read(cx).restore_pending()));
    let tabs: Vec<_> = cx.read(|cx| a.read(cx).tabs()[before..].to_vec());
    let titles: Vec<String> = cx.read(|cx| tabs.iter().map(|t| t.read(cx).title()).collect());
    assert_eq!(titles, ["하나.md", "둘.md", "셋.md"], "세션의 차례대로");
    let state: Vec<(bool, Option<usize>)> = cx.read(|cx| tabs.iter().map(|t| (t.read(cx).files.pinned, t.read(cx).files.pending_caret)).collect());
    assert_eq!(state, [(true, Some(3)), (false, None), (true, Some(7))], "고정·미뤄 둔 캐럿(보이지 않는 탭)");
    assert_eq!(tab_title(cx), "둘.md", "고른 탭");
    assert_eq!(cx.read(|cx| tabs[1].read(cx).caret(cx)), 5, "고른 탭의 캐럿");
    // 이제는 세션을 쓴다
    cx.update(|cx| crate::area::save_session_now(cx));
    assert!(session.exists());
}

/// M6: 크기 상한을 넘는 파일은 읽지 않고 알린다(탭이 생기지 않는다).
#[gpui::test]
fn files_over_the_size_cap_are_refused_with_a_notice(cx: &mut TestAppContext) {
    let h = start(cx);
    let big = h.work().join("너무 큰.log");
    std::fs::write(&big, vec![b'a'; 4096]).unwrap();
    let notes = |cx: &mut TestAppContext| cx.update_window(h.window, |_, window, cx| window.notifications(cx).len()).unwrap();
    let (before, before_notes) = (tab_count(cx), notes(cx));
    crate::area::MAX_OPEN_FOR_TEST.with(|c| c.set(Some(1024)));
    open_paths(cx, &h, vec![big.clone()]);
    frame(cx, &h);
    assert_eq!(tab_count(cx), before, "열지 않는다");
    assert_eq!(notes(cx), before_notes + 1, "알린다");
    // 상한 안이면 열린다
    crate::area::MAX_OPEN_FOR_TEST.with(|c| c.set(Some(4096)));
    open_paths(cx, &h, vec![big]);
    frame(cx, &h);
    crate::area::MAX_OPEN_FOR_TEST.with(|c| c.set(None));
    assert_eq!(tab_count(cx), before + 1);
}

/// 괘선 그리기는 캐럿 둘레 줄만 읽는다(docs/94 속도 4): 문서 가운데·끝에서도 예전처럼 긋는다 — 위아래 이웃 줄과 이어지고,
/// 마지막 줄에서 아래로 가면 줄이 하나 생기고, 둘레 밖의 줄은 그대로다.
#[gpui::test]
fn box_draw_in_the_middle_and_at_the_end_of_a_long_document(cx: &mut TestAppContext) {
    let h = start(cx);
    let head = "머리 줄\n".repeat(40);
    let body = format!("{head}│\n│\n│\n꼬리 한글 줄\n마지막");
    // 캐럿: 가운데 `│` 줄의 머리
    let at = head.len() + "│\n".len();
    set_text(cx, &h, &body, at..at);
    focus_editor(cx, &h);
    run_command(cx, &h, "tools.box_draw");
    press(cx, &h, "right");
    settle(cx, &h);
    assert_eq!(text(cx), format!("{head}│\n├─\n│\n꼬리 한글 줄\n마지막"), "세로선에서 오른쪽으로 = 갈림");
    let e = editor(cx);
    assert_eq!(cx.read(|cx| e.read(cx).cursor()), head.len() + "│\n├".len(), "캐럿은 다음 칸");
    // 문서 끝 줄에서 아래로: 새 줄이 생긴다
    let end = text(cx).len() - "마지막".len();
    cx.update_window(h.window, |_, _, cx| e.update(cx, |e, cx| e.set_selected_range(end..end, cx))).unwrap();
    press(cx, &h, "down");
    settle(cx, &h);
    assert_eq!(text(cx), format!("{head}│\n├─\n│\n꼬리 한글 줄\n│ 지막\n│"), "끝 줄 아래로 한 줄이 생긴다(넓은 글자 자리는 두 칸으로 갈린다)");
    run_command(cx, &h, "edit.undo");
    assert_eq!(text(cx), format!("{head}│\n├─\n│\n꼬리 한글 줄\n마지막"), "한 걸음 = 실행 취소 한 번");
    run_command(cx, &h, "tools.box_draw");
}

/// 숨은 미리보기(편집기만 보기)는 작은 문서도 다시 파싱하지 않는다(docs/94 속도 8 — 큰 문서만 미루던 것을 작은 문서에도).
/// 다시 보이면 그때 한 번 따라온다.
#[gpui::test]
fn hidden_preview_of_a_small_document_waits_until_shown(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 제목\n\n처음 글\n", 0..0);
    focus_editor(cx, &h);
    run_command(cx, &h, "view.mode_split");
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    wait_until(cx, "미리보기가 따라옴", |cx| {
        frame(cx, &h);
        cx.read(|cx| preview.read(cx).shown_for_test().contains("처음 글"))
    });
    run_command(cx, &h, "view.mode_editor");
    cx.simulate_input(h.window, "숨은 동안 친 글");
    for _ in 0..10 {
        cx.executor().advance_clock(std::time::Duration::from_millis(200));
        frame(cx, &h);
    }
    assert!(text(cx).contains("숨은 동안 친 글"));
    assert!(!cx.read(|cx| preview.read(cx).shown_for_test().contains("숨은 동안 친 글")), "숨은 미리보기는 파싱하지 않는다");
    run_command(cx, &h, "view.mode_split");
    wait_until(cx, "보이면 맞춘다", |cx| {
        frame(cx, &h);
        cx.read(|cx| preview.read(cx).shown_for_test().contains("숨은 동안 친 글"))
    });
}
