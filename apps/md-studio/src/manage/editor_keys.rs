//! 편집기 글쇠(7차 C, 원본 `SourceConfig` 의 「글쇠 배치」 + `TextEditor.KeyCommands`).
//!
//! 원본은 소스 편집기의 키 명령 표(`TTextEditorKeyCommands`, 줄 지우기·줄 옮기기·주석·책갈피·짝 괄호…)를 JSON 배치
//! (`COMPONENT\TextEditor\Keymaps\*.json`: 기본·Visual Studio·Borland·JetBrains)로 갈아 끼웠다(`SCEditorKeymapApply`).
//! 여기서는 그 명령들을 **앱 명령 레지스트리**에 올려 단축키 설정·프리셋([`super::keymap_presets`])이 같은 엔진
//! (`lumi_shell::keymap` — `gpui::Unbind` 로 기본 키를 끄고 새 키를 더함)으로 바꾸게 한다.
//!
//! - **포크 입력란 고정 키**(낱말 이동·지우기·문서 처음/끝·들여쓰기·캐럿 더하기 등 — 포크가 `Input` 문맥에 묶음)는 포크 액션을
//!   그대로 명령으로 올리고 기본 키를 `Input` 문맥에 같은 키로 적는다. 바꾸면 엔진이 그 문맥의 같은 키·같은 액션 바인딩을
//!   `Unbind` 로 끄므로 **포크를 고치지 않고** 덮어쓴다(포크 키 표와 어긋나면 UI 시험 `editor_keys_match_fork_bindings` 가 잡는다).
//! - 포크에 없던 명령(줄 지우기·줄 끝까지 지우기·위에 새 줄·줄 옮기기·줄 복제·대소문자·짝 괄호·주석·낱말 고르기·공백 지우기)은
//!   여기서 만든다 — 줄 일은 포크 `line_ops`(여러 캐럿·실행 취소 한 번), 나머지는 글 규칙 + `apply_edits` 한 번.
//! - 주석은 마크다운이라 HTML 주석 `<!-- … -->`(원본 Markdown 언어 정의의 주석과 같다).

use gpui_kit::App;
// 캐럿 더하기 액션은 component 가 다시 내보내지 않아 base 에서 직접
use gpui_kit::base::input::{AddCursorAbove, AddCursorBelow};
use gpui_kit::component::input::{
    DeleteToNextWordEnd, DeleteToPreviousWordStart, EditorState, MoveEnd, MoveHome, MoveToEnd, MoveToNextWord,
    MoveToPreviousWord, MoveToStart, SelectToEnd, SelectToNextWordEnd, SelectToPreviousWordStart, SelectToStart,
};
use gpui_kit::*;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

gpui_kit::actions!(
    md_editor_keys,
    [
        LineDelete,
        DeleteToLineEnd,
        LineInsertAbove,
        LineMoveUp,
        LineMoveDown,
        LineDuplicate,
        UpperCase,
        LowerCase,
        ToggleCase,
        GoToMatchingPair,
        LineComment,
        SelectWord,
        MdIndent,
        MdOutdent,
    ]
);

/// 포크 입력란 액션을 올린 명령: (ID, 포크 액션, 이 OS 의 포크 기본 키). 키는 포크 `input/base/state.rs` `init` 과 같아야 한다.
pub(crate) fn fork_commands() -> Vec<(&'static str, Box<dyn Action>, Vec<&'static str>)> {
    #[cfg(target_os = "macos")]
    let k = |_win: &'static [&'static str], mac: &'static [&'static str], _lin: &'static [&'static str]| mac.to_vec();
    #[cfg(target_os = "windows")]
    let k = |win: &'static [&'static str], _mac: &'static [&'static str], _lin: &'static [&'static str]| win.to_vec();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let k = |_win: &'static [&'static str], _mac: &'static [&'static str], lin: &'static [&'static str]| lin.to_vec();
    let fork: Vec<(&'static str, Box<dyn Action>, Vec<&'static str>)> = vec![
        ("editor.word_left", Box::new(MoveToPreviousWord), k(&["ctrl-left"], &["alt-left"], &["ctrl-left"])),
        ("editor.word_right", Box::new(MoveToNextWord), k(&["ctrl-right"], &["alt-right"], &["ctrl-right"])),
        (
            "editor.select_word_left",
            Box::new(SelectToPreviousWordStart),
            k(&["ctrl-shift-left"], &["alt-shift-left"], &["alt-shift-left", "ctrl-shift-left"]),
        ),
        (
            "editor.select_word_right",
            Box::new(SelectToNextWordEnd),
            k(&["ctrl-shift-right"], &["alt-shift-right"], &["alt-shift-right", "ctrl-shift-right"]),
        ),
        ("editor.delete_word_left", Box::new(DeleteToPreviousWordStart), k(&["ctrl-backspace"], &["alt-backspace"], &["ctrl-backspace"])),
        ("editor.delete_word_right", Box::new(DeleteToNextWordEnd), k(&["ctrl-delete"], &["alt-delete"], &["ctrl-delete"])),
        ("editor.line_start", Box::new(MoveHome), k(&["home"], &["home", "ctrl-a", "cmd-left"], &["home"])),
        ("editor.line_end", Box::new(MoveEnd), k(&["end"], &["end", "ctrl-e", "cmd-right"], &["end"])),
        ("editor.doc_start", Box::new(MoveToStart), k(&["ctrl-home"], &["cmd-up"], &["ctrl-home"])),
        ("editor.doc_end", Box::new(MoveToEnd), k(&["ctrl-end"], &["cmd-down"], &["ctrl-end"])),
        ("editor.select_doc_start", Box::new(SelectToStart), k(&["ctrl-shift-home"], &["cmd-shift-up"], &["ctrl-shift-home"])),
        ("editor.select_doc_end", Box::new(SelectToEnd), k(&["ctrl-shift-end"], &["cmd-shift-down"], &["ctrl-shift-end"])),
        ("editor.add_cursor_above", Box::new(AddCursorAbove), k(&["ctrl-alt-up"], &["cmd-alt-up"], &["shift-alt-up"])),
        ("editor.add_cursor_below", Box::new(AddCursorBelow), k(&["ctrl-alt-down"], &["cmd-alt-down"], &["shift-alt-down"])),
    ];
    fork.into_iter()
        // 열 블록 넓히기(Alt+Shift+↑/↓) — 메뉴 편집 > 선택 ▸(selection_cmds.rs)
        .chain(super::selection_cmds::column_fork_commands())
        .collect()
}

/// 포크 입력란 키 문맥.
pub(crate) const INPUT_CONTEXT: &str = "Input";

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    for (id, action, keys) in fork_commands() {
        let mut spec = ActionSpec::boxed(id, action).hidden_in_palette();
        for k in keys {
            spec = spec.key_in(k, INPUT_CONTEXT);
        }
        reg.register(spec)?;
    }
    // 줄·대소문자 명령은 글을 고친다 — 읽기 전용·미리보기만에서는 흐림(crate::menu_ctx)
    let doc = |cx: &App| crate::menu_ctx::write(cx);
    // 원본 기본 배치(`ResetDefaults`)의 키 중 이 앱에서 쓸 수 있는 것만 기본으로 둔다 — Ctrl+Y(다시 실행)·Ctrl+W(탭 닫기)·
    // Ctrl+Enter 는 앱이 이미 쓰고, Ctrl+Alt+Shift+↑↓ 는 한 타 3키 상한을 넘는다.
    let new = |id: &'static str, action: Box<dyn Action>, key: Option<&'static str>| {
        let s = ActionSpec::boxed(id, action).enabled_when(doc);
        match key {
            Some(k) => s.key_in(k, INPUT_CONTEXT),
            None => s,
        }
    };
    // 줄 지우기 = Ctrl+Shift+K(VS Code 와 같다, 2026-11-12 사용자 「단축키가 필요함」). 볼랜드의 Ctrl+Y 는 기본 키맵에서 다시 실행이라
    // 볼랜드 프리셋(`resources/keymaps/borland.toml`)이 건다
    reg.register(new("editor.line_delete", Box::new(LineDelete), Some("secondary-shift-k")))?;
    reg.register(new("editor.delete_to_line_end", Box::new(DeleteToLineEnd), Some("secondary-shift-y")))?;
    reg.register(new("editor.line_insert_above", Box::new(LineInsertAbove), None))?;
    reg.register(new("editor.line_move_up", Box::new(LineMoveUp), Some("alt-up")))?;
    reg.register(new("editor.line_move_down", Box::new(LineMoveDown), Some("alt-down")))?;
    reg.register(new("editor.line_duplicate", Box::new(LineDuplicate), None))?;
    reg.register(new("editor.upper_case", Box::new(UpperCase), None))?;
    reg.register(new("editor.lower_case", Box::new(LowerCase), None))?;
    reg.register(new("editor.toggle_case", Box::new(ToggleCase), None))?;
    reg.register(new("editor.matching_pair", Box::new(GoToMatchingPair), Some("secondary-m")))?;
    reg.register(new("editor.line_comment", Box::new(LineComment), Some("secondary-/")))?;
    // 들여쓰기·내어쓰기는 포크 액션(줄 앞 공백)을 쓰지 않는다(2026-11-12 사용자: 마크다운에서 줄 앞 공백은 목록 밖에서는 뜻이 없다) —
    // 줄 종류에 맞게: 제목 = 수준, 목록 = 단계, 코드 블록·소스코드 탭 = 공백, 그 밖 = 아무것도 안 함(`md_studio_editing::indent`).
    // 키는 포크와 같은 Ctrl+] / Ctrl+[ — 나중에 건 앱 바인딩이 포크 바인딩보다 먼저다(UI 시험 `indent_follows_the_line_kind`)
    reg.register(new("editor.indent", Box::new(MdIndent), Some("secondary-]")))?;
    reg.register(new("editor.outdent", Box::new(MdOutdent), Some("secondary-[")))?;
    reg.register(new("editor.select_word", Box::new(SelectWord), None))?;
    Ok(())
}

/// 지금 편집기로(읽기 전용 탭이면 거절).
fn edit(cx: &mut App, f: impl FnOnce(&mut EditorState, &mut Window, &mut Context<EditorState>) + 'static) {
    let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
    crate::with_window(cx, move |window, cx| {
        if crate::tab_flags::refuse_read_only(window, cx) {
            return;
        }
        editor.update(cx, |e, cx| f(e, window, cx));
    });
}

/// 지금 탭이 마크다운인가와 들여쓰기 한 단계의 공백 수.
fn indent_unit(cx: &App) -> (bool, usize) {
    let markdown = crate::area::AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()).is_none_or(|t| t.read(cx).is_markdown());
    let width = lumi_shell::app_prefs::<crate::Prefs>(cx).map_or(4, |p| p.document.tab_width);
    (markdown, if markdown { width.clamp(2, 4) } else { width.max(1) })
}

/// Tab·Shift+Tab 도 같은 규칙으로(2026-11-12 사용자): 마크다운 문서의 편집기에 초점이 있을 때 키를 먼저 본다(Ctrl+V 와 같은 길).
/// 제목·목록 줄이면 수준·단계를 바꾸고, 보통 문단·표면 아무것도 하지 않는다. 코드 블록 안·빈 줄·소스코드 탭·읽기 전용·
/// 완성 목록이 열려 있을 때는 편집기의 보통 Tab 에 맡긴다.
fn install_tab(cx: &mut App) {
    cx.intercept_keystrokes(|ev, window, cx| {
        let k = &ev.keystroke;
        let m = &k.modifiers;
        if k.key != "tab" || m.control || m.alt || m.platform || m.function {
            return;
        }
        let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
        let (focused, menu_open) = {
            let e = editor.read(cx);
            (e.focus_handle(cx).is_focused(window), e.completion_menu_state().open)
        };
        let (markdown, unit) = indent_unit(cx);
        if !focused || menu_open || !markdown || !crate::menu_ctx::write(cx) {
            return;
        }
        let (text, sel) = {
            let e = editor.read(cx);
            // 글은 Rope 에서 한 번만 편다 — `value().to_string()` 은 키마다 글 전체를 세 번 복사했다(docs/94 속도 4)
            (e.text().to_string(), e.selected_range())
        };
        match md_studio_editing::indent::tab_action(&text, sel, unit, m.shift) {
            md_studio_editing::indent::TabAction::Fallback => {}
            md_studio_editing::indent::TabAction::Swallow => cx.stop_propagation(),
            md_studio_editing::indent::TabAction::Edits(edits) => {
                editor.update(cx, |e, cx| e.apply_edits(edits, window, cx));
                cx.stop_propagation();
            }
        }
    })
    .detach();
}

/// 들여쓰기·내어쓰기: 마크다운 탭이면 줄 종류에 맞게, 소스코드 탭이면 걸친 줄 모두 공백으로.
fn shift_indent(cx: &mut App, outdent: bool) {
    let (markdown, unit) = indent_unit(cx);
    rewrite(cx, move |t, r| {
        let edits = md_studio_editing::indent::indent_edits(t, r, unit, outdent, markdown);
        (!edits.is_empty()).then_some((edits, None))
    });
}

/// 고른 범위들을 글 규칙으로 고친다(실행 취소 한 번). `f(글, 범위) -> (고칠 것들, 새 캐럿)`.
fn rewrite(cx: &mut App, f: impl FnOnce(&str, std::ops::Range<usize>) -> Option<(Vec<(std::ops::Range<usize>, String)>, Option<std::ops::Range<usize>>)> + 'static) {
    edit(cx, move |e, window, cx| {
        let text = e.value().to_string();
        let Some((edits, sel)) = f(&text, e.selected_range()) else { return };
        if !edits.is_empty() {
            e.apply_edits(edits, window, cx);
        }
        if let Some(sel) = sel {
            e.set_selected_range(sel, cx);
        }
    });
}

pub(crate) fn register_handlers(cx: &mut App) {
    install_tab(cx);
    cx.on_action(|_: &LineDelete, cx| edit(cx, |e, w, cx| e.delete_lines(w, cx)));
    cx.on_action(|_: &LineDuplicate, cx| edit(cx, |e, w, cx| e.duplicate_lines(w, cx)));
    cx.on_action(|_: &LineMoveUp, cx| {
        edit(cx, |e, w, cx| {
            e.move_lines(true, w, cx);
        })
    });
    cx.on_action(|_: &LineMoveDown, cx| {
        edit(cx, |e, w, cx| {
            e.move_lines(false, w, cx);
        })
    });
    cx.on_action(|_: &UpperCase, cx| {
        edit(cx, |e, w, cx| {
            e.transform_selections(|s| s.to_uppercase(), w, cx);
        })
    });
    cx.on_action(|_: &LowerCase, cx| {
        edit(cx, |e, w, cx| {
            e.transform_selections(|s| s.to_lowercase(), w, cx);
        })
    });
    cx.on_action(|_: &ToggleCase, cx| {
        edit(cx, |e, w, cx| {
            e.transform_selections(toggle_case, w, cx);
        })
    });
    cx.on_action(|_: &DeleteToLineEnd, cx| rewrite(cx, |t, r| Some((vec![(r.start..line_end(t, r.start), String::new())], None))));
    cx.on_action(|_: &LineInsertAbove, cx| {
        rewrite(cx, |t, r| {
            let start = line_start(t, r.start);
            let indent: String = t[start..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            let at = start + indent.len();
            Some((vec![(start..start, format!("{indent}\n"))], Some(at..at)))
        })
    });
    cx.on_action(|_: &GoToMatchingPair, cx| rewrite(cx, |t, r| matching_pair(t, r.start).map(|at| (Vec::new(), Some(at..at)))));
    cx.on_action(|_: &LineComment, cx| rewrite(cx, |t, r| Some((toggle_line_comment(t, r), None))));
    cx.on_action(|_: &MdIndent, cx| shift_indent(cx, false));
    cx.on_action(|_: &MdOutdent, cx| shift_indent(cx, true));
    cx.on_action(|_: &SelectWord, cx| rewrite(cx, |t, r| word_at(t, r.start).map(|w| (Vec::new(), Some(w)))));
}

// ───────────────────────── 글 규칙(창 없이 시험) ─────────────────────────

fn line_start(t: &str, at: usize) -> usize {
    t[..at.min(t.len())].rfind('\n').map_or(0, |i| i + 1)
}

fn line_end(t: &str, at: usize) -> usize {
    let at = at.min(t.len());
    t[at..].find('\n').map_or(t.len(), |i| at + i)
}

/// 대소문자 뒤집기(원본 `AlternatingCase` 가 아니라 IntelliJ Toggle Case: 소문자가 하나라도 있으면 대문자로, 아니면 소문자로).
pub(crate) fn toggle_case(s: &str) -> String {
    if s.chars().any(char::is_lowercase) { s.to_uppercase() } else { s.to_lowercase() }
}

/// 캐럿이 닿은 **짝** 자리(마크다운용 — 원본 `GoToMatchingPair` 의 괄호 짝을 마크다운 짝으로 넓혔다). 차례:
/// ① 코드 울타리 줄(``` · ~~~)의 여는 줄 ↔ 닫는 줄 ② 수식 `$$` 줄 짝 ③ `<!--` ↔ `-->` ④ HTML 태그 `<태그>` ↔ `</태그>`
/// (같은 이름 중첩을 센다, `<br>` 같은 빈 태그와 `<a/>` 는 짝이 없다) ⑤ 괄호 `() [] {}`(캐럿 바로 뒤 글자 먼저, 없으면 바로 앞).
/// 짝으로 옮긴 캐럿은 짝의 맨 앞(울타리·태그는 그 줄·태그의 시작).
pub(crate) fn matching_pair(t: &str, at: usize) -> Option<usize> {
    let at = at.min(t.len());
    fence_pair(t, at).or_else(|| math_pair(t, at)).or_else(|| comment_pair(t, at)).or_else(|| tag_pair(t, at)).or_else(|| bracket_pair(t, at)).or_else(|| inline_pair(t, at))
}

/// 인라인 서식 짝(한 줄 안): 강조 `**` `__` `~~` `==`, 코드 `` ` ``(같은 길이의 역따옴표 묶음). 같은 종류의 표시를 줄에서 차례로 둘씩 짝짓고,
/// 캐럿이 표시 위(또는 바로 옆)에 있으면 짝 표시의 시작을 돌려준다.
fn inline_pair(t: &str, at: usize) -> Option<usize> {
    let at = at.min(t.len());
    let ls = t[..at].rfind('\n').map_or(0, |i| i + 1);
    let le = t[at..].find('\n').map_or(t.len(), |i| at + i);
    let line = &t[ls..le];
    let b = line.as_bytes();
    // (종류, 시작, 길이)
    let mut marks: Vec<(u8, usize, usize)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c == b'\\' {
            i += 2;
            continue;
        }
        if c == b'`' {
            let n = b[i..].iter().take_while(|x| **x == b'`').count();
            marks.push((c, i, n));
            i += n;
        } else if matches!(c, b'*' | b'_' | b'~' | b'=') && b.get(i + 1) == Some(&c) {
            let n = b[i..].iter().take_while(|x| **x == c).count();
            marks.push((c, i, n));
            i += n;
        } else {
            i += 1;
        }
    }
    let rel = at - ls;
    for kind in [b'`', b'*', b'_', b'~', b'='] {
        let list: Vec<&(u8, usize, usize)> = marks.iter().filter(|m| m.0 == kind).collect();
        let mut k = 0;
        while k + 1 < list.len() {
            // 역따옴표는 길이가 같을 때만 짝
            if kind == b'`' && list[k].2 != list[k + 1].2 {
                k += 1;
                continue;
            }
            let (a, z) = (list[k], list[k + 1]);
            if rel >= a.1 && rel <= a.1 + a.2 {
                return Some(ls + z.1);
            }
            if rel >= z.1 && rel <= z.1 + z.2 {
                return Some(ls + a.1);
            }
            k += 2;
        }
    }
    None
}

/// `i` 이상의 가장 가까운 글자 경계(끝을 넘으면 글 길이).
fn ceil_boundary(t: &str, i: usize) -> usize {
    let mut i = i.min(t.len());
    while !t.is_char_boundary(i) {
        i += 1;
    }
    i
}

/// 줄 목록: (시작, 끝(줄바꿈 앞), 글).
fn pair_lines(t: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut pos = 0;
    for l in t.split('\n') {
        out.push((pos, pos + l.len(), l.trim_end_matches('\r')));
        pos += l.len() + 1;
    }
    out
}

/// 코드 울타리 줄이면 (글자, 길이, 정보 문자열이 있는가).
fn fence_of(line: &str) -> Option<(char, usize, bool)> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let c = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = trimmed.chars().take_while(|x| *x == c).count();
    if n < 3 {
        return None;
    }
    let info = trimmed[n..].trim();
    if c == '`' && info.contains('`') {
        return None;
    }
    Some((c, n, !info.is_empty()))
}

/// 코드 울타리 짝: 캐럿 줄이 여는·닫는 울타리 줄이면 그 짝 줄의 울타리 시작.
fn fence_pair(t: &str, at: usize) -> Option<usize> {
    let lines = pair_lines(t);
    let caret = lines.iter().position(|(s, e, _)| at >= *s && at <= *e)?;
    let mut open: Option<(usize, char, usize)> = None;
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (i, (_, _, l)) in lines.iter().enumerate() {
        match (open, fence_of(l)) {
            (None, Some((c, n, _))) => open = Some((i, c, n)),
            (Some((oi, oc, on)), Some((c, n, info))) if c == oc && n >= on && !info => {
                pairs.push((oi, i));
                open = None;
            }
            _ => {}
        }
    }
    if let Some((oi, _, _)) = open {
        pairs.push((oi, lines.len() - 1)); // 닫히지 않은 울타리는 글 끝까지
    }
    let (a, b) = pairs.into_iter().find(|(a, b)| *a == caret || *b == caret)?;
    let other = if a == caret { b } else { a };
    if other == caret {
        return None;
    }
    let (s, _, l) = lines[other];
    Some(s + (l.len() - l.trim_start_matches(' ').len()))
}

/// 수식 `$$` 줄 짝(울타리 안은 건너뛴다).
fn math_pair(t: &str, at: usize) -> Option<usize> {
    let lines = pair_lines(t);
    let caret = lines.iter().position(|(s, e, _)| at >= *s && at <= *e)?;
    if lines[caret].2.trim() != "$$" {
        return None;
    }
    let mut in_fence: Option<(char, usize)> = None;
    let mut marks: Vec<usize> = Vec::new();
    for (i, (_, _, l)) in lines.iter().enumerate() {
        if let Some((c, n, info)) = fence_of(l) {
            match in_fence {
                None => in_fence = Some((c, n)),
                Some((oc, on)) if c == oc && n >= on && !info => in_fence = None,
                _ => {}
            }
            continue;
        }
        if in_fence.is_none() && l.trim() == "$$" {
            marks.push(i);
        }
    }
    let at_ix = marks.iter().position(|m| *m == caret)?;
    // 짝: 첫째↔둘째, 셋째↔넷째 …
    let other = marks.get(if at_ix % 2 == 0 { at_ix + 1 } else { at_ix - 1 })?;
    let (s, _, l) = lines[*other];
    Some(s + (l.len() - l.trim_start().len()))
}

/// HTML 주석 `<!--` ↔ `-->`: 캐럿이 `<!--`·`-->` 위(또는 바로 앞뒤)에 있을 때.
fn comment_pair(t: &str, at: usize) -> Option<usize> {
    let near = |tok: &str, from: usize| from <= at && at <= from + tok.len();
    if let Some(open) = t[..ceil_boundary(t, at + 4)].rfind("<!--").filter(|o| near("<!--", *o)) {
        return t[open + 4..].find("-->").map(|i| open + 4 + i);
    }
    if let Some(close) = t[..ceil_boundary(t, at + 3)].rfind("-->").filter(|c| near("-->", *c)) {
        return t[..close].rfind("<!--");
    }
    None
}

/// HTML 태그 하나: (시작, 끝(`>` 다음), 이름 소문자, 닫는 태그인가, 스스로 닫는가).
struct Tag {
    start: usize,
    end: usize,
    name: String,
    closing: bool,
    self_close: bool,
}

const VOID_TAGS: [&str; 14] = ["br", "hr", "img", "input", "meta", "link", "area", "base", "col", "embed", "param", "source", "track", "wbr"];

/// `from` 이후 첫 태그(주석·선언은 건너뛴다).
fn next_tag(t: &str, from: usize) -> Option<Tag> {
    let mut i = from;
    while let Some(off) = t[i..].find('<') {
        let start = i + off;
        let rest = &t[start + 1..];
        if rest.starts_with("!--") {
            i = t[start..].find("-->").map_or(t.len(), |e| start + e + 3);
            continue;
        }
        let closing = rest.starts_with('/');
        let body = if closing { &rest[1..] } else { rest };
        let name: String = body.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        if name.is_empty() || !name.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            i = start + 1;
            continue;
        }
        // 태그는 `>` 로 끝난다(사이에 `<` 가 없고 400 바이트 안)
        let tail = &t[start..ceil_boundary(t, start + 400)];
        let Some(gt) = tail.find('>') else {
            i = start + 1;
            continue;
        };
        if tail[1..gt].contains('<') {
            i = start + 1;
            continue;
        }
        let self_close = tail[..gt].ends_with('/');
        return Some(Tag { start, end: start + gt + 1, name: name.to_ascii_lowercase(), closing, self_close });
    }
    None
}

/// 캐럿이 든 태그(`<` 부터 `>` 까지, 양 끝 바로 옆 포함).
fn tag_at(t: &str, at: usize) -> Option<Tag> {
    // 캐럿 400바이트 앞부터 본다. 그 자리가 글자 가운데(한글 등 다중 바이트)일 수 있으니 자르지 말고 경계로 올린다
    let mut from = at.saturating_sub(400).min(t.len());
    while !t.is_char_boundary(from) {
        from += 1;
    }
    let mut hit = None;
    while let Some(tag) = next_tag(t, from) {
        if tag.start > at {
            break;
        }
        if at <= tag.end {
            hit = Some(tag);
            break;
        }
        from = tag.end;
    }
    hit
}

/// HTML 태그 짝: 여는 태그 ↔ 닫는 태그(같은 이름 중첩을 센다).
fn tag_pair(t: &str, at: usize) -> Option<usize> {
    let tag = tag_at(t, at)?;
    if tag.self_close || (!tag.closing && VOID_TAGS.contains(&tag.name.as_str())) {
        return None;
    }
    if !tag.closing {
        let mut depth = 1i32;
        let mut from = tag.end;
        while let Some(n) = next_tag(t, from) {
            from = n.end;
            if n.name != tag.name || n.self_close {
                continue;
            }
            depth += if n.closing { -1 } else { 1 };
            if depth == 0 {
                return Some(n.start);
            }
        }
        return None;
    }
    // 닫는 태그: 앞으로 훑으며 여는 태그와 짝을 센다
    let mut stack: Vec<usize> = Vec::new();
    let mut from = 0;
    while let Some(n) = next_tag(t, from) {
        if n.start >= tag.start {
            break;
        }
        from = n.end;
        if n.name != tag.name || n.self_close {
            continue;
        }
        if n.closing {
            stack.pop();
        } else {
            stack.push(n.start);
        }
    }
    stack.pop()
}

/// 괄호 짝 `() [] {}`(원본 `GoToMatchingPair`: 캐럿 바로 뒤 글자 먼저, 없으면 바로 앞).
fn bracket_pair(t: &str, at: usize) -> Option<usize> {
    const PAIRS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];
    let after = t[at.min(t.len())..].chars().next().map(|c| (at, c));
    let before = t[..at.min(t.len())].chars().next_back().map(|c| (at - c.len_utf8(), c));
    for (pos, c) in after.into_iter().chain(before) {
        if let Some(&(open, close)) = PAIRS.iter().find(|(o, _)| *o == c) {
            let mut depth = 0i32;
            for (i, ch) in t[pos..].char_indices() {
                if ch == open {
                    depth += 1;
                } else if ch == close {
                    depth -= 1;
                    if depth == 0 {
                        return Some(pos + i);
                    }
                }
            }
            return None;
        }
        if let Some(&(open, close)) = PAIRS.iter().find(|(_, cl)| *cl == c) {
            let mut depth = 0i32;
            for (i, ch) in t[..=pos].char_indices().rev() {
                if ch == close {
                    depth += 1;
                } else if ch == open {
                    depth -= 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
            }
            return None;
        }
    }
    None
}
/// 줄 주석 뒤집기: 고른 줄(없으면 캐럿 줄)이 모두 `<!-- … -->` 이면 벗기고, 아니면 줄마다 씌운다(빈 줄은 그대로).
pub(crate) fn toggle_line_comment(t: &str, r: std::ops::Range<usize>) -> Vec<(std::ops::Range<usize>, String)> {
    let start = line_start(t, r.start);
    let mut end_at = r.end.max(r.start);
    if end_at > r.start && end_at > 0 && t.as_bytes().get(end_at - 1) == Some(&b'\n') {
        end_at -= 1;
    }
    let end = line_end(t, end_at);
    let mut lines: Vec<(usize, &str)> = Vec::new();
    let mut pos = start;
    for l in t[start..end].split('\n') {
        lines.push((pos, l));
        pos += l.len() + 1;
    }
    let body: Vec<&(usize, &str)> = lines.iter().filter(|(_, l)| !l.trim().is_empty()).collect();
    let commented = |l: &str| {
        let s = l.trim();
        s.starts_with("<!--") && s.ends_with("-->") && s.len() >= 7
    };
    if body.is_empty() {
        return Vec::new();
    }
    let all = body.iter().all(|(_, l)| commented(l));
    body.iter()
        .map(|&&(p, l)| {
            let lead = l.len() - l.trim_start().len();
            let s = l.trim();
            let new = if all {
                let inner = s.strip_prefix("<!--").unwrap_or(s).strip_suffix("-->").unwrap_or(s);
                let inner = inner.strip_prefix(' ').unwrap_or(inner);
                let inner = inner.strip_suffix(' ').unwrap_or(inner);
                format!("{}{inner}", &l[..lead])
            } else {
                format!("{}<!-- {s} -->", &l[..lead])
            };
            (p..p + l.len(), new)
        })
        .collect()
}

/// 캐럿 아래 낱말(글자·숫자·`_`).
pub(crate) fn word_at(t: &str, at: usize) -> Option<std::ops::Range<usize>> {
    let w = |c: char| c.is_alphanumeric() || c == '_';
    let at = at.min(t.len());
    let s = at - t[..at].chars().rev().take_while(|c| w(*c)).map(char::len_utf8).sum::<usize>();
    let e = at + t[at..].chars().take_while(|c| w(*c)).map(char::len_utf8).sum::<usize>();
    (e > s).then_some(s..e)
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// 한글이 400바이트 넘게 이어진 줄에서도 죽지 않는다(예전: 글자 가운데를 잘라 패닉).
    #[test]
    fn matching_pair_survives_long_multibyte_lines() {
        let t = format!("{}<b>x</b>", "가".repeat(300));
        for at in (0..=t.len()).filter(|i| t.is_char_boundary(*i)) {
            let _ = matching_pair(&t, at);
        }
        let open = t.find("<b>").unwrap();
        assert_eq!(matching_pair(&t, open + 1), Some(t.find("</b>").unwrap()));
    }

    #[test]
    fn matching_pairs() {
        let t = "f(a[1], {b})";
        assert_eq!(matching_pair(t, 1), Some(11));
        assert_eq!(matching_pair(t, 12), Some(1));
        assert_eq!(matching_pair(t, 3), Some(5));
        assert_eq!(matching_pair("abc", 1), None);
    }

    #[test]
    fn markdown_pairs_html_tags_fences_math_comments() {
        // HTML 태그: 여는 ↔ 닫는(같은 이름 중첩을 센다)
        let t = "<div>a<div>b</div>c</div> <br> <p>x</p>";
        let open1 = t.find("<div>").unwrap();
        let close1 = t.rfind("</div>").unwrap();
        assert_eq!(matching_pair(t, open1 + 2), Some(close1), "바깥 여는 태그 → 바깥 닫는 태그");
        assert_eq!(matching_pair(t, close1 + 3), Some(open1), "바깥 닫는 태그 → 바깥 여는 태그");
        let open2 = t[open1 + 1..].find("<div>").unwrap() + open1 + 1;
        let close2 = t.find("</div>").unwrap();
        assert_eq!(matching_pair(t, open2 + 1), Some(close2), "안쪽끼리");
        assert_eq!(matching_pair(t, t.find("<br>").unwrap() + 1), None, "빈 태그는 짝이 없다");
        let p = t.find("<p>").unwrap();
        assert_eq!(matching_pair(t, p), Some(t.find("</p>").unwrap()));
        // 코드 울타리: 여는 줄 ↔ 닫는 줄
        let f = "앞\n```rust\nlet x = (1);\n```\n뒤";
        assert_eq!(matching_pair(f, f.find("```rust").unwrap() + 2), Some(f.rfind("```").unwrap()));
        assert_eq!(matching_pair(f, f.rfind("```").unwrap() + 1), Some(f.find("```rust").unwrap()));
        // 울타리 안 괄호는 그대로 괄호 짝
        let inside = f.find('(').unwrap();
        assert_eq!(matching_pair(f, inside), Some(f.find(')').unwrap()));
        // 수식 $$ 짝
        let m = "$$\nx^2\n$$\n끝";
        assert_eq!(matching_pair(m, 1), Some(m.rfind("$$").unwrap()));
        assert_eq!(matching_pair(m, m.rfind("$$").unwrap() + 1), Some(0));
        // HTML 주석
        let c = "a <!-- 메모 --> b";
        assert_eq!(matching_pair(c, c.find("<!--").unwrap() + 1), Some(c.find("-->").unwrap()));
        assert_eq!(matching_pair(c, c.find("-->").unwrap() + 1), Some(c.find("<!--").unwrap()));
        // 인라인 서식: 강조·코드
        let e = "가 **굵게** 와 `코드` 와 ~~삭제~~";
        let o = e.find("**").unwrap();
        let c2 = e.rfind("**").unwrap();
        assert_eq!(matching_pair(e, o + 1), Some(c2));
        assert_eq!(matching_pair(e, c2), Some(o));
        let b1 = e.find('`').unwrap();
        assert_eq!(matching_pair(e, b1), Some(e.rfind('`').unwrap()));
        assert_eq!(matching_pair(e, e.find("~~").unwrap()), Some(e.rfind("~~").unwrap()));
        // 짝이 없는 태그
        assert_eq!(matching_pair("<span>열기만", 2), None);
    }

    #[test]
    fn line_comments_toggle() {
        let t = "가\n  나\n\n다";
        let e = toggle_line_comment(t, 0..t.len());
        assert_eq!(e, vec![(0..3, "<!-- 가 -->".to_string()), (4..9, "  <!-- 나 -->".into()), (11..14, "<!-- 다 -->".into())]);
        let c = "<!-- 가 -->\n  <!-- 나 -->";
        let e = toggle_line_comment(c, 0..c.len());
        assert_eq!(e.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>(), vec!["가", "  나"]);
    }

    #[test]
    fn words_and_case() {
        assert_eq!(word_at("한글 word_1 끝", 8), Some(7..13));
        assert_eq!(toggle_case("Abc"), "ABC");
        assert_eq!(toggle_case("ABC"), "abc");
    }
}
