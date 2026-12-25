//! 기호 넣기 창(원본 COMPONENT `TextEditor.SCSymbolDialog`): 왼쪽 갈래 목록(최근 쓴 것·전체·갈래들) + 오른쪽 글자 격자 + 아래 「담기」 칸.
//!
//! - 누르면 고르고(아래에 이름·찾을 말), 두 번 누르거나 Enter 면 담기 칸에 덧붙인다. 확인은 담은 글(비었으면 고른 글자)을 넣는다.
//! - 원본처럼 찾는 칸은 두지 않는다(삽입 창에서 효용이 낮다는 사용자 지시). 사전의 찾기는 `md_studio_insert::symbols::matching`.
//! - 최근 목록은 넣은 뒤 앱 설정(`[insert] recent_symbols`)에 적는다(사전 모듈은 설정 저장소를 모른다).

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    h_flex,
    input::{Input, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth};
use md_studio_insert::symbols::{self, Symbol};

/// 갈래 고르기: 최근 / 전체 / 사전 갈래.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    Recent,
    All,
    Group(usize),
}

struct SymbolPicker {
    pick: Pick,
    recent: Vec<String>,
    shown: Vec<&'static Symbol>,
    selected: Option<usize>,
    basket: Entity<InputState>,
    focus: FocusHandle,
}

fn recent(cx: &App) -> Vec<String> {
    lumi_shell::app_prefs::<crate::Prefs>(cx).map(|p| p.insert.recent_symbols.clone()).unwrap_or_default()
}

pub(super) fn open(window: &mut Window, cx: &mut App) {
    let rec = recent(cx);
    let basket = cx.new(|cx| InputState::new(window, cx));
    let view = cx.new(|cx| {
        let pick = if symbols::recent_items(&rec).is_empty() { Pick::Group(0) } else { Pick::Recent };
        let mut v = SymbolPicker { pick, recent: rec, shown: Vec::new(), selected: None, basket: basket.clone(), focus: cx.focus_handle() };
        v.refill();
        v
    });
    let focus = view.read(cx).focus.clone();
    let weak = view.downgrade();
    let form = dialog_kit::form_dialog("HelpInsertSymbol", || t!("ins.symbol.title").into())
        .width(DialogWidth::Xl)
        .initial_focus(focus)
        .outside_closes(true)
        .on_submit(move |window, cx| {
            let Some(v) = weak.upgrade() else { return true };
            let text = v.read(cx).result(cx);
            if text.is_empty() {
                return false;
            }
            insert(&text, window, cx);
            true
        });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex().gap(dialog_kit::row_gap(cx)).child(view.clone()).child(
                dialog_kit::button_row(cx).ok(submit.button("md-sym-ok", t!("common.ok"))).cancel(dialog_kit::cancel_button("md-sym-cancel")),
            ),
        )
    });
}

/// 넣고 최근 목록을 갱신한다(넣은 글 안의 사전 글자마다).
fn insert(text: &str, window: &mut Window, cx: &mut App) {
    if let Some((_, sel)) = super::text_and_sel(cx) {
        super::replace(sel, text.to_string(), None, window, cx);
    }
    let mut r = recent(cx);
    // 담기 칸의 글을 사전 글자 단위로 되짚는다(가장 긴 일치) — 뒤에서부터 넣어야 앞의 것이 최근의 맨 앞이 된다
    let mut found = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let hit = symbols::all().iter().filter(|s| rest.starts_with(s.text.as_str())).max_by_key(|s| s.text.len());
        match hit {
            Some(s) => {
                found.push(s.text.clone());
                rest = &rest[s.text.len()..];
            }
            None => {
                let n = rest.chars().next().map_or(1, char::len_utf8);
                rest = &rest[n..];
            }
        }
    }
    for s in found.iter().rev() {
        symbols::touch(&mut r, s);
    }
    lumi_shell::update_app_prefs::<crate::Prefs>(cx, |p| p.insert.recent_symbols = r.clone());
}

impl SymbolPicker {
    fn refill(&mut self) {
        self.shown = match self.pick {
            Pick::Recent => symbols::recent_items(&self.recent),
            Pick::All => symbols::matching("", None),
            Pick::Group(g) => symbols::matching("", Some(g)),
        };
        self.selected = (!self.shown.is_empty()).then_some(0);
    }

    fn result(&self, cx: &App) -> String {
        let b = self.basket.read(cx).value().to_string();
        if !b.is_empty() {
            return b;
        }
        self.selected.and_then(|i| self.shown.get(i)).map(|s| s.text.clone()).unwrap_or_default()
    }

    fn add_to_basket(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.shown.get(ix) else { return };
        let text = format!("{}{}", self.basket.read(cx).value(), s.text);
        self.basket.update(cx, |b, cx| b.set_value(text, window, cx));
    }

    fn step(&mut self, d: isize, cx: &mut Context<Self>) {
        if self.shown.is_empty() {
            return;
        }
        let cur = self.selected.unwrap_or(0) as isize;
        self.selected = Some((cur + d).clamp(0, self.shown.len() as isize - 1) as usize);
        cx.notify();
    }
}

const COLS: isize = 12;

impl Render for SymbolPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let mut groups: Vec<(Pick, String)> = vec![(Pick::Recent, t!("ins.symbol.recent")), (Pick::All, t!("ins.symbol.all", count = symbols::all().len()))];
        groups.extend(symbols::groups().iter().enumerate().map(|(i, g)| {
            let n = symbols::matching("", Some(i)).len();
            (Pick::Group(i), format!("{g} ({n})"))
        }));
        let row_h = lumi_theme::layout::row_h(cx);
        let left = v_flex().id("md-sym-groups").w(px(170.)).flex_none().h(px(340.)).overflow_y_scrollbar().border_r_1().border_color(theme.border).children(
            groups.into_iter().enumerate().map(|(i, (p, label))| {
                let on = p == self.pick;
                div()
                    .id(("md-sym-g", i))
                    .h(row_h)
                    .px_2()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .when(on, |d| d.bg(theme.list_active))
                    .hover(|s| s.bg(theme.list_hover))
                    .child(div().truncate().child(label))
                    .on_click(cx.listener(move |v, _, _, cx| {
                        v.pick = p;
                        v.refill();
                        cx.notify();
                    }))
            }),
        );
        let cell = px(34.);
        let sel = self.selected;
        let grid = div().id("md-sym-grid").flex_1().h(px(340.)).overflow_y_scrollbar().p_1().child(
            h_flex().flex_wrap().gap(px(2.)).children(self.shown.iter().enumerate().map(|(i, s)| {
                let on = sel == Some(i);
                div()
                    .id(("md-sym", i))
                    .size(cell)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(cx.theme().radius)
                    .border_1()
                    .border_color(if on { theme.primary } else { gpui::transparent_black() })
                    .when(on, |d| d.bg(theme.primary.opacity(0.15)))
                    .hover(|st| st.bg(theme.list_hover))
                    .text_size(lumi_theme::heading_font_size(cx))
                    .child(s.text.clone())
                    .on_click(cx.listener(move |v, ev: &ClickEvent, window, cx| {
                        v.selected = Some(i);
                        if ev.click_count() >= 2 {
                            v.add_to_basket(i, window, cx);
                        }
                        cx.notify();
                    }))
            })),
        );
        let info = self.selected.and_then(|i| self.shown.get(i)).map(|s| format!("{}   {}   {}", s.text, s.name, s.keys)).unwrap_or_default();
        v_flex()
            .id("md-sym-root")
            .track_focus(&self.focus)
            .gap_2()
            .on_key_down(cx.listener(|v, ev: &KeyDownEvent, window, cx| {
                match ev.keystroke.key.as_str() {
                    "left" => v.step(-1, cx),
                    "right" => v.step(1, cx),
                    "up" => v.step(-COLS, cx),
                    "down" => v.step(COLS, cx),
                    "space" => {
                        if let Some(i) = v.selected {
                            v.add_to_basket(i, window, cx);
                        }
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(h_flex().items_start().border_1().border_color(theme.border).child(left).child(grid))
            .child(div().h(row_h).truncate().text_color(theme.muted_foreground).child(info))
            .when(self.shown.is_empty(), |d| d.child(dialog_kit::hint_text(t!("ins.symbol.empty"), cx)))
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_none().child(t!("ins.symbol.basket")))
                    .child(div().flex_1().child(Input::new(&self.basket).small())),
            )
            .child(dialog_kit::hint_text(t!("ins.symbol.hint"), cx))
    }
}
