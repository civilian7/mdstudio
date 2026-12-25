// lumiStudio: 새 파일 (2026-11-06) — 편집기 화면 영역 판정(거터 칸·본문·미니맵·스크롤바)과 스크롤만 하는 이동(MDStudio 문맥 메뉴)
// lumiStudio: 수정함 (2026-11-08) — 화면 위치의 버퍼 줄 `text_line_at`(MDStudio 실시간 미리보기 코드 블록 단추)
//! 편집기 위 화면 좌표가 어느 영역인지 알려 준다([`InputBaseState::region_at`]).
//!
//! 앱이 오른쪽 누르기 문맥 메뉴를 영역마다 다르게 채울 때 쓴다(거터 · 본문 · 미니맵 · 스크롤바). 판정은 **마지막으로 그린
//! 뒤의 배치 값**(`last_bounds`·`last_layout`·`input_bounds`·스크롤바 스냅숏·미니맵 띠)만 읽는다 — 그리기 중에 부르지
//! 않아도 되고 편집기를 빌리지 않는다. 그리기 전이면 [`EditorRegion::Outside`].
//!
//! 거터 칸(왼쪽부터, `element.rs` `layout_line_numbers`와 같은 차례): 북마크 칸 → 진단 칸 → 거터 단추 칸(변경 표식 등)
//! → 줄 번호 → 접기 칸 → 오른쪽 여백. 세로 스크롤바는 편집기 오른쪽 끝(미니맵이 있으면 미니맵 오른쪽), 가로 스크롤바는
//! 아래 끝(줄 바꿈이 꺼지고 글이 넓을 때만)이다. 스크롤바는 내용이 넘칠 때만 영역으로 본다.
//!
//! 함께: 캐럿·선택을 옮기지 않고 스크롤만 하는 [`InputBaseState::scroll_here`](미니맵·스크롤바의 그 자리로)와
//! [`InputBaseState::scroll_jump`](맨 위·맨 아래·한 쪽·맨 왼쪽·맨 오른쪽).

use gpui::{Bounds, Context, Pixels, Point, point, px};

use super::bookmarks::BOOKMARK_GUTTER_WIDTH;
use super::element::{fold_hitbox_width, line_number_margin};
use super::{InputBaseState, InputModeKind};

/// 거터 안의 칸.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GutterPart {
    /// 가장 왼쪽 북마크 칸.
    Bookmark,
    /// 진단 심각도 칸.
    Diagnostic,
    /// 거터 줄 단추 칸(앱의 변경 표식 등, `gutter_actions.rs`).
    Action,
    /// 줄 번호.
    LineNumber,
    /// 접기 아이콘 칸.
    Fold,
    /// 그 밖(줄 번호 오른쪽 여백·왼쪽 안쪽 여백).
    Margin,
}

/// 스크롤바 방향.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollbarAxis {
    Vertical,
    Horizontal,
}

/// 편집기 위 화면 영역.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorRegion {
    /// 거터. `line`은 그 높이의 버퍼 줄(0부터, 줄 밖·렌즈 줄이면 `None`).
    Gutter { line: Option<usize>, part: GutterPart },
    /// 글 영역.
    Text,
    /// 미니맵 띠.
    Minimap,
    /// 스크롤바.
    Scrollbar(ScrollbarAxis),
    /// 편집기 밖(또는 아직 그리지 않았다).
    Outside,
}

/// 스크롤만 하는 이동([`InputBaseState::scroll_jump`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollJump {
    Top,
    Bottom,
    PageUp,
    PageDown,
    Left,
    Right,
}

impl<M: InputModeKind> InputBaseState<M> {
    /// lumiStudio: 화면 위치(창 좌표)가 편집기의 어느 영역인지. 마지막으로 그린 배치로 판정한다.
    pub fn region_at(&self, position: Point<Pixels>) -> EditorRegion {
        let (Some(bounds), Some(layout)) = (self.last_bounds.as_ref(), self.last_layout.as_ref()) else {
            return EditorRegion::Outside;
        };
        let input = self.input_bounds;
        let pad = self.editor_paddings;
        let whole = Bounds::from_corners(
            point(input.left() - pad.left, input.top() - pad.top),
            point(input.right() + pad.right + self.minimap_reserved_width(), input.bottom() + pad.bottom),
        );
        if !whole.contains(&position) {
            return EditorRegion::Outside;
        }
        if let Some(axis) = self.scrollbar_axis_at(position) {
            return EditorRegion::Scrollbar(axis);
        }
        if self.minimap_stats().is_some_and(|s| s.band.contains(&position)) {
            return EditorRegion::Minimap;
        }
        let gutter_w = layout.line_number_width;
        let x = position.x - input.left();
        if gutter_w > px(0.) && x < gutter_w {
            let line = self.region_line_at_y(position.y - bounds.origin.y);
            return EditorRegion::Gutter { line, part: self.gutter_part_at(x, gutter_w) };
        }
        // 글 영역(안쪽 여백·미니맵 오른쪽 스크롤바 칸 바깥 자리도 글 영역으로 본다)
        EditorRegion::Text
    }

    /// 거터 칸(거터 왼쪽 끝부터 `x`).
    fn gutter_part_at(&self, x: Pixels, gutter_w: Pixels) -> GutterPart {
        if x < px(0.) {
            return GutterPart::Margin;
        }
        let mut edge = px(0.);
        if self.display_map.bookmarks.gutter() {
            edge += BOOKMARK_GUTTER_WIDTH;
            if x < edge {
                return GutterPart::Bookmark;
            }
        }
        let diag = crate::input::diagnostic_marks::diagnostic_gutter_width(self.mode.diagnostics());
        edge += diag;
        if diag > px(0.) && x < edge {
            return GutterPart::Diagnostic;
        }
        let actions = crate::input::gutter_actions::gutter_action_width(&self.display_map.gutter_actions);
        edge += actions;
        if actions > px(0.) && x < edge {
            return GutterPart::Action;
        }
        let margin = line_number_margin(self.compact_gutter);
        let fold = if self.mode.is_folding() { fold_hitbox_width(self.compact_gutter) } else { px(0.) };
        let fold_start = gutter_w - margin - fold;
        if x < fold_start {
            return if self.mode.line_number() { GutterPart::LineNumber } else { GutterPart::Margin };
        }
        if fold > px(0.) && x < fold_start + fold {
            return GutterPart::Fold;
        }
        GutterPart::Margin
    }

    /// 스크롤한 글 위쪽부터 `y`의 버퍼 줄(렌즈 줄·블록 칸·끝 줄 아래면 `None`).
    fn region_line_at_y(&self, y: Pixels) -> Option<usize> {
        let layout = self.last_layout.as_ref()?;
        for (vi, (line, &buffer_line)) in layout.lines.iter().zip(layout.visible_buffer_lines.iter()).enumerate() {
            let top = layout.line_top(vi);
            let bottom = top + layout.row_height_of(vi) * line.wrapped_lines.len().max(1) as f32;
            if y >= top && y < bottom {
                return Some(buffer_line);
            }
        }
        None
    }

    /// 그 자리의 스크롤바(마지막 프레임 스냅숏, 내용이 넘치는 방향만).
    fn scrollbar_axis_at(&self, position: Point<Pixels>) -> Option<ScrollbarAxis> {
        if !self.shows_scrollbar() {
            return None;
        }
        let (bar, scroll_size, soft_wrap) = self.editor_scrollbar_snapshot.get()?.bar_geometry();
        if !bar.contains(&position) {
            return None;
        }
        let w = crate::Scrollbar::width();
        let tall = scroll_size.height > bar.size.height + px(0.5);
        let wide = !soft_wrap && scroll_size.width > bar.size.width + px(0.5);
        if tall && position.x >= bar.right() - w {
            return Some(ScrollbarAxis::Vertical);
        }
        if wide && position.y >= bar.bottom() - w {
            return Some(ScrollbarAxis::Horizontal);
        }
        None
    }

    /// lumiStudio: 미니맵·스크롤바의 그 자리로 스크롤한다(캐럿·선택은 그대로). 미니맵은 그 행이 가운데로, 스크롤바는
    /// 막대 가운데가 그 자리로 온다. 영역이 아니면 `false`.
    pub fn scroll_here(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let offset = self.scroll_handle.offset();
        let target = match self.region_at(position) {
            EditorRegion::Minimap => {
                let Some(geom) = self.minimap_geometry(-offset.y) else {
                    return false;
                };
                point(offset.x, -geom.scroll_to_center(position.y))
            }
            EditorRegion::Scrollbar(axis) => {
                let Some(snapshot) = self.editor_scrollbar_snapshot.get() else {
                    return false;
                };
                let (bar, content, _) = snapshot.bar_geometry();
                match axis {
                    ScrollbarAxis::Vertical => {
                        let view = bar.size.height;
                        let ratio = ((position.y - bar.top()) / view).clamp(0., 1.);
                        point(offset.x, -(content.height * ratio - view / 2.))
                    }
                    ScrollbarAxis::Horizontal => {
                        let view = bar.size.width;
                        let ratio = ((position.x - bar.left()) / view).clamp(0., 1.);
                        point(-(content.width * ratio - view / 2.), offset.y)
                    }
                }
            }
            _ => return false,
        };
        self.update_scroll_offset(Some(target), cx);
        true
    }

    /// lumiStudio: 스크롤만 한다(캐럿·선택은 그대로). 한 쪽 = 보이는 높이에서 한 줄 뺀 만큼.
    pub fn scroll_jump(&mut self, jump: ScrollJump, cx: &mut Context<Self>) {
        let offset = self.scroll_handle.offset();
        let view = self.input_bounds.size.height;
        let line = self.last_layout.as_ref().map_or(px(20.), |l| l.line_height);
        let page = (view - line).max(line);
        let far = px(1.0e7);
        let target = match jump {
            ScrollJump::Top => point(offset.x, px(0.)),
            ScrollJump::Bottom => point(offset.x, -far),
            ScrollJump::PageUp => point(offset.x, offset.y + page),
            ScrollJump::PageDown => point(offset.x, offset.y - page),
            ScrollJump::Left => point(px(0.), offset.y),
            ScrollJump::Right => point(-far, offset.y),
        };
        self.update_scroll_offset(Some(target), cx);
    }

    /// lumiStudio: 시험·앱 UI 시험용 — 영역 안의 대표 자리(창 좌표). 그 영역이 없으면 `None`.
    /// 거터 칸은 `line` 줄 가운데, 스크롤바·미니맵은 띠 가운데, 글은 첫 보이는 줄 가운데.
    pub fn region_point(&self, region: EditorRegion) -> Option<Point<Pixels>> {
        let bounds = self.last_bounds.as_ref()?;
        let layout = self.last_layout.as_ref()?;
        let input = self.input_bounds;
        let row_mid = |line: usize| -> Option<Pixels> {
            let vi = layout.visible_buffer_lines.iter().position(|&l| l == line)?;
            Some(bounds.origin.y + layout.line_top(vi) + layout.row_height_of(vi) / 2.)
        };
        let found = match region {
            EditorRegion::Gutter { line, part } => {
                let y = row_mid(line?)?;
                let w = layout.line_number_width;
                // 거터를 1px 걸음으로 훑어 그 칸의 가운데를 찾는다(칸 너비는 앞 칸 설정에 따라 다르다)
                let mut xs = Vec::new();
                let mut x = px(0.5);
                while x < w {
                    if self.gutter_part_at(x, w) == part {
                        xs.push(x);
                    }
                    x += px(1.);
                }
                let mid = *xs.get(xs.len() / 2)?;
                point(input.left() + mid, y)
            }
            EditorRegion::Text => {
                let y = row_mid(*layout.visible_buffer_lines.first()?)?;
                point(input.left() + layout.line_number_width + px(20.), y)
            }
            EditorRegion::Minimap => self.minimap_stats()?.band.center(),
            EditorRegion::Scrollbar(axis) => {
                let (bar, _, _) = self.editor_scrollbar_snapshot.get()?.bar_geometry();
                let w = crate::Scrollbar::width();
                match axis {
                    ScrollbarAxis::Vertical => point(bar.right() - w / 2., bar.top() + bar.size.height / 3.),
                    ScrollbarAxis::Horizontal => point(bar.left() + bar.size.width / 3., bar.bottom() - w / 2.),
                }
            }
            EditorRegion::Outside => return None,
        };
        (self.region_at(found) == region).then_some(found)
    }

    /// lumiStudio(2026-11-08): 화면 위치(창 좌표)가 글 영역·거터 안이면 그 높이의 버퍼 줄(0부터). 덮개 블록이 덮은 줄도 그 줄이다.
    /// 렌즈 줄·블록 빈 칸·끝 줄 아래·스크롤바·미니맵·편집기 밖이면 `None`. 앱이 마우스가 어느 블록(코드 블록 등) 위인지 가릴 때 쓴다.
    pub fn text_line_at(&self, position: Point<Pixels>) -> Option<usize> {
        match self.region_at(position) {
            EditorRegion::Text | EditorRegion::Gutter { .. } => {
                let bounds = self.last_bounds.as_ref()?;
                self.region_line_at_y(position.y - bounds.origin.y)
            }
            _ => None,
        }
    }
}

impl<M: InputModeKind> InputBaseState<M> {
    /// lumiStudio: 켜면 앱이 거터·미니맵·스크롤바의 문맥 메뉴를 맡는다 — 거기서 오른쪽 누르기는 캐럿·선택을 옮기지 않고
    /// 편집기 자체 메뉴도 띄우지 않는다(앱이 [`Self::region_at`]으로 메뉴를 고른다). 기본 꺼짐(예전처럼 누른 자리로 캐럿).
    /// 글 영역의 오른쪽 누르기는 늘 예전 그대로다.
    pub fn set_region_context_menus(&mut self, on: bool) {
        self.region_context_menus = on;
    }

    /// 오른쪽 누르기를 앱이 맡는 자리인지(켜져 있고 글 영역·바깥이 아닐 때).
    pub(super) fn app_owns_context_click(&self, position: Point<Pixels>) -> bool {
        self.region_context_menus && !matches!(self.region_at(position), EditorRegion::Text | EditorRegion::Outside)
    }
}
