//! 미리보기 창 구간 보기(`md_studio_preview::view_window`)·가둔 파싱. 예전 `live_window.rs` 시험 파일에 함께 있던 것 중 실시간
//! 미리보기(2026-11-06 지움)와 무관한 시험을 옮겼다.

use super::*;
use gpui::{point, px};

/// 줄 `i` 마다 표기가 있는 큰 문서. 40줄마다 제목, 나머지는 굵게·코드·링크가 섞인 문단.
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

/// 블록 높이가 들쭉날쭉한 큰 문서(긴 코드 블록·표가 섞임) — 줄 번호와 높이가 비례하지 않는다.
fn uneven_doc(lines: usize) -> String {
    let mut s = String::new();
    for i in 0..lines {
        if i % 25 == 0 {
            s.push_str(&format!("## 제목 {i}\n\n"));
            s.push_str("```text\n");
            for j in 0..(10 + (i / 25) % 7 * 40) {
                s.push_str(&format!("코드 {i}-{j}\n"));
            }
            s.push_str("```\n\n");
        }
        s.push_str(&format!("{i} 줄 **굵게** 와 ` `코드` ` 그리고 [링크](https://example.com/{i}) 문장.\n\n"));
    }
    s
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

/// markdown-rs 1.0.0 이 panic 하는 글(`a\n---\n---\nb\n===`)을 넣어도 앱이 죽지 않는다: 미리보기 창(포크 배경 파서)·블록 지도·각주가
/// 모두 가둔 파싱(`md_studio_preview::safe`, 포크 `lumi_safe_parse`)을 지난다. 고치면 다시 그려진다.
#[gpui::test]
fn parser_panic_text_does_not_kill_the_app(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let bad = "# 앞\n\na\n---\n---\nb\n===\n";
    set_text(cx, &h, bad, 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    settle(cx, &h);
    settle(cx, &h);
    assert_eq!(cx.read(|cx| preview.read(cx).shown_for_test().to_string()), bad);
    // 고친 글은 그대로 그려진다
    let good = "# 앞\n\n본문 **굵게**\n";
    set_text(cx, &h, good, 0..0);
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    settle(cx, &h);
    wait_until(cx, "고친 글 미리보기", |cx| cx.read(|cx| preview.read(cx).block_count_for_test(cx)) >= 2);
}

/// docs/93 M1: 스택을 넘기는 깊은 중첩(`>` 1만 개)·몇 제곱으로 느린 들여쓴 목록 2천 단계를 넣어도 앱이 죽거나 멈추지 않는다 —
/// 미리보기 창(포크 `lumi_safe_parse`)과 블록 지도·각주(`md_studio_preview::safe`)가 파싱 전 깊이 검사로 원문 보기(코드 블록 하나)로 그린다.
#[gpui::test]
fn deeply_nested_text_falls_back_to_plain_view(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let mut list = String::new();
    for i in 0..2_000 {
        list.push_str(&"  ".repeat(i));
        list.push_str("- x\n");
    }
    for bad in [format!("{}a\n", ">".repeat(10_000)), list] {
        let started = std::time::Instant::now();
        set_text(cx, &h, &bad, 0..0);
        let t = active_tab(cx);
        let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
        cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
        settle(cx, &h);
        settle(cx, &h);
        assert_eq!(cx.read(|cx| preview.read(cx).shown_for_test().to_string()), bad);
        wait_until(cx, "원문 보기 블록", |cx| cx.read(|cx| preview.read(cx).block_count_for_test(cx)) == 1);
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "{:?}", started.elapsed());
    }
}

/// 큰 문서의 미리보기 창은 편집기 맨 윗줄 둘레 구간만 그린다(먼 곳은 어림 높이 빈 칸): 넣은 글이 문서보다 훨씬 작고, 편집기를
/// 멀리 굴리면 그 둘레로 구간을 다시 만들어 그 줄을 맨 위에 둔다. 할 일 상자 누르기는 구간 안 자리를 원문 자리로 옮겨 고친다.
#[gpui::test]
fn preview_window_shows_only_the_segment_around_the_editor(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let mut doc = big_doc(7_000);
    let task_at = doc.len();
    doc.push_str("- [ ] 끝 할 일\n\n끝 문단\n");
    assert!(doc.len() >= md_studio_preview::view_window::MIN_BYTES);
    set_text(cx, &h, &doc, 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    wait_until(cx, "처음 구간", |cx| cx.read(|cx| preview.read(cx).settled_for_test(cx)));
    let (len, seg) = cx.read(|cx| {
        let p = preview.read(cx).window_for_test().expect("구간 보기");
        (p.text.len(), p.seg)
    });
    assert!(len * 10 < doc.len(), "구간만: {len} / {}", doc.len());
    assert_eq!(seg.start_line, 0);
    frame(cx, &h);
    wait_until(cx, "처음 그림", |cx| cx.read(|cx| preview.read(cx).rendered_for_test(cx).contains("0 줄")));

    // 멀리 굴리면 그 둘레로 구간을 다시 만들고, 맨 위 항목이 그 줄이다
    let total = doc.matches('\n').count();
    scroll_to_line(cx, &h, total - 3_000);
    // 편집기 맨 윗줄(감긴 줄이 있어 굴린 양 ÷ 줄 높이와 다를 수 있다)
    let far = visible(cx).start;
    assert!(far > 1_000, "멀리 굴렸다: {far}");
    wait_until(cx, "먼 구간", |cx| {
        cx.executor().advance_clock(std::time::Duration::from_millis(150));
        cx.read(|cx| preview.read(cx).settled_for_test(cx) && preview.read(cx).window_for_test().is_some_and(|p| p.seg.lines().contains(&far)))
    });
    frame(cx, &h);
    let (first, last) = cx.read(|cx| {
        let p = preview.read(cx);
        let b = &p.window_for_test().unwrap().blocks.blocks()[p.top_item_for_test(cx)];
        (b.first_line, b.last_line)
    });
    assert!(first <= far + 2 && far <= last + 2, "맨 위 항목 {first}..={last} ≈ 줄 {far}");
    let line_text = doc.split('\n').nth(far).unwrap().to_string();
    let want = if line_text.is_empty() { doc.split('\n').nth(far + 1).unwrap().to_string() } else { line_text };
    let probe = want.split(' ').next().unwrap().to_string();
    assert!(cx.read(|cx| preview.read(cx).rendered_for_test(cx)).contains(&format!("{probe} 줄")), "그 줄이 그려졌다: {probe}");

    // 끝으로: 할 일 상자를 누르면 원문 자리가 고쳐진다(미리보기 글 자리 → 원문 자리)
    // 감긴 줄이 있어 줄 수보다 넉넉히(편집기가 끝에서 멈춘다)
    scroll_to_line(cx, &h, total * 3);
    assert!(visible(cx).end + 5 >= total, "끝까지: {:?} / {total}", visible(cx));
    wait_until(cx, "끝 구간", |cx| {
        cx.executor().advance_clock(std::time::Duration::from_millis(150));
        cx.read(|cx| preview.read(cx).settled_for_test(cx) && preview.read(cx).window_for_test().is_some_and(|p| p.seg.end_line >= p.doc_lines))
    });
    let view_at = cx.read(|cx| preview.read(cx).window_for_test().unwrap().text.find("- [ ] 끝 할 일").unwrap());
    assert_ne!(view_at, task_at, "구간 글 자리는 원문 자리와 다르다");
    cx.update_window(h.window, |_, window, cx| preview.update(cx, |p, cx| p.toggle_task(view_at, false, window, cx))).unwrap();
    let after = text(cx);
    assert_eq!(&after[task_at..task_at + "- [x]".len()], "- [x]", "원문 자리의 상자가 고쳐졌다");
    assert_eq!(after.len(), doc.len());
}

/// 스크롤바를 끌어 빈 칸(구간 밖)까지 굴리면(마우스는 미리보기 밖) 그 줄 둘레로 구간이 다시 만들어져 빈 화면이 남지 않는다.
#[gpui::test]
fn dragging_preview_into_the_spacer_rebuilds_the_segment(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let doc = big_doc(7_000);
    set_text(cx, &h, &doc, 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    wait_until(cx, "처음 구간", |cx| cx.read(|cx| preview.read(cx).settled_for_test(cx)));
    frame(cx, &h);
    // 맞추기 틱이 몇 번 돌아 편집기 맨 윗줄과 미리보기가 맞은 뒤(사람이 한참 보다가 끄는 상황)
    for _ in 0..4 {
        cx.executor().advance_clock(std::time::Duration::from_millis(500));
        frame(cx, &h);
    }
    let count = cx.read(|cx| preview.read(cx).block_count_for_test(cx));
    let end_seg = cx.read(|cx| preview.read(cx).window_for_test().unwrap().seg.end_line);
    // 끝 빈 칸(마지막 항목) 한가운데로
    cx.update(|cx| preview.update(cx, |p, cx| p.scroll_list_for_test(count - 1, 0.5, cx)));
    wait_until(cx, "빈 칸을 따라 구간이 옮겨 감", |cx| {
        cx.executor().advance_clock(std::time::Duration::from_millis(150));
        cx.read(|cx| preview.read(cx).settled_for_test(cx) && preview.read(cx).window_for_test().is_some_and(|p| p.seg.end_line > end_seg + 1_000))
    });
}

/// 큰 문서에서 스크롤바 썸네일을 마우스로 끌면 썸네일이 마우스를 그대로 따라가고, **끄는 동안에도** 그 자리 둘레의 내용이 보이며
/// (구간이 따라 옮겨 간다), 놓은 뒤에도 같은 자리에 머문다. 막대는 문서 줄 번호 기준이라 구간을 바꿔도 흔들리지 않는다.
#[gpui::test]
fn thumb_drag_follows_mouse_and_shows_content_live(cx: &mut TestAppContext) {
    let doc = uneven_doc(2_500);
    assert!(doc.len() >= md_studio_preview::view_window::MIN_BYTES, "구간 보기 문서: {}", doc.len());
    thumb_drag_scenario(cx, doc);
}

/// 통째로 그리는 문서(256KB 미만이지만 줄이 많고 블록 높이가 들쭉날쭉)도 같다 — 블록 높이를 차츰 재도 놓는 순간 썸네일이 튀지 않는다.
#[gpui::test]
fn thumb_drag_is_stable_in_a_whole_document_too(cx: &mut TestAppContext) {
    let doc = uneven_doc(900);
    assert!(doc.len() < md_studio_preview::view_window::MIN_BYTES, "통째 문서: {}", doc.len());
    thumb_drag_scenario(cx, doc);
}

fn thumb_drag_scenario(cx: &mut TestAppContext, doc: String) {
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, VisualTestContext};
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    set_text(cx, &h, &doc, 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    // 구간 보기면 구간이 맞춰질 때까지, 통째 문서면 블록이 파싱될 때까지
    wait_until(cx, "처음 구간", |cx| {
        cx.read(|cx| {
            let p = preview.read(cx);
            p.settled_for_test(cx) || (p.window_for_test().is_none() && p.block_count_for_test(cx) > 50)
        })
    });
    for _ in 0..8 {
        cx.executor().advance_clock(std::time::Duration::from_millis(300));
        frame(cx, &h);
    }
    let b = {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.debug_bounds("md-preview").expect("미리보기 영역")
    };
    let bar = |cx: &mut TestAppContext| cx.read(|cx| preview.read(cx).bar_for_test());
    let y0 = b.top() + px(20.);
    let span = b.size.height - px(60.);
    // 썸네일을 잡는 x 를 찾는다(오른쪽 끝에서 안쪽으로)
    let mut grab_x = None;
    for dx in [3., 6., 9., 12., 15., 18., 22., 26.] {
        let x = b.right() - px(dx);
        {
            let mut vcx = VisualTestContext::from_window(h.window, cx);
            vcx.simulate_mouse_move(point(x, y0), None, Modifiers::none());
            vcx.simulate_event(MouseDownEvent { button: MouseButton::Left, position: point(x, y0), modifiers: Modifiers::none(), click_count: 1, first_mouse: false });
        }
        frame(cx, &h);
        if bar(cx).1 {
            grab_x = Some(x);
            break;
        }
        {
            let mut vcx = VisualTestContext::from_window(h.window, cx);
            vcx.simulate_event(MouseUpEvent { button: MouseButton::Left, position: point(x, y0), modifiers: Modifiers::none(), click_count: 1 });
        }
    }
    let x = grab_x.expect("썸네일을 못 잡았다");
    let mut last_line = 0.0f32;
    for step in 1..=20 {
        let f = step as f32 / 40.0;
        let y = y0 + span * f;
        {
            let mut vcx = VisualTestContext::from_window(h.window, cx);
            vcx.simulate_mouse_move(point(x, y), Some(MouseButton::Left), Modifiers::none());
        }
        cx.executor().advance_clock(std::time::Duration::from_millis(60));
        frame(cx, &h);
        let (pos, drag, top, lines) = bar(cx);
        eprintln!("step {step:2} mouse {f:.3} -> thumb {pos:.3} top_line {top:.0}/{lines} drag={drag}");
        assert!(drag, "끄는 동안 끌기가 이어진다(단계 {step})");
        assert!((pos - f).abs() < 0.05, "썸네일이 마우스를 따라간다: 마우스 {f:.3} 썸네일 {pos:.3}");
        last_line = top;
    }
    // 끄는 중(마우스는 누른 채 멈춤)에도 내용이 그 둘레로 와 있다
    for _ in 0..6 {
        cx.executor().advance_clock(std::time::Duration::from_millis(200));
        frame(cx, &h);
    }
    let (pos, drag, top, lines) = bar(cx);
    assert!(drag, "아직 누르고 있다");
    assert!((top / lines as f32 - 0.5).abs() < 0.06, "끄는 동안 내용이 그 자리({:.2})에 와 있다: 맨 위 줄 {top:.0}/{lines}", top / lines as f32);
    assert!((pos - 0.5).abs() < 0.05, "썸네일은 마우스 자리: {pos:.3}");
    let _ = last_line;
    {
        let mut vcx = VisualTestContext::from_window(h.window, cx);
        vcx.simulate_event(MouseUpEvent { button: MouseButton::Left, position: point(x, y0 + span * 0.5), modifiers: Modifiers::none(), click_count: 1 });
    }
    // 놓는 순간 썸네일이 튀지 않는다: 놓기 직전 자리 그대로
    let at_release = bar(cx).0;
    let mut landed = (0.0, 0.0);
    for _ in 0..10 {
        cx.executor().advance_clock(std::time::Duration::from_millis(200));
        frame(cx, &h);
        let (pos, _, top, lines) = bar(cx);
        landed = (pos, top / lines as f32);
    }
    assert!((landed.0 - at_release).abs() < 0.002, "놓은 뒤에 썸네일이 움직이지 않는다: {at_release:.4} → {:.4}", landed.0);
    assert!((landed.0 - 0.5).abs() < 0.06, "놓은 뒤에도 썸네일이 그 자리: {:.3}", landed.0);
    assert!((landed.1 - 0.5).abs() < 0.06, "놓은 뒤에도 내용이 그 자리: {:.3}", landed.1);
}
/// 미리보기 창은 블록 높이를 프레임마다 시간 예산만큼 나눠 잰다(블록 수천 개 문서를 처음 보이거나 다시 파싱할 때 한 프레임에
/// 1~2.5 초 멈추던 것 — `startup_trace::drive_preview` 릴리스 측정). 나눠 재도 다 재고 나면 블록·글이 같다.
#[gpui::test]
fn preview_measures_blocks_within_a_frame_budget(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_split");
    let mut doc = String::new();
    for i in 0..600 {
        doc.push_str(&format!("## 절 {i}

문단 {i} **굵게**

| a | b |
|---|---|
| {i} | x |

"));
    }
    assert!(doc.len() < md_studio_preview::view_window::MIN_BYTES);
    set_text(cx, &h, &doc, 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    assert_eq!(cx.read(|cx| preview.read(cx).measure_budget_for_test(cx)), Some(crate::preview::MEASURE_BUDGET));
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    wait_until(cx, "블록", |cx| cx.read(|cx| preview.read(cx).block_count_for_test(cx)) == 1800);
    for _ in 0..3 {
        frame(cx, &h);
    }
    let rendered = cx.read(|cx| preview.read(cx).rendered_for_test(cx));
    assert!(rendered.contains("절 0") && rendered.contains("절 599"), "블록 모두 그대로");
}

/// 큰 문서 미리보기만 보기에서 키보드로 끝·처음으로 가면(마우스가 미리보기 위에 없어도) 그 둘레로 구간을 다시 만든다 — 예전에는
/// 먼 곳 빈 칸만 보이고 구간이 따라오지 않았다.
#[gpui::test]
fn preview_only_keyboard_end_rebuilds_the_window_at_the_end(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_preview");
    let doc = big_doc(7_000);
    assert!(doc.len() >= md_studio_preview::view_window::MIN_BYTES);
    set_text(cx, &h, &doc, 0..0);
    let t = active_tab(cx);
    let preview = cx.read(|cx| t.read(cx).preview_entity().clone());
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    wait_until(cx, "처음 구간", |cx| {
        frame(cx, &h);
        cx.read(|cx| preview.read(cx).settled_for_test(cx))
    });
    assert_eq!(cx.read(|cx| preview.read(cx).window_for_test().unwrap().seg.start_line), 0);
    // 끝으로(End 키와 같은 처리)
    cx.update(|cx| preview.update(cx, |p, cx| p.trace_key(1, cx)));
    wait_until(cx, "끝 구간", |cx| {
        frame(cx, &h);
        cx.executor().advance_clock(std::time::Duration::from_millis(150));
        cx.read(|cx| preview.read(cx).settled_for_test(cx) && preview.read(cx).window_for_test().is_some_and(|p| p.seg.end_line + 10 >= p.doc_lines))
    });
    frame(cx, &h);
    let (rendered, seg, n) = cx.read(|cx| {
        let p = preview.read(cx);
        let w = p.window_for_test().unwrap();
        (p.rendered_for_test(cx), w.seg, w.doc_lines)
    });
    assert!(rendered.contains("6999 줄"), "끝 줄이 그려졌다: {seg:?} / {n}, 그린 글 끝 {:?}", &rendered[rendered.len().saturating_sub(200)..]);
    // 숨은 편집기의 멈춘 맨 윗줄(0)로 되돌아가지 않는다
    for _ in 0..6 {
        frame(cx, &h);
        cx.executor().advance_clock(std::time::Duration::from_millis(150));
        cx.run_until_parked();
    }
    assert!(cx.read(|cx| preview.read(cx).window_for_test().is_some_and(|p| p.seg.start_line > 1_000)), "끝 구간 그대로");
    // 처음으로
    cx.update(|cx| preview.update(cx, |p, cx| p.trace_key(2, cx)));
    wait_until(cx, "처음 구간 다시", |cx| {
        frame(cx, &h);
        cx.executor().advance_clock(std::time::Duration::from_millis(150));
        cx.read(|cx| preview.read(cx).settled_for_test(cx) && preview.read(cx).window_for_test().is_some_and(|p| p.seg.start_line == 0))
    });
}
