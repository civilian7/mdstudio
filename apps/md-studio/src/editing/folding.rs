//! 접기 명령: 접기·펼치기(캐럿 자리)·모두 접기·모두 펼치기·제목 수준까지 접기. 원본 `TSCMarkdownSourceEditor.ApplyFold`,
//! `TfrmMain.FoldToLevel`(보기 > 접기 ▸, 수준별 여섯을 펴서 놓는다).
//!
//! 구간은 원본 규칙(`md_studio_editing::fold`: 제목 구역·울타리·표·앞맺음)으로 고르지만, 실제로 접는 것은 편집기의
//! 접기 후보(마크다운 구문 트리의 구역·블록)다 — 같은 줄에서 시작하는 후보만 접는다. 그래서 원본과 끝 줄이 조금 다를 수
//! 있다(구문 트리 구역은 끝의 빈 줄을 포함한다). 표는 구문 트리에서 머리글부터 잡혀 구분선 줄에서 시작하는 원본 구간과
//! 시작이 달라 접히지 않을 수 있다.

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::EditorState;
use gpui_kit::*;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_editing::fold::{BLOCK_LEVEL, FoldRange, fold_ranges};
use serde::Deserialize;

use super::{caret_line, with_editor};

const MENU: &str = "view/fold";

gpui_kit::actions!(md_fold, [FoldCurrent, UnfoldCurrent, FoldAll, UnfoldAll]);

/// 제목 수준까지 접기(1~6).
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = md_fold, no_json)]
pub struct FoldToLevel {
    pub level: usize,
}

pub(super) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.add_menu(MENU, 400)?;
    reg.register(ActionSpec::new("view.fold_current", FoldCurrent).icon(Lucide::ChevronsDownUp).key("ctrl-alt-left").menu(MENU, 100).enabled_when(crate::menu_ctx::source))?;
    reg.register(ActionSpec::new("view.unfold_current", UnfoldCurrent).icon(Lucide::ChevronsUpDown).key("ctrl-alt-right").menu(MENU, 110).enabled_when(crate::menu_ctx::source))?;
    reg.register(ActionSpec::new("view.fold_all", FoldAll).menu(MENU, 120).enabled_when(crate::menu_ctx::source))?;
    reg.register(ActionSpec::new("view.unfold_all", UnfoldAll).menu(MENU, 130).enabled_when(crate::menu_ctx::source))?;
    for level in 1..=6usize {
        reg.register(ActionSpec::new(format!("view.fold_level_{level}"), FoldToLevel { level }).menu(MENU, 200 + level as u32).enabled_when(crate::menu_ctx::source))?;
    }
    Ok(())
}

fn ranges(editor: &Entity<EditorState>, cx: &App) -> Vec<FoldRange> {
    fold_ranges(&editor.read(cx).text().to_string())
}

/// 접기(또는 펴기). 바뀌었으면 `true`.
fn set_fold(editor: &Entity<EditorState>, line: usize, fold: bool, cx: &mut App) -> bool {
    editor.update(cx, |e, cx| match e.fold_state_at_line(line) {
        Some(folded) if folded != fold => e.toggle_fold_at_line(line, cx),
        _ => false,
    })
}

/// 캐럿을 품은 가장 안쪽 구간부터 바깥으로, 접기 후보인 첫 구간.
fn around_caret(editor: &Entity<EditorState>, fold: bool, cx: &mut App) {
    let line = caret_line(editor, cx);
    let mut inner: Vec<FoldRange> = ranges(editor, cx).into_iter().filter(|r| r.from_line <= line && line <= r.to_line).collect();
    inner.sort_by_key(|r| r.to_line - r.from_line);
    for r in inner {
        if set_fold(editor, r.from_line, fold, cx) {
            return;
        }
    }
}

fn all(editor: &Entity<EditorState>, fold: bool, cx: &mut App) {
    for r in ranges(editor, cx) {
        set_fold(editor, r.from_line, fold, cx);
    }
}

/// 먼저 모두 펴고 그 수준의 제목 구역을 접는다 — 「그 상태로 만들기」(원본: 이미 접힌 깊은 구역이 남지 않게).
fn to_level(editor: &Entity<EditorState>, level: usize, cx: &mut App) {
    all(editor, false, cx);
    for r in ranges(editor, cx) {
        if r.level == level && r.level != BLOCK_LEVEL {
            set_fold(editor, r.from_line, true, cx);
        }
    }
}

pub(super) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &FoldCurrent, cx| with_editor(cx, |e, _, cx| around_caret(&e, true, cx)));
    cx.on_action(|_: &UnfoldCurrent, cx| with_editor(cx, |e, _, cx| around_caret(&e, false, cx)));
    cx.on_action(|_: &FoldAll, cx| with_editor(cx, |e, _, cx| all(&e, true, cx)));
    cx.on_action(|_: &UnfoldAll, cx| with_editor(cx, |e, _, cx| all(&e, false, cx)));
    cx.on_action(|a: &FoldToLevel, cx| {
        let level = a.level;
        with_editor(cx, move |e, _, cx| to_level(&e, level, cx))
    });
}
