// lumiStudio: 수정함 (2026-10-21) — 글자 크기 정책(UI 13 / 작은 글씨 12): 키캡 text_xs → text_small, lumi_text.rs 참고
// lumiStudio: 수정함 (2026-10-29) — 키캡 그리기를 lumi_keycap.rs 로 옮김(팔레트·툴팁과 같은 모양)
//! lumiStudio 추가 파일 (2026-10-15): 메뉴 모양 확장.
//!
//! - 접근 키(mnemonic): 메뉴 이름·항목 이름에서 `&` 다음 글자가 접근 키다(`&File`, `종료(&X)`). `&&`는 `&` 글자.
//!   화면에는 `&`를 빼고 그 글자에 밑줄을 긋는다.
//! - 단축키 키캡: 키마다 작은 둥근 상자(`Ctrl` `Shift` `Z`).
//! - 메뉴 항목 아이콘 공급자: 앱이 액션 → 아이콘을 알려 주면 아이콘 없는 항목에 붙인다(앱 메뉴 막대의 `OwnedMenu`에는
//!   아이콘 자리가 없어서).
//!
//! 원본 파일은 몇 줄만 고쳐 이 파일을 부른다(`popup_menu.rs`, `app_menu_bar.rs`, `mod.rs`). forks/CHANGES.md 참고.

use gpui::{
    Action, AnyElement, App, Global, HighlightStyle, IntoElement, Keystroke,
    ParentElement as _, SharedString, StyledText, Styled as _, UnderlineStyle, div, px,
};
/// 메뉴 아이콘 이름(Lucide 전체 목록).
pub use gpui_kit_assets::IconName as MenuIcon;

/// 아이콘 열을 늘 둔다(아이콘이 없는 항목도 자리를 비워 글자 줄이 맞는다).
pub const ALWAYS_ICON_COLUMN: bool = true;

/// `&` 표기를 풀어 (보일 글, 밑줄 글자의 바이트 범위, 접근 키 소문자)를 돌려준다.
pub fn parse_mnemonic(label: &str) -> (String, Option<(std::ops::Range<usize>, char)>) {
    let mut out = String::with_capacity(label.len());
    let mut found = None;
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => out.push('&'),
                Some(k) => {
                    if found.is_none() {
                        let start = out.len();
                        out.push(k);
                        found = Some((start..out.len(), k.to_lowercase().next().unwrap_or(k)));
                    } else {
                        out.push(k);
                    }
                }
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    (out, found)
}

/// 접근 키(소문자). 없으면 `None`.
pub fn mnemonic_of(label: &str) -> Option<char> {
    parse_mnemonic(label).1.map(|(_, c)| c)
}

/// 접근 키 글자에 밑줄을 그은 이름. `underline`이 거짓이면 밑줄 없이 글만.
pub fn mnemonic_label(label: &str, underline: bool) -> AnyElement {
    // 창 밖으로 나가지 않게: 한 줄 + 넘치면 말줄임표(부모 flex 안에서 줄어들 수 있게 min_w_0).
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(mnemonic_label_inner(label, underline))
        .into_any_element()
}

fn mnemonic_label_inner(label: &str, underline: bool) -> AnyElement {
    let (text, found) = parse_mnemonic(label);
    let text: SharedString = text.into();
    match found.filter(|_| underline) {
        Some((range, _)) => StyledText::new(text)
            .with_highlights([(
                range,
                HighlightStyle {
                    underline: Some(UnderlineStyle {
                        thickness: px(1.),
                        color: None,
                        wavy: false,
                    }),
                    ..Default::default()
                },
            )])
            .into_any_element(),
        None => div().child(text).into_any_element(),
    }
}

/// 단축키를 키마다 작은 둥근 상자로(`Ctrl` `Shift` `Z`). 흐림은 부르는 쪽이 정한다.
/// 그리기는 `lumi_keycap.rs` 한 곳(명령 팔레트·툴팁과 같은 모양, 2026-10-29).
pub fn keycaps(stroke: &Keystroke, cx: &App) -> AnyElement {
    crate::lumi_keycap::keycaps(stroke, cx)
}

/// 액션 → 아이콘 공급자(앱이 건다).
pub struct MenuIconProvider(pub Box<dyn Fn(&dyn Action, &App) -> Option<MenuIcon>>);

impl Global for MenuIconProvider {}

/// 등록된 아이콘(없으면 `None`).
pub fn icon_for(action: Option<&dyn Action>, cx: &App) -> Option<MenuIcon> {
    let action = action?;
    cx.try_global::<MenuIconProvider>().and_then(|p| (p.0)(action, cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ampersand() {
        assert_eq!(parse_mnemonic("&File"), ("File".into(), Some((0..1, 'f'))));
        assert_eq!(parse_mnemonic("종료(&X)"), ("종료(X)".into(), Some((7..8, 'x'))));
        assert_eq!(parse_mnemonic("A && B"), ("A & B".into(), None));
        assert_eq!(parse_mnemonic("plain"), ("plain".into(), None));
        assert_eq!(mnemonic_of("E&xit"), Some('x'));
    }
}
