// lumiStudio: 새 파일 (2026-11-10) — 큰 코드 블록의 줄 묶음 가상화(MDStudio 미리보기 성능, docs/83)
//!
//! 코드 블록은 글 전체가 `Inline`(= GPUI `StyledText`) **하나**라서, 줄이 수천 개면 글이 바뀔 때마다(다시 파싱 = 새 상태) 모든
//! 줄을 한 프레임에 다시 짜고(6,000줄 울타리에서 UI 멈춤 0.3초) 매 프레임 모든 줄을 훑었다. 줄이 [`CHUNK_MIN_LINES`] 이상인
//! 블록은 [`CHUNK_LINES`] 줄 묶음마다 `Inline` 하나(자기 [`InlineState`])로 나누고, 표의 행 가상화(`lumi_table_window.rs`)와 같은
//! 상태·계산으로 **보이는 묶음 둘레만** 만든다. 나머지는 높이만 같은 빈 칸이다.
//!
//! - 묶음 글은 줄 사이 `\n` 로 이은 것이고 묶음 사이의 `\n` 하나는 어느 묶음에도 들지 않는다(묶음이 따로 선 블록이라 줄이 바뀐다).
//!   그래서 묶음 안 자리 + 묶음 시작 = 코드 안 자리다(구문 색·찾은 글 바탕·드러내기를 묶음 범위로 잘라 옮긴다).
//! - 선택은 묶음마다 자기 상태에 적힌다. 블록의 선택은 선택이 있는 첫 묶음의 시작부터 마지막 묶음의 끝까지다(사이 `\n` 포함) —
//!   `CodeBlock` 의 선택 읽기·지우기가 이 파일의 [`selection`]·[`clear_selection`] 을 쓴다.
//! - 드러내기(찾기·앵커)가 가리키는 자리의 묶음은 창 밖이어도 그 프레임에 만든다.
//!
//! 한계: 만들지 않은 묶음(화면 밖)은 그 프레임에 선택을 받지 못한다 — 화면 밖 블록이 그런 것과 같다.

use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

use gpui::{App, Window};

use super::lumi_table_window::{self, SharedWindow};
use super::{InlineState, Span, block_element_id};

/// 이 줄 수부터 나눈다(이보다 작은 블록은 예전 그대로 `Inline` 하나).
pub(crate) const CHUNK_MIN_LINES: usize = 400;

/// 묶음 하나의 줄 수.
pub(crate) const CHUNK_LINES: usize = 40;

/// 아직 못 본 묶음의 줄 높이 어림(본 뒤에는 잰 높이를 쓴다).
const DEFAULT_LINE_H: f32 = 21.;

/// 줄 묶음 하나: 코드 안 바이트 범위(끝의 `\n` 은 빼고)와 그 글의 상태.
#[derive(Debug)]
pub(crate) struct Chunk {
    pub(crate) range: Range<usize>,
    pub(crate) state: Arc<Mutex<InlineState>>,
}

/// 코드 블록 하나의 줄 묶음(처음 그릴 때 한 번 만든다. 작은 블록은 `None`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Chunks(Arc<OnceLock<Option<Arc<Vec<Chunk>>>>>);

/// 코드를 묶음 범위로 나눈다(줄 수가 기준보다 적으면 빈 벡터).
pub(crate) fn split(code: &str) -> Vec<Range<usize>> {
    let b = code.as_bytes();
    if b.len() < CHUNK_MIN_LINES || memchr_count(b) + 1 < CHUNK_MIN_LINES {
        return Vec::new();
    }
    let mut out = Vec::new();
    let (mut start, mut lines) = (0, 0);
    for (i, &c) in b.iter().enumerate() {
        if c == b'\n' {
            lines += 1;
            if lines == CHUNK_LINES {
                out.push(start..i);
                start = i + 1;
                lines = 0;
            }
        }
    }
    out.push(start..b.len());
    out
}

fn memchr_count(b: &[u8]) -> usize {
    b.iter().filter(|&&c| c == b'\n').count()
}

impl Chunks {
    /// 큰 블록이면 줄 묶음(처음이면 만든다).
    pub(crate) fn get_or_split(&self, code: &str) -> Option<Arc<Vec<Chunk>>> {
        self.0
            .get_or_init(|| {
                let ranges = split(code);
                (!ranges.is_empty()).then(|| {
                    Arc::new(
                        ranges
                            .into_iter()
                            .map(|range| {
                                let mut state = InlineState::default();
                                state.set_text(code[range.clone()].to_string().into());
                                Chunk { range, state: Arc::new(Mutex::new(state)) }
                            })
                            .collect(),
                    )
                })
            })
            .clone()
    }

    fn built(&self) -> Option<&Arc<Vec<Chunk>>> {
        self.0.get().and_then(|c| c.as_ref())
    }
}

/// 블록의 선택(코드 안 바이트 범위): 줄 묶음으로 그렸으면 묶음들의 선택을 모으고, 아니면 통째 상태의 선택.
pub(crate) fn selection(whole: &Arc<Mutex<InlineState>>, chunks: &Chunks) -> Option<Range<usize>> {
    if let Some(chunks) = chunks.built() {
        let mut found: Option<Range<usize>> = None;
        for chunk in chunks.iter() {
            let Ok(state) = chunk.state.lock() else { continue };
            let Some(sel) = state.selection else { continue };
            let (a, b) = (chunk.range.start + sel.start, chunk.range.start + sel.end);
            found = Some(match found {
                Some(r) => r.start.min(a)..r.end.max(b),
                None => a..b,
            });
        }
        if found.is_some() {
            return found;
        }
    }
    let state = whole.lock().ok()?;
    state.selection.map(|sel| sel.start..sel.end)
}

pub(crate) fn clear_selection(chunks: &Chunks) {
    for chunk in chunks.built().into_iter().flat_map(|c| c.iter()) {
        if let Ok(mut state) = chunk.state.lock() {
            state.selection = None;
        }
    }
}

/// 이번 프레임에 만들 묶음 범위와 위·아래 빈 칸 높이.
pub(crate) struct CodeWindow {
    pub(crate) state: SharedWindow,
    pub(crate) built: (usize, usize),
    pub(crate) top: f32,
    pub(crate) bottom: f32,
}

/// 가상화 상태(키 있는 상태로 프레임을 넘어 산다)에서 이번 프레임 범위를 받는다. `reveal` = 드러낼 자리(코드 안 바이트) — 그
/// 묶음이 창 밖이면 그 둘레를 만든다.
pub(crate) fn window_for(chunks: &[Chunk], reveal: Option<usize>, span: Option<Span>, ix: usize, window: &mut Window, cx: &mut App) -> CodeWindow {
    let state = window.use_keyed_state(block_element_id("code-chunks", span, ix), cx, |_, _| SharedWindow::default()).read(cx).clone();
    let n = chunks.len();
    let (built, top, bottom) = {
        let mut st = state.lock().unwrap_or_else(|e| e.into_inner());
        st.fit_rows(n);
        st.set_default_height(CHUNK_LINES as f32 * DEFAULT_LINE_H);
        let mut built = st.wanted();
        if let Some(at) = reveal {
            let c = chunks.partition_point(|c| c.range.end < at).min(n - 1);
            if !(built.0..built.1).contains(&c) {
                built = (c.saturating_sub(1), (c + 2).min(n));
            }
        }
        let (top, bottom) = lumi_table_window::spacers(&st, built);
        (built, top, bottom)
    };
    #[cfg(test)]
    LAST_BUILT.with(|c| c.set(built));
    CodeWindow { state, built, top, bottom }
}

#[cfg(test)]
thread_local! {
    /// 시험용: 가장 최근에 만든 묶음 범위 `[첫, 끝)`.
    pub(crate) static LAST_BUILT: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(lines: usize) -> String {
        (0..lines).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn small_blocks_are_not_split_and_big_ones_cover_every_line_once() {
        assert!(split(&code(CHUNK_MIN_LINES - 1)).is_empty());
        let text = code(1000) + "\n";
        let ranges = split(&text);
        assert_eq!(ranges.len(), 1000 / CHUNK_LINES + 1, "끝의 빈 줄이 마지막 묶음");
        // 묶음 글을 `\n` 로 이으면 원문
        let joined = ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>().join("\n");
        assert_eq!(joined, text);
        assert!(ranges.windows(2).all(|w| w[0].end + 1 == w[1].start && text.as_bytes()[w[0].end] == b'\n'));
        assert!(ranges[..ranges.len() - 1].iter().all(|r| text[r.clone()].matches('\n').count() == CHUNK_LINES - 1));
    }

    #[test]
    fn the_block_selection_spans_the_selected_chunks() {
        let text = code(1000);
        let whole = Arc::new(Mutex::new(InlineState::default()));
        let chunks = Chunks::default();
        assert_eq!(selection(&whole, &chunks), None);
        // 나누기 전: 통째 상태의 선택
        whole.lock().unwrap().selection = Some((3..9).into());
        assert_eq!(selection(&whole, &chunks), Some(3..9));
        whole.lock().unwrap().selection = None;
        let list = chunks.get_or_split(&text).expect("큰 블록");
        // 둘째 묶음의 뒤쪽부터 셋째 묶음의 앞쪽까지
        let (a, b) = (list[1].range.clone(), list[2].range.clone());
        list[1].state.lock().unwrap().selection = Some((5..a.len()).into());
        list[2].state.lock().unwrap().selection = Some((0..4).into());
        let sel = selection(&whole, &chunks).unwrap();
        assert_eq!(sel, a.start + 5..b.start + 4);
        assert!(text[sel].contains('\n'), "묶음 사이 줄 끝도 든다");
        clear_selection(&chunks);
        assert_eq!(selection(&whole, &chunks), None);
    }
}

#[cfg(test)]
mod view_tests {
    use gpui::{AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px};

    use super::{CHUNK_LINES, LAST_BUILT};
    use crate::text::{TextView, TextViewState};

    const LINES: usize = 6000;

    struct Root {
        state: Entity<TextViewState>,
    }

    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(640.)).h(px(400.)).child(TextView::new(&self.state).scrollable(true))
        }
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
    fn a_big_code_block_builds_only_the_chunks_near_the_screen(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let mut src = String::from("본문\n\n```text\n");
        for i in 0..LINES {
            src.push_str(&format!("log line {i}\n"));
        }
        src.push_str("```\n");
        let (root, cx) = cx.add_window_view(|_, cx| Root { state: cx.new(|cx| TextViewState::markdown(&src, cx).scrollable(true)) });
        let cx: &mut VisualTestContext = cx;
        settle(cx);
        let chunks = LINES / CHUNK_LINES;
        let (a, b) = LAST_BUILT.with(|c| c.get());
        assert_eq!(a, 0);
        assert!(b >= 1 && b < 12, "처음: 화면 둘레 묶음만 {a}..{b} / {chunks}");

        let state = root.read_with(cx, |r, _| r.state.clone());
        state.read_with(cx, |s, _| s.list_state().scroll_by(px(30_000.)));
        settle(cx);
        let (a, b) = LAST_BUILT.with(|c| c.get());
        assert!(a > 5 && b - a < 12, "굴린 뒤 {a}..{b}");

        state.read_with(cx, |s, _| s.list_state().scroll_by(px(10_000_000.)));
        let frames = settle(cx);
        let (_, end) = LAST_BUILT.with(|c| c.get());
        assert!(end >= chunks, "마지막 묶음까지: {end} / {chunks} ({frames}프레임)");
        assert!(frames <= 12, "수렴이 느리다: {frames}프레임");
    }
}
