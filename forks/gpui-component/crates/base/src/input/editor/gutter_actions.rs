// lumiStudio: 새 파일 (2026-10-24) — 거터 줄 단추(gutter actions): 앱이 고른 줄의 거터 칸에 아이콘 단추 (SQLStudio GROUP BY 차트)
// lumiStudio: 수정함 (2026-11-06) — 색 막대 겹침 모드(`bars`, gutter_bars.rs): 걸면 단추 칸 너비 0
//! 거터 줄 단추.
//!
//! - 앱이 줄마다 아이콘 단추를 둔다([`GutterAction`]: 줄·아이콘 자산 경로·앱 표지). 단추는 거터의 **단추 칸**
//!   ([`GUTTER_ACTION_WIDTH`], 북마크·진단 칸 오른쪽, 줄 번호 앞)에 그린다. 칸은 처리기를 걸었을 때만 생긴다
//!   ([`InputBaseState::set_gutter_action_handler`]) — 단추가 생기고 사라질 때 글이 옆으로 움직이지 않게.
//! - 누르면 처리기가 그 단추로 불린다(편집기는 캐럿을 옮기지 않는다). 툴팁은 앱이 만든다(선택).
//! - 단추는 편집을 따라간다(북마크와 같은 규칙, [`crate::input::adjust_bookmarks_for_edit`]). 앱이 다시 계산해
//!   [`InputBaseState::set_gutter_actions`]로 바꿀 때까지 줄이 맞게 남는다.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, AnyView, App, Context, Hsla, InteractiveElement as _, IntoElement as _, MouseButton, ParentElement as _, Pixels,
    SharedString, StatefulInteractiveElement as _, Styled as _, TransformationMatrix, Window, canvas, div, point, px, size,
};
use ropey::Rope;

use super::{EditorMode, InputBaseState, LineBookmark, adjust_bookmarks_for_edit};

/// 거터 단추 칸 너비.
pub(crate) const GUTTER_ACTION_WIDTH: Pixels = px(16.);
/// 단추 아이콘 크기.
pub(crate) const GUTTER_ACTION_ICON: Pixels = px(12.);

/// 거터 단추 하나. `line`은 0부터, `icon`은 자산 경로(예: `icons/chart-column.svg`), `tag`는 앱 몫.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GutterAction {
    pub line: usize,
    pub icon: SharedString,
    pub tag: u64,
}

/// 단추를 눌렀을 때.
pub type GutterActionHandler = Rc<dyn Fn(&GutterAction, &mut Window, &mut App)>;
/// 단추 툴팁(앱 테마로 만든 뷰).
pub type GutterActionTooltip = Rc<dyn Fn(&GutterAction, &mut Window, &mut App) -> AnyView>;

/// 편집기의 거터 단추 모음.
#[derive(Clone, Default)]
pub(crate) struct GutterActions {
    items: Vec<GutterAction>,
    handler: Option<GutterActionHandler>,
    tooltip: Option<GutterActionTooltip>,
    color: Option<Hsla>,
    /// 색 막대 겹침 모드(gutter_bars.rs). 걸면 칸을 잡지 않는다.
    pub(crate) bars: Option<super::gutter_bars::GutterBarStyle>,
}

impl std::fmt::Debug for GutterActions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GutterActions").field("items", &self.items).field("enabled", &self.handler.is_some()).finish()
    }
}

impl GutterActions {
    /// 칸이 있는가(처리기를 걸었다).
    pub(crate) fn enabled(&self) -> bool {
        self.handler.is_some()
    }

    pub(crate) fn items(&self) -> &[GutterAction] {
        &self.items
    }

    pub(crate) fn handler(&self) -> Option<GutterActionHandler> {
        self.handler.clone()
    }

    pub(crate) fn tooltip(&self) -> Option<GutterActionTooltip> {
        self.tooltip.clone()
    }

    pub(crate) fn color(&self) -> Option<Hsla> {
        self.color
    }

    /// 편집 하나를 반영한다(북마크와 같은 규칙: 위는 그대로, 아래는 밀고, 통째로 지운 줄의 단추는 사라진다).
    pub(crate) fn adjust_for_edit(&mut self, old_text: &Rope, range: &Range<usize>, new_text: &str) {
        if self.items.is_empty() {
            return;
        }
        self.items = adjust_gutter_actions_for_edit(&self.items, old_text, range, new_text);
    }
}

/// 편집 하나 뒤의 거터 단추(단추마다 [`adjust_bookmarks_for_edit`]로 줄을 옮긴다, 줄 순서 유지).
pub fn adjust_gutter_actions_for_edit(items: &[GutterAction], old_text: &Rope, range: &Range<usize>, new_text: &str) -> Vec<GutterAction> {
    let mut out: Vec<GutterAction> = items
        .iter()
        .filter_map(|a| {
            let moved = adjust_bookmarks_for_edit(&[LineBookmark::new(a.line)], old_text, range, new_text);
            moved.first().map(|b| GutterAction { line: b.line, ..a.clone() })
        })
        .collect();
    out.sort_by_key(|a| a.line);
    out
}

/// 거터에 더할 단추 칸 너비: 처리기가 있으면 [`GUTTER_ACTION_WIDTH`], 아니면 0. 색 막대 겹침 모드면 늘 0.
pub(crate) fn gutter_action_width(actions: &GutterActions) -> Pixels {
    if actions.enabled() && actions.bars.is_none() { GUTTER_ACTION_WIDTH } else { px(0.) }
}

/// 보이는 줄의 단추 요소를 만들어 prepaint 한다(접기 아이콘과 같은 방식, `element.rs`가 paint 한다).
/// `x` = 단추 칸 왼쪽, `top` = 줄 위치의 기준 y, `rows` = (버퍼 줄, 기준에서의 y) 줄 순서.
#[allow(clippy::too_many_arguments)]
pub(crate) fn layout_gutter_actions(
    actions: &GutterActions,
    x: Pixels,
    top: Pixels,
    rows: &[(usize, Pixels)],
    line_height: Pixels,
    color: Hsla,
    hover_bg: Hsla,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let Some(handler) = actions.handler() else { return Vec::new() };
    let tooltip = actions.tooltip();
    let mut out = Vec::new();
    for (ix, a) in actions.items().iter().enumerate() {
        let Ok(i) = rows.binary_search_by_key(&a.line, |r| r.0) else { continue };
        let origin = point(x, top + rows[i].1);
        let icon = a.icon.clone();
        let (action, handler) = (a.clone(), handler.clone());
        let line = a.line;
        let mut el = div()
            .id(("lumi-gutter-action", ix))
            .debug_selector(move || format!("lumi-gutter-action-{line}"))
            .w(GUTTER_ACTION_WIDTH)
            .h(line_height)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .rounded(px(2.))
            .hover(move |s| s.bg(hover_bg))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        let _ = window.paint_svg(bounds, icon.clone(), None, TransformationMatrix::default(), color, cx);
                    },
                )
                .size(GUTTER_ACTION_ICON),
            )
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                handler(&action, window, cx);
            });
        if let Some(tip) = tooltip.clone() {
            let action = a.clone();
            el = el.tooltip(move |window, cx| tip(&action, window, cx));
        }
        let mut el = el.into_any_element();
        el.prepaint_as_root(origin, size(GUTTER_ACTION_WIDTH, line_height).into(), window, cx);
        out.push(el);
    }
    out
}

impl InputBaseState<EditorMode> {
    /// lumiStudio: 거터 단추를 바꾼다(줄 순서로 놓는다). 처리기가 없으면 그리지 않는다.
    pub fn set_gutter_actions(&mut self, mut items: Vec<GutterAction>, cx: &mut Context<Self>) {
        items.sort_by_key(|a| a.line);
        if items != self.display_map.gutter_actions.items {
            self.display_map.gutter_actions.items = items;
            cx.notify();
        }
    }

    /// lumiStudio: 지금 거터 단추(편집을 따라 옮겨진 줄).
    pub fn gutter_actions(&self) -> &[GutterAction] {
        self.display_map.gutter_actions.items()
    }

    /// lumiStudio: 거터 단추 칸을 켜고(처리기 `Some`) 끈다(`None`, 단추도 비운다). 툴팁은 선택.
    pub fn set_gutter_action_handler(
        &mut self,
        handler: Option<GutterActionHandler>,
        tooltip: Option<GutterActionTooltip>,
        cx: &mut Context<Self>,
    ) {
        let g = &mut self.display_map.gutter_actions;
        if handler.is_none() {
            g.items.clear();
        }
        g.handler = handler;
        g.tooltip = tooltip;
        cx.notify();
    }

    /// lumiStudio: 거터 단추 칸이 켜져 있는가.
    pub fn gutter_actions_enabled(&self) -> bool {
        self.display_map.gutter_actions.enabled()
    }

    /// lumiStudio: 단추 아이콘 색(`None`이면 편집기 흐린 글자 색).
    pub fn set_gutter_action_color(&mut self, color: Option<Hsla>, cx: &mut Context<Self>) {
        self.display_map.gutter_actions.color = color;
        cx.notify();
    }

    /// lumiStudio: `line` 줄의 거터 단추를 누른 것처럼 처리기를 부른다(시험·키보드). 단추가 없으면 거짓.
    pub fn trigger_gutter_action(&self, line: usize, window: &mut Window, cx: &mut App) -> bool {
        let g = &self.display_map.gutter_actions;
        match (g.items.iter().find(|a| a.line == line), g.handler.clone()) {
            (Some(a), Some(h)) => {
                let a = a.clone();
                window.defer(cx, move |window, cx| h(&a, window, cx));
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(line: usize) -> GutterAction {
        GutterAction { line, icon: "icons/chart-column.svg".into(), tag: line as u64 }
    }

    #[test]
    fn gutter_actions_follow_edits() {
        let text = Rope::from("select 1;\nselect a from t\ngroup by a;\n\nselect b from u group by b;\n");
        let items = vec![act(1), act(4)];
        // 첫 줄 앞에 줄 둘을 넣으면 둘 다 두 줄 밀린다(표지는 그대로)
        let out = adjust_gutter_actions_for_edit(&items, &text, &(0..0), "-- a\n-- b\n");
        assert_eq!(out.iter().map(|a| (a.line, a.tag)).collect::<Vec<_>>(), [(3, 1), (6, 4)]);
        // 줄 안 편집은 그 줄에 남는다
        let at = "select 1;\nselect ".len();
        let out = adjust_gutter_actions_for_edit(&items, &text, &(at..at), "x, ");
        assert_eq!(out.iter().map(|a| a.line).collect::<Vec<_>>(), [1, 4]);
        // 1~2 줄을 통째로 지우면 그 단추는 사라지고 아래는 올라온다
        let s = "select 1;\n".len();
        let e = "select 1;\nselect a from t\ngroup by a;\n".len();
        let out = adjust_gutter_actions_for_edit(&items, &text, &(s..e), "");
        assert_eq!(out.iter().map(|a| (a.line, a.tag)).collect::<Vec<_>>(), [(2, 4)]);
    }
}
