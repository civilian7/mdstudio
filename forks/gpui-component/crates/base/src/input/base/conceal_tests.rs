// lumiStudio: 새 파일 (2026-11-04) — 표기 감추기 시험(`state.rs` 시험 모듈 안에 붙는다, conceal.rs)
use super::*;
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext};

/// 줄마다 `**`·`**` 표기가 있는 글: 줄 0 `**ab** cd`(표기 0..2·4..6), 줄 1 `**ef** gh`(10..12·14..16), 줄 2 `**ij** kl`(20..22·24..26).
const TEXT: &str = "**ab** cd\n**ef** gh\n**ij** kl";
const MARKS: [std::ops::Range<usize>; 6] = [0..2, 4..6, 10..12, 14..16, 20..22, 24..26];

fn editor(cx: &mut TestAppContext, wrap: bool) -> (Entity<InputBaseState<EditorMode>>, VisualTestContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::build_editor(cx, move |s| s.line_number(true).soft_wrap(wrap));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input.clone();
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(TEXT, window, cx);
            state.focus(window, cx);
        });
    });
    cx.run_until_parked();
    (input, cx)
}

/// 글 바이트 `offset` 의 그려진 x(창 좌표).
fn x_of(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>, offset: usize) -> Pixels {
    input.read_with(cx, |s, _| s.range_to_bounds(&(offset..offset)).expect("보이는 자리").left())
}

fn caret_to(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>, offset: usize) {
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_selected_range(offset..offset, cx)));
    cx.run_until_parked();
}

fn conceal(cx: &mut VisualTestContext, input: &Entity<InputBaseState<EditorMode>>) {
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_concealed_ranges(MARKS.to_vec(), cx)));
    cx.run_until_parked();
}

#[gpui::test]
fn hidden_markup_has_zero_width_except_on_caret_lines(cx: &mut TestAppContext) {
    let (input, mut cx) = editor(cx, false);
    caret_to(&mut cx, &input, 12); // 줄 1
    // 감추기 전: 줄 0 의 `c`(7)·줄 2 의 `k`(27) 자리
    let (c0, k0, g0) = (x_of(&mut cx, &input, 7), x_of(&mut cx, &input, 27), x_of(&mut cx, &input, 17));
    let star = x_of(&mut cx, &input, 1) - x_of(&mut cx, &input, 0);
    assert!(star > px(0.));
    conceal(&mut cx, &input);
    // 캐럿이 없는 줄 0·2 는 `**` 넷만큼 당겨진다, 캐럿 줄 1 은 그대로
    let (c1, k1, g1) = (x_of(&mut cx, &input, 7), x_of(&mut cx, &input, 27), x_of(&mut cx, &input, 17));
    assert!((c0 - c1 - star * 4.).abs() < px(0.5), "{c0:?} {c1:?} {star:?}");
    assert!((k0 - k1 - star * 4.).abs() < px(0.5));
    assert_eq!(g0, g1, "캐럿 줄은 감추지 않는다");
    // 감춘 표기 안 자리는 폭이 0(앞뒤가 같은 x)
    assert_eq!(x_of(&mut cx, &input, 0), x_of(&mut cx, &input, 2));
    input.read_with(&cx, |s, _| {
        assert_eq!(&*s.effective_concealed_ranges(), &[0..2, 4..6, 20..22, 24..26]);
        assert_eq!(s.text.to_string(), TEXT, "글은 그대로");
        assert_eq!(s.value().to_string(), TEXT, "값(저장·복사 재료)도 원문");
    });
    // 캐럿이 줄 0 으로 가면 같은 프레임에 줄 0 이 드러나고 줄 1 이 감춰진다
    caret_to(&mut cx, &input, 7);
    assert_eq!(x_of(&mut cx, &input, 7), c0);
    assert!((g0 - x_of(&mut cx, &input, 17) - star * 4.).abs() < px(0.5));
    // 빈 목록이면 모두 원래대로
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_concealed_ranges(Vec::new(), cx)));
    cx.run_until_parked();
    assert_eq!((x_of(&mut cx, &input, 17), x_of(&mut cx, &input, 27)), (g0, k0));
}

#[gpui::test]
fn several_carets_and_multi_line_selection_reveal_their_lines(cx: &mut TestAppContext) {
    let (input, mut cx) = editor(cx, false);
    caret_to(&mut cx, &input, 7);
    conceal(&mut cx, &input);
    // 캐럿 둘(줄 0·1) → 줄 2 만 감춘다
    cx.update(|_, cx| input.update(cx, |s, cx| s.add_caret_vertical(false, cx)));
    cx.run_until_parked();
    input.read_with(&cx, |s, _| {
        assert_eq!(s.caret_count(), 2);
        assert_eq!(&*s.effective_concealed_ranges(), &[20..22, 24..26]);
    });
    // 여러 줄 선택(줄 1~2) → 줄 0 만 감춘다
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_selected_range(12..23, cx)));
    cx.run_until_parked();
    input.read_with(&cx, |s, _| assert_eq!(&*s.effective_concealed_ranges(), &[0..2, 4..6]));
}

#[gpui::test]
fn edits_move_ranges_and_history_is_untouched(cx: &mut TestAppContext) {
    let (input, mut cx) = editor(cx, false);
    caret_to(&mut cx, &input, 0);
    conceal(&mut cx, &input);
    // 감추기는 기록이 아니다: 되돌릴 것이 없다
    cx.update(|window, cx| input.update(cx, |s, cx| s.undo(&Undo, window, cx)));
    input.read_with(&cx, |s, _| assert_eq!(s.text.to_string(), TEXT));
    // 줄 0 맨 앞에 두 바이트: 모든 범위가 2 밀린다(줄 0 맨 앞 범위도 — 랩 층과 같은 규칙)
    cx.update(|window, cx| input.update(cx, |s, cx| s.insert("zz", window, cx)));
    cx.run_until_parked();
    input.read_with(&cx, |s, _| {
        let want: Vec<_> = MARKS.iter().map(|r| r.start + 2..r.end + 2).collect();
        assert_eq!(&*s.concealed_ranges(), &want[..]);
    });
    // 실행 취소 한 번 → 글과 범위 모두 원래대로
    cx.update(|window, cx| input.update(cx, |s, cx| s.undo(&Undo, window, cx)));
    cx.run_until_parked();
    input.read_with(&cx, |s, _| {
        assert_eq!(s.text.to_string(), TEXT);
        assert_eq!(&*s.concealed_ranges(), &MARKS[..]);
    });
    // 범위를 지우는 편집은 그 범위를 버린다(줄 1 의 `**ef**` 통째)
    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            s.set_selected_range(10..16, cx);
            s.replace("x", window, cx);
        })
    });
    cx.run_until_parked();
    input.read_with(&cx, |s, _| assert_eq!(&*s.concealed_ranges(), &[0..2, 4..6, 15..17, 19..21]));
}

#[gpui::test]
fn typing_and_ime_on_caret_line_see_the_markup(cx: &mut TestAppContext) {
    let (input, mut cx) = editor(cx, false);
    caret_to(&mut cx, &input, 2); // 줄 0, `**` 뒤
    conceal(&mut cx, &input);
    let x_before = x_of(&mut cx, &input, 2);
    // 한글 조합: 조합 중에도 캐럿 줄은 드러나 있다
    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            s.replace_and_mark_text_in_range(None, "ㅎ", None, window, cx);
            s.replace_and_mark_text_in_range(None, "한", None, window, cx);
        })
    });
    cx.run_until_parked();
    assert_eq!(x_of(&mut cx, &input, 2), x_before, "캐럿 줄의 `**` 는 보인다");
    input.read_with(&cx, |s, _| assert!(s.effective_concealed_ranges().iter().all(|r| r.start >= 10)));
    cx.update(|window, cx| input.update(cx, |s, cx| s.unmark_text(window, cx)));
    cx.run_until_parked();
    input.read_with(&cx, |s, _| assert_eq!(s.text.to_string(), "**한ab** cd\n**ef** gh\n**ij** kl"));
}

#[gpui::test]
fn click_on_concealed_line_maps_to_source_offset(cx: &mut TestAppContext) {
    let (input, mut cx) = editor(cx, false);
    caret_to(&mut cx, &input, 12);
    conceal(&mut cx, &input);
    // 감춘 줄 2 의 `k`(27) 와 `l`(28) 사이를 누르면 원문 자리 28
    let (x, y) = input.read_with(&cx, |s, _| {
        let b = s.range_to_bounds(&(27..28)).unwrap();
        (b.right(), b.center().y)
    });
    let at = point(x - px(0.5), y);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    input.read_with(&cx, |s, _| {
        assert_eq!(s.cursor(), 28);
        // 이제 줄 2 가 캐럿 줄 → 드러남
        assert!(s.effective_concealed_ranges().iter().all(|r| r.end <= 16));
    });
}

#[gpui::test]
fn soft_wrap_counts_hidden_markup_as_zero_width(cx: &mut TestAppContext) {
    let (input, mut cx) = editor(cx, true);
    caret_to(&mut cx, &input, 12);
    conceal(&mut cx, &input);
    // 줄 바꿈 켠 채로도 같은 자리 계산(감춘 줄의 `c` 가 `a` 보다 오른쪽, 같은 행)
    let (ya, yc) = input.read_with(&cx, |s, _| {
        (s.range_to_bounds(&(2..3)).unwrap().top(), s.range_to_bounds(&(7..8)).unwrap().top())
    });
    assert_eq!(ya, yc);
    assert!(x_of(&mut cx, &input, 7) > x_of(&mut cx, &input, 2));
}

#[gpui::test]
fn text_geometry_follows_scroll_and_caret(cx: &mut TestAppContext) {
    let (input, mut cx) = editor(cx, false);
    caret_to(&mut cx, &input, 7);
    let g = input.read_with(&cx, |s, _| s.text_geometry()).expect("그린 뒤");
    assert!(g.gutter_width > px(0.), "줄 번호를 켰다");
    assert_eq!(g.gutter_right, g.viewport.left() + g.gutter_width);
    assert_eq!(g.text_left, g.gutter_right, "굴리지 않았다");
    assert!(g.cell_width > px(0.));
    assert_eq!(g.caret_x, x_of(&mut cx, &input, 7));
    assert!(g.selection_x.is_none());
    cx.update(|_, cx| input.update(cx, |s, cx| s.set_selected_range(2..7, cx)));
    cx.run_until_parked();
    let g = input.read_with(&cx, |s, _| s.text_geometry()).unwrap();
    assert_eq!(g.selection_x, Some((x_of(&mut cx, &input, 2), x_of(&mut cx, &input, 7))));
}
