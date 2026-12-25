//! lumiStudio 추가 파일 (2026-10-21): 글자 크기 역할.
//!
//! gpui-component 는 보통 글자를 `text_sm`(0.875 rem), 보조 글자를 `text_xs`(0.75 rem), 큰 글자를
//! `text_base`(1 rem)로 그린다. lumiStudio 는 rem 을 "UI 글꼴 / 0.875"로 둬서(`lumi_theme::rem_for_ui`)
//! `text_sm` = UI 글꼴(13px)이지만, `text_xs`는 11.1px, `text_base`는 14.9px가 되어 정책
//! (UI 13 / 작은 글씨 12)과 어긋난다. 그래서 역할 이름으로 크기를 고르는 메서드를 둔다:
//!
//! - [`TextRoleExt::text_ui`]: UI 글꼴(= `text_sm`, rem × 0.875). 메뉴·탭·버튼·입력란·대화상자 본문.
//! - [`TextRoleExt::text_small`]: 작은 글씨(UI × 12/13 → 12px). 키캡·상태 표시줄·설명 줄·작은 버튼.
//!
//! 둘 다 rem 단위라 확대·축소(rem 변경)를 그대로 따른다. 원본 파일은 `text_xs()`/`text_base()`를 이
//! 메서드로 바꾸는 몇 줄만 고친다(forks/CHANGES.md 2026-10-21).

use gpui::{Styled, rems};

/// UI 글꼴 크기 / rem.
pub const UI_TEXT_REMS: f32 = 0.875;
/// 작은 글씨 크기 / rem: UI 13px 일 때 12px.
pub const SMALL_TEXT_REMS: f32 = UI_TEXT_REMS * 12.0 / 13.0;
/// 아주 작은 글씨 크기 / rem: UI 13px 일 때 10px(메뉴 단축키 키캡 전용).
pub const TINY_TEXT_REMS: f32 = UI_TEXT_REMS * 10.0 / 13.0;

/// 역할별 글자 크기.
pub trait TextRoleExt: Styled + Sized {
    /// UI 글꼴 크기(13px 기준).
    fn text_ui(self) -> Self {
        self.text_size(rems(UI_TEXT_REMS))
    }

    /// 작은 글씨 크기(12px 기준).
    fn text_small(self) -> Self {
        self.text_size(rems(SMALL_TEXT_REMS))
    }

    /// 아주 작은 글씨 크기(10px 기준). 메뉴 단축키 키캡처럼 보조 표시에만 쓴다.
    fn text_tiny(self) -> Self {
        self.text_size(rems(TINY_TEXT_REMS))
    }
}

impl<T: Styled> TextRoleExt for T {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_is_twelve_when_ui_is_thirteen() {
        let rem = 13.0 / UI_TEXT_REMS;
        assert!((rem * UI_TEXT_REMS - 13.0).abs() < 1e-4);
        assert!((rem * SMALL_TEXT_REMS - 12.0).abs() < 1e-4);
    }
}
