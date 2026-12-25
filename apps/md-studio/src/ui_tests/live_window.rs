//! 실시간 미리보기 구간 파싱(`live_window.rs` + `md_studio_preview::segment` + 포크 `viewport_watch.rs`): 큰 문서에서도 켜져 있고,
//! 보이는 줄 둘레만 계산하며, 스크롤·편집을 따라간다. 결과는 같은 줄들에 대해 문서 전체 파싱과 같다.

use super::*;
use gpui::{point, px};
use gpui_kit::base::input::RopeExt as _;
use md_studio_preview::livemark::{Mark, live_marks};

/// 줄 `i` 마다 표기가 있는 큰 문서(옛 상한 512 KiB 를 넘는다). 40줄마다 제목, 나머지는 굵게·코드·링크가 섞인 문단.
fn big_doc(lines: usize) -> String {
    let mut s = String::new();
    for i in 0..lines {
        if i % 40 == 0 {
            s.push_str(&format!("## 제목 {i}\n\n"));
        }
        s.push_str(&format!("{i} 줄 **굵게** 와 `코드` 그리고 [링크](https://example.com/{i}) 문장.\n\n"));
    }
    s
}

/// 줄 범위의 바이트 범위.
fn line_bytes(text: &str, lines: std::ops::Range<usize>) -> std::ops::Range<usize> {
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|(i, _)| i + 1)).collect();
    let at = |l: usize| starts.get(l).copied().unwrap_or(text.len());
    at(lines.start)..at(lines.end)
}

/// 감추기 범위(앱이 정한 것) 중 `lines` 줄에 있는 것.
fn concealed_in(cx: &mut TestAppContext, text: &str, lines: std::ops::Range<usize>) -> Vec<std::ops::Range<usize>> {
    let e = editor(cx);
    let all: Vec<std::ops::Range<usize>> = cx.read(|cx| e.read(cx).concealed_ranges().to_vec());
    let b = line_bytes(text, lines);
    all.into_iter().filter(|r| b.contains(&r.start)).collect()
}

/// 문서 전체를 파싱했을 때 `lines` 줄의 표기 범위(정답).
fn expected_syntax(text: &str, lines: std::ops::Range<usize>) -> Vec<std::ops::Range<usize>> {
    let b = line_bytes(text, lines);
    live_marks(text, None).into_iter().filter(|(r, m)| *m == Mark::Syntax && b.contains(&r.start)).map(|(r, _)| r).collect()
}

fn scroll_to_line(cx: &mut TestAppContext, h: &Harness, line: usize) {
    let e = editor(cx);
    let lh = cx.read(|cx| e.read(cx).line_height()).unwrap_or(px(20.));
    cx.update(|cx| e.update(cx, |s, cx| s.set_scroll_offset(point(px(0.), -(lh * line as f32)), cx)));
    frame(cx, h);
    frame(cx, h);
}

fn visible(cx: &mut TestAppContext) -> std::ops::Range<usize> {
    let e = editor(cx);
    cx.read(|cx| e.read(cx).visible_row_range()).expect("그린 뒤 보이는 줄")
}

/// 옛 상한(512 KiB)을 넘는 문서에서도 켜지고, 꾸밈은 보이는 줄 둘레만(문서 전체가 아니다), 그 줄들은 전체 파싱과 같다.
/// 스크롤로 멀리 가면 그 둘레를 새로 계산하고(앞서 본 곳도 남겨 둔다), 편집하면 위치가 맞게 다시 계산한다.
#[gpui::test]
fn big_document_is_decorated_around_the_visible_lines(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let doc = big_doc(7_000);
    assert!(doc.len() > 512 * 1024, "옛 상한보다 크다: {}", doc.len());
    set_text(cx, &h, &doc, 0..0);
    run_command(cx, &h, "view.live_preview");
    // 표기 감추기·소스 안 위젯은 기본 켬(2026-11-06 사용자 결정) — 실시간 미리보기만 켜면 된다
    frame(cx, &h);
    let total_lines = doc.matches('\n').count() + 1;
    wait_until(cx, "처음 꾸밈", |cx| !concealed_in(cx, &doc, 0..5).is_empty());
    let vis = visible(cx);
    assert_eq!(concealed_in(cx, &doc, vis.clone()), expected_syntax(&doc, vis.clone()), "보이는 줄은 전체 파싱과 같다");
    // 문서 전체를 꾸미지 않는다(아래쪽은 아직 없음)
    let e = editor(cx);
    let count = cx.read(|cx| e.read(cx).concealed_ranges().len());
    let all_syntax = live_marks(&doc, None).iter().filter(|(_, m)| *m == Mark::Syntax).count();
    assert!(count * 10 < all_syntax, "구간만: {count} / {all_syntax}");
    assert!(concealed_in(cx, &doc, total_lines - 100..total_lines).is_empty());

    // 조금 스크롤(남겨 두는 범위 안): 그 둘레가 꾸며지고, 처음 둘레(앞서 본 곳)도 남아 있다
    let near = crate::live_window::KEEP_LINES / 2;
    scroll_to_line(cx, &h, near);
    let vis = visible(cx);
    wait_until(cx, "가까운 스크롤 뒤 꾸밈", |cx| !concealed_in(cx, &doc, vis.clone()).is_empty());
    assert_eq!(concealed_in(cx, &doc, vis.clone()), expected_syntax(&doc, vis.clone()));
    assert!(!concealed_in(cx, &doc, 0..5).is_empty(), "앞서 본 곳은 남긴다");
    // 멀리 스크롤: 그 둘레가 꾸며지고, 남겨 두는 범위 밖(처음 둘레)은 버린다
    let far = total_lines - 400;
    scroll_to_line(cx, &h, far);
    let vis = visible(cx);
    assert!(vis.start >= far.saturating_sub(5), "스크롤됨: {vis:?}");
    wait_until(cx, "스크롤 뒤 꾸밈", |cx| !concealed_in(cx, &doc, vis.clone()).is_empty());
    assert_eq!(concealed_in(cx, &doc, vis.clone()), expected_syntax(&doc, vis.clone()));
    assert!(concealed_in(cx, &doc, 0..5).is_empty(), "남겨 두는 범위 밖은 버린다");

    // 보이는 첫 줄 앞에 글을 넣으면(위치가 밀린다) 다시 계산해 맞는 자리에
    // (캐럿을 그 자리에 — 편집은 캐럿이 보이게 스크롤한다)
    let at = cx.read(|cx| e.read(cx).text().line_start_offset(vis.start + 2));
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    frame(cx, &h);
    cx.update_window(h.window, |_, window, cx| e.update(cx, |s, cx| s.apply_edits(vec![(at..at, "**새 굵게** ".to_string())], window, cx))).unwrap();
    frame(cx, &h);
    let new_doc = text(cx);
    let vis = visible(cx);
    let want = expected_syntax(&new_doc, vis.clone());
    assert!(want.iter().any(|r| r.start >= at && r.end <= at + 20), "새 표기가 정답에 든다");
    wait_until(cx, "편집 뒤 꾸밈", |cx| concealed_in(cx, &new_doc, vis.clone()) == want);
    assert!(concealed_in(cx, &new_doc, vis.clone()).len() > 3);
    // 편집 뒤에는 그 판의 결과만(앞 판에서 남긴 처음 둘레는 버렸다)
    assert!(concealed_in(cx, &new_doc, 0..5).is_empty(), "글이 바뀌면 남긴 것도 버린다");
}

/// 위젯(제목 블록)도 보이는 둘레만 두고, 스크롤하면 그 둘레의 위젯이 생긴다. 캐럿·접기·실행 취소는 그대로.
#[gpui::test]
fn widgets_follow_the_visible_segment(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let doc = big_doc(7_000);
    set_text(cx, &h, &doc, 0..0);
    run_command(cx, &h, "view.live_preview");
    // 표기 감추기·소스 안 위젯은 기본 켬(2026-11-06 사용자 결정) — 실시간 미리보기만 켜면 된다
    frame(cx, &h);
    let e = editor(cx);
    let first_lines = |cx: &mut TestAppContext| -> Vec<usize> { cx.read(|cx| e.read(cx).blocks().iter().map(|b| b.lines.start).collect()) };
    wait_until(cx, "처음 위젯", |cx| first_lines(cx).first() == Some(&0));
    let n0 = first_lines(cx).len();
    assert!(n0 > 0 && n0 < 200, "구간 안 제목만: {n0}");
    // 가운데쯤의 제목 줄로(제목은 80여 줄마다라 보이는 줄에 하나 들게)
    let half = doc.matches('\n').count() / 2;
    let far = doc.split('\n').enumerate().skip(half).find(|(_, l)| l.starts_with("## 제목")).map(|(i, _)| i).expect("제목");
    scroll_to_line(cx, &h, far.saturating_sub(3));
    let vis = visible(cx);
    wait_until(cx, "스크롤 뒤 위젯", |cx| first_lines(cx).iter().any(|&l| vis.contains(&l)));
    // 제목 줄이 맞다(`## 제목` 줄)
    let lines: Vec<usize> = first_lines(cx).into_iter().filter(|l| vis.contains(l)).collect();
    for l in &lines {
        let line_text = cx.read(|cx| e.read(cx).text().slice_line(*l).to_string());
        assert!(line_text.starts_with("## 제목"), "{l}: {line_text}");
    }
    // 실행 취소: 위젯이 있는 채 편집하고 되돌려도 글이 같다
    focus_editor(cx, &h);
    let at = cx.read(|cx| e.read(cx).text().line_start_offset(vis.start + 1));
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(at..at, cx)));
    press(cx, &h, "x");
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), doc);
}
