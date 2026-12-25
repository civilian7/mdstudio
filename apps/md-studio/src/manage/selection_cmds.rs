//! 줄·선택 명령의 자리(편집 메뉴의 `줄 ▸`·`선택 ▸`·`대/소문자 바꾸기 ▸`는 2026-11-12 뺐다 — 명령은 단축키·팔레트·본문 문맥 메뉴에 남는다), 열 블록 선택 모드, 도움말 「제스처와 숨은 기능」(발견성, 2026-11-07).
//!
//! 키로만 닿던 편집기 명령(줄 옮기기·복제·주석·대소문자, 여러 캐럿, 열 블록)을 메뉴에 올린다 — 사용자가 「열 블록은 설명서를
//! 읽지 않으면 알 수 없는 숨은 기능」이라고 지적했다.
//!
//! - 줄·대소문자·들여쓰기·주석·짝 괄호는 이미 있는 명령([`super::editor_keys`])이라 메뉴 자리만 더한다(ID·키 그대로).
//! - 여러 캐럿 명령은 SQLStudio `editor_cmds/carets.rs`와 같은 ID·같은 키(다음 같은 단어 Alt+J · 마지막 해제 Alt+Shift+J ·
//!   모두 Ctrl+Alt+J · 선택한 줄마다 캐럿 Alt+Shift+G). 동작은 포크 `multi_caret.rs`의 공개 메서드.
//! - 열 블록 키(Alt+Shift+↑/↓, macOS Cmd+Ctrl+↑/↓)는 포크 액션을 명령으로 올린다(`fork_commands` 와 같은 꼴) — 메뉴에 키가 보이고
//!   단축키 설정에서 바꿀 수 있다.
//! - **열 블록 선택 모드**(`editor.column_mode`, 체크): 켜면 수정 키 없는 끌기도 열 블록(포크 `set_column_mode`). 세션 동안만
//!   (설정 파일에 쓰지 않는다), 열린 모든 편집기와 새로 만드는 편집기에 건다. 켜진 동안 상태 표시줄에 `열 블록` 칩(누르면 끔).
//!   Esc 는 블록만 끝내고 모드는 그대로다.
//! - 본문 문맥 메뉴의 `줄 ▸`·`선택 ▸`는 없앴다(2026-11-13): 줄 복제·지우기는 공통 묶음, 같은 단어 모두 선택·선택한 줄마다 캐럿은
//!   선택 묶음에 풀어 놓는다(src/editor_spot_menu.rs).

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::base::input::{AddCursorAbove, AddCursorBelow, ColumnSelectDown, ColumnSelectUp, SELECT_ALL_OCCURRENCES_LIMIT};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{EditorState, Indent, Outdent};
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

use super::editor_keys::INPUT_CONTEXT;

gpui_kit::actions!(
    md_selection,
    [
        /// 다음 같은 단어 선택(Alt+J).
        SelectNextOccurrence,
        /// 마지막 선택 해제(Alt+Shift+J).
        UnselectOccurrence,
        /// 같은 단어 모두 선택(Ctrl+Alt+J).
        SelectAllOccurrences,
        /// 선택한 줄마다 캐럿(Alt+Shift+G).
        AddCaretsToLineEnds,
        /// 열 블록 선택 모드 켜기/끄기.
        ToggleColumnMode,
    ]
);

/// 이동 메뉴
const GO_MENU: &str = "go";

/// 열 블록 키를 올린 포크 명령: (ID, 액션, 이 OS 의 포크 기본 키). 키는 포크 `column_select.rs` `bind_keys` 와 같아야 한다
/// (UI 시험 `editor_keys_match_fork_bindings` 가 [`super::editor_keys::fork_commands`]로 함께 본다).
pub(crate) fn column_fork_commands() -> Vec<(&'static str, Box<dyn Action>, Vec<&'static str>)> {
    let (up, down) = if cfg!(target_os = "macos") { ("cmd-ctrl-up", "cmd-ctrl-down") } else { ("alt-shift-up", "alt-shift-down") };
    vec![
        ("editor.column_select_up", Box::new(ColumnSelectUp), vec![up]),
        ("editor.column_select_down", Box::new(ColumnSelectDown), vec![down]),
    ]
}

/// 명령 등록(메뉴 자리는 [`place`] — 모든 메뉴가 생긴 뒤). `editor_keys::register` 다음에 부른다.
pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 열 블록 넓히기 명령은 포크 입력란 명령과 함께 `editor_keys::register`가 올린다(`fork_commands`)
    let source = |cx: &App| crate::menu_ctx::source(cx);
    for (id, action, key) in [
        ("editor.select_next_occurrence", Box::new(SelectNextOccurrence) as Box<dyn Action>, "alt-j"),
        ("editor.unselect_occurrence", Box::new(UnselectOccurrence), "alt-shift-j"),
        ("editor.select_all_occurrences", Box::new(SelectAllOccurrences), "ctrl-alt-j"),
        ("editor.add_carets_to_line_ends", Box::new(AddCaretsToLineEnds), "alt-shift-g"),
    ] {
        reg.register(ActionSpec::boxed(id, action).key_in(key, INPUT_CONTEXT).enabled_when(source))?;
    }
    reg.register(ActionSpec::new("editor.column_mode", ToggleColumnMode).icon(Lucide::SquareDashedText).enabled_when(source).checked(column_mode))?;
    Ok(())
}

/// 메뉴 자리(`menu_layout::apply`가 모든 등록 뒤에 부른다). 명령 ID·단축키는 그대로.
pub(crate) fn place(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 편집 메뉴의 줄 ▸ · 선택 ▸ 하위 메뉴는 없앴다(2026-11-12 사용자). 자주 쓰는 것만 편집 메뉴에 바로 둔다(같은 날 되살림):
    // [줄 복제·지우기·위로·아래로] | [들여쓰기·내어쓰기(목록 단계)·줄 주석] | [열 블록 선택 모드]. 나머지는 단축키·명령 팔레트
    for (id, order) in [
        ("editor.line_duplicate", 300),
        ("editor.line_delete", 310),
        ("editor.line_move_up", 320),
        ("editor.line_move_down", 330),
        ("editor.indent", 400),
        ("editor.outdent", 410),
        ("editor.line_comment", 420),
        ("editor.column_mode", 500),
    ] {
        reg.place(id, lumi_shell::actions::menus::EDIT, order)?;
    }
    // 표 편집·표 맞추기는 메뉴 막대에 두지 않는다(2026-11-12 사용자: 넣는 것은 삽입, 고치는 것은 편집이라 자리가 애매 — 일단 둔다).
    // Ctrl+Shift+T·Ctrl+Enter·본문 문맥 메뉴·도구 모음으로 쓴다
    reg.place("editor.matching_pair", GO_MENU, 220)?;

    // 본문 문맥 메뉴의 줄 ▸·선택 ▸ 하위 메뉴는 없앴다(2026-11-13, 하위 메뉴를 만들지 않는다): 줄 복제·줄 지우기는 공통 묶음
    // (src/editor_menu.rs), 같은 단어 모두 선택·선택한 줄마다 캐럿은 누른 자리 선택 묶음(src/editor_spot_menu.rs)에 풀어 놓는다.
    // (선택 묶음은 고른 글이 있을 때만 붙으므로 따로 감추지 않는다. 낱말 묶음은 감싼 명령 spot.select_word_all)
    Ok(())
}

// ───────────────────────── 열 블록 선택 모드(세션 동안) ─────────────────────────

#[derive(Default)]
struct ColumnMode {
    on: bool,
    /// 모드를 건 편집기들(새 창 편집기 포함). 없어진 것은 다음에 걸 때 걷어 낸다.
    editors: Vec<WeakEntity<EditorState>>,
}

impl Global for ColumnMode {}

/// 열 블록 선택 모드가 켜져 있나.
pub(crate) fn column_mode(cx: &App) -> bool {
    cx.try_global::<ColumnMode>().is_some_and(|m| m.on)
}

/// 새 편집기에 지금 모드를 건다(`cmd_gaps::setup_editor`).
pub(crate) fn setup_editor(editor: &Entity<EditorState>, cx: &mut App) {
    let on = column_mode(cx);
    cx.default_global::<ColumnMode>().editors.push(editor.downgrade());
    if on {
        editor.update(cx, |e, cx| e.set_column_mode(true, cx));
    }
}

/// 모드를 켜거나 끈다(열린 모든 편집기에).
pub(crate) fn set_column_mode(on: bool, cx: &mut App) {
    let editors: Vec<Entity<EditorState>> = {
        let m = cx.default_global::<ColumnMode>();
        m.on = on;
        m.editors.retain(|w| w.upgrade().is_some());
        m.editors.iter().filter_map(WeakEntity::upgrade).collect()
    };
    for e in editors {
        e.update(cx, |e, cx| e.set_column_mode(on, cx));
    }
    lumi_shell::refresh_menus(cx);
    cx.refresh_windows();
}

// ───────────────────────── 처리기 ─────────────────────────

/// 지금 탭 편집기에(읽기 전용이어도 — 선택만 바꾼다) 하고 초점을 편집기로.
fn with_editor(cx: &mut App, f: impl FnOnce(&mut EditorState, &mut Window, &mut Context<EditorState>) + 'static) {
    let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
    crate::with_window(cx, move |window, cx| {
        editor.update(cx, |s, cx| {
            f(s, window, cx);
            s.focus(window, cx);
        });
    });
}

/// 메뉴·명령 팔레트에서 부른 포크 입력란 액션(들여쓰기 …): 편집기에 초점을 주고 그 편집기로 다시 보낸다.
/// 초점을 줄 수 없으면(미리보기만 …) 보내지 않는다 — 다시 이 처리기로 돌아오는 고리를 막는다.
fn redispatch_to_editor(action: Box<dyn Action>, cx: &mut App) {
    let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
    crate::with_window(cx, move |window, cx| {
        let focus = editor.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        if focus.is_focused(window) {
            window.dispatch_action(action, cx);
        }
    });
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &SelectNextOccurrence, cx| {
        with_editor(cx, |s, _, cx| {
            s.select_next_occurrence(cx);
        })
    });
    cx.on_action(|_: &UnselectOccurrence, cx| {
        with_editor(cx, |s, _, cx| {
            s.unselect_occurrence(cx);
        })
    });
    cx.on_action(|_: &SelectAllOccurrences, cx| select_all(cx));
    cx.on_action(|_: &AddCaretsToLineEnds, cx| {
        with_editor(cx, |s, _, cx| {
            s.add_carets_to_line_ends(cx);
        })
    });
    // 메뉴·팔레트에서 부를 때(편집기에 초점이 있으면 편집기 자신이 먼저 처리한다)
    cx.on_action(|_: &AddCursorAbove, cx| with_editor(cx, |s, _, cx| s.add_caret_vertical(true, cx)));
    cx.on_action(|_: &AddCursorBelow, cx| with_editor(cx, |s, _, cx| s.add_caret_vertical(false, cx)));
    cx.on_action(|_: &ColumnSelectUp, cx| redispatch_to_editor(Box::new(ColumnSelectUp), cx));
    cx.on_action(|_: &ColumnSelectDown, cx| redispatch_to_editor(Box::new(ColumnSelectDown), cx));
    cx.on_action(|_: &Indent, cx| redispatch_to_editor(Box::new(Indent), cx));
    cx.on_action(|_: &Outdent, cx| redispatch_to_editor(Box::new(Outdent), cx));
    cx.on_action(|_: &ToggleColumnMode, cx| {
        let on = !column_mode(cx);
        set_column_mode(on, cx);
        if let Some(editor) = crate::editor_ops::active_editor(cx) {
            crate::with_window(cx, move |window, cx| editor.update(cx, |s, cx| s.focus(window, cx)));
        }
    });
}

/// 같은 단어 모두 선택: 상한을 넘으면 앞쪽만 고르고 알린다.
fn select_all(cx: &mut App) {
    let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
    crate::with_window(cx, move |window, cx| select_all_in(&editor, window, cx));
}

/// 그 편집기에서 같은 단어 모두 선택(고른 글이 없으면 캐럿 낱말) — 본문 문맥 메뉴 낱말 묶음도 쓴다.
pub(crate) fn select_all_in(editor: &Entity<EditorState>, window: &mut Window, cx: &mut App) {
    let all = editor.update(cx, |s, cx| {
        let all = s.select_all_occurrences(SELECT_ALL_OCCURRENCES_LIMIT, cx);
        s.focus(window, cx);
        all
    });
    if let Some(all) = all.filter(|a| a.truncated()) {
        window.push_notification(Notification::info(t!("mdsel-occurrences_limit", selected = all.selected, total = all.total)), cx);
    }
}

// ───────────────────────── 도움말 부록: 제스처와 숨은 기능 ─────────────────────────

/// 「제스처와 숨은 기능」 표 줄들: (기능, 하는 법). 키는 지금 키맵(바꾼 키 포함)에서 명령 ID 로 찾는다.
pub(crate) fn gesture_rows(cx: &App) -> Vec<(String, String)> {
    use lumi_shell::keymap as km;
    let reg = ActionRegistry::global(cx);
    let ov = km::current_overrides(cx);
    // 첫 키(번호 북마크처럼 별칭이 뒤에 붙는 명령). 명령 팔레트는 나중 키가 이기므로(Ctrl+K) 마지막 키 — `key_last`
    let pick = |id: &str, last: bool| -> String {
        reg.get(id)
            .and_then(|s| {
                let keys = km::effective_keystrokes(s, &ov);
                if last { keys.last().cloned() } else { keys.first().cloned() }
            })
            .map(|k| format!("`{}`", km::display(&k)))
            .unwrap_or_else(|| "—".to_string())
    };
    let key = |id: &str| pick(id, false);
    let key_last = |id: &str| pick(id, true);
    let tr = lumi_i18n::global();
    let menu = |id: &str| reg.menu_item_title(id, tr).replace("...", "").replace('…', "");
    let modifier = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
    let alt = if cfg!(target_os = "macos") { "Option" } else { "Alt" };
    vec![
        (
            t!("mdsel-g-column"),
            t!(
                "mdsel-g-column-how",
                alt = alt,
                up = key("editor.column_select_up"),
                down = key("editor.column_select_down"),
                mode = menu("editor.column_mode")
            ),
        ),
        (
            t!("mdsel-g-carets"),
            t!(
                "mdsel-g-carets-how",
                alt = alt,
                above = key("editor.add_cursor_above"),
                below = key("editor.add_cursor_below"),
                next = key("editor.select_next_occurrence"),
                all = key("editor.select_all_occurrences"),
                lines = key("editor.add_carets_to_line_ends")
            ),
        ),
        (t!("mdsel-g-esc"), t!("mdsel-g-esc-how")),
        (t!("mdsel-g-link"), t!("mdsel-g-link-how", modifier = modifier)),
        (t!("mdsel-g-word"), t!("mdsel-g-word-how")),
        (
            t!("mdsel-g-bookmark"),
            t!(
                "mdsel-g-bookmark-how",
                toggle = key("go.bookmark_toggle"),
                set = key("go.bookmark_set_1"),
                goto = key("go.bookmark_goto_1")
            ),
        ),
        (t!("mdsel-g-fold"), t!("mdsel-g-fold-how", fold = key("view.fold_current"), unfold = key("view.unfold_current"))),
        (t!("mdsel-g-lines"), t!("mdsel-g-lines-how", up = key("editor.line_move_up"), down = key("editor.line_move_down"), dup = menu("editor.line_duplicate"))),
        (t!("mdsel-g-image"), t!("mdsel-g-image-how")),
        (t!("mdsel-g-context"), t!("mdsel-g-context-how")),
        (t!("mdsel-g-status"), t!("mdsel-g-status-how")),
        (t!("mdsel-g-palette"), t!("mdsel-g-palette-how", key = key_last("app.command_palette"))),
    ]
}

/// 도움말 부록에 붙일 Markdown 구역.
pub(crate) fn gesture_section(cx: &App) -> String {
    let mut md = format!(
        "\n## {}\n\n{}\n\n| {} | {} |\n|---|---|\n",
        t!("mdsel-g-title"),
        t!("mdsel-g-intro"),
        t!("mdsel-g-feature"),
        t!("mdsel-g-how")
    );
    for (what, how) in gesture_rows(cx) {
        md.push_str(&format!("| {} | {} |\n", what.replace('|', "\\|"), how.replace('|', "\\|")));
    }
    md
}
