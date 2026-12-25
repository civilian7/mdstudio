//! 실시간 미리보기(2026-11-08 부활): 소스 안 위젯(제목 배율·표·수식·그림 — 예전 `d7.rs`·`e8.rs` 시험을 옮김), 편집기만 보기
//! 판정, 상태 표시줄 칸, 표 도구 단추(원본 `PaintTableZone`).

use super::*;
use gpui::{Modifiers, MouseButton, VisualTestContext};

fn bounds(cx: &mut TestAppContext, h: &Harness, selector: &'static str) -> Option<gpui::Bounds<gpui::Pixels>> {
    frame(cx, h);
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.debug_bounds(selector)
}

fn click(cx: &mut TestAppContext, h: &Harness, at: gpui::Point<gpui::Pixels>) {
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    frame(cx, h);
}

/// 마우스를 표 위젯 가운데로 옮긴다(표 단추는 마우스가 표 위에 있을 때만 그린다).
fn hover_table(cx: &mut TestAppContext, h: &Harness) {
    let grid = bounds(cx, h, "md-live-table-grid").expect("표 위젯");
    VisualTestContext::from_window(h.window, cx).simulate_mouse_move(grid.center(), None, Modifiers::none());
    cx.run_until_parked();
    frame(cx, h);
}

fn widgets_on(cx: &mut TestAppContext, h: &Harness) {
    run_command(cx, h, "view.live_preview");
    // 표기 감추기·소스 안 위젯은 기본 켬 — 실시간 미리보기만 켜면 된다
    assert!(cx.read(crate::live_blocks::blocks_on));
}

fn blocks_of(cx: &mut TestAppContext) -> Vec<(std::ops::Range<usize>, usize, bool)> {
    let e = editor(cx);
    cx.read(|cx| e.read(cx).blocks().iter().map(|b| (b.lines.clone(), b.rows_below, b.cover)).collect())
}

/// (8차 E) 블록의 (글자 배율, 소수 빈 칸). (2026-11-19) 전체 높이(`total_height`)로 정한 블록은 원문 줄마다 한 행일 때의 빈 칸
/// (전체 높이 − 덮는 줄 수, 0 아래 없음)으로 본다 — 줄이 접히면 포크가 그만큼 빈 칸을 줄인다.
fn heights_of(cx: &mut TestAppContext) -> Vec<(f32, f32)> {
    let e = editor(cx);
    cx.read(|cx| {
        e.read(cx)
            .blocks()
            .iter()
            .map(|b| (b.text_scale(), b.total_height().map_or(b.extra_below(), |t| (t - b.lines.len() as f32).max(0.0))))
            .collect()
    })
}

/// 제목·표: 실시간 미리보기를 켜면(위젯은 기본 켬 — 2026-11-06) 제목은 덮지 않고 글자 배율만(원본 `MdLiveHeadingScale`: 1단계 1.6,
/// 3단계 1.3 — 안쪽 꾸밈이 그대로 보이게), 표는 원문 줄을 덮어 그리고 캐럿이 들어간 표는 같은 프레임에 원문이 드러난다.
/// 글·기록은 그대로, 끄면 블록이 사라진다. (예전 기대값 "제목도 덮음·3단계 1.15배"는 제목을 덮어 그리던 7차 D 방식이라 고쳤다.)
#[gpui::test]
fn widgets_cover_headings_and_tables_until_the_caret_enters(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "# 제목

| a | b |
|:--|--:|
| 1 | 2 |

### 셋

끝";
    set_text(cx, &h, src, src.len()..src.len());
    // 실시간 미리보기가 꺼져 있으면 그리지 않는다
    assert!(!cx.read(crate::live_blocks::blocks_on));
    run_command(cx, &h, "view.live_preview");
    assert!(cx.read(crate::live_blocks::blocks_on));
    wait_until(cx, "위젯 블록", |cx| !blocks_of(cx).is_empty());
    assert_eq!(blocks_of(cx), vec![(0..1, 0, false), (2..5, 0, true), (6..7, 0, false)]);
    // 표 빈 칸 = 원본 높이(행마다 줄 높이 + 12px, 위아래 8px)에서 원문 세 줄을 뺀 만큼
    let hs = heights_of(cx);
    assert_eq!((hs[0], hs[2]), ((1.6, 0.0), (1.3, 0.0)));
    let ed = editor(cx);
    let lh = cx.read(|cx| ed.read(cx).text_geometry()).map(|g| f32::from(g.line_height)).expect("기하");
    let want = ((2.0 * lh + 2.0 * 12.0 + 16.0) / lh - 3.0).max(0.0);
    assert!(hs[1].0 == 1.0 && (hs[1].1 - want).abs() < 0.01, "{hs:?} · 기대 {want}");
    frame(cx, &h);
    let e = editor(cx);
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert_eq!(painted.len(), 1, "제목은 덮어 그리지 않고 표만: {painted:?}");
    assert!(!painted[0].2, "캐럿이 밖이면 표를 덮는다");
    // 제목 줄 높이 = 글꼴 크기만큼(1.6배): 다음 줄(빈 줄 1)이 1.6 줄 높이 아래
    let tops = cx.read(|cx| e.read(cx).visible_line_tops());
    let ratio = (tops[1].1 - tops[0].1) / (tops[2].1 - tops[1].1);
    assert!((ratio - 1.6).abs() < 0.01, "제목 줄은 1.6 줄 높이: {tops:?}");
    // 표 칸으로 캐럿 → 표가 드러난다(같은 프레임 — 원문 아래 빈 칸은 남아 아래 글이 흔들리지 않고, 표는 그리지 않는다)
    let cell = src.find("| 1").unwrap() + 2;
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(cell..cell, cx)));
    frame(cx, &h);
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert!(painted.iter().all(|p| p.2), "표는 원문: {painted:?}");
    assert_eq!(text(cx), src, "글은 그대로");
    // 표 칸 고치기: 블록이 줄을 따라가고(빈 칸 그대로), 실행 취소 한 번이면 원래 글
    focus_editor(cx, &h);
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(cell..cell, cx)));
    press(cx, &h, "9");
    assert_eq!(blocks_of(cx)[1].0, 2..5);
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), src);
    // 끄면 블록이 사라진다
    run_command(cx, &h, "view.live_preview");
    wait_until(cx, "블록 지움", |cx| blocks_of(cx).is_empty());
}

/// 긴 제목·setext·제목 안 꾸밈(2026-11-06): 48칸 넘는 긴 제목도 배율(포크가 `너비 ÷ 배율`로 끊는다), setext 는 글 줄에 배율 +
/// 밑줄 줄을 덮는 선, 제목 안 굵게·링크는 감추기 + 꾸밈(덮어 그리지 않음)이라 그대로 남는다.
#[gpui::test]
fn long_and_setext_headings_scale_without_covering(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let long = "가".repeat(60);
    let src = format!("## {long}

제목 **굵게** [링크](a.md)
===

###### 여섯

끝");
    let end = src.len();
    set_text(cx, &h, &src, end..end);
    run_command(cx, &h, "view.live_preview");
    wait_until(cx, "위젯 블록", |cx| blocks_of(cx).len() == 3);
    // 긴 2단계 제목(배율 1.45) · setext 글 줄(1단계 1.6) · setext 밑줄(덮음) — 6단계는 1배라 블록 없음
    assert_eq!(blocks_of(cx), vec![(0..1, 0, false), (2..3, 0, false), (3..4, 0, true)]);
    assert_eq!(heights_of(cx), vec![(1.45, 0.0), (1.6, 0.0), (1.0, 0.0)]);
    frame(cx, &h);
    let e = editor(cx);
    // 밑줄 줄은 선으로 덮는다
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert_eq!(painted.len(), 1, "{painted:?}");
    // 제목 안 표기는 감추고(`**`·`[`·`](a.md)`) 굵게·링크 꾸밈은 남는다
    wait_until(cx, "감추기", |cx| !cx.read(|cx| e.read(cx).effective_concealed_ranges()).is_empty());
    let hidden: Vec<String> = cx.read(|cx| e.read(cx).effective_concealed_ranges().iter().map(|r| src[r.clone()].to_string()).collect());
    assert!(hidden.contains(&"**".to_string()) && hidden.contains(&"](a.md)".to_string()), "{hidden:?}");
    let strong = src.find("굵게").unwrap();
    let styled = cx.read(|cx| crate::live_preview::decoration_at(&e, strong, cx));
    assert!(styled.is_some_and(|s| s.font_weight.is_some()), "제목 안 굵게 꾸밈: {styled:?}");
}

/// 블록 수식: RaTeX 그림을 배경에서 굽고, 그림 높이만큼 원문 아래 빈 칸을 둔다. 캐럿이 수식 안이면 원문 + 빈 칸의 그림(보면서
/// 고치기), 밖이면 원문 위를 그림으로 덮는다. 홀로 선 그림 줄은 덮지 않고 아래 빈 칸에.
#[gpui::test]
fn math_blocks_reserve_rows_and_preview_below_the_source(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "$$\n\\frac{a}{b}\n$$\n\n글";
    set_text(cx, &h, src, 4..4); // 캐럿은 수식 안
    run_command(cx, &h, "view.live_preview");
    wait_until(cx, "수식 그림 빈 칸", |cx| heights_of(cx).first().is_some_and(|b| b.1 > 0.0));
    let (lines, _, cover) = blocks_of(cx)[0].clone();
    assert_eq!((lines, cover), (0..3, true));
    // (8차 E) 빈 칸은 그림 높이 그대로(줄 단위로 올리지 않는다)
    let rows = heights_of(cx)[0].1;
    assert!(rows > 0.5 && rows.fract() != 0.0, "그림 높이만큼(소수): {rows}");
    frame(cx, &h);
    let e = editor(cx);
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert_eq!(painted.len(), 1);
    // (2026-11-12) 글을 바꿀 때 캐럿이 수식 안이었다 = 「코드 편집」 상태(live_blocks::guard_caret)
    assert!(painted[0].2, "편집 상태: 원문이 보이고 그림은 빈 칸에");
    let end = src.len();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(end..end, cx)));
    frame(cx, &h);
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert!(!painted[0].2, "캐럿이 밖: 원문까지 덮는다");
    // 덮으면 빈 칸은 그림 높이에서 원문 줄(3줄)만큼 뺀 것(2026-11-10)
    let now = heights_of(cx)[0].1;
    assert!((now - (rows - 3.0).max(0.0)).abs() < 0.01, "덮으면 원문 줄만큼 준다: {now} / {rows}");
}

/// 캐럿이 제목 줄에 있어도 원문이 큰 글씨: 캐럿 높이·줄 높이가 배율만큼, 캐럿을 옮겨도 줄 위치가 그대로(화면이 튀지 않음).
#[gpui::test]
fn caret_line_heading_is_big_in_the_source(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "# 큰 제목\n\n본문 줄\n";
    let end = "# 큰 제목".len();
    set_text(cx, &h, src, end..end);
    let e = editor(cx);
    // 위젯을 켜기 전 같은 자리 캐럿 x(글 0칸 기준)
    let plain = cx.read(|cx| e.read(cx).text_geometry()).map(|g| g.caret_x - g.text_left).expect("기하");
    widgets_on(cx, &h);
    wait_until(cx, "제목 배율", |cx| cx.read(|cx| e.read(cx).blocks().first().is_some_and(|b| b.text_scale() > 1.0)));
    frame(cx, &h);
    // 캐럿이 제목 줄: 원문이 드러나 덧그림이 없다(제목은 빈 칸도 없어 그리지 않는다)
    let painted = cx.read(|cx| e.read(cx).visible_blocks());
    assert!(painted.is_empty(), "캐럿이 제목 줄: 원문이 보인다 {painted:?}");
    let caret_on_heading = cx.read(|cx| e.read(cx).text_geometry()).expect("기하");
    let tops = cx.read(|cx| e.read(cx).visible_line_tops());
    // 캐럿을 본문 줄로 옮겨도 줄 위치가 같다(배율은 캐럿과 무관)
    let body = src.find("본문").unwrap();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(body..body, cx)));
    frame(cx, &h);
    assert_eq!(cx.read(|cx| e.read(cx).visible_line_tops()), tops, "줄 위치는 캐럿과 무관");
    let lh = caret_on_heading.line_height;
    assert!((tops[1].1 - tops[0].1) > lh * 1.5, "제목 줄 높이가 배율만큼: {tops:?}");
    // 캐럿 x: 큰 글씨 끝 — 배율 1.6 만큼 오른쪽(원문을 큰 글꼴로 배치)
    let g = caret_on_heading;
    let ratio = (g.caret_x - g.text_left) / plain;
    assert!((1.5..1.7).contains(&ratio), "큰 글씨 끝 캐럿: {ratio}배");
    assert_eq!(text(cx), src, "글은 그대로");
}

/// 표 위젯 칸 누르기 → 그 칸에 입력란, 고쳐 Enter → 원문 표 줄의 그 칸만 다시 쓰고(다른 칸·구분 줄 그대로), 실행 취소 한 번이면 원래 글.
#[gpui::test]
fn table_widget_cell_edits_in_place(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "머리\n\n| 이름 | 값 |\n|:--|--:|\n| 가 | 1 |\n| 나 | 2 |\n\n끝";
    set_text(cx, &h, src, 0..0);
    widgets_on(cx, &h);
    let e = editor(cx);
    wait_until(cx, "표 위젯", |cx| cx.read(|cx| e.read(cx).blocks().len() >= 1));
    let cell = bounds(cx, &h, "md-live-cell-2-1").expect("2행 2열 칸(나 | 2 의 2)");
    click(cx, &h, cell.center());
    assert!(bounds(cx, &h, "md-live-cell-input").is_some(), "칸 자리에 입력란");
    // 글 전체가 골라져 있다 → 그대로 치면 바뀐다
    press(cx, &h, "4 2");
    press(cx, &h, "enter");
    let want = "머리\n\n| 이름 | 값 |\n|:--|--:|\n| 가 | 1 |\n| 나 | 42 |\n\n끝";
    assert_eq!(text(cx), want, "그 칸만 다시 쓴다");
    assert!(bounds(cx, &h, "md-live-cell-input").is_none(), "Enter 뒤 위젯으로 돌아간다");
    // 실행 취소 한 번
    focus_editor(cx, &h);
    press(cx, &h, "secondary-z");
    assert_eq!(text(cx), src, "실행 취소 한 번이면 원래 글");
    // 머리글 칸도(0행)
    wait_until(cx, "표 위젯 다시", |cx| cx.read(|cx| !e.read(cx).blocks().is_empty()));
    let head = bounds(cx, &h, "md-live-cell-0-0").expect("머리글 칸");
    click(cx, &h, head.center());
    press(cx, &h, "N a m e");
    press(cx, &h, "enter");
    assert!(text(cx).starts_with("머리\n\n| Name | 값 |\n|:--|--:|"), "{}", text(cx));
}

/// 문장 속 수식: `$…$` 범위가 그림 폭만큼의 줄 안 칸이 되고(그림이 구워진 뒤), 캐럿이 그 수식에 닿으면(양 끝 포함) 원문. 글은 그대로.
/// (2026-11-06 드러내기 단위: 예전 "캐럿이 그 줄에 오면 원문"은 줄 단위 규칙이라, 같은 줄 다른 곳의 캐럿은 칸을 그대로 두도록 고쳤다.)
#[gpui::test]
fn inline_math_is_drawn_in_a_gap_off_the_caret_line(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "글 $a^2+b$ 끝\n\n둘째 줄";
    let last = src.len();
    set_text(cx, &h, src, last..last);
    widgets_on(cx, &h);
    let e = editor(cx);
    wait_until(cx, "문장 속 수식 칸", |cx| cx.read(|cx| !e.read(cx).inline_boxes().is_empty()));
    let r = cx.read(|cx| e.read(cx).inline_boxes()[0].range.clone());
    assert_eq!(&src[r.clone()], "$a^2+b$");
    frame(cx, &h);
    assert_eq!(cx.read(|cx| e.read(cx).effective_inline_boxes().len()), 1, "캐럿이 다른 줄: 칸");
    // 같은 줄 수식 밖: 칸 그대로(원본 표기 단위 드러내기)
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(0..0, cx)));
    frame(cx, &h);
    assert_eq!(cx.read(|cx| e.read(cx).effective_inline_boxes().len()), 1, "같은 줄 수식 밖: 칸");
    // 캐럿을 수식 가장자리로 → 원문
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(r.start..r.start, cx)));
    frame(cx, &h);
    assert!(cx.read(|cx| e.read(cx).effective_inline_boxes().is_empty()), "수식에 닿은 캐럿은 원문");
    assert_eq!(text(cx), src);
    // 실시간 미리보기를 끄면 칸이 사라진다
    run_command(cx, &h, "view.live_preview");
    wait_until(cx, "칸 지움", |cx| cx.read(|cx| e.read(cx).inline_boxes().is_empty()));
}

/// 열린 편집기의 (감춘 범위 수, 블록 수, 블록 그리개가 있는가).
fn live_state(cx: &mut TestAppContext) -> (usize, usize, bool) {
    let e = editor(cx);
    cx.read(|cx| {
        let s = e.read(cx);
        (s.concealed_ranges().len(), s.blocks().len(), s.has_block_renderer())
    })
}

/// (2026-11-08) 실시간 미리보기는 **편집기만 보기**에서만 그린다: 나란히·미리보기만으로 바꾸면 감추기·위젯을 걷고(설정은 그대로),
/// 그동안 메뉴·명령은 흐림이라 켜고 끌 수 없다. 편집기만 보기로 돌아오면 다시 건다.
#[gpui::test]
fn live_preview_only_in_editor_view_mode(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "# 제목\n\n**굵게** 글\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n끝";
    set_text(cx, &h, src, src.len()..src.len());
    widgets_on(cx, &h);
    wait_until(cx, "감추기·위젯", |cx| {
        let (c, b, _) = live_state(cx);
        c > 0 && b > 0
    });
    // 나란히 보기: 걷는다, 설정은 켠 채
    run_command(cx, &h, "view.mode_split");
    wait_until(cx, "나란히: 걷음", |cx| live_state(cx) == (0, 0, false));
    assert!(cx.read(crate::live_preview::enabled), "설정은 그대로");
    assert!(!cx.read(crate::live_preview::toggle_available), "나란히에서는 켜고 끌 수 없다");
    let enabled = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).get("view.live_preview").map(|s| s.is_enabled(cx)));
    assert_eq!(enabled, Some(false), "보기 메뉴 항목 흐림");
    // 명령으로 와도 바꾸지 않는다
    cx.update(|cx| {
        let _ = lumi_shell::dispatch(cx, "view.live_preview");
    });
    cx.run_until_parked();
    assert!(cx.read(crate::live_preview::enabled));
    // 미리보기만: 여전히 걷힌 채
    run_command(cx, &h, "view.mode_preview");
    settle(cx, &h);
    assert_eq!(live_state(cx), (0, 0, false));
    // 편집기만 보기로 돌아오면 다시 건다
    run_command(cx, &h, "view.mode_editor");
    wait_until(cx, "편집기만: 다시", |cx| {
        let (c, b, r) = live_state(cx);
        c > 0 && b > 0 && r
    });
    assert_eq!(text(cx), src, "글은 그대로");
}

/// 상태 표시줄 칸(원본 `FLivePreviewPanel`): 누르면 켜고 끈다. 편집기만 보기가 아니면 칸이 숨는다(해당 없음).
#[gpui::test]
fn status_bar_chip_toggles_live_preview(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    set_text(cx, &h, "**굵게**\n\n끝", 0..0);
    assert!(!cx.read(crate::live_preview::enabled), "기본 끔");
    let chip = bounds(cx, &h, "md-status-live").expect("상태 표시줄 칸");
    click(cx, &h, chip.center());
    assert!(cx.read(crate::live_preview::enabled), "눌러서 켬");
    assert!(cx.read(|cx| crate::manage::editor_prefs::current(cx).live_preview), "설정에 남는다");
    let chip = bounds(cx, &h, "md-status-live").expect("칸");
    click(cx, &h, chip.center());
    assert!(!cx.read(crate::live_preview::enabled), "다시 눌러 끔");
    // 나란히 보기에서는 칸이 없다
    run_command(cx, &h, "view.mode_split");
    assert!(bounds(cx, &h, "md-status-live").is_none(), "편집기만 보기가 아니면 칸을 숨긴다");
    assert!(!cx.read(crate::live_preview::enabled));
    run_command(cx, &h, "view.mode_editor");
    assert!(bounds(cx, &h, "md-status-live").is_some(), "편집기만 보기로 돌아오면 다시 보인다");
}

/// 표 도구 단추(원본 `PaintTableZone`): 표 위에 [표 맞추기][TSV 복사][이미지로 복사][표 편집], 누르면 캐럿을 그 표로 옮겨 셸 명령.
/// 읽기 전용이면 맞추기·편집이 없다.
#[gpui::test]
fn table_widget_toolbar_runs_table_commands(cx: &mut TestAppContext) {
    let h = start(cx);
    // 실시간 미리보기는 편집기만 보기에서만(2026-11-08) — 시험 기본은 나란히 보기
    run_command(cx, &h, "view.mode_editor");
    let src = "머리\n\n|a|bbbb|\n|-|-|\n|ccc|d|\n\n끝";
    set_text(cx, &h, src, 0..0);
    widgets_on(cx, &h);
    let e = editor(cx);
    wait_until(cx, "표 위젯", |cx| cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.cover)));
    hover_table(cx, &h);
    for sel in ["md-live-table-toolbar", "md-live-table-format", "md-live-table-tsv", "md-live-table-image", "md-live-table-edit"] {
        assert!(bounds(cx, &h, sel).is_some(), "단추: {sel}");
    }
    // TSV 복사: 클립보드에 탭 구분, 캐럿은 표 머리글 줄로
    let tsv = bounds(cx, &h, "md-live-table-tsv").unwrap();
    click(cx, &h, tsv.center());
    settle(cx, &h);
    let clip = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
    assert!(clip.contains("a\tbbbb") && clip.contains("ccc\td"), "탭 구분: {clip:?}");
    let caret = cx.read(|cx| e.read(cx).cursor());
    assert_eq!(caret, src.find("|a|").unwrap(), "캐럿이 표 머리글 줄 처음");
    // 표 맞추기: 캐럿을 밖으로 빼 위젯을 다시 그린 뒤 누른다
    let end = src.len();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(end..end, cx)));
    frame(cx, &h);
    hover_table(cx, &h);
    let fit = bounds(cx, &h, "md-live-table-format").expect("맞추기");
    click(cx, &h, fit.center());
    settle(cx, &h);
    let t = text(cx);
    let widths: Vec<usize> = t.lines().filter(|l| l.starts_with('|')).map(|l| l.chars().count()).collect();
    assert!(widths.len() == 3 && widths.windows(2).all(|w| w[0] == w[1]), "맞춘 표: {t:?}");
    // 읽기 전용: 맞추기·편집 단추 없음
    run_command(cx, &h, "view.read_only");
    let end = text(cx).len();
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(end..end, cx)));
    frame(cx, &h);
    hover_table(cx, &h);
    assert!(bounds(cx, &h, "md-live-table-tsv").is_some());
    assert!(bounds(cx, &h, "md-live-table-format").is_none() && bounds(cx, &h, "md-live-table-edit").is_none(), "읽기 전용");
    run_command(cx, &h, "view.read_only");
}
