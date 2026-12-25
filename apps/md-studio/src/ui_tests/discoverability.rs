//! 발견성(2026-11-07): 열 블록·여러 캐럿·줄·대소문자 명령이 메뉴 막대에 보이고, 열 블록 선택 모드를 켜면 수정 키 없는
//! 실제 마우스 끌기가 열 블록이 되며(상태 표시줄 칩), 도움말 단축키 목록에 「제스처와 숨은 기능」 구역이 있다.

use super::*;
use gpui::{Modifiers, MouseButton, Pixels, VisualTestContext, point, px};

/// 메뉴 막대 한 메뉴에서 하위 메뉴 `[제목]` 아래 항목 이름들.
fn submenu_items(menu: &[(String, bool)], title_starts: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside: Option<usize> = None;
    for (raw, _) in menu {
        let depth = raw.len() - raw.trim_start().len();
        let item = raw.trim_start();
        match inside {
            Some(d) if depth > d => out.push(item.to_string()),
            Some(_) => inside = None,
            None => {}
        }
        if inside.is_none() && item.starts_with('[') && item.trim_start_matches('[').starts_with(title_starts) {
            inside = Some(depth);
        }
    }
    out
}

#[gpui::test]
fn edit_menu_has_no_table_lines_selection_submenus(cx: &mut TestAppContext) {
    let h = start(cx);
    cx.update(lumi_shell::refresh_menus);
    frame(cx, &h);
    let menus = app_menus(cx);
    let edit = &menus.iter().find(|(n, _)| n.starts_with("편집")).expect("편집 메뉴").1;
    // 편집 메뉴의 표 ▸ · 줄 ▸ · 선택 ▸ · 대/소문자 바꾸기 ▸ 는 뺐다(2026-11-12 사용자) — 하위 메뉴가 없다.
    // 자주 쓰는 줄 명령·목록 단계·줄 주석·열 블록 선택 모드만 편집 메뉴에 바로 있다(같은 날 되살림)
    assert!(!edit.iter().any(|(i, _)| i.starts_with('[')), "편집 메뉴에 하위 메뉴가 없다: {edit:?}");
    for name in ["줄 복제", "줄 지우기", "줄 위로 옮기기", "줄 아래로 옮기기", "들여쓰기", "내어쓰기", "줄 주석 켜기/끄기", "열 블록 선택 모드"] {
        assert!(edit.iter().any(|(i, _)| i.starts_with(name)), "편집 메뉴에 {name}: {edit:?}");
    }
    // 찾기·바꾸기는 검색 메뉴로(예전 이동 메뉴와 병합)
    assert!(!edit.iter().any(|(i, _)| i.starts_with("찾기") || i.starts_with("바꾸기")), "{edit:?}");
    let search = &menus.iter().find(|(n, _)| n.starts_with("검색")).expect("검색 메뉴").1;
    for name in ["찾기", "바꾸기", "다음 찾기", "이전 찾기", "파일에서 찾기", "줄로 이동", "다음 제목", "북마크 설정/해제"] {
        assert!(search.iter().any(|(i, _)| i.starts_with(name)), "검색 메뉴에 {name}: {search:?}");
    }
    cx.read(|cx| {
        let reg = lumi_shell::ActionRegistry::global(cx);
        for id in ["table.edit", "table.fit", "table.to_html", "editor.delete_to_line_end", "editor.select_word", "editor.upper_case"] {
            let s = reg.get(id).unwrap_or_else(|| panic!("{id}"));
            assert!(s.menu_placement().is_none(), "{id} 는 메뉴 막대에 없다");
        }
    });
    let view = &menus.iter().find(|(n, _)| n.starts_with("보기")).expect("보기 메뉴").1;
    let display = submenu_items(view, "편집기 표시");
    assert!(!display.iter().any(|i| i.starts_with("열 블록 선택 모드")), "열 블록 모드는 보기 메뉴에 두지 않는다: {display:?}");
    let go = &menus.iter().find(|(n, _)| n.starts_with("검색")).expect("검색 메뉴").1;
    assert!(go.iter().any(|(i, _)| i.starts_with("짝으로 이동")), "{go:?}");
    // 레지스트리: 같은 명령 ID·같은 키(SQLStudio 와 같은 키)
    cx.read(|cx| {
        let reg = lumi_shell::ActionRegistry::global(cx);
        for (id, key) in [
            ("editor.select_next_occurrence", "alt-j"),
            ("editor.unselect_occurrence", "alt-shift-j"),
            ("editor.select_all_occurrences", "ctrl-alt-j"),
            ("editor.add_carets_to_line_ends", "alt-shift-g"),
        ] {
            let s = reg.get(id).unwrap_or_else(|| panic!("{id}"));
            assert!(s.keys().iter().any(|k| k.keystrokes == key), "{id} 키 {key}");
        }
    });
}

/// 열 블록 선택 모드: 켜면 수정 키 없는 실제 끌기가 줄마다 같은 폭의 열 블록, 상태 표시줄 칩, Esc 뒤에도 모드 유지, 끄면 보통 선택.
#[gpui::test]
fn column_mode_plain_drag_selects_a_block(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    if !cx.read(|cx| lumi_shell::shell_prefs(cx).layout.statusbar) {
        run_command(cx, &h, "view.statusbar");
    }
    set_text(cx, &h, "abcdef\nabcdef\nabcdef\nabcdef\n", 0..0);
    focus_editor(cx, &h);
    frame(cx, &h);
    let e = editor(cx);
    let g = cx.read(|cx| e.read(cx).text_geometry()).expect("기하");
    let at = |row: usize, col: usize| {
        point(g.text_left + g.cell_width * col as f32 + px(1.), g.viewport.origin.y + g.line_height * (row as f32 + 0.5))
    };
    let drag = |cx: &mut TestAppContext, from: gpui::Point<Pixels>, to: gpui::Point<Pixels>| {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        vcx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        frame(cx, &h);
    };
    let ranges = |cx: &mut TestAppContext| {
        let mut v: Vec<(usize, usize)> = cx.read(|cx| e.read(cx).caret_ranges()).into_iter().map(|r| (r.start, r.end)).collect();
        v.sort();
        v
    };
    let chip = |cx: &mut TestAppContext| VisualTestContext::from_window(h.window, cx).debug_bounds("md-status-column");

    // 꺼져 있으면 보통 끌기 = 한 덩어리
    drag(cx, at(0, 1), at(2, 4));
    assert_eq!(ranges(cx).len(), 1, "모드 끔: {:?}", ranges(cx));
    assert!(chip(cx).is_none(), "모드 끔이면 칩 없음");

    run_command(cx, &h, "editor.column_mode");
    frame(cx, &h);
    assert!(cx.read(crate::manage::selection_cmds::column_mode));
    assert!(cx.read(|cx| e.read(cx).column_mode()), "열린 편집기에 걸린다");
    assert!(chip(cx).is_some(), "켜면 상태 표시줄 칩");
    drag(cx, at(0, 1), at(2, 4));
    let r = ranges(cx);
    assert_eq!(r.len(), 3, "열 블록 3줄: {r:?}");
    assert!(r.iter().all(|(s, e)| e > s) && r.iter().all(|(s, e)| e - s == r[0].1 - r[0].0), "줄마다 같은 폭: {r:?}");
    assert!(cx.read(|cx| e.read(cx).has_column_block()));

    // Esc: 블록만 끝나고 모드는 그대로
    press(cx, &h, "escape");
    assert_eq!(ranges(cx).len(), 1);
    assert!(cx.read(crate::manage::selection_cmds::column_mode), "Esc 뒤에도 모드 유지");

    // 칩을 누르면 끈다 → 보통 끌기
    let c = chip(cx).expect("칩").center();
    VisualTestContext::from_window(h.window, cx).simulate_click(c, Modifiers::none());
    frame(cx, &h);
    assert!(!cx.read(crate::manage::selection_cmds::column_mode), "칩 누르기 = 끔");
    assert!(cx.read(|cx| !e.read(cx).column_mode()));
    drag(cx, at(0, 1), at(2, 4));
    assert_eq!(ranges(cx).len(), 1, "다시 보통 선택: {:?}", ranges(cx));
}

/// 메뉴에서 부른 여러 캐럿 명령이 지금 편집기에 일한다(다음 같은 단어 → 모두 → 선택한 줄마다 캐럿).
#[gpui::test]
fn caret_commands_work_from_the_menu(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "foo bar foo\nfoo\n", 0..0);
    focus_editor(cx, &h);
    let e = editor(cx);
    let count = |cx: &mut TestAppContext| cx.read(|cx| e.read(cx).caret_ranges().len());
    run_command(cx, &h, "editor.select_next_occurrence");
    run_command(cx, &h, "editor.select_next_occurrence");
    assert_eq!(count(cx), 2, "다음 같은 단어 두 번 = 두 곳");
    run_command(cx, &h, "editor.select_all_occurrences");
    assert_eq!(count(cx), 3, "같은 단어 모두 = 세 곳");
    set_text(cx, &h, "a\nb\nc\n", 0.."a\nb\nc".len());
    run_command(cx, &h, "editor.add_carets_to_line_ends");
    assert_eq!(count(cx), 3, "선택한 줄마다 캐럿");
    // 키로도(Alt+J)
    set_text(cx, &h, "x y x", 0..0);
    focus_editor(cx, &h);
    press(cx, &h, "alt-j");
    press(cx, &h, "alt-j");
    assert_eq!(count(cx), 2, "Alt+J 두 번");
}

/// 도움말 > 단축키 목록 부록에 「제스처와 숨은 기능」 구역과 열 블록·여러 캐럿 줄(지금 키맵의 키)이 있다.
#[gpui::test]
fn shortcuts_page_has_gestures_section(cx: &mut TestAppContext) {
    let _h = start(cx);
    let md = cx.read(crate::ext::help::shortcuts_page);
    assert!(md.contains("## 제스처와 숨은 기능"), "{md}");
    let section: String = md.split("## 제스처와 숨은 기능").nth(1).unwrap().split("\n## ").next().unwrap().to_string();
    // 수식 키 이름·키 표기는 이 OS 것(맥 Option·⌥J)
    let drag = format!("{}+Shift+끌기", if cfg!(target_os = "macos") { "Option" } else { "Alt" });
    let next = key_display(&cmd_key(cx, "editor.select_next_occurrence"));
    for want in ["열 블록", "여러 커서", drag.as_str(), "열 블록 선택 모드", next.as_str(), "링크 따라가기", "북마크", "명령 팔레트", "더블클릭"] {
        assert!(section.contains(want), "구역에 {want}: {section}");
    }
    // 키가 비지 않았다(명령 ID → 지금 키)
    assert!(!section.contains("—"), "키를 못 찾은 줄: {section}");
    // 키를 바꾸면 표도 바뀐다
    cx.update(|cx| {
        let mut ov = lumi_shell::keymap::current_overrides(cx);
        ov.bindings.insert("editor.select_next_occurrence".into(), vec!["ctrl-alt-f11".into()]);
        lumi_shell::keymap::apply_overrides(cx, ov);
    });
    let md = cx.read(crate::ext::help::shortcuts_page);
    let section = md.split("## 제스처와 숨은 기능").nth(1).unwrap().split("\n## ").next().unwrap().to_string();
    assert!(!section.contains(&format!("`{next}`")), "바꾼 키가 반영된다: {section}");
}

/// 본문 문맥 메뉴: 하위 메뉴(줄 ▸·선택 ▸)가 없고(2026-11-13 풀어 놓음), 찾기·줄 복제·줄 지우기는 고른 글이 없어도 늘 보이며,
/// 공통 묶음 안 접근 키가 겹치지 않는다. 여러 캐럿 항목은 누른 자리 선택 묶음에 있다.
#[gpui::test]
fn editor_popup_has_no_submenus_and_keeps_line_items(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    for sel in [0..0, 0..3] {
        set_text(cx, &h, "foo bar\nfoo\n", sel.clone());
        focus_editor(cx, &h);
        frame(cx, &h);
        let shape = popup_shape(cx, "md_editor");
        assert!(!shape.iter().any(|l| l.trim_start().starts_with('[')), "{sel:?}: 하위 메뉴 없음 {shape:?}");
        for want in ["찾기", "줄 복제", "줄 지우기"] {
            assert!(shape.iter().any(|l| l.starts_with(want)), "{sel:?}: {want} {shape:?}");
        }
        let keys: Vec<char> = shape.iter().filter(|l| l.as_str() != "---").filter_map(|l| access_key_of(l.trim_end_matches(" ~"))).collect();
        let mut sorted = keys.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len(), "접근 키 겹침: {shape:?}");
    }
    let sel = popup_shape(cx, crate::editor_spot_menu::SELECTION_POPUP);
    assert!(sel.iter().any(|l| l.starts_with("같은 단어 모두 선택")) && sel.iter().any(|l| l.starts_with("선택한 줄마다 커서")), "{sel:?}");
}
