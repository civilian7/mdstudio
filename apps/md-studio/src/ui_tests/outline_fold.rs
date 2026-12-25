//! 목차 접기(2026-11-07): 제목 앞 ▸/▾ 로 접고 펴기, 탭마다 기억(제목 정체성 키)·세션 왕복, 캐럿이 다른 제목으로 옮겨 간
//! 순간의 자동 펼침(사용자가 방금 접은 제목 안에서는 두기), 머리 줄 모두 접기/펼치기, ←/→ 키, 접힌 절 끌어 옮기기.

use super::*;
use gpui::{Bounds, Modifiers, MouseButton, Pixels, VisualTestContext};
use lumi_i18n::t;

/// 줄(목차 묶음 머리 줄 0 다음): A(1) A1(2) A2(3) B(4) B1(5) — 원문 줄은 0·1·3·4·5.
const DOC: &str = "# A\n## A1\n본문\n## A2\n# B\n## B1\n";

fn bounds(cx: &mut TestAppContext, h: &Harness, sel: &str) -> Option<Bounds<Pixels>> {
    frame(cx, h);
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(Box::leak(sel.to_string().into_boxed_str()))
}

fn click(cx: &mut TestAppContext, h: &Harness, sel: &str) {
    let at = bounds(cx, h, sel).unwrap_or_else(|| panic!("화면에 없음: {sel}")).center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(at, None, Modifiers::none());
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    frame(cx, h);
}

/// 실제 마우스 사건으로 `from` 요소를 `to` 요소 위에 끌어 놓는다.
fn drag(cx: &mut TestAppContext, h: &Harness, from: &str, to: &str) {
    let a = bounds(cx, h, from).unwrap_or_else(|| panic!("화면에 없음: {from}")).center();
    let b = bounds(cx, h, to).unwrap_or_else(|| panic!("화면에 없음: {to}")).center();
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_move(a, None, Modifiers::none());
    vcx.simulate_mouse_down(a, MouseButton::Left, Modifiers::none());
    let mid = gpui::point(a.x, a.y + (b.y - a.y) * 0.5);
    vcx.simulate_mouse_move(mid, Some(MouseButton::Left), Modifiers::none());
    vcx.simulate_mouse_move(b, Some(MouseButton::Left), Modifiers::none());
    frame(cx, h);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_up(b, MouseButton::Left, Modifiers::none());
    frame(cx, h);
}

/// 보이는 목차 줄(그린 뒤).
fn visible(cx: &mut TestAppContext, h: &Harness) -> Vec<String> {
    frame(cx, h);
    let o = outline(cx);
    cx.read(|cx| o.read(cx).visible_titles())
}

fn show_outline(cx: &mut TestAppContext, h: &Harness) {
    cx.update(|cx| lumi_shell::show_tool(cx, crate::outline::OUTLINE_TAB));
    frame(cx, h);
}

/// 목차가 `want`를 보일 때까지(배경 훑기) 기다린다.
fn wait_visible(cx: &mut TestAppContext, h: &Harness, what: &str, want: &[&str]) {
    let want: Vec<String> = want.iter().map(|s| s.to_string()).collect();
    wait_until(cx, what, |cx| visible(cx, h) == want);
}

fn folds(cx: &mut TestAppContext) -> Vec<String> {
    let t = active_tab(cx);
    cx.read(|cx| t.read(cx).files.outline_folds.iter().cloned().collect())
}

/// 캐럿을 원문 줄 `line` 처음으로(글은 그대로).
fn caret_to_line(cx: &mut TestAppContext, h: &Harness, line: usize) {
    let at = crate::outline::line_offset(&text(cx), line);
    let e = editor(cx);
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    frame(cx, h);
}

fn caret_line(cx: &mut TestAppContext) -> usize {
    let (t, at) = (text(cx), { let e = editor(cx); cx.read(|cx| e.read(cx).cursor()) });
    t[..at].matches('\n').count()
}

/// 화살표 칸: 하위가 있는 제목만 화살표, 없는 줄도 같은 폭 빈 칸(들여쓰기가 맞다). 누르면 접히고(하위 제목 숨김) 다시 누르면 편다.
/// 접힘은 탭마다 따로 기억한다(탭을 옮겨 다녀와도 그대로).
#[gpui::test]
fn chevron_folds_and_each_tab_keeps_its_folds(cx: &mut TestAppContext) {
    let h = start(cx);
    show_outline(cx, &h);
    set_text(cx, &h, DOC, 0..0);
    wait_visible(cx, &h, "처음 목차", &["@headings", "A", "A1", "A2", "B", "B1"]);
    // 칸 크기·자리: 화살표가 없는 A1 도 같은 폭 칸이 있고, 한 단 깊으면 칸 한 개만큼 오른쪽
    let (f0, f1) = (bounds(cx, &h, "md-outline-fold-1").unwrap(), bounds(cx, &h, "md-outline-fold-2").unwrap());
    let r0 = bounds(cx, &h, "md-outline-row-1").unwrap();
    assert_eq!(f0.size, f1.size, "화살표 칸은 줄마다 같은 크기");
    assert!((f1.origin.x - f0.origin.x - f0.size.width).abs() < gpui::px(0.5), "한 단 = 칸 폭: {:?} {:?}", f0, f1);
    assert!(f0.size.height <= r0.size.height && f0.origin.y >= r0.origin.y, "칸이 줄 안에");
    click(cx, &h, "md-outline-fold-1");
    assert_eq!(visible(cx, &h), ["@headings", "A", "B", "B1"], "A 의 하위가 빠진다");
    assert_eq!(folds(cx), ["1:0:A"]);
    // 다른 탭: 그 탭은 접힘 없음
    run_command(cx, &h, "file.new");
    set_text(cx, &h, "# X\n## X1\n", 0..0);
    wait_visible(cx, &h, "새 탭 목차", &["@headings", "X", "X1"]);
    let a = area(cx);
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.select(0, window, cx))).unwrap();
    wait_visible(cx, &h, "돌아오면 접힌 채", &["@headings", "A", "B", "B1"]);
    click(cx, &h, "md-outline-fold-1");
    assert_eq!(visible(cx, &h), ["@headings", "A", "A1", "A2", "B", "B1"], "다시 누르면 편다");
    assert!(folds(cx).is_empty());
}

/// 세션: 접힘이 `session.json`(`outlineFolds`)에 실리고 되살리면 그대로 접혀 있다.
#[gpui::test]
fn outline_folds_survive_session_restore(cx: &mut TestAppContext) {
    let h = start(cx);
    show_outline(cx, &h);
    run_command(cx, &h, "file.close");
    let path = save_to(cx, &h, "fold.md", DOC);
    wait_visible(cx, &h, "처음 목차", &["@headings", "A", "A1", "A2", "B", "B1"]);
    click(cx, &h, "md-outline-fold-4");
    assert_eq!(visible(cx, &h), ["@headings", "A", "A1", "A2", "B"]);
    cx.update(|cx| crate::area::save_session_now(cx));
    let session = crate::data_dir().expect("데이터 폴더").join(md_studio_files::session::SESSION_FILE);
    let json = std::fs::read_to_string(&session).unwrap();
    assert!(json.contains("outlineFolds") && json.contains("1:0:B"), "{json}");
    run_command(cx, &h, "tabs.close_all");
    settle(cx, &h);
    assert_eq!(tab_count(cx), 0);
    let a = area(cx);
    let restored = cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| crate::area::restore_session(a, window, cx))).unwrap();
    assert!(restored);
    assert_eq!(cx.read(|cx| active_tab_path(&a, cx)), Some(path));
    wait_visible(cx, &h, "되살린 목차", &["@headings", "A", "A1", "A2", "B"]);
    assert_eq!(folds(cx), ["1:0:B"]);
}

fn active_tab_path(a: &Entity<DocArea>, cx: &gpui::App) -> Option<PathBuf> {
    a.read(cx).active_tab().and_then(|t| t.read(cx).path().map(PathBuf::from))
}

/// 머리 줄 단추: 펼친 것이 있으면 모두 접고(최상위만 보임), 다시 누르면 모두 편다. 캐럿이 다른 제목으로 옮겨 간 순간 그 제목을
/// 품은 접힌 제목이 펴진다. 사용자가 방금 접은 제목 안에서는 펴지 않고, 밖으로 나갔다 들어오면 편다.
#[gpui::test]
fn toggle_all_and_caret_reveals_current_heading(cx: &mut TestAppContext) {
    let h = start(cx);
    show_outline(cx, &h);
    set_text(cx, &h, DOC, 0..0);
    wait_visible(cx, &h, "처음 목차", &["@headings", "A", "A1", "A2", "B", "B1"]);
    caret_to_line(cx, &h, 4);
    frame(cx, &h);
    assert!(VisualTestContext::from_window(h.window, cx).debug_bounds("md-outline-toggle-all").is_none(), "도구 줄에 접기/펼치기 단추가 없다(오른쪽 누르기 메뉴)");
    run_command(cx, &h, "outline.fold_all");
    assert_eq!(visible(cx, &h), ["@headings", "A", "B"], "모두 접기 = 최상위만");
    run_command(cx, &h, "outline.unfold_all");
    assert_eq!(visible(cx, &h), ["@headings", "A", "A1", "A2", "B", "B1"], "모두 펼치기");
    run_command(cx, &h, "outline.fold_all");
    // 캐럿이 A1 으로: A 가 펴진다(B 는 그대로)
    caret_to_line(cx, &h, 1);
    assert_eq!(visible(cx, &h), ["@headings", "A", "A1", "A2", "B"]);
    // 사용자가 A 를 접는다 → 캐럿이 A 안의 A2 로 가도 접힌 채
    click(cx, &h, "md-outline-fold-1");
    caret_to_line(cx, &h, 3);
    assert_eq!(visible(cx, &h), ["@headings", "A", "B"], "방금 접은 제목 안에서는 펴지 않는다");
    // 밖(B)으로 나갔다가 A2 로 다시 오면 편다
    caret_to_line(cx, &h, 4);
    caret_to_line(cx, &h, 3);
    assert_eq!(visible(cx, &h), ["@headings", "A", "A1", "A2", "B"]);
}

/// 목록 키: ← 접기(접혔거나 하위 없으면 부모로), → 펼치기(펼쳤으면 첫 하위로), ↑ 위로, Enter 그 제목으로 가기.
#[gpui::test]
fn arrow_keys_fold_and_walk_the_tree(cx: &mut TestAppContext) {
    let h = start(cx);
    show_outline(cx, &h);
    set_text(cx, &h, DOC, 0..0);
    wait_visible(cx, &h, "처음 목차", &["@headings", "A", "A1", "A2", "B", "B1"]);
    // 줄을 누르면 그 줄로 가고 초점은 편집기로(예전 그대로)
    click(cx, &h, "md-outline-row-4");
    assert_eq!(caret_line(cx), 4);
    let o = outline(cx);
    let sel = |cx: &mut TestAppContext| cx.read(|cx| o.read(cx).selected_title());
    assert_eq!(sel(cx).as_deref(), Some("B"));
    // 목록 빈 자리를 누르면 목록에 초점 — 고른 줄은 그대로
    click(cx, &h, "md-outline-end");
    let o2 = o.clone();
    assert!(cx.update_window(h.window, |_, window, cx| o2.read(cx).focus_for_test().contains_focused(window, cx)).unwrap(), "목록에 초점");
    let acts = press(cx, &h, "left");
    assert_eq!(visible(cx, &h), ["@headings", "A", "A1", "A2", "B"], "← 접기: {acts:?}");
    press(cx, &h, "left");
    // 최상위 제목의 부모 = 목차 묶음 머리 줄(글 없음). 묶음에서 ← 는 그대로(부모 없음)
    assert_eq!(sel(cx).as_deref(), Some(""), "부모 = 목차 묶음");
    press(cx, &h, "right");
    assert_eq!(sel(cx).as_deref(), Some("A"), "펼친 묶음에서 → = 첫 하위로");
    for _ in 0..3 {
        press(cx, &h, "down");
    }
    assert_eq!(sel(cx).as_deref(), Some("B"));
    press(cx, &h, "right");
    assert_eq!(visible(cx, &h), ["@headings", "A", "A1", "A2", "B", "B1"], "→ 펼치기");
    press(cx, &h, "right");
    assert_eq!(sel(cx).as_deref(), Some("B1"), "펼쳤으면 첫 하위로");
    press(cx, &h, "left");
    assert_eq!(sel(cx).as_deref(), Some("B"), "하위 없으면 부모로");
    press(cx, &h, "up");
    assert_eq!(sel(cx).as_deref(), Some("A2"));
    press(cx, &h, "enter");
    settle(cx, &h);
    assert_eq!(caret_line(cx), 3, "Enter = 그 제목으로");
}

/// 접힌 제목을 끌어 옮기면 숨은 하위(제목·표)도 함께 간다. 접힌 제목 위에 놓으면 그 절 앞이다. 옮긴 뒤에도 접힌 채.
#[gpui::test]
fn dragging_a_folded_section_moves_hidden_children(cx: &mut TestAppContext) {
    let h = start(cx);
    show_outline(cx, &h);
    set_text(cx, &h, "# A\n## A1\n| a | b |\n|---|---|\n# B\nb\n# C\n", 0..0);
    // 줄: 목차(0) A(1) A1(2) B(3) C(4) 표 묶음(5) 표(6) — 표는 이제 제목 밑이 아니라 「표」 묶음에(2026-11-07)
    wait_visible(cx, &h, "처음 목차", &["@headings", "A", "A1", "B", "C", "@tables", "a"]);
    click(cx, &h, "md-outline-fold-1");
    assert_eq!(visible(cx, &h), ["@headings", "A", "B", "C", "@tables", "a"]);
    // 제목들의 끝 = 다음 묶음(표) 머리 줄 위. 맨 끝 빈 자리는 다른 묶음이 있으면 놓을 자리가 아니다
    drag(cx, &h, "md-outline-row-1", "md-outline-row-5");
    let t = text(cx);
    let (b, c, a) = (t.find("# B").unwrap(), t.find("# C").unwrap(), t.find("# A").unwrap());
    assert!(b < c && c < a, "A 절이 끝으로: {t:?}");
    assert!(t[a..].contains("## A1\n| a | b |\n|---|---|"), "숨은 하위가 함께: {t:?}");
    wait_visible(cx, &h, "옮긴 뒤 접힌 채", &["@headings", "B", "C", "A", "@tables", "a"]);
    assert_eq!(folds(cx), ["1:0:A"]);
    // C(2) 를 접힌 A(3) 위에 놓으면 A 절 앞(안이 아니라)
    drag(cx, &h, "md-outline-row-2", "md-outline-row-3");
    let t = text(cx);
    let (c, a) = (t.find("# C").unwrap(), t.find("# A").unwrap());
    assert!(c < a && !t[a..].contains("# C"), "{t:?}");
}

/// 세 묶음 `[목차 | 그림 | 표]`: 머리 줄 글·개수, 번호는 문서 순서(제목 밑이 아니라), 항목 누르면 그 줄로, 묶음 접기/펼치기
/// (머리 줄 누르기·▸/▾·키), 캐럿이 그림·표 줄에 있으면 제목과 함께 그 항목도 칠한다, 비어 있는 묶음은 없다.
/// 줄: 0 그림, 1 `# 가`, 2 그림 둘, 3~5 표, 6 빈 줄, 7 `## 나`, 8 빈 줄, 9~10 표.
const GROUPED: &str = "![표지](cover.png)\n# 가\n![고양이](a/cat.png) <img src='dog.svg'>\n| 이름 | 값 |\n|---|---|\n| x | 1 |\n\n## 나\n\n| 둘째 |\n|---|\n";

#[gpui::test]
fn three_groups_number_in_document_order_and_fold(cx: &mut TestAppContext) {
    let h = start(cx);
    show_outline(cx, &h);
    set_text(cx, &h, GROUPED, 0..0);
    wait_visible(cx, &h, "묶음", &["@headings", "가", "나", "@images", "표지", "고양이", "dog.svg", "@tables", "이름", "둘째"]);
    let o = outline(cx);
    let labels = cx.read(|cx| o.read(cx).visible_labels());
    let want: Vec<String> = vec![
        t!("outline.group-count", name = t!("outline.group-headings"), n = 2),
        "가".into(),
        "나".into(),
        t!("outline.group-count", name = t!("outline.group-figures"), n = 3),
        t!("outline.figure-named", n = 1, name = "표지"),
        t!("outline.figure-named", n = 2, name = "고양이"),
        t!("outline.figure-named", n = 3, name = "dog.svg"),
        t!("outline.group-count", name = t!("outline.group-tables"), n = 2),
        t!("outline.table-named", n = 1, name = "이름"),
        t!("outline.table-named", n = 2, name = "둘째"),
    ];
    assert_eq!(labels, want);
    // 머리 줄·항목 자리: 항목은 머리 줄보다 한 단(칸 폭) 오른쪽, 같은 줄 높이
    let (g, item) = (bounds(cx, &h, "md-outline-fold-3").unwrap(), bounds(cx, &h, "md-outline-fold-4").unwrap());
    assert!((item.origin.x - g.origin.x - g.size.width).abs() < gpui::px(0.5), "{g:?} {item:?}");
    let (rg, ri) = (bounds(cx, &h, "md-outline-row-3").unwrap(), bounds(cx, &h, "md-outline-row-4").unwrap());
    assert_eq!(rg.size.height, ri.size.height);
    assert!(ri.origin.y >= rg.origin.y + rg.size.height - gpui::px(0.5), "항목은 머리 줄 아래");
    // 그림 #2 를 누르면 그 줄(2)로, 표 2 를 누르면 그 표 첫 줄(9)로
    click(cx, &h, "md-outline-row-5");
    assert_eq!(caret_line(cx), 2);
    click(cx, &h, "md-outline-row-9");
    assert_eq!(caret_line(cx), 9);
    // 캐럿이 표 1 안(줄 4)이면 제목 「가」와 표 1 을 칠한다. 그림 줄(2)이면 「가」와 그 줄 첫 그림
    caret_to_line(cx, &h, 4);
    assert_eq!(cx.read(|cx| o.read(cx).highlighted_labels()), vec!["가".to_string(), t!("outline.table-named", n = 1, name = "이름")]);
    caret_to_line(cx, &h, 2);
    assert_eq!(cx.read(|cx| o.read(cx).highlighted_labels()), vec!["가".to_string(), t!("outline.figure-named", n = 2, name = "고양이")]);
    // 그림 묶음 머리 줄을 누르면 접히고(키 `#group:images`), ▸/▾ 로 다시 편다
    click(cx, &h, "md-outline-row-3");
    assert_eq!(visible(cx, &h), ["@headings", "가", "나", "@images", "@tables", "이름", "둘째"]);
    assert_eq!(folds(cx), ["#group:images"]);
    // 접힌 묶음 안 그림에 캐럿이 있어도 묶음은 펴지 않는다 — 칠하기는 묶음 머리 줄로
    caret_to_line(cx, &h, 0);
    assert_eq!(visible(cx, &h), ["@headings", "가", "나", "@images", "@tables", "이름", "둘째"], "사용자가 접은 묶음은 그대로");
    assert_eq!(cx.read(|cx| o.read(cx).highlighted_labels()), vec![t!("outline.group-count", name = t!("outline.group-figures"), n = 3)]);
    click(cx, &h, "md-outline-fold-3");
    assert_eq!(visible(cx, &h), ["@headings", "가", "나", "@images", "표지", "고양이", "dog.svg", "@tables", "이름", "둘째"]);
    // 키보드: 목록에 초점 → 표 묶음 머리 줄에서 ← 접기, 다시 ← 는 그대로(최상위), → 펼치기
    click(cx, &h, "md-outline-end");
    for _ in 0..12 {
        press(cx, &h, "up");
    }
    assert_eq!(cx.read(|cx| o.read(cx).selected_title()).as_deref(), Some(""), "맨 위 = 목차 묶음 머리 줄");
    for _ in 0..7 {
        press(cx, &h, "down");
    }
    press(cx, &h, "left");
    assert_eq!(visible(cx, &h), ["@headings", "가", "나", "@images", "표지", "고양이", "dog.svg", "@tables"]);
    press(cx, &h, "left");
    assert_eq!(visible(cx, &h), ["@headings", "가", "나", "@images", "표지", "고양이", "dog.svg", "@tables"]);
    press(cx, &h, "right");
    assert_eq!(visible(cx, &h).len(), 10);
    // 그림이 없어지면 그 묶음 줄도 없다. 문서를 고쳐 순서가 바뀌면 번호를 다시 매긴다
    set_text(cx, &h, "# 가\n| 둘 |\n|---|\n\n| 하나 |\n|---|\n", 0..0);
    wait_visible(cx, &h, "그림 없는 문서", &["@headings", "가", "@tables", "둘", "하나"]);
    let labels = cx.read(|cx| o.read(cx).visible_labels());
    assert_eq!(labels[3], t!("outline.table-named", n = 1, name = "둘"));
}

/// 모두 접기: 하위 제목 + 그림·표 묶음을 접고 목차 묶음은 펴 둔다. 다시 누르면 모두 편다. 묶음 접힘도 세션에 실린다.
/// 그림·표 항목은 끌 수 없다(끌어도 글이 그대로).
#[gpui::test]
fn toggle_all_covers_groups_session_and_items_do_not_drag(cx: &mut TestAppContext) {
    let h = start(cx);
    show_outline(cx, &h);
    run_command(cx, &h, "file.close");
    let path = save_to(cx, &h, "groups.md", GROUPED);
    wait_visible(cx, &h, "묶음", &["@headings", "가", "나", "@images", "표지", "고양이", "dog.svg", "@tables", "이름", "둘째"]);
    // 그림 항목을 제목 위로 끌어도 아무 일 없음
    let before = text(cx);
    drag(cx, &h, "md-outline-row-4", "md-outline-row-1");
    assert_eq!(text(cx), before, "그림은 끌지 않는다");
    run_command(cx, &h, "outline.fold_all");
    assert_eq!(visible(cx, &h), ["@headings", "가", "@images", "@tables"], "모두 접기");
    assert_eq!(folds(cx), ["#group:images", "#group:tables", "1:0:가"]);
    cx.update(|cx| crate::area::save_session_now(cx));
    let session = crate::data_dir().expect("데이터 폴더").join(md_studio_files::session::SESSION_FILE);
    let json = std::fs::read_to_string(&session).unwrap();
    assert!(json.contains("#group:images") && json.contains("#group:tables"), "{json}");
    run_command(cx, &h, "tabs.close_all");
    settle(cx, &h);
    let a = area(cx);
    assert!(cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| crate::area::restore_session(a, window, cx))).unwrap());
    assert_eq!(cx.read(|cx| active_tab_path(&a, cx)), Some(path));
    wait_visible(cx, &h, "되살린 묶음 접힘", &["@headings", "가", "@images", "@tables"]);
    run_command(cx, &h, "outline.unfold_all");
    assert_eq!(visible(cx, &h).len(), 10, "모두 펼치기");
    assert!(folds(cx).is_empty());
}

/// [측정] 제목 1,600개 문서에서 모두 접기/펼치기 한 번(접힘 고치기 + 보이는 줄 다시 세기)이 수 ms.
#[gpui::test]
#[ignore = "측정: cargo test -p md-studio --bin MDStudio outline_fold_toggle_timing -- --ignored --nocapture"]
fn outline_fold_toggle_timing(cx: &mut TestAppContext) {
    let h = start(cx);
    show_outline(cx, &h);
    let mut body = String::new();
    for i in 0..400 {
        body.push_str(&format!("# 장 {i}\n본문\n"));
        for j in 0..3 {
            body.push_str(&format!("## 절 {i}.{j}\n본문 {i} {j}\n"));
        }
    }
    set_text(cx, &h, &body, 0..0);
    let o = outline(cx);
    wait_until(cx, "목차", |cx| {
        frame(cx, &h);
        cx.read(|cx| o.read(cx).rows().len()) == 1601
    });
    let mut worst = std::time::Duration::ZERO;
    for round in 0..6 {
        let t0 = Instant::now();
        let n = cx.update(|cx| o.update(cx, |p, cx| p.toggle_all_for_test(cx)));
        let dt = t0.elapsed();
        worst = worst.max(dt);
        println!("모두 접기/펼치기 {round}: 보이는 줄 {n} · {dt:?}");
        // + 목차 묶음 머리 줄 하나
        assert_eq!(n, if round % 2 == 0 { 401 } else { 1601 });
    }
    assert!(worst < std::time::Duration::from_millis(50), "가장 느린 한 번 {worst:?}");
}
