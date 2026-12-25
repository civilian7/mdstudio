//! AI 채팅 패널·찾기 도구 창이 SQLStudio 와 같은 구성·동작인지(2026-11-04 사용자 "AI 채팅창과 파일/내용 검색을 SQLStudio 와 동일하게").

use super::*;

fn find_panel(cx: &mut TestAppContext) -> Entity<crate::find_panel::FindPanel> {
    cx.read(|cx| cx.try_global::<crate::find_panel::FindHandle>().and_then(|h| h.0.upgrade())).expect("찾기 도구 창")
}

fn chat_panel(cx: &mut TestAppContext) -> Entity<crate::ext::ai_chat::ChatPanel> {
    cx.read(|cx| cx.try_global::<crate::ext::ai_chat::ChatHandle>().and_then(|h| h.0.upgrade())).expect("AI 채팅 도구 창")
}

/// 내용·이름 찾기가 `lumi-filesearch`로 돌고(별도 스레드, 묶음 붙이기), 찾은 글은 최근 목록에 남아 ↑↓로 다시 쓴다.
#[gpui::test]
fn find_panel_searches_with_filesearch_and_remembers_queries(cx: &mut TestAppContext) {
    let h = start(cx);
    let work = h.work();
    std::fs::write(work.join("a.md"), "# 제목\nhello world\n끝\n").unwrap();
    std::fs::write(work.join("b.txt"), "nothing\nHELLO again\n").unwrap();
    std::fs::create_dir_all(work.join("sub")).unwrap();
    std::fs::write(work.join("sub").join("c.md"), "say hello\n").unwrap();
    let panel = find_panel(cx);
    cx.update_window(h.window, |_, window, cx| panel.update(cx, |p, cx| p.run_for_test("hello", false, work.clone(), window, cx))).unwrap();
    wait_until(cx, "내용 찾기", |cx| cx.read(|cx| matches!(panel.read(cx).state_for_test().0, crate::find_panel::RunState::Done(_))));
    let (_, rows, labels, recent) = cx.read(|cx| panel.read(cx).state_for_test());
    assert_eq!(labels.len(), 3, "대소문자 무시 기본: {labels:?}");
    assert_eq!(rows, 6, "파일 머리 3 + 일치 줄 3");
    assert_eq!(recent, ["hello"]);
    let status = cx.read(|cx| panel.read(cx).status_text());
    assert!(status.contains('3'), "{status}");
    // 이름 찾기
    cx.update_window(h.window, |_, window, cx| panel.update(cx, |p, cx| p.run_for_test("c.md", true, work.clone(), window, cx))).unwrap();
    wait_until(cx, "이름 찾기", |cx| cx.read(|cx| matches!(panel.read(cx).state_for_test().0, crate::find_panel::RunState::Done(_))));
    let (_, _, labels, recent) = cx.read(|cx| panel.read(cx).state_for_test());
    assert!(labels.iter().any(|l| l.ends_with("c.md")), "{labels:?}");
    assert_eq!(recent, ["c.md", "hello"], "최근 것 먼저");
    // ↑ = 이전 찾은 글, ↓ 끝까지 = 쓰던 글
    let steps = cx
        .update_window(h.window, |_, window, cx| {
            panel.update(cx, |p, cx| [p.step_recent_for_test(true, window, cx), p.step_recent_for_test(true, window, cx), p.step_recent_for_test(false, window, cx)])
        })
        .unwrap();
    assert_eq!(steps.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>(), ["c.md", "hello", "c.md"]);
    // 돌던 찾기 중지: 상태는 중지됨
    cx.update(|cx| panel.update(cx, |p, cx| p.stop_for_test(cx)));
    assert!(!cx.read(|cx| panel.read(cx).is_running()));
}

/// 찾기 키는 SQLStudio 와 같은 Ctrl+Shift+F(모든 OS), 편집기에서 누르면 '폴더에서 찾기'가 돈다.
#[gpui::test]
fn find_key_is_ctrl_shift_f_like_sql_studio(cx: &mut TestAppContext) {
    let h = start(cx);
    focus_editor(cx, &h);
    let got = press(cx, &h, "ctrl-shift-f");
    assert!(got.contains(&action_name("edit.find_in_files")), "{got:?}");
    assert!(cx.read(|cx| lumi_shell::dock::is_shown(cx, crate::find_panel::FIND_TAB)));
}

/// 채팅 패널: 슬래시 목록이 `/`로 열리고 이름·별칭으로 걸러지며, 카드(질문·답)가 헤더 줄과 함께 그려지고, 자유 대화 기록은 끝난 답만.
#[gpui::test]
fn chat_panel_slash_cards_and_material(cx: &mut TestAppContext) {
    let h = start(cx);
    show_ai_chat(cx, &h);
    let panel = chat_panel(cx);
    let input = cx.read(|cx| panel.read(cx).input_for_test());
    cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.set_value("/", window, cx))).unwrap();
    frame(cx, &h);
    let (open, names, _) = cx.read(|cx| panel.read(cx).slash_state_for_test(cx));
    assert!(open && names.len() > 10, "{names:?}");
    cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.set_value("/summ", window, cx))).unwrap();
    frame(cx, &h);
    let (open, names, _) = cx.read(|cx| panel.read(cx).slash_state_for_test(cx));
    assert!(open && names == ["요약"], "영어 별칭으로도 걸린다: {names:?}");
    cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.set_value("/문서 보내줘", window, cx))).unwrap();
    frame(cx, &h);
    assert!(!cx.read(|cx| panel.read(cx).slash_state_for_test(cx)).0, "공백 뒤는 일반 글");
    // 자료 고르기 슬래시: /문서 → 지금 문서
    cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.set_value("/문서", window, cx))).unwrap();
    frame(cx, &h);
    cx.update_window(h.window, |_, window, cx| input.update(cx, |s, cx| s.focus(window, cx))).unwrap();
    frame(cx, &h);
    press(cx, &h, "enter");
    let (_, material, _) = cx.read(|cx| panel.read(cx).state_for_test());
    assert_eq!(material, crate::ext::ai_chat::Material::Document);
    assert_eq!(cx.read(|cx| input.read(cx).value().to_string()), "", "고른 슬래시 글은 지운다");
    cx.update(|cx| panel.update(cx, |p, cx| p.set_material_for_test(crate::ext::ai_chat::Material::None, cx)));
    // 카드: 질문·답 한 쌍 → 헤더 줄 그림, 기록 = 질문·답 두 메시지
    cx.update(|cx| panel.update(cx, |p, cx| p.push_chat_for_test("요약해 줘", "**요점**", cx)));
    frame(cx, &h);
    let (items, _, history) = cx.read(|cx| panel.read(cx).state_for_test());
    assert_eq!(items, 2);
    assert_eq!(history.len(), 2, "{history:?}");
    // 입력란 높이: 기본은 자동(6줄)
    assert_eq!(cx.read(|cx| panel.read(cx).composer_rows_for_test()), (None, (6, 6)));
}

/// AI 채팅 즐겨찾기: 지금 입력을 적어 두고(같은 글은 한 번, 최근 것이 위) 고르면 입력란에 들어간다 — 보내지는 않는다.
#[gpui::test]
fn chat_favorites_keep_and_reuse_prompts(cx: &mut TestAppContext) {
    let h = start(cx);
    let panel = chat_panel(cx);
    let input = cx.read(|cx| panel.read(cx).input_for_test());
    let favorites = |cx: &mut TestAppContext| cx.read(|cx| crate::ext::ext_prefs::ext(cx).ai.favorites.clone());
    for text in ["first prompt", "second prompt", "first prompt"] {
        cx.update_window(h.window, |_, window, cx| {
            input.update(cx, |s, cx| s.set_value(text, window, cx));
            panel.update(cx, |p, cx| p.favorite_for_test(true, "", window, cx));
        })
        .unwrap();
    }
    assert_eq!(favorites(cx), ["first prompt", "second prompt"]);
    cx.update_window(h.window, |_, window, cx| {
        input.update(cx, |s, cx| s.set_value("", window, cx));
        panel.update(cx, |p, cx| p.favorite_for_test(false, "second prompt", window, cx));
    })
    .unwrap();
    assert_eq!(cx.read(|cx| input.read(cx).value().to_string()), "second prompt");
}

/// 대화 목록은 보이는 카드만 만든다: 대화가 길어도 한 번 그릴 때 만드는 카드 수는 화면에 드는 만큼이다
/// (예전에는 그릴 때마다 모든 카드를 만들고 배치했다 — 입력란에 글자를 칠 때·답이 흘러나올 때마다).
#[gpui::test]
fn chat_list_builds_only_visible_cards(cx: &mut TestAppContext) {
    let h = start(cx);
    show_ai_chat(cx, &h);
    settle(cx, &h);
    let panel = chat_panel(cx);
    let pairs = 120;
    cx.update(|cx| {
        panel.update(cx, |p, cx| {
            for i in 0..pairs {
                p.push_chat_for_test(&format!("질문 {i}"), &format!("답 {i}\n\n둘째 문단입니다."), cx);
            }
        })
    });
    settle(cx, &h);
    crate::ext::ai_chat::CARDS_BUILT.with(|c| c.set(0));
    cx.update(|cx| panel.update(cx, |_, cx| cx.notify()));
    frame(cx, &h);
    let built = crate::ext::ai_chat::CARDS_BUILT.with(|c| c.get());
    assert!(built > 0, "보이는 카드는 만든다");
    assert!(built < pairs, "카드 {} 개 중 {built} 개만 만든다", pairs * 2);
}
