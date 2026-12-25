// lumiStudio: 새 파일 (2026-10-26) — 코드 렌즈 머리 없는 창 시험(code_lens.rs, docs/37)
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, Pixels, Point, Render,
    Task, TestAppContext, VisualTestContext, Window, div, point, px, size,
};

use super::*;
use crate::input::{EditorState, RopeExt as _};

struct Harness(Entity<EditorState>);

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

fn editor_sized(
    cx: &mut TestAppContext,
    text: &str,
    w: f32,
    h: f32,
    build: impl FnOnce(EditorState) -> EditorState,
) -> (Entity<EditorState>, VisualTestContext) {
    cx.update(crate::init);
    let mut editor = None;
    let text = text.to_string();
    let window = cx.open_window(size(px(w), px(h)), |window, cx| {
        let state = cx.new(|cx| build(EditorState::new(window, cx).default_value(text)));
        editor = Some(state.clone());
        Harness(state)
    });
    (editor.unwrap(), VisualTestContext::from_window(window.into(), cx))
}

fn editor(cx: &mut TestAppContext, text: &str) -> (Entity<EditorState>, VisualTestContext) {
    editor_sized(cx, text, 400., 300., |s| s.soft_wrap(false))
}

fn lens(line: usize, ids: &[&str]) -> CodeLens {
    CodeLens::new(line, ids.iter().map(|id| CodeLensItem::new(id.to_string(), id.to_string())).collect())
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
    });
}

fn lh(editor: &Entity<EditorState>, cx: &mut VisualTestContext) -> Pixels {
    editor.read_with(cx, |s, _| s.last_layout.as_ref().unwrap().line_height)
}

/// 창 좌표: 줄 위쪽 y(글 영역 기준) + 반 줄, 글 영역 안 x.
fn text_point(editor: &Entity<EditorState>, cx: &mut VisualTestContext, top: Pixels, x: Pixels) -> Point<Pixels> {
    editor.read_with(cx, |s, _| {
        let b = s.last_bounds.unwrap();
        let l = s.last_layout.as_ref().unwrap();
        point(b.origin.x + l.line_number_width + x, b.origin.y + top + l.line_height / 2.)
    })
}

#[gpui::test]
fn lens_rows_push_lines_down_and_carets_follow(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, "select 1;\nselect 2;\nselect 3;\nselect 4;\n");
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    let before = editor.read_with(&cx, |s, _| s.visible_line_tops());
    assert_eq!(before[0], (0, px(0.)));
    assert_eq!(before[2], (2, h * 2.));

    editor.update(&mut cx, |s, cx| s.set_code_lenses(vec![lens(0, &["a"]), lens(2, &["b", "c"])], cx));
    draw(&mut cx);
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    assert_eq!(&tops[..4], &[(0, h), (1, h * 2.), (2, h * 4.), (3, h * 5.)], "렌즈 줄만큼 내려간다");
    assert_eq!(editor.read_with(&cx, |s, _| s.visible_code_lens_rows()), vec![(0, px(0.)), (2, h * 3.)]);
    // 렌즈 하나는 줄 하나 = 표시 행 API 는 그대로, 시각 행만 다르다.
    editor.read_with(&cx, |s, _| {
        assert_eq!(s.display_map.buffer_line_to_display_row(2), 2);
        assert_eq!(s.display_map.visual_row_for_buffer_line(2), 4);
        assert_eq!(s.display_map.resolve_visual_row(3), Err(2));
    });

    // 캐럿 그리기 자리도 렌즈만큼 내려간다.
    editor.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        s.set_selected_range(22..22, cx); // 2 줄 "se|lect 3"
    });
    draw(&mut cx);
    let (caret_y, origin_y) = editor.read_with(&cx, |s, _| {
        (s.last_layout.as_ref().unwrap().cursor_bounds.unwrap().origin.y, s.last_bounds.unwrap().origin.y)
    });
    let rel = caret_y - origin_y;
    assert!(rel >= h * 4. && rel < h * 5., "캐럿은 2 줄(위쪽 4줄 높이)에: {rel:?}");

    // 위·아래 이동은 렌즈를 모른다(행 번호로 움직인다).
    cx.simulate_keystrokes("up");
    assert_eq!(editor.read_with(&cx, |s, _| s.cursor()), 12, "1 줄로");
    cx.simulate_keystrokes("down down");
    assert_eq!(editor.read_with(&cx, |s, _| s.cursor()), 32, "3 줄로(렌즈 줄을 건너뜀)");
}

#[gpui::test]
fn lens_clicks_run_the_item_without_touching_caret_or_focus(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, "select 1;\nselect 2;\nselect 3;\n");
    let clicked: Rc<RefCell<Vec<(usize, String)>>> = Rc::default();
    let log = clicked.clone();
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_code_lenses(vec![lens(1, &["run", "plan"])], cx);
        let handler: CodeLensHandler = Rc::new(move |lens: &CodeLens, item: &CodeLensItem, _: &mut Window, _: &mut App| {
            log.borrow_mut().push((lens.line, item.id.to_string()));
        });
        s.set_code_lens_handler(Some(handler), None, cx);
        s.focus(window, cx);
        s.set_selected_range(2..5, cx);
    });
    draw(&mut cx);

    // 항목 누르기 → 처리기, 캐럿·선택·초점 그대로.
    let item = cx.debug_bounds("lumi-code-lens-1-1").expect("plan 항목");
    cx.simulate_click(item.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(&*clicked.borrow(), &[(1, "plan".to_string())]);
    editor.update_in(&mut cx, |s, window, _| {
        assert_eq!(s.selected_range(), 2..5, "선택 그대로");
        assert!(s.focus_handle.is_focused(window), "초점 그대로");
    });

    // 렌즈 줄의 빈 곳 누르기 → 아무것도 하지 않는다(캐럿을 옮기지 않는다).
    let row = cx.debug_bounds("lumi-code-lens-row-1").expect("렌즈 줄");
    cx.simulate_click(point(row.right() - px(4.), row.center().y), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(clicked.borrow().len(), 1);
    assert_eq!(editor.read_with(&cx, |s, _| s.selected_range()), 2..5);

    // 글 줄 누르기는 그 줄로(렌즈 줄을 셈한 자리).
    let h = lh(&editor, &mut cx);
    let at = text_point(&editor, &mut cx, h * 3., px(1.)); // 2 줄(렌즈 한 줄 아래)
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(editor.read_with(&cx, |s, _| s.text.offset_to_point(s.cursor()).row), 2);

    // 흐린 항목은 누를 수 없다.
    editor.update(&mut cx, |s, cx| {
        s.set_code_lenses(vec![CodeLens::new(0, vec![CodeLensItem::new("x", "x").enabled(false)])], cx)
    });
    draw(&mut cx);
    let item = cx.debug_bounds("lumi-code-lens-0-0").unwrap();
    cx.simulate_click(item.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(clicked.borrow().len(), 1);
    editor.update_in(&mut cx, |s, window, cx| assert!(!s.trigger_code_lens(0, 0, window, cx)));
}

#[gpui::test]
fn lenses_follow_edits_hide_in_folds_and_sit_above_wrapped_lines(cx: &mut TestAppContext) {
    let text = "{$REGION a}\nselect 1;\nselect 2;\n{$ENDREGION}\nselect 3;\n";
    let (editor, mut cx) = editor_sized(cx, text, 400., 300., |s| s.soft_wrap(false).region_folding(true));
    editor.update(&mut cx, |s, cx| s.set_code_lenses(vec![lens(0, &["fold"]), lens(1, &["a"]), lens(4, &["b"])], cx));
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.visible_code_lens_rows().len()), 3);

    // 접으면 숨은 줄의 렌즈도 숨고, 아래 줄은 그만큼 올라온다.
    editor.update(&mut cx, |s, cx| {
        s.fold_all_regions(cx);
    });
    draw(&mut cx);
    let rows = editor.read_with(&cx, |s, _| s.visible_code_lens_rows());
    assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), [0, 4], "1 줄 렌즈는 숨음");
    let tops = editor.read_with(&cx, |s, _| s.visible_line_tops());
    // 0 줄(렌즈 아래 1행), 3 줄(끝 지시어), 4 줄(렌즈 아래)
    assert_eq!(tops.iter().map(|t| t.0).collect::<Vec<_>>()[..3], [0, 3, 4]);
    assert_eq!(tops[2].1, h * 4., "0 렌즈·0·3·4 렌즈 다음");
    editor.update(&mut cx, |s, cx| {
        s.unfold_all_regions(cx);
    });

    // 위에 줄 둘을 넣으면 렌즈가 따라간다.
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_selected_range(0..0, cx);
        s.insert("-- x\n-- y\n", window, cx);
    });
    assert_eq!(editor.read_with(&cx, |s, _| s.code_lenses().iter().map(|l| l.line).collect::<Vec<_>>()), [2, 3, 6]);
}

#[gpui::test]
fn lens_sits_above_the_first_row_of_a_wrapped_line(cx: &mut TestAppContext) {
    // 소프트 줄 바꿈: 긴 줄 위 렌즈 하나, 다음 줄은 랩 행 수 + 렌즈만큼.
    let long = format!("select {};\nselect 2;\n", "x, ".repeat(60));
    let (editor, mut cx) = editor_sized(cx, &long, 300., 300., |s| s.soft_wrap(true));
    editor.update(&mut cx, |s, cx| s.set_code_lenses(vec![lens(0, &["a"]), lens(1, &["b"])], cx));
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    let (tops, wraps) = editor.read_with(&cx, |s, _| {
        (s.visible_line_tops(), s.last_layout.as_ref().unwrap().lines[0].wrapped_lines.len())
    });
    assert!(wraps > 1, "긴 줄은 랩된다");
    assert_eq!(tops[0].1, h);
    assert_eq!(tops[1].1, h * (1 + wraps + 1) as f32);
}

#[gpui::test]
fn selection_paint_skips_the_lens_gap(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, "select 1;\nselect 2;\nselect 3;\n");
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_code_lenses(vec![lens(1, &["a"])], cx);
        s.focus(window, cx);
        s.set_selected_range(0..25, cx); // 0 줄 ~ 2 줄 가운데
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    let (sel, origin_y, scale) = cx.update(|window, cx| {
        let sel = gpui::Background::from(editor.read(cx).editor_style.selection);
        let paths: Vec<_> = window.rendered_paths().into_iter().filter(|p| p.color == sel).collect();
        (paths, editor.read(cx).last_bounds.unwrap().origin.y, window.scale_factor())
    });
    assert!(!sel.is_empty());
    // 렌즈 줄(위쪽 1줄 높이 ~ 2줄 높이)은 칠하지 않는다: 그 띠 가운데 점을 덮는 경로 덩어리가 없어야 한다.
    // 렌즈 줄 띠(글 영역 위쪽 1줄 ~ 2줄 높이) 가운데 점: 어떤 선택 삼각형도 덮지 않아야 한다.
    let x_in = editor.read_with(&cx, |s, _| {
        let b = s.last_bounds.unwrap();
        f32::from(b.origin.x + s.last_layout.as_ref().unwrap().line_number_width + px(2.)) * scale
    });
    let probe = |y: f32| {
        sel.iter().any(|p| {
            p.vertices.chunks(3).any(|t| {
                if t.len() < 3 {
                    return false;
                }
                let (a, b, c) = (t[0].xy_position, t[1].xy_position, t[2].xy_position);
                let side = |p1: gpui::Point<gpui::ScaledPixels>, p2: gpui::Point<gpui::ScaledPixels>| {
                    (p2.x.0 - p1.x.0) * (y - p1.y.0) - (p2.y.0 - p1.y.0) * (x_in - p1.x.0)
                };
                let (d1, d2, d3) = (side(a, b), side(b, c), side(c, a));
                let neg = d1 < 0. || d2 < 0. || d3 < 0.;
                let pos = d1 > 0. || d2 > 0. || d3 > 0.;
                !(neg && pos)
            })
        })
    };
    assert!(probe(f32::from(origin_y + h * 0.5) * scale), "0 줄은 칠한다(시험 점 확인)");
    assert!(probe(f32::from(origin_y + h * 2.5) * scale), "1 줄(렌즈 아래)은 칠한다");
    assert!(!probe(f32::from(origin_y + h * 1.5) * scale), "렌즈 줄 띠는 칠하지 않는다");
}

#[gpui::test]
fn many_lenses_scroll_and_stay_aligned(cx: &mut TestAppContext) {
    let lines = 50_000;
    let text: String = (0..lines).map(|i| format!("select {i} from t;\n")).collect();
    let (editor, mut cx) = editor_sized(cx, &text, 600., 400., |s| s.soft_wrap(false));
    // 50 줄마다 렌즈 = 1,000개.
    let lenses: Vec<CodeLens> = (0..lines).step_by(50).map(|l| lens(l, &["run", "plan", "chart"])).collect();
    // 비교: 렌즈 없이 같은 자리 그리기.
    draw(&mut cx);
    editor.update(&mut cx, |s, cx| s.set_scroll_offset(point(px(0.), px(-600_000.)), cx));
    let started = std::time::Instant::now();
    draw(&mut cx);
    eprintln!("code lens 5만 줄·렌즈 없음 그리기 {:?}", started.elapsed());
    editor.update(&mut cx, |s, cx| s.set_code_lenses(lenses, cx));
    draw(&mut cx);
    let h = lh(&editor, &mut cx);

    // 가운데·끝으로 굴려도 보이는 줄 위쪽 = 시각 행 × 줄 높이.
    for target in [px(-(f32::from(h) * 30_000.)), px(-1.0e9)] {
        editor.update(&mut cx, |s, cx| s.set_scroll_offset(point(px(0.), target), cx));
        let started = std::time::Instant::now();
        draw(&mut cx);
        let took = started.elapsed();
        editor.read_with(&cx, |s, _| {
            let tops = s.visible_line_tops();
            assert!(!tops.is_empty());
            for (line, top) in &tops {
                assert_eq!(*top, h * s.display_map.visual_row_for_buffer_line(*line) as f32, "줄 {line}");
            }
            let lens_rows = s.visible_code_lens_rows();
            for (line, top) in &lens_rows {
                assert_eq!(line % 50, 0);
                assert_eq!(*top, h * (s.display_map.visual_row_for_buffer_line(*line) - 1) as f32);
            }
        });
        eprintln!("code lens 5만 줄·렌즈 1,000개 그리기 {took:?}");
    }
    // 끝까지 굴렸을 때 마지막 줄이 보인다(스크롤 높이에 렌즈 줄이 들어 있다).
    let last = editor.read_with(&cx, |s, _| *s.last_layout.as_ref().unwrap().visible_buffer_lines.last().unwrap());
    assert!(last >= lines - 1, "마지막 줄 {last}");
    // 편집 뒤 첫 그리기(닻 행 1,000개를 다시 구한다).
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_selected_range(0..0, cx);
        s.insert("-- x\n", window, cx);
    });
    let started = std::time::Instant::now();
    draw(&mut cx);
    eprintln!("code lens 5만 줄·렌즈 1,000개 편집 뒤 그리기 {:?}", started.elapsed());
    assert_eq!(editor.read_with(&cx, |s, _| s.code_lenses()[0].line), 1, "렌즈가 편집을 따라감");
}

#[gpui::test]
fn scroll_is_compensated_when_lenses_appear_above_the_viewport(cx: &mut TestAppContext) {
    let text: String = (0..200).map(|i| format!("select {i};\n")).collect();
    let (editor, mut cx) = editor(cx, &text);
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    editor.update(&mut cx, |s, cx| s.set_scroll_offset(point(px(0.), -(h * 100.)), cx));
    draw(&mut cx);
    let first = editor.read_with(&cx, |s, _| s.last_layout.as_ref().unwrap().visible_buffer_lines[0]);
    let screen_y = |cx: &mut VisualTestContext| {
        editor.read_with(cx, |s, _| {
            let tops = s.visible_line_tops();
            let top = tops.iter().find(|t| t.0 == first + 2).unwrap().1;
            top + s.scroll_offset().y
        })
    };
    let before = screen_y(&mut cx);
    // 보이는 곳 위에 렌즈 열 개.
    editor.update(&mut cx, |s, cx| s.set_code_lenses((0..10).map(|l| lens(l * 3, &["a"])).collect(), cx));
    draw(&mut cx);
    assert_eq!(screen_y(&mut cx), before, "글이 튀지 않는다");

    // 맨 위에 붙어 있으면 보정하지 않는다(첫 렌즈가 보인다).
    editor.update(&mut cx, |s, cx| s.set_scroll_offset(point(px(0.), px(0.)), cx));
    editor.update(&mut cx, |s, cx| s.set_code_lenses(vec![lens(0, &["top"])], cx));
    draw(&mut cx);
    assert_eq!(editor.read_with(&cx, |s, _| s.scroll_offset().y), px(0.));
    assert!(cx.debug_bounds("lumi-code-lens-0-0").is_some());
}

#[gpui::test]
fn scrolling_to_a_line_reveals_its_lens(cx: &mut TestAppContext) {
    let text: String = (0..200).map(|i| format!("select {i};\n")).collect();
    let (editor, mut cx) = editor(cx, &text);
    editor.update(&mut cx, |s, cx| s.set_code_lenses(vec![lens(0, &["a"]), lens(150, &["b"])], cx));
    draw(&mut cx);
    let h = lh(&editor, &mut cx);
    // 아래로 → 150 줄로 캐럿, 다시 맨 위(0 줄)로 Ctrl+Home 같은 이동: 0 줄 렌즈가 보여야 한다.
    editor.update_in(&mut cx, |s, window, cx| {
        s.focus(window, cx);
        let at = s.text.line_start_offset(150);
        s.set_selected_range(at..at, cx);
    });
    draw(&mut cx);
    draw(&mut cx);
    assert!(cx.debug_bounds("lumi-code-lens-150-0").is_some(), "150 줄 렌즈가 보인다");
    editor.update_in(&mut cx, |s, window, cx| {
        s.move_to_start(&crate::input::MoveToStart, window, cx);
    });
    draw(&mut cx);
    draw(&mut cx);
    assert!(editor.read_with(&cx, |s, _| s.scroll_offset().y) > -h, "맨 위 렌즈 줄까지 보인다");
}

struct CountingProvider {
    calls: Rc<Cell<usize>>,
}

impl CodeLensProvider for CountingProvider {
    fn code_lenses(&self, text: &Rope, _: &mut Window, _: &mut App) -> Task<Result<Vec<CodeLens>>> {
        self.calls.set(self.calls.get() + 1);
        let lenses = text
            .to_string()
            .lines()
            .enumerate()
            .filter(|(_, l)| l.starts_with("select"))
            .map(|(i, _)| lens(i, &["run"]))
            .collect();
        Task::ready(Ok(lenses))
    }
}

#[gpui::test]
fn provider_refreshes_after_edits_stop(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor(cx, "select 1;\n-- x\n");
    let calls = Rc::new(Cell::new(0));
    let provider = Rc::new(CountingProvider { calls: calls.clone() });
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_code_lens_provider(Some(provider), window, cx);
        s.focus(window, cx);
    });
    cx.run_until_parked();
    assert_eq!(calls.get(), 1);
    assert_eq!(editor.read_with(&cx, |s, _| s.code_lenses().iter().map(|l| l.line).collect::<Vec<_>>()), [0]);

    // 끝에 문장을 친다: 치는 동안은 부르지 않고, 멈춘 뒤 한 번.
    editor.update(&mut cx, |s, cx| {
        let end = s.text.len();
        s.set_selected_range(end..end, cx);
    });
    cx.simulate_input("select 2;");
    cx.executor().advance_clock(CODE_LENS_DEBOUNCE / 2);
    let mid = calls.get();
    cx.executor().advance_clock(CODE_LENS_DEBOUNCE * 2);
    cx.run_until_parked();
    assert!(calls.get() <= mid + 1 && calls.get() > 1, "멈춘 뒤 다시 받음: {} (중간 {mid})", calls.get());
    assert_eq!(editor.read_with(&cx, |s, _| s.code_lenses().iter().map(|l| l.line).collect::<Vec<_>>()), [0, 2]);

    // 공급자를 끄면 렌즈도 사라진다.
    editor.update_in(&mut cx, |s, window, cx| s.set_code_lens_provider(None, window, cx));
    assert!(editor.read_with(&cx, |s, _| s.code_lenses().is_empty()));
}

#[gpui::test]
fn no_lenses_keeps_the_old_geometry(cx: &mut TestAppContext) {
    let (editor, mut cx) = editor_sized(cx, &"select a, b, c from t;\n".repeat(30), 300., 200., |s| s.soft_wrap(true));
    draw(&mut cx);
    editor.read_with(&cx, |s, _| {
        let l = s.last_layout.as_ref().unwrap();
        let mut y = l.visible_top;
        for (vi, line) in l.lines.iter().enumerate() {
            assert_eq!(l.line_top(vi), y);
            y += line.wrapped_lines.len() as f32 * l.line_height;
        }
        assert!(l.lens_rows.is_empty());
        assert_eq!(s.display_map.code_lens_row_count(), 0);
    });
}

#[gpui::test]
fn hover_cards_are_suppressed_over_a_lens_row(cx: &mut TestAppContext) {
    use gpui::MouseButton;
    let (editor, mut cx) = editor(cx, "select 1;\nselect 2;\nselect 3;\n");
    editor.update_in(&mut cx, |s, window, cx| {
        s.set_code_lenses(vec![lens(1, &["run", "plan"])], cx);
        s.focus(window, cx);
    });
    draw(&mut cx);
    let cards = |editor: &Entity<EditorState>, cx: &mut VisualTestContext| {
        editor.read_with(cx, |s, _| (s.hover_popover().is_some(), s.diagnostic_popover.is_some()))
    };
    // 렌즈 줄 밖(글 줄) 위: 카드는 평소처럼 뜰 수 있다(여기서는 직접 넣은 카드가 남는다).
    editor.update(&mut cx, |s, cx| {
        s.present_diagnostic(crate::input::DiagnosticEntry::default(), cx);
        s.present_hover(
            0..6,
            lsp_types::Hover { contents: lsp_types::HoverContents::Scalar(lsp_types::MarkedString::String("docs".into())), range: None },
            cx,
        );
    });
    assert_eq!(cards(&editor, &mut cx), (true, true));
    // 렌즈 줄 위로 마우스를 옮기면 둘 다 사라진다.
    let row = cx.debug_bounds("lumi-code-lens-row-1").expect("렌즈 줄");
    cx.simulate_mouse_move(row.center(), None::<MouseButton>, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cards(&editor, &mut cx), (false, false), "렌즈 줄 위에서는 호버 카드가 없다");
}
