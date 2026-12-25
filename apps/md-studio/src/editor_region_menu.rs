//! 소스 편집기 문맥 메뉴를 누른 영역에 맞게 고른다: 본체 · 거터(줄 번호·북마크 칸 / 접기 칸) · 미니맵 ·
//! 세로/가로 스크롤바.
//!
//! - 영역은 포크 [`EditorState::region_at`](마지막으로 그린 배치)으로 판정한다. 본체(글 영역)면 기존 편집기 메뉴
//!   (`editor_menu::EDITOR_POPUP`)를 그대로 쓴다.
//! - 거터·미니맵·스크롤바의 오른쪽 누르기는 캐럿·선택을 옮기지 않는다(포크 `set_region_context_menus`, 편집기를
//!   만들 때 `cmd_gaps::setup_editor`가 켠다). 줄 항목은 **누른 줄**에 일한다(캐럿 줄 아님): 메뉴를 열 때 누른
//!   편집기·줄·자리를 [`MenuTarget`]에 적어 두고 명령이 그것을 읽는다.
//! - 묶음은 레지스트리 문맥 메뉴(`place_popup`)라 접근 키·구분선 시험이 함께 본다. 이미 있는 명령은 그대로 놓고
//!   (다음/이전 북마크·모두 접기·줄 번호 표시 …) 누른 자리가 필요한 것만 새 명령이다(팔레트에는 숨김).
//! - 거터 항목은 대개 글을 고치지 않는다(읽기 전용 편집기에서도 그대로 켜진다). 고치는 것은 고칠 수 있는 편집기에서만 켜진다:
//!   줄 번호 칸의 「이 줄 복제」·「이 줄 지우기」와 그 줄에 고칠 수 있는 린트 문제가 있을 때만 보이는 「이 문제 교정」
//!   (2026-11-12, `lint_fixes::line_quick_fix` — 본문 메뉴와 같은 수정). Git 변경 표식 칸과 「이 변경 되돌리기」는 2026-11-13 Git
//!   기능과 함께 없앴다.

use gpui_kit::base::input::{EditorRegion, EditorScrollbarAxis, GutterPart, ScrollJump};
use gpui_kit::component::input::{EditorState, RopeExt as _};
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::*;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

/// 거터 줄 번호·북마크 칸(그 밖 진단·여백 칸도).
pub(crate) const GUTTER_POPUP: &str = "md_editor_gutter";
/// 거터 접기 칸.
pub(crate) const FOLD_POPUP: &str = "md_editor_fold";
const FOLD_LEVEL_SUB: &str = "md_editor_fold/level";
/// 미니맵.
pub(crate) const MINIMAP_POPUP: &str = "md_editor_minimap";
/// 세로 스크롤바.
pub(crate) const VSCROLL_POPUP: &str = "md_editor_vscroll";
/// 가로 스크롤바.
pub(crate) const HSCROLL_POPUP: &str = "md_editor_hscroll";

gpui_kit::actions!(
    md_region_menu,
    [
        GutterBookmark,
        GutterGoto,
        GutterSelect,
        GutterCopy,
        GutterFold,
        GutterUnfold,
        GutterDuplicateLine,
        GutterDeleteLine,
        GutterFixProblem,
        MinimapHere,
        ScrollHere,
        ScrollTop,
        ScrollBottom,
        ScrollPageUp,
        ScrollPageDown,
        ScrollLeft,
        ScrollRight,
    ]
);

/// 메뉴를 연 자리: 누른 편집기·창·영역·화면 위치.
#[derive(Clone)]
struct Target {
    editor: WeakEntity<EditorState>,
    window: AnyWindowHandle,
    region: EditorRegion,
    at: Point<Pixels>,
    /// 메뉴를 연 때의 글 판(바뀌었으면 줄을 고치는 항목은 하지 않는다).
    revision: u64,
    /// 누른 줄의 빠른 수정(거터일 때, 고칠 수 있는 린트 문제가 있으면).
    fix: Option<crate::lint_fixes::Fix>,
}

#[derive(Default)]
struct MenuTarget(Option<Target>);

impl Global for MenuTarget {}

fn target(cx: &App) -> Option<Target> {
    cx.try_global::<MenuTarget>().and_then(|t| t.0.clone())
}

/// 누른 줄(거터일 때)과 그 편집기.
fn target_line(cx: &App) -> Option<(Entity<EditorState>, usize)> {
    let t = target(cx)?;
    let EditorRegion::Gutter { line: Some(line), .. } = t.region else { return None };
    Some((t.editor.upgrade()?, line))
}

/// 누른 줄의 접힘 상태(`Some(true)` = 접힘, 접을 수 없는 줄이면 `None`).
fn fold_state(cx: &App) -> Option<bool> {
    let (e, line) = target_line(cx)?;
    e.read(cx).fold_state_at_line(line)
}

fn has_target(cx: &App) -> bool {
    target(cx).is_some_and(|t| t.editor.upgrade().is_some())
}

/// 명령 등록 + 문맥 메뉴 묶음(이미 있는 명령은 다 등록된 뒤에 부른다 — `editor_menu::register`).
pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    let line = |cx: &App| target_line(cx).is_some();
    reg.register(
        ActionSpec::new("editor.gutter_bookmark", GutterBookmark)
            .hidden_in_palette()
            .enabled_when(line)
            .checked(|cx| target_line(cx).is_some_and(|(e, l)| e.read(cx).bookmark_at(l).is_some())),
    )?;
    reg.register(ActionSpec::new("editor.gutter_goto", GutterGoto).hidden_in_palette().enabled_when(line))?;
    reg.register(ActionSpec::new("editor.gutter_select", GutterSelect).hidden_in_palette().enabled_when(line))?;
    reg.register(ActionSpec::new("editor.gutter_copy", GutterCopy).hidden_in_palette().enabled_when(line))?;
    reg.register(
        ActionSpec::new("editor.gutter_fold", GutterFold).hidden_in_palette().enabled_when(|cx| fold_state(cx) == Some(false)),
    )?;
    reg.register(
        ActionSpec::new("editor.gutter_unfold", GutterUnfold).hidden_in_palette().enabled_when(|cx| fold_state(cx) == Some(true)),
    )?;
    let editable_line = |cx: &App| target_line(cx).is_some_and(|(e, _)| e.read(cx).is_editable()) && crate::menu_ctx::write(cx);
    reg.register(ActionSpec::new("editor.gutter_duplicate_line", GutterDuplicateLine).hidden_in_palette().enabled_when(editable_line))?;
    reg.register(ActionSpec::new("editor.gutter_delete_line", GutterDeleteLine).hidden_in_palette().enabled_when(editable_line))?;
    let has_fix = |cx: &App| target(cx).is_some_and(|t| t.fix.is_some());
    reg.register(ActionSpec::new("editor.gutter_fix_problem", GutterFixProblem).hidden_in_palette().enabled_when(move |cx| has_fix(cx) && editable_line(cx)))?;
    reg.set_popup_visible_when("editor.gutter_fix_problem", has_fix)?;
    reg.register(ActionSpec::new("editor.minimap_here", MinimapHere).hidden_in_palette().enabled_when(has_target))?;
    reg.register(ActionSpec::new("editor.scroll_here", ScrollHere).hidden_in_palette().enabled_when(has_target))?;
    reg.register(ActionSpec::new("editor.scroll_top", ScrollTop).hidden_in_palette().enabled_when(has_target))?;
    reg.register(ActionSpec::new("editor.scroll_bottom", ScrollBottom).hidden_in_palette().enabled_when(has_target))?;
    reg.register(ActionSpec::new("editor.scroll_page_up", ScrollPageUp).hidden_in_palette().enabled_when(has_target))?;
    reg.register(ActionSpec::new("editor.scroll_page_down", ScrollPageDown).hidden_in_palette().enabled_when(has_target))?;
    reg.register(ActionSpec::new("editor.scroll_left", ScrollLeft).hidden_in_palette().enabled_when(has_target))?;
    reg.register(ActionSpec::new("editor.scroll_right", ScrollRight).hidden_in_palette().enabled_when(has_target))?;

    // 거터: 북마크 | 이 줄 | 표시 (백의 자리가 구분선 묶음)
    for (id, order) in [
        ("editor.gutter_bookmark", 100),
        ("go.bookmark_next", 110),
        ("go.bookmark_prev", 120),
        ("go.bookmark_clear", 130),
        ("editor.gutter_goto", 200),
        ("editor.gutter_select", 210),
        ("editor.gutter_copy", 220),
        ("editor.gutter_duplicate_line", 223),
        ("editor.gutter_delete_line", 226),
        ("editor.gutter_fix_problem", 240),
        ("view.line_numbers", 300),
    ] {
        reg.place_popup(id, GUTTER_POPUP, order)?;
    }
    // 접기 칸: 이 구역 | 모두·제목 수준까지 ▸ | 접기 여백
    for (id, order) in [
        ("editor.gutter_fold", 100),
        ("editor.gutter_unfold", 110),
        ("view.fold_all", 200),
        ("view.unfold_all", 210),
        ("view.folding", 300),
    ] {
        reg.place_popup(id, FOLD_POPUP, order)?;
    }
    reg.add_popup_menu(FOLD_LEVEL_SUB, 220)?;
    for level in 1..=6u32 {
        reg.place_popup(&format!("view.fold_level_{level}"), FOLD_LEVEL_SUB, 100 + level)?;
    }
    // 미니맵: 여기로 | 맨 위·맨 아래 | 미니맵 표시
    for (id, order) in [
        ("editor.minimap_here", 100),
        ("editor.scroll_top", 200),
        ("editor.scroll_bottom", 210),
        ("view.minimap", 300),
    ] {
        reg.place_popup(id, MINIMAP_POPUP, order)?;
    }
    // 세로 스크롤바: 여기로 | 맨 위·맨 아래 | 한 쪽 위·아래
    for (id, order) in [
        ("editor.scroll_here", 100),
        ("editor.scroll_top", 200),
        ("editor.scroll_bottom", 210),
        ("editor.scroll_page_up", 300),
        ("editor.scroll_page_down", 310),
    ] {
        reg.place_popup(id, VSCROLL_POPUP, order)?;
    }
    // 가로 스크롤바: 여기로 | 맨 왼쪽·맨 오른쪽
    for (id, order) in [("editor.scroll_here", 100), ("editor.scroll_left", 200), ("editor.scroll_right", 210)] {
        reg.place_popup(id, HSCROLL_POPUP, order)?;
    }
    Ok(())
}

/// 메뉴를 연 편집기에 일을 시킨다(액션 처리가 끝난 뒤, 그 편집기가 있는 창에서).
fn with_target(cx: &mut App, f: impl FnOnce(&Target, Entity<EditorState>, &mut Window, &mut App) + 'static) {
    let Some(t) = target(cx) else { return };
    let Some(editor) = t.editor.upgrade() else { return };
    cx.defer(move |cx| {
        let _ = t.window.update(cx, |_, window, cx| f(&t, editor, window, cx));
    });
}

fn with_line(cx: &mut App, f: impl FnOnce(Entity<EditorState>, usize, &mut Window, &mut App) + 'static) {
    with_target(cx, move |t, editor, window, cx| {
        if let EditorRegion::Gutter { line: Some(line), .. } = t.region {
            f(editor, line, window, cx);
        }
    });
}

fn jump(cx: &mut App, j: ScrollJump) {
    with_target(cx, move |_, editor, _, cx| editor.update(cx, |s, cx| s.scroll_jump(j, cx)));
}

/// 그 줄 처음부터 다음 줄 처음까지(끝 줄이면 글 끝).
fn line_range(s: &EditorState, line: usize) -> std::ops::Range<usize> {
    let text = s.text();
    let start = text.line_start_offset(line);
    let end = if line + 1 < text.lines_len() { text.line_start_offset(line + 1) } else { text.len() };
    start..end
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &GutterBookmark, cx| {
        with_line(cx, |e, line, w, cx| crate::editing::toggle_bookmark_at_line(&e, line, w, cx));
    });
    cx.on_action(|_: &GutterGoto, cx| {
        with_line(cx, |e, line, w, cx| {
            e.update(cx, |s, cx| {
                s.go_to_line(line, w, cx);
                s.focus(w, cx);
            })
        });
    });
    cx.on_action(|_: &GutterSelect, cx| {
        with_line(cx, |e, line, w, cx| {
            e.update(cx, |s, cx| {
                let r = line_range(s, line);
                s.set_selected_range(r, cx);
                s.focus(w, cx);
            })
        });
    });
    cx.on_action(|_: &GutterCopy, cx| {
        with_line(cx, |e, line, _, cx| {
            let text = {
                let s = e.read(cx);
                s.text().slice(line_range(s, line)).to_string()
            };
            let text = if text.ends_with('\n') { text } else { format!("{text}\n") };
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        });
    });
    let fold = |unfold: bool| {
        move |cx: &mut App| {
            with_line(cx, move |e, line, _, cx| {
                e.update(cx, |s, cx| {
                    if s.fold_state_at_line(line) == Some(unfold) {
                        s.toggle_fold_at_line(line, cx);
                    }
                });
            });
        }
    };
    cx.on_action(|_: &GutterDuplicateLine, cx| line_edit(cx, false));
    cx.on_action(|_: &GutterDeleteLine, cx| line_edit(cx, true));
    cx.on_action(|_: &GutterFixProblem, cx| {
        let Some(t) = target(cx) else { return };
        let (Some(fix), revision) = (t.fix.clone(), t.revision) else { return };
        with_line(cx, move |e, _, w, cx| {
            if crate::tab_flags::refuse_read_only(w, cx) || e.read(cx).text_revision() != revision {
                return;
            }
            e.update(cx, |s, cx| {
                crate::lint_fixes::apply_fix_now(s, &fix, w, cx);
                s.focus(w, cx);
            });
        });
    });
    let (do_fold, do_unfold) = (fold(false), fold(true));
    cx.on_action(move |_: &GutterFold, cx| do_fold(cx));
    cx.on_action(move |_: &GutterUnfold, cx| do_unfold(cx));
    let here = |cx: &mut App| {
        with_target(cx, |t, editor, _, cx| {
            let at = t.at;
            editor.update(cx, |s, cx| {
                s.scroll_here(at, cx);
            });
        });
    };
    cx.on_action(move |_: &MinimapHere, cx| here(cx));
    cx.on_action(move |_: &ScrollHere, cx| here(cx));
    cx.on_action(|_: &ScrollTop, cx| jump(cx, ScrollJump::Top));
    cx.on_action(|_: &ScrollBottom, cx| jump(cx, ScrollJump::Bottom));
    cx.on_action(|_: &ScrollPageUp, cx| jump(cx, ScrollJump::PageUp));
    cx.on_action(|_: &ScrollPageDown, cx| jump(cx, ScrollJump::PageDown));
    cx.on_action(|_: &ScrollLeft, cx| jump(cx, ScrollJump::Left));
    cx.on_action(|_: &ScrollRight, cx| jump(cx, ScrollJump::Right));
}

/// 누른 줄을 지우거나(`delete`) 바로 아래에 복제한다(실행 취소 한 번). 메뉴를 연 뒤 글이 바뀌었으면 하지 않는다.
fn line_edit(cx: &mut App, delete: bool) {
    let Some(revision) = target(cx).map(|t| t.revision) else { return };
    with_line(cx, move |e, line, w, cx| {
        if crate::tab_flags::refuse_read_only(w, cx) || e.read(cx).text_revision() != revision {
            return;
        }
        e.update(cx, |s, cx| {
            if line >= s.text().lines_len() {
                return;
            }
            let r = line_range(s, line);
            let edit = if delete {
                // 끝 줄(줄바꿈 없음)이면 앞 줄의 줄바꿈까지 지운다
                if line > 0 && !s.text().slice(r.clone()).to_string().ends_with('\n') {
                    (r.start - 1..r.end, String::new())
                } else {
                    (r, String::new())
                }
            } else {
                let body = s.text().slice(r.clone()).to_string();
                if body.ends_with('\n') { (r.end..r.end, body) } else { (r.end..r.end, format!("\n{body}")) }
            };
            crate::tab_flags::guarded_edits(s, vec![edit], w, cx);
            s.focus(w, cx);
        });
    });
}

/// 그 영역의 문맥 메뉴 묶음(본체·바깥이면 `None` — 기존 편집기 메뉴).
pub(crate) fn popup_for(region: EditorRegion) -> Option<&'static str> {
    Some(match region {
        EditorRegion::Gutter { part: GutterPart::Fold, .. } => FOLD_POPUP,
        EditorRegion::Gutter { .. } => GUTTER_POPUP,
        EditorRegion::Minimap => MINIMAP_POPUP,
        EditorRegion::Scrollbar(EditorScrollbarAxis::Vertical) => VSCROLL_POPUP,
        EditorRegion::Scrollbar(EditorScrollbarAxis::Horizontal) => HSCROLL_POPUP,
        EditorRegion::Text | EditorRegion::Outside => return None,
    })
}

/// 마우스가 `panes` 중 한 편집기의 거터·미니맵·스크롤바 위면 그 영역 메뉴로 채워 `Ok`, 아니면(본체) 메뉴를 그대로 `Err`.
pub(crate) fn try_fill(
    menu: PopupMenu,
    panes: &[Entity<EditorState>],
    window: &mut Window,
    cx: &mut Context<PopupMenu>,
) -> Result<PopupMenu, PopupMenu> {
    let at = window.mouse_position();
    let hit = panes.iter().find_map(|e| {
        let region = e.read(cx).region_at(at);
        popup_for(region).map(|group| (e.downgrade(), region, group))
    });
    let Some((editor, region, group)) = hit else {
        cx.set_global(MenuTarget(None));
        return Err(menu);
    };
    let (revision, fix) = match region {
        EditorRegion::Gutter { line: Some(line), .. } => editor.upgrade().map_or((0, None), |e| {
            let markdown = crate::area::docs_state(cx).active_markdown;
            let dir = crate::editor_ops::path(cx).and_then(|p| p.parent().map(std::path::Path::to_path_buf));
            let s = e.read(cx);
            (s.text_revision(), if markdown { crate::lint_fixes::line_quick_fix(s, line, dir.as_deref()) } else { None })
        }),
        _ => (editor.upgrade().map_or(0, |e| e.read(cx).text_revision()), None),
    };
    cx.set_global(MenuTarget(Some(Target { editor, window: window.window_handle(), region, at, revision, fix })));
    Ok(lumi_shell::fill_popup_menu_in(menu, group, window, cx))
}

/// 시험용: 마지막으로 연 영역 메뉴의 영역(본체 메뉴였으면 `None`).
#[cfg(test)]
pub(crate) fn last_region(cx: &App) -> Option<EditorRegion> {
    target(cx).map(|t| t.region)
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn regions_pick_their_menus() {
        let g = |part| EditorRegion::Gutter { line: Some(0), part };
        assert_eq!(popup_for(g(GutterPart::LineNumber)), Some(GUTTER_POPUP));
        assert_eq!(popup_for(g(GutterPart::Bookmark)), Some(GUTTER_POPUP));
        assert_eq!(popup_for(g(GutterPart::Margin)), Some(GUTTER_POPUP));
        assert_eq!(popup_for(g(GutterPart::Fold)), Some(FOLD_POPUP));
        assert_eq!(popup_for(g(GutterPart::Action)), Some(GUTTER_POPUP));
        assert_eq!(popup_for(EditorRegion::Minimap), Some(MINIMAP_POPUP));
        assert_eq!(popup_for(EditorRegion::Scrollbar(EditorScrollbarAxis::Horizontal)), Some(HSCROLL_POPUP));
        assert_eq!(popup_for(EditorRegion::Text), None);
        assert_eq!(popup_for(EditorRegion::Outside), None);
    }
}
