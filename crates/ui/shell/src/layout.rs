//! 도구 창 배치 모델(툴킷 독립). 좌·우·아래 도구 창의 보임 여부와 크기.
//!
//! 가운데(편집 탭 영역)는 남는 공간을 모두 쓴다. 크기는 논리 픽셀이다.
//!
//! 2026-10-25 도킹(docs/34) 뒤 실제 배치는 `layout.json`([`crate::dock`])이 갖는다. 이 설정 절 `[layout]`은
//! `toolbar`만 계속 쓰고, 나머지(보임·크기·고른 탭·닫은 탭)는 `layout.json`이 없을 때 첫 실행 이주에만 읽는다.

use serde::{Deserialize, Serialize};

/// 도구 창 위치.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolSide {
    Left,
    Right,
    Bottom,
}

impl ToolSide {
    pub const ALL: [ToolSide; 3] = [ToolSide::Left, ToolSide::Right, ToolSide::Bottom];

    /// 설정 파일 열쇠.
    pub fn key(self) -> &'static str {
        match self {
            ToolSide::Left => "left",
            ToolSide::Right => "right",
            ToolSide::Bottom => "bottom",
        }
    }
}

/// 도구 창 한 자리.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolSlot {
    pub visible: bool,
    /// 너비(좌·우) 또는 높이(아래), 논리 픽셀.
    pub size: f32,
}

impl Default for ToolSlot {
    fn default() -> Self {
        Self {
            visible: true,
            size: 280.0,
        }
    }
}

/// 도구 창 최소 크기.
pub const MIN_TOOL_SIZE: f32 = 120.0;
/// 가운데 영역에 남겨 둘 최소 크기.
pub const MIN_CENTER_SIZE: f32 = 240.0;

/// 좌·우·아래 도구 창 배치.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutPrefs {
    pub left: ToolSlot,
    pub right: ToolSlot,
    pub bottom: ToolSlot,
    /// 탭이 여러 개인 도구 창에서 고른 탭 ID(자리 이름 `left`/`right`/`bottom` → 탭 ID).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub tabs: std::collections::BTreeMap<String, String>,
    /// 닫은 탭 ID(자리 이름 → 탭 ID 들, 닫을 수 있는 탭만). 그 탭을 여는 명령([`LayoutPrefs::show_tab`])이 다시 연다.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub closed: std::collections::BTreeMap<String, Vec<String>>,
    /// 주 도구 모음(제목 표시줄 아래) 보임. `None` = 사용자가 고른 적 없음 → 앱 기본([`crate::set_toolbar_default`],
    /// SQLStudio·eGovStudio 보임, MDStudio 숨김 2026-11-06). 예전 설정 파일에 적힌 `toolbar = true/false`는 그대로 따른다.
    /// 읽을 때는 [`crate::toolbar_shown`]을 쓴다.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toolbar: Option<bool>,
    /// 창 왼·오른 가장자리 도구 창 띠(패널 아이콘, docs/34 Q2) 보임.
    pub strips: bool,
    /// 창 맨 아래 상태 표시줄 보임(`보기 > 상태 표시줄`). 기본 **보임**(2026-10-30 안 A로 한때 숨김이 기본이었으나 작업 공간 이득보다
    /// 불편이 커서 2026-11-02 되돌렸다, docs/24 '상태 표시줄 숨김(안 A)'). 끄는 기능과 머리 줄 칩은 그대로 둔다.
    pub statusbar: bool,
}

impl Default for LayoutPrefs {
    /// DataGrip 기본과 비슷하게: 왼쪽 탐색기와 아래 창은 보이고, 오른쪽(AI)은 접혀 있다.
    fn default() -> Self {
        Self {
            left: ToolSlot {
                visible: true,
                size: 280.0,
            },
            right: ToolSlot {
                visible: false,
                size: 340.0,
            },
            bottom: ToolSlot {
                visible: true,
                size: 220.0,
            },
            tabs: Default::default(),
            closed: Default::default(),
            toolbar: None,
            strips: true,
            statusbar: true,
        }
    }
}

impl LayoutPrefs {
    pub fn slot(&self, side: ToolSide) -> &ToolSlot {
        match side {
            ToolSide::Left => &self.left,
            ToolSide::Right => &self.right,
            ToolSide::Bottom => &self.bottom,
        }
    }

    pub fn slot_mut(&mut self, side: ToolSide) -> &mut ToolSlot {
        match side {
            ToolSide::Left => &mut self.left,
            ToolSide::Right => &mut self.right,
            ToolSide::Bottom => &mut self.bottom,
        }
    }

    /// 도구 창 배치(보임·크기·고른 탭·닫은 탭)가 같은가. 도구 모음·띠·상태 표시줄은 보지 않는다.
    /// 옛 `[layout]` 값이 셸 기본 그대로인지(= 사용자가 고친 배치가 아닌지) 가리는 데 쓴다([`crate::set_layout_default`]).
    pub fn same_placement(&self, other: &LayoutPrefs) -> bool {
        self.left == other.left
            && self.right == other.right
            && self.bottom == other.bottom
            && self.tabs == other.tabs
            && self.closed == other.closed
    }

    /// 고른 탭 ID(탭 도구 창).
    pub fn tab(&self, side: ToolSide) -> Option<&str> {
        self.tabs.get(side.key()).map(String::as_str)
    }

    /// 탭 열기·닫기(탭 명령): 그 탭이 이미 보이면 도구 창을 숨기고, 아니면 보이고 그 탭을 고른다.
    /// 지금 보이는지 돌려준다.
    pub fn toggle_tab(&mut self, side: ToolSide, tab: &str) -> bool {
        let showing = self.slot(side).visible && self.tab(side) == Some(tab);
        if showing {
            self.slot_mut(side).visible = false;
            false
        } else {
            self.show_tab(side, tab);
            true
        }
    }

    /// 도구 창을 보이고 그 탭을 고른다(닫은 탭이면 다시 연다).
    pub fn show_tab(&mut self, side: ToolSide, tab: &str) {
        self.slot_mut(side).visible = true;
        self.tabs.insert(side.key().to_string(), tab.to_string());
        if let Some(list) = self.closed.get_mut(side.key()) {
            list.retain(|t| t != tab);
            if list.is_empty() {
                self.closed.remove(side.key());
            }
        }
    }

    /// 닫은 탭인가.
    pub fn is_tab_closed(&self, side: ToolSide, tab: &str) -> bool {
        self.closed.get(side.key()).is_some_and(|l| l.iter().any(|t| t == tab))
    }

    /// 지금 보이는(고른) 탭: 고른 탭이 열려 있으면 그것, 아니면 `all` 순서에서 처음 열린 탭.
    pub fn current_tab<'a>(&self, side: ToolSide, all: &[&'a str]) -> Option<&'a str> {
        let open = |t: &&str| !self.is_tab_closed(side, t);
        all.iter().copied().find(|t| Some(*t) == self.tab(side) && open(t)).or_else(|| all.iter().copied().find(open))
    }

    /// 탭 닫기(×). `all`은 그 도구 창의 탭 ID(탭 순서). 지금 탭을 닫으면 오른쪽(없으면 왼쪽) 열린 탭을 고른다.
    /// 마지막 열린 탭이면 탭 명령으로 숨길 때처럼 **도구 창을 숨기고** 닫은 표시는 지운다(다시 보이면 모든 탭이 있다).
    /// 도구 창이 아직 보이는지 돌려준다.
    pub fn close_tab(&mut self, side: ToolSide, tab: &str, all: &[&str]) -> bool {
        let open: Vec<&str> = all.iter().copied().filter(|t| *t != tab && !self.is_tab_closed(side, t)).collect();
        if open.is_empty() {
            self.slot_mut(side).visible = false;
            self.closed.remove(side.key());
            return false;
        }
        if self.current_tab(side, all) == Some(tab) {
            let at = all.iter().position(|t| *t == tab).unwrap_or(0);
            let next = all[at + 1..]
                .iter()
                .chain(all[..at].iter().rev())
                .copied()
                .find(|t| open.contains(t))
                .unwrap_or(open[0]);
            self.tabs.insert(side.key().to_string(), next.to_string());
        }
        let list = self.closed.entry(side.key().to_string()).or_default();
        if !list.iter().any(|t| t == tab) {
            list.push(tab.to_string());
        }
        true
    }

    /// 보임 여부를 뒤집고 새 값을 돌려준다.
    pub fn toggle(&mut self, side: ToolSide) -> bool {
        let slot = self.slot_mut(side);
        slot.visible = !slot.visible;
        slot.visible
    }

    /// 끌어서 정한 크기를 넣는다. `container`는 그 축의 작업 영역 크기다.
    /// 도구 창 최소 크기와 가운데 최소 크기를 지키도록 자른다.
    pub fn resize(&mut self, side: ToolSide, requested: f32, container: f32) {
        let others = match side {
            ToolSide::Left => visible_size(&self.right),
            ToolSide::Right => visible_size(&self.left),
            ToolSide::Bottom => 0.0,
        };
        let max = (container - others - MIN_CENTER_SIZE).max(MIN_TOOL_SIZE);
        self.slot_mut(side).size = clamp_size(requested, MIN_TOOL_SIZE, max);
    }
}

fn visible_size(slot: &ToolSlot) -> f32 {
    if slot.visible { slot.size } else { 0.0 }
}

/// NaN 이나 범위 밖 값을 `[min, max]`로 자른다(NaN은 `min`).
pub fn clamp_size(value: f32, min: f32, max: f32) -> f32 {
    if value.is_nan() {
        min
    } else {
        value.clamp(min, max.max(min))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_flips_visibility() {
        let mut l = LayoutPrefs::default();
        assert!(!l.right.visible);
        assert!(l.toggle(ToolSide::Right));
        assert!(l.right.visible);
        assert!(!l.toggle(ToolSide::Right));
    }

    #[test]
    fn tab_toggle_shows_selects_then_hides() {
        let mut l = LayoutPrefs::default();
        l.bottom.visible = false;
        assert!(l.toggle_tab(ToolSide::Bottom, "output"));
        assert_eq!(l.tab(ToolSide::Bottom), Some("output"));
        // 다른 탭: 보인 채로 탭만 바꾼다
        assert!(l.toggle_tab(ToolSide::Bottom, "services"));
        assert_eq!(l.tab(ToolSide::Bottom), Some("services"));
        // 같은 탭: 숨긴다(고른 탭은 남는다)
        assert!(!l.toggle_tab(ToolSide::Bottom, "services"));
        assert!(!l.bottom.visible);
        assert_eq!(l.tab(ToolSide::Bottom), Some("services"));
    }

    #[test]
    fn closing_tabs_moves_to_neighbour_then_hides_window() {
        let all = ["ai", "sqlref", "jsref"];
        let mut l = LayoutPrefs::default();
        l.show_tab(ToolSide::Right, "sqlref");
        // 지금 탭을 닫으면 오른쪽 이웃
        assert!(l.close_tab(ToolSide::Right, "sqlref", &all));
        assert_eq!(l.current_tab(ToolSide::Right, &all), Some("jsref"));
        assert!(l.is_tab_closed(ToolSide::Right, "sqlref"));
        // 오른쪽 끝을 닫으면 왼쪽(닫은 탭은 건너뛴다)
        assert!(l.close_tab(ToolSide::Right, "jsref", &all));
        assert_eq!(l.current_tab(ToolSide::Right, &all), Some("ai"));
        // 마지막 하나: 도구 창을 숨기고 닫은 표시를 지운다
        assert!(!l.close_tab(ToolSide::Right, "ai", &all));
        assert!(!l.right.visible);
        assert!(!l.is_tab_closed(ToolSide::Right, "sqlref"));
        // 탭 명령으로 다시 열기
        l.close_tab(ToolSide::Right, "ai", &all);
        assert!(l.is_tab_closed(ToolSide::Right, "ai"));
        l.show_tab(ToolSide::Right, "ai");
        assert!(!l.is_tab_closed(ToolSide::Right, "ai"));
        assert!(l.closed.is_empty());
        // 지금 탭이 아닌 탭을 닫으면 고른 탭은 그대로
        l.close_tab(ToolSide::Right, "jsref", &all);
        assert_eq!(l.current_tab(ToolSide::Right, &all), Some("ai"));
    }

    #[test]
    fn resize_keeps_center_and_minimum() {
        let mut l = LayoutPrefs::default();
        l.resize(ToolSide::Left, 10.0, 1200.0);
        assert_eq!(l.left.size, MIN_TOOL_SIZE);
        // 오른쪽이 숨어 있으면 가운데 최소만 남긴다.
        l.resize(ToolSide::Left, 5000.0, 1200.0);
        assert_eq!(l.left.size, 1200.0 - MIN_CENTER_SIZE);
        // 오른쪽이 보이면 그만큼 더 줄어든다.
        l.right.visible = true;
        l.resize(ToolSide::Left, 5000.0, 1200.0);
        assert_eq!(l.left.size, 1200.0 - 340.0 - MIN_CENTER_SIZE);
        l.resize(ToolSide::Bottom, f32::NAN, 800.0);
        assert_eq!(l.bottom.size, MIN_TOOL_SIZE);
    }
}
