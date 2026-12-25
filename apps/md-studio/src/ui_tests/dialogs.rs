//! 대화상자 공통 규칙(`lumi_shell::dialog_kit`): F1 문맥(`Help…`)·단추 줄(긍정 → 부정, `ButtonRow` 역할 자리)·처음 초점·Esc.
//!
//! - 소스 검사: 대화상자를 여는 모든 자리(`form_dialog`·`open_choice`·`open_destructive`·`ask_stop`·`open_alert_dialog`)가
//!   F1 문맥을 갖고, 그 문맥이 도움말 쪽 표(`help::DIALOG_PAGES`)에 있다. 단추는 `button_row`/`alert_button_row` 역할 자리로.
//! - 실행 검사: 대화상자를 여는 명령을 실제로 보내, 열린 뒤 초점이 대화상자 안이고(키 문맥 더미에 `Help…`) Esc 로 닫히는지.

use super::*;
#[allow(unused_imports)]
use gpui::AppContext as _;

fn sources() -> Vec<(String, String)> {
    super::dialogs_sources()
}

/// `#[cfg(test)]` 아래(파일 끝 시험 모듈)는 뺀다.
fn without_tests(src: &str) -> &str {
    super::without_test_module(src)
}

fn line_of(src: &str, at: usize) -> usize {
    src[..at].matches('\n').count() + 1
}

/// 대화상자를 여는 호출의 첫 인자(공백·줄바꿈 건너뜀)가 `"Help…"` 인가.
#[test]
fn every_dialog_has_an_f1_context_with_a_help_page() {
    let known: Vec<&str> = crate::ext::help::DIALOG_PAGES.iter().map(|(n, _)| *n).collect();
    let mut problems = Vec::new();
    let mut count = 0;
    for (file, src) in sources() {
        let src = without_tests(&src);
        for call in ["form_dialog(", "open_choice(", "open_destructive(", "ask_stop(", "MsgBox::new("] {
            for (at, _) in src.match_indices(call) {
                let before = &src[..at];
                // 정의(`fn form_dialog(`)·import 는 뺀다
                let line_start = before.rfind('\n').map_or(0, |i| i + 1);
                if before.ends_with("fn ") || src[line_start..].trim_start().starts_with("use ") {
                    continue;
                }
                let args = src[at + call.len()..].trim_start();
                if args.starts_with(')') {
                    continue;
                }
                count += 1;
                let ctx: String = args.strip_prefix('"').map(|r| r.chars().take_while(|c| *c != '"').collect()).unwrap_or_default();
                if !ctx.starts_with("Help") {
                    problems.push(format!("{file}:{} {call}… 첫 인자가 F1 문맥이 아님: {}", line_of(src, at), args.chars().take(40).collect::<String>()));
                } else if !known.contains(&ctx.as_str()) {
                    problems.push(format!("{file}:{} F1 문맥 {ctx} 의 도움말 쪽이 없음(help::DIALOG_PAGES)", line_of(src, at)));
                }
            }
        }
        // 경고 대화상자는 key_context 로 F1 문맥을 단다
        for (at, _) in src.match_indices("open_alert_dialog(") {
            count += 1;
            let body: String = src[at..].chars().take(400).collect();
            match body.find(".key_context(\"") {
                Some(i) => {
                    let ctx: String = body[i + 14..].chars().take_while(|c| *c != '"').collect();
                    if !known.contains(&ctx.as_str()) {
                        problems.push(format!("{file}:{} 경고 대화상자 F1 문맥 {ctx} 의 도움말 쪽이 없음", line_of(src, at)));
                    }
                }
                None => problems.push(format!("{file}:{} 경고 대화상자에 F1 문맥(key_context) 없음", line_of(src, at))),
            }
        }
    }
    assert!(count >= 30, "대화상자 여는 자리를 너무 적게 찾음: {count}");
    assert!(problems.is_empty(), "F1 문맥 문제 {}개:\n{}", problems.len(), problems.join("\n"));
}

/// 단추는 역할 자리(`ButtonRow::ok/other/cancel`)로 둔다 — 한국식 [주 동작] [대안] [취소] 순서와 같은 크기를 틀이 맞춘다.
/// 취소 단추를 주 동작 자리에 두거나(`.ok(cancel_button`), 대화상자 꼬리를 손으로 만든 자리(`.footer(` 안에 단추 줄 없음)를 찾는다.
#[test]
fn dialog_buttons_use_role_slots() {
    let mut problems = Vec::new();
    for (file, src) in sources() {
        let src = without_tests(&src);
        for bad in [".ok(cancel_button", ".ok(dialog_kit::cancel_button", ".ok(lumi_shell::dialog_kit::cancel_button", ".other(cancel_button", ".other(dialog_kit::cancel_button"] {
            for (at, _) in src.match_indices(bad) {
                problems.push(format!("{file}:{} 취소 단추가 취소 자리가 아님: {bad}", line_of(src, at)));
            }
        }
        for (at, _) in src.match_indices(".footer(") {
            let body: String = src[at..].chars().take(200).collect();
            if !body.contains("button_row(") && !body.contains("alert_footer(") {
                problems.push(format!("{file}:{} 대화상자 꼬리가 단추 줄 틀(alert_button_row/button_row)이 아님", line_of(src, at)));
            }
        }
    }
    assert!(problems.is_empty(), "단추 줄 문제 {}개:\n{}", problems.len(), problems.join("\n"));
}

/// 대화상자를 여는 명령. 문서가 하나(글 있음) 있을 때 바로 대화상자가 떠야 한다.
const DIALOG_COMMANDS: &[&str] = &[
    "go.line",
    "insert.table",
    "insert.link",
    "insert.symbol",
    "file.export",
    "file.open_url",
    "file.manage_templates",
    "tools.keymap",
    "app.settings",
    "ai.settings",
    // 파일 연결·외부 도구: 2026-11-07부터 설정 대화상자를 그 쪽으로 연다(F1 = HelpSettings)
    "tools.external",
    // 파일 연결 명령은 패키지 밖(zip) 판에만 있다(스토어 판은 없음) — 아래 시험은 zip 판으로 돈다
    "tools.file_assoc",
    "tools.number_headings",
    "tools.doc_info",
    "file.new_from_template",
    "app.about",
];

/// 처음 초점이 찾기 칸(`lumi_shell::search_input_state`)인 대화상자: 포크 입력란 `clean_on_escape`가 칸이 비어 있어도
/// Esc 를 먹어 Esc 로 닫히지 않는다(사람은 Tab 으로 칸을 떠나야 Esc 가 닿는다). 고칠 곳은 포크 `InputState::escape`
/// (빈 칸이면 전파) — SQLStudio 찾기 칸에도 걸리는 공용 동작이라 여기서 고치지 않고 알린다.
const ESC_FIRST_CLEARS_SEARCH: &[&str] = &["file.new_from_template", "file.manage_templates"];

fn stack_names(cx: &mut TestAppContext, h: &Harness) -> Vec<String> {
    cx.update_window(h.window, |_, window, _| window.context_stack()).unwrap().iter().map(|c| format!("{c:?}")).collect()
}

/// 각 명령이 대화상자를 열고, 초점이 대화상자 안(키 문맥 더미에 `Help…` — F1 이 그 쪽을 연다)이고, Esc 로 닫힌다.
#[gpui::test]
fn dialogs_open_with_focus_inside_and_close_on_escape(cx: &mut TestAppContext) {
    // zip 판(대화상자 명령이 스토어 판보다 하나 많다 — `tools.file_assoc`)
    let _zip = crate::package::set_desktop_integration_for_test(true);
    let h = start(cx);
    let mut problems = Vec::new();
    for id in DIALOG_COMMANDS {
        // 파일 연결은 Windows 기능이다(다른 OS 에는 명령이 없다 — `file_assoc::available`)
        if *id == "tools.file_assoc" && !crate::file_assoc::available() {
            continue;
        }
        // 저장된 문서(경로가 있어야 여는 대화상자 — 조각그림)
        save_to(cx, &h, "dlg.md", "# 제목\n\n본문\n");
        focus_editor(cx, &h);
        run_command(cx, &h, id);
        settle(cx, &h);
        if !dialog_open(cx, &h) {
            problems.push(format!("{id}: 대화상자가 열리지 않음"));
            continue;
        }
        let stack = stack_names(cx, &h);
        if !stack.iter().any(|c| c.contains("Help")) {
            problems.push(format!("{id}: 초점이 대화상자 밖이거나 F1 문맥 없음 — {}", stack.join(" > ")));
        }
        press(cx, &h, "escape");
        settle(cx, &h);
        let known = ESC_FIRST_CLEARS_SEARCH.contains(id);
        if known {
            // 알려진 결함: 처음 초점인 찾기 칸(`search_input_state` = 포크 `clean_on_escape`)이 비어 있어도 Esc 를 먹는다
            assert!(dialog_open(cx, &h), "{id}: 고쳐졌으면 ESC_FIRST_CLEARS_SEARCH 에서 빼라");
            close_dialog(cx, &h);
        } else if dialog_open(cx, &h) {
            problems.push(format!("{id}: Esc 로 닫히지 않음"));
            close_dialog(cx, &h);
        }
    }
    assert!(problems.is_empty(), "대화상자 문제 {}개:\n{}", problems.len(), problems.join("\n"));
}

/// 저장 확인은 [저장] [저장 안 함] [취소] — 처음 초점은 저장, Esc 는 취소(탭 그대로).
#[gpui::test]
fn save_prompt_escape_keeps_the_tab(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "고친 글", 0..0);
    run_command(cx, &h, "file.close");
    assert!(dialog_open(cx, &h));
    let stack = stack_names(cx, &h);
    assert!(stack.iter().any(|c| c.contains("HelpFiles")), "{stack:?}");
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert_eq!(tab_count(cx), 1, "Esc = 취소: 탭이 남는다");
    assert!(tab_dirty(cx));
}

/// 저장 확인의 「저장 안 함」은 **한 번 누르면 바로** 닫는다(2026-11-14 사용자 결정 — 이미 「저장할까요?」를 묻는 상자라 위험 단추
/// 카운트다운 「(4)」·무장 클릭을 두지 않는다). Enter 는 여전히 「저장」이다(저장 안 함은 기본 단추가 될 수 없다).
#[gpui::test]
fn save_prompt_dont_save_closes_in_one_click_and_enter_still_saves(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(|cx| lumi_shell::msgbox::set_danger_countdown_secs(cx, 5));
    let click = |cx: &mut TestAppContext, h: &Harness, selector: &'static str| {
        frame(cx, h);
        let b = gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(selector).unwrap_or_else(|| panic!("화면에 없다: {selector}"));
        let mut v = gpui::VisualTestContext::from_window(h.window, cx);
        v.simulate_mouse_move(b.center(), None, gpui::Modifiers::none());
        v.simulate_mouse_down(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
        v.simulate_mouse_up(b.center(), gpui::MouseButton::Left, gpui::Modifiers::none());
        cx.run_until_parked();
        frame(cx, h);
    };
    let a = save_to(cx, &h, "a.md", "처음\n");
    set_text(cx, &h, "고친 글\n", 0..0);
    let before = tab_count(cx);
    run_command(cx, &h, "file.close");
    assert!(dialog_open(cx, &h));
    click(cx, &h, "file-prompt-1");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "한 번 누르면 닫힌다(카운트다운 무장 없음)");
    assert_eq!(tab_count(cx), before - 1, "저장하지 않고 탭을 닫았다");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "처음\n", "저장하지 않았다");

    let b = save_to(cx, &h, "b.md", "둘\n");
    set_text(cx, &h, "둘 고침\n", 0..0);
    run_command(cx, &h, "file.close");
    assert!(dialog_open(cx, &h));
    press(cx, &h, "enter");
    settle(cx, &h);
    wait_until(cx, "Enter = 저장", |_| std::fs::read_to_string(&b).unwrap().contains("둘 고침"));
    assert!(!dialog_open(cx, &h));
}
