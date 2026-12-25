//! (2026-11-08) 마우스를 올리면 뜨는 단추: 실제 마우스 움직임으로 대상(표·코드 블록)에서 단추까지 걸어가는 동안 단추가 계속 보이고,
//! 누르면 동작하는지. 사용자 보고 「실시간 미리보기의 표에 플로팅 툴바가 뜸. 하지만, 선택하러 가는 동안 사라짐. 표 영역 위에
//! 보여야함」(원인: 단추 줄이 `occlude` 라 단추 위에 오면 뒤의 표 묶음이 '마우스 올림'이 아니게 되어 사라졌고, 단추는 편집기 오른쪽
//! 끝에 있었다).

use super::*;
use gpui::{Bounds, Modifiers, MouseButton, Pixels, Point, VisualTestContext, point, px};

fn bounds(cx: &mut TestAppContext, h: &Harness, selector: &'static str) -> Option<Bounds<Pixels>> {
    frame(cx, h);
    VisualTestContext::from_window(h.window, cx).debug_bounds(selector)
}

/// 마지막으로 그린 화면 그대로(다시 그리지 않고) 그 요소 자리 — 한 프레임만 사라졌다 다시 뜨는 깜빡임도 잡는다.
fn drawn_now(cx: &mut TestAppContext, h: &Harness, selector: &'static str) -> Option<Bounds<Pixels>> {
    VisualTestContext::from_window(h.window, cx).debug_bounds(selector)
}

fn move_to(cx: &mut TestAppContext, h: &Harness, at: Point<Pixels>) {
    VisualTestContext::from_window(h.window, cx).simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
    frame(cx, h);
}

fn click(cx: &mut TestAppContext, h: &Harness, at: Point<Pixels>) {
    let mut vcx = VisualTestContext::from_window(h.window, cx);
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    frame(cx, h);
}

/// 마우스를 가만히 둔 채 시간이 흐른다(감추기 지연보다 길게).
fn dwell(cx: &mut TestAppContext, h: &Harness, ms: u64) {
    cx.executor().advance_clock(std::time::Duration::from_millis(ms));
    cx.run_until_parked();
    frame(cx, h);
}

fn lerp(a: Point<Pixels>, b: Point<Pixels>, t: f32) -> Point<Pixels> {
    point(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// `b` 자리에 바탕이 보이는 사각형이 실제로 그려졌는가(투명도 0으로 숨긴 단추는 바탕도 투명이라 아니다).
fn painted(cx: &mut TestAppContext, h: &Harness, b: Bounds<Pixels>) -> bool {
    cx.update_window(h.window, |_, window, _| {
        let s = window.scale_factor();
        window.rendered_quads().iter().any(|q| {
            let (x, y) = (q.bounds.origin.x.0 / s, q.bounds.origin.y.0 / s);
            let (w, ht) = (q.bounds.size.width.0 / s, q.bounds.size.height.0 / s);
            !q.background.is_transparent()
                && x <= f32::from(b.left()) + 1.5
                && y <= f32::from(b.top()) + 1.5
                && x + w >= f32::from(b.right()) - 1.5
                && y + ht >= f32::from(b.bottom()) - 1.5
                && w <= f32::from(b.size.width) + 24.
                && ht <= f32::from(b.size.height) + 24.
        })
    })
    .unwrap()
}

fn clipboard(cx: &mut TestAppContext) -> String {
    cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

fn live_on(cx: &mut TestAppContext, h: &Harness, src: &str) -> Entity<gpui_kit::component::input::EditorState> {
    // 실시간 미리보기는 편집기만 보기에서만 — 시험 기본은 나란히 보기
    run_command(cx, h, "view.mode_editor");
    set_text(cx, h, src, 0..0);
    run_command(cx, h, "view.live_preview");
    let e = editor(cx);
    wait_until(cx, "위젯", |cx| cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.cover)));
    frame(cx, h);
    e
}

/// 실시간 미리보기 표 단추 줄: 표 오른쪽 위(편집기 오른쪽 끝이 아니다)에 뜨고, 표 아래쪽 칸에서 단추까지 대각선으로 걸어가는 동안
/// 걸음마다 그려져 있다. 표를 떠나면 바로 사라지지 않고 잠시 뒤 사라진다. 단추 누르기는 동작하고 아래 칸 고치기로 새지 않는다.
#[gpui::test]
fn live_table_toolbar_sits_on_the_table_and_stays_while_reaching_it(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "머리\n\n|a|bbbb|\n|-|-|\n|ccc|d|\n|e|f|\n\n끝";
    live_on(cx, &h, src);
    assert!(bounds(cx, &h, "md-live-table-toolbar").is_none(), "마우스가 없으면 단추 없음");
    let grid = bounds(cx, &h, "md-live-table-grid").expect("표");
    let source = bounds(cx, &h, "md-source").expect("원문 칸");
    // 마지막 행 첫 칸
    let from = point(grid.left() + px(6.), grid.bottom() - px(6.));
    move_to(cx, &h, from);
    let bar = bounds(cx, &h, "md-live-table-toolbar").expect("표 위에 마우스 → 단추 줄");
    assert!(painted(cx, &h, bar), "단추 줄이 보인다");
    // 머리글 행 높이 — 단추 줄보다 좁은 표라 표 오른쪽에 바로 붙는다(머리글 칸을 다 가리지 않게)
    assert!(bar.top() >= grid.top() - px(0.5) && bar.top() < grid.top() + px(30.), "표 위쪽: {bar:?} / {grid:?}");
    assert!(bar.left() >= grid.right() - px(0.5) && bar.left() - grid.right() < px(12.), "표 오른쪽에 붙는다: {bar:?} / {grid:?}");
    assert!(source.right() - bar.right() > px(100.), "편집기 오른쪽 끝이 아니다: {bar:?} / {source:?}");
    // 표 → 단추로 대각선 걸음
    let tsv = bounds(cx, &h, "md-live-table-tsv").expect("TSV 단추");
    let hides = cx.read(crate::live_blocks::hide_counts)[0];
    for i in 1..=12 {
        move_to(cx, &h, lerp(from, tsv.center(), i as f32 / 12.));
        dwell(cx, &h, 100);
        let now = drawn_now(cx, &h, "md-live-table-toolbar").unwrap_or_else(|| panic!("{i}걸음에 사라짐"));
        assert!(painted(cx, &h, now), "{i}걸음에 안 보임");
    }
    // 단추 위에 머문다(감추기 지연보다 오래): 그대로 보인다
    for k in 0..10 {
        dwell(cx, &h, 100);
        assert!(drawn_now(cx, &h, "md-live-table-toolbar").is_some(), "단추 위에 머무는 동안 보인다({k})");
    }
    assert_eq!(cx.read(crate::live_blocks::hide_counts)[0], hides, "가는 동안·머무는 동안 한 번도 감추지 않는다(깜빡임 없음)");
    // 떠나면 잠시 뒤(바로는 아니다) 사라진다
    let away = point(grid.left() + px(6.), grid.bottom() + px(80.));
    move_to(cx, &h, away);
    assert!(bounds(cx, &h, "md-live-table-toolbar").is_some(), "떠나자마자 사라지지 않는다");
    cx.executor().advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert!(bounds(cx, &h, "md-live-table-toolbar").is_none(), "잠시 뒤 사라진다");
    // 다시 와서 누른다: TSV 복사, 아래 칸 고치기는 시작하지 않는다
    move_to(cx, &h, from);
    move_to(cx, &h, tsv.center());
    click(cx, &h, tsv.center());
    settle(cx, &h);
    let clip = clipboard(cx);
    assert!(clip.contains("a\tbbbb") && clip.contains("ccc\td"), "TSV: {clip:?}");
    assert!(bounds(cx, &h, "md-live-cell-input").is_none(), "칸 고치기로 새지 않는다");

    // 넓은 표: 단추 줄 오른쪽 끝 = 표 오른쪽 끝 안쪽
    let wide = "머리\n\n|이름이 아주 긴 머리글 칸|값을 적는 머리글 칸|\n|-|-|\n|가|1|\n\n끝";
    let e = editor(cx);
    cx.update(|cx| e.update(cx, |s, cx| s.set_selected_range(0..0, cx)));
    set_text(cx, &h, wide, 0..0);
    wait_until(cx, "넓은 표", |cx| cx.read(|cx| crate::live_blocks::shown_tables(&e, cx)).iter().any(|(_, r)| r[0][0].contains("아주")));
    let grid = bounds(cx, &h, "md-live-table-grid").expect("넓은 표");
    move_to(cx, &h, grid.center());
    let bar = bounds(cx, &h, "md-live-table-toolbar").expect("단추 줄");
    assert!(bar.right() <= grid.right() + px(0.5) && bar.right() >= grid.right() - px(12.), "표 오른쪽 끝 안: {bar:?} / {grid:?}");
    assert!(bar.top() >= grid.top() - px(0.5) && bar.bottom() <= grid.top() + px(60.), "머리글 행 안: {bar:?} / {grid:?}");
}

/// 실시간 미리보기 코드 블록 [복사]: 마우스가 코드 블록 어느 줄에 있든 보이고(원본 `FHotFence`), 몸통 줄에서 여는 줄 오른쪽 단추까지
/// 걸어가는 동안 계속 보이며, 누르면 안쪽 글을 복사한다. 블록을 떠나면 잠시 뒤 사라진다.
#[gpui::test]
fn live_code_copy_shows_over_the_whole_block_and_stays_while_reaching_it(cx: &mut TestAppContext) {
    let h = start(cx);
    let src = "머리\n\n```rust\nlet a = 1;\nlet b = 2;\nlet c = 3;\n```\n\n끝";
    let e = live_on(cx, &h, src);
    wait_until(cx, "코드 덮개", |cx| cx.read(|cx| e.read(cx).blocks().iter().any(|b| b.lines == (2..3) && b.cover)));
    let head = bounds(cx, &h, "md-live-code-head").expect("여는 줄 덮개");
    assert!(bounds(cx, &h, "md-live-code-copy").is_none(), "마우스가 없으면 단추 없음");
    let line_h = head.size.height;
    // 몸통 둘째 줄(`let b`)
    let from = point(head.left() + px(30.), head.center().y + line_h * 2.);
    move_to(cx, &h, from);
    let copy = bounds(cx, &h, "md-live-code-copy").expect("몸통 줄 위 → [복사]");
    let hides = cx.read(crate::live_blocks::hide_counts)[1];
    for i in 1..=10 {
        move_to(cx, &h, lerp(from, copy.center(), i as f32 / 10.));
        dwell(cx, &h, 100);
        assert!(drawn_now(cx, &h, "md-live-code-copy").is_some(), "{i}걸음에 사라짐");
    }
    for k in 0..10 {
        dwell(cx, &h, 100);
        assert!(drawn_now(cx, &h, "md-live-code-copy").is_some(), "단추 위에 머무는 동안 보인다({k})");
    }
    assert_eq!(cx.read(crate::live_blocks::hide_counts)[1], hides, "가는 동안·머무는 동안 한 번도 감추지 않는다(깜빡임 없음)");
    let caret = cx.read(|cx| e.read(cx).cursor());
    click(cx, &h, copy.center());
    assert_eq!(clipboard(cx), "let a = 1;\nlet b = 2;\nlet c = 3;");
    assert_eq!(cx.read(|cx| e.read(cx).cursor()), caret, "캐럿 그대로");
    // 닫는 울타리 줄도 블록이다
    move_to(cx, &h, point(head.left() + px(10.), head.center().y + line_h * 4.));
    assert!(bounds(cx, &h, "md-live-code-copy").is_some(), "닫는 울타리 줄");
    // 블록 밖(「끝」 줄): 잠시 뒤 사라진다
    move_to(cx, &h, point(head.left() + px(10.), head.center().y + line_h * 6.));
    assert!(bounds(cx, &h, "md-live-code-copy").is_some(), "떠나자마자 사라지지 않는다");
    cx.executor().advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert!(bounds(cx, &h, "md-live-code-copy").is_none(), "잠시 뒤 사라진다");
}

fn preview_of(cx: &mut TestAppContext) -> Entity<crate::preview::Preview> {
    let t = active_tab(cx);
    cx.read(|cx| t.read(cx).preview_entity().clone())
}

fn show_in_preview(cx: &mut TestAppContext, h: &Harness, doc: &str, shown: &str) {
    run_command(cx, h, "view.mode_split");
    let preview = preview_of(cx);
    set_text(cx, h, doc, 0..0);
    cx.update(|cx| preview.update(cx, |p, cx| p.refresh(cx)));
    let shown = shown.to_string();
    wait_until(cx, "미리보기", |cx| cx.read(|cx| preview.read(cx).rendered_for_test(cx)).contains(&shown));
    settle(cx, h);
}

/// 미리보기 표 단추(정렬·복사·이미지·편집): 내용 폭 표의 오른쪽 위에 뜬다(예전에는 미리보기 칸 오른쪽 끝), 표 칸에서 단추까지 걸어가는
/// 동안 계속 보이고 누르면 동작한다.
#[gpui::test]
fn preview_table_tools_sit_on_the_table_and_stay_while_reaching_them(cx: &mut TestAppContext) {
    let h = start(cx);
    show_in_preview(cx, &h, "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n", "3");
    use gpui_kit::component::ActiveTheme as _;
    let shade: gpui::Hsla = cx.read(|cx| cx.theme().foreground.opacity(0.06));
    // 머리글 행(음영 사각형)
    let head = cx
        .update_window(h.window, |_, window, _| {
            let s = window.scale_factor();
            window.rendered_quads().iter().find(|q| q.background == shade.into()).map(|q| {
                Bounds::new(point(px(q.bounds.origin.x.0 / s), px(q.bounds.origin.y.0 / s)), gpui::size(px(q.bounds.size.width.0 / s), px(q.bounds.size.height.0 / s)))
            })
        })
        .unwrap()
        .expect("머리글 행");
    let tools = bounds(cx, &h, "md-preview-table-tools").expect("표 단추(자리)");
    assert!(!painted(cx, &h, tools), "마우스가 없으면 안 보인다");
    let win_w = cx.update_window(h.window, |_, w, _| w.viewport_size().width).unwrap();
    // 둘째 몸통 행
    let from = point(head.left() + px(6.), head.bottom() + head.size.height * 1.5);
    move_to(cx, &h, from);
    let tools = bounds(cx, &h, "md-preview-table-tools").expect("표 단추");
    assert!(painted(cx, &h, tools), "표 위에 마우스 → 보인다");
    assert!(tools.top() >= head.top() - px(4.) && tools.top() < head.bottom(), "표 위쪽: {tools:?} / {head:?}");
    assert!(tools.left() < head.right() + px(2.), "표와 붙어 있다: {tools:?} / {head:?}");
    assert!(win_w - tools.right() > px(100.), "미리보기 오른쪽 끝이 아니다: {tools:?} / 창 {win_w:?}");
    let copy = bounds(cx, &h, "md-preview-table-copy").expect("복사 단추");
    for i in 1..=12 {
        move_to(cx, &h, lerp(from, copy.center(), i as f32 / 12.));
        dwell(cx, &h, 100);
        assert!(painted(cx, &h, tools), "{i}걸음에 안 보임");
    }
    for k in 0..10 {
        dwell(cx, &h, 100);
        assert!(painted(cx, &h, tools), "단추 위에 머무는 동안 보인다({k})");
    }
    click(cx, &h, copy.center());
    let clip = clipboard(cx);
    assert!(clip.contains("a\tb") && clip.contains("3\t4"), "TSV: {clip:?}");
}

/// 미리보기 코드 블록 [복사]: 블록 안 어디서든 단추까지 걸어가는 동안 보이고, 누르면 복사한다.
#[gpui::test]
fn preview_code_copy_stays_while_reaching_it(cx: &mut TestAppContext) {
    let h = start(cx);
    show_in_preview(cx, &h, "```\nlet x = 1;\nlet y = 2;\nlet z = 3;\n```\n", "let z");
    let copy = bounds(cx, &h, "md-preview-code-copy").expect("복사 단추(자리)");
    assert!(!painted(cx, &h, copy), "마우스가 없으면 안 보인다");
    let from = point(copy.left() - px(160.), copy.bottom() + px(30.));
    move_to(cx, &h, from);
    assert!(painted(cx, &h, copy), "코드 블록 위 → 보인다");
    for i in 1..=10 {
        move_to(cx, &h, lerp(from, copy.center(), i as f32 / 10.));
        dwell(cx, &h, 100);
        assert!(painted(cx, &h, copy), "{i}걸음에 안 보임");
    }
    for k in 0..10 {
        dwell(cx, &h, 100);
        assert!(painted(cx, &h, copy), "단추 위에 머무는 동안 보인다({k})");
    }
    click(cx, &h, copy.center());
    assert_eq!(clipboard(cx), "let x = 1;\nlet y = 2;\nlet z = 3;");
}
