// lumiStudio: 수정함 (2026-11-10) — 못 본 행의 어림 높이를 쓰는 쪽이 정할 수 있게(`set_default_height`, 코드 블록 줄 묶음 lumi_code_window.rs)
// lumiStudio: 새 파일 (2026-11-09) — 큰 표의 행 가상화(MDStudio 미리보기, 사용자 결정 2026-11-09, docs/80 9.4)
//!
//! 표는 목록(`gpui::list`)의 항목 **하나**라서, 행이 수천 개면 매 프레임 모든 셀을 만들고 배치했다. 행이 [`WINDOW_MIN_ROWS`] 이상인
//! 표는 **보이는 행 둘레만** 만들고, 나머지는 높이만 같은 빈 칸(위·아래)으로 대신한다.
//!
//! - 안 만든 행의 높이는 **본 적 있는 행은 그 높이, 본 적 없으면 평균**(없으면 [`DEFAULT_ROW_H`])이다. 행을 만들어 배치될 때마다
//!   `on_children_prepainted` 로 실제 높이를 배운다(칸이 줄바꿈하는 행은 높이가 다르다).
//! - 어느 행이 보이는지는 바로 앞 프레임의 prepaint 에서 알았다(내용 마스크 = 목록 화면). 그 범위 앞뒤로 한 화면씩 더 만든다. 빠르게
//!   굴려 만든 범위를 벗어나면 그 프레임은 빈 칸이 잠깐 보이고 곧바로 다시 그린다(`Window::refresh`).
//! - 폭이 바뀌면 배운 높이를 버린다(줄바꿈이 달라진다). 행 수가 바뀌면(내용이 바뀐 표) 모두 버린다.
//!
//! 이 파일은 계산과 상태만 갖는다. 행을 만드는 것은 `node.rs` 의 `render_table_rows`(범위를 받는다)다.

use std::sync::{Arc, Mutex};

use gpui::{App, Bounds, Pixels, Window};

/// 이 행 수부터 가상화한다(이보다 작은 표는 예전 그대로 모두 만든다).
pub(crate) const WINDOW_MIN_ROWS: usize = 200;

/// 아직 한 번도 못 본 표의 행 높이 어림(칸 위아래 7px 여백 + 본문 한 줄 + 아래 선).
pub(crate) const DEFAULT_ROW_H: f32 = 34.;

/// 보이는 화면 앞뒤로 더 만드는 높이의 최소(화면이 작아도 이만큼은 여유를 둔다).
const MIN_OVERSCAN: f32 = 300.;

/// 첫 프레임에 화면이 얼마나 되는지 모를 때 쓰는 화면 높이.
const FIRST_VIEWPORT: f32 = 900.;

/// 그리지 않는 행(빈 머리글)의 높이 표식 — 평균에는 넣지 않는다.
const HIDDEN_H: f32 = 0.01;

/// 표 하나의 가상화 상태(키 있는 상태로 프레임을 넘어 산다).
#[derive(Default)]
pub(crate) struct RowWindow {
    /// 이 폭에서 잰 높이다(폭이 다르면 버린다).
    width: f32,
    /// 행마다 배운 높이(0 = 아직 모름).
    heights: Vec<f32>,
    /// 바로 앞 프레임의 보이는 구간(표 위쪽 기준 y, 위·아래).
    visible: Option<(f32, f32)>,
    /// 한 번도 못 본 행의 높이 어림(0 = [`DEFAULT_ROW_H`]).
    default_h: f32,
}

pub(crate) type SharedWindow = Arc<Mutex<RowWindow>>;

impl RowWindow {
    /// 행 수가 다르면 모두 버린다(내용이 바뀐 표).
    pub(crate) fn fit_rows(&mut self, rows: usize) {
        if self.heights.len() != rows {
            self.heights = vec![0.; rows];
            self.visible = None;
        }
    }

    /// 지금까지 본 행의 평균 높이(없으면 [`DEFAULT_ROW_H`]).
    pub(crate) fn average(&self) -> f32 {
        let (sum, n) = self.heights.iter().filter(|h| **h >= 1.).fold((0., 0u32), |(s, n), h| (s + h, n + 1));
        if n > 0 {
            sum / n as f32
        } else if self.default_h > 0. {
            self.default_h
        } else {
            DEFAULT_ROW_H
        }
    }

    fn height(&self, ix: usize, avg: f32) -> f32 {
        match self.heights.get(ix) {
            Some(h) if *h > 0. => *h,
            _ => avg,
        }
    }

    /// 한 번도 못 본 행의 높이 어림을 정한다(코드 블록 줄 묶음처럼 행 하나가 큰 것).
    pub(crate) fn set_default_height(&mut self, h: f32) {
        self.default_h = h;
    }

    /// 행 `ix` 위쪽 가장자리의 y(앞 행들의 높이 합).
    pub(crate) fn offset_of(&self, ix: usize) -> f32 {
        let avg = self.average();
        (0..ix.min(self.heights.len())).map(|i| self.height(i, avg)).sum()
    }

    /// 표 전체 높이 어림.
    pub(crate) fn total(&self) -> f32 {
        self.offset_of(self.heights.len())
    }

    /// 구간 `[top, bottom)`(표 위쪽 기준 y)와 겹치는 행 범위 `[첫, 끝)`. 구간이 표 밖이면 가장 가까운 행 하나.
    pub(crate) fn rows_in(&self, top: f32, bottom: f32) -> (usize, usize) {
        let n = self.heights.len();
        if n == 0 {
            return (0, 0);
        }
        let avg = self.average();
        let mut y = 0.;
        let mut first = None;
        let mut end = n;
        for ix in 0..n {
            let h = self.height(ix, avg);
            if first.is_none() && y + h > top {
                first = Some(ix);
            }
            if y >= bottom {
                end = ix;
                break;
            }
            y += h;
        }
        let first = first.unwrap_or(n - 1);
        (first, end.max(first + 1).min(n))
    }

    /// 다음 프레임에 만들 행 범위: 지난 프레임에 보인 구간 앞뒤로 한 화면(최소 [`MIN_OVERSCAN`])씩.
    pub(crate) fn wanted(&self) -> (usize, usize) {
        let (top, bottom) = self.visible.unwrap_or((0., FIRST_VIEWPORT));
        let extra = (bottom - top).max(MIN_OVERSCAN);
        self.rows_in((top - extra).max(0.), bottom + extra)
    }

    /// 행 높이를 배운다. 이전과 0.5px 넘게 다르면(또는 처음이면) 참.
    pub(crate) fn record(&mut self, ix: usize, h: f32) -> bool {
        let Some(slot) = self.heights.get_mut(ix) else { return false };
        if h < 1. || (*slot - h).abs() <= 0.5 {
            return false;
        }
        *slot = h;
        true
    }

    /// 빈 머리글 행을 그리지 않는 표: 0번 행은 높이가 없는 것으로 친다(위 빈 칸에 평균 높이가 더해지지 않게).
    pub(crate) fn set_hidden_head(&mut self, hidden: bool) {
        if hidden && let Some(h) = self.heights.first_mut() {
            *h = HIDDEN_H;
        }
    }

    fn set_width(&mut self, width: f32) -> bool {
        if (self.width - width).abs() > 1. {
            self.width = width;
            self.heights.iter_mut().for_each(|h| *h = 0.);
            return true;
        }
        false
    }
}

/// 만든 행 범위 `built` 와 위·아래 빈 칸의 높이 `(위, 아래)`.
pub(crate) fn spacers(state: &RowWindow, built: (usize, usize)) -> (f32, f32) {
    let top = state.offset_of(built.0);
    let bottom = (state.total() - state.offset_of(built.1)).max(0.);
    (top, bottom)
}

/// `on_children_prepainted` 처리기. 자식은 `[위 빈 칸, 행…(built 만큼), 아래 빈 칸]` 차례다.
/// 행 높이를 배우고, 지금 보이는 구간을 기억하고, 만든 범위 밖이 보이면 다시 그리게 한다.
pub(crate) fn on_prepainted(state: SharedWindow, built: (usize, usize)) -> impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static {
    move |bounds, window, _cx| {
        let rows = built.1.saturating_sub(built.0);
        if bounds.len() < rows + 2 {
            return;
        }
        let Ok(mut st) = state.lock() else { return };
        let mut refresh = st.set_width(f32::from(bounds[0].size.width));
        let top = bounds[0].origin.y;
        for (k, b) in bounds[1..1 + rows].iter().enumerate() {
            refresh |= st.record(built.0 + k, f32::from(b.size.height));
        }
        let mask = window.content_mask().bounds;
        let vt = f32::from((mask.top() - top).max(Pixels::ZERO));
        let vb = f32::from((mask.bottom() - top).max(Pixels::ZERO)).max(vt);
        st.visible = Some((vt, vb));
        let (need_first, need_end) = st.rows_in(vt, vb);
        if need_first < built.0 || need_end > built.1 {
            refresh = true;
        }
        drop(st);
        if refresh {
            window.refresh();
        }
    }
}

#[cfg(test)]
thread_local! {
    /// 시험용: 이 스레드에서 만든 표 행 수(행을 만들 때마다 `node.rs` 가 올린다).
    pub(crate) static BUILT_ROWS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// 시험용: 가장 최근에 만든 행 범위 `[첫, 끝)`.
    pub(crate) static LAST_BUILT: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(rows: usize) -> RowWindow {
        let mut w = RowWindow::default();
        w.fit_rows(rows);
        w
    }

    #[test]
    fn unknown_rows_use_the_default_then_the_average() {
        let mut w = window(1000);
        assert_eq!(w.total(), 1000. * DEFAULT_ROW_H);
        assert!(w.record(0, 50.));
        assert!(w.record(1, 70.));
        // 본 행은 그 높이, 나머지는 평균(60)
        assert_eq!(w.offset_of(2), 120.);
        assert_eq!(w.total(), 120. + 998. * 60.);
        assert!(!w.record(0, 50.3), "0.5px 안은 같은 높이");
        assert!(w.record(0, 51.));
    }

    #[test]
    fn rows_in_finds_the_covering_rows() {
        let w = window(1000); // 모두 34px
        assert_eq!(w.rows_in(0., 34.), (0, 1));
        assert_eq!(w.rows_in(33., 35.), (0, 2));
        assert_eq!(w.rows_in(34. * 10., 34. * 12.), (10, 12));
        // 표 밖 아래: 마지막 행 하나
        assert_eq!(w.rows_in(1e9, 1e9 + 10.), (999, 1000));
    }

    #[test]
    fn wanted_adds_a_screen_each_way_and_starts_at_the_top() {
        let mut w = window(10_000);
        let first = w.wanted();
        assert_eq!(first.0, 0);
        assert!(first.1 < 200, "첫 프레임도 수십 행만: {first:?}");
        w.visible = Some((34. * 5000., 34. * 5000. + 600.));
        let (a, b) = w.wanted();
        assert!(a < 5000 && b > 5000 + 17, "보이는 행을 덮는다: {a}..{b}");
        assert!(b - a < 120, "그러나 수십 행: {a}..{b}");
    }

    #[test]
    fn spacers_plus_built_rows_equal_the_total_height() {
        let mut w = window(500);
        for ix in 100..140 {
            w.record(ix, 20. + (ix % 3) as f32 * 10.);
        }
        let built = (120, 160);
        let (top, bottom) = spacers(&w, built);
        let rows = w.offset_of(built.1) - w.offset_of(built.0);
        assert!((top + rows + bottom - w.total()).abs() < 0.01);
    }

    #[test]
    fn a_width_change_forgets_the_heights_and_a_row_count_change_resets() {
        let mut w = window(300);
        w.record(3, 80.);
        assert!(!w.set_width(0.4), "첫 폭 0 → 0.4 는 같은 폭");
        assert!(w.set_width(500.));
        assert_eq!(w.heights[3], 0.);
        w.record(3, 80.);
        w.visible = Some((1., 2.));
        w.fit_rows(301);
        assert_eq!(w.heights.len(), 301);
        assert!(w.visible.is_none());
        assert_eq!(w.heights[3], 0.);
    }
}

#[cfg(test)]
mod view_tests {
    use gpui::{AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px};

    use super::{BUILT_ROWS, LAST_BUILT};
    use crate::text::{TextView, TextViewState};

    const ROWS: usize = 3000;

    struct Root {
        state: Entity<TextViewState>,
    }

    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(640.)).h(px(400.)).child(TextView::new(&self.state).scrollable(true))
        }
    }

    fn table_source() -> String {
        let mut s = String::from("본문 한 줄\n\n| 번호 | 값 |\n| --- | --- |\n");
        for i in 0..ROWS {
            s.push_str(&format!("| r{i} | 값 {i} |\n"));
        }
        s
    }

    /// 만든 행 범위가 두 프레임 연달아 같을 때까지 그린다(앱은 `refresh` 마다 프레임이 이어진다). 몇 프레임 만에 수렴했는지 돌려준다.
    fn settle(cx: &mut VisualTestContext) -> usize {
        let mut last = (usize::MAX, usize::MAX);
        for n in 1..=40 {
            cx.run_until_parked();
            cx.update(|w, cx| {
                let _ = w.draw(cx);
            });
            let now = LAST_BUILT.with(|c| c.get());
            if now == last {
                return n;
            }
            last = now;
        }
        40
    }

    #[gpui::test]
    fn a_big_table_builds_only_the_rows_near_the_screen(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let src = table_source();
        let (root, cx) = cx.add_window_view(|_, cx| Root { state: cx.new(|cx| TextViewState::markdown(&src, cx).scrollable(true)) });
        let cx: &mut VisualTestContext = cx;
        settle(cx);

        // 한 프레임에 만드는 행: 보이는 화면 + 앞뒤 여유뿐이다(3,000개가 아니라)
        BUILT_ROWS.with(|n| n.set(0));
        cx.update(|w, cx| {
            let _ = w.draw(cx);
        });
        let built = BUILT_ROWS.with(|n| n.get());
        assert!(built > 0 && built < 150, "한 프레임에 만든 행 {built}");

        // 한참 아래로 굴리면 그 둘레 행을 만든다(몇 프레임 안에 따라잡는다)
        let state = root.read_with(cx, |r, _| r.state.clone());
        let target_px = 20_000.;
        state.read_with(cx, |s, _| s.list_state().scroll_by(px(target_px)));
        settle(cx);
        let (a, b) = LAST_BUILT.with(|c| c.get());
        assert!(b - a < 200, "범위 {a}..{b}");
        // 행 높이는 20~60px 사이다 → 20,000px 는 333~1000번째 행 둘레
        assert!(a <= 1000 && b >= 333, "굴린 자리를 덮지 못함 {a}..{b}");

        // 끝까지 굴려도 마지막 행이 만들어진다
        state.read_with(cx, |s, _| s.list_state().scroll_by(px(1_000_000.)));
        let frames = settle(cx);
        let (a, end) = LAST_BUILT.with(|c| c.get());
        // 머리글 행까지 ROWS + 1 개. 몇 프레임 안에 수렴한다(앱은 refresh 마다 프레임이 이어진다)
        assert_eq!(end, ROWS + 1, "마지막 행까지 ({frames}프레임, {a}..{end})");
        assert!(frames <= 10, "수렴이 느리다: {frames}프레임");
    }

    #[gpui::test]
    fn a_small_table_still_builds_every_row(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let mut src = String::from("| a | b |\n| --- | --- |\n");
        for i in 0..50 {
            src.push_str(&format!("| x{i} | y |\n"));
        }
        let (_root, cx) = cx.add_window_view(|_, cx| Root { state: cx.new(|cx| TextViewState::markdown(&src, cx).scrollable(true)) });
        let cx: &mut VisualTestContext = cx;
        settle(cx);
        BUILT_ROWS.with(|n| n.set(0));
        cx.update(|w, cx| {
            let _ = w.draw(cx);
        });
        assert_eq!(BUILT_ROWS.with(|n| n.get()), 51, "머리글 + 50행 모두");
    }
}

#[cfg(test)]
mod perf {
    use std::time::Instant;

    use gpui::{AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px};

    use crate::text::{TextView, TextViewState};

    struct Root(Entity<TextViewState>);
    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(640.)).h(px(400.)).child(TextView::new(&self.0).scrollable(true))
        }
    }

    /// `cargo test -p gpui-base --lib lumi_table_window::perf -- --ignored --nocapture` (디버그 빌드 숫자다)
    #[gpui::test]
    #[ignore]
    fn big_table_frame_times(cx: &mut TestAppContext) {
        cx.update(crate::init);
        for rows in [1_000usize, 10_000] {
            let mut src = String::from("| 번호 | 값 | 설명 |\n| --- | --- | --- |\n");
            for i in 0..rows {
                src.push_str(&format!("| r{i} | 값 {i} | 설명 문장이 조금 깁니다 {i} |\n"));
            }
            let t = Instant::now();
            let (root, cx) = cx.add_window_view(|_, cx| Root(cx.new(|cx| TextViewState::markdown(&src, cx))));
            let cx: &mut VisualTestContext = cx;
            let parse = t.elapsed();
            cx.run_until_parked();
            let t = Instant::now();
            cx.update(|w, cx| {
                let _ = w.draw(cx);
            });
            let first = t.elapsed();
            println!("TABLE_PERF parse={parse:?}");
            let state = root.read_with(cx, |r, _| r.0.clone());
            let t = Instant::now();
            for _ in 0..30 {
                state.read_with(cx, |s, _| s.list_state().scroll_by(px(120.)));
                cx.update(|w, cx| {
                    let _ = w.draw(cx);
                });
            }
            let scroll = t.elapsed() / 30;
            println!("TABLE_PERF rows={rows} first_draw={first:?} scroll_frame={scroll:?}");
        }
    }
}

#[cfg(test)]
mod parse_perf {
    use std::time::Instant;

    /// 파서 자체(markdown-rs)가 표 행 수에 제곱으로 느린지 본다. `-- --ignored --nocapture`
    #[test]
    #[ignore]
    fn mdast_only_is_linear() {
        for rows in [2_500usize, 5_000, 10_000] {
            let mut src = String::from("| 번호 | 값 | 설명 |\n| --- | --- | --- |\n");
            for i in 0..rows {
                src.push_str(&format!("| r{i} | 값 {i} | 설명 문장이 조금 깁니다 {i} |\n"));
            }
            let t = Instant::now();
            let ast = markdown::to_mdast(&src, &markdown::ParseOptions::gfm()).unwrap();
            println!("MDAST rows={rows} {:?} ({} nodes)", t.elapsed(), format!("{ast:?}").len());
        }
    }
}
