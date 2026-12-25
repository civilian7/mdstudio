//! 문서 구조 묶음(G)의 명령: 이동 > 문서로 이동(Ctrl+T), 편집 > JSON/XML 서식 정리·한 줄로 줄이기.
//! 목차 판의 세 쪽(목차·속성·문제)은 `outline.rs`. 순수 규칙은 `md_studio_structure`.

#[path = "structure/code_format.rs"]
mod code_format;
#[path = "structure/quick_open.rs"]
mod quick_open;

use gpui_kit::App;
use lumi_shell::{ActionRegistry, RegistryError};

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    quick_open::register(reg)?;
    code_format::register(reg)?;
    Ok(())
}

/// 서식을 정리할 JSON/XML 글이 있는가(본문 팝업용).
pub(crate) use code_format::target_exists as code_target_exists;

pub(crate) fn register_handlers(cx: &mut App) {
    quick_open::register_handlers(cx);
    code_format::register_handlers(cx);
}
