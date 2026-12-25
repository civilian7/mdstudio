//! (2026-11-06) 실시간 미리보기 6차: 편집기 안 다이어그램·수식 울타리(`live_blocks.rs`), 코드 블록 상자, 표·그림 완성.

use super::*;

fn widgets_on(cx: &mut TestAppContext, h: &Harness) {
    run_command(cx, h, "view.live_preview");
    assert!(cx.read(crate::live_blocks::blocks_on));
}

fn drawn(cx: &mut TestAppContext, h: &Harness, sel: &'static str) -> Option<gpui::Bounds<gpui::Pixels>> {
    gpui::VisualTestContext::from_window(h.window, cx).debug_bounds(sel)
}

/// ```` ```dot ```` 울타리: 배경에서 구운 뒤 울타리 줄까지 덮어 그림(덮은 블록), 캐럿이 블록 안이면 원문 + 아래 빈 칸에 그림.
/// ```` ```math ```` 도 같은 방식(블록 수식). 글은 그대로.
#[gpui::test]
fn diagram_and_math_fences_draw_pictures_in_the_source(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "머리\n\n```dot\ndigraph { a -> b }\n```\n\n```math\nx^2 + 1\n```\n\n끝";
    let end = src.len();
    set_text(cx, &h, src, end..end);
    widgets_on(cx, &h);
    let e = editor(cx);
    // 덮는 블록 = 그림을 다 구웠다(굽는 중·실패는 덮지 않는다). 빈 칸은 그림이 원문 줄보다 높은 만큼만(2026-11-10)
    let covered = |cx: &mut TestAppContext, first: usize| cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.lines.start == first && b.cover));
    wait_until(cx, "다이어그램 그림", |cx| covered(cx, 2));
    wait_until(cx, "수식 울타리 그림", |cx| covered(cx, 6));
    frame(cx, &h);
    let pic = drawn(cx, &h, "md-live-diagram").expect("다이어그램 그림");
    assert!(pic.size.height > gpui::px(10.), "{pic:?}");
    // 덮었다: 그린 블록이 드러나지 않음
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert!(painted.iter().any(|(_, _, revealed)| !revealed), "{painted:?}");
    // (2026-11-12) 캐럿만 다이어그램 안으로 옮기면(글 변경 없음) 블록을 건너뛴 반대편으로 밀려 나가고 그림만 그대로 —
    // 직전 캐럿이 문서 끝(아래)이었으니 블록 앞 줄 끝
    // (2026-11-19) 덮은 블록은 전체 높이(`total_height`)로 정한다 — 원문 줄마다 한 행일 때의 빈 칸으로 비교
    let extra = |cx: &mut TestAppContext| {
        cx.read(|cx| {
            e.read(cx)
                .blocks()
                .iter()
                .find(|b| b.lines.start == 2)
                .map_or(0.0, |b| b.total_height().map_or(b.extra_below(), |t| (t - b.lines.len() as f32).max(0.0)))
        })
    };
    let base = extra(cx);
    let inside = src.find("a -> b").unwrap();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(inside..inside, cx)));
    frame(cx, &h);
    assert_eq!(cx.read(|cx| e.read(cx).cursor()), "머리\n".len(), "블록 앞 줄 끝으로 밀림");
    let id = cx.read(|cx| e.read(cx).blocks().iter().find(|b| b.lines.start == 2).map(|b| b.id)).unwrap();
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert!(painted.iter().any(|(bid, _, revealed)| *bid == id && !*revealed), "그림만: {painted:?}");
    // 「코드 편집」 상태(두 번 누르기와 같은 길)면 원문(드러남) + 원문 줄(3줄) 아래 그림 높이만큼 빈 칸에 그림
    let pic = drawn(cx, &h, "md-live-diagram").unwrap();
    double_click(cx, &h, pic.center());
    assert_eq!(cx.read(|cx| e.read(cx).cursor()), src.find("digraph").unwrap(), "여는 울타리 다음 줄 처음");
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert!(painted.iter().any(|(bid, _, revealed)| *bid == id && *revealed), "편집 상태 = 원문: {painted:?}");
    wait_until(cx, "편집 상태면 빈 칸이 원문 줄만큼 는다", |cx| extra(cx) > base + 2.5);
    frame(cx, &h);
    assert!(drawn(cx, &h, "md-live-diagram").is_some(), "원문 아래 빈 칸에 그림");
    // 액티브 라인: 블록 안이면 두 울타리 다 원문
    let hidden: Vec<String> = cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().map(|r| src[r.clone()].to_string()).collect());
    assert!(!hidden.iter().any(|t| t == "```dot"), "{hidden:?}");
    // 캐럿이 나가면 편집 상태가 끝나고 다시 줄어든다(그림 높이와 원문 줄 높이 중 큰 쪽만 차지 — 그림 위아래가 비지 않는다)
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(0..0, cx)));
    wait_until(cx, "캐럿이 나가면 빈 칸이 준다", |cx| (extra(cx) - base).abs() < 0.1);
    assert!(cx.read(|cx| crate::live_blocks::code_editing(&e, cx)).is_none());
    // 접히지 않은 선택이 블록을 걸쳐도 막지 않고 덮은 채
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(0..inside, cx)));
    frame(cx, &h);
    assert_eq!(cx.read(|cx| e.read(cx).selected_range()), 0..inside);
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert!(painted.iter().any(|(bid, _, revealed)| *bid == id && !*revealed), "선택이 걸쳐도 그림만: {painted:?}");
    assert_eq!(text(cx), src);
}

fn double_click(cx: &mut TestAppContext, h: &Harness, at: gpui::Point<gpui::Pixels>) {
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent};
    let mut vcx = gpui::VisualTestContext::from_window(h.window, cx);
    for n in [1, 2] {
        vcx.simulate_event(MouseDownEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: n, first_mouse: false });
        vcx.simulate_event(MouseUpEvent { button: MouseButton::Left, position: at, modifiers: Modifiers::none(), click_count: n });
    }
    cx.run_until_parked();
    frame(cx, h);
}

/// 그림 블록이 덮였고(그림을 다 구웠다) 드러나지 않았는가(마지막 그리기).
fn shut(cx: &mut TestAppContext, h: &Harness, e: &Entity<gpui_kit::component::input::EditorState>, first: usize) -> bool {
    frame(cx, h);
    cx.read(|cx| {
        let s = e.read(cx);
        let Some(id) = s.blocks().iter().find(|b| b.lines.start == first && b.cover).map(|b| b.id) else { return false };
        s.visible_blocks().iter().any(|(bid, _, revealed)| *bid == id && !*revealed)
    })
}

fn line_start(src: &str, line: usize) -> usize {
    src.split('\n').take(line).map(|l| l.len() + 1).sum()
}

/// (2026-11-12) 화살표로 지나가기: 위 → 아래면 블록 다음 줄 처음, 아래 → 위면 블록 앞 줄 끝으로 건너뛴다(덮은 채 그림만).
/// 다이어그램과 블록 수식이 바로 붙어 있으면 둘 다 건너뛴다. 그림 한 번 누르기도 같은 규칙(직전 캐럿 반대편).
#[gpui::test]
fn arrows_and_single_clicks_skip_over_pictures(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    // 0 머리 / 1 빈 / 2~4 dot / 5~7 math(붙음) / 8 빈 / 9 끝
    let src = "머리\n\n```dot\ndigraph { a -> b }\n```\n```math\nx^2 + 1\n```\n\n끝";
    set_text(cx, &h, src, 0..0);
    widgets_on(cx, &h);
    let e = editor(cx);
    wait_until(cx, "두 그림", |cx| shut(cx, &h, &e, 2) && shut(cx, &h, &e, 5));
    focus_editor(cx, &h);
    let caret = |cx: &mut TestAppContext| cx.read(|cx| e.read(cx).cursor());
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(line_start(src, 1)..line_start(src, 1), cx)));
    frame(cx, &h);
    press(cx, &h, "down");
    assert_eq!(caret(cx), line_start(src, 8), "위 → 아래: 붙은 두 블록을 건너 다음 줄 처음");
    assert!(shut(cx, &h, &e, 2) && shut(cx, &h, &e, 5));
    press(cx, &h, "up");
    assert_eq!(caret(cx), line_start(src, 1), "아래 → 위: 블록 앞 줄 끝(빈 줄)");
    assert!(shut(cx, &h, &e, 2) && shut(cx, &h, &e, 5));
    // 수식 그림 한 번 누르기: 직전 캐럿이 위 → 블록 다음 줄 처음(덮은 채)
    let pic = drawn(cx, &h, "md-live-math").expect("수식 그림");
    click(cx, &h, pic.center());
    assert_eq!(caret(cx), line_start(src, 8), "한 번 누르기 = 지나가기");
    assert!(shut(cx, &h, &e, 5));
    // 아래에서 다이어그램 한 번 누르기: 블록 앞 줄 끝
    let pic = drawn(cx, &h, "md-live-diagram").expect("다이어그램 그림");
    click(cx, &h, pic.center());
    assert_eq!(caret(cx), line_start(src, 1), "아래에서 누르기 = 앞 줄 끝");
    assert!(cx.read(|cx| crate::live_blocks::code_editing(&e, cx)).is_none());
    assert_eq!(text(cx), src);
}

/// (2026-11-12) 두 번 누르기로 「코드 편집」 → 원문이 보이고 그 안에서 친 글은 드러난 채(다시 굽는 동안에도), 캐럿이 나가면 다시 그림만.
/// 블록 수식도 같은 규칙.
#[gpui::test]
fn double_click_edits_the_code_until_the_caret_leaves(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    // 0 머리 / 1 빈 / 2~4 dot / 5 빈 / 6~8 math / 9 빈 / 10 끝
    let src = "머리\n\n```dot\ndigraph { a -> b }\n```\n\n```math\nx^2 + 1\n```\n\n끝";
    set_text(cx, &h, src, 0..0);
    widgets_on(cx, &h);
    let e = editor(cx);
    wait_until(cx, "두 그림", |cx| shut(cx, &h, &e, 2) && shut(cx, &h, &e, 6));
    focus_editor(cx, &h);
    let caret = |cx: &mut TestAppContext| cx.read(|cx| e.read(cx).cursor());
    // 블록 수식 두 번 누르기 → 편집 상태(캐럿은 여는 울타리 다음 줄 처음), 원문
    let pic = drawn(cx, &h, "md-live-math").expect("수식 그림");
    double_click(cx, &h, pic.center());
    assert_eq!(caret(cx), line_start(src, 7));
    assert!(!shut(cx, &h, &e, 6), "편집 상태 = 원문");
    assert_eq!(cx.read(|cx| crate::live_blocks::code_editing(&e, cx)), Some(6..9));
    // 블록 안에서 치기: 드러난 채(다시 굽는 동안에도), 캐럿 그대로
    press(cx, &h, "end");
    cx.simulate_input(h.window, " + 2");
    frame(cx, &h);
    let typed = cx.read(|cx| e.read(cx).value().to_string());
    assert!(typed.contains("x^2 + 1 + 2"), "{typed}");
    let at = caret(cx);
    wait_until(cx, "새 수식 그림", |cx| {
        frame(cx, &h);
        cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.lines.start == 6 && b.cover && !b.pinned))
            && drawn(cx, &h, "md-live-math").is_some()
    });
    assert!(!shut(cx, &h, &e, 6), "치는 동안 원문");
    assert_eq!(caret(cx), at, "캐럿 그대로");
    // 위아래로 블록 안을 다녀도 편집 상태
    press(cx, &h, "up");
    assert!(cx.read(|cx| crate::live_blocks::code_editing(&e, cx)).is_some());
    assert!(!shut(cx, &h, &e, 6));
    // 캐럿이 블록 밖(위 빈 줄)으로 나가면 다시 그림만
    press(cx, &h, "up");
    assert_eq!(caret(cx), line_start(src, 5));
    assert!(cx.read(|cx| crate::live_blocks::code_editing(&e, cx)).is_none());
    assert!(shut(cx, &h, &e, 6), "나가면 그림만");
    // 다이어그램도 두 번 누르기 → 편집, 그대로 아래로 나가면 다시 그림만
    let pic = drawn(cx, &h, "md-live-diagram").expect("다이어그램 그림");
    double_click(cx, &h, pic.center());
    assert_eq!(caret(cx), line_start(src, 3));
    assert!(!shut(cx, &h, &e, 2));
    press(cx, &h, "down");
    press(cx, &h, "down");
    assert_eq!(caret(cx), line_start(src, 5));
    assert!(shut(cx, &h, &e, 2), "나가면 그림만");
}

/// (2026-11-12) 손으로 울타리를 다 쳐서 그림이 막 구워졌을 때 캐럿이 아직 그 안이면 밀어내지 않고 편집 상태(원문).
/// 블록이 문서 끝이라 아래로 밀 줄이 없을 때도 편집 상태.
#[gpui::test]
fn typing_a_fence_closed_keeps_the_code_and_no_room_means_edit(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let src = "머리\n\n```dot\ndigraph { a -> b }\n\n\n끝";
    let at = line_start(src, 4);
    set_text(cx, &h, src, at..at);
    widgets_on(cx, &h);
    let e = editor(cx);
    focus_editor(cx, &h);
    frame(cx, &h);
    // 울타리를 닫는다(캐럿은 닫는 줄 끝 — 키 입력은 백틱 짝 맞추기가 끼어들어 글을 바로 넣는다)
    cx.update_window(h.window, |_, window, cx| e.update(cx, |s, cx| s.replace("```", window, cx))).unwrap();
    frame(cx, &h);
    assert_eq!(text(cx), "머리\n\n```dot\ndigraph { a -> b }\n```\n\n끝");
    wait_until(cx, "그림", |cx| {
        frame(cx, &h);
        drawn(cx, &h, "md-live-diagram").is_some()
    });
    assert_eq!(cx.read(|cx| e.read(cx).cursor()), at + 3, "밀리지 않음");
    assert!(!shut(cx, &h, &e, 2), "치던 중 = 원문");
    assert_eq!(cx.read(|cx| crate::live_blocks::code_editing(&e, cx)), Some(2..5));

    // 문서 끝 블록(뒤에 줄 없음): 위에서 내려와도 밀 곳이 없으니 편집 상태
    let src = "머리\n```dot\ndigraph { c -> d }\n```";
    set_text(cx, &h, src, 0..0);
    wait_until(cx, "끝 그림", |cx| shut(cx, &h, &e, 1));
    press(cx, &h, "down");
    assert_eq!(cx.read(|cx| e.read(cx).cursor()), line_start(src, 1), "밀리지 않음");
    assert!(!shut(cx, &h, &e, 1), "밀 곳이 없으면 원문");
}

/// 굽지 못한 다이어그램: 원문 그대로, 오류 문구도 그림도 없다(2026-11-13 사용자: 그리기 엔진이 처리하지 못하는 것은 막지 않되
/// 보이지 않는다). 굽는 동안에는 「그리는 중…」 한 줄이 잠깐 있다가, 실패가 확인되면 블록이 사라진다.
#[gpui::test]
fn broken_diagram_stays_plain_source_without_an_error(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "```dot\ndigraph { a -> \n```\n\n끝";
    let end = src.len();
    set_text(cx, &h, src, end..end);
    widgets_on(cx, &h);
    let e = editor(cx);
    wait_until(cx, "그리기 실패 뒤 블록 없음", |cx| {
        frame(cx, &h);
        cx.read(|cx| !e.read(cx).blocks().iter().any(|b| b.lines.start == 0))
    });
    assert!(drawn(cx, &h, "md-live-diagram-error").is_none() && drawn(cx, &h, "md-live-diagram").is_none(), "문구도 그림도 없다");
    assert_eq!(text(cx), src, "원문은 그대로");
}

fn click(cx: &mut TestAppContext, h: &Harness, at: gpui::Point<gpui::Pixels>) {
    let mut vcx = gpui::VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(at, gpui::MouseButton::Left, gpui::Modifiers::none());
    vcx.simulate_mouse_up(at, gpui::MouseButton::Left, gpui::Modifiers::none());
    cx.run_until_parked();
    frame(cx, h);
}

/// 코드 블록 상자: 블록 전체 바탕(줄 폭), 여는 울타리는 글자만 감추고 언어 이름 남김, 여는 줄 덮개(언어 꼬리표 + [복사]).
/// [복사]를 실제 마우스로 누르면 안쪽 글을 클립보드에(캐럿 그대로). 캐럿이 블록 안이면 덮개가 드러나고 두 울타리 원문.
#[gpui::test]
fn code_block_box_with_language_tag_and_copy_button(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "머리\n\n```rust\nlet x = 1;\n```\n\n끝";
    let end = src.len();
    set_text(cx, &h, src, end..end);
    widgets_on(cx, &h);
    let e = editor(cx);
    wait_until(cx, "코드 덮개", |cx| cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.lines == (2..3) && b.cover)));
    frame(cx, &h);
    // 바탕: 블록 전체 한 범위
    let areas: Vec<String> = cx.read(|cx| crate::live_preview::area_ranges(&e, cx).into_iter().map(|r| src[r].to_string()).collect());
    assert_eq!(areas, vec!["```rust\nlet x = 1;\n```"]);
    // 여는 울타리는 글자만 감춘다
    let hidden: Vec<String> = cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().map(|r| src[r.clone()].to_string()).collect());
    assert_eq!(hidden, vec!["```", "```"]);
    let head = drawn(cx, &h, "md-live-code-head").expect("여는 줄 덮개");
    // [복사]는 마우스가 코드 블록 위에 있을 때만(원본 `FHotFence`)
    assert!(drawn(cx, &h, "md-live-code-copy").is_none(), "마우스 없으면 단추 없음");
    gpui::VisualTestContext::from_window(h.window, cx).simulate_mouse_move(head.center(), None, gpui::Modifiers::none());
    cx.run_until_parked();
    frame(cx, &h);
    let copy = drawn(cx, &h, "md-live-code-copy").expect("복사 단추");
    assert!(copy.right() <= head.right() + gpui::px(0.5) && copy.left() > head.center().x, "오른쪽 끝: {copy:?} / {head:?}");
    let caret_before = cx.read(|cx| e.read(cx).cursor());
    click(cx, &h, copy.center());
    assert_eq!(cx.read_from_clipboard().and_then(|c| c.text()).as_deref(), Some("let x = 1;"));
    assert_eq!(cx.read(|cx| e.read(cx).cursor()), caret_before, "캐럿 그대로");
    // 블록 안 캐럿: 덮개가 드러나고 두 울타리 원문
    let inside = src.find("let").unwrap();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(inside..inside, cx)));
    frame(cx, &h);
    assert!(drawn(cx, &h, "md-live-code-head").is_none(), "블록 안 캐럿 = 원문");
    let hidden: Vec<String> = cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().map(|r| src[r.clone()].to_string()).collect());
    assert!(hidden.is_empty(), "{hidden:?}");
    assert_eq!(text(cx), src);
}

/// 시험용 24비트 BMP(가로 × 세로, 회색).
fn bmp(w: u32, h: u32) -> Vec<u8> {
    let row = (w * 3).div_ceil(4) * 4;
    let size = 54 + row * h;
    let mut b = Vec::with_capacity(size as usize);
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&size.to_le_bytes());
    b.extend_from_slice(&[0, 0, 0, 0]);
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&(w as i32).to_le_bytes());
    b.extend_from_slice(&(h as i32).to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&(row * h).to_le_bytes());
    b.extend_from_slice(&[0; 16]);
    b.resize(size as usize, 0x80);
    b
}

/// 그림 줄: 한 줄 여러 그림(마크다운·위키 `![[x]]`)을 원래 비율로 나란히(높이 최대 360), 없는 그림은 「그림 없음」 문구.
/// 그림 줄 아래 빈 칸 높이는 가장 높은 그림을 따른다.
#[gpui::test]
fn images_keep_ratio_side_by_side_with_status(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let dir = h.work();
    std::fs::write(dir.join("a.bmp"), bmp(40, 20)).unwrap();
    std::fs::write(dir.join("tall.bmp"), bmp(10, 900)).unwrap();
    let body = "![가](a.bmp) ![[tall.bmp|설명]]\n\n![[없음.png]]\n\n끝";
    save_to(cx, &h, "imgs.md", body);
    let end = body.len();
    let e = editor(cx);
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(end..end, cx)));
    widgets_on(cx, &h);
    let lh = cx.read(|cx| e.read(cx).text_geometry().map(|g| f32::from(g.line_height))).unwrap_or(20.0);
    // 두 그림 다 크기를 재면: 아래 빈 칸 = 360(긴 그림 상한) + 여백
    wait_until(cx, "그림 크기", |cx| {
        cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.lines.start == 0 && (b.extra_below() * lh - 368.0).abs() < 1.0))
    });
    frame(cx, &h);
    let mut vcx = gpui::VisualTestContext::from_window(h.window, cx);
    let first = vcx.debug_bounds("md-live-image-0").expect("첫 그림");
    let second = vcx.debug_bounds("md-live-image-1").expect("위키 그림");
    // 40 × 20 그림은 원래 크기(비율 2:1), 10 × 900 그림은 높이 360 으로 줄고 비율 그대로, 나란히
    assert!((first.size.width - gpui::px(40.)).abs() < gpui::px(1.) && (first.size.height - gpui::px(20.)).abs() < gpui::px(1.), "{first:?}");
    assert!((second.size.height - gpui::px(360.)).abs() < gpui::px(1.) && (second.size.width - gpui::px(4.)).abs() < gpui::px(1.), "{second:?}");
    assert!(second.left() > first.right() && (second.top() - first.top()).abs() < gpui::px(1.), "나란히: {first:?} {second:?}");
    // 없는 그림: 문구 한 줄
    wait_until(cx, "없음 문구", |cx| {
        frame(cx, &h);
        drawn(cx, &h, "md-live-image-error").is_some()
    });
    assert_eq!(text(cx), body);
}

/// 표 칸 접기: 긴 칸 글은 열 폭 안에서 접혀 행이 높아지고(최대 10줄) 표 위젯 아래 빈 칸이 그만큼 늘어난다. 칸 바로 고치기는 그대로.
#[gpui::test]
fn table_cells_wrap_and_rows_grow(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let long = "긴 글 ".repeat(60);
    let src = format!("머리\n\n| 이름 | 설명 |\n|---|---|\n| 가 | {long}|\n| 나 | 짧음 |\n\n끝");
    let end = src.len();
    set_text(cx, &h, &src, end..end);
    widgets_on(cx, &h);
    let e = editor(cx);
    wait_until(cx, "표 덮개", |cx| cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.lines == (2..6) && b.cover)));
    frame(cx, &h);
    let b = cx.read(|cx| e.read(cx).blocks().iter().find(|b| b.lines == (2..6)).cloned()).unwrap();
    // (2026-11-19) 표 블록은 전체 높이(= 표 위젯 높이)로 정한다
    let total = b.total_height().expect("표 블록 전체 높이");
    assert!(total - 4.0 >= 1.0, "긴 칸 행이 접혀 줄이 더 필요: {b:?}");
    assert!(total - 4.0 <= 9.0, "행 상한 10줄: {b:?}");
    let short = drawn(cx, &h, "md-live-cell-2-1").expect("짧은 칸");
    let tall = drawn(cx, &h, "md-live-cell-1-1").expect("긴 칸");
    assert!(tall.size.height > short.size.height * 1.5, "{tall:?} / {short:?}");
    // (2026-11-19, docs/99 2번) 원문 긴 칸 행(4 줄)이 편집기에서 여러 행으로 접혀도 표 아래 빈 띠가 없다: 블록(표 첫 줄 위 ~ 다음 빈 줄 위)
    // 높이 = 표 위젯 높이(격자 + 위아래 여백 8px). 예전엔 접힌 행 수만큼 더 높았다
    let tops = cx.read(|cx| e.read(cx).visible_line_tops());
    let top = |l: usize| tops.iter().find(|(x, _)| *x == l).map(|t| t.1).expect("줄 위치");
    let lh = cx.read(|cx| e.read(cx).text_geometry()).map(|g| g.line_height).expect("기하");
    assert!(top(5) - top(4) > lh * 1.5, "원문 긴 칸 행이 접혀야 재현: {tops:?}");
    let grid = drawn(cx, &h, "md-live-table-grid").expect("표 격자");
    let block_h = top(6) - top(2);
    assert!(block_h >= grid.size.height && block_h <= grid.size.height + gpui::px(17.), "빈 띠: 블록 {block_h:?} 격자 {grid:?}");
    assert_eq!(text(cx), src);
}

/// (2026-11-19, docs/99 3번) 한 줄이 아주 긴 블록 수식: 원문 줄이 편집기에서 여러 행으로 접히고 그림은 글 영역 폭에 맞춰 줄어도,
/// 블록 높이 = 줄여 그린 그림 높이 + 여백(8px) — 위아래 빈 띠가 없다. 예전엔 접힌 행 수 + 줄이기 전 그림 높이만큼 높았다.
#[gpui::test]
fn wide_block_math_has_no_blank_band(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "view.mode_editor");
    let terms: Vec<String> = (1..=90).map(|i| format!("x_{{{i}}}")).collect();
    let src = format!("$$\n{}\n$$\n\n끝", terms.join(" + "));
    let end = src.len();
    set_text(cx, &h, &src, end..end);
    widgets_on(cx, &h);
    let e = editor(cx);
    wait_until(cx, "수식 그림 덮개", |cx| cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.lines == (0..3) && b.cover && b.total_height().is_some())));
    wait_until(cx, "수식 그림", |cx| {
        frame(cx, &h);
        drawn(cx, &h, "md-live-math-img").is_some()
    });
    let pic = drawn(cx, &h, "md-live-math-img").expect("수식 그림");
    let area = drawn(cx, &h, "md-live-math").expect("수식 상자");
    assert!(pic.size.width <= area.size.width, "폭에 맞춰 줄였다: {pic:?} {area:?}");
    let tops = cx.read(|cx| e.read(cx).visible_line_tops());
    let top = |l: usize| tops.iter().find(|(x, _)| *x == l).map(|t| t.1).expect("줄 위치");
    let lh = cx.read(|cx| e.read(cx).text_geometry()).map(|g| g.line_height).expect("기하");
    // 덮인 원문 수식 줄은 끊지 않는다(한 행) — 예전엔 여러 행으로 접혀 그 높이가 블록 높이가 됐다
    assert!((top(2) - top(1) - lh).abs() < gpui::px(0.5), "덮인 원문 줄은 한 행: {tops:?}");
    // 블록 높이 = max(줄여 그린 그림 + 8px, 원문 세 줄)
    let block_h = top(3) - top(0);
    let want = (pic.size.height + gpui::px(8.)).max(lh * 3.);
    assert!((block_h - want).abs() < gpui::px(1.5), "블록 {block_h:?} 기대 {want:?} 그림 {pic:?}");
    assert_eq!(text(cx), src);
}
