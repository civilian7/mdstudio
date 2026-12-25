//! 상태 표시줄 칩 편집기(뷰 부품, 2026-10-27 · 2026-11-08 설정 대화상자 「도구 모음·단추」 쪽으로 옮김).
//!
//! 칩을 구역별로(왼쪽 | 편집기 | 실행) 나열한다. 줄마다 체크(= 보임)·이름. 고른 줄을 **같은 구역 안에서** 위/아래로
//! 옮긴다(구역 경계는 넘지 못한다. 왼쪽 구역은 사이에 진행 문구가 있어 순서 고정). 고칠 때마다 바로 설정
//! `[statusbar] hidden/order`에 쓴다. 접힘 우선순위(좁은 창)는 칩 고유 값이라 표시 순서와 무관하다.
//! 키: ↑↓ 고르기, Space 체크, Alt+↑↓ 옮기기.

use std::collections::BTreeSet;
use std::rc::Rc;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, Sizable as _, button::Button, checkbox::Checkbox, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_theme::layout;

use crate::chrome;
use crate::prefs::update_shell_prefs;
use crate::statusbar::{ChipDef, FIXED_GROUP, StatusbarPrefs, chips};

pub struct StatusbarEditor {
    pub prefs: StatusbarPrefs,
    defs: Vec<ChipDef>,
    pub sel: Option<&'static str>,
    focus: FocusHandle,
    scroll: ScrollHandle,
}

impl StatusbarEditor {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let defs = chips(cx);
        Self { prefs: crate::prefs::shell_prefs(cx).statusbar.clone(), sel: defs.first().map(|d| d.id), defs, focus: cx.focus_handle(), scroll: ScrollHandle::new() }
    }

    /// 칩·설정을 다시 읽는다(쪽을 다시 볼 때: 칩 메뉴 등 다른 길로 바뀐 값을 따라간다).
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.defs = chips(cx);
        self.prefs = crate::prefs::shell_prefs(cx).statusbar.clone();
        cx.notify();
    }

    /// 목록 초점.
    pub fn focus_handle(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// 사본을 설정에 쓰고 다시 그린다.
    fn save(&mut self, cx: &mut Context<Self>) {
        let prefs = self.prefs.clone();
        update_shell_prefs(cx, |p| p.statusbar = prefs.clone());
        cx.refresh_windows();
        cx.notify();
    }

    fn groups(&self) -> Vec<u8> {
        let mut g: Vec<u8> = self.defs.iter().map(|d| d.group).collect();
        g.sort();
        g.dedup();
        g
    }

    fn default_ids(&self, group: u8) -> Vec<&'static str> {
        self.defs.iter().filter(|d| d.group == group).map(|d| d.id).collect()
    }

    /// 구역의 지금 순서(고정 구역은 기본 순서).
    pub fn ids(&self, group: u8) -> Vec<&'static str> {
        let d = self.default_ids(group);
        if group == FIXED_GROUP { d } else { self.prefs.arrange(d.iter().map(|id| (*id, *id)).collect()) }
    }

    fn flat(&self) -> Vec<&'static str> {
        self.groups().into_iter().flat_map(|g| self.ids(g)).collect()
    }

    fn group_of(&self, id: &str) -> Option<u8> {
        self.defs.iter().find(|d| d.id == id).map(|d| d.group)
    }

    pub fn can_move(&self, dir: isize) -> bool {
        let Some(id) = self.sel else { return false };
        let Some(g) = self.group_of(id).filter(|g| *g != FIXED_GROUP) else { return false };
        let ids = self.ids(g);
        let Some(ix) = ids.iter().position(|x| *x == id) else { return false };
        let to = ix as isize + dir;
        to >= 0 && (to as usize) < ids.len()
    }

    pub fn move_selected(&mut self, dir: isize, cx: &mut Context<Self>) {
        if !self.can_move(dir) {
            return;
        }
        let id = self.sel.unwrap();
        let g = self.group_of(id).unwrap();
        let mut ids = self.ids(g);
        let ix = ids.iter().position(|x| *x == id).unwrap();
        ids.swap(ix, (ix as isize + dir) as usize);
        let default = self.default_ids(g);
        self.prefs.set_group_order(&default, &ids);
        self.save(cx);
    }

    /// 끌어 놓기: 구역 `g`의 `from` 번째 칩을 `to` 번째 앞으로(`to == 길이`면 맨 뒤). 고정 구역·제자리면 `false`.
    pub fn drag_move(&mut self, g: u8, from: usize, to: usize, cx: &mut Context<Self>) -> bool {
        let mut ids = self.ids(g);
        if g == FIXED_GROUP || from >= ids.len() || to > ids.len() || to == from || to == from + 1 {
            return false;
        }
        self.sel = Some(ids[from]);
        crate::reorder::move_before(&mut ids, from, to);
        let default = self.default_ids(g);
        self.prefs.set_group_order(&default, &ids);
        self.save(cx);
        true
    }

    pub fn toggle(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let show = self.prefs.is_hidden(id);
        self.prefs.set_shown(id, show);
        self.save(cx);
    }

    /// 기본값으로 되돌리고 바로 쓴다. 모르는 ID 는 남긴다.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        let known: BTreeSet<String> = self.defs.iter().map(|d| d.id.to_string()).collect();
        self.prefs.reset(&known);
        self.save(cx);
    }

    fn on_key(&mut self, ev: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        let flat = self.flat();
        let pos = self.sel.and_then(|s| flat.iter().position(|x| *x == s));
        match (k.key.as_str(), k.modifiers.alt) {
            ("up", true) => self.move_selected(-1, cx),
            ("down", true) => self.move_selected(1, cx),
            ("up", false) => self.sel = flat.get(pos.map_or(0, |p| p.saturating_sub(1))).copied(),
            ("down", false) => self.sel = flat.get(pos.map_or(0, |p| (p + 1).min(flat.len().saturating_sub(1)))).copied(),
            ("space", false) => {
                if let Some(id) = self.sel {
                    self.toggle(id, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for StatusbarEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tr = lumi_i18n::global();
        let focused = self.focus.contains_focused(window, cx);
        let muted = cx.theme().muted_foreground;
        let hover = cx.theme().list_hover;
        let mut list = v_flex()
            .id("lumi-sb-editor-list")

            .debug_selector(|| "lumi-sb-editor-list".to_string())
            .key_context("LumiToolbarEditor")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .vertical_scrollbar(&self.scroll)
            .border_1()
            .border_color(chrome::line_color(chrome::Line::Inner, cx));
        for g in self.groups() {
            list = list.child(
                div()
                    .flex_none()
                    .px(layout::gap_sm(cx))
                    .pt(layout::gap_sm(cx))
                    .child(chrome::section_title(tr.tr(&format!("shell.statusbar.group.{g}")), cx)),
            );
            let ids = self.ids(g);
            let count = ids.len();
            let movable = g != FIXED_GROUP;
            let scope = SharedString::from(format!("lumi-sb-rows-{g}"));
            let accent = cx.theme().primary;
            let entity = cx.entity();
            let allow: Rc<dyn Fn(usize, usize, &App) -> bool> = Rc::new(|_, _, _| true);
            for (ix, id) in ids.into_iter().enumerate() {
                let def = self.defs.iter().find(|d| d.id == id).unwrap();
                let shown = !self.prefs.is_hidden(id);
                let selected = self.sel == Some(id);
                let row = h_flex()
                        .id(SharedString::from(format!("lumi-sb-row-{id}")))
                        .debug_selector(move || format!("lumi-sb-row-{id}"))
                        .flex_none()
                        .w_full()
                        .h(layout::row_h(cx))
                        .px(layout::gap_sm(cx))
                        .gap(layout::gap_icon(cx))
                        .items_center()
                        .when_some(chrome::row_bg(selected, focused, cx), |el, bg| el.bg(bg))
                        .when(!selected, |el| el.hover(move |s| s.bg(hover)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                                this.focus.focus(window, cx);
                                this.sel = Some(id);
                                cx.notify();
                            }),
                        )
                        .child(
                            Checkbox::new(SharedString::from(format!("lumi-sb-check-{id}")))
                                .small()
                                .checked(shown)
                                .on_click(cx.listener(move |this, _: &bool, _, cx| this.toggle(id, cx))),
                        )
                        .child(div().flex_1().min_w_0().when(!shown, |d| d.text_color(muted)).child(tr.tr(def.title_key)));
                list = list.child(if movable {
                    let row = crate::reorder::attach_source(row, true, scope.clone(), ix, id, None, tr.tr(def.title_key));
                    let e = entity.clone();
                    crate::reorder::attach_target(
                        row,
                        scope.clone(),
                        ix,
                        true,
                        accent,
                        allow.clone(),
                        Rc::new(move |from, to, _, cx| {
                            e.update(cx, |this, cx| {
                                this.drag_move(g, from, to, cx);
                            });
                        }),
                    )
                } else {
                    row
                });
            }
            // 구역 맨 뒤로 놓는 자리(마지막 줄 아래 얇은 띠)
            if movable {
                let e = entity.clone();
                list = list.child(crate::reorder::attach_target(
                    div().id(SharedString::from(format!("lumi-sb-end-{g}"))).debug_selector(move || format!("lumi-sb-end-{g}")).flex_none().w_full().h(layout::gap_md(cx)),
                    scope.clone(),
                    count,
                    true,
                    accent,
                    allow.clone(),
                    Rc::new(move |from, to, _, cx| {
                        e.update(cx, |this, cx| {
                            this.drag_move(g, from, to, cx);
                        });
                    }),
                ));
            }
        }
        // 끄는 중 목록 가장자리에서 자동 스크롤
        let list = crate::reorder::auto_scroll::<crate::reorder::ReorderDrag, _>(list, &self.scroll, true, layout::row_h(cx));
        let (up, down) = (self.can_move(-1), self.can_move(1));
        v_flex().size_full().min_w_0().gap(layout::gap_sm(cx)).child(list).child(
            h_flex()
                .flex_none()
                .gap(layout::gap_sm(cx))
                .child(
                    Button::new("lumi-sb-up")
                        .debug_selector(|| "lumi-sb-up".to_string())
                        .outline()
                        .small()
                        .label(t!("shell.toolbar.dialog.up"))
                        .disabled(!up)
                        .on_click(cx.listener(|this, _, _, cx| this.move_selected(-1, cx))),
                )
                .child(
                    Button::new("lumi-sb-down")
                        .debug_selector(|| "lumi-sb-down".to_string())
                        .outline()
                        .small()
                        .label(t!("shell.toolbar.dialog.down"))
                        .disabled(!down)
                        .on_click(cx.listener(|this, _, _, cx| this.move_selected(1, cx))),
                ),
        )
    }
}
