//! 편집 그룹: 탭 영역을 그룹 여럿(좌우·위아래로 나눈 나무)으로. 원본 `LumiMD.GroupTree`·`GroupSplitBar`·`EditorLayout`·
//! `MainForm`(SplitActive·MoveToOtherGroup·JoinGroups·CollapseEmptyGroups·MoveTabToGroup·GroupTabDrag*).
//!
//! 규칙(원본):
//! - 탭은 늘 한 그룹에 든다. 평평한 탭 목록(`DocArea::tabs`)은 그대로 두고 그룹은 탭 → 그룹 번호 표로 덧붙인다
//!   (스크립트·MCP·세션의 평평한 목록이 그대로 산다). 그룹 안 탭 차례 = 평평한 목록에서의 차례.
//! - 「지금 탭」은 입력을 받던 그룹의 앞 탭이다. 그룹을 누르면 그 그룹이 입력을 받는다.
//! - 오른쪽·아래로 분할 = 지금 탭을 새 그룹으로 옮긴다(탭이 둘 이상이고 그룹 상한 16 에 닿지 않았을 때).
//!   다른 그룹으로 이동 = 다음 그룹으로 돈다. 그룹 병합 = 모두 첫 그룹으로(보던 문서가 앞에 남는다).
//! - 빈 그룹은 걷힌다(마지막 하나는 남는다 — 비면 안내판).
//! - 탭을 다른 그룹 본문에 끌어 놓으면: 가장자리 4분의 1 띠 = 그쪽으로 나누어 옮기기, 가운데 = 그 그룹으로 옮기기.
//! - 분할선을 끌면 비율이 바뀐다(0.1~0.9, 양쪽 최소 크기). 배치는 세션·작업 영역에 판 2 JSON 으로 적는다.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::doc_tabs::{DocTab, DocTabBar, DraggedDocTab};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_nav::layout::{EditorLayout, LayoutGroup};
use md_studio_nav::tree::{Bar, GroupTree, MAX_GROUPS, Node, Rect, Side, Zone, drop_preview, drop_zone_at};

use super::{AreaHandle, DocArea};
use crate::tab::MdTab;

/// 그룹 한 칸의 최소 폭·높이(px).
const MIN_PX: i32 = 120;
/// 메뉴 `창`.
pub(crate) const WINDOW_MENU: &str = "window";

gpui_kit::actions!(md_groups, [SplitGroupRight, SplitGroupDown, MoveToOtherGroup, JoinGroups, FocusNextGroup]);

/// 그룹 상태(탭 영역이 쥔다).
pub(crate) struct Groups {
    tree: GroupTree,
    of: HashMap<EntityId, u32>,
    last: HashMap<u32, EntityId>,
    active: u32,
    next_id: u32,
    /// 갈래 자리(분할선 끌기에서 비율을 셈한다): 뿌리에서의 길 → 화면 자리.
    spans: Rc<RefCell<HashMap<Vec<bool>, Bounds<Pixels>>>>,
    /// 끌어 놓을 자리 표시: (그룹, 자리, 그룹 본문 화면 자리).
    hint: Option<(u32, Zone, Bounds<Pixels>)>,
    /// 떠 있는 문맥 툴바(`context_bar.rs`).
    bar: crate::context_bar::BarState,
}

impl Default for Groups {
    fn default() -> Self {
        Self { tree: GroupTree::new(0), of: HashMap::new(), last: HashMap::new(), active: 0, next_id: 1, spans: Default::default(), hint: None, bar: Default::default() }
    }
}

/// 메뉴 흐림 판정용 전역 사본(그룹 수, 지금 그룹의 탭 수) — `enabled_when` 은 탭 영역을 읽지 않는다.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
struct GroupStats(usize, usize);
impl Global for GroupStats {}

fn stats(cx: &App) -> GroupStats {
    cx.try_global::<GroupStats>().copied().unwrap_or_default()
}

/// 끌 때 끄는 분할선(그 갈래의 길).
#[derive(Clone)]
struct DragGroupBar(Vec<bool>, bool);

struct BarGhost;
impl Render for BarGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn to_rect(b: Bounds<Pixels>) -> Rect {
    Rect::new(b.left().as_f32() as i32, b.top().as_f32() as i32, b.right().as_f32() as i32, b.bottom().as_f32() as i32)
}

fn bar_id(gid: u32, split: bool) -> SharedString {
    if split { format!("md-tabs-g{gid}").into() } else { "md-tabs".into() }
}

impl DocArea {
    /// 문맥 툴바 상태.
    pub(crate) fn bar_state(&mut self) -> &mut crate::context_bar::BarState {
        &mut self.groups.bar
    }

    /// 나뉘었는가(그룹 둘 이상).
    pub fn is_split(&self) -> bool {
        self.groups.tree.leaf_count() > 1
    }

    /// 입력을 받는 그룹.
    pub(super) fn groups_active(&self) -> u32 {
        self.groups.active
    }

    pub(super) fn set_groups_active(&mut self, gid: u32) {
        self.groups.active = gid;
    }

    /// 홈 탭이 드는 그룹(첫 그룹 — 나눠도 왼쪽·위).
    pub(super) fn home_gid(&self) -> u32 {
        self.groups.tree.leaf_ids()[0]
    }

    /// 그 차례의 문서가 홈 탭과 같은 그룹에 있다.
    pub(super) fn in_home_group(&self, ix: usize) -> bool {
        self.tabs.get(ix).is_some_and(|t| self.group_of(t) == self.home_gid())
    }

    /// 홈 그룹에서 마지막으로 보던 문서(없으면 그 그룹의 첫 문서).
    pub(super) fn home_group_front_doc(&self) -> Option<usize> {
        let g = self.home_gid();
        self.groups.last.get(&g).and_then(|id| self.tabs.iter().position(|t| t.entity_id() == *id)).or_else(|| self.members(g).first().copied())
    }

    fn group_of(&self, tab: &Entity<MdTab>) -> u32 {
        self.groups.of.get(&tab.entity_id()).copied().unwrap_or(self.groups.active)
    }

    /// 그 그룹 탭들의 평평한 목록 차례.
    fn members(&self, gid: u32) -> Vec<usize> {
        self.tabs.iter().enumerate().filter(|(_, t)| self.group_of(t) == gid).map(|(i, _)| i).collect()
    }

    /// 새 탭을 지금 그룹에 넣는다(`push` 가 부른다).
    pub(super) fn group_adopt(&mut self, tab: &Entity<MdTab>) {
        self.groups.of.insert(tab.entity_id(), self.groups.active);
    }

    /// 탭을 골랐다: 그 그룹이 입력을 받는다.
    pub(super) fn group_note_select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(t) = self.tabs.get(ix) {
            let g = self.group_of(t);
            self.groups.active = g;
            self.groups.last.insert(g, t.entity_id());
            // 링크 따라가기 공급자(묶음 J) — 처음 고를 때 한 번 단다(이미 있으면 그대로)
            let (editor, pane) = (t.read(cx).primary_editor().clone(), t.read(cx).editor().clone());
            crate::nav_links::attach(&editor, cx);
            crate::context_bar::watch(&mut self.groups.bar, &editor, cx);
            crate::context_bar::watch(&mut self.groups.bar, &pane, cx);
        }
    }

    /// 탭을 뺀 뒤: 표에서 지우고 빈 그룹을 걷고, 다음에 고를 차례를 준다(같은 그룹의 마지막으로 보던 탭이 먼저).
    pub(super) fn group_after_remove(&mut self, tab: &Entity<MdTab>, removed_ix: usize, was: Option<Entity<MdTab>>) -> Option<usize> {
        let g = self.groups.of.remove(&tab.entity_id()).unwrap_or(self.groups.active);
        if self.groups.last.get(&g) == Some(&tab.entity_id()) {
            self.groups.last.remove(&g);
        }
        // 지금 탭이 아닌 탭을 닫았으면(다른 그룹·배경에서 지움) 보던 탭을 그대로 둔다
        if let Some(w) = was.filter(|w| w != tab) {
            self.collapse_empty();
            return self.tabs.iter().position(|t| *t == w);
        }
        let same = self.members(g);
        let pick = if same.is_empty() {
            None
        } else {
            // 원본처럼 이웃(오른쪽, 없으면 왼쪽)
            Some(same.iter().copied().find(|&i| i >= removed_ix).unwrap_or(*same.last().unwrap_or(&0)))
        };
        if g == self.groups.active || pick.is_none() {
            self.collapse_empty();
        }
        pick.or_else(|| {
            let a = self.groups.active;
            self.groups.last.get(&a).and_then(|id| self.tabs.iter().position(|t| t.entity_id() == *id)).or_else(|| self.members(a).first().copied())
        })
    }

    /// 빈 그룹을 걷는다(마지막 하나는 남긴다).
    fn collapse_empty(&mut self) {
        for g in self.groups.tree.leaf_ids() {
            if self.groups.tree.leaf_count() < 2 {
                break;
            }
            if self.members(g).is_empty() && self.groups.tree.remove(g) {
                self.groups.last.remove(&g);
                if self.groups.active == g {
                    self.groups.active = self.groups.tree.leaf_ids()[0];
                }
            }
        }
    }

    /// 탭을 그 그룹으로 옮긴다(그 그룹의 끝으로, 고른다). 옛 그룹이 비면 걷힌다.
    fn move_tab_to_group(&mut self, tab: Entity<MdTab>, gid: u32, window: &mut Window, cx: &mut Context<Self>) {
        let old = self.group_of(&tab);
        let Some(from) = self.tabs.iter().position(|t| *t == tab) else { return };
        if old != gid {
            if self.groups.last.get(&old) == Some(&tab.entity_id()) {
                self.groups.last.remove(&old);
                let rest: Vec<usize> = self.members(old).into_iter().filter(|&i| i != from).collect();
                if let Some(&n) = rest.iter().find(|&&i| i > from).or(rest.last()) {
                    let id = self.tabs[n].entity_id();
                    self.groups.last.insert(old, id);
                }
            }
            self.groups.of.insert(tab.entity_id(), gid);
            // 평평한 목록에서 그 그룹의 마지막 탭 뒤로
            let t = self.tabs.remove(from);
            let at = self.members(gid).last().map_or(self.tabs.len(), |&i| i + 1);
            self.tabs.insert(at, t);
        }
        self.collapse_empty();
        if let Some(ix) = self.tabs.iter().position(|t| *t == tab) {
            self.select(ix, window, cx);
        }
        cx.notify();
    }

    /// 지금 탭을 새 그룹으로(오른쪽·아래 등). 탭이 하나뿐인 그룹이거나 상한이면 아무 일도 없다.
    pub fn split_active_group(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active() else { return };
        let g = self.group_of(&tab);
        if self.members(g).len() < 2 || self.groups.tree.leaf_count() >= MAX_GROUPS {
            return;
        }
        self.split_into(g, side, tab, window, cx);
    }

    fn split_into(&mut self, g: u32, side: Side, tab: Entity<MdTab>, window: &mut Window, cx: &mut Context<Self>) {
        if self.groups.tree.leaf_count() >= MAX_GROUPS {
            return;
        }
        let new = self.groups.next_id;
        if self.groups.tree.split(g, side, new) {
            self.groups.next_id += 1;
            self.move_tab_to_group(tab, new, window, cx);
        }
    }

    /// 지금 탭을 다음 그룹으로(왼쪽·위에서부터 돈다).
    pub fn move_to_other_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let leaves = self.groups.tree.leaf_ids();
        let Some(tab) = self.active().filter(|_| leaves.len() > 1) else { return };
        let at = leaves.iter().position(|&g| g == self.group_of(&tab)).unwrap_or(0);
        self.move_tab_to_group(tab, leaves[(at + 1) % leaves.len()], window, cx);
    }

    /// 다음 그룹으로 입력 옮기기.
    pub fn focus_next_group(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let leaves = self.groups.tree.leaf_ids();
        if leaves.len() < 2 {
            return;
        }
        let at = leaves.iter().position(|&g| g == self.groups.active).unwrap_or(0);
        self.activate_group(leaves[(at + 1) % leaves.len()], window, cx);
    }

    /// 모두 첫 그룹으로 모은다. 보던 문서가 앞에 남는다.
    pub fn join_groups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_split() {
            return;
        }
        let keep = self.active();
        let first = self.groups.tree.leaf_ids()[0];
        // 그룹 차례대로 평평한 목록을 다시 줄 세운다(첫 그룹 뒤에 둘째 그룹 탭들 …)
        let order = self.groups.tree.leaf_ids();
        let mut sorted = Vec::with_capacity(self.tabs.len());
        for g in order {
            for i in self.members(g) {
                sorted.push(self.tabs[i].clone());
            }
        }
        self.tabs = sorted;
        self.groups.of.values_mut().for_each(|g| *g = first);
        self.groups.tree = GroupTree::new(first);
        self.groups.last.clear();
        self.groups.active = first;
        if let Some(ix) = keep.and_then(|k| self.tabs.iter().position(|t| *t == k)) {
            self.select(ix, window, cx);
        }
        cx.notify();
    }

    /// 그 그룹이 입력을 받게 한다(그 그룹의 앞 탭에 초점).
    fn activate_group(&mut self, gid: u32, window: &mut Window, cx: &mut Context<Self>) {
        // 홈 탭이 앞인 그룹: 홈이 입력을 받는다(그 그룹의 문서로 바꾸지 않는다)
        if self.home_front && gid == self.home_gid() && let Some(h) = self.home.clone() {
            self.groups.active = gid;
            crate::home::focus_home(&h, window, cx);
            cx.notify();
            return;
        }
        let ix = self.groups.last.get(&gid).and_then(|id| self.tabs.iter().position(|t| t.entity_id() == *id)).or_else(|| self.members(gid).first().copied());
        if let Some(ix) = ix {
            if ix != self.selected || self.groups.active != gid {
                self.select(ix, window, cx);
            }
        } else {
            self.groups.active = gid;
            cx.notify();
        }
    }

    /// 탭 줄 안 끌어 옮기기(그룹 안 차례).
    fn reorder_in_group(&mut self, gid: u32, from: usize, to: usize, cx: &mut Context<Self>) {
        let m = self.members(gid);
        let Some(&src) = m.get(from) else { return };
        let tab = self.tabs[src].clone();
        let cur = self.active();
        let anchor = m.get(to).map(|&i| self.tabs[i].clone());
        self.tabs.remove(src);
        let at = match anchor {
            Some(a) => self.tabs.iter().position(|t| *t == a).unwrap_or(self.tabs.len()),
            None => self.members(gid).last().map_or(self.tabs.len(), |&i| i + 1),
        };
        self.tabs.insert(at, tab);
        self.selected = cur.and_then(|c| self.tabs.iter().position(|t| *t == c)).unwrap_or(0);
        cx.notify();
    }

    /// 다른 탭 줄에서 끌어 온 탭을 그 그룹 본문에 놓았다.
    fn drop_tab(&mut self, gid: u32, d: &DraggedDocTab, zone: Zone, window: &mut Window, cx: &mut Context<Self>) {
        let bar = d.bar_id().as_ref();
        let src = if bar == "md-tabs" {
            Some(self.groups.tree.leaf_ids()[0])
        } else {
            bar.strip_prefix("md-tabs-g").and_then(|n| n.parse::<u32>().ok())
        };
        let Some(src) = src else { return };
        // 홈 탭이 든 줄은 맨 앞이 홈이다(홈 자체는 옮기지 않는다)
        let off = usize::from(self.home.is_some() && src == self.home_gid());
        let Some(mi) = d.index().checked_sub(off) else { return };
        let Some(&ix) = self.members(src).get(mi) else { return };
        let tab = self.tabs[ix].clone();
        match zone.side() {
            Some(side) => {
                // 제 그룹의 하나뿐인 탭을 제 가장자리에 놓으면 그대로다
                if src == gid && self.members(src).len() < 2 {
                    return;
                }
                self.split_into(gid, side, tab, window, cx);
            }
            None if zone == Zone::Center && src != gid => self.move_tab_to_group(tab, gid, window, cx),
            None => {}
        }
    }

    /// 배치(판 2 JSON). 나누지 않았으면 빈 글.
    pub(super) fn layout_json(&self, cx: &App) -> String {
        if !self.is_split() {
            return String::new();
        }
        let leaves = self.groups.tree.leaf_ids();
        let path_of = |ix: usize| self.tabs[ix].read(cx).user_path().map(|p| p.display().to_string());
        let groups: Vec<LayoutGroup> = leaves
            .iter()
            .map(|&g| {
                let files: Vec<String> = self.members(g).into_iter().filter_map(path_of).collect();
                let active = self
                    .groups
                    .last
                    .get(&g)
                    .and_then(|id| self.tabs.iter().position(|t| t.entity_id() == *id))
                    .and_then(path_of)
                    .unwrap_or_default();
                LayoutGroup { files, active }
            })
            .collect();
        let active = leaves.iter().position(|&g| g == self.groups.active).unwrap_or(0);
        EditorLayout { tree: self.groups.tree.to_text(true), active, groups }.to_json()
    }

    /// 배치를 되살린다(탭은 이미 열려 있어야 한다). 받을 수 없는 배치면 그대로 둔다.
    pub(super) fn apply_layout(&mut self, json: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(layout) = EditorLayout::from_json(json).filter(|l| l.groups.len() > 1) else { return };
        let Some(tree) = GroupTree::parse(&layout.tree) else { return };
        let find = |want: &str, cx: &App| {
            let want = want.to_lowercase();
            self.tabs.iter().find(|t| t.read(cx).user_path().is_some_and(|p| p.display().to_string().to_lowercase() == want)).cloned()
        };
        let mut of = HashMap::new();
        let mut last = HashMap::new();
        for (i, g) in layout.groups.iter().enumerate() {
            for f in &g.files {
                if let Some(t) = find(f, cx) {
                    of.insert(t.entity_id(), i as u32);
                }
            }
            if let Some(t) = find(&g.active, cx) {
                last.insert(i as u32, t.entity_id());
            }
        }
        // 배치에 없는 탭(새 문서·더한 탭)은 첫 그룹에
        for t in &self.tabs {
            of.entry(t.entity_id()).or_insert(0);
        }
        self.groups.tree = tree;
        self.groups.of = of;
        self.groups.last = last;
        self.groups.next_id = layout.groups.len() as u32;
        self.groups.active = layout.active as u32;
        self.collapse_empty();
        let a = self.groups.active;
        if let Some(ix) = self.groups.last.get(&a).and_then(|id| self.tabs.iter().position(|t| t.entity_id() == *id)).or_else(|| self.members(a).first().copied()) {
            self.select(ix, window, cx);
        }
        cx.notify();
    }

    /// 메뉴 흐림용 전역 사본을 맞춘다(그리기에서).
    pub(super) fn publish_groups(&self, cx: &mut Context<Self>) {
        let active_tabs = self.members(self.groups.active).len();
        let s = GroupStats(self.groups.tree.leaf_count(), active_tabs);
        if cx.try_global::<GroupStats>() != Some(&s) {
            cx.set_global(s);
            cx.defer(lumi_shell::refresh_menus);
        }
    }

    /// 나뉜 탭 영역을 그린다.
    pub(super) fn render_groups(&mut self, cx: &mut Context<Self>) -> AnyElement {
        if !cx.has_active_drag() {
            self.groups.hint = None;
        }
        // 문맥 툴바: 지금 선택을 잰다(바뀌었으면 멈춘 뒤 다시 그린다)
        if let Some(t) = self.active() {
            let e = t.read(cx).editor().clone();
            let key = (e.entity_id(), e.read(cx).selected_range());
            crate::context_bar::note(&mut self.groups.bar, key, cx);
        }
        self.groups.spans.borrow_mut().clear();
        let root = self.groups.tree.root().clone();
        let mut path = Vec::new();
        div().id("md-groups").size_full().child(self.render_node(&root, &mut path, cx)).into_any_element()
    }

    fn render_node(&self, node: &Node, path: &mut Vec<bool>, cx: &mut Context<Self>) -> AnyElement {
        match node {
            Node::Leaf(g) => self.render_group(*g, cx),
            Node::Split { row, ratio, first, second } => {
                let (row, ratio) = (*row, *ratio as f32);
                let my = path.clone();
                path.push(false);
                let a = self.render_node(first, path, cx);
                path.pop();
                path.push(true);
                let b = self.render_node(second, path, cx);
                path.pop();
                let spans = self.groups.spans.clone();
                let rec = (spans.clone(), my.clone());
                let axis = if row { Axis::Horizontal } else { Axis::Vertical };
                // 경계선 모양은 편집기·미리보기 나누기와 같은 것을 쓴다(늘 1px 구분선, 호버·끌기 때 주색)
                let appearance = lumi_shell::chrome::split_line_appearance(axis);
                let handle_id = SharedString::from(format!("md-group-bar-{}", my.iter().map(|b| if *b { '1' } else { '0' }).collect::<String>()));
                let drag = DragGroupBar(my.clone(), row);
                let handle = gpui_kit::component::resize_handle::<DragGroupBar, BarGhost>(handle_id, axis)
                    .with_appearance(appearance)
                    .on_drag(drag, |_, _, _, cx| cx.new(|_| BarGhost));
                let min = px(MIN_PX as f32 / 2.);
                let first_box = if row { div().h_full().w(relative(ratio)).flex_none().min_w(min) } else { div().w_full().h(relative(ratio)).flex_none().min_h(min) }.child(a);
                let second_box = if row { h_flex().relative().flex_1().min_w(min).h_full() } else { v_flex().relative().flex_1().min_h(min).w_full() }
                    .child(div().size_full().child(b))
                    .child(handle);
                let me = my.clone();
                if row { h_flex() } else { v_flex() }
                    .id(SharedString::from(format!("md-group-split-r{}", my.iter().map(|b| if *b { '1' } else { '0' }).collect::<String>())))
                    .size_full()
                    .relative()
                    .child(canvas(move |b, _, _| { rec.0.borrow_mut().insert(rec.1.clone(), b); }, |_, _, _, _| {}).absolute().size_full())
                    .on_drag_move(cx.listener(move |this: &mut Self, e: &DragMoveEvent<DragGroupBar>, _, cx| {
                        let d = e.drag(cx).clone();
                        if d.0 != me {
                            return;
                        }
                        let Some(span) = spans.borrow().get(&me).copied() else { return };
                        let bar = Bar { path: me.clone(), rect: Rect::default(), span: to_rect(span), vertical: d.1 };
                        let pos = if d.1 { e.event.position.x } else { e.event.position.y };
                        this.groups.tree.set_bar_position(&bar, pos.as_f32() as i32, 1, MIN_PX);
                        cx.notify();
                    }))
                    .child(first_box)
                    .child(second_box)
                    .into_any_element()
            }
        }
    }

    fn render_group(&self, gid: u32, cx: &mut Context<Self>) -> AnyElement {
        let members = Rc::new(self.members(gid));
        let shown = self.groups.last.get(&gid).and_then(|id| members.iter().position(|&i| self.tabs[i].entity_id() == *id)).unwrap_or(0);
        // 홈 탭: 첫 그룹 탭 줄 맨 앞(문서가 아니라 수정 표시·고정·경로가 없다). `off` = 탭 줄 차례 → 문서 차례 보정
        let has_home = self.home.is_some() && gid == self.home_gid();
        let home_shown = has_home && self.home_front;
        let off = usize::from(has_home);
        let home_tab = has_home.then(|| {
            DocTab::new(t!("home.tab")).closable(true).prefix(lumi_shell::chrome::icon(gpui_kit::assets::IconName::House, lumi_theme::layout::IconSize::Small, cx))
        });
        let tabs: Vec<DocTab> = home_tab
            .into_iter()
            .chain(members.iter().map(|&i| {
                let t = self.tabs[i].read(cx);
                let mut tab = DocTab::new(md_studio_document::elide_middle(&t.tab_label(cx), 28)).closable(true).modified(t.is_dirty()).pinned(t.files.pinned);
                if let Some(p) = t.path() {
                    tab = tab.tooltip(p.display().to_string());
                }
                tab
            }))
            .collect();
        let weak = cx.entity().downgrade();
        let (sel, close, mv, unpin) = (weak.clone(), weak.clone(), weak.clone(), weak.clone());
        let (m1, m2, m3) = (members.clone(), members.clone(), members.clone());
        let bar = DocTabBar::new(bar_id(gid, self.is_split()))
            .tabs(tabs)
            .selected(if home_shown { 0 } else { shown + off })
            // 마지막 탭 뒤의 `+` = 새 문서(2026-11-11 사용자 결정으로 되살림 — 2026-11-07 에 뺐었다). 탭이 넘치면 양끝 굴리기 단추와 마우스 휠로 훑는다
            .new_tab(t!("action.file.new"), Box::new(crate::NewDocument))
            .scroll_buttons(true)
            .tab_dropdown(t!("doc.tab_dropdown"))
            .on_select(move |ix, window, cx| {
                if has_home && ix == 0 {
                    let _ = sel.update(cx, |a, cx| a.show_home(true, window, cx));
                } else if let Some(&i) = ix.checked_sub(off).and_then(|ix| m1.get(ix)) {
                    let _ = sel.update(cx, |a, cx| a.select(i, window, cx));
                }
            })
            .on_close(move |ix, window, cx| {
                if has_home && ix == 0 {
                    let _ = close.update(cx, |a, cx| a.close_home(window, cx));
                } else if let Some(&i) = ix.checked_sub(off).and_then(|ix| m2.get(ix)) {
                    let _ = close.update(cx, |a, cx| a.close_tab(i, window, cx));
                }
            })
            // 고정 탭의 핀 단추 = 고정 풀기(전에는 연결이 없어 눌러도 아무 일이 없었다)
            .on_unpin(t!("home.unpin"), move |ix, _, cx| {
                if let Some(&i) = ix.checked_sub(off).and_then(|ix| m3.get(ix)) {
                    let _ = unpin.update(cx, |a, cx| a.unpin(i, cx));
                }
            })
            .on_move(move |from, to, _, cx| {
                // 홈 탭은 맨 앞에 남는다(끌어도 그대로, 문서를 홈 앞에 놓으면 홈 바로 뒤로)
                if has_home && from == 0 {
                    return;
                }
                let _ = mv.update(cx, |a, cx| a.reorder_in_group(gid, from - off, to.saturating_sub(off), cx));
            })
            .context_menu(crate::tab_menu::fill);
        let tab = (!home_shown).then(|| members.get(shown).map(|&i| self.tabs[i].clone())).flatten();
        let home_body = self.home.clone().filter(|_| home_shown);
        let active = gid == self.groups.active;
        let hint = self.groups.hint.filter(|h| h.0 == gid);
        let accent = cx.theme().primary;
        let overlay = hint.map(|(_, zone, b)| {
            let r = drop_preview(to_rect(b), zone);
            div()
                .absolute()
                .left(px((r.left - b.left().as_f32() as i32) as f32))
                .top(px((r.top - b.top().as_f32() as i32) as f32))
                .w(px(r.width() as f32))
                .h(px(r.height() as f32))
                .bg(accent.opacity(0.15))
                .border_2()
                .border_color(accent.opacity(0.6))
        });
        let bar_el = tab.as_ref().filter(|_| active).and_then(|t| crate::context_bar::overlay(&self.groups.bar, gid, t, cx));
        let bodies = self.groups.bar.bodies.clone();
        let body = div()
            .id(SharedString::from(format!("md-group-body-{gid}")))
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .children(tab)
            // 홈 본문은 본문 칸에 꼭 맞춘다(겹쳐 놓기) — 그냥 자식으로 두면 높이가 내용만큼 늘어 아래가 창 밖으로 나가고 굴리기가 안 된다
            .children(home_body.map(|h| div().absolute().top_0().left_0().size_full().child(h)))
            .child(canvas(move |b, _, _| { bodies.borrow_mut().insert(gid, b); }, |_, _, _, _| {}).absolute().top_0().left_0().size_full())
            .children(bar_el)
            .on_drag_move(cx.listener(move |this: &mut Self, e: &DragMoveEvent<DraggedDocTab>, _, cx| {
                let pos = e.event.position;
                let zone = drop_zone_at(to_rect(e.bounds), pos.x.as_f32() as i32, pos.y.as_f32() as i32);
                let next = (zone != Zone::None).then_some((gid, zone, e.bounds));
                let mine = this.groups.hint.is_some_and(|h| h.0 == gid);
                if next.is_some() || mine {
                    let changed = next.map(|h| (h.0, h.1)) != this.groups.hint.map(|h| (h.0, h.1));
                    this.groups.hint = next.or(if mine { None } else { this.groups.hint });
                    if changed {
                        cx.notify();
                    }
                }
            }))
            .on_drop(cx.listener(move |this: &mut Self, d: &DraggedDocTab, window, cx| {
                let zone = this.groups.hint.filter(|h| h.0 == gid).map_or(Zone::Center, |h| h.1);
                this.groups.hint = None;
                let d = d.clone();
                let me = cx.weak_entity();
                // 끌기 사건 안에서 탭 줄을 다시 짓지 않게 한 박자 미룬다
                window.defer(cx, move |window, cx| {
                    let _ = me.update(cx, |a, cx| a.drop_tab(gid, &d, zone, window, cx));
                });
            }))
            .children(overlay);
        v_flex()
            .id(SharedString::from(format!("md-group-{gid}")))
            .size_full()
            .min_w_0()
            .min_h_0()
            // 지금 그룹: 탭 줄 위 주색 줄(원본 ApplyGroupAccent)
            .when(self.is_split(), |d| d.border_t_2().border_color(if active { accent } else { transparent_black() }))
            .capture_any_mouse_down(cx.listener(move |this: &mut Self, _, window, cx| {
                if this.groups.active != gid {
                    this.activate_group(gid, window, cx);
                }
            }))
            .child(bar)
            .child(body)
            .into_any_element()
    }
}

fn with_area(cx: &mut App, f: impl FnOnce(&mut DocArea, &mut Window, &mut Context<DocArea>) + 'static) {
    let Some(area) = AreaHandle::get(cx) else { return };
    crate::with_window(cx, move |window, cx| area.update(cx, |a, cx| f(a, window, cx)));
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    match reg.add_menu(WINDOW_MENU, 600) {
        Ok(()) | Err(RegistryError::DuplicateMenu(_)) => {}
        Err(e) => return Err(e),
    }
    let can_split = |cx: &App| {
        let s = stats(cx);
        s.1 > 1 && s.0 < MAX_GROUPS
    };
    let two = |cx: &App| stats(cx).0 > 1;
    reg.register(ActionSpec::new("window.split_right", SplitGroupRight).icon(gpui_kit::assets::IconName::Columns2).menu(WINDOW_MENU, 100).popup("md_tabs", 400).enabled_when(can_split))?;
    reg.register(ActionSpec::new("window.split_down", SplitGroupDown).icon(gpui_kit::assets::IconName::Rows2).menu(WINDOW_MENU, 110).popup("md_tabs", 410).enabled_when(can_split))?;
    // 메뉴(창·탭 문맥 메뉴)에는 나누기 둘만 둔다(2026-11-13 사용자: 나머지는 효용이 낮다 — 탭을 끌어 옮기면 되고 빈 그룹은 저절로
    // 걷힌다). 옮기기·합치기·다음 그룹은 명령 팔레트·단축키 설정에 남는다
    reg.register(ActionSpec::new("window.move_to_other_group", MoveToOtherGroup).enabled_when(two))?;
    reg.register(ActionSpec::new("window.join_groups", JoinGroups).enabled_when(two))?;
    reg.register(ActionSpec::new("window.focus_next_group", FocusNextGroup).enabled_when(two))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &SplitGroupRight, cx| with_area(cx, |a, w, cx| a.split_active_group(Side::Right, w, cx)));
    cx.on_action(|_: &SplitGroupDown, cx| with_area(cx, |a, w, cx| a.split_active_group(Side::Bottom, w, cx)));
    cx.on_action(|_: &MoveToOtherGroup, cx| with_area(cx, |a, w, cx| a.move_to_other_group(w, cx)));
    cx.on_action(|_: &JoinGroups, cx| with_area(cx, |a, w, cx| a.join_groups(w, cx)));
    cx.on_action(|_: &FocusNextGroup, cx| with_area(cx, |a, w, cx| a.focus_next_group(w, cx)));
}
