//! 9차 G: AI 대화 기록(SQLite, 문서 경로 범위)·구문 색 사용자 칸·편집기째 새 창으로(포크 미러를 두 창에).

use super::*;
use gpui_kit::component::ActiveTheme as _;

fn chat_panel(cx: &mut TestAppContext) -> Entity<crate::ext::ai_chat::ChatPanel> {
    cx.read(|cx| cx.try_global::<crate::ext::ai_chat::ChatHandle>().and_then(|h| h.0.upgrade())).expect("AI 채팅 도구 창")
}

/// 답이 끝나면 대화가 기록에 쌓이고(원본 기본 = 늘 저장), 범위는 지금 문서 경로(저장 안 한 문서는 빈 범위), 새 대화 뒤 불러오면 그대로.
#[gpui::test]
fn chat_history_is_saved_per_document_and_loads_back(cx: &mut TestAppContext) {
    let h = start(cx);
    let p = chat_panel(cx);
    cx.update(|cx| p.update(cx, |p, cx| {
        p.push_chat_for_test("첫 질문", "첫 답", cx);
        p.finish_last_for_test(cx);
    }));
    let id = cx.read(|cx| p.read(cx).conv_for_test()).expect("기록에 든 대화");
    let listed = cx.read(|cx| crate::ext::ai_chat::open_store(cx).unwrap().list(Some(""), 20));
    assert_eq!(listed.iter().map(|s| (s.id, s.title.as_str(), s.turns)).collect::<Vec<_>>(), vec![(id, "첫 질문", 1)]);
    // 이어 묻기 → 같은 대화에 덧쓴다
    cx.update(|cx| p.update(cx, |p, cx| {
        p.push_chat_for_test("둘째", "둘째 답", cx);
        p.finish_last_for_test(cx);
    }));
    assert_eq!(cx.read(|cx| crate::ext::ai_chat::open_store(cx).unwrap().load(id).unwrap().turns.len()), 2);
    // 저장한 문서는 그 경로가 범위
    let path = save_to(cx, &h, "scoped.md", "# 문서\n");
    cx.update_window(h.window, |_, window, cx| p.update(cx, |p, cx| p.new_chat_for_test(window, cx))).unwrap();
    cx.update(|cx| p.update(cx, |p, cx| {
        p.push_chat_for_test("문서 질문", "문서 답", cx);
        p.finish_last_for_test(cx);
    }));
    let scope = path.display().to_string();
    let in_doc = cx.read(|cx| crate::ext::ai_chat::open_store(cx).unwrap().list(Some(&scope), 20));
    assert_eq!(in_doc.len(), 1, "문서 범위");
    assert_eq!(cx.read(|cx| crate::ext::ai_chat::history_scope(cx)), scope);
    // 불러오기
    cx.update_window(h.window, |_, window, cx| p.update(cx, |p, cx| p.new_chat_for_test(window, cx))).unwrap();
    assert_eq!(cx.read(|cx| p.read(cx).state_for_test().0), 0);
    cx.update(|cx| p.update(cx, |p, cx| p.load_conv_for_test(id, cx))).unwrap();
    assert_eq!(cx.read(|cx| p.read(cx).state_for_test().0), 4, "질문·답 두 쌍");
    assert!(cx.read(|cx| crate::ext::ai_chat::history_path(cx)).exists());
}

/// 설정 「대화 기록 저장」을 끄면 답이 끝나도 쌓지 않는다.
#[gpui::test]
fn chat_history_can_be_turned_off(cx: &mut TestAppContext) {
    let _h = start_with(cx, |p| p.ext.ai.chat_history.save = false);
    let p = chat_panel(cx);
    cx.update(|cx| p.update(cx, |p, cx| {
        p.push_chat_for_test("q", "a", cx);
        p.finish_last_for_test(cx);
    }));
    assert_eq!(cx.read(|cx| p.read(cx).conv_for_test()), None);
    assert!(cx.read(|cx| crate::ext::ai_chat::open_store(cx).unwrap().list(None, 20)).is_empty());
}

/// 구문 색 쪽: 칸에 `#rrggbb` 를 적으면 설정에 쓰고 열린 편집기를 칠한다, 틀린 글은 쓰지 않는다, 낮은 대비는 경고, [기본값].
#[gpui::test]
fn source_colors_page_writes_prefs(cx: &mut TestAppContext) {
    use md_studio_preview::srccolor::ColorTarget;
    let h = start(cx);
    set_text(cx, &h, "# 제목\n\n본문 **굵게**\n", 0..0);
    let page = cx.update_window(h.window, |_, window, cx| cx.new(|cx| crate::source_colors::SourceColorsPage::new(window, cx))).unwrap();
    // 칸 글이 바뀌면(Change) 부르는 반영 길 그대로
    cx.update(|cx| page.update(cx, |p, cx| p.apply(ColorTarget::Heading(1), "#FF0000", cx)));
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| crate::source_colors::current(cx).h1.clone()), "#ff0000");
    assert!(cx.read(|cx| crate::source_colors::heading_color(1, cx)).is_some());
    // 틀린 글 → 그대로(저장 안 함)
    cx.update(|cx| page.update(cx, |p, cx| p.apply(ColorTarget::Bold, "빨강", cx)));
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| crate::source_colors::current(cx).bold.clone()), "");
    // 대비: 흰 바탕 테마든 검은 바탕 테마든 바탕색과 같은 색은 낮다
    let low = cx.read(|cx| crate::source_colors::contrast(ColorTarget::Link, cx.theme().background, cx));
    assert!(low < 1.1, "{low}");
    // 구문 강조를 끄면 사용자 색도 끈다
    run_command(cx, &h, "view.syntax_highlight");
    assert!(cx.read(|cx| crate::source_colors::heading_color(1, cx)).is_none());
    run_command(cx, &h, "view.syntax_highlight");
    frame(cx, &h);
}

/// 편집기째 새 창으로: 새 창 칸에서 친 글이 탭 문서에, 새 창 Ctrl+Z 는 탭 기록을, [주 창으로]는 보기를 넘기고 창을 닫는다.
#[gpui::test]
fn editor_moves_to_a_new_window_and_back(cx: &mut TestAppContext) {
    let h = start(cx);
    set_text(cx, &h, "첫 줄\n", 0..0);
    run_command(cx, &h, "window.move_to_new_window");
    cx.run_until_parked();
    let (win, _, view) = cx.read(|cx| cx.global::<crate::doc_window::DocWindows>().0.first().cloned()).expect("편집기 창");
    let view = view.upgrade().expect("편집기 창 뿌리");
    let s = cx.read(|cx| view.read(cx).secondary_for_test());
    assert_eq!(cx.read(|cx| s.read(cx).value().to_string()), "첫 줄\n");
    cx.update_window(win, |_, window, cx| s.update(cx, |st, cx| st.apply_edits(vec![(0..0, "새 ".to_string())], window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(text(cx), "새 첫 줄\n", "탭 문서가 따라온다");
    assert!(tab_dirty(cx));
    // 주 창에서 친 글도 새 창에
    let e = editor(cx);
    cx.update_window(h.window, |_, window, cx| e.update(cx, |st, cx| st.apply_edits(vec![(0..0, "!".to_string())], window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| s.read(cx).value().to_string()), "!새 첫 줄\n");
    // 새 창 되돌리기 = 탭 기록
    cx.update_window(win, |_, window, cx| s.update(cx, |st, cx| st.focus(window, cx))).unwrap();
    cx.run_until_parked();
    cx.update_window(win, |_, window, cx| window.dispatch_action(Box::new(gpui_kit::component::input::Undo), cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(text(cx), "새 첫 줄\n");
    // 나가 있는 동안 탭은 나누지 않는다
    run_command(cx, &h, "view.split_down");
    let tab = active_tab(cx);
    assert!(cx.read(|cx| tab.read(cx).editor() == tab.read(cx).primary_editor()));
    // 주 창으로
    cx.update_window(win, |_, window, cx| view.update(cx, |v, cx| v.back_to_main(window, cx))).unwrap();
    cx.run_until_parked();
    assert!(cx.read(|cx| cx.global::<crate::doc_window::DocWindows>().0.is_empty()));
    assert!(cx.read(|cx| e.read(cx).split_role().is_none()), "미러가 풀렸다");
    cx.update_window(h.window, |_, window, cx| e.update(cx, |st, cx| st.apply_edits(vec![(0..0, "x".to_string())], window, cx))).unwrap();
    assert_eq!(text(cx), "x새 첫 줄\n");
}
