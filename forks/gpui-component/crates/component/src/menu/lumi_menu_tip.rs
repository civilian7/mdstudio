//! lumiStudio 추가 파일 (2026-10-28): 툴팁 있는 메뉴 항목.
//!
//! 포크 `PopupMenuItem`(`Item`)에는 툴팁 칸이 없다. 이 파일은 `PopupMenuItem::with_tooltip(이름, 설명)`을 더한다:
//! `ElementItem`으로 만들고, 항목 글자 칸(줄 폭 전체)에 `tooltip`을 건다. 마우스를 항목 위에 두면 표시 지연 뒤
//! 설명이 뜬다(메뉴 팝업 안에서도 같은 규칙). 체크·흐림·아이콘·누르기는 다른 항목과 같은 빌더를 그대로 쓴다.
//! 접근 키(`&`)는 풀지 않는다(이름은 보이는 그대로).
//!
//! 원본 파일은 `mod.rs`에 `mod lumi_menu_tip;` 한 줄만 더했다. forks/CHANGES.md 참고.

use gpui::{
    ElementId, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};

use super::PopupMenuItem;
use crate::tooltip::Tooltip;

/// 툴팁 안 글 칸의 시험 선택자.
pub const MENU_TIP_SELECTOR: &str = "lumi-menu-tip";

impl PopupMenuItem {
    /// 이름 `label`과 마우스를 올리면 보일 설명 `tip`이 있는 메뉴 항목(`ElementItem`).
    /// 요소 ID 는 이름에서 만든다: 한 메뉴 안에서 이름이 겹치지 않게 쓴다.
    pub fn with_tooltip(label: impl Into<SharedString>, tip: impl Into<SharedString>) -> Self {
        let label: SharedString = label.into();
        let tip: SharedString = tip.into();
        PopupMenuItem::element(move |_, _| {
            let tip = tip.clone();
            let name = format!("lumi-menu-item-{label}");
            let selector = name.clone();
            div()
                .id(ElementId::Name(name.into()))
                .debug_selector(move || selector.clone())
                .flex_1()
                .min_w_0()
                .child(label.clone())
                .tooltip(move |window, cx| {
                    let tip = tip.clone();
                    Tooltip::element(move |_, _| {
                        div().debug_selector(|| MENU_TIP_SELECTOR.to_string()).child(tip.clone())
                    })
                    .build(window, cx)
                })
                .into_any_element()
        })
    }
}
