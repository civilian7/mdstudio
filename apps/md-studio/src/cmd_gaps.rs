//! 묶음 L: 원본 `LumiMD.Shortcuts` `TMdCommand` 가운데 MDStudio 에 대응 명령이 없던 것(PORTING.md 2절).
//! 순수 규칙은 `modules/commands`(`md-studio-commands`)에 있고, 여기는 명령 등록·처리기·화면 연결만 한다.
//!
//! | 원본 | 명령 ID | 비고 |
//! |---|---|---|
//! | mdcUnpackBundle | file.unpack_bundle | 묶음 → `.md` + `이름.assets/` |
//! | mdcDelete | edit.delete | 고른 글(고른 글이 있을 때만 켜진다, 키는 편집기 Delete) |
//! | mdcProblemNext / Prev | go.problem_next / prev | Ctrl+F8 / Ctrl+Shift+F8, 끝에서 돈다 |
//! | mdcEditObject | edit.edit_object | Ctrl+Enter, 표 → HTML 표 → 목차 → 수식 → 그림 → 링크 |
//! | mdcViewPreview | view.preview_only | 탭마다(원본 보기 모드) |
//! | mdcCopyDocUri | file.copy_doc_uri | `lumimd://open?…` |
//! | mdcSendToAgent | edit.send_to_agent | 에이전트용 참조 글을 클립보드에 |
//! | mdcToggleSyntaxHl·LineNumbers·WordWrap·Folding·HeadingPath·ReadOnly | view.* | 보기 > 편집기 표시 ▸ |
//! | mdcFindFile | go.find_file | 찾기 도크 「파일 이름」 쪽 |
//! | mdcNextDocument / Prev | go.next_document / prev | Ctrl+Tab / Ctrl+Shift+Tab |
//! | mdcHelpGuide / HelpShortcuts | help.markdown_guide / help.shortcuts | 설명서 16쪽 / 단축키 부록 |
//!
//! 대응하지 않은 것(사유는 PORTING.md): mdcUserInfoSettings(사용자 정보 ▸ 메뉴와 함께 제거, 2026-11-06 사용자 결정 — 설정 「일반」 쪽은 도구 > 설정), 편집 그룹·떼어 낸 창 6개(SplitRight·SplitDown·MoveToOtherGroup·JoinGroups·MoveToNewWindow·MoveToMainWindow).

use std::collections::HashSet;
use std::path::Path;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::EditorState;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_commands as cmds;
use serde::{Deserialize, Serialize};

use crate::area::AreaHandle;
use crate::prefs::Prefs;
use crate::tab::MdTab;
use crate::tab_flags::{TabFlags, flags};

const DISPLAY_MENU: &str = "view/display";
const GO_MENU: &str = "go";

gpui_kit::actions!(
    md_cmd_gaps,
    [
        UnpackBundle,
        CopyDocUri,
        DeleteSelection,
        EditObject,
        SendToAgent,
        ProblemNext,
        ProblemPrev,
        NextDocument,
        PrevDocument,
        FindFile,
        PreviewOnly,
        ToggleSyntax,
        ToggleLineNumbers,
        ToggleWordWrap,
        ToggleFolding,
        ToggleHeadingPath,
        ToggleReadOnly,
        ToggleMinimap,
        MarkdownGuide,
        ShortcutsPage,
    ]
);

/// `[display]` 보기 > 편집기 표시 켜기·끄기(원본 `view.*` 설정과 같은 값). 줄 번호·접기는 `[editor]`, 줄 바꿈은 `[view]`.
/// 실시간 미리보기의 하위 키(`live_preview_hide`·`live_preview_reveal`·`live_preview_blocks`)는 2026-11-08 없앴다 — 원본처럼
/// `[editor] live_preview` 하나가 표기 감추기(닿은 표기만 원문)·표·수식·그림·제목 그리기를 함께 켠다. 옛 설정 파일의 그 키는 읽지 않는다.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct DisplayPrefs {
    /// 구문 강조(끄면 마크다운 색 없이 글만).
    pub syntax_highlight: bool,
    /// 상태 표시줄에 캐럿 줄의 제목 경로.
    pub heading_path: bool,
    /// 미니맵(원본 「소스 편집기 › 미니맵」, 포크 `minimap.rs`, 기본 끔).
    pub minimap: bool,
}

impl Default for DisplayPrefs {
    fn default() -> Self {
        Self { syntax_highlight: true, heading_path: true, minimap: false }
    }
}

pub(crate) fn display(cx: &App) -> DisplayPrefs {
    lumi_shell::app_prefs::<Prefs>(cx).map(|p| p.display.clone()).unwrap_or_default()
}

/// 새 편집기의 강조 언어(구문 강조를 끄면 강조 없는 이름).
pub(crate) fn editor_language(cx: &App) -> &'static str {
    if display(cx).syntax_highlight { "markdown" } else { "text" }
}

/// 새 편집기에 만든 뒤 거는 표시(`tab.rs make_editor`).
pub(crate) fn setup_editor(editor: &Entity<EditorState>, cx: &mut App) {
    // 열 블록 선택 모드(세션 동안, manage/selection_cmds.rs)
    crate::manage::selection_cmds::setup_editor(editor, cx);
    // 거터·미니맵·스크롤바 문맥 메뉴는 앱이 맡는다 — 거기서 오른쪽 누르기는 캐럿을 옮기지 않는다(src/editor_region_menu.rs)
    editor.update(cx, |e, _| e.set_region_context_menus(true));
    // 미니맵 오른쪽 위 닫기 단추(포크 minimap_close.rs, 미니맵이 보일 때만 그린다) = 보기 > 미니맵 끄기와 같은 길
    editor.update(cx, |e, cx| {
        e.set_minimap_close_handler(
            Some(std::rc::Rc::new(|_: &mut Window, cx: &mut App| {
                if display(cx).minimap {
                    let _ = lumi_shell::dispatch(cx, "view.minimap");
                }
            })),
            Some(std::rc::Rc::new(|window: &mut Window, cx: &mut App| {
                gpui_kit::component::tooltip::Tooltip::new(t!("cmds-minimap_close")).build(window, cx)
            })),
            cx,
        )
    });
    if display(cx).minimap {
        editor.update(cx, |e, cx| e.set_minimap(true, cx));
    }
}

/// 지금 탭을 읽기 전용으로(보기 > 읽기 전용과 같은 표시 — 업데이트 내역 탭).
pub(crate) fn make_active_read_only(cx: &mut App) {
    let Some(tab) = active_tab(cx) else { return };
    flags(cx).read_only.insert(tab.entity_id());
    for e in panes(&tab, cx) {
        e.update(cx, |e, cx| e.set_readonly(true, cx));
    }
    lumi_shell::refresh_menus(cx);
}

/// 탭을 미리보기만 보이게(또는 되돌리게) 한다 — 「문서를 미리보기로 열기」(원본 `startInPreview`)가 연 탭에 건다.
pub(crate) fn set_preview_only(tab: EntityId, on: bool, cx: &mut App) {
    let f = flags(cx);
    if on {
        f.preview_only.insert(tab);
    } else {
        f.preview_only.remove(&tab);
    }
    // 실시간 미리보기는 편집기만 보기일 때만 — 보기 형태가 바뀌었으니 다시 판정(그리는 중 빌림을 피해 미룬다)
    cx.defer(crate::live_preview::refresh_all_for_mode);
}

/// 이 탭이 미리보기만 보이는가(`tab.rs` 그리기).
pub(crate) fn preview_only(tab: EntityId, cx: &App) -> bool {
    cx.try_global::<TabFlags>().is_some_and(|f| f.preview_only.contains(&tab))
}

pub(crate) fn active_tab(cx: &App) -> Option<Entity<MdTab>> {
    AreaHandle::get(cx)?.read(cx).active_tab()
}

fn has_doc(cx: &App) -> bool {
    crate::area::has_docs(cx)
}

pub(crate) fn notify(n: Notification, cx: &mut App) {
    crate::with_window(cx, move |window, cx| window.push_notification(n, cx));
}

/// 탭의 편집기 모두(주 칸 + 나눈 칸).
fn panes(tab: &Entity<MdTab>, cx: &App) -> Vec<Entity<EditorState>> {
    let t = tab.read(cx);
    let mut v = vec![t.primary_editor().clone()];
    if t.editor() != t.primary_editor() {
        v.push(t.editor().clone());
    }
    v
}

fn all_panes(cx: &App) -> Vec<(Entity<MdTab>, Entity<EditorState>)> {
    let Some(area) = AreaHandle::get(cx) else { return Vec::new() };
    area.read(cx).tabs().iter().flat_map(|t| panes(t, cx).into_iter().map(move |e| (t.clone(), e))).collect()
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 판정은 전역 사본만 읽는다(탭 영역·탭을 갱신하는 도중에 메뉴를 만들면 읽다 패닉 — UI 시험 reentry)
    use crate::area::docs_state;
    let has_path = |cx: &App| docs_state(cx).active_path;
    let is_bundle = |cx: &App| docs_state(cx).active_bundle;
    let many = |cx: &App| docs_state(cx).count > 1;
    reg.register(ActionSpec::new("file.unpack_bundle", UnpackBundle).icon(Lucide::PackageOpen).menu(menus::FILE, 335).enabled_when(is_bundle))?;
    reg.register(ActionSpec::new("file.copy_doc_uri", CopyDocUri).icon(Lucide::Globe).menu(menus::FILE, 336).enabled_when(has_path))?;
    reg.register(ActionSpec::new("edit.delete", DeleteSelection).icon(Lucide::Delete).menu(menus::EDIT, 45).enabled_when(crate::menu_ctx::write_selection))?;
    reg.register(ActionSpec::new("edit.edit_object", EditObject).icon(Lucide::Pen).key("secondary-enter").enabled_when(crate::menu_ctx::write))?;
    reg.register(ActionSpec::new("edit.send_to_agent", SendToAgent).icon(Lucide::Sparkles).menu(menus::EDIT, 530).enabled_when(has_doc))?;
    reg.register(ActionSpec::new("go.problem_next", ProblemNext).icon(Lucide::ChevronsDown).key("secondary-f8").menu(GO_MENU, 300).enabled_when(crate::menu_ctx::source))?;
    reg.register(ActionSpec::new("go.problem_prev", ProblemPrev).icon(Lucide::ChevronsUp).key("secondary-shift-f8").menu(GO_MENU, 310).enabled_when(crate::menu_ctx::source))?;
    reg.register(ActionSpec::new("go.next_document", NextDocument).key("ctrl-tab").menu(GO_MENU, 400).enabled_when(many))?;
    reg.register(ActionSpec::new("go.prev_document", PrevDocument).key("ctrl-shift-tab").menu(GO_MENU, 410).enabled_when(many))?;
    reg.register(ActionSpec::new("go.find_file", FindFile).icon(Lucide::FileSearch).key("secondary-shift-o"))?;
    reg.add_menu(DISPLAY_MENU, 160)?;
    let tab_flag = |pick: fn(&TabFlags) -> &HashSet<EntityId>| {
        move |cx: &App| docs_state(cx).active.is_some_and(|t| cx.try_global::<TabFlags>().is_some_and(|f| pick(f).contains(&t)))
    };
    let pref = |pick: fn(&Prefs) -> bool| move |cx: &App| lumi_shell::app_prefs::<Prefs>(cx).is_some_and(pick);
    reg.register(ActionSpec::new("view.preview_only", PreviewOnly).icon(Lucide::Eye).menu(DISPLAY_MENU, 10).enabled_when(has_doc).checked(tab_flag(|f| &f.preview_only)))?;
    reg.register(ActionSpec::new("view.syntax_highlight", ToggleSyntax).menu(DISPLAY_MENU, 100).checked(pref(|p| p.display.syntax_highlight)))?;
    reg.register(ActionSpec::new("view.line_numbers", ToggleLineNumbers).menu(DISPLAY_MENU, 110).checked(pref(|p| p.editor.line_numbers)))?;
    reg.register(ActionSpec::new("view.word_wrap", ToggleWordWrap).menu(DISPLAY_MENU, 120).checked(pref(|p| p.view.soft_wrap)))?;
    reg.register(ActionSpec::new("view.folding", ToggleFolding).menu(DISPLAY_MENU, 130).checked(pref(|p| p.editor.folding)))?;
    reg.register(ActionSpec::new("view.heading_path", ToggleHeadingPath).menu(DISPLAY_MENU, 140).checked(pref(|p| p.display.heading_path)))?;
    reg.register(
        ActionSpec::new("view.read_only", ToggleReadOnly).icon(Lucide::Lock).menu(DISPLAY_MENU, 200).enabled_when(has_doc).checked(tab_flag(|f| &f.read_only)),
    )?;
    reg.register(ActionSpec::new("view.minimap", ToggleMinimap).menu(DISPLAY_MENU, 150).checked(pref(|p| p.display.minimap)))?;
    reg.register(ActionSpec::new("help.markdown_guide", MarkdownGuide).icon(Lucide::BookOpen).menu(menus::HELP, 110))?;
    reg.register(ActionSpec::new("help.shortcuts", ShortcutsPage).icon(Lucide::Keyboard).menu(menus::HELP, 120))?;
    Ok(())
}

fn toggle_pref(cx: &mut App, f: impl FnMut(&mut Prefs) + 'static) {
    lumi_shell::update_app_prefs::<Prefs>(cx, f);
    lumi_shell::refresh_menus(cx);
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &UnpackBundle, cx| unpack_bundle(cx));
    cx.on_action(|_: &CopyDocUri, cx| copy_doc_uri(cx));
    cx.on_action(|_: &DeleteSelection, cx| delete_selection(cx));
    cx.on_action(|_: &EditObject, cx| edit_object(cx));
    cx.on_action(|_: &SendToAgent, cx| send_to_agent(cx));
    cx.on_action(|_: &ProblemNext, cx| problem_step(true, cx));
    cx.on_action(|_: &ProblemPrev, cx| problem_step(false, cx));
    cx.on_action(|_: &NextDocument, cx| cycle_document(true, cx));
    cx.on_action(|_: &PrevDocument, cx| cycle_document(false, cx));
    cx.on_action(|_: &FindFile, cx| crate::find_panel::open_file_names(cx));
    cx.on_action(|_: &PreviewOnly, cx| {
        use crate::view_mode::{ViewMode, current, set};
        if current(cx) == ViewMode::Preview {
            let split = lumi_shell::app_prefs::<Prefs>(cx).is_some_and(|p| p.view.preview);
            set(if split { ViewMode::Split } else { ViewMode::Editor }, cx);
        } else {
            set(ViewMode::Preview, cx);
        }
    });
    cx.on_action(|_: &ToggleSyntax, cx| {
        toggle_pref(cx, |p| p.display.syntax_highlight = !p.display.syntax_highlight);
        let lang = editor_language(cx);
        let on = display(cx).syntax_highlight;
        for (tab, e) in all_panes(cx) {
            // 코드 탭은 제 언어로(예전: 모든 탭을 `markdown` 으로 바꿔 코드 탭이 마크다운으로 칠해졌다 — 2026-11-12)
            let kind = tab.read(cx).kind();
            let lang = if kind.is_markdown() { lang } else if on { kind.language() } else { "text" };
            e.update(cx, |e, cx| e.set_highlighter(lang, cx));
        }
        // 구문 강조를 끄면 사용자 색도(원본 SyntaxHighlight 하나가 둘을 가른다)
        crate::source_colors::refresh_all(cx);
        crate::fence_colors::refresh_all(cx);
    });
    cx.on_action(|_: &ToggleLineNumbers, cx| {
        toggle_pref(cx, |p| p.editor.line_numbers = !p.editor.line_numbers);
        crate::manage::editor_prefs::apply_all(cx);
    });
    cx.on_action(|_: &ToggleFolding, cx| {
        toggle_pref(cx, |p| p.editor.folding = !p.editor.folding);
        crate::manage::editor_prefs::apply_all(cx);
    });
    cx.on_action(|_: &ToggleWordWrap, cx| {
        toggle_pref(cx, |p| p.view.soft_wrap = !p.view.soft_wrap);
        let wrap = lumi_shell::app_prefs::<Prefs>(cx).is_none_or(|p| p.view.soft_wrap);
        let panes = all_panes(cx);
        crate::with_window(cx, move |window, cx| {
            for (_, e) in panes {
                // 한 줄이 아주 긴 문서는 켠 채로 둔다(열 때와 같은 규칙, `tab::wrap_on_toggle`)
                e.update(cx, |e, cx| {
                    let wrap = crate::tab::wrap_on_toggle(wrap, e.text());
                    e.set_soft_wrap(wrap, window, cx)
                });
            }
        });
    });
    cx.on_action(|_: &ToggleHeadingPath, cx| {
        toggle_pref(cx, |p| p.display.heading_path = !p.display.heading_path);
        cx.refresh_windows();
    });
    cx.on_action(|_: &ToggleReadOnly, cx| {
        let Some(tab) = active_tab(cx) else { return };
        let id = tab.entity_id();
        let f = flags(cx);
        let on = !f.read_only.remove(&id);
        if on {
            f.read_only.insert(id);
        }
        for e in panes(&tab, cx) {
            e.update(cx, |e, cx| e.set_readonly(on, cx));
        }
        if on {
            notify(Notification::info(t!("cmds-read_only")), cx);
        }
        lumi_shell::refresh_menus(cx);
    });
    cx.on_action(|_: &ToggleMinimap, cx| {
        toggle_pref(cx, |p| p.display.minimap = !p.display.minimap);
        let on = display(cx).minimap;
        for (_, e) in all_panes(cx) {
            e.update(cx, |e, cx| e.set_minimap(on, cx));
        }
    });
    cx.on_action(|_: &MarkdownGuide, cx| {
        let page = crate::ext::help::page_of_link("52-markdown.md").unwrap_or(0);
        crate::with_window(cx, move |window, cx| crate::ext::help::open(page, window, cx));
    });
    cx.on_action(|_: &ShortcutsPage, cx| {
        // 단축키 부록은 쪽 목록 맨 끝(설명서 쪽들 다음)
        let page = crate::ext::help::pages().len();
        crate::with_window(cx, move |window, cx| crate::ext::help::open(page, window, cx));
    });
}

// ───────────────────────── 편집 ─────────────────────────

fn delete_selection(cx: &mut App) {
    let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
    if !editor.read(cx).is_editable() {
        return;
    }
    let text = editor.read(cx).value().to_string();
    let sel = editor.read(cx).selected_range();
    let Some(range) = cmds::delete::delete_range(&text, sel) else { return };
    crate::with_window(cx, move |window, cx| {
        crate::editor_ops::replace_range(range, "", None, window, cx);
    });
}

fn edit_object(cx: &mut App) {
    let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
    let text = editor.read(cx).value().to_string();
    let caret = editor.read(cx).selected_range().start;
    use cmds::object::ObjectAt;
    // ★아무것도 아니면 원본처럼 링크 창(새 링크 넣기)으로 간다
    let id = match cmds::object::object_at(&text, caret) {
        // HTML 표도 같은 창 명령(table.edit 이 캐럿의 `<table>` 을 먼저 본다)
        Some(ObjectAt::Table | ObjectAt::HtmlTable) => "table.edit",
        // 수식 편집 창은 없앴다(2026-11-12) — 수식 위에서는 아무 일도 하지 않는다
        Some(ObjectAt::Math) => return,
        Some(ObjectAt::Image) => "insert.image",
        Some(ObjectAt::Link) | None => "insert.link",
    };
    if let Err(e) = lumi_shell::dispatch(cx, id) {
        log::warn!("개체 편집 명령 {id}: {e}");
    }
}

fn send_to_agent(cx: &mut App) {
    let Some(tab) = active_tab(cx) else { return };
    let t = tab.read(cx);
    let path = t.path().map_or_else(|| t!("cmds-agent-new_doc"), |p| p.display().to_string());
    let mut header = t!("cmds-agent-doc", name = t.title(), id = tab.entity_id().as_u64(), path = path);
    if t.is_dirty() {
        header.push_str(&t!("cmds-agent-dirty"));
    }
    let editor = t.editor().read(cx);
    let text = editor.value().to_string();
    let sel = editor.selected_range();
    let (where_line, selected) = if sel.is_empty() {
        let (line, _) = cmds::agent::selection_lines(&text, sel.start..sel.start);
        (t!("cmds-agent-caret", line = line), None)
    } else {
        let (first, last) = cmds::agent::selection_lines(&text, sel.clone());
        (t!("cmds-agent-lines", first = first, last = last), text.get(sel).map(str::to_string))
    };
    let out = cmds::agent::reference(&header, &where_line, &t!("cmds-agent-hint"), selected.as_deref());
    cx.write_to_clipboard(ClipboardItem::new_string(out));
    notify(Notification::info(t!("cmds-agent-copied")), cx);
}

// ───────────────────────── 이동 ─────────────────────────

fn problem_step(forward: bool, cx: &mut App) {
    // 편집기 린트 진단이 있으면 그 자리로 가며 진단 카드(SQLStudio F8 과 같은 길), 없으면 줄 단위로 찾는다
    if crate::problems_panel::step_diagnostic(forward, cx) {
        return;
    }
    let Some(editor) = crate::editor_ops::active_editor(cx) else { return };
    let text = editor.read(cx).value().to_string();
    let caret = editor.read(cx).selected_range().start.min(text.len());
    let caret_line = text[..caret].bytes().filter(|&b| b == b'\n').count();
    let lines = cmds::problems::problem_lines(&text);
    match cmds::problems::next_line(&lines, caret_line, forward) {
        Some(line) => {
            let Some(area) = AreaHandle::get(cx) else { return };
            crate::with_window(cx, move |window, cx| area.update(cx, |a, cx| a.jump_to_line(line, window, cx)));
        }
        // ★없으면 말한다 — 조용하면 키가 안 먹은 줄 안다
        None => notify(Notification::info(t!("cmds-no_problems")), cx),
    }
}

fn cycle_document(forward: bool, cx: &mut App) {
    let Some(area) = AreaHandle::get(cx) else { return };
    let (ix, n) = (area.read(cx).selected_index(), area.read(cx).tabs().len());
    let Some(next) = cmds::tabs::cycle(ix, n, forward) else { return };
    crate::with_window(cx, move |window, cx| area.update(cx, |a, cx| a.select(next, window, cx)));
}

// ───────────────────────── 파일 ─────────────────────────

fn known_folders(cx: &App) -> Vec<String> {
    lumi_shell::app_prefs::<Prefs>(cx).map(|p| p.files.roots.clone()).unwrap_or_default()
}

fn copy_doc_uri(cx: &mut App) {
    let Some(path) = active_tab(cx).and_then(|t| t.read(cx).path().map(Path::to_path_buf)) else {
        notify(Notification::info(t!("cmds-uri_needs_file")), cx);
        return;
    };
    let path = std::path::absolute(&path).unwrap_or(path);
    let uri = cmds::uri::build_open_uri(&path.display().to_string(), &known_folders(cx), 0);
    cx.write_to_clipboard(ClipboardItem::new_string(uri.clone()));
    notify(Notification::info(t!("cmds-uri_copied", uri = uri)), cx);
}

fn unpack_bundle(cx: &mut App) {
    let Some(tab) = active_tab(cx) else { return };
    let Some(origin) = tab.read(cx).files.bundle.as_ref().map(|b| (b.bundle.clone(), b.layout.root.clone())) else {
        notify(Notification::warning(t!("cmds-unpack-not_bundle")), cx);
        return;
    };
    let (bundle, root) = origin;
    let text = tab.read(cx).text_lf(cx);
    let dir = bundle.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = bundle.file_stem().map_or_else(|| "document".to_string(), |s| s.to_string_lossy().into_owned());
    let rx = cx.prompt_for_new_path(&dir, Some(&format!("{stem}.md")));
    let opts = lumi_shell::app_prefs::<Prefs>(cx).map(|p| p.document.options()).unwrap_or_default();
    cx.spawn(async move |cx| {
        let Some(dest) = rx.await.ok().and_then(Result::ok).flatten() else { return };
        let _ = cx.update(|cx| {
            // 열려 있는 파일을 밖에서 덮으면 그 탭의 편집과 갈린다
            let open = AreaHandle::get(cx).is_some_and(|a| {
                a.read(cx).tabs().iter().any(|t| t.read(cx).path().is_some_and(|p| same_path(p, &dest)))
            });
            if open {
                notify(Notification::warning(t!("cmds-unpack-open_target", path = dest.display().to_string())), cx);
                return;
            }
            let u = cmds::unbundle::unbundle(&text, &root, &dest);
            let mut doc = md_studio_document::Document::new();
            doc.set_text(u.text.clone());
            match doc.save_as(&dest, &opts) {
                Ok(()) => {
                    notify(Notification::success(t!("cmds-unpack-done", path = dest.display().to_string(), count = u.copied)), cx);
                    if !u.failed.is_empty() {
                        for (p, e) in &u.failed {
                            log::warn!("묶음 그림 복사 실패: {} ({e})", p.display());
                        }
                        notify(Notification::warning(t!("cmds-unpack-skipped", count = u.failed.len())), cx);
                    }
                }
                Err(e) => notify(Notification::error(t!("cmds-unpack-failed", message = e.to_string())), cx),
            }
        });
    })
    .detach();
}

fn same_path(a: &Path, b: &Path) -> bool {
    let n = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).display().to_string().to_lowercase();
    n(a) == n(b)
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn display_defaults_and_partial_toml() {
        let d: DisplayPrefs = toml_edit::de::from_str("heading_path = false\n").unwrap();
        assert_eq!(d, DisplayPrefs { heading_path: false, ..Default::default() });
        // 없앤 Git 표시 키(변경 줄·블레임, 2026-11-13)가 남은 옛 파일도 읽고, 그 값은 버린다
        let git: DisplayPrefs = toml_edit::de::from_str("git_changes = false\ngit_blame = true\nblame_inline = true\n").unwrap();
        assert_eq!(git, DisplayPrefs::default());
        // 없앤 실시간 미리보기 하위 키(2026-11-08)가 남은 옛 파일도 읽고, 그 값은 버린다(원본처럼 `[editor] live_preview` 하나)
        let old: DisplayPrefs = toml_edit::de::from_str(
            "minimap = true\nlive_preview_hide = false\nlive_preview_reveal = \"line\"\nlive_preview_blocks = false\n",
        )
        .unwrap();
        assert_eq!(old, DisplayPrefs { minimap: true, ..Default::default() });
    }

    /// 묶음 L 문구: 두 언어에 같은 키가 있고, 내가 단 메뉴 항목의 접근 키가 같은 메뉴의 다른 항목과 겹치지 않는다.
    #[test]
    fn catalog_keys_match_and_access_keys_are_unique() {
        let ko = include_str!("../resources/i18n/ko/cmds.ftl");
        let en = include_str!("../resources/i18n/en/cmds.ftl");
        let keys = |s: &str| s.lines().filter_map(|l| l.split_once(" = ").map(|(k, _)| k.trim().to_string())).filter(|k| !k.starts_with('#')).collect::<std::collections::BTreeSet<_>>();
        assert_eq!(keys(ko), keys(en));
        crate::load_catalogs().unwrap();
        let reg = crate::build_registry().unwrap();
        let tr = lumi_i18n::global();
        let my_ids: Vec<String> = reg.specs().iter().filter(|s| tr.has(&format!("{}.key", s.title_key())) && ko.contains(&format!("{}-key", s.title_key().replace('.', "-")))).map(|s| s.id().to_string()).collect();
        assert!(my_ids.len() >= 19, "{my_ids:?}");
        let mut problems = Vec::new();
        for spec in reg.specs().iter().filter(|s| my_ids.contains(&s.id().to_string())) {
            let Some(mine) = ActionRegistry::access_key(&spec.title_key(), tr) else { continue };
            for p in spec.menu_placements() {
                for other in reg.specs().iter().filter(|o| o.id() != spec.id() && o.menu_placements().any(|q| q.path == p.path)) {
                    if ActionRegistry::access_key(&other.title_key(), tr) == Some(mine) {
                        problems.push(format!("{} / {} ({}, {mine})", spec.id(), other.id(), p.path));
                    }
                }
            }
        }
        assert!(problems.is_empty(), "접근 키 겹침: {problems:?}");
    }
}
