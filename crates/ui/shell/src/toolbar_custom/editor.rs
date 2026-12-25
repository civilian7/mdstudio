//! 단추 줄 편집기(뷰 부품): 주 도구 모음·편집기 도구 모음·활동 바의 보일 단추와 순서를 고친다.
//!
//! 대화상자 껍데기 없이 본문만 그린다. 설정 대화상자의 「도구 모음·단추」 쪽([`crate::buttons_page`])이 탭마다 하나씩 쥔다.
//!
//! - 왼쪽 **명령**: 찾기 칸 + 모든 후보를 메뉴 구조 그대로(`파일`, `편집 ▸ 줄` … 머리 줄) 나열. 줄마다 체크(= 보임)
//!   + 아이콘 + 이름 + 지금 단축키 키캡. 찾기는 이름·ID·메뉴 이름에서 대소문자 없이.
//! - 오른쪽 **단추**: 지금 집합(기본 명령 + 올린 명령)의 순서. 고른 줄을 묶음 안에서 위·아래로 옮긴다(묶음 순서와
//!   구분선은 등록 그대로라 도구 모음의 묶음 모양이 흔들리지 않는다). 기본 명령은 체크를 꺼도 줄이 남고(흐리게), 올린 명령은
//!   체크를 끄면 빠진다. 줄을 끌어 순서를 바꿀 수도 있다(`reorder`).
//! - **바꾼 것은 바로 설정에 쓴다**(`[toolbar]`·`[editor_toolbar]`·`[activitybar]`, 기본과의 차이만, 모르는 ID 보존). 설정 대화상자가
//!   [저장]·[취소] 방식이면(`settings_dialog::transactional`) [취소]가 되돌린다.
//! - 키: 목록에서 ↑↓ 고르기, Space 체크, Alt+↑↓ 옮기기(오른쪽).

use lumi_theme::TextRoleExt as _;
use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _,
    button::Button,
    checkbox::Checkbox,
    h_flex,
    input::{InputEvent, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_theme::layout::{self, IconSize};

use super::{ADDED_GROUP, Candidate, Piece, Slot, Target, ToolbarPrefs, arrange_with, candidates, current_items, orders_for_sequence};
use crate::chrome;
use crate::prefs::update_shell_prefs;
use crate::registry::ActionRegistry;
use crate::search_input::{SearchInput, search_input_state};

/// 단추 줄 편집기 상태. 고칠 때마다 설정에 쓴다.
pub struct ToolbarEditor {
    /// 어느 줄을 고치는가(주 도구 모음 / 편집기 도구 모음 / 활동 바). 같은 틀을 공유한다.
    pub target: Target,
    /// 위젯 ID 앞붙이(`lumi-tb` / `lumi-etb` / `lumi-ab`).
    idp: &'static str,
    pub cands: Vec<Candidate>,
    /// 지금 설정 사본(모르는 ID 도 그대로 들고 있다). 고치면 바로 설정에 쓴다.
    pub prefs: ToolbarPrefs,
    /// 오른쪽 목록: (묶음, ID), 단추 줄 순서(숨긴 기본 명령 포함).
    pub current: Vec<(SharedString, SharedString)>,
    /// 오른쪽에서 고른 ID.
    pub current_sel: Option<SharedString>,
    /// 왼쪽에서 고른 ID.
    pub cand_sel: Option<SharedString>,
    query: Entity<InputState>,
    list_focus: FocusHandle,
    current_focus: FocusHandle,
    /// 끌기 자동 스크롤용 목록 스크롤 핸들.
    cands_scroll: ScrollHandle,
    current_scroll: ScrollHandle,
    _sub: Subscription,
}

impl ToolbarEditor {
    pub fn new(target: Target, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = search_input_state(t!("shell.toolbar.dialog.find"), window, cx);
        let sub = cx.subscribe(&query, |_, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        let mut me = Self {
            target,
            idp: target.id_prefix(),
            cands: Vec::new(),
            prefs: ToolbarPrefs::default(),
            current: Vec::new(),
            current_sel: None,
            cand_sel: None,
            query,
            list_focus: cx.focus_handle(),
            current_focus: cx.focus_handle(),
            cands_scroll: ScrollHandle::new(),
            current_scroll: ScrollHandle::new(),
            _sub: sub,
        };
        me.reload(cx);
        me.current_sel = me.current.first().map(|(_, id)| id.clone());
        me
    }

    /// 후보·설정을 다시 읽는다(쪽을 다시 볼 때: 우클릭 메뉴 등 다른 길로 바뀐 값을 따라간다).
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.cands = match self.target {
            Target::Toolbar => candidates(cx),
            Target::Activity => crate::activity_bar::dialog_candidates(cx),
            Target::EditorToolbar => super::editor_candidates(cx),
        };
        self.prefs = self.target.prefs(cx);
        self.rebuild(cx);
        cx.notify();
    }

    /// 찾기 칸 초점(쪽을 열 때 처음 초점으로 쓸 수 있다).
    pub fn find_focus(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }

    /// 오른쪽 단추 목록 초점(탭을 바꿨을 때 옮겨 가는 자리 — 찾기 칸과 달리 Esc 가 대화상자에 닿는다).
    pub fn order_focus(&self) -> FocusHandle {
        self.current_focus.clone()
    }

    /// 위젯 ID 앞붙이.
    pub fn id_prefix(&self) -> &'static str {
        self.idp
    }

    fn rebuild(&mut self, cx: &App) {
        if self.target == Target::Activity {
            self.current = crate::activity_bar::list_rows(cx, &self.prefs);
            return;
        }
        let items = current_items(&self.cands, &self.prefs);
        let group_of: std::collections::BTreeMap<SharedString, SharedString> =
            items.iter().map(|(g, _, id)| (id.clone(), g.clone())).collect();
        let keep = ToolbarPrefs { order: self.prefs.order.clone(), ..Default::default() };
        let pieces = items.into_iter().map(|(g, o, id)| (g, o, Piece::<()>::Action(id))).collect();
        let no_ends = BTreeSet::new();
        let ends = if self.target == Target::Toolbar { crate::registry::ActionRegistry::global(cx).toolbar_end_groups() } else { &no_ends };
        self.current = arrange_with(pieces, &keep, ends)
            .into_iter()
            .filter_map(|s| match s {
                Slot::Action(id) => Some((group_of[&id].clone(), id)),
                _ => None,
            })
            .collect();
    }

    /// 사본을 설정에 쓰고 다시 그린다.
    fn save(&mut self, cx: &mut Context<Self>) {
        apply_edit(self.target, self.prefs.clone(), cx);
        cx.notify();
    }

    fn is_default(&self, id: &str) -> bool {
        self.cands.iter().any(|c| c.id.as_ref() == id && c.default.is_some())
    }

    pub fn shows(&self, id: &str) -> bool {
        self.prefs.shows(id, self.is_default(id))
    }

    pub fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        let default = self.is_default(id);
        self.prefs.toggle(id, default);
        self.rebuild(cx);
        self.save(cx);
    }

    /// 왼쪽 목록(찾기 적용): (메뉴 경로 이름, 후보).
    pub fn filtered(&self, cx: &App) -> Vec<(String, Candidate)> {
        let q = self.query.read(cx).value().trim().to_lowercase();
        let reg = ActionRegistry::global(cx);
        let tr = lumi_i18n::global();
        self.cands
            .iter()
            .map(|c| (super::menu_path_title(cx, c.menu.as_deref()), c.clone()))
            .filter(|(path, c)| {
                q.is_empty()
                    || reg.title(&c.id, tr).to_lowercase().contains(&q)
                    || c.id.to_lowercase().contains(&q)
                    || path.to_lowercase().contains(&q)
            })
            .collect()
    }

    fn sel_index(&self) -> Option<usize> {
        let id = self.current_sel.as_ref()?;
        self.current.iter().position(|(_, x)| x == id)
    }

    /// 오른쪽 고른 줄을 묶음 안에서 `dir`(−1 위, +1 아래)로 옮길 수 있는가.
    pub fn can_move(&self, dir: isize) -> bool {
        let Some(ix) = self.sel_index() else { return false };
        let to = ix as isize + dir;
        to >= 0
            && (to as usize) < self.current.len()
            && self.current[to as usize].0 == self.current[ix].0
            // 기본 명령과 올린 명령은 경계를 넘지 못한다(활동 바는 한 묶음에 둘이 섞인다).
            && self.is_default(&self.current[to as usize].1) == self.is_default(&self.current[ix].1)
    }

    pub fn move_selected(&mut self, dir: isize, cx: &mut Context<Self>) {
        if !self.can_move(dir) {
            return;
        }
        let ix = self.sel_index().unwrap();
        let to = (ix as isize + dir) as usize;
        let group = self.current[ix].0.clone();
        self.current.swap(ix, to);
        self.commit_order(&group, cx);
    }

    /// 끌어 놓기: 오른쪽 `from` 번째 줄을 `to` 번째 줄 앞으로(같은 묶음 안, 기본/올린 경계 유지). 옮겼으면 `true`.
    pub fn drag_move(&mut self, from: usize, to: usize, cx: &mut Context<Self>) -> bool {
        if !drag_allowed(&self.drag_rows(), self.target == Target::Activity, from, to) {
            return false;
        }
        let group = self.current[from].0.clone();
        self.current_sel = Some(self.current[from].1.clone());
        crate::reorder::move_before(&mut self.current, from, to);
        self.commit_order(&group, cx);
        true
    }

    /// 끌기 판단용 줄 표: (묶음, 기본 명령인가).
    pub fn drag_rows(&self) -> Vec<(SharedString, bool)> {
        self.current.iter().map(|(g, id)| (g.clone(), self.is_default(id))).collect()
    }

    /// `self.current` 순서를 설정 사본(`prefs`)에 반영하고 쓴다.
    fn commit_order(&mut self, group: &SharedString, cx: &mut Context<Self>) {
        let group = group.clone();
        if self.target == Target::Activity {
            let seq: Vec<SharedString> = self.current.iter().filter(|(g, _)| *g == group).map(|(_, id)| id.clone()).collect();
            let defaults: BTreeSet<String> = seq.iter().filter(|id| self.is_default(id)).map(|id| id.to_string()).collect();
            crate::activity_bar::apply_order(&mut self.prefs, &seq, |i| !defaults.contains(i));
        } else if group.as_ref() == ADDED_GROUP {
            let order: Vec<String> =
                self.current.iter().filter(|(g, _)| g.as_ref() == ADDED_GROUP).map(|(_, id)| id.to_string()).collect();
            // 모르는 ID(다른 판)는 뒤에 그대로 남긴다.
            let rest: Vec<String> = self.prefs.added.iter().filter(|x| !order.contains(x)).cloned().collect();
            self.prefs.added = order.into_iter().chain(rest).collect();
        } else {
            let defaults: Vec<(SharedString, u32, SharedString)> = self
                .cands
                .iter()
                .filter_map(|c| c.default.as_ref().map(|(g, o)| (g.clone(), *o, c.id.clone())))
                .collect();
            let known: BTreeSet<String> = defaults.iter().map(|(_, _, id)| id.to_string()).collect();
            let seq: Vec<SharedString> = self.current.iter().map(|(_, id)| id.clone()).collect();
            self.prefs.order.retain(|k, _| !known.contains(k));
            self.prefs.order.extend(orders_for_sequence(&defaults, &seq));
        }
        self.rebuild(cx);
        self.save(cx);
    }

    /// 기본값(기본 집합만 보임·등록 순서)으로 되돌리고 바로 쓴다. 모르는 ID 는 남긴다. 묶음(밴드) 켜기/끄기는 건드리지 않는다.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        let known: BTreeSet<String> = self.cands.iter().map(|c| c.id.to_string()).collect();
        self.prefs.reset(&known);
        self.rebuild(cx);
        self.save(cx);
    }

    fn on_list_key(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<SharedString> = self.filtered(cx).into_iter().map(|(_, c)| c.id).collect();
        let pos = self.cand_sel.as_ref().and_then(|s| ids.iter().position(|x| x == s));
        match ev.keystroke.key.as_str() {
            "up" => self.cand_sel = ids.get(pos.map_or(0, |p| p.saturating_sub(1))).cloned(),
            "down" => self.cand_sel = ids.get(pos.map_or(0, |p| (p + 1).min(ids.len().saturating_sub(1)))).cloned(),
            "space" => {
                if let Some(id) = self.cand_sel.clone() {
                    self.toggle(&id, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn on_current_key(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let pos = self.sel_index();
        let last = self.current.len().saturating_sub(1);
        match (k.key.as_str(), k.modifiers.alt) {
            ("up", true) => self.move_selected(-1, cx),
            ("down", true) => self.move_selected(1, cx),
            ("up", false) => self.current_sel = self.current.get(pos.map_or(0, |p| p.saturating_sub(1))).map(|(_, id)| id.clone()),
            ("down", false) => self.current_sel = self.current.get(pos.map_or(0, |p| (p + 1).min(last))).map(|(_, id)| id.clone()),
            ("space", false) => {
                if let Some(id) = self.current_sel.clone() {
                    self.toggle(&id, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// 한 줄: 체크 + 아이콘 + 이름 (+ 다른 줄에 있음, 왼쪽만) + 키캡.
    fn row(
        &self,
        left: bool,
        id: &SharedString,
        selected: bool,
        focused: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let reg = ActionRegistry::global(cx);
        let spec = reg.get(id);
        let shown = self.shows(id);
        let icon = spec.and_then(|s| s.icon_name().cloned());
        let key = super::keycap(id, window, cx);
        let title = reg.title(id, lumi_i18n::global());
        let muted = cx.theme().muted_foreground;
        let hover = cx.theme().list_hover;
        let prefix = if left { format!("{}-cand", self.idp) } else { format!("{}-editor-row", self.idp) };
        let sel_id = SharedString::from(format!("{prefix}-{id}"));
        let (click_id, check_id, is_left) = (id.clone(), id.clone(), left);
        // 오른쪽(좁은 열)은 '다른 줄에 있음' 꼬리표를 그리지 않는다: 왼쪽 후보 줄에 같은 표시가 있다
        let elsewhere = if left { super::elsewhere(cx, id, self.target) } else { None };
        h_flex()
            .id(sel_id.clone())
            .debug_selector(move || sel_id.to_string())
            .flex_none()
            .w_full()
            .min_w_0()
            .h(layout::row_h(cx))
            .px(layout::gap_sm(cx))
            .gap(layout::gap_icon(cx))
            .items_center()
            .when_some(chrome::row_bg(selected, focused, cx), |el, bg| el.bg(bg))
            .when(!selected, |el| el.hover(move |s| s.bg(hover)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    if is_left {
                        this.list_focus.focus(window, cx);
                        this.cand_sel = Some(click_id.clone());
                    } else {
                        this.current_focus.focus(window, cx);
                        this.current_sel = Some(click_id.clone());
                    }
                    cx.notify();
                }),
            )
            .child(
                Checkbox::new(SharedString::from(format!("{prefix}-check-{id}")))
                    .small()
                    .checked(shown)
                    .on_click(cx.listener(move |this, _: &bool, _, cx| this.toggle(&check_id, cx))),
            )
            .child(
                div()
                    .flex_none()
                    .w(IconSize::Medium.px(cx))
                    .children(icon.map(|i| chrome::icon(Icon::new(i), IconSize::Medium, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .when(!shown, |d| d.text_color(muted))
                    .child(title),
            )
            .children(elsewhere.map(|t| div().flex_none().text_color(muted).text_small().child(t)))
            .children(key)
    }
}

/// 끌어 놓기가 되는 자리인가: 같은 묶음 안(또는 묶음 맨 뒤 = 다음 묶음 머리 줄 앞)이고, 활동 바는 기본 명령이 올린 명령 뒤로 가지 않는다.
pub fn drag_allowed(rows: &[(SharedString, bool)], activity: bool, from: usize, to: usize) -> bool {
    if from >= rows.len() || to > rows.len() || to == from || to == from + 1 {
        return false;
    }
    let g = &rows[from].0;
    let same = (to < rows.len() && &rows[to].0 == g) || (to > 0 && &rows[to - 1].0 == g);
    if !same {
        return false;
    }
    if !activity {
        return true;
    }
    let mut out = rows.to_vec();
    crate::reorder::move_before(&mut out, from, to);
    let mut seen_added = false;
    for (gr, is_default) in out.iter().filter(|(gr, _)| gr == g) {
        let _ = gr;
        if seen_added && *is_default {
            return false;
        }
        seen_added |= !*is_default;
    }
    true
}

impl Render for ToolbarEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let idp = self.idp;
        let border = chrome::line_color(chrome::Line::Inner, cx);
        let list_focused = self.list_focus.contains_focused(window, cx);
        let current_focused = self.current_focus.contains_focused(window, cx);

        // 왼쪽: 메뉴 구조 그대로
        let filtered = self.filtered(cx);
        let count = filtered.len();
        let mut list = v_flex()
            .id(SharedString::from(format!("{idp}-editor-cands")))
            .debug_selector({
                let s = format!("{idp}-editor-cands");
                move || s.clone()
            })
            .key_context("LumiToolbarEditor")
            .track_focus(&self.list_focus)
            .on_key_down(cx.listener(Self::on_list_key))
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.cands_scroll)
            .vertical_scrollbar(&self.cands_scroll)
            .border_1()
            .border_color(border);
        let mut last_path: Option<String> = None;
        for (path, c) in filtered {
            if last_path.as_deref() != Some(path.as_str()) {
                list = list.child(
                    div().flex_none().px(layout::gap_sm(cx)).pt(layout::gap_sm(cx)).child(chrome::section_title(path.clone(), cx)),
                );
                last_path = Some(path);
            }
            let selected = self.cand_sel.as_ref() == Some(&c.id);
            list = list.child(self.row(true, &c.id, selected, list_focused, window, cx));
        }
        if count == 0 {
            list = list.child(chrome::EmptyState::new(t!("shell.toolbar.dialog.none")));
        }

        // 오른쪽: 지금 단추 순서
        let mut current = v_flex()
            .id(SharedString::from(format!("{idp}-editor-list")))
            .debug_selector({
                let s = format!("{idp}-editor-list");
                move || s.clone()
            })
            .key_context("LumiToolbarEditor")
            .track_focus(&self.current_focus)
            .on_key_down(cx.listener(Self::on_current_key))
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.current_scroll)
            .vertical_scrollbar(&self.current_scroll)
            .border_1()
            .border_color(border);
        let mut last_group: Option<SharedString> = None;
        let rows = self.current.clone();
        let table = Rc::new(self.drag_rows());
        let accent = cx.theme().primary;
        for (ix, (group, id)) in rows.iter().enumerate() {
            if last_group.as_ref().is_some_and(|g| g != group) {
                current = current.child(chrome::panel_divider(chrome::Line::Inner, cx));
            }
            last_group = Some(group.clone());
            let selected = self.current_sel.as_ref() == Some(id);
            let r = self.row(false, id, selected, current_focused, window, cx);
            let (icon, label) = {
                let reg = ActionRegistry::global(cx);
                (reg.get(id).and_then(|s| s.icon_name().cloned()), SharedString::from(reg.title(id, lumi_i18n::global())))
            };
            let scope = SharedString::from(format!("{idp}-rows"));
            let r = crate::reorder::attach_source(r, true, scope.clone(), ix, id.clone(), icon, label);
            let (table, activity) = (table.clone(), self.target == Target::Activity);
            let entity = cx.entity();
            current = current.child(crate::reorder::attach_target(
                r,
                scope,
                ix,
                true,
                accent,
                Rc::new(move |from, to, _| drag_allowed(&table, activity, from, to)),
                Rc::new(move |from, to, _, cx| {
                    entity.update(cx, |this, cx| {
                        this.drag_move(from, to, cx);
                    });
                }),
            ));
        }
        // 끄는 중 목록 가장자리에서 자동 스크롤
        let current = crate::reorder::auto_scroll::<crate::reorder::ReorderDrag, _>(current, &self.current_scroll, true, layout::row_h(cx));
        let (up, down) = (self.can_move(-1), self.can_move(1));
        h_flex()
            .size_full()
            .min_w_0()
            .gap(layout::gap_md(cx))
            .items_start()
            .child(
                v_flex()
                    .h_full()
                    // 왼쪽(명령)과 오른쪽(지금 버튼) 칸은 같은 폭(2026-11-13 사용자) — 전에는 왼쪽 55%
                    .flex_1()
                    .min_w_0()
                    .gap(layout::gap_sm(cx))
                    .child(chrome::section_title(t!("shell.toolbar.dialog.commands"), cx))
                    .child(SearchInput::new(SharedString::from(format!("{idp}-editor-find")), &self.query))
                    .child(list),
            )
            .child(
                v_flex()
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .gap(layout::gap_sm(cx))
                    .child(chrome::section_title(
                        match self.target {
                            Target::Toolbar => t!("shell.toolbar.dialog.toolbar"),
                            Target::Activity => t!("shell.activity.dialog.bar"),
                            Target::EditorToolbar => t!("shell.editor_toolbar.dialog.bar"),
                        },
                        cx,
                    ))
                    .child(current)
                    .child(
                        h_flex()
                            .flex_none()
                            .gap(layout::gap_sm(cx))
                            .child(
                                Button::new(SharedString::from(format!("{idp}-editor-up")))
                                    .debug_selector({
                                        let s = format!("{idp}-editor-up");
                                        move || s.clone()
                                    })
                                    .outline()
                                    .small()
                                    .label(t!("shell.toolbar.dialog.up"))
                                    .disabled(!up)
                                    .on_click(cx.listener(|this, _, _, cx| this.move_selected(-1, cx))),
                            )
                            .child(
                                Button::new(SharedString::from(format!("{idp}-editor-down")))
                                    .debug_selector({
                                        let s = format!("{idp}-editor-down");
                                        move || s.clone()
                                    })
                                    .outline()
                                    .small()
                                    .label(t!("shell.toolbar.dialog.down"))
                                    .disabled(!down)
                                    .on_click(cx.listener(|this, _, _, cx| this.move_selected(1, cx))),
                            ),
                    ),
            )
    }
}

/// 편집 결과를 설정에 적고 다시 그린다.
pub fn apply_edit(target: Target, prefs: ToolbarPrefs, cx: &mut App) {
    update_shell_prefs(cx, |p| *target.prefs_mut(p) = prefs.clone());
    cx.refresh_windows();
}
