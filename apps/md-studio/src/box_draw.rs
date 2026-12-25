//! 도구 > 괘선 그리기(Ctrl+Alt+L): 켜 두면 소스 편집기에서 화살표로 가는 선을 긋는다. 원본 `mdcBoxDrawMode` →
//! `TSCMarkdownSourceEditor.ToggleBoxDrawing`·`BoxDrawStep`·`KeyDown`. 속셈은 `md_studio_structure::boxdraw`.
//!
//! 원본 규칙: 화살표 = 긋기, Shift+화살표 = 지우기, Esc = 끝(손이 먼저 아는 키). Ctrl·Alt 가 붙은 화살표는 평소대로.
//! 한 걸음은 편집 한 번(실행 취소 한 번에 되돌아간다). 아래로 나가면 빈 줄을 하나 더 만든다. 그은 뒤 선택은 풀고 캐럿을 다음 칸에.
//! 켠 편집기에 초점이 있을 때만 키를 가로챈다(다른 탭·다른 칸·대화상자는 평소대로). 탭을 바꿔도 모드는 그 편집기에 남는다.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{EditorState, RopeExt as _};
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_structure::boxdraw::{self, DOWN, LEFT, RIGHT, UP, byte_of_column, column_of};

gpui_kit::actions!(md_box_draw, [ToggleBoxDraw]);

/// 모드가 켜진 편집기.
#[derive(Default)]
struct Mode(Option<WeakEntity<EditorState>>);
impl Global for Mode {}

fn on(cx: &App) -> bool {
    cx.try_global::<Mode>().is_some_and(|m| m.0.as_ref().is_some_and(|w| w.upgrade().is_some()))
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(
        ActionSpec::new("tools.box_draw", ToggleBoxDraw)
            .icon(Lucide::SquareDashed)
            .key("secondary-alt-l")
            .menu(crate::editing::TOOLS_MENU, 215)
            .checked(on)
            // 켜져 있으면 끌 수 있게, 꺼져 있으면 글을 고칠 수 있을 때만(crate::menu_ctx)
            .enabled_when(|cx| on(cx) || crate::menu_ctx::write(cx)),
    )?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ToggleBoxDraw, cx| {
        crate::with_window(cx, |window, cx| {
            if on(cx) {
                stop(window, cx);
                return;
            }
            let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
            cx.set_global(Mode(Some(editor.downgrade())));
            editor.update(cx, |e, cx| e.focus(window, cx));
            window.push_notification(Notification::info(t!("boxdraw.on")), cx);
            lumi_shell::refresh_menus(cx);
        })
    });
    cx.intercept_keystrokes(|ev, window, cx| {
        let Some(editor) = cx.try_global::<Mode>().and_then(|m| m.0.as_ref().and_then(|w| w.upgrade())) else { return };
        if !editor.read(cx).focus_handle(cx).is_focused(window) {
            return;
        }
        let k = &ev.keystroke;
        let m = &k.modifiers;
        if m.control || m.alt || m.platform {
            return;
        }
        let dir = match k.key.as_str() {
            "left" => LEFT,
            "right" => RIGHT,
            "up" => UP,
            "down" => DOWN,
            "escape" if !m.shift => {
                stop(window, cx);
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        cx.stop_propagation();
        step(&editor, dir, m.shift, window, cx);
    })
    .detach();
}

fn stop(window: &mut Window, cx: &mut App) {
    cx.set_global(Mode(None));
    window.push_notification(Notification::info(t!("boxdraw.off")), cx);
    lumi_shell::refresh_menus(cx);
}

/// 한 걸음이 보는 줄 수(캐럿 줄 위아래): 가는 칸의 이웃까지 본다 — 캐럿 줄 ±1 이 가는 칸, 그 이웃이 ±2.
const REACH: usize = 2;

fn step(editor: &Entity<EditorState>, dir: u8, erase: bool, window: &mut Window, cx: &mut App) {
    editor.update(cx, |e, cx| {
        // 캐럿 둘레 다섯 줄만 편다 — 예전에는 방향키마다 글 전체를 `value().to_string()`(세 번 복사)으로 두 번 펴고 줄마다
        // `String` 으로 다시 나눴다(docs/94 속도 4). 창의 끝이 문서 끝일 때만 아래로 새 줄이 생긴다(창이 문서 끝까지 닿아 있다).
        let (base, text, at, byte) = {
            let rope = e.text();
            let p = rope.offset_to_point(e.cursor());
            let last = rope.lines_len().saturating_sub(1);
            let (w0, w1) = (p.row.saturating_sub(REACH), (p.row + REACH).min(last));
            let base = rope.line_start_offset(w0);
            (base, rope.slice(base..rope.line_end_offset(w1)).to_string(), p.row - w0, p.column)
        };
        let lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        let Some(cur) = lines.get(at) else { return };
        let col = column_of(cur, byte);
        let Some(s) = boxdraw::step(&lines, at, col, dir, erase) else { return };
        // 이미 그은 선 위를 지나가면 글자는 그대로다 — 그래도 캐럿은 다음 칸으로 간다(예전에는 바뀐 것이 없으면 멈춰서
        // 그어 둔 선을 따라가거나 건너갈 수 없었다, 2026-11-12 사용자: 표를 그리기 어렵다)
        if let Some((range, new)) = changed_span(&text, &lines, &s.lines) {
            crate::tab_flags::guarded_edits(e, vec![(base + range.start..base + range.end, new)], window, cx);
        }
        // 다음 칸으로 캐럿(선택 풂). 창 첫 줄의 문서 줄 번호 = 캐럿 줄 − `at`
        let first_row = e.text().offset_to_point(base).row;
        let to = e.text().line_start_offset(first_row + s.line) + byte_of_column(&s.lines[s.line], s.col);
        e.set_selected_range(to..to, cx);
    });
}

/// 옛 줄과 새 줄 사이에 바뀐 구간(바이트 범위, 새 글). 같으면 `None`. 걸음마다 많아야 두 줄 + 새 줄 하나라 이것만 바꾼다.
fn changed_span(text: &str, old: &[String], new: &[String]) -> Option<(std::ops::Range<usize>, String)> {
    let (n_old, n_new) = (old.len(), new.len());
    let mut first = 0;
    while first < n_old.min(n_new) && old[first] == new[first] {
        first += 1;
    }
    if first == n_old && first == n_new {
        return None;
    }
    let mut suf = 0;
    while suf < n_old - first && suf < n_new - first && old[n_old - 1 - suf] == new[n_new - 1 - suf] {
        suf += 1;
    }
    let (old_end, slice) = (n_old - suf, new[first..n_new - suf].join("
"));
    if first < old_end {
        let start = crate::outline::line_offset(text, first);
        let end = crate::outline::line_offset(text, old_end - 1) + old[old_end - 1].len();
        Some((start..end, slice))
    } else if first == n_old {
        Some((text.len()..text.len(), format!("
{slice}")))
    } else {
        let at = crate::outline::line_offset(text, first);
        Some((at..at, format!("{slice}
")))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn spans() {
        let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let text = "ab
cd";
        assert_eq!(super::changed_span(text, &v(&["ab", "cd"]), &v(&["ab", "cx"])), Some((3..5, "cx".into())));
        assert_eq!(super::changed_span(text, &v(&["ab", "cd"]), &v(&["ab", "cd", "│"])), Some((5..5, "
│".into())));
        assert_eq!(super::changed_span(text, &v(&["ab", "cd"]), &v(&["ab", "c┐", "│"])), Some((3..5, "c┐
│".into())));
        assert_eq!(super::changed_span(text, &v(&["ab", "cd"]), &v(&["ab", "cd"])), None);
    }
}
