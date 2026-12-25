// lumiStudio: 새 파일 (2026-10-30) — 편집기 나누기(두 칸 미러링) 시험(`state.rs` 시험 모듈 안에 붙는다)
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use crate::input::SplitRole;

type Ed = Entity<InputBaseState<EditorMode>>;

/// 두 편집기를 위아래로 그리는 시험 창.
struct SplitRoot(Ed, Ed);

impl Render for SplitRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().flex_1().child(self.0.clone()))
            .child(div().flex_1().child(self.1.clone()))
    }
}

#[cfg(target_os = "macos")]
const UNDO: &str = "cmd-z";
#[cfg(not(target_os = "macos"))]
const UNDO: &str = "ctrl-z";

/// 주 칸 P(위)와 둘째 칸 S(아래)를 만들고 `text`로 나눈다.
fn split(cx: &mut TestAppContext, text: &str) -> (Ed, Ed, VisualTestContext) {
    let mut panes: Option<(Ed, Ed)> = None;
    let window = cx.update(|cx| {
        cx.open_window(Default::default(), |window, cx| {
            cx.set_global(Theme::default());
            crate::input::init(cx);
            let p = cx.new(|cx| crate::input::EditorState::new(window, cx).language("sql"));
            let s = cx.new(|cx| crate::input::EditorState::new(window, cx).language("sql"));
            panes = Some((p.clone(), s.clone()));
            cx.new(|_| SplitRoot(p, s))
        })
        .unwrap()
    });
    let (p, s) = panes.unwrap();
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    let text = text.to_string();
    vcx.update(|window, cx| {
        p.update(cx, |st, cx| st.set_value(&text, window, cx));
        InputBaseState::link_split_panes(&p, &s, window, cx);
    });
    vcx.run_until_parked();
    (p, s, vcx)
}

fn text(cx: &mut VisualTestContext, e: &Ed) -> String {
    e.read_with(cx, |s, _| s.text.to_string())
}

fn carets(cx: &mut VisualTestContext, e: &Ed) -> Vec<(usize, usize)> {
    e.read_with(cx, |s, _| {
        let mut v: Vec<_> = s.selections.iter().map(|c| (c.start, c.end)).collect();
        v.sort();
        v
    })
}

fn set_carets(cx: &mut VisualTestContext, e: &Ed, ranges: &[(usize, usize)]) {
    let ranges = ranges.to_vec();
    e.update(cx, |s, cx| {
        let sels = ranges
            .iter()
            .map(|&(a, b)| CursorSelection::new(s.selections.generate_id(), a, b))
            .collect();
        s.selections.replace_all(sels);
        cx.notify();
    });
}

fn focus(cx: &mut VisualTestContext, e: &Ed) {
    cx.update(|window, cx| e.update(cx, |s, cx| s.focus(window, cx)));
    cx.run_until_parked();
}

/// 그 칸의 캐럿 자리에 입력하듯 글을 넣는다.
fn type_in(cx: &mut VisualTestContext, e: &Ed, t: &str) {
    let t = t.to_string();
    cx.update(|window, cx| e.update(cx, |s, cx| s.replace_text_in_range(None, &t, window, cx)));
}

fn edit(cx: &mut VisualTestContext, e: &Ed, range: std::ops::Range<usize>, t: &str) {
    let t = t.to_string();
    cx.update(|window, cx| e.update(cx, |s, cx| s.apply_edits(vec![(range, t)], window, cx)));
}

#[gpui::test]
fn primary_edit_appears_in_secondary_and_moves_its_caret(cx: &mut TestAppContext) {
    let (p, s, mut cx) = split(cx, "select 1;\nselect 2;\n");
    assert_eq!(p.read_with(&cx, |st, _| st.split_role()), Some(SplitRole::Primary));
    assert_eq!(s.read_with(&cx, |st, _| st.split_role()), Some(SplitRole::Secondary));
    assert_eq!(text(&mut cx, &s), "select 1;\nselect 2;\n");
    set_carets(&mut cx, &s, &[(10, 10)]);
    set_carets(&mut cx, &p, &[(0, 0)]);
    type_in(&mut cx, &p, "-- x\n");
    assert_eq!(text(&mut cx, &p), "-- x\nselect 1;\nselect 2;\n");
    assert_eq!(text(&mut cx, &s), text(&mut cx, &p));
    // S의 캐럿은 위에 들어온 글만큼 밀린다.
    assert_eq!(carets(&mut cx, &s), vec![(15, 15)]);
    // 편집이 S의 캐럿 뒤면 그대로.
    let end = text(&mut cx, &p).len();
    edit(&mut cx, &p, end..end, "select 3;\n");
    assert_eq!(carets(&mut cx, &s), vec![(15, 15)]);
    // 선택 범위 안을 지우면 선택이 줄어든다.
    set_carets(&mut cx, &s, &[(5, 13)]);
    edit(&mut cx, &p, 6..9, "");
    assert_eq!(text(&mut cx, &s), text(&mut cx, &p));
    assert_eq!(carets(&mut cx, &s), vec![(5, 10)]);
}

#[gpui::test]
fn secondary_typing_is_one_history_undone_from_either_pane(cx: &mut TestAppContext) {
    let (p, s, mut cx) = split(cx, "select 1;\n");
    focus(&mut cx, &s);
    set_carets(&mut cx, &p, &[(0, 0)]);
    set_carets(&mut cx, &s, &[(9, 9)]);
    type_in(&mut cx, &s, " ");
    type_in(&mut cx, &s, "x");
    type_in(&mut cx, &s, "y");
    assert_eq!(text(&mut cx, &p), "select 1; xy\n");
    assert_eq!(text(&mut cx, &s), text(&mut cx, &p));
    // 주 칸 캐럿은 그대로(편집이 뒤에 있음).
    assert_eq!(carets(&mut cx, &p), vec![(0, 0)]);
    // 둘째 칸의 Ctrl+Z → 주 칸의 기록에서 되돌린다(입력 묶음 하나).
    cx.simulate_keystrokes(UNDO);
    cx.run_until_parked();
    assert_eq!(text(&mut cx, &p), "select 1;\n");
    assert_eq!(text(&mut cx, &s), "select 1;\n");
    // 둘째 칸 캐럿은 친 자리로, 주 칸 캐럿은 제자리.
    assert_eq!(carets(&mut cx, &s), vec![(9, 9)]);
    assert_eq!(carets(&mut cx, &p), vec![(0, 0)]);
    // 다시 실행도 둘째 칸에서.
    cx.update(|window, cx| s.update(cx, |st, cx| st.redo(&Redo, window, cx)));
    assert_eq!(text(&mut cx, &p), "select 1; xy\n");
    assert_eq!(text(&mut cx, &s), text(&mut cx, &p));
    assert_eq!(carets(&mut cx, &s), vec![(12, 12)]);
    // 주 칸에서 되돌려도 같은 기록.
    focus(&mut cx, &p);
    cx.simulate_keystrokes(UNDO);
    cx.run_until_parked();
    assert_eq!(text(&mut cx, &s), "select 1;\n");
    // 둘째 칸 자체 기록은 쓰지 않는다: 남은 되돌리기가 없으면 아무 일도 없다.
    focus(&mut cx, &s);
    cx.simulate_keystrokes(UNDO);
    cx.run_until_parked();
    assert_eq!(text(&mut cx, &s), "select 1;\n");
    assert_eq!(text(&mut cx, &p), "select 1;\n");
}

#[gpui::test]
fn primary_and_secondary_edits_interleave_in_one_history(cx: &mut TestAppContext) {
    let (p, s, mut cx) = split(cx, "a\nb\n");
    edit(&mut cx, &p, 0..0, "1");
    edit(&mut cx, &s, 3..3, "2");
    edit(&mut cx, &p, 6..6, "3");
    assert_eq!(text(&mut cx, &p), "1a\n2b\n3");
    assert_eq!(text(&mut cx, &s), text(&mut cx, &p));
    for expected in ["1a\n2b\n", "1a\nb\n", "a\nb\n"] {
        cx.update(|window, cx| s.update(cx, |st, cx| st.undo(&Undo, window, cx)));
        assert_eq!(text(&mut cx, &p), expected);
        assert_eq!(text(&mut cx, &s), expected);
    }
}

#[gpui::test]
fn secondary_multi_carets_and_column_block_follow_primary_edits(cx: &mut TestAppContext) {
    let (p, s, mut cx) = split(cx, "ab\nab\nab");
    set_carets(&mut cx, &s, &[(1, 1), (4, 4), (7, 7)]);
    edit(&mut cx, &p, 8..8, "\nzz");
    assert_eq!(carets(&mut cx, &s), vec![(1, 1), (4, 4), (7, 7)]);
    edit(&mut cx, &p, 0..0, "--\n");
    assert_eq!(carets(&mut cx, &s), vec![(4, 4), (7, 7), (10, 10)]);

    // 열 블록(1열, 줄 1~3)은 위에 줄이 들어와도 블록으로 남고 줄만 내려간다.
    s.update(&mut cx, |st, cx| {
        st.set_column_block(
            crate::input::column_select::BlockCell { row: 1, col: 1 },
            crate::input::column_select::BlockCell { row: 3, col: 1 },
            false,
            cx,
        )
    });
    assert!(s.read_with(&cx, |st, _| st.has_column_block()));
    edit(&mut cx, &p, 0..0, "x\n");
    assert!(s.read_with(&cx, |st, _| st.has_column_block()));
    assert_eq!(carets(&mut cx, &s), vec![(6, 6), (9, 9), (12, 12)]);
    // 둘째 칸 블록에 치면 줄마다 들어가고 주 칸에도 같은 글.
    focus(&mut cx, &s);
    type_in(&mut cx, &s, "#");
    assert_eq!(text(&mut cx, &p), "x\n--\na#b\na#b\na#b\nzz");
    assert_eq!(text(&mut cx, &s), text(&mut cx, &p));
    // 한 번에 되돌린다.
    cx.simulate_keystrokes(UNDO);
    cx.run_until_parked();
    assert_eq!(text(&mut cx, &p), "x\n--\nab\nab\nab\nzz");
    assert_eq!(text(&mut cx, &s), text(&mut cx, &p));
}

#[gpui::test]
fn folds_and_bookmarks_are_per_pane_and_follow_edits(cx: &mut TestAppContext) {
    let src = "select 0;\n{$REGION a}\nselect 1;\nselect 2;\n{$ENDREGION}\nselect 3;\n";
    let (p, s, mut cx) = split(cx, src);
    s.update(&mut cx, |st, cx| {
        let t = st.text.clone();
        st.display_map.set_region_folding(true, &t);
        st.display_map.set_folded(1, true);
        st.toggle_bookmark(5, cx);
        cx.notify();
    });
    p.update(&mut cx, |st, _| {
        let t = st.text.clone();
        st.display_map.set_region_folding(true, &t);
    });
    assert!(s.read_with(&cx, |st, _| st.display_map.is_folded_at(1)));
    assert!(!p.read_with(&cx, |st, _| st.display_map.is_folded_at(1)));
    // 주 칸이 맨 위에 줄을 넣으면 둘째 칸의 접힘·북마크가 한 줄 내려간다.
    edit(&mut cx, &p, 0..0, "-- top\n");
    cx.run_until_parked();
    s.read_with(&cx, |st, _| {
        assert!(st.display_map.is_folded_at(2), "fold moved: {:?}", st.display_map.folded_ranges());
        assert!(!st.display_map.is_folded_at(1));
        assert_eq!(st.bookmarks().iter().map(|b| b.line).collect::<Vec<_>>(), vec![6]);
    });
    assert!(!p.read_with(&cx, |st, _| st.display_map.is_folded_at(2)));
    assert!(p.read_with(&cx, |st, _| st.bookmarks().is_empty()));
}

#[gpui::test]
fn ime_in_secondary_is_one_undo_step_in_primary(cx: &mut TestAppContext) {
    let (p, s, mut cx) = split(cx, "-- \n");
    focus(&mut cx, &s);
    set_carets(&mut cx, &s, &[(3, 3)]);
    cx.update(|window, cx| {
        s.update(cx, |st, cx| {
            st.replace_and_mark_text_in_range(None, "ㅎ", None, window, cx);
            st.replace_and_mark_text_in_range(None, "하", None, window, cx);
        })
    });
    // 조합 중 글도 주 칸에 보인다.
    assert_eq!(text(&mut cx, &p), "-- 하\n");
    cx.update(|window, cx| {
        s.update(cx, |st, cx| {
            st.replace_and_mark_text_in_range(None, "한", None, window, cx);
            st.replace_text_in_range(None, "한", window, cx);
            st.replace_and_mark_text_in_range(None, "ㄱ", None, window, cx);
            st.replace_and_mark_text_in_range(None, "글", None, window, cx);
            st.replace_text_in_range(None, "글", window, cx);
        })
    });
    assert_eq!(text(&mut cx, &p), "-- 한글\n");
    assert_eq!(text(&mut cx, &s), text(&mut cx, &p));
    // 되돌리기는 음절(조합) 단위: 두 번에 원래 글.
    cx.simulate_keystrokes(UNDO);
    cx.run_until_parked();
    assert_eq!(text(&mut cx, &s), "-- 한\n");
    assert_eq!(text(&mut cx, &p), "-- 한\n");
    cx.simulate_keystrokes(UNDO);
    cx.run_until_parked();
    assert_eq!(text(&mut cx, &s), "-- \n");
    assert_eq!(text(&mut cx, &p), "-- \n");
}

#[gpui::test]
fn ime_in_primary_shows_preedit_in_secondary(cx: &mut TestAppContext) {
    let (p, s, mut cx) = split(cx, "x\n");
    focus(&mut cx, &p);
    set_carets(&mut cx, &p, &[(1, 1)]);
    set_carets(&mut cx, &s, &[(2, 2)]);
    cx.update(|window, cx| {
        p.update(cx, |st, cx| st.replace_and_mark_text_in_range(None, "ㄱ", None, window, cx))
    });
    assert_eq!(text(&mut cx, &s), "xㄱ\n");
    cx.update(|window, cx| {
        p.update(cx, |st, cx| {
            st.replace_and_mark_text_in_range(None, "가", None, window, cx);
            st.replace_text_in_range(None, "가", window, cx);
        })
    });
    assert_eq!(text(&mut cx, &s), "x가\n");
    // 둘째 칸 캐럿(뒤 줄)은 글자만큼 밀린다.
    assert_eq!(carets(&mut cx, &s), vec![(5, 5)]);
    // 조합 취소는 글을 지운다.
    cx.update(|window, cx| {
        p.update(cx, |st, cx| {
            st.replace_and_mark_text_in_range(None, "ㄴ", None, window, cx);
            st.replace_and_mark_text_in_range(None, "", None, window, cx);
        })
    });
    assert_eq!(text(&mut cx, &s), "x가\n");
    cx.simulate_keystrokes(UNDO);
    cx.run_until_parked();
    assert_eq!(text(&mut cx, &s), "x\n");
}

#[gpui::test]
fn lines_inserted_above_keep_the_secondary_view_in_place(cx: &mut TestAppContext) {
    let src: String = (0..300).map(|i| format!("select {i};\n")).collect();
    let (p, s, mut cx) = split(cx, &src);
    let lh = s.read_with(&cx, |st, _| st.line_height()).expect("laid out");
    s.update(&mut cx, |st, cx| st.set_scroll_offset(point(px(0.), -lh * 100.), cx));
    cx.run_until_parked();
    let before = s.read_with(&cx, |st, _| st.split_pane_view().scroll_offset.y);
    assert_eq!(before, -lh * 100.);
    // 보이는 자리 위에 열 줄 → 둘째 칸은 열 줄만큼 더 내려가 같은 글을 본다.
    let ten: String = (0..10).map(|i| format!("-- {i}\n")).collect();
    edit(&mut cx, &p, 0..0, &ten);
    cx.run_until_parked();
    let after = s.read_with(&cx, |st, _| st.split_pane_view().scroll_offset.y);
    assert_eq!(after, -lh * 110.);
    // 보이는 자리 아래 편집은 그대로.
    let end = text(&mut cx, &p).len();
    edit(&mut cx, &p, end..end, &ten);
    cx.run_until_parked();
    assert_eq!(s.read_with(&cx, |st, _| st.split_pane_view().scroll_offset.y), -lh * 110.);
    // 위 줄을 지우면 다시 올라간다.
    edit(&mut cx, &p, 0..ten.len(), "");
    cx.run_until_parked();
    assert_eq!(s.read_with(&cx, |st, _| st.split_pane_view().scroll_offset.y), -lh * 100.);
}

#[gpui::test]
fn set_value_and_random_edits_keep_the_panes_equal(cx: &mut TestAppContext) {
    let (p, s, mut cx) = split(cx, "");
    cx.update(|window, cx| p.update(cx, |st, cx| st.set_value("select a, b\nfrom t\nwhere x = 1;\n", window, cx)));
    assert_eq!(text(&mut cx, &s), text(&mut cx, &p));
    let initial = text(&mut cx, &p);
    // 고정 씨앗 의사 난수로 두 칸에 번갈아 편집.
    let mut seed: u64 = 0x5eed;
    let mut next = move |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as usize) % n.max(1)
    };
    let words = ["x", "", "한글", "\n", "abc", "  ", "é"];
    for i in 0..120 {
        let target = if i % 2 == 0 { &p } else { &s };
        let t = text(&mut cx, target);
        let bounds: Vec<usize> = (0..=t.len()).filter(|&o| t.is_char_boundary(o)).collect();
        let a = bounds[next(bounds.len())];
        let b = bounds[next(bounds.len())];
        let (a, b) = (a.min(b), a.max(b));
        let b = a + (b - a).min(6);
        let b = if t.is_char_boundary(b) { b } else { a };
        let w = words[next(words.len())];
        if i % 3 == 0 {
            set_carets(&mut cx, target, &[(a, b)]);
            type_in(&mut cx, target, if w.is_empty() { "q" } else { w });
        } else {
            edit(&mut cx, target, a..b, w);
        }
        assert_eq!(text(&mut cx, &s), text(&mut cx, &p), "step {i}");
    }
    // 둘째 칸에서 모두 되돌리면 처음 글.
    for _ in 0..400 {
        cx.update(|window, cx| s.update(cx, |st, cx| st.undo(&Undo, window, cx)));
    }
    assert_eq!(text(&mut cx, &p), initial);
    assert_eq!(text(&mut cx, &s), initial);
}

#[gpui::test]
fn unlinked_panes_are_independent_and_divergence_is_repaired(cx: &mut TestAppContext) {
    let (p, s, mut cx) = split(cx, "abc\n");
    // 어긋남(고리를 거치지 않은 편집)을 흉내: 둘째 칸 글을 몰래 바꾼다.
    s.update(&mut cx, |st, _| st.text.replace(0..1, "zz"));
    edit(&mut cx, &p, 4..4, "d");
    assert_eq!(text(&mut cx, &s), "abc\nd");
    assert_eq!(text(&mut cx, &p), "abc\nd");
    // 나누기를 풀면 따로 논다.
    p.update(&mut cx, |st, _| st.unlink_split_pane());
    s.update(&mut cx, |st, _| st.unlink_split_pane());
    edit(&mut cx, &p, 0..0, "1");
    assert_eq!(text(&mut cx, &s), "abc\nd");
    assert_eq!(s.read_with(&cx, |st, _| st.split_role()), None);
}

#[gpui::test]
fn pane_view_moves_carets_scroll_and_folds(cx: &mut TestAppContext) {
    let src = "select 0;\n{$REGION a}\nselect 1;\n{$ENDREGION}\nselect 3;\n";
    let (p, s, mut cx) = split(cx, src);
    for e in [&p, &s] {
        e.update(&mut cx, |st, _| {
            let t = st.text.clone();
            st.display_map.set_region_folding(true, &t);
        });
    }
    set_carets(&mut cx, &s, &[(3, 8)]);
    s.update(&mut cx, |st, cx| {
        st.display_map.set_folded(1, true);
        cx.notify();
    });
    let view = s.read_with(&cx, |st, _| st.split_pane_view());
    p.update(&mut cx, |st, cx| st.restore_split_pane_view(&view, cx));
    assert_eq!(carets(&mut cx, &p), vec![(3, 8)]);
    assert!(p.read_with(&cx, |st, _| st.display_map.is_folded_at(1)));
}

/// 큰 문서(5만 줄)에 한 글자 입력하는 시간: 나누기 없음 대 두 칸. `--ignored --nocapture`로 본다.
#[gpui::test]
#[ignore]
fn latency_large_document(cx: &mut TestAppContext) {
    let src: String = (0..50_000)
        .map(|i| format!("select col_{i}, name from table_{i} where id = {i};\n"))
        .collect();
    let (p, s, mut cx) = split(cx, &src);
    let measure = |cx: &mut VisualTestContext, e: &Ed, label: &str| {
        let mid = text(cx, e).len() / 2;
        set_carets(cx, e, &[(mid, mid)]);
        let n = 30;
        let start = std::time::Instant::now();
        for _ in 0..n {
            type_in(cx, e, "x");
        }
        let per = start.elapsed() / n;
        // 그리기·배경 작업(구문 파싱)까지 끝날 때까지.
        let start = std::time::Instant::now();
        for _ in 0..n {
            type_in(cx, e, "y");
            cx.run_until_parked();
        }
        let settled = start.elapsed() / n;
        eprintln!(
            "[split-latency] {label}: edit {per:?}, edit+layout+parse {settled:?} per keystroke ({} bytes)",
            text(cx, e).len()
        );
    };
    measure(&mut cx, &p, "split, type in primary");
    measure(&mut cx, &s, "split, type in secondary");
    p.update(&mut cx, |st, _| st.unlink_split_pane());
    s.update(&mut cx, |st, _| st.unlink_split_pane());
    measure(&mut cx, &p, "not split");
}

/// 한 칸만 그리는 시험 창.
struct OneRoot(Ed);

impl Render for OneRoot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.0.clone())
    }
}

/// (MDStudio 9차 G) 두 칸이 다른 창에 있어도: 편집은 상대 칸 창 안에서 미러링되고, 둘째 칸 되돌리기는 주 칸 기록을 쓴다.
#[gpui::test]
fn panes_in_two_windows_mirror_edits_and_share_history(cx: &mut TestAppContext) {
    let mut first: Option<Ed> = None;
    let w1 = cx.update(|cx| {
        cx.open_window(Default::default(), |window, cx| {
            cx.set_global(Theme::default());
            crate::input::init(cx);
            let p = cx.new(|cx| crate::input::EditorState::new(window, cx).language("sql"));
            first = Some(p.clone());
            cx.new(|_| OneRoot(p))
        })
        .unwrap()
    });
    let p = first.unwrap();
    let mut second: Option<Ed> = None;
    let w2 = cx.update(|cx| {
        cx.open_window(Default::default(), |window, cx| {
            let s = cx.new(|cx| crate::input::EditorState::new(window, cx).language("sql"));
            second = Some(s.clone());
            cx.new(|_| OneRoot(s))
        })
        .unwrap()
    });
    let s = second.unwrap();
    let mut c1 = VisualTestContext::from_window(w1.into(), cx);
    c1.update(|window, cx| p.update(cx, |st, cx| st.set_value("select 1;\n", window, cx)));
    let mut c2 = VisualTestContext::from_window(w2.into(), cx);
    let (h1, h2): (gpui::AnyWindowHandle, gpui::AnyWindowHandle) = (w1.into(), w2.into());
    c2.update(|window, cx| {
        InputBaseState::link_split_panes(&p, &s, window, cx);
        p.update(cx, |st, _| st.set_split_peer_window(Some(h2)));
        s.update(cx, |st, _| st.set_split_peer_window(Some(h1)));
    });
    c2.run_until_parked();
    assert_eq!(text(&mut c2, &s), "select 1;\n");
    // 둘째 창에서 친 글 → 주 칸(첫 창)
    focus(&mut c2, &s);
    set_carets(&mut c2, &s, &[(9, 9)]);
    type_in(&mut c2, &s, " x");
    assert_eq!(text(&mut c1, &p), "select 1; x\n");
    // 첫 창에서 친 글 → 둘째 칸
    set_carets(&mut c1, &p, &[(0, 0)]);
    type_in(&mut c1, &p, "-- a\n");
    assert_eq!(text(&mut c2, &s), "-- a\nselect 1; x\n");
    // 둘째 창 되돌리기 = 주 칸 기록(마지막 = 첫 창 입력)
    c2.update(|window, cx| s.update(cx, |st, cx| st.undo(&Undo, window, cx)));
    assert_eq!(text(&mut c1, &p), "select 1; x\n");
    assert_eq!(text(&mut c2, &s), text(&mut c1, &p));
    c2.update(|window, cx| s.update(cx, |st, cx| st.undo(&Undo, window, cx)));
    assert_eq!(text(&mut c2, &s), "select 1;\n");
    assert_eq!(text(&mut c1, &p), "select 1;\n");
}
