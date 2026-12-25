//! 제공자 설정 화면 공용 부품(docs/77 12절): 등록 목록·키 상태·작업별 제공자 고르기.
//!
//! 두 앱의 설정 대화상자는 **저장 방식**이 다르다 — MDStudio 는 입력하는 즉시 저장하고, SQLStudio 는 [확인]까지 값을 쥔다. 그래서 대화상자 통째가
//! 아니라 두 앱이 똑같이 그리던 부분(등록 제공자 목록의 줄 모양·키 상태 색·툴팁·구분선, 작업별 제공자 드롭다운)을 여기 두고, 대화상자 안의 값
//! 읽기·쓰기와 저장 시점은 [`AiSettingsHost`] 를 구현하는 앱이 정한다. 설정 파일 키·키 저장소 계정은 앱 그대로다.
//!
//! 키 값은 이 모듈에 오지 않는다 — 상태(있음·입력만 함·지울 예정·없음)와 가린 글만 다룬다.

use std::rc::Rc;

use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::LabelWidth;

/// 설정 값을 언제 저장하는가(앱이 정한다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveMode {
    /// 입력하는 즉시 설정에 쓴다(MDStudio).
    Immediate,
    /// 대화상자 안에 쥐고 있다가 [확인]·Enter 때 쓴다. 닫으면 버린다(SQLStudio).
    OnConfirm,
}

/// 앱이 구현하는 설정 대화상자 어댑터. 공용 부품은 이 trait 가 주는 줄 값으로만 그린다.
pub trait AiSettingsHost {
    /// 저장 방식.
    fn save_mode(&self) -> SaveMode;
    /// 등록 제공자 목록(줄과 구분선, 앱의 프리셋 순서). 줄 값은 지금 대화상자 상태(저장 안 한 입력 포함)로 만든다.
    fn roster(&self, cx: &App) -> Vec<RosterEntry>;
}

/// 글자 색 역할(상태 글).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// 정상(키 등록됨·설치됨).
    Good,
    /// 주의(저장 안 됨·지울 예정).
    Warn,
    /// 보조(키 없음 등).
    Muted,
}

impl Tone {
    fn color(self, cx: &App) -> Hsla {
        match self {
            Self::Good => cx.theme().success,
            Self::Warn => cx.theme().warning,
            Self::Muted => cx.theme().muted_foreground,
        }
    }
}

/// 등록 목록 한 줄의 키 상태. 입력만 하고 저장하지 않은 키는 '키 등록됨'과 구별한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRowStatus {
    /// 키 저장소에 키가 있다.
    Stored,
    /// 키를 입력했지만 아직 저장하지 않았다.
    Unsaved,
    /// 저장된 키를 저장할 때 지운다.
    Clearing,
    /// 키 없이 쓰는 주소(이 PC 안 서버 등).
    Keyless,
    /// 키가 없어 쓸 수 없다.
    None,
}

impl KeyRowStatus {
    /// 입력·저장·지움·등록 여부로 상태를 정한다.
    pub fn of(typed: bool, stored: bool, clearing: bool, registered: bool) -> Self {
        if typed {
            Self::Unsaved
        } else if clearing && stored {
            Self::Clearing
        } else if registered && stored {
            Self::Stored
        } else if registered {
            Self::Keyless
        } else {
            Self::None
        }
    }

    /// 목록에 보일 글.
    pub fn text(self) -> String {
        match self {
            Self::Stored => t!("aiui.settings.status_key"),
            Self::Unsaved => t!("aiui.settings.status_key_unsaved"),
            Self::Clearing => t!("aiui.settings.status_key_clearing"),
            Self::Keyless => t!("aiui.settings.status_keyless"),
            Self::None => t!("aiui.settings.status_none"),
        }
    }

    /// 글자 색 역할.
    pub fn tone(self) -> Tone {
        match self {
            Self::Unsaved | Self::Clearing => Tone::Warn,
            Self::None => Tone::Muted,
            Self::Stored | Self::Keyless => Tone::Good,
        }
    }
}

/// 등록 목록 줄 하나의 값.
#[derive(Debug, Clone)]
pub struct ProviderRow {
    /// 줄 번호(시험용 ID `ai-preset-row`/`aiprov-row` 의 둘째 값, 앱의 프리셋 순서).
    pub index: usize,
    /// 제공자 이름.
    pub name: String,
    /// 이 제공자에서 쓸 모델(없으면 빈 글).
    pub model: String,
    /// 상태 글(키 등록됨·설치됨 …)과 색.
    pub status: String,
    pub tone: Tone,
    /// 오른쪽 배지(기본·추천), 없으면 `None`.
    pub badge: Option<String>,
    /// 줄 툴팁(발급처·주소 규칙·CLI 감지 위치 …).
    pub tooltip: String,
    /// 지금 편집 중인 줄.
    pub selected: bool,
}

/// 목록 항목: 제공자 줄 또는 구분선(자동 감지 CLI 앞).
#[derive(Debug, Clone)]
pub enum RosterEntry {
    Row(ProviderRow),
    /// 구분선 + 작은 글(예: "자동 감지").
    Separator(String),
}

/// 기본 배지 글.
pub fn default_badge() -> String {
    t!("aiui.settings.default_badge")
}

/// 감지돼 바로 쓸 수 있는 CLI 에 붙이는 '추천' 배지 글.
pub fn recommended_badge() -> String {
    t!("aiui.settings.recommended_badge")
}

/// 구분선 글(자동 감지된 CLI 묶음 앞).
pub fn detected_group_label() -> String {
    t!("aiui.settings.group_detected")
}

/// 등록 제공자 목록(한 줄에 한 제공자, 누르면 `on_select(index)`). 줄 모양: 이름 · 모델(말줄임) · 상태(색) · 배지.
pub fn provider_list(entries: Vec<RosterEntry>, on_select: Rc<dyn Fn(usize, &mut Window, &mut App)>, cx: &App) -> Div {
    let muted = cx.theme().muted_foreground;
    let border = cx.theme().border;
    let small = lumi_theme::small_font_size(cx);
    let row_h = lumi_theme::layout::control_row_h(cx);
    let name_w = LabelWidth::Long.px(cx);
    let badge_w = lumi_theme::layout::row_h(cx) * 2.0;
    let primary = cx.theme().primary;
    let (accent, secondary) = (cx.theme().accent, cx.theme().secondary);
    let rows: Vec<AnyElement> = entries
        .into_iter()
        .enumerate()
        .map(|(pos, entry)| match entry {
            RosterEntry::Separator(label) => div()
                .border_t_1()
                .border_color(border)
                .px_2()
                .text_size(small)
                .text_color(muted)
                .debug_selector(|| "ai-preset-separator".into())
                .child(label)
                .into_any_element(),
            RosterEntry::Row(row) => {
                let tip: SharedString = row.tooltip.clone().into();
                let (index, selected) = (row.index, row.selected);
                let on_select = on_select.clone();
                h_flex()
                    .id(("ai-preset-row", index))
                    .h(row_h)
                    .when(!tip.is_empty(), |d| d.tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)))
                    .px_2()
                    .gap_2()
                    .items_center()
                    .when(pos > 0, |d| d.border_t_1().border_color(border))
                    .when(selected, |d| d.bg(accent))
                    .when(!selected, |d| d.hover(move |s| s.bg(secondary)))
                    .cursor_pointer()
                    .on_click(move |_, window, cx| on_select(index, window, cx))
                    .child(div().w(name_w).flex_none().overflow_hidden().whitespace_nowrap().child(row.name))
                    .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().text_size(small).text_color(muted).child(row.model))
                    .child(div().flex_none().text_size(small).text_color(row.tone.color(cx)).child(row.status))
                    .child(div().w(badge_w).flex_none().text_size(small).text_color(primary).when_some(row.badge, |d, b| d.child(b)))
                    .into_any_element()
            }
        })
        .collect();
    v_flex().border_1().border_color(border).children(rows)
}

/// 작업별 제공자 드롭다운의 선택지 하나.
#[derive(Debug, Clone)]
pub enum RouteOption {
    /// 제공자(앱의 프리셋 번호 `value`). `enabled` 가 거짓이면 흐리게(키 없음·설치 안 됨), `label` 은 그때 보일 글.
    Item { value: usize, label: String, enabled: bool },
    Separator,
}

/// 작업별 제공자 드롭다운 단추: [기본 따름] + 선택지. 고르면 `on_pick(Some(value))`, 기본 따름이면 `on_pick(None)`.
/// `current` = 지금 지정된 제공자(없으면 기본 따름), `current_label` = 단추에 보일 글.
pub fn route_picker(
    id: impl Into<SharedString>,
    width: Pixels,
    current_label: String,
    current: Option<usize>,
    options: Vec<RouteOption>,
    on_pick: Rc<dyn Fn(Option<usize>, &mut Window, &mut App)>,
) -> Div {
    let follow = t!("aiui.settings.follow_default");
    div().w(width).flex_none().child(Button::new(id.into()).small().outline().w_full().label(current_label).dropdown_caret(true).dropdown_menu(move |mut menu, _, _| {
        let pick = on_pick.clone();
        menu = menu.item(PopupMenuItem::new(follow.clone()).checked(current.is_none()).on_click(move |_, window, cx| pick(None, window, cx)));
        for option in options.clone() {
            let RouteOption::Item { value, label, enabled } = option else {
                menu = menu.separator();
                continue;
            };
            let pick = on_pick.clone();
            menu = menu.item(
                PopupMenuItem::new(label).checked(current == Some(value)).disabled(!enabled).on_click(move |_, window, cx| pick(Some(value), window, cx)),
            );
        }
        menu
    }))
}

/// 키가 없어 고를 수 없는 선택지의 글(예: "OpenAI — 키 없음").
pub fn no_key_label(provider: &str) -> String {
    t!("aiui.settings.route_no_key", label = provider.to_string())
}

/// 설치되지 않은 CLI 선택지의 글(예: "Claude Code — 설치 안 됨").
pub fn cli_unavailable_label(provider: &str, status: &str) -> String {
    t!("aiui.settings.route_cli_unavailable", label = provider.to_string(), status = status.to_string())
}
