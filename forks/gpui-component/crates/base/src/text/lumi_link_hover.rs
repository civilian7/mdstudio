//! lumiStudio 추가: 마우스가 올라간 링크의 주소를 전역 값으로 알린다(브라우저의 「링크 주소 보이기」).
//!
//! `Inline` 의 마우스 이동 처리가 링크 안팎이 바뀔 때만 [`set_hovered_link`] 를 부른다. 앱은
//! `cx.observe_global::<HoveredLink>` 로 바뀜을 받아 주소를 어디에 보일지 정한다(전역을 읽기만 하는 글은 마우스를 따라
//! 다시 그려지지 않는다 — 읽는 쪽이 앱이므로).

use gpui::{App, Global, SharedString};

/// 지금 마우스가 올라간 링크의 주소. 없으면 `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HoveredLink(pub Option<SharedString>);

impl Global for HoveredLink {}

/// 지금 올라간 링크 주소(없으면 `None`).
pub fn hovered_link(cx: &App) -> Option<SharedString> {
    cx.try_global::<HoveredLink>().and_then(|h| h.0.clone())
}

/// 바뀐 때만 쓴다(같은 값이면 관찰자를 깨우지 않는다).
pub(crate) fn set_hovered_link(url: Option<SharedString>, cx: &mut App) {
    if cx.try_global::<HoveredLink>().map(|h| &h.0) == Some(&url) || (url.is_none() && !cx.has_global::<HoveredLink>()) {
        return;
    }
    cx.set_global(HoveredLink(url));
}
