//! 7차 C: 편집기 글쇠·단축키 배치(원본 SourceConfig 글쇠 배치)·설정의 파일 연결·외부 도구 쪽. (기록 비교 시험은 2026-11-13 Git 기능과 함께 지웠다)

use super::*;

/// 포크 입력란 키를 올린 명령의 기본 키가 포크가 실제로 묶은 키(`Input` 문맥)와 같다 — 어긋나면 덮어쓰기가 옛 키를 끄지 못한다.
#[gpui::test]
fn editor_keys_match_fork_bindings(cx: &mut TestAppContext) {
    let _h = start(cx);
    cx.update(|cx| {
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        for (id, action, keys) in crate::manage::editor_keys::fork_commands() {
            let name = action.name();
            let mut bound: Vec<String> = keymap
                .bindings()
                .filter(|b| b.action().name() == name && b.predicate().is_some_and(|p| p.to_string() == "Input"))
                .map(|b| b.keystrokes().iter().map(|k| k.unparse()).collect::<Vec<_>>().join(" "))
                .collect();
            bound.sort();
            bound.dedup();
            let mut want: Vec<String> = keys.iter().map(|k| lumi_shell::keymap::normalize(k).unwrap()).collect();
            want.sort();
            assert_eq!(bound, want, "{id} ({name})");
        }
    });
}

/// 편집기 글쇠 명령: 줄 옮기기(Alt+↑)·줄 주석(Ctrl+/)·짝 괄호(Ctrl+M)가 실제 키로 편집기에서 듣는다.
#[gpui::test]
fn editor_key_commands_work_from_keys(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "가\n나\n", 4..4);
    focus_editor(cx, &h);
    let a = press(cx, &h, "alt-up");
    settle(cx, &h);
    assert!(a.iter().any(|n| n.ends_with("LineMoveUp")), "{a:?}");
    assert_eq!(text(cx), "나\n가\n");
    press_cmd(cx, &h, "editor.line_comment");
    settle(cx, &h);
    assert_eq!(text(cx), "<!-- 나 -->\n가\n");
    press_cmd(cx, &h, "editor.line_comment");
    settle(cx, &h);
    assert_eq!(text(cx), "나\n가\n");
    set_text(cx, &h, "f(a[1])", 1..1);
    focus_editor(cx, &h);
    press(cx, &h, "secondary-m");
    settle(cx, &h);
    let e = editor(cx);
    assert_eq!(cx.read(|cx| e.read(cx).selected_range()), 6..6);
}

/// 들여쓰기·내어쓰기(Ctrl+] / Ctrl+[)는 줄 종류에 맞게 듣는다(2026-11-12): 제목 = 수준(하위 제목 함께), 목록 = 단계, 보통 문단 = 그대로.
/// 포크의 같은 키(줄 앞 공백)보다 앱 명령이 먼저다. 줄 지우기는 Ctrl+Shift+K.
#[gpui::test]
fn indent_follows_the_line_kind(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "# 가\n\n## 나\n\n문단\n\n- 목록\n", 0..0);
    focus_editor(cx, &h);
    let a = press(cx, &h, "secondary-]");
    settle(cx, &h);
    assert!(a.iter().any(|n| n.ends_with("MdIndent")), "{a:?}");
    assert_eq!(text(cx), "## 가\n\n### 나\n\n문단\n\n- 목록\n", "제목 수준 내리기(하위 제목 함께)");
    press(cx, &h, "secondary-[");
    settle(cx, &h);
    assert_eq!(text(cx), "# 가\n\n## 나\n\n문단\n\n- 목록\n");
    // 보통 문단은 그대로(4칸이면 코드 블록이 된다)
    let t = text(cx);
    let at = t.find("문단").unwrap();
    set_text(cx, &h, &t, at..at);
    focus_editor(cx, &h);
    press(cx, &h, "secondary-]");
    settle(cx, &h);
    assert_eq!(text(cx), t, "문단은 들여 쓰지 않는다");
    // 목록은 한 단계
    let at = t.find("- 목록").unwrap();
    set_text(cx, &h, &t, at..at);
    focus_editor(cx, &h);
    press(cx, &h, "secondary-]");
    settle(cx, &h);
    assert!(text(cx).ends_with("\n  - 목록\n") || text(cx).ends_with("\n    - 목록\n"), "{:?}", text(cx));
    // 줄 지우기
    set_text(cx, &h, "가\n나\n", 0..0);
    focus_editor(cx, &h);
    let a = press(cx, &h, "secondary-shift-k");
    settle(cx, &h);
    assert!(a.iter().any(|n| n.ends_with("LineDelete")), "{a:?}");
    assert_eq!(text(cx), "나\n");
}

/// Tab·Shift+Tab 도 같은 규칙(2026-11-12): 제목 = 수준, 목록 = 단계, 보통 문단 = 아무것도 안 함, 코드 블록 안 = 편집기의 보통 Tab.
#[gpui::test]
fn tab_key_follows_the_line_kind(cx: &mut TestAppContext) {
    let h = start(cx);
    let doc = "## 가\n\n문단\n\n- 목록\n\n```\ncode\n```\n";
    let at = |n: &str| doc.find(n).unwrap();
    let run = |cx: &mut TestAppContext, needle: &str, key: &str| {
        set_text(cx, &h, doc, at(needle)..at(needle));
        focus_editor(cx, &h);
        press(cx, &h, key);
        settle(cx, &h);
        text(cx)
    };
    assert!(run(cx, "## 가", "tab").starts_with("### 가\n"), "제목 수준 내리기");
    assert!(run(cx, "## 가", "shift-tab").starts_with("# 가\n"), "제목 수준 올리기");
    assert_eq!(run(cx, "문단", "tab"), doc, "문단은 그대로");
    assert!(run(cx, "- 목록", "tab").contains("\n  - 목록\n") || run(cx, "- 목록", "tab").contains("\n    - 목록\n"), "목록 한 단계");
    let code = run(cx, "code", "tab");
    assert!(code != doc && code.contains("code"), "코드 블록 안은 편집기의 보통 Tab: {code:?}");
}

/// 큰 탭 구분 글(엑셀의 넓은 범위)을 Ctrl+V 하면 표로 바꾸기 전에 묻는다. [취소]면 아무것도 붙지 않고 [확인]이면 표가 된다.
/// 작은 것은 묻지 않고 바로 표가 된다.
#[gpui::test]
fn large_tabbed_paste_asks_first(cx: &mut TestAppContext) {
    let h = start(cx);
    let big: String = (0..400).map(|i| format!("이름{i}\t값{i}\n")).collect();
    set_text(cx, &h, "", 0..0);
    focus_editor(cx, &h);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(big.clone()));
    press(cx, &h, "secondary-v");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "큰 표는 먼저 묻는다");
    assert_eq!(text(cx), "", "묻는 동안은 붙지 않는다");
    close_dialog(cx, &h);
    assert_eq!(text(cx), "", "취소하면 그대로");
    // 확인(Enter)
    focus_editor(cx, &h);
    press(cx, &h, "secondary-v");
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    press(cx, &h, "enter");
    settle(cx, &h);
    let t = text(cx);
    assert!(t.contains("| 이름0") && t.contains("이름399"), "표로 붙는다: {}", &t[..t.len().min(120)]);
    // 작은 표는 묻지 않는다
    set_text(cx, &h, "", 0..0);
    focus_editor(cx, &h);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("a\tb\n1\t2\n".into()));
    press(cx, &h, "secondary-v");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert!(text(cx).contains("| a"), "{:?}", text(cx));
}

/// 선 그리기: 이미 그은 선 위로도 캐럿이 지나간다(2026-11-12 사용자 「이미 그린 라인 위로는 진행할 수가 없다」) — 그어 둔 가로선을
/// 따라 되돌아가 가운데에서 아래로 꺾으면 `┬` 가 된다.
#[gpui::test]
fn box_draw_moves_along_existing_lines(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "", 0..0);
    focus_editor(cx, &h);
    run_command(cx, &h, "tools.box_draw");
    for _ in 0..4 {
        press(cx, &h, "right");
    }
    settle(cx, &h);
    assert_eq!(text(cx), "─────", "네 걸음 = 다섯 칸");
    // 그은 선을 따라 왼쪽으로 두 칸(글자는 그대로, 캐럿만 간다)
    press(cx, &h, "left");
    press(cx, &h, "left");
    settle(cx, &h);
    assert_eq!(text(cx), "─────", "선 위를 지나가도 글자는 그대로");
    let e = editor(cx);
    assert_eq!(cx.read(|cx| e.read(cx).cursor()), "──".len(), "캐럿은 두 칸 왼쪽으로");
    // 거기서 아래로: 갈림 글자
    press(cx, &h, "down");
    settle(cx, &h);
    assert_eq!(text(cx), "──┬──\n  │");
    run_command(cx, &h, "tools.box_draw");
}

/// 포크 입력란 키 덮어쓰기: 「앞 낱말로」를 Ctrl+Alt+J 로 바꾸면 그 키로 움직이고 옛 키 Ctrl+←는 더 이상 그 명령이 아니다.
#[gpui::test]
fn fork_input_key_can_be_overridden(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "하나 둘 셋", "하나 둘 셋".len().."하나 둘 셋".len());
    focus_editor(cx, &h);
    cx.update(|cx| {
        let mut ov = lumi_shell::keymap::current_overrides(cx);
        ov.bindings.insert("editor.word_left".into(), vec!["ctrl-alt-j".into()]);
        lumi_shell::keymap::apply_overrides(cx, ov);
    });
    settle(cx, &h);
    let a = press(cx, &h, "ctrl-left");
    settle(cx, &h);
    assert!(!a.iter().any(|n| n == "input::MoveToPreviousWord"), "옛 키가 아직 듣는다: {a:?}");
    let e = editor(cx);
    let before = cx.read(|cx| e.read(cx).cursor());
    assert_eq!(before, "하나 둘 셋".len());
    let a = press(cx, &h, "ctrl-alt-j");
    settle(cx, &h);
    assert!(a.iter().any(|n| n == "input::MoveToPreviousWord"), "{a:?}");
    assert_eq!(cx.read(|cx| e.read(cx).cursor()), "하나 둘 ".len());
}

/// 단축키 배치: 원본 넷을 읽고, Visual Studio 배치는 줄 지우기를 Ctrl+Shift+L 로, Borland 배치는 줄 처음 Home 을 지키며
/// 두 벌 조합을 더한다. 적용·되돌리기.
#[gpui::test]
fn editor_keymap_presets_preview_apply_and_undo(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "tools.keymap_presets");
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    let d = cx.read(|cx| cx.try_global::<crate::manage::keymap_presets::PresetDialogHandle>().and_then(|d| d.0.upgrade())).expect("배치 창");
    assert_eq!(cx.read(|cx| d.read(cx).preset_ids_for_test()), vec!["default", "visualstudio", "borland", "jetbrains", "vscode"]);
    // 기본: 아무것도 안 바꿨으면 바뀌는 것이 없다
    let pv0 = cx.read(|cx| d.read(cx).preview_for_test().unwrap());
    assert!(pv0.is_noop(), "{:?} {:?}", pv0.changes, pv0.rejected);
    cx.update(|cx| d.update(cx, |d, cx| d.pick(1, cx)));
    let pv = cx.read(|cx| d.read(cx).preview_for_test().unwrap());
    // 맥은 맥 표(`[macos]`·`mac_ctrl`, docs/104 3.1절): 줄 지우기 ⇧⌘L, 줄 주석은 맥 기본 ⌘/ 와 같아 바뀌는 것이 없다
    let mac = cfg!(target_os = "macos");
    let del = pv.changes.iter().find(|c| c.id == "editor.line_delete").expect("줄 지우기");
    assert_eq!(del.after, vec![if mac { "cmd-shift-l" } else { "ctrl-shift-l" }.to_string()]);
    // 두 벌 조합(Ctrl+K, Ctrl+C)도 받는다
    let cm = pv.changes.iter().find(|c| c.id == "editor.line_comment");
    if mac {
        assert!(cm.is_none(), "맥 줄 주석은 기본(⌘/)과 같다");
    } else {
        assert_eq!(cm.expect("줄 주석").after, vec!["ctrl-k ctrl-c".to_string()]);
    }
    cx.update(|cx| d.update(cx, |d, cx| d.pick(2, cx)));
    let pv = cx.read(|cx| d.read(cx).preview_for_test().unwrap());
    let home = pv.changes.iter().find(|c| c.id == "editor.line_start").expect("줄 처음");
    let home_keys: Vec<String> = if mac { vec!["home", "ctrl-a", "cmd-left", "ctrl-q ctrl-s"] } else { vec!["home", "ctrl-q ctrl-s"] }.into_iter().map(String::from).collect();
    assert_eq!(home.after, home_keys);
    assert!(!pv.rejected.iter().any(|r| r.id == "editor.line_start"), "{:?}", pv.rejected);
    // 적용 → 키가 걸림 → 되돌리기
    cx.update(|cx| d.update(cx, |d, cx| d.apply(cx)));
    settle(cx, &h);
    let now = cx.read(|cx| lumi_shell::keymap::current_keystrokes(cx, "editor.line_start"));
    assert_eq!(now, home_keys);
    // 8차 F: 배치 이름을 기억한다 — 설정·단추 이름·다음에 열면 그 배치가 골라져 있음
    assert_eq!(cx.read(|cx| crate::manage::editor_prefs::current(cx).keymap_preset), "borland");
    assert_eq!(cx.read(crate::manage::keymap_presets::current_title).as_deref(), Some("Borland (Delphi IDE)"));
    close_dialog(cx, &h);
    run_command(cx, &h, "tools.keymap_presets");
    settle(cx, &h);
    let d = cx.read(|cx| cx.try_global::<crate::manage::keymap_presets::PresetDialogHandle>().and_then(|d| d.0.upgrade())).expect("배치 창");
    assert_eq!(cx.read(|cx| d.read(cx).picked_for_test()), 2);
    assert!(cx.read(|cx| d.read(cx).preview_for_test().unwrap().is_noop()));
    // 되돌리기는 한 창 안에서만 — 새 창에서 다시 적용 후 되돌리면 이름도 되돌아간다
    cx.update(|cx| d.update(cx, |d, cx| d.pick(1, cx)));
    cx.update(|cx| d.update(cx, |d, cx| d.apply(cx)));
    settle(cx, &h);
    assert_eq!(cx.read(|cx| crate::manage::editor_prefs::current(cx).keymap_preset), "visualstudio");
    cx.update(|cx| d.update(cx, |d, cx| d.undo(cx)));
    settle(cx, &h);
    assert_eq!(cx.read(|cx| crate::manage::editor_prefs::current(cx).keymap_preset), "borland");
    let now = cx.read(|cx| lumi_shell::keymap::current_keystrokes(cx, "editor.line_start"));
    assert_eq!(now, home_keys);
    close_dialog(cx, &h);
}

/// 스토어 판(패키지 실행 — `package::desktop_integration` 끔, docs/94 4.1절): 파일 연결 명령·설정 묶음이 없다(MSIX 매니페스트 몫).
#[gpui::test]
fn store_build_has_no_file_association_ui(cx: &mut TestAppContext) {
    let _store = crate::package::set_desktop_integration_for_test(false);
    no_file_association_ui(cx);
}

/// Windows 가 아닌 OS 는 패키지 밖 실행이어도 파일 연결(HKCU 레지스트리) 기능이 없다 — 명령·메뉴·설정 묶음·시작 묻기 모두(2026-11-26 맥 점검).
#[cfg(not(windows))]
#[gpui::test]
fn non_windows_has_no_file_association_ui(cx: &mut TestAppContext) {
    let _zip = crate::package::set_desktop_integration_for_test(true);
    no_file_association_ui(cx);
}

fn no_file_association_ui(cx: &mut TestAppContext) {
    let h = start(cx);
    assert!(cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("tools.file_assoc").is_none()), "명령이 없다");
    cx.update_window(h.window, |_, window, cx| crate::ext::settings_ui::open_page(crate::ext::settings_ui::Page::Document, window, cx)).unwrap();
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    assert!(gpui::VisualTestContext::from_window(h.window, cx).debug_bounds("mdassoc-page").is_none(), "문서 쪽에 파일 연결 묶음이 없다");
    close_dialog(cx, &h);
    cx.update(|cx| cx.set_global(crate::file_assoc::ForcePrompt));
    assert!(!cx.read(crate::file_assoc::prompt_allowed_for_test), "시작할 때 묻지 않는다");
}

/// 8차 F: 설정 > 파일 연결 — 메모리 레지스트리로 .md 와 lumimd:// 등록·상태·해제(실제 레지스트리는 건드리지 않는다).
/// 2026-11-07: 별도 대화상자가 설정 대화상자의 쪽이 됐다 — 명령 `tools.file_assoc`이 설정을 「파일 연결」 쪽으로 열고,
/// 쪽의 [적용]이 예전과 같이 등록·해제한다. [적용]은 즉시 레지스트리에 쓰므로 [취소]로 닫아도 등록은 남는다.
/// 패키지 밖(zip) 판으로 돈다. 파일 연결은 Windows 기능이다(다른 OS 는 `non_windows_has_no_file_association_ui`).
#[cfg(windows)]
#[gpui::test]
fn file_assoc_page_registers_and_removes(cx: &mut TestAppContext) {
    use md_studio_files::assoc::{Registry, Status};
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    #[derive(Default)]
    struct Mem(RefCell<BTreeMap<(String, String), String>>);
    impl Registry for Mem {
        fn set(&self, key: &str, name: Option<&str>, data: &str, _none: bool) -> Result<(), String> {
            self.0.borrow_mut().insert((key.to_ascii_lowercase(), name.unwrap_or("").to_ascii_lowercase()), data.into());
            Ok(())
        }
        fn delete_key(&self, key: &str) -> Result<(), String> {
            let k = key.to_ascii_lowercase();
            self.0.borrow_mut().retain(|(kk, _), _| kk != &k && !kk.starts_with(&format!("{k}\\")));
            Ok(())
        }
        fn delete_value(&self, key: &str, name: &str) -> Result<(), String> {
            self.0.borrow_mut().remove(&(key.to_ascii_lowercase(), name.to_ascii_lowercase()));
            Ok(())
        }
        fn get(&self, key: &str, name: Option<&str>) -> Option<String> {
            self.0.borrow().get(&(key.to_ascii_lowercase(), name.unwrap_or("").to_ascii_lowercase())).cloned()
        }
    }
    let _zip = crate::package::set_desktop_integration_for_test(true);
    let h = start(cx);
    let mem = std::rc::Rc::new(Mem::default());
    cx.update(|cx| cx.set_global(crate::file_assoc::AssocRegistry(mem.clone())));
    run_command(cx, &h, "tools.file_assoc");
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    let d = cx.read(|cx| cx.global::<crate::ext::settings_ui::SettingsDialogHandle>().0.upgrade().expect("설정 대화상자"));
    assert_eq!(cx.read(|cx| d.read(cx).page_for_test()), crate::ext::settings_ui::Page::Document, "설정이 「문서」 쪽으로 열린다(파일 연결은 그 쪽 끝에 있다, 2026-11-13)");
    frame(cx, &h);
    let v = cx.read(|cx| cx.try_global::<crate::file_assoc::AssocHandle>().and_then(|d| d.0.upgrade())).expect("파일 연결 쪽");
    assert!(gpui::VisualTestContext::from_window(h.window, cx).debug_bounds("mdassoc-page").is_some(), "쪽이 대화상자 안에 보인다");
    assert!(cx.read(|cx| v.read(cx).status_for_test()).iter().all(|s| *s == Status::Off));
    cx.update(|cx| v.update(cx, |v, cx| {
        v.set_want(0, true);
        v.set_want(md_studio_files::assoc::GROUPS.len(), true); // 맨 끝 줄 = lumimd:// 프로토콜(파일 묶음 뒤)
        v.apply(cx);
    }));
    let s = cx.read(|cx| v.read(cx).status_for_test());
    let proto = md_studio_files::assoc::GROUPS.len();
    assert_eq!((s[0], s[1], s[proto]), (Status::On, Status::Off, Status::On));
    assert!(mem.get(r"HKCU\Software\Classes\.md\OpenWithProgids", Some("MDStudio.Document.1")).is_some());
    let cmd = mem.get(r"HKCU\Software\Classes\lumimd\shell\open\command", None).unwrap();
    assert!(cmd.ends_with("--uri \"%1\""), "{cmd}");
    cx.update(|cx| v.update(cx, |v, cx| {
        v.set_want(0, false);
        v.set_want(proto, false);
        v.apply(cx);
    }));
    assert!(cx.read(|cx| v.read(cx).status_for_test()).iter().all(|s| *s == Status::Off));
    // 다시 등록하고 [취소](Esc)로 닫아도 레지스트리 쓰기는 남는다(즉시 적용 — 쪽 안 안내와 같다)
    cx.update(|cx| v.update(cx, |v, cx| {
        v.set_want(0, true);
        v.apply(cx);
    }));
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "Esc = [취소]");
    assert!(mem.get(r"HKCU\Software\Classes\.md\OpenWithProgids", Some("MDStudio.Document.1")).is_some(), "취소해도 등록은 남는다");
}

/// 2026-11-07: 설정 > 외부 도구 — 명령 `tools.external`이 설정을 「외부 도구」 쪽으로 열고, 「Pandoc 사용」·경로 칸은 다른 설정처럼
/// [취소]하면 열 때 값으로 되돌아간다(실행 중 값도). 틀린 경로는 쪽 안 오류로 알린다. 도구 메뉴에는 두 항목이 없다.
#[gpui::test]
fn external_tools_page_follows_save_and_cancel(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "tools.external");
    settle(cx, &h);
    assert!(dialog_open(cx, &h));
    let d = cx.read(|cx| cx.global::<crate::ext::settings_ui::SettingsDialogHandle>().0.upgrade().expect("설정 대화상자"));
    assert_eq!(cx.read(|cx| d.read(cx).page_for_test()), crate::ext::settings_ui::Page::Network);
    frame(cx, &h);
    let v = cx.read(|cx| cx.try_global::<crate::external_tools::ToolsHandle>().and_then(|t| t.0.upgrade())).expect("외부 도구 쪽");
    assert!(gpui::VisualTestContext::from_window(h.window, cx).debug_bounds("mdtools-page").is_some(), "쪽이 대화상자 안에 보인다");
    // Pandoc 사용(기본 끔, 2026-11-15)을 켜면 바로 걸리고, [취소]하면 되돌아간다
    assert!(!crate::external_tools::pandoc_enabled(), "기본 끔");
    cx.update(|cx| crate::external_tools::set_use_pandoc(true, cx));
    assert!(crate::external_tools::pandoc_enabled());
    // 틀린 경로는 오류, 설정에 쓰지 않는다
    cx.update(|cx| v.update(cx, |v, cx| v.type_path_for_test("C:/nope/notpandoc.exe", cx)));
    frame(cx, &h);
    assert!(cx.read(|cx| v.read(cx).error_for_test()).is_some(), "틀린 경로 오류");
    assert_eq!(cx.read(|cx| crate::media_prefs::current(cx).tools.pandoc_path), "");
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h), "Esc = [취소]");
    assert!(!crate::external_tools::pandoc_enabled(), "[취소]로 「Pandoc 사용」이 되돌아간다");
    assert!(!cx.read(|cx| crate::media_prefs::current(cx).tools.use_pandoc));
    // 도구 메뉴에서 빠졌고, 명령 자체는 남는다(명령 팔레트)
    for (_, items) in app_menus(cx) {
        for (name, _) in items {
            assert!(!name.contains("파일 연결") && !name.contains("외부 도구"), "메뉴에 남음: {name}");
        }
    }
}
