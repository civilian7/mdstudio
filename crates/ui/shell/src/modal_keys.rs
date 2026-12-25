//! 모달 대화상자가 열려 있는 동안 앱 전역 단축키를 막는다(docs/24 '단축키 설정' — 모달 안 전역 키).
//!
//! 대화상자가 떠 있을 때 Ctrl+S·Ctrl+Tab·Ctrl+Shift+N·커밋(Ctrl+Alt+Shift+Enter)·Ctrl+Q 같은 전역 명령 키가
//! 대화상자 뒤 화면을 바꾸지 않게 한다. 막는 곳은 한 곳, 키 입력 가로채기(`App::intercept_keystrokes`)다:
//!
//! - 대화상자가 열려 있고, 이 키가 지금 초점 더미에서 이기는 바인딩이 **레지스트리 명령**이며, 그 바인딩이
//!   **대화상자 바깥 문맥**(문맥 없음 또는 `Dialog` 보다 바깥에서만 맞는 문맥)이면 전파를 멈춘다.
//! - 대화상자 자체 키(Enter·Esc·Tab)와 입력란 편집 키는 포크 컴포넌트 바인딩이라 막지 않는다.
//! - 허용 목록([`allow_in_modal`])의 명령은 그대로 둔다. 셸 기본은 확대·축소(`view.zoom_*`), 앱은 F1 문맥 도움말을 더한다.
//! - 사용자 재정의(`keymap.toml`)도 실제 키맵으로 풀기 때문에 그대로 따른다.
//!
//! 메뉴·팔레트·[`crate::dispatch`]로 부르는 명령은 막지 않는다(키 입력만 본다). 창 닫기 단추와 종료 가드는 그대로다.

use std::collections::BTreeSet;

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::registry::ActionRegistry;

/// 모달 안에서도 키로 부를 수 있는 명령 ID.
struct ModalAllowed(BTreeSet<SharedString>);

impl Global for ModalAllowed {}

/// 셸이 기본으로 허용하는 명령(확대·축소).
const SHELL_ALLOWED: &[&str] = &["view.zoom_in", "view.zoom_out", "view.zoom_reset"];

/// 모달 대화상자가 열린 동안에도 키로 부를 명령을 더한다(예: F1 문맥 도움말).
pub fn allow_in_modal(cx: &mut App, id: impl Into<SharedString>) {
    ensure(cx);
    cx.global_mut::<ModalAllowed>().0.insert(id.into());
}

/// 모달 안에서 허용된 명령 ID 목록(시험·보고용).
pub fn allowed_in_modal(cx: &App) -> Vec<SharedString> {
    cx.try_global::<ModalAllowed>().map(|a| a.0.iter().cloned().collect()).unwrap_or_default()
}

fn ensure(cx: &mut App) {
    if cx.try_global::<ModalAllowed>().is_none() {
        cx.set_global(ModalAllowed(SHELL_ALLOWED.iter().map(|s| SharedString::from(*s)).collect()));
    }
}

/// 가로채기를 건다. [`crate::init`]이 한 번 부른다.
pub(crate) fn install(cx: &mut App) {
    ensure(cx);
    cx.intercept_keystrokes(|ev, window, cx| {
        if !window.has_active_dialog(cx) {
            return;
        }
        if blocked_command(cx, &ev.context_stack, &ev.keystroke, true).is_some() {
            cx.stop_propagation();
        }
    })
    .detach();
}

/// 모달 대화상자가 열린 상태라고 보고, 이 문맥 더미에서 이 키가 막히면 막히는 명령 ID를 돌려준다.
///
/// `dialog_open` 은 가로채기에서 이미 확인했을 때 `true` 로 넘긴다(시험은 더미만 가지고 부른다).
/// 초점이 대화상자 밖에 있어도(더미에 `Dialog` 없음) 대화상자가 열려 있으면 모든 바깥 명령 키를 막는다.
pub fn blocked_command(cx: &App, stack: &[KeyContext], keystroke: &Keystroke, dialog_open: bool) -> Option<SharedString> {
    if !dialog_open {
        return None;
    }
    let reg = cx.try_global::<ActionRegistry>()?;
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let (winners, _) = keymap.bindings_for_input(std::slice::from_ref(keystroke), stack);
    let winner = winners.first()?;
    let id = reg.id_of(winner.action())?;
    if cx.try_global::<ModalAllowed>().is_some_and(|a| a.0.contains(id)) {
        return None;
    }
    // 대화상자 문맥의 위치(없으면 더미 끝 = 모두 바깥)
    let dialog_at = stack.iter().position(|c| c.contains("Dialog")).unwrap_or(stack.len());
    let outside = match winner.predicate() {
        None => true,
        // 깊이 d 는 stack[..d] 의 마지막 문맥에서 맞았다는 뜻. Dialog 를 포함하지 않으면 바깥 바인딩
        Some(p) => p.depth_of(stack).is_none_or(|d| d <= dialog_at),
    };
    outside.then(|| id.clone())
}
