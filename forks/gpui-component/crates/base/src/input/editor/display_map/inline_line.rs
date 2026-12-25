// lumiStudio: 수정함 (2026-11-19) — 시험용 조각 목록(`fragments_for_test`, 이모지 조각 글꼴 확인 — emoji_runs.rs), 글리프 덩어리 하나인 조각 누르기는 가운데 기준
// lumiStudio: 수정함 (2026-11-19) — 빈 조각 바탕색(`InlineFragment::background`, 탭 칸이 그 자리 글의 바탕을 잇는다 — tab_stops.rs)
//! A visual row whose offsets remain in source UTF-8 bytes.
use gpui::{App, Bounds, Hsla, Pixels, Point, ShapedLine, SharedString, TextAlign, Window, fill, point, px, size};
use std::ops::Range;

pub(crate) struct InlineFragment {
    pub(crate) range: Range<usize>,
    pub(crate) x: Pixels,
    pub(crate) width: Pixels,
    pub(crate) text: Option<ShapedLine>,
    /// lumiStudio (2026-11-19): 글 없는 조각(탭 칸)의 바탕색 — 배경 그리기 때 조각 폭만큼 칠한다.
    pub(crate) background: Option<Hsla>,
}

pub(crate) struct InputLine {
    pub(crate) len: usize,
    pub(crate) width: Pixels,
    pub(crate) text: SharedString,
    content: Content,
}
// Keep the ordinary shaped row inline: boxing it would add an allocation to
// every existing plain-text row. Only token rows allocate fragment storage.
// lumiStudio(2026-11-18): 큰 `ShapedLine` 은 상자에 담는다 — 한 줄이 20만 행으로 나뉘는 긴 글에서 행마다 1 KB 넘게 프레임마다 복사하던
// 비용(0.5초)을 없앤다. `Blank` 는 화면에서 먼 행(글자 모양을 잡지 않은 행, 길이만 안다).
enum Content {
    Text(Box<ShapedLine>),
    Inline(Vec<InlineFragment>),
    Blank,
}
impl From<ShapedLine> for InputLine {
    fn from(line: ShapedLine) -> Self {
        Self {
            len: line.len,
            width: line.width,
            text: line.text.clone(),
            content: Content::Text(Box::new(line)),
        }
    }
}
impl InputLine {
    /// 글자 모양을 잡지 않은 행(화면에서 멀다): 바이트 길이만 갖는다. 그리지 않고 x 는 0.
    pub(crate) fn blank(len: usize) -> Self {
        Self { len, width: px(0.), text: SharedString::default(), content: Content::Blank }
    }

    pub(crate) fn inline(text: SharedString, fragments: Vec<InlineFragment>) -> Self {
        let width = fragments.last().map_or(px(0.), |f| f.x + f.width);
        Self {
            len: text.len(),
            text,
            width,
            content: Content::Inline(fragments),
        }
    }
    /// lumiStudio (2026-11-19) 시험용: 조각마다 (행 안 바이트 범위, 그린 글의 첫 글꼴 — 빈 조각은 `None`). 조각 배치가 아닌 행은 빈 목록.
    #[cfg(test)]
    pub(crate) fn fragments_for_test(&self) -> Vec<(Range<usize>, Option<gpui::FontId>)> {
        match &self.content {
            Content::Inline(fragments) => fragments
                .iter()
                .map(|f| (f.range.clone(), f.text.as_ref().and_then(|t| t.runs.first().map(|r| r.font_id))))
                .collect(),
            _ => Vec::new(),
        }
    }
    pub(crate) fn x_for_index(&self, ix: usize) -> Pixels {
        match &self.content {
            Content::Text(line) => line.x_for_index(ix),
            Content::Blank => px(0.),
            Content::Inline(fragments) => {
                for f in fragments {
                    if ix < f.range.end {
                        return f.x
                            + f.text.as_ref().map_or(
                                if ix <= f.range.start { px(0.) } else { f.width },
                                |line| line.x_for_index(ix.saturating_sub(f.range.start)),
                            );
                    }
                }
                self.width
            }
        }
    }
    pub(crate) fn closest_index_for_x(&self, x: Pixels) -> usize {
        match &self.content {
            Content::Text(line) => line.closest_index_for_x(x),
            Content::Blank => 0,
            Content::Inline(fragments) => {
                for f in fragments {
                    if x <= f.x + f.width {
                        // lumiStudio (2026-11-19): 글리프 덩어리 하나인 조각(이모지 조각, emoji_runs.rs)은 빈 조각처럼 가운데 기준 —
                        // gpui 는 마지막 글리프 시작을 넘으면 늘 끝을 돌려준다
                        if let Some(line) = &f.text
                            && line.len > 1
                            && line.runs.iter().flat_map(|r| r.glyphs.iter()).all(|g| g.index == 0)
                        {
                            return if x - f.x < f.width / 2. { f.range.start } else { f.range.end };
                        }
                        return f.text.as_ref().map_or(
                            if x - f.x < f.width / 2. {
                                f.range.start
                            } else {
                                f.range.end
                            },
                            |line| f.range.start + line.closest_index_for_x(x - f.x),
                        );
                    }
                }
                self.len
            }
        }
    }
    pub(crate) fn index_for_x(&self, x: Pixels) -> Option<usize> {
        match &self.content {
            Content::Text(line) => line.index_for_x(x),
            Content::Blank => None,
            Content::Inline(_) => {
                (x >= px(0.) && x <= self.width).then(|| self.closest_index_for_x(x))
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint(
        &self,
        pos: Point<Pixels>,
        height: Pixels,
        align: TextAlign,
        width: Option<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.paint_pass(pos, height, align, width, false, window, cx);
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_background(
        &self,
        pos: Point<Pixels>,
        height: Pixels,
        align: TextAlign,
        width: Option<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.paint_pass(pos, height, align, width, true, window, cx);
    }
    #[allow(clippy::too_many_arguments)]
    fn paint_pass(
        &self,
        pos: Point<Pixels>,
        height: Pixels,
        align: TextAlign,
        width: Option<Pixels>,
        background: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let paint = |line: &ShapedLine, pos, align, width, window: &mut Window, cx: &mut App| {
            if background {
                let _ = line.paint_background(pos, height, align, width, window, cx);
            } else {
                let _ = line.paint(pos, height, align, width, window, cx);
            }
        };
        match &self.content {
            Content::Text(line) => paint(line, pos, align, width, window, cx),
            Content::Blank => {}
            Content::Inline(fragments) => {
                let remaining = (width.unwrap_or(self.width) - self.width).max(px(0.));
                let offset = match align {
                    TextAlign::Right => remaining,
                    TextAlign::Center => remaining / 2.,
                    _ => px(0.),
                };
                for f in fragments {
                    if let (true, None, Some(color)) = (background, &f.text, f.background) {
                        window.paint_quad(fill(Bounds::new(pos + point(offset + f.x, px(0.)), size(f.width, height)), color));
                    }
                    if let Some(line) = &f.text {
                        paint(
                            line,
                            pos + point(offset + f.x, px(0.)),
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    }
                }
            }
        }
    }
}
