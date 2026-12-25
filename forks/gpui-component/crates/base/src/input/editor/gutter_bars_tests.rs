// lumiStudio: 새 파일 (2026-11-06) — 거터 색 막대(겹침 모드)·좁은 거터 접기 칸 시험(`state.rs` 시험 모듈 안에 붙는다)
use super::*;
use gpui::{Hsla, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use std::cell::Cell;
use std::rc::Rc;

use crate::input::{EditorRegion, GutterAction, GutterBar, GutterBarShape, GutterPart};

const TEXT: &str = "{$REGION 제목}\n\n본문\n\n{$ENDREGION}\n\n끝";

/// 줄 번호·북마크 칸·접기를 켠 편집기(5자리 줄 번호 고정). `compact` = 좁은 거터.
fn editor(cx: &mut TestAppContext, compact: bool) -> (Entity<InputBaseState<EditorMode>>, VisualTestContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::build_editor(cx, |s| s.line_number(true).bookmark_gutter(true).folding(true).region_folding(true));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input.clone();
    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            s.set_compact_gutter(compact, cx);
            s.set_min_line_number_digits(Some(5), cx);
            s.set_value(TEXT, window, cx);
            s.focus(window, cx);
        });
    });
    cx.run_until_parked();
    (input, cx)
}

fn redraw(input: &Entity<InputBaseState<EditorMode>>, cx: &mut VisualTestContext) {
    cx.update(|_, cx| input.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
}

fn gutter(input: &Entity<InputBaseState<EditorMode>>, cx: &mut VisualTestContext) -> (Pixels, Pixels) {
    input.read_with(cx, |s, _| s.text_geometry().map(|g| (g.gutter_width, g.gutter_right)).expect("기하"))
}

const GREEN: Hsla = Hsla { h: 0.33, s: 0.9, l: 0.4, a: 1. };
const RED: Hsla = Hsla { h: 0.0, s: 0.9, l: 0.5, a: 1. };

fn style() -> crate::input::GutterBarStyle {
    Rc::new(|a: &GutterAction, _: &App| match a.tag {
        1 => Some(GutterBar { color: GREEN, shape: GutterBarShape::Line }),
        3 => Some(GutterBar { color: RED, shape: GutterBarShape::Above }),
        _ => None,
    })
}

fn act(line: usize, tag: u64) -> GutterAction {
    GutterAction { line, icon: "icons/plus.svg".into(), tag }
}

/// 막대 모드는 처리기를 걸어도 거터 너비를 잡지 않는다(칸 단추는 예전처럼 16px).
#[gpui::test]
fn bars_mode_takes_no_gutter_width(cx: &mut TestAppContext) {
    let (input, mut cx) = editor(cx, true);
    let (base, _) = gutter(&input, &mut cx);
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_gutter_action_handler(Some(Rc::new(|_, _, _| {})), None, cx)));
    redraw(&input, &mut cx);
    assert_eq!(gutter(&input, &mut cx).0, base + px(16.), "칸 단추(기본)는 16px 칸");
    cx.update(|_, cx| {
        input.update(cx, |s, cx| {
            s.set_gutter_action_bars(Some(style()), cx);
            s.set_gutter_actions(vec![act(2, 1), act(4, 3)], cx);
        })
    });
    redraw(&input, &mut cx);
    assert_eq!(gutter(&input, &mut cx).0, base, "막대 모드는 칸 없음");
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_gutter_action_handler(None, None, cx)));
    redraw(&input, &mut cx);
    assert_eq!(gutter(&input, &mut cx).0, base);
}

/// 막대는 거터 오른쪽 끝(본문과 맞닿는 곳)에 3px 로 그려지고, 지운 자리 표식은 줄 위 경계에 걸친다.
#[gpui::test]
fn bars_paint_at_the_gutter_right_edge(cx: &mut TestAppContext) {
    let (input, mut cx) = editor(cx, true);
    cx.update(|_, cx| {
        input.update(cx, |s, cx| {
            s.set_gutter_action_handler(Some(Rc::new(|_, _, _| {})), None, cx);
            s.set_gutter_action_bars(Some(style()), cx);
            s.set_gutter_actions(vec![act(2, 1), act(4, 3)], cx);
        })
    });
    redraw(&input, &mut cx);
    // 좁은 거터는 본문 앞 6px 빈 칸(편집기 바탕) 앞이 거터 바탕 끝이다
    let (_, right) = gutter(&input, &mut cx);
    let right = right - px(6.);
    let (quads, scale) = cx.update(|window, _| (window.rendered_quads(), window.scale_factor()));
    let of = |c: Hsla| quads.iter().filter(|q| q.background == c.into()).map(|q| q.bounds).collect::<Vec<_>>();
    // 그린 사각형은 기기 화소에 맞춰 반올림된다(배율 2 에서 0.4 화소쯤)
    let near = |a: f32, b: f32| (a - b).abs() <= 0.6;
    let green = of(GREEN);
    assert_eq!(green.len(), 1, "더한 줄 막대 하나");
    let g = green[0];
    assert!(near(g.size.width.0, 3. * scale), "막대 굵기 3px: {g:?}");
    assert!(near((g.origin.x + g.size.width).0, right.as_f32() * scale), "거터 오른쪽 끝: {g:?} / {right:?}");
    let red = of(RED);
    assert_eq!(red.len(), 1, "지운 자리 표식 하나");
    let r = red[0];
    assert!(near(r.size.width.0, 6. * scale) && near(r.size.height.0, 4. * scale), "위 경계 표식 6×4: {r:?}");
    assert!(near((r.origin.x + r.size.width).0, right.as_f32() * scale));
    // 표식의 가운데가 4번 줄 위 경계다(= 3번 줄 아래 끝, 더한 줄 막대와 같은 줄 높이 단위)
    let line_h = g.size.height.0;
    let top4 = g.origin.y.0 + line_h * 2.;
    assert!(near(r.origin.y.0 + r.size.height.0 / 2., top4), "위 경계 {r:?}, 기대 y {top4}");
}

/// 막대 둘레(8px)를 누르면 처리기가 그 단추로 불린다.
#[gpui::test]
fn clicking_near_a_bar_calls_the_handler(cx: &mut TestAppContext) {
    let (input, mut cx) = editor(cx, true);
    let hit: Rc<Cell<Option<usize>>> = Rc::default();
    let h = hit.clone();
    cx.update(|_, cx| {
        input.update(cx, |s, cx| {
            s.set_gutter_action_handler(Some(Rc::new(move |a, _, _| h.set(Some(a.line)))), None, cx);
            s.set_gutter_action_bars(Some(style()), cx);
            s.set_gutter_actions(vec![act(2, 1)], cx);
        })
    });
    redraw(&input, &mut cx);
    let (_, right) = gutter(&input, &mut cx);
    let y = input
        .read_with(&cx, |s, _| s.region_point(EditorRegion::Gutter { line: Some(2), part: GutterPart::LineNumber }))
        .expect("2번 줄")
        .y;
    let at = point(right - px(6.), y);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(hit.get(), Some(2));
}

/// 좁은 거터의 접기 칸은 12px(아이콘 11px), 아이콘은 칸 안에 온전히 그려진다. 넓은 거터는 예전 그대로(15/14px).
#[gpui::test]
fn fold_column_width_follows_compact_gutter(cx: &mut TestAppContext) {
    for (compact, column, icon, margin) in [(true, 12., 11., 8.), (false, 15., 14., 5.)] {
        let (input, mut cx) = editor(cx, compact);
        redraw(&input, &mut cx);
        let (_, right) = gutter(&input, &mut cx);
        let fold_start = right - px(margin) - px(column);
        let y = input
            .read_with(&cx, |s, _| s.region_point(EditorRegion::Gutter { line: Some(0), part: GutterPart::Fold }))
            .expect("접기 칸")
            .y;
        input.read_with(&cx, |s, _| {
            assert_eq!(s.region_at(point(fold_start + px(0.5), y)), EditorRegion::Gutter { line: Some(0), part: GutterPart::Fold });
            assert_eq!(
                s.region_at(point(fold_start - px(0.5), y)),
                EditorRegion::Gutter { line: Some(0), part: GutterPart::LineNumber },
                "compact={compact}"
            );
        });
        // 접기 아이콘은 거터 위에 마우스가 있을 때(또는 지금 줄) 그린다
        cx.simulate_mouse_move(point(fold_start - px(4.), y), None, Modifiers::none());
        redraw(&input, &mut cx);
        let b = cx.debug_bounds("lumi-fold-icon-0").expect("접기 아이콘");
        assert_eq!(b.size.width, px(icon), "compact={compact}");
        assert!(b.left() >= fold_start && b.right() <= fold_start + px(column), "칸 안: {b:?}, 칸 {fold_start:?}+{column}");
    }
}
