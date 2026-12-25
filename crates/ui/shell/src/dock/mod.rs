//! 도구 창 도킹(docs/34-docking.md): 포크 `gpui_base::dock`(배치 트리·끌어 놓기·직렬화, 모양 없음) 위에
//! 우리 스킨(`lumi-theme` 토큰)과 셸 명령을 얹는다.
//!
//! - 작업 영역 = 포크 `DockArea` 하나. 가운데 = 문서 영역 패널([`DocumentsPanel`], 탭 줄 없음·끌리지 않음·탭 섞기 거부).
//!   왼·오른·아래 도크 = 앱 도구 패널([`ShellPanel`]). 패널은 끌어서 다른 도크·그룹·분할로 옮길 수 있다.
//! - 셸 명령은 패널 ID 만 가리킨다([`crate::show_tool`], [`crate::register_tool_panel`]). 자리는 사용자 배치가 정한다.
//! - 메뉴 체크·시험은 [`DockSnapshot`](전역 사본)을 읽는다.

pub(crate) mod host;
pub mod panel;
pub(crate) mod persist;
pub(crate) mod skin;

use gpui_kit::App;
use gpui_kit::Global;

pub use gpui_kit::base::dock::DockPlacement;
pub use host::{Edge, LAYOUT_VERSION};
pub use panel::{DOCUMENTS, DocumentsPanel, ShellPanel};
pub(crate) use skin::ResizeDock;

/// 도구 창 탭 문맥 메뉴(레지스트리 팝업 묶음): 숨기기 · …로 옮기기 · 최대화.
pub const TAB_MENU: &str = "dock/tab";

#[cfg(test)]
mod tests;

use crate::layout::ToolSide;

/// 도구 패널 하나의 지금 상태.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolState {
    /// 든 자리(가운데 = 문서 영역 옆·위로 나뉘어 들어간 경우).
    pub placement: DockPlacement,
    /// 그룹에서 그려지는 탭이다(고른 탭, 고른 탭이 숨었으면 첫 보이는 탭).
    pub selected: bool,
    /// 숨김(탭 × · 명령으로 다시 연다).
    pub hidden: bool,
    /// 화면에 보인다: 골라져 있고, 숨기지 않았고, 그 도크가 열려 있다.
    pub shown: bool,
}

/// 배치 사본(작업대가 바뀔 때마다 갱신). 엔터티를 읽지 않아 그리는 중·메뉴 체크에서 안전하다.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DockSnapshot {
    pub(crate) tools: Vec<(String, ToolState)>,
    /// 왼·오른·아래 도크 열림.
    pub(crate) open: [bool; 3],
    /// 왼·오른·아래 도크에 패널이 있다.
    pub(crate) has_panels: [bool; 3],
    pub(crate) locked: bool,
    /// 그룹 하나가 작업 영역 전체(최대화).
    pub(crate) zoomed: bool,
    /// 사람이 읽는 배치 글(`left=[explorer] center=[documents] …`, 시험·로그).
    pub(crate) layout: String,
}

impl Global for DockSnapshot {}

fn side_ix(side: ToolSide) -> usize {
    match side {
        ToolSide::Left => 0,
        ToolSide::Right => 1,
        ToolSide::Bottom => 2,
    }
}

impl DockSnapshot {
    pub fn tool(&self, id: &str) -> Option<ToolState> {
        self.tools.iter().find(|(t, _)| t == id).map(|(_, s)| *s)
    }

    pub fn dock_open(&self, side: ToolSide) -> bool {
        self.open[side_ix(side)]
    }

    pub fn dock_has_panels(&self, side: ToolSide) -> bool {
        self.has_panels[side_ix(side)]
    }

    pub fn locked(&self) -> bool {
        self.locked
    }

    pub fn zoomed(&self) -> bool {
        self.zoomed
    }

    /// 그 도크에서 그려지는 탭(그룹이 여럿이면 배치 순서로 첫 그룹). 도크가 닫혀 있어도 답한다.
    pub fn selected_in(&self, side: ToolSide) -> Option<&str> {
        let p = host::placement(side);
        self.tools.iter().find(|(_, s)| s.placement == p && s.selected && !s.hidden).map(|(t, _)| t.as_str())
    }

    /// 숨긴 패널 ID.
    pub fn hidden(&self) -> Vec<&str> {
        self.tools.iter().filter(|(_, s)| s.hidden).map(|(t, _)| t.as_str()).collect()
    }

    pub fn layout(&self) -> &str {
        &self.layout
    }
}

/// 지금 배치 사본. 주 창을 열기 전이면 빈 사본.
pub fn snapshot(cx: &App) -> DockSnapshot {
    cx.try_global::<DockSnapshot>().cloned().unwrap_or_default()
}

/// 도구 패널 상태(없는 ID 면 `None`).
pub fn tool_state(cx: &App, id: &str) -> Option<ToolState> {
    cx.try_global::<DockSnapshot>().and_then(|s| s.tool(id))
}

/// 패널이 화면에 보이는가(골라져 있고 도크가 열림).
pub fn is_shown(cx: &App, id: &str) -> bool {
    tool_state(cx, id).is_some_and(|s| s.shown)
}
