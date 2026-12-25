//! 문서 탭 줄(가운데 편집 영역): 도구 창 탭 줄과 **같은 규격**([`crate::chrome::tab_strip`]·[`crate::chrome::tab_item`]).
//!
//! - 높이 `bar_h`(32, 아래 1px 선 포함), 줄 바탕 = 탭 바탕(`component.tab.bg` = 패널 바탕), 아래 선 `tab.under_border`.
//! - 고른 탭: 아래 2px 주색 밑줄 + `tab.fg` 글자. 나머지: `tab.fg_muted`, 마우스를 올리면 `tab.hover_bg`.
//! - 닫기(×): 탭 오른쪽 안쪽, 마우스를 올렸거나 활성일 때 보인다.
//! - 2026-10-26 사용자 "좌우 사이드바와 가운데 워크스페이스의 탭 높이와 모양을 맞추자"로 크롬식 탭(위 둥근 모서리 +
//!   아래 오목 곡선, 2026-10-15 결정의 '안쪽 둥근 모서리 금지' 예외)을 없앴다. 이제 예외가 없다.
//! - 수정됨 표시 `●`(제목 뒤)와 툴팁(파일 경로 등)을 탭마다 줄 수 있다.
//! - 넘치면 가로로 스크롤된다. 새 탭 단추(`+`, [`DocTabBar::new_tab`])는 스크롤 밖 마지막 탭 바로 뒤에 있어
//!   탭이 넘쳐도 늘 보인다. 지금 탭은 늘 온전히(제목·닫기 ×까지) 보이게 스크롤하고, 넘치면 줄 오른쪽 끝에
//!   열린 탭 목록 단추([`DocTabBar::tab_list`])를 둔다(2026-10-29, docs/24 '탭 줄 규격').
//! - 끌어서 순서 바꾸기([`DocTabBar::on_move`]): 탭을 끌어 다른 탭 위에 놓으면 그 탭 **앞**에, `+` 와 그 뒤 빈칸에
//!   놓으면 맨 뒤에 들어간다. 끄는 동안 들어갈 자리 왼쪽에 2px 세로 막대(`drag_border`)를 그린다. 같은 자리면 안 그린다.
//! - 가운데 버튼 누르기 = 닫기(닫을 수 있는 탭만). 오른쪽 누르기 = 그 탭을 고르고 문맥 메뉴([`DocTabBar::context_menu`]):
//!   메뉴 명령은 "지금 탭"에 작용하므로 먼저 고른다(docs/32 동작 T4·T9).
//! - 고정 탭([`DocTab::pinned`], docs/33 D36): 닫기(×) 자리에 늘 보이는 핀 단추(누르면 [`DocTabBar::on_unpin`]),
//!   가운데 버튼으로 닫히지 않는다. 고정 탭을 왼쪽에 모으고 끌기 범위를 지키는 일은 탭 줄 주인이 한다.

use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenu, PopupMenuItem},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use lumi_theme::layout::{self, IconSize};

use crate::chrome::{self, hsla};

/// 탭 하나.
pub struct DocTab {
    pub label: SharedString,
    /// 제목 앞(아이콘, 색 띠 등).
    pub prefix: Option<AnyElement>,
    pub closable: bool,
    /// 저장하지 않은 변경이 있다: 제목 뒤에 `●`(닫기 단추 왼쪽).
    pub modified: bool,
    /// 마우스를 올리면 보일 글(예: 파일 전체 경로).
    pub tooltip: Option<SharedString>,
    /// 고정 탭: 닫기 대신 핀 단추, 가운데 버튼 닫기 없음.
    pub pinned: bool,
}

impl DocTab {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            prefix: None,
            closable: false,
            modified: false,
            tooltip: None,
            pinned: false,
        }
    }

    /// 고정 탭(핀).
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// 수정됨 표시(`●`).
    pub fn modified(mut self, modified: bool) -> Self {
        self.modified = modified;
        self
    }

    /// 툴팁 글.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }
}

type IndexHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;
/// (끈 탭 위치, 넣을 자리 = 이 위치의 탭 **앞**, `0..=탭 수`).
type MoveHandler = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;
/// 탭 문맥 메뉴 만들기(누른 탭을 고른 뒤 부른다).
type MenuBuilder = Rc<dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu>;

/// 끌고 있는 탭(같은 탭 줄 안에서만 받는다).
#[derive(Clone)]
pub struct DraggedDocTab {
    bar: SharedString,
    ix: usize,
    label: SharedString,
}

impl DraggedDocTab {
    /// 끌기가 시작된 탭 줄의 id(다른 탭 줄·본문이 받을 때 어디서 왔는지 가린다 — MDStudio 편집 그룹).
    pub fn bar_id(&self) -> &SharedString {
        &self.bar
    }

    /// 그 탭 줄 안에서 끈 탭의 차례.
    pub fn index(&self) -> usize {
        self.ix
    }

    /// 이 탭을 `to` 자리 앞에 놓으면 실제로 움직이는가(제자리·바로 뒤 자리는 그대로다).
    fn moves_to(&self, bar: &SharedString, to: usize) -> bool {
        self.bar == *bar && to != self.ix && to != self.ix + 1
    }
}

/// 끄는 동안 마우스 밑에 그리는 탭 이름.
struct DocTabDragPreview {
    label: SharedString,
}

impl Render for DocTabDragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 도구 창 탭을 끌 때와 같은 상자
        chrome::tab_drag_ghost(None, self.label.clone(), cx).max_w(tab_max_w(cx)).overflow_hidden()
    }
}

/// 문서 탭 줄.
#[derive(IntoElement)]
pub struct DocTabBar {
    id: SharedString,
    tabs: Vec<DocTab>,
    selected: usize,
    on_select: Option<IndexHandler>,
    on_close: Option<IndexHandler>,
    on_move: Option<MoveHandler>,
    context_menu: Option<MenuBuilder>,
    /// 닫기 칸 툴팁: (제목, 닫기 액션). 툴팁에 그 액션의 단축키(Ctrl+F4)가 붙는다(docs/32 T1).
    close_action: Option<(SharedString, Box<dyn Action>)>,
    /// 새 탭 단추: (툴팁 제목, 보낼 액션). 툴팁에 그 액션의 단축키가 붙는다.
    new_tab: Option<(SharedString, Box<dyn Action>)>,
    /// 열린 탭 목록 단추(탭이 넘칠 때만 줄 오른쪽 끝): (툴팁 제목, 보낼 액션).
    tab_list: Option<(SharedString, Box<dyn Action>)>,
    /// 고정 탭의 핀 단추를 눌렀다(고정 해제), 핀 단추 툴팁.
    on_unpin: Option<(IndexHandler, SharedString)>,
    /// 줄 오른쪽 끝 고정 자리(탭 스크롤 밖, 열린 탭 목록 단추 뒤): 앱이 넣는 위젯(MDStudio 보기 형태 세그먼트). 기본 없음.
    trailing: Option<AnyElement>,
    /// 넘칠 때 탭 줄 양끝에 `<` `>` 굴리기 단추를 그린다(기본 꺼짐).
    scroll_buttons: bool,
    /// 열린 탭 전체를 고르는 드롭다운 단추의 툴팁(있으면 탭이 둘 이상일 때 줄 오른쪽에 `v` 단추를 둔다).
    tab_dropdown: Option<SharedString>,
}

impl DocTabBar {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            tabs: Vec::new(),
            selected: 0,
            on_select: None,
            on_close: None,
            on_move: None,
            context_menu: None,
            close_action: None,
            new_tab: None,
            tab_list: None,
            on_unpin: None,
            trailing: None,
            scroll_buttons: false,
            tab_dropdown: None,
        }
    }

    /// 줄 오른쪽 끝 고정 자리에 위젯을 둔다(탭을 굴려도 늘 보인다). 높이는 줄(`bar_h`) 안에서 가운데 맞춤된다.
    /// 열린 탭 전체를 목록으로 고르는 드롭다운 단추(`{id}-dropdown`, 굴리기 단추와 같은 모양). 현재 탭에 체크, 저장 안 한 탭은 `●`.
    pub fn tab_dropdown(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tab_dropdown = Some(tooltip.into());
        self
    }

    /// 탭이 넘칠 때 줄 양끝에 굴리기 단추(`<`·`>`, 선택자 `{id}-scroll-left`·`{id}-scroll-right`)를 둔다. 마우스 휠은 늘 가로로 굴린다.
    pub fn scroll_buttons(mut self, on: bool) -> Self {
        self.scroll_buttons = on;
        self
    }

    /// 요소 선택자 `{id}-trailing`.
    pub fn trailing(mut self, el: impl IntoElement) -> Self {
        self.trailing = Some(el.into_any_element());
        self
    }

    /// 탭이 넘치면(지난 그리기에서 가로 스크롤이 생겼으면) 줄 오른쪽 끝에 열린 탭 목록 단추를 둔다.
    /// 누르면 `action`을 보낸다(툴팁 = `title` + 단축키).
    pub fn tab_list(mut self, title: impl Into<SharedString>, action: Box<dyn Action>) -> Self {
        self.tab_list = Some((title.into(), action));
        self
    }

    /// 고정 탭의 핀 단추를 누르면(고정 해제) 부른다. `tooltip`은 핀 단추 툴팁.
    pub fn on_unpin(mut self, tooltip: impl Into<SharedString>, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_unpin = Some((Rc::new(f), tooltip.into()));
        self
    }

    pub fn tabs(mut self, tabs: impl IntoIterator<Item = DocTab>) -> Self {
        self.tabs.extend(tabs);
        self
    }

    pub fn selected(mut self, ix: usize) -> Self {
        self.selected = ix;
        self
    }

    pub fn on_select(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    pub fn on_close(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// 탭을 끌어 놓았다: `(끈 탭 위치, 넣을 자리)`. 넣을 자리는 그 위치의 탭 앞(`탭 수`면 맨 뒤)이다.
    /// 제자리 놓기는 부르지 않는다.
    pub fn on_move(mut self, f: impl Fn(usize, usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }

    /// 탭 문맥 메뉴(오른쪽 누르기). 누른 탭을 먼저 고르므로(`on_select`) 메뉴는 "지금 탭" 명령을 쓰면 된다.
    pub fn context_menu(
        mut self,
        f: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> Self {
        self.context_menu = Some(Rc::new(f));
        self
    }

    /// 닫기 칸 툴팁 = `title` + `action`의 단축키(누르기는 `on_close`가 한다).
    pub fn close_action(mut self, title: impl Into<SharedString>, action: Box<dyn Action>) -> Self {
        self.close_action = Some((title.into(), action));
        self
    }

    /// 마지막 탭 뒤에 새 탭 단추(`+`)를 둔다. 누르면 `action`을 보낸다(툴팁 = `title` + 단축키).
    pub fn new_tab(mut self, title: impl Into<SharedString>, action: Box<dyn Action>) -> Self {
        self.new_tab = Some((title.into(), action));
        self
    }
}

/// 지금 탭을 드러낼지 판단하는 값(지난번과 다를 때만 스크롤한다).
#[derive(Clone, PartialEq)]
struct RevealKey {
    selected: usize,
    count: usize,
    label: Option<(SharedString, bool, bool)>,
    window_w: i32,
    view_w: i32,
    ui: i32,
}

/// 탭 최대 폭(UI 13px 일 때 240, 확대·축소를 따른다).
fn tab_max_w(cx: &App) -> Pixels {
    px(layout::scale(lumi_theme::ui_font_size(cx).as_f32(), 240.0))
}

/// (내용 바탕, 탭 줄 바탕, 탭 줄 아래 선, 마우스 올림 바탕). 탭 줄 바탕은 이제 내용 바탕과 같다([`chrome::tab_colors`]).
pub fn doc_tab_colors(cx: &App) -> (Hsla, Hsla, Hsla, Hsla) {
    let t = lumi_theme::tokens(crate::current_theme(cx));
    let c = chrome::tab_colors(cx);
    (hsla(t.semantic.surface.panel), c.bg, c.line, c.hover_bg)
}

impl RenderOnce for DocTabBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // 탭 줄 스크롤 핸들(끌기 자동 스크롤이 쓴다). RenderOnce 라 줄 ID 로 키를 건 상태에 둬 다시 그려도 유지된다.
        let scroll_handle = window.use_keyed_state(SharedString::from(format!("{}-scroll-handle", self.id)), cx, |_, _| ScrollHandle::new()).read(cx).clone();
        let _c = chrome::tab_colors(cx);
        let ui = lumi_theme::ui_font_size(cx);
        let min_w = px(layout::scale(ui.as_f32(), 60.0));
        // 탭 하나가 줄(스크롤 칸)보다 넓으면 그 탭의 닫기 ×가 잘린다: 최대 폭을 지난 그리기의 줄 폭으로도 묶어
        // 제목만 말줄임되게 한다(아이콘·×는 flex_none 이라 늘 남는다).
        let view_w = scroll_handle.bounds().size.width;
        let max_w = if view_w > min_w { tab_max_w(cx).min(view_w) } else { tab_max_w(cx) };
        let selected = self.selected;
        let count = self.tabs.len();
        // 지금 탭이 늘 온전히 보이게(2026-10-29 사용자 보고: 새로 연 탭이 줄 오른쪽 끝에서 잘려 ×가 안 보였다).
        // 지금 탭·탭 수·그 제목·창 폭·줄 폭 중 하나가 바뀌면 스크롤 칸에 "이 탭이 보이게"를 건다. 실제 이동은 이번 그리기의
        // prepaint 에서 실제 탭 경계로 한다(`ScrollHandle::scroll_to_item`, 최소 이동) — 레이아웃이 끝난 뒤라 새 탭도 맞다.
        // 바뀌지 않으면 걸지 않으므로 휠로 굴린 자리는 그대로 둔다.
        if count > 0 {
            let key = RevealKey {
                selected,
                count,
                label: self.tabs.get(selected).map(|t| (t.label.clone(), t.modified, t.pinned)),
                window_w: window.viewport_size().width.as_f32().round() as i32,
                view_w: view_w.as_f32().round() as i32,
                ui: (ui.as_f32() * 10.0).round() as i32,
            };
            let state = window.use_keyed_state(SharedString::from(format!("{}-reveal", self.id)), cx, |_, _| None::<RevealKey>);
            if state.read(cx).as_ref() != Some(&key) {
                state.update(cx, |s, _| *s = Some(key));
                scroll_handle.scroll_to_item(selected.min(count - 1));
            }
        }
        let overflowing = scroll_handle.max_offset().x > layout::LINE / 2.0;
        // 굴리기 단추: 한 번에 줄 폭의 절반(최소 80px)씩. 끝에 닿으면 흐리게.
        let scroll_btn = |dir: i32, scroll_handle: &ScrollHandle, id: &SharedString, cx: &App| {
            let off = scroll_handle.offset();
            let max = scroll_handle.max_offset().x;
            let at_end = if dir < 0 { off.x >= px(-0.5) } else { -off.x >= max - px(0.5) };
            let step = (view_w * 0.5).max(px(80.));
            let handle = scroll_handle.clone();
            let name = if dir < 0 { "left" } else { "right" };
            let selector = format!("{id}-scroll-{name}");
            div().flex_none().debug_selector(move || selector.clone()).child(
                Button::new(SharedString::from(format!("{id}-scroll-{name}")))
                    .icon(Icon::new(if dir < 0 { IconName::ChevronLeft } else { IconName::ChevronRight }))
                    .with_size(chrome::icon_button_size(IconSize::Medium, cx))
                    .ghost()
                    .disabled(at_end)
                    .on_click(move |_, _, _| {
                        let o = handle.offset();
                        let max = handle.max_offset().x;
                        let nx = if dir < 0 { (o.x + step).min(px(0.)) } else { (o.x - step).max(-max) };
                        handle.set_offset(point(nx, o.y));
                    }),
            )
        };
        let show_scroll_buttons = self.scroll_buttons && overflowing;
        // 열린 탭 전체 드롭다운(탭이 둘 이상일 때): 고르면 그 탭으로(`on_select`)
        let dropdown = self.tab_dropdown.clone().filter(|_| count >= 2).map(|tip| {
            let entries: Vec<(SharedString, bool)> = self.tabs.iter().map(|t| (t.label.clone(), t.modified)).collect();
            let pick = self.on_select.clone();
            let selector = format!("{}-dropdown", self.id);
            div().flex_none().debug_selector({
                let s = selector.clone();
                move || s.clone()
            })
            .child(
                Button::new(SharedString::from(selector))
                    .icon(Icon::new(IconName::ChevronDown))
                    .with_size(chrome::icon_button_size(IconSize::Medium, cx))
                    .ghost()
                    .tooltip(tip)
                    .dropdown_menu(move |mut m, _, _| {
                        for (ix, (label, modified)) in entries.iter().enumerate() {
                            let text = if *modified { format!("● {label}") } else { label.to_string() };
                            let pick = pick.clone();
                            m = m.item(PopupMenuItem::new(text).checked(ix == selected).on_click(move |_, window, cx| {
                                if let Some(f) = &pick {
                                    f(ix, window, cx);
                                }
                            }));
                        }
                        m
                    }),
            )
        });
        let id = self.id.clone();
        let drag_border = cx.theme().drag_border;
        let on_move = self.on_move.clone();
        let tab_move = on_move.clone();
        let context_menu = self.context_menu.clone();

        let tabs = self.tabs.into_iter().enumerate().map(|(ix, tab)| {
            let active = ix == selected;
            let group: SharedString = format!("{id}-g{ix}").into();
            let on_select = self.on_select.clone();
            let on_close = self.on_close.clone();
            let (right_select, middle_close) = (on_select.clone(), on_close.clone());
            let pinned = tab.pinned;
            let closable = tab.closable && !pinned;
            let menu = context_menu.clone();
            // 고친 표시: 닫기 칸 자리에 점(주색 원 7px)을 그린다 — 마우스를 올리면 ×로 바뀐다(VS Code 와 같다). 글자 ●가 아니라 그린 원이라 가운데가 맞는다.
            let is_modified = tab.modified;
            let dot_color = cx.theme().primary;
            let dot = |group: SharedString| {
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .group_hover(group, |s| s.opacity(0.))
                    .child(div().size(px(7.)).rounded_full().bg(dot_color))
            };
            let tooltip = tab.tooltip.clone();
            let drag = DraggedDocTab { bar: id.clone(), ix, label: tab.label.clone() };
            let (bar_over, bar_drop) = (id.clone(), id.clone());
            let on_drop_move = tab_move.clone();
            let close_tip = self.close_action.as_ref().map(|(t, a)| (t.clone(), a.boxed_clone()));
            let pin = pinned.then(|| {
                let unpin = self.on_unpin.clone();
                let (muted, fg2, hover_bg) = (cx.theme().muted_foreground, cx.theme().foreground, cx.theme().list_hover);
                div()
                    .id(SharedString::from(format!("{id}-pin-{ix}")))
                    .debug_selector({
                        let s = format!("{id}-pin-{ix}");
                        move || s.clone()
                    })
                    .flex_none()
                    .size(layout::close_box(cx))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(layout::RADIUS_MINI)
                    .cursor_pointer()
                    .text_color(if active { fg2 } else { muted })
                    .hover(move |s| s.bg(hover_bg).text_color(fg2))
                    .child(chrome::icon(gpui_kit::assets::IconName::Pin, IconSize::Small, cx))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .when_some(unpin, |d, (f, tip)| {
                        d.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                            .on_click(move |_, window, cx| f(ix, window, cx))
                    })
            });
            // 고친 탭의 닫기 단추는 점이 있는 동안 숨겨 두고 마우스를 올리면 나타난다
            let dot_group = group.clone();
            let close = closable.then(|| {
                let selector = format!("{id}-close-{ix}");
                chrome::close_button(SharedString::from(selector.clone()), cx)
                    .debug_selector(move || selector.clone())
                    .when(!active || is_modified, |d| d.opacity(0.).group_hover(group.clone(), |s| s.opacity(1.)))
                    .when_some(close_tip, |d, (title, action)| {
                        d.tooltip(move |window, cx| {
                            gpui_kit::component::tooltip::Tooltip::new(title.clone())
                                .action(action.as_ref(), None)
                                .build(window, cx)
                        })
                    })
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &on_close {
                            f(ix, window, cx);
                        }
                    })
            });
            let selector = format!("{id}-tab-{ix}");
            // 겉모양 = 도구 창 탭과 같은 공용 탭(`chrome::tab_item`)
            chrome::tab_item(SharedString::from(format!("{id}-tab-{ix}")), active, group.clone(), cx)
                .debug_selector(move || selector.clone())
                .min_w(min_w)
                .max_w(max_w)
                .children(tab.prefix.map(|p| div().flex_none().flex().items_center().child(p)))
                .child(chrome::tab_title(tab.label).flex_1())
                .children(pin)
                .children(match (closable, is_modified) {
                    (true, true) => close.map(|btn| div().relative().flex_none().child(btn).child(dot(dot_group.clone()))),
                    (true, false) => close.map(|btn| div().flex_none().child(btn)),
                    // 닫을 수 없는 탭(고정 등)은 점만
                    (false, true) => Some(div().relative().flex_none().size(layout::close_box(cx)).child(dot(dot_group.clone()))),
                    (false, false) => None,
                })
                .when_some(tooltip, |this, tip| {
                    this.tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                })
                .on_click(move |_, window, cx| {
                    if let Some(f) = &on_select {
                        f(ix, window, cx);
                    }
                })
                // 오른쪽 누르기: 문맥 메뉴가 "지금 탭"에 작용하도록 먼저 고른다(메뉴는 바깥 `context_menu`가 연다).
                .when(menu.is_some(), |this| {
                    this.on_mouse_down(MouseButton::Right, move |_, window, cx| {
                        if let Some(f) = &right_select {
                            f(ix, window, cx);
                        }
                    })
                })
                // 가운데 버튼 = 닫기(브라우저·VS Code 와 같다)
                .when(closable, |this| {
                    this.on_mouse_up(MouseButton::Middle, move |_, window, cx| {
                        if let Some(f) = &middle_close {
                            f(ix, window, cx);
                        }
                    })
                })
                .when(tab_move.is_some(), |this| {
                    this.on_drag(drag, |d, _, _, cx| {
                        cx.stop_propagation();
                        let label = d.label.clone();
                        cx.new(|_| DocTabDragPreview { label })
                    })
                    // 놓을 자리 = 이 탭 앞: 왼쪽 막대.
                    .drag_over::<DraggedDocTab>(move |s, d, _, _| {
                        if d.moves_to(&bar_over, ix) { s.border_l_2().border_color(drag_border) } else { s }
                    })
                    .on_drop(move |d: &DraggedDocTab, window, cx| {
                        if d.moves_to(&bar_drop, ix)
                            && let Some(f) = &on_drop_move
                        {
                            f(d.ix, ix, window, cx);
                        }
                    })
                })
                .map(|el| match menu {
                    Some(menu) => el.context_menu(move |m, window, cx| menu(m, window, cx)).into_any_element(),
                    None => el.into_any_element(),
                })
        });

        // `+` 와 그 뒤 빈칸: 탭을 놓으면 맨 뒤로.
        let (bar_over, bar_drop) = (id.clone(), id.clone());
        let new_button = self.new_tab.map(|(title, action)| {
            let tip = action.boxed_clone();
            let selector = format!("{id}-new");
            div().flex_none().debug_selector(move || selector.clone()).child(
                Button::new(SharedString::from(format!("{id}-new")))
                    .icon(Icon::new(IconName::Plus))
                    .with_size(chrome::icon_button_size(IconSize::Medium, cx))
                    .ghost()
                    .tooltip_with_action(title, tip.as_ref(), None)
                    .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx)),
            )
        });
        let tail_selector = format!("{id}-tail");
        let tail = h_flex()
            .id(SharedString::from(format!("{id}-tail")))
            .debug_selector(move || tail_selector.clone())
            .flex_1()
            .min_w(layout::close_box(cx) + layout::gap_sm(cx))
            .h_full()
            .items_center()
            .children(new_button)
            .when_some(on_move, |this, f| {
                this.drag_over::<DraggedDocTab>(move |s, d, _, _| {
                    if d.moves_to(&bar_over, count) { s.border_l_2().border_color(drag_border) } else { s }
                })
                .on_drop(move |d: &DraggedDocTab, window, cx| {
                    if d.moves_to(&bar_drop, count) {
                        f(d.ix, count, window, cx);
                    }
                })
            });

        // 열린 탭 목록(넘칠 때만, 줄 오른쪽 끝): 창 메뉴 '창 목록...'과 같은 명령을 보낸다.
        let list_button = self.tab_list.filter(|_| overflowing).map(|(title, action)| {
            let tip = action.boxed_clone();
            let selector = format!("{id}-list");
            div().flex_none().debug_selector(move || selector.clone()).child(
                Button::new(SharedString::from(format!("{id}-list")))
                    .icon(Icon::new(IconName::ChevronDown))
                    .with_size(chrome::icon_button_size(IconSize::Medium, cx))
                    .ghost()
                    .tooltip_with_action(title, tip.as_ref(), None)
                    .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx)),
            )
        });

        // 줄 겉모양 = 도구 창 탭 줄과 같은 공용 규격(`chrome::tab_strip`)
        let strip_selector = self.id.to_string();
        chrome::tab_strip(cx)
            .id(self.id.clone())
            .debug_selector(move || strip_selector.clone())
            .children(dropdown)
            .children(show_scroll_buttons.then(|| scroll_btn(-1, &scroll_handle, &self.id, cx)))
            .child(
                // 탭만 가로로 스크롤된다(넘치지 않으면 탭 너비만큼, 넘치면 줄어들어 스크롤). `+`는 늘 보인다.
                // 탭은 스크롤 칸의 **바로 아래 자식**이어야 한다: 스크롤 폭(내용 크기)과 `scroll_to_item`이 자식마다 경계를 쓴다.
                // (전에는 탭을 감싼 h_flex 하나가 자식이라 그 폭이 칸 폭과 같아 넘쳐도 스크롤이 안 됐고 끝 탭이 잘린 채였다.)
                crate::reorder::auto_scroll::<DraggedDocTab, _>(
                    h_flex()
                        .id(SharedString::from(format!("{}-scroll", self.id)))
                        .debug_selector({
                            let s = format!("{}-scroll", self.id);
                            move || s.clone()
                        })
                        .flex_initial()
                        .min_w_0()
                        .h_full()
                        .gap(layout::gap_sm(cx))
                        .overflow_x_scroll()
                        .track_scroll(&scroll_handle)
                        // 세로 휠을 가로 굴리기로(가로 휠·트랙패드는 기본 동작 그대로): 탭이 많아도 휠로 훑을 수 있다
                        .on_scroll_wheel({
                            let handle = scroll_handle.clone();
                            move |ev, window, cx| {
                                let d = ev.delta.pixel_delta(window.line_height());
                                if d.y.abs() > d.x.abs() {
                                    let o = handle.offset();
                                    let max = handle.max_offset().x;
                                    handle.set_offset(point((o.x + d.y).min(px(0.)).max(-max), o.y));
                                    cx.stop_propagation();
                                    window.refresh();
                                }
                            }
                        }),
                    &scroll_handle,
                    false,
                    layout::row_h(cx) * 2.0,
                )
                .when(count == 0, |d| d.child(div()))
                .children(tabs),
            )
            .children(show_scroll_buttons.then(|| scroll_btn(1, &scroll_handle, &self.id, cx)))
            .child(tail)
            .children(list_button)
            .children(self.trailing.map(|el| {
                let selector = format!("{}-trailing", self.id);
                h_flex().flex_none().h_full().items_center().debug_selector(move || selector.clone()).child(el)
            }))
    }
}
