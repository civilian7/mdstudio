//! 목차의 「연결된 문서」(2026-11-09): 앞맺음 `links:` 에 적은 문서가 목차 맨 아래 묶음이 되고, 누르면 그 문서를 연다
//! (위키링크와 같은 규칙 — 없으면 「만들까요?」). 연결이 없는 문서에는 묶음이 없다.

use super::*;
use gpui::{Modifiers, MouseButton, VisualTestContext};

fn titles(cx: &mut TestAppContext, h: &Harness) -> Vec<String> {
    frame(cx, h);
    let o = outline(cx);
    cx.read(|cx| o.read(cx).visible_titles())
}

fn click_sel(cx: &mut TestAppContext, h: &Harness, sel: String) {
    frame(cx, h);
    frame(cx, h);
    let at = VisualTestContext::from_window(h.window, cx)
        .debug_bounds(Box::leak(sel.clone().into_boxed_str()))
        .unwrap_or_else(|| panic!("화면에 없음: {sel}"))
        .center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    frame(cx, h);
}

#[gpui::test]
fn linked_documents_group_lists_front_matter_links_and_opens_them(cx: &mut TestAppContext) {
    let h = start(cx);
    // 연결 대상 문서 하나는 있고(같은 폴더), 하나는 없다
    let dir = h.work();
    std::fs::write(dir.join("abc.md"), "# 연결된 글\n").unwrap();
    let home = save_to(cx, &h, "본문.md", "---\nlinks: [abc.md, 없는글.md]\n---\n# 제목\n");
    assert_eq!(home.parent(), Some(dir.as_path()));
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    let o = outline(cx);
    wait_until(cx, "연결된 문서 묶음", |cx| titles(cx, &h).contains(&"@links".to_string()));
    assert_eq!(titles(cx, &h), ["@headings", "제목", "@links", "abc.md", "없는글.md"], "제목 다음, 맨 아래 묶음");
    let rows = cx.read(|cx| o.read(cx).label_texts_for_test());
    assert_eq!(rows.last().map(String::as_str), Some("없는글.md"));
    assert!(rows.iter().any(|r| r.starts_with("연결된 문서") && r.contains("(2)")), "묶음 머리 줄은 항목 수: {rows:?}");

    // 연결을 누르면 그 문서가 열린다(탭이 늘고, 열린 문서 글이 abc.md 의 것)
    let tabs = tab_count(cx);
    let ix = cx.read(|cx| o.read(cx).row_index_of_for_test("abc.md")).expect("abc.md 줄");
    click_sel(cx, &h, format!("md-outline-row-{ix}"));
    wait_until(cx, "연결 문서 열림", |cx| tab_count(cx) == tabs + 1);
    assert_eq!(text(cx), "# 연결된 글\n");
}

#[gpui::test]
fn documents_without_links_have_no_linked_group(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "---\ntitle: 연결 없음\n---\n# 제목\n", 0..0);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    wait_until(cx, "목차", |cx| titles(cx, &h).contains(&"제목".to_string()));
    assert!(!titles(cx, &h).contains(&"@links".to_string()));
}

/// `-- links: [..]` 머리 줄(앞맺음 없이 파일 맨 앞)도 연결로 읽는다.
#[gpui::test]
fn dashed_header_line_makes_linked_documents(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "-- links: [01-readme-oss-project.md]\n\n# 제목\n", 0..0);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    wait_until(cx, "연결된 문서 묶음", |cx| titles(cx, &h).contains(&"@links".to_string()));
    assert_eq!(titles(cx, &h), ["@headings", "제목", "@links", "01-readme-oss-project.md"]);
}

/// 실제 마우스 사건으로 `from` 요소를 `to` 요소 위에 끌어 놓는다. 끄는 도중에 끌기(유령)가 있었는지 돌려준다.
fn drag(cx: &mut TestAppContext, h: &Harness, from: &str, to: &str) -> bool {
    frame(cx, h);
    frame(cx, h);
    let find = |cx: &mut TestAppContext, sel: &str| {
        VisualTestContext::from_window(h.window, cx)
            .debug_bounds(Box::leak(sel.to_string().into_boxed_str()))
            .unwrap_or_else(|| panic!("화면에 없음: {sel}"))
            .center()
    };
    let (a, b) = (find(cx, from), find(cx, to));
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(a, None, Modifiers::none());
    vcx.simulate_mouse_down(a, MouseButton::Left, Modifiers::none());
    let mid = gpui::point(a.x, a.y + (b.y - a.y) * 0.5);
    vcx.simulate_mouse_move(mid, Some(MouseButton::Left), Modifiers::none());
    vcx.simulate_mouse_move(b, Some(MouseButton::Left), Modifiers::none());
    frame(cx, h);
    let dragging = cx.update(|cx| cx.has_active_drag());
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_up(b, MouseButton::Left, Modifiers::none());
    frame(cx, h);
    dragging
}

fn row_sel(cx: &mut TestAppContext, text: &str) -> String {
    let o = outline(cx);
    let ix = cx.read(|cx| o.read(cx).row_index_of_for_test(text)).unwrap_or_else(|| panic!("목차 줄 없음: {text}"));
    format!("md-outline-row-{ix}")
}

fn wait_titles(cx: &mut TestAppContext, h: &Harness, what: &str, want: &[&str]) {
    let want: Vec<String> = want.iter().map(|s| s.to_string()).collect();
    wait_until(cx, what, |cx| titles(cx, h) == want);
}

const LINKED: &str = "---\nlinks:\n  - 03-adr.md\n  - 02-api.md\n  - 01-readme.md\n---\n# 제목\n";

/// (2026-11-12) 연결된 문서를 끌어 다른 연결 위에 놓으면 원문의 연결 줄이 그 앞으로 옮겨진다(맨 끝 빈 자리면 마지막 뒤로).
/// 편집 한 번이라 실행 취소 한 번에 돌아온다. 제목과는 서로 놓을 수 없고, 읽기 전용 탭에서는 옮기지 않는다.
#[gpui::test]
fn dragging_linked_documents_moves_link_lines_and_undoes(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, LINKED, 0..0);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    wait_titles(cx, &h, "연결 셋", &["@headings", "제목", "@links", "03-adr.md", "02-api.md", "01-readme.md"]);
    // 01 을 03 위에 놓으면 03 앞으로 — 끄는 동안 유령이 있다
    let (from, to) = (row_sel(cx, "01-readme.md"), row_sel(cx, "03-adr.md"));
    assert!(drag(cx, &h, &from, &to), "연결 줄은 끌 수 있다");
    assert_eq!(text(cx), "---\nlinks:\n  - 01-readme.md\n  - 03-adr.md\n  - 02-api.md\n---\n# 제목\n");
    wait_titles(cx, &h, "옮긴 순서", &["@headings", "제목", "@links", "01-readme.md", "03-adr.md", "02-api.md"]);
    // 실행 취소 한 번이면 원래대로
    run_command(cx, &h, "edit.undo");
    assert_eq!(text(cx), LINKED);
    wait_titles(cx, &h, "되돌린 순서", &["@headings", "제목", "@links", "03-adr.md", "02-api.md", "01-readme.md"]);
    // 맨 끝 빈 자리에 놓으면 마지막 연결 뒤로
    let from = row_sel(cx, "03-adr.md");
    drag(cx, &h, &from, "md-outline-end");
    assert_eq!(text(cx), "---\nlinks:\n  - 02-api.md\n  - 01-readme.md\n  - 03-adr.md\n---\n# 제목\n");
    wait_titles(cx, &h, "끝으로", &["@headings", "제목", "@links", "02-api.md", "01-readme.md", "03-adr.md"]);
    // 연결을 제목 위에, 제목을 연결 위에 놓아도 아무 일 없음(묶음 밖으로는 못 옮긴다)
    let before = text(cx);
    let (link, head) = (row_sel(cx, "02-api.md"), row_sel(cx, "제목"));
    drag(cx, &h, &link, &head);
    assert_eq!(text(cx), before);
    drag(cx, &h, &head, &link);
    assert_eq!(text(cx), before);
    // 읽기 전용 탭은 옮기지 않는다
    run_command(cx, &h, "view.read_only");
    let (from, to) = (row_sel(cx, "03-adr.md"), row_sel(cx, "02-api.md"));
    drag(cx, &h, &from, &to);
    assert_eq!(text(cx), before, "읽기 전용");
}

/// 연결이 여럿인 줄(`links: [a, b]`)은 끌 수 없고(유령도 없다) 그 위에 놓을 수도 없다. 키 줄(`link: c.md`)은 키 줄끼리만.
#[gpui::test]
fn multi_link_lines_cannot_be_dragged(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "---\nlinks: [a.md, b.md]\nlink: c.md\ntags: x\nLINKS: d.md\n---\n# 제목\n";
    set_text(cx, &h, src, 0..0);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    wait_titles(cx, &h, "연결 넷", &["@headings", "제목", "@links", "a.md", "b.md", "c.md", "d.md"]);
    let (a, c, d) = (row_sel(cx, "a.md"), row_sel(cx, "c.md"), row_sel(cx, "d.md"));
    assert!(!drag(cx, &h, &a, &d), "연결 둘인 줄은 끌기가 시작되지 않는다");
    assert_eq!(text(cx), src);
    drag(cx, &h, &d, &a);
    assert_eq!(text(cx), src, "연결 둘인 줄 위에는 놓을 수 없다");
    // 키 줄끼리는 옮긴다(사이의 다른 키는 제자리)
    assert!(drag(cx, &h, &d, &c));
    assert_eq!(text(cx), "---\nlinks: [a.md, b.md]\nLINKS: d.md\nlink: c.md\ntags: x\n---\n# 제목\n");
}

/// 큰 문서(목차를 쉼 뒤 배경에서 훑는 256 KB 이상)에서도 놓은 뒤 목차가 새 순서를 따라온다.
#[gpui::test]
fn reordered_links_follow_in_large_documents(cx: &mut TestAppContext) {
    let h = start(cx);
    let mut src = String::from("---\nlinks:\n  - x.md\n  - y.md\n---\n");
    while src.len() < 300 * 1024 {
        src.push_str("본문 문단입니다. 제목도 그림도 없는 긴 글.\n");
    }
    set_text(cx, &h, &src, 0..0);
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    wait_titles(cx, &h, "큰 문서 연결", &["@links", "x.md", "y.md"]);
    let (y, x) = (row_sel(cx, "y.md"), row_sel(cx, "x.md"));
    assert!(drag(cx, &h, &y, &x));
    assert!(text(cx).starts_with("---\nlinks:\n  - y.md\n  - x.md\n---\n"));
    wait_titles(cx, &h, "큰 문서 옮긴 순서", &["@links", "y.md", "x.md"]);
}
