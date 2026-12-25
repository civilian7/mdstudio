//! 공용 검색·필터 입력란: 입력란 테두리 **안쪽 오른쪽**에 지우기(×)와 검색(돋보기) 단추.
//!
//! - 지우기: 내용이 있을 때만 보인다. 누르면 비우고 초점은 입력란에 둔다. Esc도 같다(`clean_on_escape`).
//! - 검색: 누르면 바로 검색·필터를 적용한다(Enter와 같다, [`SearchInput::on_search`]).
//! - 칸·아이콘 크기는 `lumi_theme::layout`(닫기 칸 `close_box`, 아이콘 `IconSize::Small`)을 따른다(확대·축소).
//!
//! 입력 상태는 [`search_input_state`]로 만든다(Esc 지우기가 켜져 있다). 바뀜(`InputEvent::Change`)과
//! Enter(`InputEvent::PressEnter`)는 부르는 쪽이 구독한다.
//!
//! 목록을 거르는 칸은 [`SearchInput::drives_list`]로 만든다(docs/32-ux-audit-behavior.md 1.3 찾기 칸 표준): 칸 안의
//! ↓·Enter·PgDn·↑·PgUp·Esc 가 공용 목록 명령([`crate::list_keys`])으로 그 목록 패널에 간다 — ↓·Enter = 목록으로 초점,
//! Esc = 글 지움 → (빈 칸이면) 편집기로. 검색 단추가 없으면(`on_search` 없음) 돋보기는 누를 수 없는 표시다(F6).

use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, IconName, Sizable as _,
    input::{Input, InputState},
};
use gpui_kit::*;
use lumi_theme::layout::{self, IconSize};

use crate::chrome;

/// 검색 입력 상태(Esc로 지우기 켬).
pub fn search_input_state(
    placeholder: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    let placeholder = placeholder.into();
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).clean_on_escape())
}

type SearchHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// 검색 입력란.
#[derive(IntoElement)]
pub struct SearchInput {
    state: Entity<InputState>,
    on_search: Option<SearchHandler>,
    id: SharedString,
    drives_list: bool,
}

impl SearchInput {
    pub fn new(id: impl Into<SharedString>, state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            on_search: None,
            id: id.into(),
            drives_list: false,
        }
    }

    /// 이 칸이 목록을 거른다: 칸 안의 목록 키(↓·Enter·PgUp/Dn·↑·Esc)를 공용 목록 명령으로 보낸다([`crate::list_keys`]).
    pub fn drives_list(mut self) -> Self {
        self.drives_list = true;
        self
    }

    /// 검색 단추(=Enter)를 눌렀을 때.
    pub fn on_search(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_search = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for SearchInput {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let has_text = !self.state.read(cx).value().is_empty();
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().foreground;
        let hover = cx.theme().list_hover;
        // 지우기·검색 칸은 공용 닫기 칸과 같은 크기·모양(I3)
        let hit = layout::close_box(cx);
        let state = self.state.clone();
        let clear = chrome::close_button(SharedString::from(format!("{}-clear", self.id)), cx)
            .on_click(move |_, window, cx| {
                state.update(cx, |s, cx| {
                    s.clean(window, cx);
                    s.focus(window, cx);
                });
            });
        let on_search = self.on_search.clone();
        let clickable = on_search.is_some();
        let search = div()
            .id(SharedString::from(format!("{}-search", self.id)))
            .flex_none()
            .size(hit)
            .flex()
            .items_center()
            .justify_center()
            .rounded(layout::RADIUS_MINI)
            .text_color(muted)
            .child(chrome::icon(IconName::Search, IconSize::Small, cx))
            // 검색 단추가 있을 때만 누를 수 있다(없으면 표시만 — 누르는 모양을 주지 않는다)
            .when(clickable, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(hover).text_color(fg))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &on_search {
                            f(window, cx);
                        }
                    })
            });
        let input = Input::new(&self.state).small().suffix(
            div()
                .flex()
                .items_center()
                .gap(layout::gap_xs(cx))
                .when(has_text, |d| d.child(clear))
                .child(search),
        );
        if self.drives_list {
            let sel = format!("{}-box", self.id);
            div()
                .w_full()
                .debug_selector(move || sel.clone())
                .key_context(crate::list_keys::SEARCH_CONTEXT)
                .child(input)
                .into_any_element()
        } else {
            input.into_any_element()
        }
    }
}

use gpui_kit::prelude::FluentBuilder as _;
