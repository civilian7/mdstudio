//! 채팅 패널 공용 화면 틀(docs/77 §5 ④). SQLStudio·MDStudio 의 채팅 패널이 두 벌로 갖고 있던 **그리기만** 모았다 —
//! 상태·보내기·적용 동작은 앱 패널이 그대로 쥐고, 여기서는 앱이 넘긴 값과 클로저로 요소를 만든다.
//!
//! | 함수 | 내용 |
//! |---|---|
//! | [`model_header`] | 머리 줄: AI 아이콘 · 모델 ▾(목록·구분선·설정 항목) · 새 대화 · 설정 |
//! | [`empty_state`] | 빈 상태(공용 모양): 아이콘·제목·안내·(쓸 수 있는 제공자가 없으면) [AI 설정] |
//! | [`messages_view`] | 대화 목록: 세로 스크롤 + 스크롤바 + 공용 여백·카드 간격 |
//! | [`slash_popup`] | 슬래시 명령 목록(입력란 위로 뜨는 상자): 선택 줄·흐린 줄·마우스 올림·누르기 |
//! | [`panel_height_probe`] | 패널 높이를 재는 보이지 않는 칸(작성부 높이 한도 계산용) |
//!
//! 보안·동작 규칙은 이 틀이 정하지 않는다: 슬래시 항목을 고르면 앱이 레지스트리 명령을 부를 뿐 자동 실행은 없다(`on_pick`은
//! 사용자 클릭·Enter 에서만 불린다).

use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme as _, h_flex,
    menu::{DropdownMenu as _, PopupMenuItem},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_shell::chrome;
use lumi_theme::layout::{self, IconSize};

// ── 머리 줄 ──

/// 모델 전환 목록의 한 줄.
#[derive(Clone)]
pub struct ModelItem {
    /// 보이는 이름.
    pub text: SharedString,
    /// 줄 툴팁(없으면 이름만).
    pub tip: Option<SharedString>,
    /// 지금 쓰는 것(체크).
    pub checked: bool,
    /// 고를 수 있나(키가 없으면 흐림).
    pub enabled: bool,
}

/// 모델 전환 목록의 항목.
#[derive(Clone)]
pub enum ModelEntry {
    Item(ModelItem),
    /// 설치된 CLI 묶음의 시작: 구분선과 묶음 이름 「설치된 CLI」를 넣는다(두 앱 모두 API 제공자 다음에 한 번 둔다).
    Separator,
}

/// 머리 줄 값.
pub struct ModelHeader {
    /// 머리 줄·모델 칩·새 대화·설정 단추의 시험 선택자/요소 ID(앱 시험이 이 이름을 쓴다).
    pub header_id: &'static str,
    pub chip_id: &'static str,
    pub new_chat_id: &'static str,
    pub settings_id: &'static str,
    /// 칩 글(작업별 지정이 있으면 앱이 끝에 점을 붙여 넘긴다).
    pub label: String,
    pub tip: String,
    /// 목록 맨 위 제목·맨 아래 설정 항목 글.
    pub menu_title: String,
    pub settings_label: String,
    pub entries: Vec<ModelEntry>,
}

/// 머리 줄: AI 아이콘 · 모델 ▾ · 새 대화 · 설정. `on_pick(i)`는 `entries` 에서 **항목(구분선 제외) `i`번째**가 눌렸을 때,
/// `on_settings`는 목록 맨 아래 설정 항목이 눌렸을 때 불린다. 새 대화·설정 단추는 레지스트리 명령(`ai.new_chat`·`ai.settings`).
pub fn model_header(
    spec: ModelHeader,
    on_pick: Rc<dyn Fn(usize, &mut Window, &mut App)>,
    on_settings: Rc<dyn Fn(&mut Window, &mut App)>,
    cx: &App,
) -> impl IntoElement {
    let ModelHeader { header_id, chip_id, new_chat_id, settings_id, label, tip, menu_title, settings_label, entries } = spec;
    let (sel_header, sel_chip) = (header_id, chip_id);
    chrome::panel_toolbar(lumi_shell::Bar::Side, cx)
        .debug_selector(move || sel_header.into())
        .child(chrome::icon(Lucide::Bot, IconSize::Medium, cx))
        .child(
            h_flex().flex_1().min_w_0().overflow_hidden().child(
                chrome::chip(chip_id)
                    .debug_selector(sel_chip)
                    .label(label)
                    .dropdown(true)
                    .build(cx)
                    .max_w_full()
                    .tooltip(tip)
                    .dropdown_menu(move |mut m, _, _| {
                        m = m.label(menu_title.clone());
                        let mut n = 0usize;
                        for entry in entries.clone() {
                            let ModelEntry::Item(it) = entry else {
                                // 구분선 아래는 설치된 CLI 묶음 — 이름을 붙인다(2026-11-13 사용자: 위 「기본 제공자」처럼 라벨)
                                m = m.separator().label(lumi_i18n::t!("aiui.cli.group"));
                                continue;
                            };
                            let at = n;
                            n += 1;
                            let item = match it.tip.clone() {
                                Some(tip) => PopupMenuItem::with_tooltip(it.text.clone(), tip),
                                None => PopupMenuItem::new(it.text.clone()),
                            };
                            let pick = on_pick.clone();
                            m = m.item(item.checked(it.checked).disabled(!it.enabled).on_click(move |_, window, cx| pick(at, window, cx)));
                        }
                        let settings = on_settings.clone();
                        m.separator().item(PopupMenuItem::new(settings_label.clone()).on_click(move |_, window, cx| settings(window, cx)))
                    }),
            ),
        )
        .child(lumi_shell::command_button("ai.new_chat").id(new_chat_id))
        .child(lumi_shell::command_button("ai.settings").id(settings_id))
}

// ── 빈 상태 ──

/// 빈 상태(공용 모양). `hint`는 안내 한 줄(없으면 생략), `no_key`면 [AI 설정] 단추를 둔다.
pub fn empty_state(
    id: &'static str,
    settings_button_id: &'static str,
    title: String,
    hint: Option<String>,
    no_key: bool,
    settings_label: String,
    cx: &App,
) -> AnyElement {
    let mut state = lumi_shell::EmptyState::new(title).icon(Lucide::Bot).debug_selector(id);
    if let Some(hint) = hint {
        state = state.hint(hint);
    }
    if no_key {
        let gap = layout::gap_sm(cx);
        state = state.action(
            v_flex().items_center().gap(gap).child(lumi_shell::command_button("ai.settings").id(settings_button_id).label(settings_label)),
        );
    }
    div().flex_1().min_h_0().child(state).into_any_element()
}

// ── 대화 목록 ──

/// 가상화한 대화 목록이 쓰는 상태를 만든다: 위부터 쌓고(대화가 짧으면 위에 붙는다), 맨 아래에 있으면 새 글을 따라간다.
pub fn messages_state(cx: &App) -> ListState {
    // 보이는 곳 위아래로 미리 만들어 둘 높이(줄 24개쯤 — 굴릴 때 빈 칸이 보이지 않게)
    let state = ListState::new(0, ListAlignment::Top, layout::row_h(cx) * 24.);
    state.set_follow_mode(FollowMode::Tail);
    state
}

/// 대화 목록의 항목 수를 맞춘다(그리기 전에 부른다): 늘었으면 끝에 더하고, 줄었으면 처음부터 다시.
pub fn sync_messages(state: &ListState, count: usize) {
    let have = state.item_count();
    if count > have {
        state.splice(have..have, count - have);
    } else if count < have {
        state.reset(count);
        state.set_follow_mode(FollowMode::Tail);
    }
}

/// 맨 아래로 가서 다시 따라간다(보내기·새 대화·대화 불러오기).
pub fn follow_messages(state: &ListState) {
    state.set_follow_mode(FollowMode::Tail);
    let n = state.item_count();
    if n > 0 {
        state.scroll_to_reveal_item(n - 1);
    }
}

/// 대화 목록(가상화): **보이는 카드만** 만들어 배치한다. [`messages_view`] 는 카드를 모두 만들어 스크롤 영역에 넣으므로, 대화가
/// 길면 입력란에 글자를 칠 때·답이 흘러나올 때마다 전부를 다시 배치했다(2026-11-11 검토: 대화 40쌍에서 한 번 그리기에 1초 넘음).
/// 여백·카드 간격은 [`messages_view`] 와 같다. `render(n)` = n 번째 카드.
pub fn messages_list(id: &'static str, state: &ListState, mut render: impl FnMut(usize, &mut Window, &mut App) -> AnyElement + 'static, cx: &App) -> AnyElement {
    let (pad_l, pad_r) = (layout::pad_x(cx), layout::pad_x(cx) + layout::gap_md(cx) + layout::gap_sm(cx));
    let (edge, gap) = (layout::gap_md(cx), layout::row_pad_x(cx));
    // 항목 수는 지금 세어 둔다 — 카드를 만드는 동안에는 목록 상태가 빌려 있어 다시 물을 수 없다
    let count = state.item_count();
    div()
        .id(id)
        .debug_selector(move || id.into())
        .relative()
        .flex_1()
        .min_h_0()
        .child(
            list(state.clone(), move |n, window, cx| {
                let last = n + 1 == count;
                div()
                    .w_full()
                    .pl(pad_l)
                    .pr(pad_r)
                    .pt(if n == 0 { edge } else { Pixels::ZERO })
                    .pb(if last { edge } else { gap })
                    .child(render(n, window, cx))
                    .into_any_element()
            })
            .size_full(),
        )
        .vertical_scrollbar(state)
        .into_any_element()
}

/// 대화 목록: 세로 스크롤 + 스크롤바 + 공용 여백(오른쪽은 스크롤바와 겹치지 않게 더 둔다)·카드 간격.
pub fn messages_view(id: &'static str, scroll: &ScrollHandle, items: Vec<AnyElement>, cx: &App) -> AnyElement {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .child(
            div().id(id).size_full().overflow_y_scroll().track_scroll(scroll).child(
                v_flex()
                    .w_full()
                    .pl(layout::pad_x(cx))
                    .pr(layout::pad_x(cx) + layout::gap_md(cx) + layout::gap_sm(cx))
                    .py(layout::gap_md(cx))
                    .gap(layout::row_pad_x(cx))
                    .children(items),
            ),
        )
        .vertical_scrollbar(scroll)
        .into_any_element()
}

/// 패널 높이를 재는 보이지 않는 칸. `on_height`는 그릴 준비 때 패널 높이(px)로 불린다.
pub fn panel_height_probe(on_height: impl Fn(f32) + 'static) -> impl IntoElement {
    canvas(move |b, _, _| on_height(b.size.height.as_f32()), |_, _, _, _| {}).absolute().size_full()
}

// ── 슬래시 목록 ──

/// 슬래시 목록 한 줄.
pub struct SlashRow {
    /// `/` 뒤 이름.
    pub name: SharedString,
    pub desc: SharedString,
    /// 지금 쓸 수 있나(아니면 흐리게 하고 누르기 무시).
    pub enabled: bool,
    /// 오른쪽 단축키 표시(레지스트리 명령이 있을 때 앱이 만든다).
    pub kbd: Option<AnyElement>,
}

/// 슬래시 목록이 한 번에 보이는 줄 수(넘치면 스크롤).
pub const SLASH_ROWS: usize = 12;

/// 슬래시 목록 ID.
#[derive(Clone, Copy)]
pub struct SlashIds {
    /// 목록 상자 ID·시험 선택자.
    pub list: &'static str,
    /// 줄 ID 앞부분(`{row}-{n}` 꼴 선택자, `(row, n)` 요소 ID).
    pub row: &'static str,
}

/// 입력란 위로 뜨는 슬래시 명령 목록. `sel`은 선택 줄(0 기준), `on_hover(n)`은 마우스가 n번째 줄 위에서 움직일 때,
/// `on_pick(n)`은 쓸 수 있는 n번째 줄을 눌렀을 때 불린다. `aria`가 있으면 접근성 목록 상자로 알린다.
pub fn slash_popup(
    ids: SlashIds,
    rows: Vec<SlashRow>,
    sel: usize,
    scroll: &ScrollHandle,
    aria: Option<String>,
    on_hover: Rc<dyn Fn(usize, &mut App)>,
    on_pick: Rc<dyn Fn(usize, &mut Window, &mut App)>,
    cx: &App,
) -> AnyElement {
    slash_list(ids, rows, sel, scroll, aria, on_hover, on_pick, false, cx)
}

/// 슬래시 명령 목록을 **부모(대화 영역) 전체에 덮어** 보인다 — 잠깐 떴다 사라지는 목록이라 대화 자리를 다 쓴다(줄은 입력란에 가까운
/// 아래쪽부터 쌓이고, 넘치면 스크롤). 부모는 `relative` 여야 한다. 인자는 [`slash_popup`] 과 같다.
pub fn slash_cover(
    ids: SlashIds,
    rows: Vec<SlashRow>,
    sel: usize,
    scroll: &ScrollHandle,
    aria: Option<String>,
    on_hover: Rc<dyn Fn(usize, &mut App)>,
    on_pick: Rc<dyn Fn(usize, &mut Window, &mut App)>,
    cx: &App,
) -> AnyElement {
    slash_list(ids, rows, sel, scroll, aria, on_hover, on_pick, true, cx)
}

#[allow(clippy::too_many_arguments)]
fn slash_list(
    ids: SlashIds,
    rows: Vec<SlashRow>,
    sel: usize,
    scroll: &ScrollHandle,
    aria: Option<String>,
    on_hover: Rc<dyn Fn(usize, &mut App)>,
    on_pick: Rc<dyn Fn(usize, &mut Window, &mut App)>,
    cover: bool,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let row_h = layout::row_h(cx);
    let (pad, gap) = (layout::pad_x(cx), layout::gap_md(cx));
    let SlashIds { list, row } = ids;
    // 이름 칸의 폭을 가장 긴 이름에 맞춰 설명이 모든 줄에서 같은 자리에서 시작하게 한다(굵은 글자 — 한글 1em, 영문·기호 0.62em 어림).
    // 설명이 길면 줄을 바꾸는데, 이름 칸이 고정이라 이어지는 줄도 설명 자리에 맞춰 들여 쓰인다.
    let em = lumi_theme::ui_font_size(cx);
    let name_w = rows.iter().map(|r| 0.62 + r.name.chars().map(|c| if c.is_ascii() { 0.62 } else { 1.04 }).sum::<f32>()).fold(0., f32::max);
    let name_w = em * name_w + layout::gap_sm(cx);
    let pad_y = ((row_h - em * 1.4) / 2.).max(layout::LINE * 2.);
    let built: Vec<AnyElement> = rows
        .into_iter()
        .enumerate()
        .map(|(n, r)| {
            let (hover, pick) = (on_hover.clone(), on_pick.clone());
            let enabled = r.enabled;
            h_flex()
                .id((row, n))
                .debug_selector(move || format!("{row}-{n}"))
                .flex_none()
                .w_full()
                .min_h(row_h)
                .px(pad)
                .py(pad_y)
                .gap(gap)
                .items_start()
                .when_some(chrome::row_bg(n == sel, true, cx), |b, c| b.bg(c))
                .when(!enabled, |b| b.opacity(0.5))
                .child(div().flex_none().w(name_w).whitespace_nowrap().font_weight(FontWeight::SEMIBOLD).child(format!("/{}", r.name)))
                .child(div().flex_1().min_w_0().whitespace_normal().text_color(muted).child(r.desc))
                .when_some(r.kbd, |b, k| b.child(div().flex_none().child(k)))
                .on_mouse_move(move |_, _, cx| hover(n, cx))
                .when(enabled, |b| b.on_click(move |_, window, cx| pick(n, window, cx)))
                .into_any_element()
        })
        .collect();
    let line = chrome::line_color(chrome::Line::Between, cx);
    v_flex()
        .id(list)
        .debug_selector(move || list.into())
        .when_some(aria, |d, title| d.role(Role::ListBox).aria_label(title))
        .absolute()
        .left_0()
        .w_full()
        .map(|d| if cover { d.top_0().h_full() } else { d.bottom(relative(1.)).border_1().border_color(line) })
        .occlude()
        .bg(cx.theme().popover)
        .text_color(cx.theme().popover_foreground)
        // 팝업: 한 번에 12줄까지 보이고 넘치면 스크롤바가 보인다. 덮기: 부모 높이 전체(오른쪽은 스크롤바 자리만큼 비운다)
        .child(
            div()
                .id((list, 0usize))
                .w_full()
                .map(|d| if cover { d.h_full() } else { d.max_h(row_h * (SLASH_ROWS as f32)) })
                .overflow_y_scroll()
                .track_scroll(scroll)
                .pr(layout::gap_md(cx))
                .children(built),
        )
        .vertical_scrollbar(scroll)
        .into_any_element()
}
