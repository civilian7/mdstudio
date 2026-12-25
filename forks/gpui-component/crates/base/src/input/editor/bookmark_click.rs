// lumiStudio: 새 파일 (2026-10-29) — 거터 북마크 칸 누르기 = 북마크 켜기/끄기 (SQLStudio, 델파이 TextEditor 명세)
// lumiStudio: 수정함 (2026-11-19) — 칸 판정 높이에 줄 글자 배율(`row_height`)
//! 거터 북마크 칸(가장 왼쪽, [`BOOKMARK_GUTTER_WIDTH`]) 누르기.
//!
//! 명세는 LumiMarkdownEditor 가 쓰는 SC `TextEditor` 의 `DoOnLeftMarginClick`(기본 옵션
//! `bpoToggleBookmarkByClick`)이다:
//! - 왼쪽 단추로 누르면 그 줄로 캐럿을 옮기고(줄 처음, 선택은 접는다 — 델파이가 "거터를 눌러도 캐럿이
//!   안 옮겨지던 문제"로 고친 동작) 그 줄의 북마크를 켜거나 끈다.
//! - 누를 때마다 한 번씩이다(두 번 누르기는 켰다 끈다 — 델파이와 같다). 끌기는 시작하지 않는다.
//! - 수정 키는 처리기가 받는다(SQLStudio: Ctrl/Cmd = 번호 북마크, 델파이의 "Ctrl+클릭 = 자동 번호 북마크").
//!   Alt 는 여러 캐럿·열 블록 몫이라 칸 누르기로 보지 않는다.
//! - 오른쪽 단추·줄 번호·진단 칸·단추 칸·접기 아이콘은 예전 그대로다(이 칸 밖).
//!
//! 처리기를 걸지 않으면 편집기가 직접 [`InputBaseState::toggle_bookmark`]을 부른다. 처리기를 걸면 캐럿을 옮긴 뒤
//! 처리기만 부른다(앱이 자기 명령 경로로 토글하게 — 저장·목록·알림이 한 길).

use std::rc::Rc;

use gpui::{App, Context, Modifiers, MouseButton, MouseDownEvent, Pixels, Point, Window, px};

use super::bookmarks::BOOKMARK_GUTTER_WIDTH;
use super::{EditorMode, InputBaseState, RopeExt as _};
use crate::input::InputModeKind;

/// 거터 북마크 칸을 눌렀을 때. `line`은 0부터.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BookmarkGutterClick {
    pub line: usize,
    pub modifiers: Modifiers,
    pub click_count: usize,
}

/// 거터 북마크 칸 처리기. 편집기가 캐럿을 그 줄 처음으로 옮긴 뒤(편집기 갱신이 끝난 다음에) 불린다.
pub type BookmarkClickHandler = Rc<dyn Fn(&BookmarkGutterClick, &mut Window, &mut App)>;

/// 편집기에 건 처리기(없으면 편집기가 직접 토글).
#[derive(Clone, Default)]
pub(crate) struct BookmarkClick(Option<BookmarkClickHandler>);

impl std::fmt::Debug for BookmarkClick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("BookmarkClick").field(&self.0.is_some()).finish()
    }
}

impl InputBaseState<EditorMode> {
    /// lumiStudio: 거터 북마크 칸 처리기를 건다(빌더). 북마크 거터가 켜져 있을 때만 불린다.
    pub fn on_bookmark_gutter_click(
        mut self,
        handler: impl Fn(&BookmarkGutterClick, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.display_map.bookmarks.click = BookmarkClick(Some(Rc::new(handler)));
        self
    }

    /// lumiStudio: 거터 북마크 칸 처리기를 바꾼다(`None`이면 편집기가 직접 토글).
    pub fn set_bookmark_click_handler(&mut self, handler: Option<BookmarkClickHandler>) {
        self.display_map.bookmarks.click = BookmarkClick(handler);
    }
}

impl<M: InputModeKind> InputBaseState<M> {
    /// lumiStudio: 화면 위치가 거터 북마크 칸 안의 줄이면 그 줄(0부터). 칸이 없거나 줄 밖(렌즈 줄 등)이면 `None`.
    /// (앱 문맥 메뉴가 오른쪽 누르기 자리가 북마크 칸인지 가리는 데도 쓴다.)
    pub fn bookmark_gutter_line_at(&self, position: Point<Pixels>) -> Option<usize> {
        if !self.display_map.bookmarks.gutter() {
            return None;
        }
        let (Some(bounds), Some(layout)) = (self.last_bounds.as_ref(), self.last_layout.as_ref()) else {
            return None;
        };
        if layout.line_number_width <= px(0.) {
            return None;
        }
        // 거터는 가로 스크롤과 무관하게 고정이라 스크롤 전 x(`input_bounds`)로 본다. y 는 스크롤한 `last_bounds`.
        let x = position.x - self.input_bounds.origin.x;
        if x < px(0.) || x >= BOOKMARK_GUTTER_WIDTH {
            return None;
        }
        let y = position.y - bounds.origin.y;
        for (vi, (line, &buffer_line)) in layout.lines.iter().zip(layout.visible_buffer_lines.iter()).enumerate() {
            let top = layout.line_top(vi);
            // lumiStudio (2026-11-19): 행 높이는 줄 글자 배율을 반영(제목 줄 등) — 예전엔 기본 줄 높이라 배율 줄 아래쪽이 비었다
            let bottom = top + line.row_height(layout.line_height) * line.wrapped_lines.len().max(1) as f32;
            if y >= top && y < bottom {
                return Some(buffer_line);
            }
        }
        None
    }

    /// lumiStudio: 그 줄(0부터)의 거터 북마크 칸 가운데(창 좌표). 칸이 없거나 줄이 화면 밖이면 `None`.
    /// 앱 UI 시험이 실제 마우스 사건을 보낼 자리를 얻는 데 쓴다.
    pub fn bookmark_gutter_point(&self, line: usize) -> Option<Point<Pixels>> {
        if !self.display_map.bookmarks.gutter() {
            return None;
        }
        let (bounds, layout) = (self.last_bounds.as_ref()?, self.last_layout.as_ref()?);
        if layout.line_number_width <= px(0.) {
            return None;
        }
        let vi = layout.visible_buffer_lines.iter().position(|&l| l == line)?;
        let y = bounds.origin.y + layout.line_top(vi) + layout.line_height / 2.;
        Some(gpui::point(self.input_bounds.origin.x + BOOKMARK_GUTTER_WIDTH / 2., y))
    }

    /// lumiStudio: 거터 북마크 칸 누르기를 처리했으면 `true`(누르기의 나머지 처리를 건너뛴다).
    pub(super) fn handle_bookmark_gutter_press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if event.button != MouseButton::Left || event.modifiers.alt || !self.is_multi_line() {
            return false;
        }
        let Some(line) = self.bookmark_gutter_line_at(event.position) else {
            return false;
        };
        // 델파이: 그 줄 처음으로 캐럿(선택은 접고, Shift 면 넓힌다).
        let offset = self.text.line_start_offset(line);
        if event.modifiers.shift {
            self.select_to(offset, cx);
        } else {
            self.move_to(offset, None, cx);
        }
        self.focus(window, cx);
        let click = BookmarkGutterClick { line, modifiers: event.modifiers, click_count: event.click_count };
        match self.display_map.bookmarks.click.0.clone() {
            // 앱 명령이 이 편집기를 다시 고칠 수 있으니 지금 갱신이 끝난 뒤에 부른다.
            Some(handler) => window.defer(cx, move |window, cx| handler(&click, window, cx)),
            None => {
                self.display_map.bookmarks.toggle_line(line);
                cx.notify();
            }
        }
        cx.stop_propagation();
        true
    }
}
