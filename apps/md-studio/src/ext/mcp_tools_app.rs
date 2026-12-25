//! MCP 앱 도구(원본 `LumiMD.McpToolsApp`·`McpToolsExt`): 문서 사본만으로는 안 되는 것 — 열기·저장·닫기·새 문서·고르기·보기·
//! 명령 목록/실행·최근 파일·작업 폴더·사용자 정보·확장 목록/실행·내보내기. 서버 스레드가 채널로 보내고 UI 스레드가 여기서 처리한다.
//!
//! **쓰기·실행류(`Kind::Write`·`Kind::Exec`)는 호출마다 확인 대화상자**(처음 초점 [거절], Enter 로 허락 안 됨, 2분 무응답 = 거절).
//! 읽기·보기류는 묻지 않는다. 경로는 로컬 절대 경로·문서 확장자만(UNC·장치 경로 거절 — `md_studio_scripts::ops::check_document_path`
//! 와 같은 규칙), 이미 있는 남의 파일은 `overwrite` 없이는 덮지 않는다. 파일 경로는 **허용 폴더**(탐색기 폴더·열린 문서 폴더·
//! 설정 > MCP 「허용 폴더」, `mcp_tools_more::allowed_roots`) 안만 — 밖이면 확인 창 전에 거절한다(2026-11-13).

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::{Disableable as _, WindowExt as _, notification::Notification, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth};
use md_studio_mcp::catalog::{self, Kind};
use serde_json::{Value as J, json};
use tokio::sync::oneshot;

use crate::area::AreaHandle;
use crate::ext::ext_prefs::ext;

/// 앱이 처리하는 도구.
pub(crate) const APP_TOOLS: [&str; 25] = [
    "new_document",
    "open_document",
    "save_document",
    "close_document",
    "select",
    "set_view",
    "list_commands",
    "run_command",
    "list_recent_files",
    "get_workspace",
    "get_user_info",
    "export",
    "list_extensions",
    "invoke_extension",
    "list_library",
    // 묶음 L(`mcp_tools_more.rs`)
    "insert_snippet",
    "insert_image",
    "fold",
    "bookmark",
    "undo",
    "new_from_template",
    "search_files",
    "find_files",
    "open_url",
    // 다이어그램·수식 그림 굽기(2026-11-10)
    "render_picture",
];

/// 지금 내놓을 앱 도구: 스크립트가 꺼져 있으면 확장 도구를, Windows 가 아니면 Everything 이름 찾기를 뺀다(MCP 검토).
pub(crate) fn app_tools() -> Vec<&'static str> {
    APP_TOOLS
        .iter()
        .copied()
        .filter(|t| crate::ext::SCRIPTS_ENABLED || !matches!(*t, "list_extensions" | "invoke_extension"))
        .filter(|t| cfg!(windows) || *t != "find_files")
        .collect()
}

/// `get_user_info` 가 꺼져 있을 때의 답(모델이 사용자에게 켜는 곳을 알려 주게).
pub(crate) const USER_INFO_OFF: &str = "sharing user info with AI apps is turned off; the user can turn it on in MDStudio > Settings > MCP (\"Share user info with AI apps\")";

/// 지금 탭(또는 `doc`) 글을 바꾸는 앱 도구 — 읽기 전용 문서면 묻지 않고 거절한다(원본 `MdAiRequireWritable`, MCP 검토 B2).
const DOC_WRITERS: [&str; 3] = ["insert_snippet", "insert_image", "undo"];

pub(crate) type Reply = oneshot::Sender<Result<J, String>>;

/// 답을 보낸다 — 앞서 걸린 명령(`dispatch`)·편집이 다 끝난 뒤에(`defer` 차례), 문서 사본을 다시 뜬 다음(MCP 검토 B4).
pub(crate) fn finish(reply: Reply, r: Result<J, String>, cx: &mut App) {
    cx.defer(move |cx| {
        crate::ext::mcp_ui::refresh_now(cx);
        let _ = reply.send(r);
    });
}

fn prefs(cx: &App) -> crate::Prefs {
    lumi_shell::app_prefs::<crate::Prefs>(cx).cloned().unwrap_or_default()
}

fn tabs(cx: &App) -> Vec<Entity<crate::tab::MdTab>> {
    AreaHandle::get(cx).map(|a| a.read(cx).tabs().to_vec()).unwrap_or_default()
}

/// `doc`(탭 엔터티 번호, 없으면 지금 탭) → 탭.
pub(crate) fn tab_of(args: &J, cx: &App) -> Result<Entity<crate::tab::MdTab>, String> {
    let area = AreaHandle::get(cx).ok_or("no document area")?;
    match args.get("doc").and_then(J::as_i64) {
        Some(id) => tabs(cx).into_iter().find(|t| t.entity_id().as_u64() as i64 == id).ok_or_else(|| format!("document {id} not found")),
        None => area.read(cx).active_tab().ok_or_else(|| "no active document".into()),
    }
}

pub(crate) fn id_of(t: &Entity<crate::tab::MdTab>) -> i64 {
    t.entity_id().as_u64() as i64
}

pub(crate) fn arg_str<'a>(a: &'a J, k: &str) -> Option<&'a str> {
    a.get(k).and_then(J::as_str)
}

/// 도구 하나(UI 스레드).
pub(crate) fn handle(tool: String, args: J, reply: Reply, window: &mut Window, cx: &mut App) {
    let kind = catalog::find(&tool).map(|d| d.kind);
    if !app_tools().contains(&tool.as_str()) {
        let _ = reply.send(Err(format!("'{tool}' is not available in MDStudio")));
        return;
    }
    // 읽기 전용 문서를 고치는 도구는 경로를 보기 전에 거절(디스크를 보지 않는 판정이 먼저 — 모델에게 더 분명한 까닭)
    if DOC_WRITERS.contains(&tool.as_str()) && tab_of(&args, cx).is_ok_and(|t| crate::tab_flags::is_read_only(&t, cx)) {
        let _ = reply.send(Err(crate::ext::mcp_ui::READ_ONLY_REFUSAL.into()));
        return;
    }
    // 파일에 닿는 인자: 시스템·자격 증명 폴더·앱 설정, 허용 폴더 밖은 묻지도 않고 거절(확인 대화상자 전에)
    if let Err(e) = crate::ext::mcp_tools_more::check_paths(&tool, &args, cx) {
        let _ = reply.send(Err(e));
        return;
    }
    // 템플릿·스니펫: 기본 토큰 이름(작성자·이메일 …)·틀린 값 꼴·없는 이름·짝이 안 맞는 블록은 확인 창 전에 거절
    // (docs/93 — 사용자 정보 공유 설정 우회 막기, 사용자가 [확인]을 누른 뒤에야 실패하지 않게)
    if let Err(e) = crate::ext::mcp_tools_more::template_precheck(&tool, &args, cx) {
        let _ = reply.send(Err(e));
        return;
    }
    // 바깥에서 바뀐 파일 위에 저장은 force 없이 거절(원본: 묻지 않고 거절 — 에이전트가 사용자에게 묻게)
    if tool == "save_document"
        && let Err(e) = crate::ext::mcp_tools_more::save_disk_check(&args, cx)
    {
        let _ = reply.send(Err(e));
        return;
    }
    match kind {
        Some(Kind::Write | Kind::Exec) => {
            let summary = summary(&tool, &args, cx);
            confirm(tool, args, summary, reply, window, cx);
        }
        // 오래 걸리는 읽기(파일 찾기)는 배경에서(묶음 L)
        _ if crate::ext::mcp_tools_more::is_async(&tool, &args) => crate::ext::mcp_tools_more::run_async(&tool, args, reply, window, cx),
        _ => {
            let r = read(&tool, &args, window, cx);
            let _ = reply.send(r);
        }
    }
}

/// 묻지 않는 도구(읽기·보기).
fn read(tool: &str, a: &J, window: &mut Window, cx: &mut App) -> Result<J, String> {
    match tool {
        "get_workspace" => {
            let f = prefs(cx).files.roots.first().cloned().unwrap_or_default();
            // 빈 글자만 주면 「폴더가 없다」인지 모델이 짐작한다 — 뜻을 함께 싣는다(원본 ScopeText `SMdScopeNeedsRoot`, 6차 B)
            if f.is_empty() {
                Ok(json!({ "folder": f, "open": false, "note": t!("nav.scope.needs_root") }))
            } else {
                Ok(json!({ "folder": f, "open": true }))
            }
        }
        "get_user_info" => {
            // 사용자가 설정 > MCP 에서 켰을 때만(기본 끔) — 이름·소속·이메일은 개인 정보다
            if !ext(cx).mcp.share_user_info {
                return Err(USER_INFO_OFF.into());
            }
            let u = ext(cx).user;
            let sig = u.info().signature();
            Ok(json!({ "name": u.name, "organization": u.org, "email": u.email, "signature": sig }))
        }
        "list_recent_files" => {
            // 허용 폴더 안의 최근 파일만 경로를 보인다 — 밖은 개수만(find_files 와 같은 규칙, docs/93)
            let allowed = crate::ext::mcp_tools_more::allowed_roots(cx);
            let (inside, outside): (Vec<String>, Vec<String>) =
                prefs(cx).files.recent.iter().cloned().partition(|p| allowed.allows_listed(std::path::Path::new(p)));
            let mut out = json!({ "files": inside });
            if !outside.is_empty() {
                out["outside_allowed_folders"] = json!(outside.len());
            }
            Ok(out)
        }
        "list_commands" => {
            let filter = arg_str(a, "filter").unwrap_or("").to_lowercase();
            let only = a.get("enabled_only").and_then(J::as_bool).unwrap_or(false);
            let Some(reg) = cx.try_global::<lumi_shell::ActionRegistry>() else { return Ok(json!({ "commands": [] })) };
            let mut out = Vec::new();
            for spec in reg.specs() {
                let id = spec.id().to_string();
                if !mcp_command_allowed(&id) {
                    continue;
                }
                // 메뉴에 없는 명령(캐럿·줄·북마크·다중 캐럿·매크로·표 한 단계 …)도 낸다: 이름표가 없으면 이름(ID) 그대로
                let key = spec.title_key();
                let caption = {
                    let c = lumi_i18n::t(&key).replace('&', "");
                    if c == key.to_string() { id.clone() } else { c }
                };
                let enabled = spec.is_enabled(cx);
                let menu: Option<String> = spec.menu_placement().map(|place| menu_path(&place.path, &caption, cx));
                let menu_text = menu.clone().unwrap_or_default();
                let hit = |s: &str| s.to_lowercase().contains(&filter);
                if (only && !enabled) || (!filter.is_empty() && !hit(&id) && !hit(&caption) && !hit(&menu_text)) {
                    continue;
                }
                let mut item = json!({ "name": id, "caption": caption, "menu": menu, "enabled": enabled, "runs": runs(&caption) });
                if let Some(keys) = shortcut(&id, cx) {
                    item["shortcut"] = J::String(keys);
                }
                out.push(item);
            }
            Ok(json!({ "count": out.len(), "commands": out }))
        }
        "list_extensions" => Ok(list_extensions(cx)),
        "list_library" => crate::ext::mcp_tools_more::list_library(arg_str(a, "kind").unwrap_or(""), arg_str(a, "query").unwrap_or(""), cx),
        "select" => {
            let tab = tab_of(a, cx)?;
            let editor = tab.read(cx).editor().clone();
            let text = editor.read(cx).value().to_string();
            if a.get("block").and_then(J::as_bool).unwrap_or(false) {
                return select_block(&tab, &editor, &text, a, cx);
            }
            let range = if let Some(find) = arg_str(a, "text") {
                let n = a.get("occurrence").and_then(J::as_u64).unwrap_or(1).max(1) as usize;
                let at = text.match_indices(find).nth(n - 1).map(|(i, _)| i).ok_or("text not found")?;
                at..at + find.len()
            } else {
                let lc = |l: Option<u64>, c: Option<u64>| {
                    md_studio_ai::textpos::linecol_to_byte(&text, md_studio_ai::textpos::LineCol { line: l.unwrap_or(1) as usize, column: c.unwrap_or(1) as usize })
                };
                let s = lc(a.get("line").and_then(J::as_u64), a.get("column").and_then(J::as_u64)).ok_or("line/column is outside the document")?;
                let e = match a.get("end_line").and_then(J::as_u64) {
                    Some(el) => lc(Some(el), a.get("end_column").and_then(J::as_u64)).ok_or("end is outside the document")?,
                    None => s,
                };
                s.min(e)..s.max(e)
            };
            editor.update(cx, |e, cx| e.set_selected_range(range.clone(), cx));
            Ok(json!({ "doc": id_of(&tab), "start": range.start, "end": range.end }))
        }
        "set_view" => {
            // 보기 형태는 지금 탭에 걸린다(`view_mode::set` — 메뉴·F9 와 같은 길): 그 탭을 지금 탭으로
            let tab = tab_of(a, cx)?;
            let mode = match arg_str(a, "mode") {
                Some("source") => crate::view_mode::ViewMode::Editor,
                Some("split") => crate::view_mode::ViewMode::Split,
                Some("preview") => crate::view_mode::ViewMode::Preview,
                other => return Err(format!("unknown mode '{}' (source, split, preview)", other.unwrap_or(""))),
            };
            let area = AreaHandle::get(cx).ok_or("no document area")?;
            if let Some(ix) = area.read(cx).tabs().iter().position(|t| *t == tab) {
                area.update(cx, |ar, cx| ar.select(ix, window, cx));
            }
            crate::view_mode::set(mode, cx);
            let view = crate::ext::mcp_ui::view_of(tab.entity_id(), cx);
            Ok(json!({ "doc": id_of(&tab), "view": view.as_str(), "preview": view != md_studio_mcp::View::Source }))
        }
        _ => crate::ext::mcp_tools_more::read(tool, a, window, cx).unwrap_or_else(|| Err(format!("'{tool}' is not available in MDStudio"))),
    }
}

/// 열 블록 모서리(1부터 센 줄·칸 — 칸은 그 줄의 코드 포인트): (바이트, 줄 끝 너머 칸 수). 칸이 줄 끝(글자 수 + 1)을 넘으면 줄 끝 +
/// 넘은 만큼의 빈 칸(편집기에서 줄 끝 너머로 끌 때와 같다). 줄이 문서 밖이면 `None`.
pub(crate) fn block_corner(text: &str, line: usize, column: usize) -> Option<(usize, usize)> {
    if line == 0 || column == 0 {
        return None;
    }
    let mut start = 0usize;
    for _ in 1..line {
        start += text[start..].find('\n')? + 1;
    }
    let end = text[start..].find('\n').map_or(text.len(), |i| start + i);
    let row = text[start..end].trim_end_matches('\r');
    let n = row.chars().count();
    if column - 1 <= n {
        Some((start + row.char_indices().nth(column - 1).map_or(row.len(), |(i, _)| i), 0))
    } else {
        Some((start + row.len(), column - 1 - n))
    }
}

/// `select` 의 `block: true`: 두 모서리 사이 열 블록(편집기의 Alt+Shift+끌기와 같은 길 — 포크 `select_column_block`). 칸은 화면 칸
/// (한글·전각 2칸, 탭은 다음 탭 위치)으로 잰다. 결과는 줄마다 고른 범위(1부터 줄·코드 포인트 칸, 끝 제외).
fn select_block(tab: &Entity<crate::tab::MdTab>, editor: &Entity<gpui_kit::component::input::EditorState>, text: &str, a: &J, cx: &mut App) -> Result<J, String> {
    let num = |k: &str| a.get(k).and_then(J::as_u64).filter(|v| *v >= 1).map(|v| v as usize);
    let (Some(l0), Some(c0), Some(l1), Some(c1)) = (num("line"), num("column"), num("end_line"), num("end_column")) else {
        return Err("block=true needs line, column, end_line and end_column (1-based)".into());
    };
    let (anchor, anchor_past) = block_corner(text, l0, c0).ok_or_else(|| format!("line {l0} is outside the document"))?;
    let (head, head_past) = block_corner(text, l1, c1).ok_or_else(|| format!("end_line {l1} is outside the document"))?;
    editor.update(cx, |e, cx| e.select_column_block(anchor, anchor_past, head, head_past, cx));
    let mut ranges = editor.read(cx).caret_ranges();
    ranges.sort_by_key(|r| r.start);
    let lc = |b: usize| {
        let p = md_studio_ai::textpos::byte_to_linecol(text, b);
        json!({ "line": p.line, "column": p.column })
    };
    // 답이 너무 커지지 않게 줄 범위는 앞 200줄만 싣는다(블록 자체는 모든 줄)
    const LISTED: usize = 200;
    let rows: Vec<J> = ranges.iter().take(LISTED).map(|r| json!({ "start": lc(r.start), "end": lc(r.end), "text": text.get(r.clone()).unwrap_or("") })).collect();
    let mut out = json!({ "doc": id_of(tab), "block": true, "rows": ranges.len(), "ranges": rows });
    if ranges.len() > LISTED {
        out["ranges_truncated"] = json!(true);
    }
    Ok(out)
}

/// 메뉴 경로(`보기 > 편집기 > 미니맵`): 메뉴 이름들 + 항목 이름.
fn menu_path(path: &str, caption: &str, cx: &App) -> String {
    let reg = lumi_shell::ActionRegistry::global(cx);
    let tr = lumi_i18n::global();
    let mut parts = Vec::new();
    let mut prefix = String::new();
    for seg in path.split('/') {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(seg);
        parts.push(reg.menu_title(&prefix, tr).replace('&', ""));
    }
    parts.push(caption.to_string());
    parts.join(" > ")
}

/// 지금 단축키(사용자 재정의 포함, 첫 것)를 화면 표기로(`Ctrl+Shift+K`).
fn shortcut(id: &str, cx: &App) -> Option<String> {
    lumi_shell::keymap::current_keystrokes(cx, id).first().map(|k| lumi_shell::keymap::display(k))
}

/// 스크립트가 실행할 수 없는 명령(`scripts_host::command_allowed` 의 거부 목록): 종료·설정·테마·언어(`app.`), 탐색기 파일 작업
/// (`explorer.` — 고른 파일을 지우거나 옮긴다), 목록 키 처리(`list.`), 스크립트, 키맵·MCP 연결·파일 연결·외부 도구 설정(`tools.…`),
/// 마우스 자리가 있어야 하는 편집기 거터·미니맵·스크롤 명령, 목차 줄 메뉴 명령(`outline.`). **MCP 는 이것이 아니라 더 좁은 허용 목록
/// [`mcp_command_allowed`] 를 쓴다**(docs/93 받아들인 위험 → 고침, 2026-11-15).
pub(crate) fn command_blocked(id: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "app.", "explorer.", "list.", "script.", "plugin.", "outline.", "toolbar.", "editor.gutter_", "editor.minimap_", "editor.scroll_", "tools.keymap", "tools.mcp",
        "tools.file_assoc", "tools.external", "tools.script",
        // 외부 프로그램(사용자가 등록한 실행 파일을 띄운다 — 플러그인·MCP 에서 부르지 않는다, docs/93 「외부 프로그램」)
        "tools.program",
    ];
    PREFIXES.iter().any(|p| id.starts_with(p))
}

/// MCP `run_command`·`list_commands` 가 내는 명령 — **허용 목록**(docs/93): 문서 편집·서식·보기·이 앱 안 탐색처럼 앱 밖에 영향이 없는 것만.
/// 여기 없는 명령은 거절한다 — 새 명령은 이 목록에 넣기 전까지 AI 가 부를 수 없다(기본 거부).
///
/// 뺀 것(일부러): 파일 열기·저장·다른 이름으로 저장·내보내기·가져오기·번들·템플릿·최근 파일(`file.*` — 대화상자·파일 쓰기, 저장은
/// `save_document` 도구가 경로를 검사하고 묻는다), 클립보드를 읽거나 쓰는 것(잘라내기·복사·붙여넣기·경로/주소/표/코드 복사 — 붙여넣기는
/// 클립보드 내용을 문서로 옮겨 AI 가 읽게 된다), OS 로 넘기는 것(링크 따라가기·그림 열기·탐색기에서 보기·도움말·홈페이지),
/// 네트워크(웹 그림 내려받기·링크 검사·AI 다듬기 명령 `ai.*`), 터미널(셸 프로세스), 설정·사용자 지정 창·키맵·MCP·플러그인·스크립트·
/// 외부 도구·업데이트(`app.`·`tools.`의 설정류·`script.`·`plugin.`), 탐색기 파일 작업(`explorer.`), 파일 내용·이름 찾기(디스크를 훑는다 —
/// `search_files`·`find_files` 도구가 허용 폴더 안만 본다), 탭 여러 개 닫기(저장 묻기 창), 파일을 고르는 그림 삽입 창.
/// **보호를 끄는 토글**(`view.read_only` — 쓰기 도구는 읽기 전용 탭을 거절하는데 AI 가 그 표시를 스스로 풀 수 있었다; 손상돼 읽기
/// 전용으로 연 문서도 같다), **허용 목록 밖 명령으로 넘어가는 명령**(`edit.edit_object` — 캐럿이 그림 위면 `insert.image` 로 간다).
/// 새로 넣을 때는 처리기가 다른 명령을 `dispatch` 하는지 따라가 본다(시험 `allow_list_has_no_protection_toggles_or_forwarders`).
const MCP_COMMANDS: &[&str] = &[
    // 새 문서(빈 탭 — 디스크에 쓰지 않는다)
    "file.new",
    // 편집
    "edit.undo", "edit.redo", "edit.select_all", "edit.delete", "edit.show_completions", "edit.code_format", "edit.code_minify",
    "edit.find", "edit.replace", "edit.find_next", "edit.find_previous", "edit.find_in_document",
    // 편집기(캐럿·줄·선택·대소문자·들여쓰기·다중 캐럿)
    "editor.word_left", "editor.word_right", "editor.select_word_left", "editor.select_word_right", "editor.delete_word_left", "editor.delete_word_right",
    "editor.line_start", "editor.line_end", "editor.doc_start", "editor.doc_end", "editor.select_doc_start", "editor.select_doc_end",
    "editor.add_cursor_above", "editor.add_cursor_below", "editor.column_select_up", "editor.column_select_down", "editor.line_delete",
    "editor.delete_to_line_end", "editor.line_insert_above", "editor.line_move_up", "editor.line_move_down", "editor.line_duplicate",
    "editor.upper_case", "editor.lower_case", "editor.toggle_case", "editor.matching_pair", "editor.line_comment", "editor.indent", "editor.outdent",
    "editor.select_word", "editor.select_next_occurrence", "editor.unselect_occurrence", "editor.select_all_occurrences", "editor.add_carets_to_line_ends",
    "editor.column_mode",
    // 서식
    "format.bold", "format.italic", "format.strike", "format.code", "format.link", "format.paragraph", "format.h1", "format.h2", "format.h3", "format.h4",
    "format.h5", "format.h6", "format.bullet", "format.ordered", "format.task", "format.quote", "format.code_block", "format.rule",
    // 삽입·표(문서 안 — 창은 사용자가 마친다)
    "insert.table", "insert.link", "insert.symbol", "insert.diagram",
    "table.edit", "table.fit", "table.row_below", "table.col_right", "table.compact", "table.to_html", "table.align_box",
    // 문서 도구
    "tools.number_headings", "tools.autofix", "tools.box_tree", "tools.box_draw", "tools.doc_info", "tools.hangul_fix",
    // 커서 자리 명령(편집·선택만 — 복사·열기·탐색기·파일 고르기는 뺀다)
    "spot.link_edit", "spot.link_unwrap", "spot.heading_promote", "spot.heading_demote", "spot.heading_to_body", "spot.section_select", "spot.section_fold",
    "spot.number_headings", "spot.list_indent", "spot.list_outdent", "spot.list_bullet", "spot.list_numbered", "spot.list_task", "spot.task_check",
    "spot.task_uncheck", "spot.unquote", "spot.heading_1", "spot.heading_2", "spot.heading_3", "spot.quote", "spot.code_block", "spot.insert_table",
    "spot.insert_link", "spot.insert_diagram", "spot.find_word", "spot.select_word_all", "spot.code_language", "spot.fix_problem",
    // 이동(이 앱 안)
    "go.line", "go.last_edit", "go.heading_next", "go.heading_prev", "go.bookmark_toggle", "go.bookmark_next", "go.bookmark_prev", "go.bookmark_clear",
    "go.problem_next", "go.problem_prev", "go.next_document", "go.prev_document", "go.document",
    // 접기
    "view.fold_current", "view.unfold_current", "view.fold_all", "view.unfold_all",
    // 보기
    "view.preview", "view.mode_editor", "view.mode_split", "view.mode_preview", "view.preview_only", "view.live_preview", "view.home",
    "view.zoom_in", "view.zoom_out", "view.zoom_reset", "view.syntax_highlight", "view.line_numbers", "view.word_wrap", "view.folding", "view.heading_path",
    // (주 도구 모음 `view.toggle_toolbar` 는 없다 — 이 앱은 주 도구 모음을 쓰지 않는다, `menu_layout::DEAD_TOOLBAR_COMMANDS`)
    "view.minimap", "view.context_bar", "view.activity_bar", "view.statusbar",
    "view.toggle_outline", "view.toggle_problems", "view.toggle_find", "view.toggle_explorer", "view.toggle_ai_chat",
    "view.dock.left", "view.dock.right", "view.dock.bottom", "view.dock.hide", "view.dock.move_left", "view.dock.move_right", "view.dock.move_bottom",
    "view.dock.move_top", "view.dock.zoom", "view.reset_layout", "view.lock_layout",
    // 편집기 도구 모음 밴드만(주 도구 모음 밴드 file·edit·view·doc 는 켜도 화면이 바뀌지 않아 뺐다 — `bands::BANDS` 의 `editor: false`)
    "view.band_find", "view.band_format", "view.band_heading", "view.band_list", "view.band_insert", "view.band_table", "view.band_tools", "view.band_bookmark",
    // 나누기·창·탭
    "view.split_down", "view.split_right", "view.unsplit", "window.split_right", "window.split_down", "window.move_to_other_group", "window.join_groups",
    "window.focus_next_group", "window.move_to_new_window", "window.move_to_main_window", "tabs.pin",
];

/// 번호 붙은 같은 꼴 명령(`접두어 + 숫자`): 북마크 1~9 넣기·가기, 제목 수준까지 접기, 열린 문서 N.
const MCP_NUMBERED: &[&str] = &["go.bookmark_set_", "go.bookmark_goto_", "view.fold_level_", "window.doc_"];

/// MCP 로 실행·목록에 낼 수 있는 명령인가(허용 목록 — 없으면 거절).
pub(crate) fn mcp_command_allowed(id: &str) -> bool {
    MCP_COMMANDS.contains(&id)
        || MCP_NUMBERED.iter().any(|p| id.strip_prefix(p).is_some_and(|n| !n.is_empty() && n.len() <= 2 && n.bytes().all(|b| b.is_ascii_digit())))
}

#[cfg(test)]
pub(crate) fn mcp_command_list() -> &'static [&'static str] {
    MCP_COMMANDS
}

/// 명령이 호출 안에서 끝나는가(`now`) — 메뉴 관례대로 이름이 「…」로 끝나는 명령은 대화상자·창을 띄워 사용자가 마친다(`later`).
fn runs(caption: &str) -> &'static str {
    let c = caption.trim_end();
    if c.ends_with("...") || c.ends_with('…') { "later" } else { "now" }
}

fn list_extensions(cx: &App) -> J {
    if !crate::ext::SCRIPTS_ENABLED {
        return json!({ "operations": [], "disabled": "scripts are disabled for now" });
    }
    let mut ops = Vec::new();
    let mut off = Vec::new();
    for e in crate::ext::scripts_ui::discover_all(cx) {
        let Ok(m) = &e.found.manifest else {
            off.push(json!({ "folder": e.found.dir.display().to_string(), "reason": "the manifest cannot be read" }));
            continue;
        };
        let trusted = e.builtin
            || md_studio_scripts::fingerprint(&e.found.dir).map(|sha| md_studio_scripts::trust_state(&ext(cx).scripts.trusted, &m.id, &sha) == md_studio_scripts::Trust::Trusted).unwrap_or(false);
        if !trusted {
            off.push(json!({ "id": m.id, "reason": "not allowed by the user yet; it must be run once from the Plugins tool window" }));
            continue;
        }
        for o in &m.operations {
            if m.mcp_callable(&o.name) {
                ops.push(json!({ "name": format!("{}.{}", m.id, o.name), "title": o.title, "description": o.description, "input": o.input }));
            }
        }
    }
    json!({
        "operations": ops,
        "off": off,
        "user_folder": crate::ext::scripts_ui::folder(cx).display().to_string(),
        "samples_folder": crate::ext::scripts_ui::builtin_folder().map(|p| p.display().to_string()),
    })
}

/// 확인 창에 보일 한 줄.
fn summary(tool: &str, a: &J, cx: &App) -> String {
    let doc = tab_of(a, cx).map(|t| t.read(cx).title()).unwrap_or_default();
    // 기존 파일을 바꾸는 호출은 확인 창에 그렇게 보여야 한다(2026-11-13 재검토: 「open …」 으로만 보이고 .md 를 덮었다)
    let overwrite = a.get("overwrite").and_then(J::as_bool).unwrap_or(false);
    match tool {
        "new_document" => format!("new document ({} chars)", arg_str(a, "text").map(|s| s.chars().count()).unwrap_or(0)),
        "open_document" => format!("open {}{}", arg_str(a, "path").unwrap_or(""), if overwrite { " — converting it and REPLACING the existing .md and its images" } else { "" }),
        "save_document" => format!(
            "save '{doc}'{}{}{}",
            arg_str(a, "path").map(|p| format!(" as {p}")).unwrap_or_default(),
            if overwrite { " — REPLACING the existing file" } else { "" },
            if a.get("force").and_then(J::as_bool).unwrap_or(false) { " — replacing the file that was changed outside MDStudio" } else { "" }
        ),
        "close_document" => format!("close '{doc}'"),
        "run_command" => format!("run command {}", arg_str(a, "command").unwrap_or("")),
        "export" => format!(
            "export '{doc}' as {} to {}{}",
            arg_str(a, "format").unwrap_or(""),
            arg_str(a, "path").unwrap_or(""),
            if overwrite { " — REPLACING the existing file" } else { "" }
        ),
        "invoke_extension" => format!("run script {} {}", arg_str(a, "name").unwrap_or(""), a.get("args").map(|v| v.to_string()).unwrap_or_default()),
        _ => crate::ext::mcp_tools_more::summary(tool, a, &doc).unwrap_or_else(|| tool.to_string()),
    }
}

/// 시험이 확인 창의 [허락]을 누른다(단추와 같은 주 동작 손잡이).
#[cfg(test)]
pub(crate) struct ConfirmForTest(pub dialog_kit::FormSubmit);
#[cfg(test)]
impl Global for ConfirmForTest {}

fn confirm(tool: String, args: J, summary: String, reply: Reply, window: &mut Window, cx: &mut App) {
    use crate::ext::mcp_ui::{Pending, watch_expiry};
    let pending = Pending::new(reply);
    let expired = Rc::new(Cell::new(false));
    let body = format!("{}\n\n{}", t!("mcp.confirm.body", tool = tool.clone()), summary);
    let form = dialog_kit::form_dialog("HelpMcp", || t!("mcp.confirm.title").into())
        .width(DialogWidth::M)
        .enter_submits(false)
        .on_submit({
            let pending = pending.clone();
            move |window, cx| {
                // 서버가 더 기다리지 않으면(기한 지남·끊김) 아무것도 하지 않는다(MCP 검토 B1)
                match pending.take_live() {
                    Some(r) => {
                        let (tool, args) = (tool.clone(), args.clone());
                        window.defer(cx, move |window, cx| run(tool, args, r, window, cx));
                    }
                    None => window.push_notification(Notification::warning(t!("mcp.confirm.expired")), cx),
                }
                true
            }
        })
        .on_cancel({
            let pending = pending.clone();
            move |_, _| {
                if let Some(r) = pending.take_live() {
                    let _ = r.send(Err("the user declined".into()));
                }
            }
        });
    let submit = form.submitter();
    #[cfg(test)]
    cx.set_global(ConfirmForTest(submit.clone()));
    let cancel_focus = cx.focus_handle();
    let wrap = cx.focus_handle();
    let form = form.initial_focus(cancel_focus.clone());
    {
        let (wrap, expired) = (wrap.clone(), expired.clone());
        form.open(window, cx, move |d, _, cx| {
            let gone = expired.get();
            d.child(
                v_flex()
                    .track_focus(&wrap)
                    .gap(dialog_kit::row_gap(cx))
                    .child(div().whitespace_normal().child(body.clone()))
                    .child(if gone { dialog_kit::error_text(t!("mcp.confirm.expired"), cx) } else { dialog_kit::warn_text(t!("mcp.confirm.warn"), cx) })
                    .child(
                        dialog_kit::button_row(cx)
                            .ok(submit.danger_button("mcp-app-allow", t!("common.ok")).disabled(gone))
                            .cancel(dialog_kit::cancel_button("mcp-app-deny").with_focus_handle(&cancel_focus)),
                    ),
            )
        });
    }
    watch_expiry(pending, wrap, expired, window, cx);
}

/// 경로 검사(확장자·로컬·절대).
pub(crate) fn check_path(p: &str, exts: &[&str]) -> Result<PathBuf, String> {
    let path = Path::new(p);
    let low = p.replace('/', "\\");
    if low.starts_with("\\\\") {
        return Err(format!("'{p}': network and device paths are not allowed"));
    }
    if !path.is_absolute() {
        return Err(format!("'{p}': an absolute path is required"));
    }
    if !path.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e))) {
        return Err(format!("'{p}': the extension must be one of {}", exts.join(", ")));
    }
    Ok(path.to_path_buf())
}

/// 저장할 수 있는 확장자: 문서 + 묶음(`.textbundle` 폴더·`.textpack` zip — `MdTab::save_as` 가 그림을 옮긴다).
pub(crate) const DOC_EXTS: [&str; 7] = ["md", "markdown", "mdown", "mkd", "txt", "textbundle", "textpack"];

/// 허락된 쓰기·실행.
fn run(tool: String, a: J, reply: Reply, window: &mut Window, cx: &mut App) {
    // 배경에서 끝나는 것(주소 열기·Pandoc 내보내기, 묶음 L)
    if crate::ext::mcp_tools_more::is_async(&tool, &a) {
        crate::ext::mcp_tools_more::run_async(&tool, a, reply, window, cx);
        return;
    }
    // 열기는 변환·늦은 읽기를 기다려 탭 번호를 답한다(MCP 검토)
    if tool == "open_document" {
        crate::ext::mcp_tools_more::open_document(a, reply, window, cx);
        return;
    }
    let r: Result<J, String> = (|| match tool.as_str() {
        "new_document" => {
            let area = AreaHandle::get(cx).ok_or("no document area")?;
            area.update(cx, |ar, cx| ar.add_new(window, cx));
            let text = arg_str(&a, "text").unwrap_or("").replace("\r\n", "\n");
            if !text.is_empty() {
                crate::editor_ops::replace_range(0..0, &text, Some(0), window, cx);
            }
            let t = area.read(cx).active_tab().ok_or("no document")?;
            Ok(json!({ "doc": id_of(&t) }))
        }
        "save_document" => {
            // 확인을 기다리는 사이 바깥에서 바뀌었을 수 있다 — 한 번 더
            crate::ext::mcp_tools_more::save_disk_check(&a, cx)?;
            let tab = tab_of(&a, cx)?;
            let opts = prefs(cx).document.options();
            match arg_str(&a, "path") {
                Some(p) => {
                    let path = check_path(p, &DOC_EXTS)?;
                    let own = tab.read(cx).path().is_some_and(|q| q == path);
                    if path.exists() && !own && !a.get("overwrite").and_then(J::as_bool).unwrap_or(false) {
                        return Err(format!("'{p}' exists; pass overwrite=true to replace it"));
                    }
                    crate::ext::scripts_host::suppress(cx, |cx| tab.update(cx, |t, cx| t.save_as(&path, &opts, cx))).map_err(|e| format!("{e:?}"))?;
                }
                None => {
                    if tab.read(cx).path().is_none() {
                        return Err("a new document needs path".into());
                    }
                    crate::ext::scripts_host::suppress(cx, |cx| tab.update(cx, |t, cx| t.save(&opts, cx))).map_err(|e| format!("{e:?}"))?;
                }
            }
            Ok(json!({ "doc": id_of(&tab), "path": tab.read(cx).path().map(|p| p.display().to_string()) }))
        }
        "close_document" => {
            let tab = tab_of(&a, cx)?;
            if tab.read(cx).is_dirty() {
                return Err("the document has unsaved edits; save it first".into());
            }
            let area = AreaHandle::get(cx).ok_or("no document area")?;
            let ix = area.read(cx).tabs().iter().position(|t| *t == tab).ok_or("document not found")?;
            // AI 에이전트가 닫은 탭은 플러그인 이벤트 `document.closed` 를 내지 않는다
            crate::ext::scripts_host::suppress(cx, |cx| area.update(cx, |ar, cx| ar.close_tab(ix, window, cx)));
            Ok(json!({ "closed": true }))
        }
        "run_command" => {
            let id = arg_str(&a, "command").ok_or("command is required")?;
            if !mcp_command_allowed(id) {
                return Err(format!(
                    "'{id}' is not available over MCP (only editing, formatting, view and navigation commands are offered; use the dedicated tools for files and export; see list_commands)"
                ));
            }
            let reg = cx.try_global::<lumi_shell::ActionRegistry>().ok_or("no commands")?;
            let spec = reg.get(id).ok_or_else(|| format!("unknown command '{id}' (see list_commands)"))?;
            if !spec.is_enabled(cx) {
                return Err(format!("'{id}' is not available right now"));
            }
            let action = spec.action().boxed_clone();
            let caption = lumi_i18n::t(&spec.title_key()).replace('&', "");
            window.dispatch_action(action, cx);
            // 답은 `finish`(defer)로 — 걸어 둔 명령이 먼저 돈 뒤에 나간다. 창을 띄우는 명령은 사용자가 마친다
            Ok(match runs(&caption) {
                "now" => json!({ "command": id, "done": true }),
                _ => json!({ "command": id, "queued": true, "note": "the command opened a dialog or window that the user completes; check get_context afterwards" }),
            })
        }
        // `export` 는 위 `is_async` 갈래(배경)로 간다 — 내장 형식도 문서 사본만 UI 에서 뜨고 짓기·쓰기는 배경에서(2026-11-13)
        other => crate::ext::mcp_tools_more::run(other, &a, window, cx).unwrap_or_else(|| Err(format!("'{other}' is not available in MDStudio"))),
    })();
    if tool == "invoke_extension" {
        if !crate::ext::SCRIPTS_ENABLED {
            let _ = reply.send(Err("scripts are disabled for now".to_string()));
            return;
        }
        let name = arg_str(&a, "name").unwrap_or("").to_string();
        let args = a.get("args").cloned().unwrap_or_else(|| json!({}));
        crate::ext::scripts_ui::invoke_for_agent(
            &name,
            args,
            Box::new(move |r, _| {
                let _ = reply.send(r.map(|v| json!({ "result": v })));
            }),
            window,
            cx,
        );
        return;
    }
    finish(reply, r, cx);
}
