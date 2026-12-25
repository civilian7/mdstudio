//! 편집기 본문 펜스 코드 색 — 마크다운 소스의 울타리 코드 블록과 문법 없는 언어의 코드 탭을 미리보기와 같은 `lumi-highlight`
//! 로 칠한다(docs/59 2·9·10절). 칠하는 일은 공용 크레이트 `lumi-code-highlight`(docs/59 11절)가 하고, 여기에는 MDStudio 정책만
//! 있다: 보기 > 구문 강조(끄면 이 색도 끈다 — 사용자 색과 같은 규칙), 미리보기만 보기인 탭은 칠하지 않는다.

use gpui_kit::{App, Entity, EntityId};
use gpui_kit::component::input::EditorState;
use lumi_code_highlight::HighlightHost;

pub(crate) use lumi_code_highlight::refresh_all;
#[cfg(test)]
pub(crate) use lumi_code_highlight::{MARGIN, painted_for_test, rescan_for_test, ui_copies_for_test, window_for_test};

/// MDStudio 정책: 보기 > 구문 강조가 켜져 있고, 소유 탭이 미리보기만 보기가 아니다.
struct MdHost;

impl HighlightHost for MdHost {
    fn enabled(&self, owner: Option<EntityId>, cx: &App) -> bool {
        let syntax = lumi_shell::app_prefs::<crate::prefs::Prefs>(cx).is_none_or(|p| p.display.syntax_highlight);
        syntax && !owner.is_some_and(|t| crate::cmd_gaps::preview_only(t, cx))
    }
}

fn ensure_host(cx: &mut App) {
    if !lumi_code_highlight::has_host(cx) {
        lumi_code_highlight::set_host(MdHost, cx);
    }
}

/// 탭 소스 편집기(나누기 둘째 칸·따로 연 창 포함)에 단다. `owner` = 그 편집기를 가진 탭(따로 연 창은 `None`).
pub(crate) fn attach(editor: &Entity<EditorState>, owner: Option<EntityId>, cx: &mut App) {
    ensure_host(cx);
    lumi_code_highlight::attach(editor, owner, cx);
}

/// 코드 탭 편집기에 단다: 문서 전체를 `lang`(강조 정의 이름 — `doc_kind::fallback_language`)으로 칠한다.
pub(crate) fn attach_whole(editor: &Entity<EditorState>, lang: &str, cx: &mut App) {
    ensure_host(cx);
    lumi_code_highlight::attach_whole(editor, lang, cx);
}
