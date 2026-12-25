//! 메뉴·문맥 메뉴 항목 흐림(2026-11-07, `crate::menu_ctx`): 지금 문맥에서 쓸 수 없는 항목은 흐린다.
//! 판정은 레지스트리 `is_enabled`(메뉴 막대·문맥 메뉴·도구 모음·팔레트가 같은 함수를 쓴다)로 보고, 대표 항목은
//! 실제 메뉴 막대·문맥 메뉴 모양의 흐림 표시까지 본다.

use super::*;
use gpui::{Modifiers, MouseButton, VisualTestContext};

/// 그 명령이 켜져 있는가(레지스트리 판정 — 메뉴 막대·문맥 메뉴와 같은 함수).
fn en(cx: &mut TestAppContext, id: &str) -> bool {
    cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get(id).unwrap_or_else(|| panic!("명령 {id}")).is_enabled(cx))
}

/// 선택 멈춤(0.3초) 뒤 탭 영역이 다시 그려 사본을 새로 뜬다.
fn settle_ctx(cx: &mut TestAppContext, h: &Harness) {
    settle(cx, h);
    frame(cx, h);
}

fn expect(cx: &mut TestAppContext, what: &str, want: &[(&str, bool)]) {
    let bad: Vec<String> = want.iter().filter(|(id, on)| en(cx, id) != *on).map(|(id, on)| format!("{id}: 기대 {on}")).collect();
    assert!(bad.is_empty(), "{what}: {bad:?}");
}

fn put(cx: &mut TestAppContext, h: &Harness, text: &str, select: std::ops::Range<usize>) {
    set_text(cx, h, text, select);
    settle_ctx(cx, h);
}

const DOC: &str = "# 제목\n\n본문 글 한 줄\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n[링크](b.md) 끝\n\n<table>\n<tr><td>x</td></tr>\n</table>\n\n마지막\n";

fn at(s: &str) -> std::ops::Range<usize> {
    let i = DOC.find(s).unwrap_or_else(|| panic!("{s}"));
    i..i
}

/// 문서가 없으면 문서가 필요한 명령은 모두 흐리고, 새 문서·열기는 켜진다.
#[gpui::test]
fn without_documents_document_commands_are_dim(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "file.close");
    settle(cx, &h);
    assert_eq!(tab_count(cx), 0);
    expect(
        cx,
        "문서 없음",
        &[
            ("file.new", true),
            ("file.open", true),
            ("file.save", false),
            ("edit.undo", false),
            ("edit.cut", false),
            ("edit.copy", false),
            ("edit.paste", false),
            ("edit.find", false),
            ("format.bold", false),
            ("insert.table", false),
            ("table.fit", false),
            ("go.line", false),
            ("go.bookmark_toggle", false),
            ("go.follow_link", false),
            ("view.fold_all", false),
            ("ai.edit.proofread", false),
            ("tools.autofix", false),
            ("tabs.close_all", false),
        ],
    );
}

/// 캐럿 자리(평문·선택·표·HTML 표·링크)에 따라 선택·표·링크 명령이 켜지고 꺼진다.
#[gpui::test]
fn caret_context_rules(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    focus_editor(cx, &h);
    put(cx, &h, DOC, at("본문"));
    expect(
        cx,
        "평문 캐럿",
        &[
            ("edit.cut", false),
            ("edit.copy", false),
            ("edit.paste", true),
            ("edit.delete", false),
            ("edit.select_all", true),
            ("edit.extract_note", false),
            ("format.bold", true),
            ("insert.link", true),
            ("table.fit", false),
            ("table.edit", false),
            ("table.copy_tsv", false),
            ("go.follow_link", false),
            ("ai.edit.summarize", false),
            ("ai.edit.proofread", true),
            ("edit.send_to_agent", true),
        ],
    );
    let s = DOC.find("본문").unwrap();
    put(cx, &h, DOC, s..s + "본문 글".len());
    expect(cx, "고른 글", &[("edit.cut", true), ("edit.copy", true), ("edit.extract_note", true), ("ai.edit.summarize", true)]);
    let cell = DOC.find("| 1").unwrap() + 2;
    put(cx, &h, DOC, cell..cell);
    expect(
        cx,
        "표 안",
        &[("table.fit", true), ("table.compact", true), ("table.row_below", true), ("table.col_right", true), ("table.copy_tsv", true), ("table.to_html", true), ("table.edit", true)],
    );
    put(cx, &h, DOC, at("<td>"));
    expect(cx, "HTML 표 안", &[("table.edit", true), ("table.fit", false), ("table.copy_tsv", false)]);
    put(cx, &h, DOC, at("링크"));
    expect(cx, "링크 위", &[("go.follow_link", true), ("table.fit", false)]);
}

/// 읽기 전용: 글을 고치는 명령은 흐리고, 읽기·이동·복사는 그대로다.
#[gpui::test]
fn read_only_dims_write_commands(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    focus_editor(cx, &h);
    let cell = DOC.find("| 1").unwrap() + 2;
    put(cx, &h, DOC, cell..cell + 1);
    press(cx, &h, "x");
    settle_ctx(cx, &h);
    assert!(en(cx, "edit.undo"), "고친 뒤 실행 취소");
    run_command(cx, &h, "view.read_only");
    settle_ctx(cx, &h);
    expect(
        cx,
        "읽기 전용",
        &[
            ("edit.undo", false),
            ("edit.redo", false),
            ("edit.cut", false),
            ("edit.paste", false),
            ("edit.delete", false),
            ("edit.replace", false),
            ("edit.paste_as_code", false),
            ("edit.code_format", false),
            ("format.bold", false),
            ("format.h1", false),
            ("tools.number_headings", false),
            ("tools.autofix", false),
            ("insert.table", false),
            ("insert.image", false),
            ("table.fit", false),
            ("ai.edit.proofread", false),
            ("editor.line_delete", false),
            // 읽기만 하는 것은 그대로
            ("edit.copy", false),
            ("edit.find", true),
            ("edit.select_all", true),
            ("table.copy_tsv", true),
            ("go.line", true),
            ("go.bookmark_toggle", true),
            ("file.save", true),
            ("file.export", true),
            ("view.read_only", true),
        ],
    );
    // 실제 메뉴 막대: 서식 메뉴 항목이 모두 흐림
    cx.update(lumi_shell::refresh_menus);
    frame(cx, &h);
    let format = app_menus(cx).into_iter().find(|(n, _)| n.contains("서식")).expect("서식 메뉴").1;
    let first = format.iter().find(|(n, _)| n.starts_with("굵게")).expect("굵게");
    assert!(first.1, "읽기 전용이면 서식 > 굵게가 흐리다: {format:?}");
    run_command(cx, &h, "view.read_only");
    settle_ctx(cx, &h);
    assert!(en(cx, "format.bold") && en(cx, "edit.undo"), "읽기 전용을 끄면 다시 켜진다");
}

/// 미리보기만 보기: 편집기 명령은 흐리고, 미리보기에서도 뜻이 있는 복사·모두 선택·찾기·내보내기는 켜진다.
#[gpui::test]
fn preview_only_dims_editor_commands(cx: &mut TestAppContext) {
    let h = start(cx);
    put(cx, &h, DOC, at("본문"));
    run_command(cx, &h, "view.mode_preview");
    settle_ctx(cx, &h);
    expect(
        cx,
        "미리보기만",
        &[
            ("format.bold", false),
            ("edit.paste", false),
            ("edit.undo", false),
            ("go.line", false),
            ("go.heading_next", false),
            ("go.bookmark_toggle", false),
            ("view.fold_all", false),
            ("insert.table", false),
            ("edit.copy", true),
            ("edit.select_all", true),
            ("edit.find", true),
            ("edit.find_next", true),
            ("file.export", true),
            ("view.mode_editor", true),
        ],
    );
    // 미리보기 문맥 메뉴: 흐린 항목 없음(복사·모두 선택·찾기·확대·인쇄·내보내기)
    let shape = popup_shape(cx, crate::editor_menu::PREVIEW_POPUP);
    assert!(shape.iter().all(|s| !s.ends_with('~')), "{shape:?}");
    run_command(cx, &h, "view.mode_editor");
    settle_ctx(cx, &h);
    assert!(en(cx, "format.bold") && en(cx, "go.line"));
}

/// 북마크: 없으면 다음·이전·모두 지우기·번호 이동이 흐리고, 달면 켜진다.
#[gpui::test]
fn bookmark_commands_follow_bookmarks(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    focus_editor(cx, &h);
    put(cx, &h, "l0\nl1\nl2\n", 0..0);
    expect(cx, "북마크 없음", &[("go.bookmark_toggle", true), ("go.bookmark_next", false), ("go.bookmark_prev", false), ("go.bookmark_clear", false), ("go.bookmark_goto_1", false), ("go.bookmark_set_1", true)]);
    run_command(cx, &h, "go.bookmark_toggle");
    frame(cx, &h);
    expect(cx, "북마크 1", &[("go.bookmark_next", true), ("go.bookmark_prev", true), ("go.bookmark_clear", true), ("go.bookmark_goto_1", true), ("go.bookmark_goto_2", false)]);
    // 실제 거터 문맥 메뉴 모양도 같은 판정
    let shape = popup_shape(cx, crate::editor_region_menu::GUTTER_POPUP);
    assert!(shape.iter().any(|s| s.starts_with("다음 북마크") && !s.ends_with('~')), "{shape:?}");
    run_command(cx, &h, "go.bookmark_clear");
    frame(cx, &h);
    expect(cx, "모두 지움", &[("go.bookmark_next", false), ("go.bookmark_clear", false), ("go.bookmark_goto_1", false)]);
    let shape = popup_shape(cx, crate::editor_region_menu::GUTTER_POPUP);
    assert!(shape.iter().any(|s| s.starts_with("다음 북마크") && s.ends_with('~')), "{shape:?}");
}

/// 실행 취소·다시 실행은 그 기록이 있을 때만.
#[gpui::test]
fn undo_redo_follow_history(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    focus_editor(cx, &h);
    settle_ctx(cx, &h);
    expect(cx, "새 문서", &[("edit.undo", false), ("edit.redo", false)]);
    press(cx, &h, "a b");
    settle_ctx(cx, &h);
    expect(cx, "고친 뒤", &[("edit.undo", true), ("edit.redo", false)]);
    press(cx, &h, "secondary-z");
    settle_ctx(cx, &h);
    assert!(en(cx, "edit.redo"), "되돌린 뒤 다시 실행");
    // 실제 편집기 문맥 메뉴 모양
    let shape = popup_shape(cx, crate::editor_menu::EDITOR_POPUP);
    assert!(shape.iter().any(|s| s.starts_with("다시 실행") && !s.ends_with('~')), "{shape:?}");
    assert!(shape.iter().any(|s| s.starts_with("잘라내기") && s.ends_with('~')), "고른 글 없으면 잘라내기 흐림: {shape:?}");
}

/// 탭 수·나뉨.
#[gpui::test]
fn tabs_split_and_tab_count(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    settle_ctx(cx, &h);
    expect(cx, "탭 하나", &[("go.next_document", false), ("tabs.close_others", false), ("tabs.close_right", false), ("tabs.close_all", true), ("view.unsplit", false)]);
    run_command(cx, &h, "view.split_right");
    settle_ctx(cx, &h);
    assert!(en(cx, "view.unsplit"), "나눈 뒤 나누기 해제");
    run_command(cx, &h, "view.unsplit");
    settle_ctx(cx, &h);
    assert!(!en(cx, "view.unsplit"));
    save_to(cx, &h, "둘.md", "# 둘\n");
    settle_ctx(cx, &h);
    assert_eq!(tab_count(cx), 2);
    expect(cx, "탭 둘", &[("go.next_document", true), ("tabs.close_others", true)]);
}

/// 편집기 본체 오른쪽 누르기: 누른 자리(표 안)를 바로 반영해 문맥 메뉴를 만든다(탭 영역이 다시 그리기 전에도) — 패닉 없음.
#[gpui::test]
fn editor_popup_uses_clicked_caret(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    focus_editor(cx, &h);
    put(cx, &h, DOC, at("본문"));
    assert!(!en(cx, "table.fit"));
    // 캐럿을 표 안으로 옮기고 멈춤을 기다리지 않은 채 메뉴를 만든다(오른쪽 누르기 = 그 자리로 캐럿)
    let e = editor(cx);
    let cell = DOC.find("| 1").unwrap() + 2;
    cx.update(|cx| e.update(cx, |e, cx| e.set_selected_range(cell..cell, cx)));
    // 탭 영역이 다시 그리기 전(옛 사본)을 흉내 내고, 문맥 메뉴 채우기가 쓰는 동기화만으로 바로잡히는지
    let stale = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let mut s = crate::area::docs_state(cx);
            s.caret = Default::default();
            cx.set_global(s);
        })
    };
    stale(cx);
    assert!(!en(cx, "table.fit"), "옛 사본");
    cx.update(|cx| crate::menu_ctx::sync_from_pane(&e, cx));
    assert!(en(cx, "table.fit"), "누른 칸에서 다시 뜬다");
    stale(cx);
    let pt = cx.read(|cx| e.read(cx).range_to_bounds(&(cell..cell))).expect("캐럿 자리").center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(pt, None, Modifiers::none());
    vcx.simulate_mouse_down(pt, MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(pt, MouseButton::Right, Modifiers::none());
    vcx.run_until_parked();
    frame(cx, &h);
    assert!(en(cx, "table.fit"), "문맥 메뉴를 열 때 누른 자리(표 안)를 반영");
    // 표 명령은 누른 자리 묶음(표)에 있다(src/editor_spot_menu.rs)
    let shape = popup_shape(cx, crate::editor_spot_menu::TABLE_POPUP);
    assert!(shape.iter().any(|s| s.starts_with("표 맞추기") && !s.ends_with('~')), "{shape:?}");
}

/// 성능: 큰 문서에서 한 덩어리 안 캐럿 이동·타자는 메뉴 사본을 바꾸지 않는다(메뉴를 다시 만들지 않는다).
#[gpui::test]
fn caret_moves_do_not_rebuild_menus(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    focus_editor(cx, &h);
    let mut big = String::new();
    for i in 0..20_000 {
        big.push_str(&format!("문단 {i} 글 글 글\n\n"));
    }
    put(cx, &h, &big, 0..0);
    press(cx, &h, "a");
    settle_ctx(cx, &h);
    let changes = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let c = changes.clone();
    let _sub = cx.update(|cx| cx.observe_global::<crate::area::DocsState>(move |_| c.set(c.get() + 1)));
    let t0 = std::time::Instant::now();
    for _ in 0..30 {
        press(cx, &h, "down");
        press(cx, &h, "b");
    }
    settle_ctx(cx, &h);
    let took = t0.elapsed();
    eprintln!("큰 문서 캐럿 이동·타자 60번: 사본 바뀜 {}번, {took:?}", changes.get());
    assert_eq!(changes.get(), 0, "평문 안 캐럿 이동·타자는 메뉴 판정을 바꾸지 않는다");
}

/// 전수 표(검토용): 메뉴 막대·문맥 메뉴·도구 모음에 놓인 모든 명령의 흐림 판정을 대표 문맥별로 찍는다.
/// `cargo test -p md-studio --bin MDStudio dump_menu_enabled -- --ignored --nocapture`
/// 열: 평문 · 선택 · 표 · 링크 · 읽기전용(표) · 미리보기만 (O = 켬, . = 흐림). 문서 없음은 `without_documents_document_commands_are_dim`.
#[gpui::test]
#[ignore]
fn dump_menu_enabled(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    focus_editor(cx, &h);
    let ids: Vec<String> = cx.read(|cx| {
        lumi_shell::ActionRegistry::global(cx)
            .specs()
            .iter()
            .filter(|s| s.menu_placements().next().is_some() || !s.popup_placements().is_empty() || s.toolbar_placement().is_some())
            .map(|s| s.id().to_string())
            .collect()
    });
    let snap = |cx: &mut TestAppContext| ids.iter().map(|id| en(cx, id)).collect::<Vec<bool>>();
    let s = DOC.find("본문").unwrap();
    let cell = DOC.find("| 1").unwrap() + 2;
    put(cx, &h, DOC, at("본문"));
    let plain = snap(cx);
    put(cx, &h, DOC, s..s + "본문 글".len());
    let sel = snap(cx);
    put(cx, &h, DOC, cell..cell);
    let table = snap(cx);
    put(cx, &h, DOC, at("링크"));
    let link = snap(cx);
    put(cx, &h, DOC, cell..cell);
    run_command(cx, &h, "view.read_only");
    settle_ctx(cx, &h);
    let ro = snap(cx);
    run_command(cx, &h, "view.read_only");
    run_command(cx, &h, "view.mode_preview");
    settle_ctx(cx, &h);
    let preview = snap(cx);
    run_command(cx, &h, "view.mode_editor");
    let o = |b: bool| if b { "O" } else { "." };
    for (i, id) in ids.iter().enumerate() {
        println!("EN\t{id}\t{}{}{}{}{}{}", o(plain[i]), o(sel[i]), o(table[i]), o(link[i]), o(ro[i]), o(preview[i]));
    }
}

/// 「할 거리가 있을 때만」 켜지는 명령(2026-11-13 사용자: 찾은 적이 없는데 다음 찾기가 켜져 있었다): 다음·이전 찾기는 찾을 글이
/// 있을 때, 마지막 편집 위치로는 고친 뒤에, 다음·이전 제목은 제목 줄이 있을 때, 저장은 고친 문서(또는 파일 없는 새 문서)에서.
#[gpui::test]
fn commands_wait_for_something_to_do(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    focus_editor(cx, &h);
    put(cx, &h, "본문만 있는 글
", 0..0);
    expect(cx, "찾기 전·제목 없음", &[("edit.find_next", false), ("edit.find_previous", false), ("go.heading_next", false), ("go.heading_prev", false), ("tools.number_headings", false)]);
    // 찾을 글을 넣으면 다음·이전 찾기가 켜지고, 지우면 꺼진다
    let e = editor(cx);
    cx.update(|cx| e.update(cx, |s, cx| s.set_search_query("본문", true, cx)));
    settle_ctx(cx, &h);
    expect(cx, "찾을 글 있음", &[("edit.find_next", true), ("edit.find_previous", true)]);
    cx.update(|cx| e.update(cx, |s, cx| s.set_search_query("", true, cx)));
    settle_ctx(cx, &h);
    expect(cx, "찾을 글 지움", &[("edit.find_next", false)]);
    // 제목 줄이 생기면 다음·이전 제목이 켜진다
    put(cx, &h, "# 제목

본문
", 0..0);
    expect(cx, "제목 있음", &[("go.heading_next", true), ("go.heading_prev", true), ("tools.number_headings", true)]);
    // 모두 저장은 수정된 문서가 있을 때만
    assert_eq!(en(cx, "file.save_all"), cx.read(|cx| crate::area::docs_state(cx).any_dirty));
}

/// 본문 팝업: 표·선택이 필요한 항목은 해당할 때만 보이고(감춤), 붙여넣기는 늘 보이되 클립보드가 비면 흐리다.
#[gpui::test]
fn body_popup_hides_inapplicable_items(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "plain text\n\n| a | b |\n|---|---|\n| 1 | 2 |\n", 0..0);
    frame(cx, &h);
    settle(cx, &h);
    let shape = |cx: &mut TestAppContext| popup_shape(cx, crate::editor_menu::EDITOR_POPUP).join("|");
    let plain = shape(cx);
    assert!(!plain.contains("표 맞추기") && !plain.contains("표 압축"), "표 밖에서는 감춘다: {plain}");
    assert!(!plain.contains("삭제(") && !plain.contains("새 문서로"), "선택이 없으면 삭제·새 문서로를 감춘다: {plain}");
    assert!(plain.contains("붙여넣기("), "붙여넣기는 늘 보인다: {plain}");
    assert!(plain.contains("잘라내기("), "잘라내기는 자리를 지킨다: {plain}");
}

/// 미리보기 문맥 메뉴: 복사는 미리보기에서 고른 글이 있을 때만, 다음·이전 찾기는 찾은 곳이 있을 때만 켜진다(없으면 흐림).
#[gpui::test]
fn preview_popup_dims_copy_and_find_steps_without_selection_or_matches(cx: &mut TestAppContext) {
    let h = start(cx);
    put(cx, &h, DOC, at("본문"));
    run_command(cx, &h, "view.mode_preview");
    settle_ctx(cx, &h);
    let dim = |cx: &mut TestAppContext, label: &str| -> bool {
        let shape = popup_shape(cx, crate::editor_menu::PREVIEW_POPUP);
        shape.iter().find(|s| s.starts_with(label)).unwrap_or_else(|| panic!("{label} 없음: {shape:?}")).ends_with('~')
    };
    cx.update(|cx| crate::editor_menu::set_preview_menu_for_test(false, false, cx));
    assert!(dim(cx, "복사"), "고른 글이 없으면 복사는 흐리다");
    assert!(dim(cx, "다음 찾기") && dim(cx, "이전 찾기"), "찾은 곳이 없으면 다음·이전은 흐리다");
    assert!(!dim(cx, "모두 선택"), "모두 선택은 늘 켜진다");
    cx.update(|cx| crate::editor_menu::set_preview_menu_for_test(true, true, cx));
    assert!(!dim(cx, "복사") && !dim(cx, "다음 찾기") && !dim(cx, "이전 찾기"));
}