//! 테마 토큰(원색 → 의미 → 컴포넌트)과 GPUI 테마 적용. 값은 IntelliJ Islands(Apache-2.0)에서 생성한다.
//!
//! - 토큰 파일 `themes/islands-{dark,light}.json` 은 `tools/gen_theme.py` 가 만든다(JetBrains 소스 변환).
//! - [`tokens`]로 모드별 토큰을 얻는다. 모델은 GPUI를 모른다([`model`], [`Color`]).
//! - [`install`]이 토큰을 gpui-component 의 테마 체계(`ThemeConfig`)로 옮겨 기본 위젯이 모두
//!   Islands 색으로 그려지게 한다. 코드 에디터용 구문 색은 같은 설정의 `highlight` 로 함께 들어간다.
//!
//! ```ignore
//! gpui_kit::application().run(|cx| {
//!     gpui_kit::init(cx);
//!     lumi_theme::install(cx, lumi_theme::Mode::Dark).unwrap();
//!     // ... 창 열기. 모드 전환은 lumi_theme::set_mode(cx, Mode::Light)
//! });
//! ```

mod apply;
mod color;
pub mod font_check;
pub mod layout;
pub mod model;

use std::sync::OnceLock;

pub use apply::{
    HEADING_RATIO, InstallError, SMALL_RATIO, TEXT_SM_RATIO, TINY_RATIO, heading_font_size, highlight_theme, highlight_theme_json,
    hsla, install, mono_font_family, mono_font_size, rem_for_ui, set_font_families, set_font_sizes, set_mode, is_installed_font, scaled_ui_font_size, small_font_size, theme_config_json,
    tiny_font_size, ui_font_family, ui_font_size, DIVIDER_MIN_CONTRAST, contrast_ratio, title_divider,
};
/// 역할별 글자 크기 메서드(`text_ui()`, `text_small()`): 크기를 리터럴·`text_xs()` 대신 이것으로 고른다.
pub use gpui_kit::component::TextRoleExt;
pub use color::{Color, ColorError};
pub use font_check::{cached_monospace, font_choices, is_monospace_font, scan_monospace, set_cached_monospace};
pub use layout::{IconSize, Layout, RADIUS_MINI};
pub use model::Tokens;

/// 테마 모드.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    Dark,
    Light,
}

impl Mode {
    pub const ALL: [Mode; 2] = [Mode::Dark, Mode::Light];

    pub const fn is_dark(self) -> bool {
        matches!(self, Mode::Dark)
    }

    /// 반대 모드.
    pub const fn toggled(self) -> Self {
        match self {
            Mode::Dark => Mode::Light,
            Mode::Light => Mode::Dark,
        }
    }

    /// 토큰 파일의 `meta.mode` 값.
    pub const fn name(self) -> &'static str {
        match self {
            Mode::Dark => "dark",
            Mode::Light => "light",
        }
    }
}

const DARK_JSON: &str = include_str!("../themes/islands-dark.json");
const LIGHT_JSON: &str = include_str!("../themes/islands-light.json");

/// JSON 텍스트에서 토큰을 읽는다(내장 테마 외의 파일을 시험할 때).
pub fn parse_tokens(json: &str) -> Result<Tokens, serde_json::Error> {
    serde_json::from_str(json)
}

/// 모드의 내장 토큰. 처음 부를 때 한 번 읽어 둔다.
pub fn tokens(mode: Mode) -> &'static Tokens {
    static DARK: OnceLock<Tokens> = OnceLock::new();
    static LIGHT: OnceLock<Tokens> = OnceLock::new();
    let (cell, json) = match mode {
        Mode::Dark => (&DARK, DARK_JSON),
        Mode::Light => (&LIGHT, LIGHT_JSON),
    };
    cell.get_or_init(|| parse_tokens(json).expect("내장 테마 JSON 이 모델과 맞지 않는다(gen_theme.py 를 다시 실행)"))
}

#[cfg(test)]
mod tests;
