//! 원본 LumiMD 와 견주는 시험(독립 감사 2026-11-04):
//!
//! - 원본 명령 표(`LumiMD.Shortcuts.pas` `TMdCommand` 144개)가 모두 레지스트리 명령으로 있다.
//! - 원본 기본 단축키(`MD_SHORTCUTS`, 앱이 처리하는 `Dispatch: True` 줄)가 같은 명령에 걸려 있다. 다른 것은 까닭과 함께 아래 표에.
//! - 원본 문맥 메뉴(`BuildEditorPopup`·`BuildViewerPopup`·`AddGroupTabMenu`)가 같은 명령을 같은 차례로 낸다.
//! - 원본 자동 완성의 「코드 조각」 갈래(`completeSnippets`: 서식 `snippets`)가 Ctrl+Space 목록에 나온다(상용구 준말 갈래는 2026-11-06 제거).

use super::*;

/// (원본 TMdCommand, MDStudio 명령 ID). 원본 줄 = `LumiMD.Shortcuts.pas` 23~306줄 열거.
pub(super) const COMMANDS: &[(&str, &str)] = &[
    ("mdcNewDocument", "file.new"),
    ("mdcNewFromTemplate", "file.new_from_template"),
    ("mdcInsertSnippet", "edit.insert_snippet_file"),
    ("mdcInsertImage", "insert.image"),
    ("mdcInsertSymbol", "insert.symbol"),
    ("mdcExtractToNote", "edit.extract_note"),
    ("mdcScripts", "tools.scripts"),
    ("mdcManageTemplates", "file.manage_templates"),
    ("mdcOpenDocument", "file.open"),
    ("mdcOpenUrl", "file.open_url"),
    ("mdcCloseDocument", "file.close"),
    ("mdcCloseOtherDocuments", "tabs.close_others"),
    ("mdcCloseAllDocuments", "tabs.close_all"),
    ("mdcSave", "file.save"),
    ("mdcSaveAs", "file.save_as"),
    ("mdcSaveAll", "file.save_all"),
    ("mdcUnpackBundle", "file.unpack_bundle"),
    ("mdcExportPdf", "file.export_pdf"),
    ("mdcExportHtml", "file.export_html"),
    ("mdcExportHwp", "file.export_hwpx"),
    ("mdcExportPandoc", "file.export_pandoc"),
    ("mdcShareCopy", "file.export"),
    ("mdcSettings", "app.settings"),
    ("mdcExit", "app.quit"),
    ("mdcUndo", "edit.undo"),
    ("mdcRedo", "edit.redo"),
    ("mdcCut", "edit.cut"),
    ("mdcCopy", "edit.copy"),
    ("mdcPaste", "edit.paste"),
    ("mdcPasteAsCode", "edit.paste_as_code"),
    ("mdcAlignBoxTable", "table.align_box"),
    ("mdcAlignBoxTree", "tools.box_tree"),
    ("mdcBoxDrawMode", "tools.box_draw"),
    ("mdcAutoFix", "tools.autofix"),
    ("mdcNumberHeadings", "tools.number_headings"),
    ("mdcHeadingPrev", "go.heading_prev"),
    ("mdcHeadingNext", "go.heading_next"),
    ("mdcDelete", "edit.delete"),
    ("mdcSelectAll", "edit.select_all"),
    ("mdcFind", "edit.find"),
    ("mdcFindNext", "edit.find_next"),
    ("mdcFindPrev", "edit.find_previous"),
    ("mdcReplace", "edit.replace"),
    ("mdcGotoLine", "go.line"),
    ("mdcGoToLastEdit", "go.last_edit"),
    ("mdcProblemNext", "go.problem_next"),
    ("mdcProblemPrev", "go.problem_prev"),
    ("mdcBookmarkToggle", "go.bookmark_toggle"),
    ("mdcBookmarkNext", "go.bookmark_next"),
    ("mdcBookmarkPrev", "go.bookmark_prev"),
    ("mdcBookmarkClear", "go.bookmark_clear"),
    ("mdcFormatBold", "format.bold"),
    ("mdcFormatItalic", "format.italic"),
    ("mdcFormatStrike", "format.strike"),
    ("mdcFormatParagraph", "format.paragraph"),
    ("mdcFormatH1", "format.h1"),
    ("mdcFormatH2", "format.h2"),
    ("mdcFormatH3", "format.h3"),
    ("mdcFormatH4", "format.h4"),
    ("mdcFormatH5", "format.h5"),
    ("mdcFormatH6", "format.h6"),
    ("mdcFormatBulletList", "format.bullet"),
    ("mdcFormatOrderedList", "format.ordered"),
    ("mdcFormatTaskList", "format.task"),
    ("mdcFormatLink", "format.link"),
    ("mdcFormatCode", "format.code"),
    ("mdcFormatCodeBlock", "format.code_block"),
    ("mdcFormatQuote", "format.quote"),
    ("mdcFormatHorizontalRule", "format.rule"),
    ("mdcTableInsert", "insert.table"),
    ("mdcTableEdit", "table.edit"),
    ("mdcTableFormat", "table.fit"),
    ("mdcTableCompact", "table.compact"),
    ("mdcTableCopyTsv", "table.copy_tsv"),
    ("mdcPrettyPrint", "edit.code_format"),
    ("mdcMinifyCode", "edit.code_minify"),
    ("mdcEditObject", "edit.edit_object"),
    ("mdcViewSource", "view.preview"),
    ("mdcViewPreview", "view.preview_only"),
    ("mdcViewSplit", "view.preview"),
    ("mdcToggleSidebar", "view.toggle_explorer"),
    ("mdcToggleOutline", "view.toggle_outline"),
    ("mdcToggleAiChat", "view.toggle_ai_chat"),
    ("mdcCopyDocUri", "file.copy_doc_uri"),
    ("mdcSendToAgent", "edit.send_to_agent"),
    ("mdcToggleFindPanel", "view.toggle_find"),
    // mdcSaveWorkspace·mdcSwitchWorkspace·mdcManageWorkspaces: 이름 붙인 작업 영역 제거됨(2026-11-06, 사용자 결정 — 세션 복원만 남김)
    ("mdcCommandPalette", "app.command_palette"),
    ("mdcGotoDocument", "go.document"),
    ("mdcToggleStatusBar", "view.statusbar"),
    ("mdcToggleSyntaxHl", "view.syntax_highlight"),
    ("mdcToggleLineNumbers", "view.line_numbers"),
    ("mdcToggleHeadingPath", "view.heading_path"),
    // 실시간 미리보기: 2026-11-06 제거했다가 2026-11-08 되살림(편집기만 보기에서만, 상태 표시줄 칸)
    ("mdcToggleLivePreview", "view.live_preview"),
    ("mdcToggleWordWrap", "view.word_wrap"),
    ("mdcToggleReadOnly", "view.read_only"),
    ("mdcExplorerReload", "explorer.refresh"),
    ("mdcFindInFiles", "edit.find_in_files"),
    ("mdcFindFile", "go.find_file"),
    ("mdcToggleFolding", "view.folding"),
    ("mdcFoldCurrent", "view.fold_current"),
    ("mdcUnfoldCurrent", "view.unfold_current"),
    ("mdcFoldAll", "view.fold_all"),
    ("mdcUnfoldAll", "view.unfold_all"),
    ("mdcZoomIn", "view.zoom_in"),
    ("mdcZoomOut", "view.zoom_out"),
    ("mdcZoomReset", "view.zoom_reset"),
    ("mdcDocumentStats", "tools.doc_info"),
    ("mdcNextDocument", "go.next_document"),
    ("mdcPrevDocument", "go.prev_document"),
    ("mdcSplitRight", "window.split_right"),
    ("mdcSplitDown", "window.split_down"),
    ("mdcMoveToOtherGroup", "window.move_to_other_group"),
    ("mdcJoinGroups", "window.join_groups"),
    ("mdcMoveToNewWindow", "window.move_to_new_window"),
    ("mdcMoveToMainWindow", "window.move_to_main_window"),
    ("mdcSplitEditorTopBottom", "view.split_down"),
    ("mdcSplitEditorLeftRight", "view.split_right"),
    ("mdcUnsplitEditor", "view.unsplit"),
    ("mdcHelpContents", "help.manual"),
    ("mdcHelpGuide", "help.markdown_guide"),
    ("mdcHelpShortcuts", "help.shortcuts"),
    ("mdcCheckUpdate", "help.check_update"),
    ("mdcAbout", "app.about"),
];

/// 원본 기본 단축키(`MD_SHORTCUTS`, `Dispatch: True`) → MDStudio 명령에 같은 키(Windows 기준: `secondary` = Ctrl).
/// (원본 줄, 원본 명령, 키)
const KEYS: &[(u32, &str, &str)] = &[
    (347, "mdcNewDocument", "ctrl-n"),
    (349, "mdcNewFromTemplate", "ctrl-shift-n"),
    (355, "mdcInsertSnippet", "ctrl-shift-a"),
    (361, "mdcInsertImage", "ctrl-shift-g"),
    (364, "mdcFindInFiles", "ctrl-shift-f"),
    (367, "mdcFindFile", "ctrl-shift-o"),
    (375, "mdcInsertSymbol", "ctrl-."),
    (376, "mdcOpenDocument", "ctrl-o"),
    (377, "mdcGotoDocument", "ctrl-t"),
    (378, "mdcCommandPalette", "ctrl-k"), // 원본 Ctrl+Shift+P → 사용자 결정(2026-11-06)으로 Ctrl+K
    (379, "mdcOpenUrl", "ctrl-alt-u"),
    (380, "mdcCloseDocument", "ctrl-w"),
    (382, "mdcCloseAllDocuments", "ctrl-shift-w"),
    (383, "mdcSave", "ctrl-s"),
    (384, "mdcSaveAs", "ctrl-shift-s"),
    (387, "mdcShareCopy", "ctrl-e"),
    (392, "mdcNextDocument", "ctrl-tab"),
    (393, "mdcPrevDocument", "ctrl-shift-tab"),
    (394, "mdcToggleSidebar", "ctrl-shift-e"),
    (395, "mdcToggleOutline", "f8"),
    (408, "mdcZoomIn", "ctrl-="),
    (409, "mdcZoomOut", "ctrl--"),
    (412, "mdcZoomReset", "ctrl-0"),
    (418, "mdcSplitEditorTopBottom", "ctrl-shift-\\"),
    (421, "mdcToggleAiChat", "ctrl-alt-i"),
    (422, "mdcSplitEditorLeftRight", "ctrl-alt-\\"),
    (427, "mdcFind", "ctrl-f"),
    (428, "mdcFindNext", "f3"),
    (429, "mdcFindPrev", "shift-f3"),
    (430, "mdcReplace", "ctrl-h"),
    (431, "mdcGotoLine", "ctrl-g"),
    (436, "mdcGoToLastEdit", "ctrl-shift-q"),
    (442, "mdcProblemNext", "ctrl-f8"),
    (443, "mdcProblemPrev", "ctrl-shift-f8"),
    (455, "mdcBookmarkToggle", "ctrl-f2"),
    (456, "mdcBookmarkNext", "f2"),
    (457, "mdcBookmarkPrev", "shift-f2"),
    (469, "mdcPasteAsCode", "ctrl-shift-v"),
    (477, "mdcAlignBoxTable", "ctrl-shift-b"),
    (481, "mdcBoxDrawMode", "ctrl-alt-l"),
    (491, "mdcHeadingPrev", "alt-pageup"),
    (492, "mdcHeadingNext", "alt-pagedown"),
    (514, "mdcHelpContents", "f1"),
    (523, "mdcSettings", "ctrl-,"),
    (528, "mdcFormatParagraph", "alt-0"),
    (529, "mdcFormatH1", "alt-1"),
    (530, "mdcFormatH2", "alt-2"),
    (531, "mdcFormatH3", "alt-3"),
    (532, "mdcFormatH4", "alt-4"),
    (533, "mdcFormatH5", "alt-5"),
    (534, "mdcFormatH6", "alt-6"),
    (540, "mdcFormatBulletList", "alt-7"),
    (541, "mdcFormatOrderedList", "alt-8"),
    (542, "mdcFormatTaskList", "alt-9"),
    (543, "mdcFormatCodeBlock", "alt-k"),
    (546, "mdcFormatBold", "ctrl-b"),
    (547, "mdcFormatItalic", "ctrl-i"),
    (553, "mdcFormatLink", "alt-l"),
    (554, "mdcFormatStrike", "alt-d"),
    (555, "mdcFormatCode", "alt-c"),
    (556, "mdcFormatQuote", "alt-q"),
    (560, "mdcFormatHorizontalRule", "alt-r"),
    (568, "mdcTableInsert", "ctrl-alt-t"),
    (569, "mdcTableEdit", "ctrl-shift-t"),
    (576, "mdcEditObject", "ctrl-enter"),
    (580, "mdcAutoFix", "f7"),
];

/// 원본 키를 그대로 두지 못한 것(원본 명령, 원본 키, 까닭). 낡으면(지금 같아졌으면) 실패.
/// 15차: 조각 끼우기 Ctrl+Shift+A·설정 Ctrl+, 를 MDStudio 기본 재정의(`bands::apply` — `ActionRegistry::set_keys`)로 원본 키로 되돌려 비었다.
const KEY_EXCEPTIONS: &[(&str, &str, &str)] = &[
    // 2026-11-12 사용자: 삽입 메뉴의 단축키는 기호(Ctrl+.)만 둔다 — 나머지 조합 키는 외우기 어렵다(다 넣거나 하나만)
    ("mdcInsertImage", "ctrl-shift-g", "삽입 단축키는 기호만"),
    ("mdcTableInsert", "ctrl-alt-t", "삽입 단축키는 기호만"),
];

fn norm(key: &str) -> String {
    let key = key.replace("secondary", "ctrl");
    let mut parts: Vec<&str> = key.split('-').collect();
    // `ctrl--` (빼기 키)
    if key.ends_with("--") {
        parts.truncate(parts.len() - 2);
        parts.push("-");
    }
    let last = parts.pop().unwrap_or_default().to_string();
    let mut mods: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    mods.sort();
    mods.push(&last);
    mods.join("-")
}

fn rust_id(delphi: &str) -> &'static str {
    COMMANDS.iter().find(|(d, _)| *d == delphi).map(|(_, r)| *r).unwrap_or_else(|| panic!("{delphi}"))
}

#[test]
fn every_original_command_has_a_registry_command() {
    process_setup();
    let reg = build_registry().unwrap();
    // 원본 TMdCommand 144개 중 일부러 뺀 것:
    // - 눈금자(mdcToggleRuler) 1개: 쓸모가 없음(사용자 결정 2026-11-05)
    // - 목차 삽입(mdcInsertToc) 1개: 기능 제거(사용자 결정 2026-11-12 — 넣은 목차는 제목을 고치면 낡는다, 탐색은 목차 도구 창)
    // - CSV 를 표로 붙여넣기(mdcCsvToTable) 1개: 기능 제거(사용자 결정 2026-11-12 — 클립보드 CSV 가 얼마나 클지 모른다)
    // - 수식(mdcInsertMath) 1개: 수식 편집 창 제거(사용자 결정 2026-11-12 — 편집기가 완전치 않고 기술 문서에 수식이 드물다)
    // - 클립아트(mdcInsertClipart) 1개: 기능 제거(사용자 결정 2026-11-12 — 기능이 아니라 그림 자료를 대기가 어렵다)
    // - 상용구 3개(mdcInsertPhrase·mdcAddPhrase·mdcManagePhrases)와 사용자 정보 5개(mdcInsertUserName·Org·Email·Signature·
    //   mdcUserInfoSettings): 기능 제거(사용자 결정 2026-11-06)
    // - 작업 영역 3개(mdcSaveWorkspace·mdcSwitchWorkspace·mdcManageWorkspaces): 제거됨(2026-11-06, 사용자 결정 — 세션 복원은 늘 켬)
    // - 인쇄(mdcPrint) 1개: 제거(사용자 결정 2026-11-09 — 「PDF로 열어 인쇄」 기능을 없앴다. PDF 로 내보낸 뒤 뷰어에서 인쇄)
    // - Git 3개(mdcDocumentHistory·mdcToggleGitChanges·mdcToggleGitBlame): Git 기능 전부 제거(사용자 결정 2026-11-13 — 이 프로그램에 과하다)
    // (실시간 미리보기 mdcToggleLivePreview 는 2026-11-06 뺐다가 2026-11-08 되살렸다)
    assert_eq!(COMMANDS.len(), 123, "원본 TMdCommand 144개 − 눈금자 1 − 수식 1 − 목차 삽입 1 − CSV 표 1 − 클립아트 1 − 상용구 3 − 사용자 정보 5 − 작업 영역 3 − 발표 1 − 인쇄 1 − Git 3");
    // 업데이트 확인(mdcCheckUpdate)은 패키지 밖(zip) 판에만 있다 — 스토어 판은 스토어가 업데이트한다(docs/93 M11)
    let store_only_missing = |id: &str| !crate::package::updater_enabled() && id == "help.check_update";
    // 아래한글 내보내기(mdcExportHwp)는 숨긴 동안 명령째 없다(`export::HANCOM_EXPORT`, docs/94 4.1절)
    let hidden = |id: &str| !crate::export::HANCOM_EXPORT && id == "file.export_hwpx";
    let missing: Vec<_> = COMMANDS.iter().filter(|(_, id)| reg.get(id).is_none() && !store_only_missing(id) && !hidden(id)).collect();
    assert!(missing.is_empty(), "대응 없는 원본 명령: {missing:?}");
}

#[test]
fn original_default_shortcuts_reach_the_same_commands() {
    process_setup();
    let reg = build_registry().unwrap();
    let mut wrong = Vec::new();
    for &(line, delphi, key) in KEYS {
        // 일부러 뺀 키는 아래에서 「여전히 빠져 있다」만 본다
        if KEY_EXCEPTIONS.iter().any(|(d, k, _)| *d == delphi && norm(k) == norm(key)) {
            continue;
        }
        let id = rust_id(delphi);
        let keys: Vec<String> = reg.get(id).unwrap().keys().iter().filter(|k| k.context.is_none()).map(|k| norm(&k.keystrokes)).collect();
        if !keys.contains(&norm(key)) {
            wrong.push(format!("Shortcuts.pas:{line} {delphi} {key} → {id} {keys:?}"));
        }
    }
    assert!(wrong.is_empty(), "원본 기본 키와 다른 명령 {}개:\n{}", wrong.len(), wrong.join("\n"));
    for &(delphi, key, why) in KEY_EXCEPTIONS {
        let keys: Vec<String> = reg.get(rust_id(delphi)).unwrap().keys().iter().map(|k| norm(&k.keystrokes)).collect();
        assert!(!keys.contains(&norm(key)), "낡은 예외({why}): {delphi} 이 이제 {key} 를 쓴다");
    }
}

/// 실제 키 입력(편집기 초점): 이번 감사에서 원본 키로 되돌린 것들이 그 명령으로 간다.
#[gpui::test]
fn restored_original_keys_dispatch_from_the_editor(cx: &mut TestAppContext) {
    let h = start(cx);
    focus_editor(cx, &h);
    for (keys, id) in [
        ("ctrl-alt-i", "view.toggle_ai_chat"),
        ("ctrl-shift-o", "go.find_file"),
        ("ctrl-shift-t", "table.edit"),
        ("ctrl-shift-b", "table.align_box"),
        ("ctrl-e", "file.export"),
        ("ctrl-alt-u", "file.open_url"),
        ("ctrl-shift-n", "file.new_from_template"),
        ("ctrl-.", "insert.symbol"),
        ("ctrl-shift-z", "edit.redo"),
        // 15차: MDStudio 기본 재정의로 되돌린 원본 키
        ("ctrl-shift-a", "edit.insert_snippet_file"),
        ("ctrl-,", "app.settings"),
        // 모든 탭을 닫으므로 맨 끝
        ("ctrl-shift-w", "tabs.close_all"),
    ] {
        // 원본 키는 Windows 표기다 — 그 OS 에서는 명령의 기본 키가 바로 그 키이고, 다른 OS(맥 ⌘)는 같은 명령의 그 OS 기본 키를 누른다
        let key = cmd_key(cx, id);
        if cfg!(target_os = "windows") {
            let want = lumi_shell::keymap::normalize(keys).unwrap();
            let all = cx.read(|cx| lumi_shell::keymap::current_keystrokes(cx, id));
            assert!(all.contains(&want), "{id}: 기본 키 {all:?} 에 원본 키 {keys} 가 없다");
        }
        let key = if cfg!(target_os = "windows") { keys.to_string() } else { key };
        let got = press(cx, &h, &key);
        assert!(got.contains(&action_name(id)), "{key} → {got:?} (기대 {id})");
        if dialog_open(cx, &h) {
            close_dialog(cx, &h);
            settle(cx, &h);
        }
        if tab_count(cx) > 0 {
            focus_editor(cx, &h);
        }
    }
}

fn ids_in(cx: &mut TestAppContext, group: &str) -> Vec<String> {
    cx.read(|cx| {
        let reg = lumi_shell::ActionRegistry::global(cx);
        let mut v: Vec<(u32, String)> =
            reg.specs().iter().filter_map(|s| s.popup_placements().iter().find(|p| p.path == group).map(|p| (p.order, s.id().to_string()))).collect();
        v.sort();
        v.into_iter().map(|(_, id)| id).collect()
    })
}

/// 원본 `BuildEditorPopup`(MainForm 3752~3809줄)·`BuildViewerPopup`(3811~3838줄)·`AddGroupTabMenu`(8966~8990줄).
#[gpui::test]
fn context_menus_follow_the_original_popups(cx: &mut TestAppContext) {
    let _h = start(cx);
    assert_eq!(
        ids_in(cx, crate::editor_menu::EDITOR_POPUP),
        [
            "edit.undo", "edit.redo", "edit.cut", "edit.copy", "edit.paste", "edit.paste_as_code",
            "edit.delete", "edit.select_all", "edit.find", "editor.line_duplicate", "editor.line_delete",
        ]
    );
    // 표 명령·선택한 텍스트를 새 문서로는 누른 자리 묶음으로 옮겼다(2026-11-12, src/editor_spot_menu.rs — 해당할 때만 맨 위에)
    assert_eq!(
        ids_in(cx, crate::editor_spot_menu::TABLE_POPUP),
        ["table.edit", "table.fit", "table.compact", "table.row_below", "table.col_right", "table.copy_tsv", "table.to_html"]
    );
    // 선택 묶음: 서식 | 새 문서로 | 여러 캐럿(예전 선택 ▸, 2026-11-13)
    assert!(ids_in(cx, crate::editor_spot_menu::SELECTION_POPUP).iter().any(|id| id == "edit.extract_note"));
    let shape = popup_shape(cx, crate::editor_menu::EDITOR_POPUP);
    // 삽입 ▸ · 매크로 ▸ 는 본문 메뉴에서 뺐다(2026-11-12 사용자). 북마크는 거터 영역 메뉴가 맡는다
    for sub in ["[삽입", "[매크로", "[북마크"] {
        assert!(!shape.iter().any(|l| l.starts_with(sub)), "{sub}: {shape:?}");
    }
    assert_eq!(
        ids_in(cx, crate::editor_menu::PREVIEW_POPUP),
        [
            "edit.copy", "edit.select_all", "edit.find", "edit.find_next", "edit.find_previous", "file.export",
        ]
    );
    let tabs = ids_in(cx, "md_tabs");
    // 에이전트용 참조 복사는 문맥 메뉴에서 뺐다(2026-11-12) — 명령 팔레트에만
    // 문서 주소 복사(`lumimd://`)도 숨겼다(2026-11-13 재검토)
    assert!(!tabs.iter().any(|t| t == "file.copy_doc_uri" || t == "edit.send_to_agent"), "{tabs:?}");
}

/// 원본 `completeSnippets`: Ctrl+Space 보통 자리 목록에 코드 조각이 나오고 친 말로 걸러진다.
/// 상용구(준말) 갈래는 상용구 기능과 함께 뺐다(2026-11-06 사용자 결정).
#[gpui::test]
fn completion_offers_snippets_by_name(cx: &mut TestAppContext) {
    let _h = start(cx);
    let labels = |cx: &mut TestAppContext, before: &str| {
        cx.update(|cx| {
            let text = gpui_kit::component::input::Rope::from(before);
            crate::editing::complete::named_items_for_test(&text, before.len(), before, cx).into_iter().map(|i| i.label).collect::<Vec<_>>()
        })
    };
    let all = labels(cx, "");
    assert!(!all.is_empty(), "코드 조각: {all:?}");
    assert!(!all.iter().any(|l| l == "ㅇㅂ" || l == "ㄱㅅ"), "상용구 준말은 없다: {all:?}");
    let first = all[0].chars().next().unwrap().to_lowercase().to_string();
    let some = labels(cx, &format!("본문 {first}"));
    assert!(!some.is_empty() && some.iter().all(|l| l.to_lowercase().starts_with(&first)), "{some:?}");
}

/// 원본 `UpdateWindowMenu`: 창 메뉴 끝에 열린 문서(탭 차례, `n  이름`)가 나오고, 누르면 그 탭으로 간다.
#[gpui::test]
fn window_menu_lists_open_documents(cx: &mut TestAppContext) {
    let h = start(cx);
    run_command(cx, &h, "file.new");
    run_command(cx, &h, "file.new");
    settle(cx, &h);
    assert_eq!(tab_count(cx), 3);
    let window_items = |cx: &mut TestAppContext| {
        let menus = app_menus(cx);
        menus.into_iter().find(|(n, _)| n.starts_with("창")).map(|(_, items)| items.into_iter().map(|(n, _)| n).collect::<Vec<_>>()).unwrap()
    };
    let items = window_items(cx);
    let docs: Vec<&String> = items.iter().filter(|n| n.trim_start_matches('&').starts_with(|c: char| c.is_ascii_digit())).collect();
    assert_eq!(docs.len(), 3, "{items:?}");
    assert!(docs[0].contains("1  ") && docs[2].contains("3  "), "{docs:?}");
    let selected = |cx: &mut TestAppContext| cx.read(|cx| crate::area::docs_state(cx).selected);
    assert_eq!(selected(cx), 2);
    run_command(cx, &h, "window.doc_0");
    settle(cx, &h);
    assert_eq!(selected(cx), 0);
    // 없는 칸(탭 3개뿐)은 아무 일도 하지 않는다
    run_command(cx, &h, "window.doc_7");
    settle(cx, &h);
    assert_eq!((selected(cx), tab_count(cx)), (0, 3));
}

/// 원본 `RememberCaret`·`TryCaretPlace`: 저장할 때의 캐럿 자리(줄·칸)를 적어 두고, 그 파일을 다시 열면 그 자리로 간다.
#[gpui::test]
fn saved_caret_place_is_restored_on_reopen(cx: &mut TestAppContext) {
    let h = start(cx);
    let body = "첫 줄\n둘째 줄\n셋째 줄 가나다\n";
    let path = save_to(cx, &h, "caret.md", body);
    settle(cx, &h);
    let at = body.find("가나").unwrap();
    let a = area(cx);
    cx.update_window(h.window, |_, window, cx| {
        let tab = a.read(cx).active_tab().unwrap();
        tab.update(cx, |t, cx| t.set_caret(at, window, cx));
    })
    .unwrap();
    run_command(cx, &h, "file.save");
    settle(cx, &h);
    let stored = cx.read(|cx| lumi_shell::app_prefs::<Prefs>(cx).unwrap().files.caret_places.clone());
    assert_eq!(md_studio_files::carets::find(&stored, &path.display().to_string()), Some((3, 6)), "{stored:?}");
    run_command(cx, &h, "file.close");
    settle(cx, &h);
    let p = path.clone();
    cx.update_window(h.window, |_, window, cx| a.update(cx, |a, cx| a.open_paths(vec![p], window, cx))).unwrap();
    settle(cx, &h);
    let caret = cx.read(|cx| a.read(cx).active_tab().unwrap().read(cx).caret(cx));
    assert_eq!(caret, at);
}
