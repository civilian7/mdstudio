// lumiStudio: 새 파일 (2026-11-04) — 줄 끝 글(line end text): 줄 마지막 글자 뒤에 흐린 글 한 줄 (MDStudio 블레임 `작성자, 언제 · 제목`)
//! 줄 끝 글.
//!
//! - 앱이 줄마다 글 하나를 둔다([`LineEndText`]: 줄·글·색). 글은 그 줄(소프트 줄 바꿈이면 마지막 행)의 마지막 글자
//!   뒤 [`GAP_SPACES`] 칸 자리에 편집기 글꼴로(조금 작게) 그린다. **문서가 아니다**: 캐럿·선택·복사·찾기·기록은 모른다.
//! - 배치(줄 바꿈 폭·가로 스크롤 길이)에 들어가지 않는다 — 넘치면 글 영역 오른쪽에서 잘린다. 그래서 글이 생기고
//!   사라질 때 원문이 움직이지 않는다.
//! - 줄 끝 글은 편집을 따라간다(북마크와 같은 규칙). 통째로 지운 줄의 글은 사라진다.
//! - 왼쪽 정렬 편집기에서만 그린다.

use std::ops::Range;

use gpui::{App, Context, Hsla, Pixels, Point, SharedString, TextAlign, TextRun, Window, point, px};
use ropey::Rope;

use super::{EditorMode, InputBaseState, LineBookmark, adjust_bookmarks_for_edit};

/// 줄 마지막 글자와 줄 끝 글 사이 공백 칸 수.
pub(crate) const GAP_SPACES: f32 = 3.0;

/// 줄 끝 글 하나. `line`은 0부터. `color`가 `None`이면 편집기 흐린 글자 색.
#[derive(Clone, Debug, PartialEq)]
pub struct LineEndText {
    pub line: usize,
    pub text: SharedString,
    pub color: Option<Hsla>,
}

impl LineEndText {
    pub fn new(line: usize, text: impl Into<SharedString>) -> Self {
        Self { line, text: text.into(), color: None }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// 편집기의 줄 끝 글 모음(줄 순서, 줄마다 하나).
#[derive(Clone, Debug, Default)]
pub(crate) struct LineEndTexts {
    items: Vec<LineEndText>,
}

impl LineEndTexts {
    pub(crate) fn at(&self, line: usize) -> Option<&LineEndText> {
        self.items.binary_search_by_key(&line, |t| t.line).ok().map(|i| &self.items[i])
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub(crate) fn adjust_for_edit(&mut self, old_text: &Rope, range: &Range<usize>, new_text: &str) {
        if self.items.is_empty() {
            return;
        }
        self.items = adjust_line_end_texts_for_edit(&self.items, old_text, range, new_text);
    }
}

/// 줄 순서로 놓고 같은 줄은 처음 것만 남긴다(빈 글은 버린다).
fn normalize(mut items: Vec<LineEndText>) -> Vec<LineEndText> {
    items.retain(|t| !t.text.is_empty());
    items.sort_by_key(|t| t.line);
    items.dedup_by_key(|t| t.line);
    items
}

/// 편집 하나 뒤의 줄 끝 글.
pub(crate) fn adjust_line_end_texts_for_edit(items: &[LineEndText], old_text: &Rope, range: &Range<usize>, new_text: &str) -> Vec<LineEndText> {
    let moved = items
        .iter()
        .filter_map(|t| {
            let moved = adjust_bookmarks_for_edit(&[LineBookmark::new(t.line)], old_text, range, new_text);
            moved.first().map(|b| LineEndText { line: b.line, ..t.clone() })
        })
        .collect();
    normalize(moved)
}

/// 그릴 줄 끝 글 하나(`paint` 가 쓴다): 글 영역 기준 자리 + 모양 잡은 글.
pub(crate) struct LineEndPaint {
    /// 보이는 줄 번호(`LastLayout` 의 `vi`).
    pub(crate) vi: usize,
    /// 줄 위쪽에서 글 자리까지(x = 글 영역 왼쪽부터, y = 마지막 행).
    pub(crate) offset: Point<Pixels>,
    pub(crate) shaped: gpui::ShapedLine,
}

/// 보이는 줄의 줄 끝 글을 모양 잡는다(prepaint). 자리는 글 영역 기준(가로·세로 스크롤 반영 전, 줄 위쪽 y 표 기준).
pub(super) fn layout_line_end_texts<M: super::InputModeKind>(
    state: &InputBaseState<M>,
    last_layout: &super::layout::LastLayout,
    text_size: Pixels,
    window: &mut Window,
) -> Vec<LineEndPaint> {
    let set = &state.display_map.line_end_texts;
    if set.is_empty() || last_layout.text_align != TextAlign::Left {
        return Vec::new();
    }
    let style = window.text_style();
    let font = style.font();
    let size = text_size * 0.92;
    let gap = last_layout.space_width * GAP_SPACES;
    let mut out = Vec::new();
    for (vi, (line, &buffer_line)) in last_layout.lines.iter().zip(last_layout.visible_buffer_lines.iter()).enumerate() {
        let Some(t) = set.at(buffer_line) else { continue };
        let rows = line.wrapped_lines.len().max(1);
        let last = line.wrapped_lines.last();
        let indent = if rows > 1 { line.wrap_indent } else { px(0.) };
        let x = indent + last.map_or(px(0.), |l| l.width) + gap;
        let y = last_layout.line_height * (rows - 1);
        let color = t.color.unwrap_or(state.editor_style.muted_foreground);
        let run = TextRun { len: t.text.len(), font: font.clone(), color, background_color: None, underline: None, strikethrough: None };
        let shaped = window.text_system().shape_line(t.text.clone(), size, &[run], None);
        out.push(LineEndPaint { vi, offset: point(x, y), shaped });
    }
    out
}

/// 줄 끝 글을 그린다. `text_origin` = 글 영역 원점(가로 스크롤 반영, 세로는 편집기 원점), `top_of(vi)` = 그 줄 위쪽 y
/// (렌즈 줄·블록 빈 칸·캐럿 줄 뒤 유령 줄을 셈한 값 — 글을 그릴 때와 같은 것).
pub(crate) fn paint_line_end_texts(
    items: &[LineEndPaint],
    text_origin: Point<Pixels>,
    top_of: impl Fn(usize) -> Pixels,
    line_height: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    for p in items {
        let at = text_origin + point(p.offset.x, top_of(p.vi) + p.offset.y);
        let _ = p.shaped.paint(at, line_height, TextAlign::Left, None, window, cx);
    }
}

impl InputBaseState<EditorMode> {
    /// lumiStudio: 줄 끝 글을 바꾼다(줄 순서로, 같은 줄은 처음 것만).
    pub fn set_line_end_texts(&mut self, items: Vec<LineEndText>, cx: &mut Context<Self>) {
        let items = normalize(items);
        if items != self.display_map.line_end_texts.items {
            self.display_map.line_end_texts.items = items;
            cx.notify();
        }
    }

    /// lumiStudio: 지금 줄 끝 글(편집을 따라 옮겨진 줄).
    pub fn line_end_texts(&self) -> &[LineEndText] {
        &self.display_map.line_end_texts.items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_end_texts_follow_edits() {
        let text = Rope::from("a\nb\nc\n");
        let items = normalize(vec![LineEndText::new(2, "c-blame"), LineEndText::new(0, "a-blame"), LineEndText::new(0, "dup"), LineEndText::new(1, "")]);
        assert_eq!(items.iter().map(|t| (t.line, t.text.as_ref())).collect::<Vec<_>>(), [(0, "a-blame"), (2, "c-blame")]);
        let out = adjust_line_end_texts_for_edit(&items, &text, &(0..0), "x\n");
        assert_eq!(out.iter().map(|t| t.line).collect::<Vec<_>>(), [1, 3]);
        // 첫 줄을 통째로 지우면 그 글은 사라진다
        let out = adjust_line_end_texts_for_edit(&items, &text, &(0..2), "");
        assert_eq!(out.iter().map(|t| (t.line, t.text.as_ref())).collect::<Vec<_>>(), [(1, "c-blame")]);
    }
}
