//! 큰 문서 입력 경로(편집기가 본문 정본·목차/제목 경로 쉼·숨은 미리보기)가 예전과 같은 결과를 내는지.

use super::*;

/// 256 KB 를 넘는 문서(목차·제목 경로·미리보기의 「큰 글」 길).
fn big_text() -> String {
    let mut s = String::from("# 처음\n\n");
    for i in 0..4_000 {
        if i % 500 == 0 {
            s.push_str(&format!("## 절 {i}\n\n"));
        }
        s.push_str(&format!("{i} 번째 줄 **굵게** 와 [링크](https://example.com/{i}) 가 든 문장입니다.\n"));
    }
    assert!(s.len() > 256 * 1024);
    s
}

/// 편집기가 정본: 고치면 수정됨, 되돌리면 수정 안 됨(글 비교), 저장하면 디스크 글 = 편집기 글이고 수정 안 됨.
#[gpui::test]
fn dirty_follows_editor_text_and_save_writes_it(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = big_text();
    let path = save_to(cx, &h, "big.md", &body);
    assert!(!tab_dirty(cx), "연 직후는 수정 안 됨");
    focus_editor(cx, &h);
    let e = editor(cx);
    let mid = body.len() / 2;
    let mid = (mid..).find(|&i| body.is_char_boundary(i)).unwrap();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(mid..mid, cx)));
    press(cx, &h, "x");
    assert!(tab_dirty(cx), "한 글자 넣으면 수정됨");
    press(cx, &h, "secondary-z");
    assert!(!tab_dirty(cx), "되돌려 같은 글이면 수정 안 됨");
    press(cx, &h, "y");
    assert!(tab_dirty(cx));
    run_command(cx, &h, "file.save");
    assert!(!tab_dirty(cx), "저장하면 수정 안 됨");
    let on_disk = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
    assert_eq!(on_disk, text(cx), "디스크 글 = 편집기 글");
    assert!(on_disk.contains('y'));
}

/// 큰 글에서 목차는 쉼 뒤에 따라오고, 편집기만 보기에서 숨은 미리보기는 다시 만들지 않다가 보이면 한 번 맞춘다.
#[gpui::test]
fn big_document_outline_waits_and_hidden_preview_catches_up(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    run_command(cx, &h, "view.toggle_outline");
    let body = big_text();
    set_text(cx, &h, &body, 0..0);
    let o = outline(cx);
    let has = |cx: &mut TestAppContext, title: &str| cx.read(|cx| o.read(cx).rows().iter().any(|r| r.text == title));
    wait_until(cx, "처음 목차", |cx| has(cx, "절 3500"));
    // 맨 끝에 제목을 더한다 — 쉼이 지나야 목차에 든다
    let end = body.len();
    let e = editor(cx);
    focus_editor(cx, &h);
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(end..end, cx)));
    cx.simulate_input(h.window, "\n## 새 절\n");
    frame(cx, &h);
    assert!(!has(cx, "새 절"), "쉼 전에는 훑지 않는다");
    wait_until(cx, "쉼 뒤 목차", |cx| has(cx, "새 절"));
    // 편집기만 보기: 미리보기는 숨는다 — 고쳐도 다시 만들지 않는다
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    wait_until(cx, "미리보기가 따라옴", |cx| cx.read(|cx| preview.read(cx).shown_for_test().contains("새 절")));
    run_command(cx, &h, "view.mode_editor");
    cx.simulate_input(h.window, "숨은 동안 친 글");
    for _ in 0..10 {
        cx.executor().advance_clock(std::time::Duration::from_millis(200));
        frame(cx, &h);
    }
    assert!(!cx.read(|cx| preview.read(cx).shown_for_test().contains("숨은 동안 친 글")), "숨은 미리보기는 그대로");
    // 다시 보이면 따라온다
    run_command(cx, &h, "view.mode_split");
    wait_until(cx, "보이면 맞춘다", |cx| {
        frame(cx, &h);
        cx.read(|cx| preview.read(cx).shown_for_test().contains("숨은 동안 친 글"))
    });
}
