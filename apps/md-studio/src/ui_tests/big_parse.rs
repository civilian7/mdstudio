//! 큰 마크다운 문서의 창 방식 구문 해석(`big_doc.rs`, 포크 `lumi_big_doc.rs`): 2 MB 이상인 문서는 화면 둘레 구간만 해석한다.
//! 색은 보이는 곳에 (창을 만든 뒤) 나오고, 멀리 가면 그 둘레로 따라오고, 창 안 편집은 바로 반영되고, 접기 후보는 문서 전체에 있다.

use gpui::{Hsla, point, px};
use gpui_kit::component::highlighter::BIG_DOC_MIN_BYTES;

use super::*;

/// 창 방식 문턱을 넘는 문서: 절 제목이 고르게 있고, 가운데쯤 울타리 코드 블록(안에 빈 줄과 `#` 줄).
fn big_md() -> String {
    let mut s = String::from("# 처음\n\n");
    let mut i = 0;
    while s.len() < BIG_DOC_MIN_BYTES + 400 * 1024 {
        if i % 200 == 0 {
            s.push_str(&format!("## 절 {i}\n\n"));
        }
        if i == 12_000 {
            s.push_str("```bash\n# 울타리 안의 줄\n\necho 끝\n```\n\n");
        }
        s.push_str(&format!("{i} 번째 줄 **굵게** 와 `코드` 가 든 문장입니다. 조금 길게 써서 줄을 채운다.\n"));
        i += 1;
    }
    s.push_str("\n## 마지막 절\n\n끝 줄 **굵은 끝**\n");
    s
}

/// `needle` 첫 글자가 받는 구문 색(없으면 `None`).
fn syntax_color(cx: &mut TestAppContext, text: &str, needle: &str) -> Option<Hsla> {
    let at = text.rfind(needle).unwrap_or_else(|| panic!("{needle}"));
    let e = editor(cx);
    cx.read(|cx| e.read(cx).syntax_styles(at..at + needle.len()).into_iter().find(|(r, _)| r.start <= at && at < r.end).and_then(|(_, s)| s.color))
}

fn scroll_to_line(cx: &mut TestAppContext, h: &Harness, line: usize) {
    let e = editor(cx);
    let lh = cx.read(|cx| e.read(cx).line_height()).unwrap_or(px(20.));
    cx.update(|cx| e.update(cx, |s, cx| s.set_scroll_offset(point(px(0.), -(lh * line as f32)), cx)));
    frame(cx, h);
    frame(cx, h);
}

#[gpui::test]
fn big_markdown_is_parsed_around_the_view(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let body = big_md();
    assert!(body.len() >= BIG_DOC_MIN_BYTES);
    set_text(cx, &h, &body, 0..0);
    focus_editor(cx, &h);

    // 1. 맨 위: 창이 만들어지면 제목에 색이 든다. 문서 끝은 창 밖이라 아직 색이 없다
    wait_until(cx, "맨 위 제목 색", |cx| {
        frame(cx, &h);
        syntax_color(cx, &body[..200], "처음").is_some()
    });
    let heading = syntax_color(cx, &body[..200], "처음");
    assert_eq!(syntax_color(cx, &body, "마지막 절"), None, "문서 끝은 창 밖(문서 전체를 해석하지 않는다)");

    // 2. 문서 끝으로: 그 둘레를 새로 해석해 제목 색이 든다(맨 위 제목과 같은 색 — 둘 다 제목)
    let total = body.lines().count();
    scroll_to_line(cx, &h, total - 5);
    wait_until(cx, "끝 제목 색", |cx| {
        frame(cx, &h);
        syntax_color(cx, &body, "마지막 절").is_some()
    });
    assert_eq!(syntax_color(cx, &body, "마지막 절"), heading, "절 제목도 제목 색");

    // 3. 창 안에서 고친다: 문서 끝에 제목 줄을 덧붙이면 그 줄도 제목 색(창 트리를 고쳐 다시 읽는다)
    let e = editor(cx);
    let end = body.len();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(end..end, cx)));
    let added = "\n## 덧붙인 절\n";
    cx.update_window(h.window, |_, window, cx| e.update(cx, |s, cx| s.apply_edits(vec![(end..end, added.to_string())], window, cx))).unwrap();
    let now = format!("{body}{added}");
    assert_eq!(text(cx), now);
    wait_until(cx, "덧붙인 제목 색", |cx| {
        frame(cx, &h);
        syntax_color(cx, &now, "덧붙인 절") == heading
    });

    // 4. 울타리 코드 블록 가운데로: 창이 울타리 밖 안전한 줄에서 시작하므로, 울타리 뒤 문장의 굵게가 굵게로 읽힌다
    //    (울타리 안에서 시작했다면 닫는 울타리가 여는 울타리가 되어 그 뒤가 통째로 코드 색)
    let fence_line = now.lines().position(|l| l == "```bash").unwrap();
    scroll_to_line(cx, &h, fence_line + 2);
    let next = now.find("## 절 12200").unwrap();
    let probe = &now[..next + 40];
    wait_until(cx, "울타리 둘레 색", |cx| {
        frame(cx, &h);
        syntax_color(cx, probe, "절 12200") == heading
    });
    assert_ne!(syntax_color(cx, probe, "# 울타리 안의 줄"), heading, "울타리 안의 샵 줄은 제목이 아니다");

    // 5. 접기 후보는 문서 전체에(앱의 줄 훑기) — 창에서 먼 절 제목도 접힌다
    let far = now.lines().position(|l| l == "## 절 200").unwrap();
    let near_end = now.lines().position(|l| l == "## 마지막 절").unwrap();
    wait_until(cx, "문서 전체 접기 후보", |cx| {
        frame(cx, &h);
        cx.read(|cx| {
            let d = e.read(cx);
            d.display_map().is_fold_candidate(far) && d.display_map().is_fold_candidate(near_end)
        })
    });
}

/// 문턱 아래 문서는 예전처럼 문서 전체를 해석한다(창 방식이 아니다): 보이지 않는 끝에도 색이 있다.
#[gpui::test]
fn small_markdown_is_parsed_whole(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let mut body = String::from("# 처음\n\n");
    for i in 0..3000 {
        body.push_str(&format!("{i} 번째 줄 문장입니다.\n"));
    }
    body.push_str("\n## 마지막 절\n");
    assert!(body.len() < BIG_DOC_MIN_BYTES);
    set_text(cx, &h, &body, 0..0);
    wait_until(cx, "끝 제목 색", |cx| {
        frame(cx, &h);
        syntax_color(cx, &body, "마지막 절").is_some()
    });
}
