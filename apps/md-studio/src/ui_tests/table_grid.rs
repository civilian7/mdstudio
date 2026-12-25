//! 표 편집 창 = 그리드(2026-11-08 사용자 "표편집은 그리드를 사용할 것", `insert::table_grid`).
//!
//! - `table.edit` 로 열면 캐럿 칸에 커서, 머리글 행 + 엑셀 식 열 이름·정렬 표시.
//! - 글자를 치면 칸 편집 → Enter 확정, Alt+Insert 행·Alt+Shift+Insert 열 넣기, Ctrl+V 로 TSV 붙여넣기(모자라면 늘린다),
//!   [확인] = 문서를 한 번에 되쓰기(Ctrl+Z 한 번). 고친 것 없이 Esc = 그대로 닫힘, 고친 뒤 Esc = 버릴지 묻는다.
//! - `\|`·`<br>` 왕복, 창 안 실행 취소, HTML 표의 먹힌 자리 잠금·병합·마크다운 변환 거절, 한글 입력기 조합으로 칸 편집 시작.

use super::*;
use crate::insert::table_grid::{Doc, TableGridEditor, TableGridForTest};
use gpui::EntityInputHandler as _;
use lumi_grid::{CellPos, DataGrid};
use md_studio_insert::table::{Align, Table};

fn view(cx: &mut TestAppContext) -> Entity<TableGridEditor> {
    cx.read(|cx| cx.try_global::<TableGridForTest>().and_then(|g| g.0.upgrade())).expect("표 편집 창")
}

fn grid(cx: &mut TestAppContext) -> Entity<DataGrid> {
    let v = view(cx);
    cx.read(|cx| v.read(cx).grid.clone())
}

fn submit(cx: &mut TestAppContext, h: &Harness) {
    let s = cx.read(|cx| cx.global::<TableGridForTest>().1.clone());
    cx.update_window(h.window, |_, window, cx| s.run(window, cx)).unwrap();
    settle(cx, h);
}

fn cursor(cx: &mut TestAppContext) -> CellPos {
    let g = grid(cx);
    cx.read(|cx| g.read(cx).model().cursor())
}

/// 그리드에 보이는 칸 글.
fn shown(cx: &mut TestAppContext) -> Vec<Vec<String>> {
    let g = grid(cx);
    cx.read(|cx| {
        let m = g.read(cx).model();
        (0..m.row_count()).map(|r| (0..m.column_count()).map(|c| m.cell_text(r, c).text).collect()).collect()
    })
}

fn md(cx: &mut TestAppContext) -> Table {
    let v = view(cx);
    cx.read(|cx| match v.read(cx).doc() {
        Doc::Md(t) => t.clone(),
        Doc::Html(_) => panic!("파이프 표가 아님"),
    })
}

fn select(cx: &mut TestAppContext, h: &Harness, row: usize, col: usize) {
    let g = grid(cx);
    cx.update_window(h.window, |_, window, cx| {
        g.update(cx, |g, cx| {
            g.select_cell(row, col, cx);
            g.focus(window, cx);
        })
    })
    .unwrap();
    frame(cx, h);
}

fn forget(cx: &mut TestAppContext) {
    cx.update(|cx| {
        if cx.has_global::<TableGridForTest>() {
            cx.remove_global::<TableGridForTest>();
        }
    });
}

fn open_at(cx: &mut TestAppContext, h: &Harness, src: &str, caret: usize) {
    forget(cx);
    set_text(cx, h, src, caret..caret);
    run_command(cx, h, "table.edit");
    settle(cx, h);
    assert!(dialog_open(cx, h), "표 편집 창이 열린다");
}

/// 글자를 쳐서 칸 편집 → Enter, 행·열 넣기(키), TSV 붙여넣기 → [확인] = 문서 글이 정확히 이 모양, Ctrl+Z 한 번에 원래대로.
#[gpui::test]
fn markdown_table_edits_in_the_grid_and_writes_back_once(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "앞 글\n\n| 이름 | 값 |\n| --- | --: |\n| 가 | 1 |\n\n뒤 글\n";
    open_at(cx, &h, src, src.find("1 |").unwrap());
    assert_eq!(cursor(cx), CellPos::new(1, 1), "캐럿 칸에 커서");
    let g = grid(cx);
    let (names, labels, heading_focus) = cx.read(|cx| {
        let m = g.read(cx).model();
        (m.columns().iter().map(|c| c.name.clone()).collect::<Vec<_>>(), m.columns().iter().map(|c| c.type_label.clone()).collect::<Vec<_>>(), m.editable)
    });
    assert_eq!(names, ["A", "B"], "열 이름은 엑셀 식 글자");
    assert_eq!(labels, ["", "--:"], "정렬 표시");
    assert!(heading_focus, "칸을 고칠 수 있는 그리드");
    let stack = cx.update_window(h.window, |_, window, _| window.context_stack()).unwrap().iter().map(|c| format!("{c:?}")).collect::<Vec<_>>();
    assert!(stack.iter().any(|c| c.contains("LumiGrid")) && stack.iter().any(|c| c.contains("HelpInsertTable")), "처음 초점은 그리드: {stack:?}");
    assert_eq!(shown(cx), [["이름", "값"], ["가", "1"]]);

    // 글자를 치면 그 글로 편집이 열리고 Enter 가 확정한다(대화상자를 닫지 않는다)
    press(cx, &h, "2 3");
    assert!(cx.read(|cx| g.read(cx).is_editing()), "글자로 칸 편집 시작");
    assert_eq!(cx.read(|cx| g.read(cx).editor_text(cx)).as_deref(), Some("23"));
    press(cx, &h, "enter");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "Enter 는 칸 확정이지 대화상자 확인이 아니다");
    assert_eq!(md(cx).rows[1][1], "23");
    assert!(!cx.read(|cx| g.read(cx).model().has_changes()), "거둔 뒤 편집 표시가 남지 않는다");

    // 행 넣기(Alt+Insert = 아래에 행 추가) → 친 글 → 열 넣기(Alt+Shift+Insert = 오른쪽에 열 추가)
    press(cx, &h, "alt-insert");
    assert_eq!(cursor(cx), CellPos::new(2, 1));
    press(cx, &h, "x enter");
    settle(cx, &h);
    press(cx, &h, "alt-shift-insert");
    assert_eq!(cursor(cx), CellPos::new(2, 2));
    assert_eq!(md(cx).rows, [["이름", "값", ""], ["가", "23", ""], ["", "x", ""]]);

    // 엑셀에서 복사한 2×2 를 (1, 0)에 붙여넣기
    select(cx, &h, 1, 0);
    cx.update(|cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("p\tq\r\nr\ts\r\n".into())));
    press(cx, &h, "secondary-v");
    assert_eq!(md(cx).rows, [["이름", "값", ""], ["p", "q", ""], ["r", "s", ""]]);

    submit(cx, &h);
    assert!(!dialog_open(cx, &h));
    let table = "| 이름 | 값  |     |\n| ---- | --: | --- |\n| p    | q   |     |\n| r    | s   |     |";
    assert_eq!(text(cx), format!("앞 글\n\n{table}\n\n뒤 글\n"));
    focus_editor(cx, &h);
    run_command(cx, &h, "edit.undo");
    assert_eq!(text(cx), src, "Ctrl+Z 한 번");
}

/// `\|`·`<br>` 왕복: 그리드에는 `|`·줄바꿈으로 보이고, 고치지 않은 칸은 원문 그대로 되쓴다. 고친 것 없이 Esc 는 바로 닫는다.
#[gpui::test]
fn pipes_and_line_breaks_round_trip_and_cancel_keeps_text(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "| a | b |\n| --- | --- |\n| x\\|y | 첫<br>둘 |\n";
    open_at(cx, &h, src, 2);
    assert_eq!(cursor(cx), CellPos::new(0, 0));
    let g = grid(cx);
    let cell = |cx: &mut TestAppContext, r, c| cx.read(|cx| lumi_grid::edit_text(&g.read(cx).model().value_at(r, c)));
    assert_eq!(cell(cx, 1, 0), "x|y");
    assert_eq!(cell(cx, 1, 1), "첫\n둘");
    // 고친 것 없이 Esc = 바로 닫힘, 문서 그대로
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert_eq!(text(cx), src);

    // 칸 하나에 `|`와 줄바꿈을 넣고 확인
    open_at(cx, &h, src, 2);
    let g = grid(cx);
    cx.update(|cx| g.update(cx, |g, cx| g.set_cell_text(1, 0, "p|q\nr", cx).unwrap()));
    settle(cx, &h);
    submit(cx, &h);
    let want = Table { rows: vec![vec!["a".into(), "b".into()], vec!["p|q\nr".into(), "첫<br>둘".into()]], aligns: vec![Align::None; 2] }.to_markdown(true);
    assert!(want.contains("p\\|q<br>r") && want.contains("첫<br>둘"), "{want}");
    assert_eq!(text(cx), format!("{want}\n"));
}

/// 창 안 실행 취소: 고쳤다 되돌리면 [확인]해도 되쓰지 않는다. 고친 뒤 Esc 는 버릴지 묻는다(창이 남는다).
#[gpui::test]
fn undo_inside_dialog_and_discard_prompt(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "| a | b |\n| --- | --- |\n| 1 | 2 |\n";
    open_at(cx, &h, src, src.find("1 |").unwrap());
    let g = grid(cx);
    cx.update(|cx| g.update(cx, |g, cx| g.set_cell_text(1, 0, "고침", cx).unwrap()));
    settle(cx, &h);
    assert_eq!(md(cx).rows[1][0], "고침");
    // Delete = 내용 지우기, Ctrl+Z 두 번 = 원래대로, Ctrl+Shift+Z = 다시 실행
    press(cx, &h, "delete");
    assert_eq!(md(cx).rows[1][0], "");
    press(cx, &h, "secondary-z");
    assert_eq!(md(cx).rows[1][0], "고침");
    press(cx, &h, "secondary-z");
    assert_eq!(md(cx).rows[1][0], "1");
    press(cx, &h, "secondary-shift-z");
    assert_eq!(md(cx).rows[1][0], "고침");
    press(cx, &h, "secondary-z");
    // 행 옮기기·정렬(문맥 메뉴와 같은 길)
    let v = view(cx);
    cx.update_window(h.window, |_, window, cx| v.update(cx, |v, cx| v.apply(crate::insert::table_grid::Op::Align(Align::Center), window, cx))).unwrap();
    assert_eq!(md(cx).aligns[0], Align::Center);
    assert_eq!(cx.read(|cx| g.read(cx).model().columns()[0].align), lumi_grid::Align::Center, "칸 글이 그 정렬로 보인다");
    press(cx, &h, "secondary-z");
    assert_eq!(md(cx).aligns[0], Align::None);
    assert!(cx.read(|cx| v.read(cx).is_dirty()));
    // 고쳤다 되돌린 표 = 원래 표 → [확인]해도 되쓰지 않는다
    submit(cx, &h);
    assert_eq!(text(cx), src);

    // 고친 뒤 Esc → 버릴지 묻는 창(표 편집 창은 남는다)
    open_at(cx, &h, src, src.find("1 |").unwrap());
    let g = grid(cx);
    cx.update(|cx| g.update(cx, |g, cx| g.set_cell_text(1, 1, "바꿈", cx).unwrap()));
    settle(cx, &h);
    press(cx, &h, "escape");
    settle(cx, &h);
    assert!(dialog_open(cx, &h), "버릴지 묻는다");
    assert!(cx.read(|cx| cx.try_global::<TableGridForTest>().and_then(|g| g.0.upgrade())).is_some(), "표 편집 창이 남아 있다");
    close_dialog(cx, &h);
    close_dialog(cx, &h);
    assert_eq!(text(cx), src, "버리면 문서 그대로");
}

/// HTML 표: 먹힌 자리는 고칠 수 없고, 범위를 골라 병합, 열 넣기 → 확인 = 편집 한 번. 병합이 있으면 마크다운 표로 바꾸지 않는다.
#[gpui::test]
fn html_table_locks_covered_cells_and_merges_ranges(cx: &mut TestAppContext) {
    let h = start(cx);
    let table = md_studio_insert::table_html::parse("<table><tr><th colspan=\"2\">머리</th></tr><tr><td>a</td><td>b</td></tr><tr><td>c</td><td>d</td></tr></table>").unwrap().to_html();
    let src = format!("앞 글\n\n{table}\n\n뒤 글\n");
    open_at(cx, &h, &src, src.find("머리").unwrap());
    let g = grid(cx);
    assert_eq!(shown(cx)[0], ["머리", "←"], "먹힌 자리는 주인 쪽 표시");
    let r = cx.update(|cx| g.update(cx, |g, cx| g.set_cell_text(0, 1, "x", cx)));
    assert!(matches!(r, Err(lumi_grid::EditRejection::ReadOnlyCell { .. })), "{r:?}");
    let v = view(cx);
    let html = |cx: &mut TestAppContext| {
        cx.read(|cx| match v.read(cx).doc() {
            Doc::Html(t) => t.clone(),
            Doc::Md(_) => panic!("HTML 표가 아님"),
        })
    };
    let select_range = |cx: &mut TestAppContext, a: CellPos, b: CellPos| {
        let g = g.clone();
        cx.update(|cx| {
            g.update(cx, |g, cx| {
                g.update_model(cx, |m| {
                    let mut s = lumi_grid::Selection::cell(a);
                    s.cursor = b;
                    m.selection = s;
                })
            })
        });
    };
    let merge = |cx: &mut TestAppContext| {
        cx.update_window(h.window, |_, window, cx| v.update(cx, |v, cx| v.apply(crate::insert::table_grid::Op::Merge, window, cx))).unwrap();
        settle(cx, &h);
    };
    // (1,0)~(2,0) 범위 병합: 사라질 글(c)이 있으면 먼저 묻는다(묻는 동안은 그대로)
    select_range(cx, CellPos::new(1, 0), CellPos::new(2, 0));
    merge(cx);
    assert_eq!(html(cx).rows[1][0].row_span, 1, "묻는 동안은 그대로");
    close_dialog(cx, &h);
    assert!(cx.read(|cx| cx.try_global::<TableGridForTest>().and_then(|g| g.0.upgrade())).is_some(), "확인 창만 닫혔다");
    // 사라질 글이 없으면 바로 합친다
    cx.update(|cx| g.update(cx, |g, cx| g.set_cell_text(2, 0, "", cx).unwrap()));
    settle(cx, &h);
    select_range(cx, CellPos::new(1, 0), CellPos::new(2, 0));
    merge(cx);
    assert_eq!(html(cx).rows[1][0].row_span, 2);
    assert_eq!(shown(cx)[2][0], "↑");
    // 행 옮기기는 병합이 있으면 거절
    let before = html(cx);
    press(cx, &h, "secondary-alt-down");
    assert_eq!(html(cx), before, "병합이 있으면 행을 옮기지 않는다");
    // 열 넣기(병합을 가르는 자리) → 머리글 병합이 늘어난다
    select(cx, &h, 1, 0);
    press(cx, &h, "alt-shift-insert");
    assert_eq!(html(cx).col_count(), 3);
    // 병합이 있어 마크다운 표로 바꾸기는 거절(창이 남는다)
    cx.update_window(h.window, |_, window, cx| crate::insert::table_grid::convert(v.downgrade(), 0..0, window, cx)).unwrap();
    settle(cx, &h);
    assert!(cx.read(|cx| cx.try_global::<TableGridForTest>().and_then(|g| g.0.upgrade())).is_some());
    submit(cx, &h);
    let after = text(cx);
    assert_ne!(after, src);
    assert!(after.starts_with("앞 글\n\n<table>") && after.ends_with("</table>\n\n뒤 글\n"), "표 바깥은 그대로: {after}");
    assert!(after.contains("colspan=\"3\""), "열을 넣으면 머리글 병합이 늘어난다: {after}");
    focus_editor(cx, &h);
    run_command(cx, &h, "edit.undo");
    assert_eq!(text(cx), src, "Ctrl+Z 한 번");
}

/// 못 읽는 HTML 표(중첩)는 창을 열지 않고 문서도 그대로.
#[gpui::test]
fn broken_html_table_is_left_alone(cx: &mut TestAppContext) {
    let h = start(cx);
    forget(cx);
    let nested = "<table>\n<tr><td><table><tr><td>x</td></tr></table></td></tr>\n</table>\n";
    set_text(cx, &h, nested, 25..25);
    run_command(cx, &h, "edit.edit_object");
    settle(cx, &h);
    assert!(!dialog_open(cx, &h));
    assert!(!cx.read(|cx| cx.has_global::<TableGridForTest>()), "창 모델을 만들지 않았다");
    assert_eq!(text(cx), nested);
}

/// 한글 입력기: 조합이 칸 편집을 연다(전에는 F2 를 먼저 눌러야 했다). 조합 → 확정 → Enter 로 칸에 들어간다.
#[gpui::test]
fn korean_ime_composition_starts_cell_edit(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "| a | b |\n| --- | --- |\n| 1 | 2 |\n";
    open_at(cx, &h, src, src.find("2 |").unwrap());
    let g = grid(cx);
    assert!(!cx.read(|cx| g.read(cx).is_editing()));
    cx.update_window(h.window, |_, window, cx| {
        g.update(cx, |g, cx| {
            assert!(g.accepts_text_input(window, cx), "그리드가 입력기를 켠다");
            g.replace_and_mark_text_in_range(None, "ㅎ", None, window, cx);
        })
    })
    .unwrap();
    assert!(cx.read(|cx| g.read(cx).is_editing()), "첫 조합이 편집을 연다");
    // 다음 그리기 전에 오는 조합·확정도 편집기로 간다
    cx.update_window(h.window, |_, window, cx| {
        g.update(cx, |g, cx| {
            g.replace_and_mark_text_in_range(None, "하", None, window, cx);
            g.replace_text_in_range(None, "한", window, cx);
            g.replace_and_mark_text_in_range(None, "ㄱ", None, window, cx);
            g.replace_and_mark_text_in_range(None, "글", None, window, cx);
            g.replace_text_in_range(None, "글", window, cx);
        })
    })
    .unwrap();
    frame(cx, &h);
    assert_eq!(cx.read(|cx| g.read(cx).editor_text(cx)).as_deref(), Some("한글"));
    press(cx, &h, "enter");
    settle(cx, &h);
    assert_eq!(md(cx).rows[1][1], "한글");
    submit(cx, &h);
    assert!(text(cx).contains("| 1 | 한글 |") || text(cx).contains("한글"), "{}", text(cx));
}
