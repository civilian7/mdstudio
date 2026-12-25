//! lumiStudio 추가 파일 (2026-10-29): 단축키 키캡 — 키마다 따로 둥근 상자(`Ctrl` `Shift` `F`).
//!
//! 메뉴 항목·명령 팔레트·툴팁·시작 화면·단축키 설정 대화상자가 모두 이 한 곳으로 그린다(같은 키가 화면마다 다르게
//! 보이지 않게). 명세는 SC `TSCD2DCanvas.DrawKbdCap`(Delphi, `controls/src/SCDirect2D.pas`)과 색 규칙
//! `SCDrawKbdShortcut`(`SCBase.pas`)이다 — 코드가 아니라 치수·색 규칙만 가져왔다:
//!
//! - 키마다 상자 하나, 상자 사이 3px, 상자 안 좌우 5px, 높이 16px(96 DPI, UI 13px 기준 — 여기서는 rem 비례라
//!   확대·축소를 따른다), 한 글자 키는 정사각(최소 폭 = 높이).
//! - 바탕은 놓이는 면에서 한 단계 떨어진 불투명 색, 글자는 본문 가까이 짙게(보조 글자색이 아니다), 테두리 1px.
//!   색은 앱 테마(`lumi_theme` `component.menu.keycap_*`)가 [`KeycapColors`] 전역으로 넣고, 없으면 이 포크
//!   테마에서 고른다. 상자가 불투명이라 선택(호버) 줄 위에서도 대비가 그대로다.
//! - 반지름은 배지·칩과 같은 3px(`lumi_theme::layout::RADIUS_MINI`), 글자는 아주 작은 글씨(UI 13px 일 때 10px,
//!   2026-10-25 정책에서 '메뉴 키캡' 허용 위치).
//! - 수식 키 차례·이름은 [`Kbd::format`]과 같다(Windows·Linux `Ctrl` `Alt` `Shift` `Win`, macOS `⌃⌥⇧⌘`).
//!
//! 흐림(비활성 항목)은 부르는 쪽이 감싸서 정한다(메뉴는 `opacity(0.5)`).

use gpui::{
    AnyElement, App, BoxShadow, Global, Hsla, InteractiveElement as _, IntoElement, Keystroke, Modifiers,
    ParentElement as _, Styled as _, div, point, px, relative, rems,
};

use crate::{ActiveTheme as _, TextRoleExt as _, h_flex, kbd::Kbd, lumi_text::UI_TEXT_REMS};

/// 키캡 높이 / rem: UI 13px 일 때 16px.
pub const KEYCAP_HEIGHT_REMS: f32 = UI_TEXT_REMS * 16.0 / 13.0;
/// 키캡 안 좌우 여백 / rem: UI 13px 일 때 5px.
pub const KEYCAP_PAD_REMS: f32 = UI_TEXT_REMS * 5.0 / 13.0;
/// 키캡 사이 간격 / rem: UI 13px 일 때 3px.
pub const KEYCAP_GAP_REMS: f32 = UI_TEXT_REMS * 3.0 / 13.0;
/// 키캡 반지름(px, 고정 — 배지·칩과 같다).
pub const KEYCAP_RADIUS: f32 = 3.0;

/// 키캡 색(앱 테마가 넣는다).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeycapColors {
    /// 상자 바탕(불투명).
    pub bg: Hsla,
    /// 상자 테두리.
    pub border: Hsla,
    /// 키 이름 글자.
    pub fg: Hsla,
}

impl Global for KeycapColors {}

/// 앱 테마의 키캡 색을 건다(테마·모드가 바뀔 때마다 다시 부른다).
pub fn set_keycap_colors(colors: KeycapColors, cx: &mut App) {
    cx.set_global(colors);
}

/// 지금 키캡 색. 앱이 걸지 않았으면 포크 테마에서 고른다(바탕 = muted, 테두리 = border, 글자 = 본문).
pub fn keycap_colors(cx: &App) -> KeycapColors {
    if let Some(c) = cx.try_global::<KeycapColors>() {
        return *c;
    }
    let theme = cx.theme();
    KeycapColors { bg: *theme.tokens.muted, border: theme.border, fg: theme.foreground }
}

/// 한 타를 키 이름 조각으로: 수식 키(Ctrl·Alt·Shift·Win 차례) 다음 키 이름. 이름은 [`Kbd::format`] 표기.
pub fn keycap_parts(stroke: &Keystroke) -> Vec<String> {
    let m = stroke.modifiers;
    let only = |control, alt, shift, platform| Keystroke {
        modifiers: Modifiers { control, alt, shift, platform, function: false },
        key: String::new(),
        key_char: None,
    };
    // 수식 키만 든 한 타를 format 하면 끝에 구분자(`+`)가 붙는다(macOS 는 구분자 없음).
    let name = |s: Keystroke| Kbd::format(&s).trim_end_matches('+').to_string();
    let mut parts = Vec::with_capacity(5);
    if m.control {
        parts.push(name(only(true, false, false, false)));
    }
    if m.alt {
        parts.push(name(only(false, true, false, false)));
    }
    if m.shift {
        parts.push(name(only(false, false, true, false)));
    }
    if m.platform {
        parts.push(name(only(false, false, false, true)));
    }
    if !stroke.key.is_empty() {
        let key = Keystroke { modifiers: Modifiers::default(), key: stroke.key.clone(), key_char: None };
        parts.push(Kbd::format(&key));
    }
    parts.retain(|p| !p.is_empty());
    parts
}

/// 키캡 상자 하나.
fn keycap(name: String, colors: KeycapColors) -> AnyElement {
    let sel = format!("keycap:{name}");
    div()
        .debug_selector(move || sel.clone())
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .h(rems(KEYCAP_HEIGHT_REMS))
        .min_w(rems(KEYCAP_HEIGHT_REMS))
        .px(rems(KEYCAP_PAD_REMS))
        .rounded(px(KEYCAP_RADIUS))
        .border_1()
        // 아래쪽 1px 그림자: 눌리는 키처럼 보이게(SC `DrawKbdCap` 의 아래 가장자리 어두운 선, 2026-11-05 사용자 요청)
        .shadow(vec![BoxShadow {
            color: Hsla { l: colors.border.l * 0.55, a: 0.55, ..colors.border },
            offset: point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: false,
        }])
        .border_color(colors.border)
        .bg(colors.bg)
        .text_color(colors.fg)
        .text_tiny()
        .line_height(relative(1.))
        .whitespace_nowrap()
        .child(name)
        .into_any_element()
}

/// 한 타를 키마다 상자로 이은 줄(`Ctrl` `Shift` `F`). 시험용 선택자는 줄 `kbd:<한 타>`, 상자 `keycap:<이름>`.
pub fn keycaps(stroke: &Keystroke, cx: &App) -> AnyElement {
    let colors = keycap_colors(cx);
    let unparsed = stroke.unparse();
    h_flex()
        .flex_none()
        .gap(rems(KEYCAP_GAP_REMS))
        .debug_selector(|| format!("kbd:{unparsed}"))
        .children(keycap_parts(stroke).into_iter().map(|p| keycap(p, colors)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_follow_modifier_order() {
        let p = |s: &str| keycap_parts(&Keystroke::parse(s).unwrap());
        if cfg!(target_os = "macos") {
            assert_eq!(p("cmd-shift-f"), vec!["⇧", "⌘", "F"]);
            assert_eq!(p("ctrl-alt-shift-cmd-j"), vec!["⌃", "⌥", "⇧", "⌘", "J"]);
        } else {
            assert_eq!(p("ctrl-shift-f"), vec!["Ctrl", "Shift", "F"]);
            assert_eq!(p("ctrl-alt-shift-j"), vec!["Ctrl", "Alt", "Shift", "J"]);
            assert_eq!(p("f5"), vec!["F5"]);
            assert_eq!(p("shift-pagedown"), vec!["Shift", "Page Down"]);
        }
    }

    #[test]
    fn sizes_are_sixteen_five_three_at_ui_thirteen() {
        let rem = 13.0 / UI_TEXT_REMS;
        assert!((rem * KEYCAP_HEIGHT_REMS - 16.0).abs() < 1e-4);
        assert!((rem * KEYCAP_PAD_REMS - 5.0).abs() < 1e-4);
        assert!((rem * KEYCAP_GAP_REMS - 3.0).abs() < 1e-4);
    }
}
