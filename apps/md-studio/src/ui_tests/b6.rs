//! 6차 B: 개체 편집 HTML 표·캐럿 칸 행/열 넣기. (기록 비교 시험은 2026-11-13 Git 기능과 함께 지웠다)

use super::*;

/// 개체 편집(Ctrl+Enter): 캐럿이 HTML 표 칸 속 그림 위여도 그림 창이 아니라 HTML 표 창이 열린다.
#[gpui::test]
fn edit_object_opens_html_table_before_images(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "<table>\n<tr><td>![그림](a.png)</td><td>b</td></tr>\n</table>\n";
    let at = src.find("그림").unwrap();
    set_text(cx, &h, src, at..at);
    run_command(cx, &h, "edit.edit_object");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "HTML 표 창");
    close_dialog(cx, &h);
    assert_eq!(text(cx), src);
}

/// 캐럿 칸 기준 행 아래·열 오른쪽 넣기(창 없이, 실행 취소 한 번).
#[gpui::test]
fn table_row_and_column_insert_at_caret_cell(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "| a | b |\n| --- | --- |\n| 1 | 2 |\n";
    let at = src.find('1').unwrap();
    set_text(cx, &h, src, at..at);
    run_command(cx, &h, "table.row_below");
    let t = text(cx);
    assert_eq!(t.lines().count(), 4, "{t}");
    assert!(t.lines().nth(3).unwrap().starts_with('|'), "{t}");
    // 캐럿은 새 행 같은 열(첫 칸)
    let e = editor(cx);
    let caret = cx.read(|cx| e.read(cx).selected_range().start);
    let line_of_caret = t[..caret].matches('\n').count();
    assert_eq!(line_of_caret, 3);
    run_command(cx, &h, "table.col_right");
    let t = text(cx);
    assert!(t.lines().all(|l| l.matches('|').count() == 4), "{t}");
    run_command(cx, &h, "edit.undo");
    run_command(cx, &h, "edit.undo");
    assert_eq!(text(cx), src);
}

/// 읽기 전용 탭은 코드가 고치는 명령(표 행 넣기 등 `editor_ops`·삽입 길)도 받지 않는다.
#[gpui::test]
fn read_only_tab_refuses_programmatic_edits(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "| a | b |\n| --- | --- |\n| 1 | 2 |\n";
    let at = src.find('1').unwrap();
    set_text(cx, &h, src, at..at);
    run_command(cx, &h, "view.read_only");
    run_command(cx, &h, "table.row_below");
    assert_eq!(text(cx), src);
    cx.update_window(h.window, |_, window, cx| assert!(!crate::editor_ops::replace_range(0..1, "X", None, window, cx))).unwrap();
    assert_eq!(text(cx), src);
    run_command(cx, &h, "view.read_only");
    run_command(cx, &h, "table.row_below");
    assert_ne!(text(cx), src);
}

#[gpui::test]
fn folder_popup_replaces_the_root_with_a_sibling(cx: &mut TestAppContext) {
    let h = start(cx);
    let w = h.work();
    for d in ["a", "b", ".hidden"] {
        std::fs::create_dir_all(w.join(d)).unwrap();
    }
    cx.update(|cx| crate::explorer::add_folder(w.join("a"), cx));
    let explorer = cx.read(|cx| cx.try_global::<crate::explorer::ExplorerHandle>().and_then(|e| e.0.upgrade())).expect("탐색기");
    let mut popup = None;
    cx.update_window(h.window, |_, window, cx| {
        popup = Some(crate::folder_popup::open(Some(w.join("a")), move |p, cx| crate::explorer::replace_root(Some(p.parent().unwrap().join("a")), p, cx), window, cx));
    })
    .unwrap();
    settle(cx, &h);
    let popup = popup.unwrap();
    assert!(dialog_open(cx, &h));
    assert_eq!(cx.read(|cx| popup.read(cx).test_dir()), Some(w.clone()), "뿌리의 부모에서 연다");
    assert_eq!(cx.read(|cx| popup.read(cx).test_names()), vec!["a", "b"], "숨김 폴더 없이 형제가 보인다");
    assert_eq!(cx.read(|cx| popup.read(cx).choice()), Some(w.join("a")), "지금 뿌리가 골라져 있다");
    cx.update(|cx| popup.update(cx, |p, cx| p.test_key("down", cx)));
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    let roots = cx.read(|cx| explorer.read(cx).roots());
    assert!(roots.contains(&w.join("b")) && !roots.contains(&w.join("a")), "{roots:?}");
}
