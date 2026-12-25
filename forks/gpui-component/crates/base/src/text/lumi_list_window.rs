// lumiStudio: 새 파일 (2026-11-10) — 큰 목록의 항목 가상화(MDStudio 미리보기 성능, docs/83)
//!
//! 목록은 미리보기 목록(`gpui::list`)의 항목 **하나**라서, 항목이 수천 개면 글이 바뀔 때마다(다시 파싱) 모든 항목을 한 프레임에
//! 만들고 배치했다(3,000항목 목록에서 UI 멈춤 0.5초). 항목이 [`WINDOW_MIN_ITEMS`] 이상인 목록은 표의 행 가상화
//! (`lumi_table_window.rs`)와 같은 상태·계산으로 **보이는 항목 둘레만** 만들고 나머지는 높이만 같은 빈 칸으로 대신한다.
//! 중첩 목록도 자기 항목 수가 기준을 넘으면 따로 가상화한다(키 = 목록의 원문 자리).
//!
//! 한계(표와 같다): 만들지 않은 항목 안의 글은 그 프레임에 배치가 없다 — 그 글을 가리키는 찾기·앵커 이동은 목록 블록의 어림
//! 자리로 간 뒤 다음 프레임에 그 둘레 항목이 만들어진다.

use gpui::{App, Window};

use super::lumi_table_window::{self, SharedWindow};
use super::{Span, block_element_id};

/// 이 항목 수부터 가상화한다(이보다 작은 목록은 예전 그대로 모두 만든다).
pub(crate) const WINDOW_MIN_ITEMS: usize = 100;

/// 이번 프레임에 만들 항목 범위와 위·아래 빈 칸 높이.
pub(crate) struct ListWindow {
    pub(crate) state: SharedWindow,
    pub(crate) built: (usize, usize),
    pub(crate) top: f32,
    pub(crate) bottom: f32,
}

/// 큰 목록이면 가상화 상태(키 있는 상태로 프레임을 넘어 산다)에서 이번 프레임 범위를 받는다. 작은 목록은 `None`.
pub(crate) fn window_for(items: usize, span: Option<Span>, ix: usize, window: &mut Window, cx: &mut App) -> Option<ListWindow> {
    if items < WINDOW_MIN_ITEMS {
        return None;
    }
    let state = window.use_keyed_state(block_element_id("list-items", span, ix), cx, |_, _| SharedWindow::default()).read(cx).clone();
    let (built, top, bottom) = {
        let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
        st.fit_rows(items);
        let built = st.wanted();
        let (top, bottom) = lumi_table_window::spacers(&st, built);
        (built, top, bottom)
    };
    Some(ListWindow { state, built, top, bottom })
}

#[cfg(test)]
thread_local! {
    /// 시험용: 이 스레드에서 만든 목록 항목 수(중첩 목록 포함).
    pub(crate) static BUILT_ITEMS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// 시험용: 가장 최근에 만든 **큰** 목록의 항목 범위 `[첫, 끝)`.
    pub(crate) static LAST_BUILT: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

#[cfg(test)]
pub(crate) fn note_built(count: usize, range: (usize, usize)) {
    BUILT_ITEMS.with(|n| n.set(n.get() + count));
    if range.1 - range.0 < count.max(1) || range.0 > 0 || count >= WINDOW_MIN_ITEMS / 4 {
        LAST_BUILT.with(|c| c.set(range));
    }
}

#[cfg(test)]
mod view_tests {
    use gpui::{AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px};

    use super::{BUILT_ITEMS, LAST_BUILT};
    use crate::text::{TextView, TextViewState};

    const ITEMS: usize = 3000;

    struct Root {
        state: Entity<TextViewState>,
    }

    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(640.)).h(px(400.)).child(TextView::new(&self.state).scrollable(true))
        }
    }

    fn list_source(items: usize) -> String {
        let mut s = String::from("본문 한 줄\n\n");
        for i in 0..items {
            s.push_str(&format!("- 항목 {i} 의 글\n"));
        }
        s
    }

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
    fn a_big_list_builds_only_the_items_near_the_screen(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let src = list_source(ITEMS);
        let (root, cx) = cx.add_window_view(|_, cx| Root { state: cx.new(|cx| TextViewState::markdown(&src, cx).scrollable(true)) });
        let cx: &mut VisualTestContext = cx;
        settle(cx);

        BUILT_ITEMS.with(|n| n.set(0));
        cx.update(|w, cx| {
            let _ = w.draw(cx);
        });
        let built = BUILT_ITEMS.with(|n| n.get());
        assert!(built > 0 && built < 200, "한 프레임에 만든 항목 {built}");

        // 한참 아래로 굴리면 그 둘레 항목을 만든다
        let state = root.read_with(cx, |r, _| r.state.clone());
        state.read_with(cx, |s, _| s.list_state().scroll_by(px(20_000.)));
        settle(cx);
        let (a, b) = LAST_BUILT.with(|c| c.get());
        assert!(a > 100 && b - a < 300, "범위 {a}..{b}");

        // 끝까지 굴려도 마지막 항목이 만들어진다
        state.read_with(cx, |s, _| s.list_state().scroll_by(px(10_000_000.)));
        let frames = settle(cx);
        let (a, end) = LAST_BUILT.with(|c| c.get());
        assert_eq!(end, ITEMS, "마지막 항목까지 ({frames}프레임, {a}..{end})");
        assert!(frames <= 12, "수렴이 느리다: {frames}프레임");
    }

    #[gpui::test]
    fn a_small_list_still_builds_every_item(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let src = list_source(60);
        let (_root, cx) = cx.add_window_view(|_, cx| Root { state: cx.new(|cx| TextViewState::markdown(&src, cx).scrollable(true)) });
        let cx: &mut VisualTestContext = cx;
        settle(cx);
        BUILT_ITEMS.with(|n| n.set(0));
        cx.update(|w, cx| {
            let _ = w.draw(cx);
        });
        assert_eq!(BUILT_ITEMS.with(|n| n.get()), 60);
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

    /// `cargo test -p gpui-base --lib lumi_list_window::perf -- --ignored --nocapture` (디버그 빌드 숫자다)
    #[gpui::test]
    #[ignore]
    fn big_list_and_fence_frame_times(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let mut list = String::new();
        for i in 0..3000 {
            list.push_str(&format!("{}- 항목 {i} 문서 편집기 미리보기 성능 측정 목록\n", "  ".repeat(i % 4)));
        }
        let mut fence = String::from("```text\n");
        for i in 0..6000 {
            fence.push_str(&format!("2026-11-10 12:00:00.{:03} INFO worker-{} request {i} editor preview render layout\n", i % 1000, i % 8));
        }
        fence.push_str("```\n");
        for (name, src) in [("list", list), ("fence", fence)] {
            let (root, cx) = cx.add_window_view(|_, cx| Root(cx.new(|cx| TextViewState::markdown(&src, cx))));
            let cx: &mut VisualTestContext = cx;
            cx.run_until_parked();
            let t = Instant::now();
            cx.update(|w, cx| {
                let _ = w.draw(cx);
            });
            let first = t.elapsed();
            let t = Instant::now();
            cx.update(|w, cx| {
                let _ = w.draw(cx);
            });
            let second = t.elapsed();
            let state = root.read_with(cx, |r, _| r.0.clone());
            let t = Instant::now();
            for _ in 0..20 {
                state.read_with(cx, |s, _| s.list_state().scroll_by(px(120.)));
                cx.update(|w, cx| {
                    let _ = w.draw(cx);
                });
            }
            println!("BLOCK_PERF {name} first_draw={first:?} second_draw={second:?} scroll_frame={:?}", t.elapsed() / 20);
        }
    }
}
