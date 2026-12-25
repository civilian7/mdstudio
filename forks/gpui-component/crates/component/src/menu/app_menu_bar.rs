// lumiStudio: 수정함 (2026-10-15) — 메뉴 모양(접근 키 밑줄·키캡·아이콘 열·행 높이 28px), lumi_menu.rs 참고
use crate::{
    Selectable, Sizable,
    actions::{Cancel, SelectLeft, SelectRight},
    button::{Button, ButtonVariants},
    global_state::GlobalState,
    h_flex,
    menu::PopupMenu,
};
use crate::lumi_text::TextRoleExt as _;
use gpui::{
    App, AppContext as _, ClickEvent, Context, DismissEvent, Entity, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, OwnedMenu, OwnedMenuItem,
    ParentElement, Pixels, Render, Role, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, anchored, canvas, deferred, div, prelude::FluentBuilder, px,
};

const CONTEXT: &str = "AppMenuBar";
pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
    ]);
}

/// The application menu bar, for Windows and Linux.
pub struct AppMenuBar {
    menus: Vec<Entity<AppMenu>>,
    selected_index: Option<usize>,
    action_context: Option<FocusHandle>,
    /// lumiStudio: 막대가 쓸 수 있는 너비(그린 뒤 잰 값, 0이면 아직 모름).
    bar_width: Pixels,
    /// lumiStudio: 막대에 보이는 메뉴 수. 나머지는 `»` 메뉴 안으로 들어간다.
    visible: usize,
    /// lumiStudio: `»` 넘침 메뉴(숨은 메뉴가 있을 때만). 만든 때의 보이는 수와 함께 둔다.
    overflow: Option<(usize, Entity<AppMenu>)>,
}

/// 메뉴 사이 간격(`gap_x_1`)과 `»` 단추 너비 추정값.
const MENU_GAP: Pixels = px(4.);
const OVERFLOW_GUESS: Pixels = px(30.);

impl AppMenuBar {
    /// Create a new app menu bar.
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let mut this = Self {
                selected_index: None,
                action_context: None,
                menus: Vec::new(),
                bar_width: Pixels::ZERO,
                visible: usize::MAX,
                overflow: None,
            };
            this.reload(cx);
            this
        })
    }

    /// Reload the menus from the app.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let menu_bar = cx.entity();
        let menus: Vec<OwnedMenu> = GlobalState::global(cx)
            .app_menus()
            .iter()
            .cloned()
            .collect();
        self.menus = menus
            .iter()
            .enumerate()
            .map(|(ix, menu)| AppMenu::new(ix, menu, menu_bar.clone(), cx))
            .collect();
        self.selected_index = None;
        self.action_context = None;
        self.overflow = None;
        self.visible = usize::MAX;
        cx.notify();
    }

    /// lumiStudio: 막대 너비와 잰 메뉴 너비로 보이는 메뉴 수를 정한다. 너비를 모르는 메뉴가 있으면 전부 그려서 재게 한다.
    fn fit_count(&self, cx: &App) -> usize {
        let total = self.menus.len();
        if self.bar_width <= Pixels::ZERO {
            return total;
        }
        let widths: Vec<Pixels> = self.menus.iter().map(|m| m.read(cx).width).collect();
        if widths.iter().any(|w| *w <= Pixels::ZERO) {
            return total;
        }
        let all = widths.iter().fold(Pixels::ZERO, |a, w| a + *w + MENU_GAP);
        if all <= self.bar_width + MENU_GAP {
            return total;
        }
        let overflow_w = self
            .overflow
            .as_ref()
            .map(|(_, o)| o.read(cx).width)
            .filter(|w| *w > Pixels::ZERO)
            .unwrap_or(OVERFLOW_GUESS);
        let mut used = overflow_w + MENU_GAP;
        let mut n = 0;
        for w in widths {
            if used + w + MENU_GAP > self.bar_width {
                break;
            }
            used += w + MENU_GAP;
            n += 1;
        }
        n.max(1).min(total.saturating_sub(1))
    }

    fn shown(&self) -> usize {
        self.visible.min(self.menus.len())
    }

    /// 선택 가능한 칸 수: 보이는 메뉴 + (숨은 메뉴가 있으면) `»`.
    fn slot_count(&self) -> usize {
        self.shown() + usize::from(self.shown() < self.menus.len())
    }

    /// 칸 번호 → 메뉴 번호. `»` 칸은 `menus.len()`.
    fn slot_to_ix(&self, slot: usize) -> usize {
        if slot < self.shown() { slot } else { self.menus.len() }
    }

    fn ix_to_slot(&self, ix: usize) -> usize {
        ix.min(self.shown())
    }

    /// lumiStudio: 숨은 메뉴를 하위 메뉴로 가진 `»` 메뉴를 (필요하면 다시) 만든다.
    fn ensure_overflow(&mut self, cx: &mut Context<Self>) {
        let visible = self.shown();
        if visible >= self.menus.len() {
            self.overflow = None;
            return;
        }
        if matches!(&self.overflow, Some((v, _)) if *v == visible) {
            return;
        }
        let hidden: Vec<OwnedMenuItem> = self.menus[visible..]
            .iter()
            .map(|m| OwnedMenuItem::Submenu(m.read(cx).menu.clone()))
            .collect();
        let menu = OwnedMenu {
            name: "\u{00BB}".into(),
            items: hidden,
            disabled: false,
        };
        let bar = cx.entity();
        let ix = self.menus.len();
        let old_width = self.overflow.as_ref().map(|(_, o)| o.read(cx).width);
        let entity = AppMenu::new(ix, &menu, bar, cx);
        if let Some(w) = old_width {
            entity.update(cx, |m, _| m.width = w);
        }
        self.overflow = Some((visible, entity));
    }

    fn on_move_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        let Some(selected_index) = self.selected_index else {
            return;
        };

        let slots = self.slot_count();
        let slot = self.ix_to_slot(selected_index);
        let new_slot = if slot == 0 { slots.saturating_sub(1) } else { slot - 1 };
        let new_ix = self.slot_to_ix(new_slot);
        self.set_selected_index(Some(new_ix), window, cx);
    }

    fn on_move_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        let Some(selected_index) = self.selected_index else {
            return;
        };

        let slots = self.slot_count();
        let slot = self.ix_to_slot(selected_index);
        let new_slot = if slot + 1 >= slots { 0 } else { slot + 1 };
        let new_ix = self.slot_to_ix(new_slot);
        self.set_selected_index(Some(new_ix), window, cx);
    }

    fn on_cancel(&mut self, _: &Cancel, window: &mut Window, cx: &mut Context<Self>) {
        self.set_selected_index(None, window, cx);
    }

    fn set_selected_index(
        &mut self,
        ix: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_index.is_none() && ix.is_some() {
            self.action_context = window.focused(cx);
        } else if ix.is_none() {
            if let Some(action_context) = self.action_context.as_ref() {
                action_context.focus(window, cx);
            }
            self.action_context = None;
        }

        self.selected_index = ix;
        cx.notify();
    }

    #[inline]
    fn has_activated_menu(&self) -> bool {
        self.selected_index.is_some()
    }

    /// lumiStudio: 접근 키(`&File`의 f)로 메뉴 번호를 찾는다.
    pub fn menu_index_for_mnemonic(&self, key: char, cx: &App) -> Option<usize> {
        let key = key.to_ascii_lowercase();
        self.menus
            .iter()
            .position(|m| super::lumi_menu::mnemonic_of(&m.read(cx).name) == Some(key))
    }

    /// lumiStudio: 메뉴를 연다(Alt+접근 키).
    pub fn open_menu(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.menus.len() {
            // 숨은 메뉴는 `»` 메뉴를 열어 보여준다.
            let ix = if ix >= self.shown() { self.menus.len() } else { ix };
            self.set_selected_index(Some(ix), window, cx);
        }
    }
}

impl Render for AppMenuBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.visible = self.fit_count(cx);
        self.ensure_overflow(cx);
        let visible = self.shown();
        let bar = cx.entity();
        h_flex()
            .id("app-menu-bar")
            .role(Role::MenuBar)
            .key_context(CONTEXT)
            .on_action(cx.listener(Self::on_move_left))
            .on_action(cx.listener(Self::on_move_right))
            .on_action(cx.listener(Self::on_cancel))
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .gap_x_1()
            .overflow_hidden()
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let width = bounds.size.width;
                        bar.update(cx, |this, cx| {
                            if (this.bar_width - width).abs() > px(0.5) {
                                this.bar_width = width;
                                cx.notify();
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .children(self.menus.iter().take(visible).cloned())
            .children(self.overflow.as_ref().map(|(_, o)| o.clone()))
    }
}

/// A menu in the menu bar.
pub(super) struct AppMenu {
    menu_bar: Entity<AppMenuBar>,
    ix: usize,
    name: SharedString,
    menu: OwnedMenu,
    popup_menu: Option<Entity<PopupMenu>>,
    /// lumiStudio: 마지막으로 잰 너비(보이지 않게 된 뒤에도 남겨 둔다).
    width: Pixels,

    _subscription: Option<Subscription>,
}

impl AppMenu {
    pub(super) fn new(
        ix: usize,
        menu: &OwnedMenu,
        menu_bar: Entity<AppMenuBar>,
        cx: &mut App,
    ) -> Entity<Self> {
        let name = menu.name.clone();
        cx.new(|_| Self {
            ix,
            menu_bar,
            name,
            menu: menu.clone(),
            popup_menu: None,
            width: Pixels::ZERO,
            _subscription: None,
        })
    }

    /// Whether this menu's popup is the one the menu bar currently has open.
    fn is_open(&self, cx: &App) -> bool {
        self.menu_bar.read(cx).selected_index == Some(self.ix)
    }

    fn build_popup_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<PopupMenu> {
        let action_context = self.menu_bar.read(cx).action_context.clone();
        let popup_menu = match self.popup_menu.as_ref() {
            None => {
                let items = self.menu.items.clone();
                let popup_menu = PopupMenu::build(window, cx, |menu, window, cx| {
                    menu.with_menu_items(items, window, cx)
                });
                popup_menu.update(cx, |menu, cx| {
                    menu.set_action_context(action_context.clone(), cx);
                });
                self._subscription =
                    Some(cx.subscribe_in(&popup_menu, window, Self::handle_dismiss));
                self.popup_menu = Some(popup_menu.clone());

                popup_menu
            }
            Some(menu) => {
                menu.update(cx, |menu, cx| {
                    menu.set_action_context(action_context.clone(), cx);
                });
                menu.clone()
            }
        };

        let focus_handle = popup_menu.read(cx).focus_handle(cx);
        if !focus_handle.contains_focused(window, cx) {
            focus_handle.focus(window, cx);
        }

        popup_menu
    }

    fn handle_dismiss(
        &mut self,
        _: &Entity<PopupMenu>,
        _: &DismissEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self._subscription.take();
        self.popup_menu.take();
        self.menu_bar.update(cx, |state, cx| {
            state.on_cancel(&Cancel, window, cx);
        });
    }

    fn handle_trigger_click(
        &mut self,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, ClickEvent::Mouse(_)) {
            return;
        }

        self.toggle(window, cx);
    }

    fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_open = self.is_open(cx);
        _ = self.menu_bar.update(cx, |state, cx| {
            let new_ix = if is_open { None } else { Some(self.ix) };
            state.set_selected_index(new_ix, window, cx);
        });
    }

    fn handle_hover(&mut self, hovered: &bool, window: &mut Window, cx: &mut Context<Self>) {
        if !*hovered {
            return;
        }

        let has_activated_menu = self.menu_bar.read(cx).has_activated_menu();
        if !has_activated_menu {
            return;
        }

        _ = self.menu_bar.update(cx, |state, cx| {
            state.set_selected_index(Some(self.ix), window, cx);
        });
    }
}

impl Render for AppMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_open = self.is_open(cx);
        let me = cx.entity();

        div()
            .id(self.ix)
            .relative()
            .flex_none()
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let width = bounds.size.width;
                        me.update(cx, |this, cx| {
                            if (this.width - width).abs() > px(0.5) {
                                this.width = width;
                                this.menu_bar.update(cx, |_, cx| cx.notify());
                            }
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                Button::new("menu")
                    .small()
                    .py_0p5()
                    .compact()
                    .ghost()
                    // lumiStudio: 접근 키 밑줄은 Alt를 누르고 있거나 메뉴가 열려 있을 때만.
                    // 2026-11-13: 메뉴 막대는 화면 대부분(탐색기·탭·목록)과 같은 작은 글씨(12px) — 13px 이면 혼자 커 보였다(드롭다운 항목은 UI 13px 그대로).
                    .child(div().text_ui().font_weight(gpui::FontWeight::NORMAL).child(super::lumi_menu::mnemonic_label(
                        &self.name,
                        window.modifiers().alt || self.menu_bar.read(cx).has_activated_menu(),
                    )))
                    .open(is_open)
                    .on_mouse_down(
                        MouseButton::Left,
                        window.listener_for(&cx.entity(), move |this, _, window, cx| {
                            // Stop propagation to avoid dragging the window.
                            window.prevent_default();
                            cx.stop_propagation();
                            this.toggle(window, cx);
                        }),
                    )
                    .on_click(cx.listener(Self::handle_trigger_click)),
            )
            .on_hover(cx.listener(Self::handle_hover))
            .when(is_open, |this| {
                this.child(deferred(
                    anchored()
                        .anchor(gpui::Anchor::TopLeft)
                        .snap_to_window_with_margin(px(8.))
                        .child(
                            div()
                                .size_full()
                                .occlude()
                                .top_1()
                                .child(self.build_popup_menu(window, cx)),
                        ),
                )
                // Lumi: 우선순위 0이면 셸의 크기 조절 손잡이(deferred, 우선순위 1)가 메뉴 위에 그려진다.
                .with_priority(gpui_base::POPUP_PRIORITY))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use gpui::TestAppContext;

    struct TestRoot {
        menu_bar: Entity<AppMenuBar>,
        first_focus: FocusHandle,
        second_focus: FocusHandle,
    }

    impl Render for TestRoot {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .child(div().id("first").track_focus(&self.first_focus))
                .child(div().id("second").track_focus(&self.second_focus))
                .child(self.menu_bar.clone())
        }
    }

    #[gpui::test]
    fn preserves_action_context_while_switching_menus(cx: &mut TestAppContext) {
        let (root, cx) = cx.add_window_view(|window, cx| {
            let first_focus = cx.focus_handle();
            let second_focus = cx.focus_handle();
            first_focus.focus(window, cx);

            TestRoot {
                menu_bar: cx.new(|_| AppMenuBar {
                    menus: Vec::new(),
                    selected_index: None,
                    action_context: None,
                    bar_width: Pixels::ZERO,
                    visible: usize::MAX,
                    overflow: None,
                }),
                first_focus,
                second_focus,
            }
        });

        let (menu_bar, first_focus, second_focus) = root.read_with(cx, |root, _| {
            (
                root.menu_bar.clone(),
                root.first_focus.clone(),
                root.second_focus.clone(),
            )
        });

        menu_bar.update_in(cx, |menu_bar, window, cx| {
            menu_bar.set_selected_index(Some(0), window, cx);
            assert_eq!(menu_bar.action_context.as_ref(), Some(&first_focus));

            second_focus.focus(window, cx);
            menu_bar.set_selected_index(Some(1), window, cx);
            assert_eq!(menu_bar.action_context.as_ref(), Some(&first_focus));

            menu_bar.set_selected_index(None, window, cx);
            assert!(menu_bar.action_context.is_none());
            assert_eq!(window.focused(cx).as_ref(), Some(&first_focus));

            second_focus.focus(window, cx);
            menu_bar.set_selected_index(Some(0), window, cx);
            assert_eq!(menu_bar.action_context.as_ref(), Some(&second_focus));
        });
    }
}
