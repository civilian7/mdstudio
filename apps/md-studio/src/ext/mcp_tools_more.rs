//! MCP 앱 도구 나머지(묶음 L, 원본 `LumiMD.McpToolsApp`·`McpToolsExt`): 조각·그림 넣기, 접기·북마크,
//! 실행 취소, 서식으로 새 문서, 파일 내용·이름 찾기, 주소 열기, Pandoc 내보내기, 서식·조각 목록.
//! `mcp_tools_app.rs`가 이름으로 여기로 넘긴다. **쓰기·실행류는 그쪽 확인 대화상자를 지난 뒤에만** 여기 `run`이 불린다.
//!
//! - 경로는 로컬 절대 경로만(UNC·장치 거절), 그림은 그림 확장자만, 문서가 저장돼 있어야 한다(그림 폴더 = 문서 옆).
//! - `search_files`·`find_files`·`open_url`·Pandoc `export`는 오래 걸릴 수 있어 배경에서 하고 끝나면 답한다.
//! - `find_files`는 Everything 색인(Windows, 떠 있어야 함)만 쓴다 — 없으면 분명한 오류(드라이브 전체를 훑지 않는다).

use std::path::{Path, PathBuf};

use gpui_kit::*;
use md_studio_files::templates::Kind as TplKind;
use md_studio_insert::image;
use serde_json::{Value as J, json};

use crate::area::AreaHandle;

/// 여기서 처리하는 도구(`mcp_tools_app::APP_TOOLS`에 함께 낸다 — 시험이 도구 표와 견준다).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const MORE_TOOLS: [&str; 10] = [
    "insert_snippet",
    "insert_image",
    "fold",
    "bookmark",
    "undo",
    "new_from_template",
    "search_files",
    "find_files",
    "open_url",
    "render_picture",
];

/// 배경에서 하고 답하는 도구. `export` 는 형식과 상관없이 배경이다(2026-11-13 — 예전에는 내장 형식 PDF·HWP·DOCX 를 UI 스레드에서
/// 지어 큰 문서면 화면이 멈췄다).
pub(crate) fn is_async(tool: &str, _a: &J) -> bool {
    matches!(tool, "search_files" | "find_files" | "open_url" | "render_picture" | "export")
}

/// 내장 내보내기 형식(Pandoc 없이). 아래한글(`hwp`·`hwpx`)은 화면에서 숨긴 동안 MCP 로도 나가지 않는다(`export::HANCOM_EXPORT` —
/// 모르는 형식으로 거절된다, 도구 설명의 형식 목록에서도 뺐다: `modules/mcp/src/catalog.rs`).
fn builtin_kind(format: &str) -> Option<md_studio_export::targets::ExportKind> {
    use md_studio_export::targets::ExportKind;
    Some(match format {
        "html" => ExportKind::HtmlFile,
        "pdf" => ExportKind::Pdf,
        "hwp" if crate::export::HANCOM_EXPORT => ExportKind::Hwp,
        "hwpx" if crate::export::HANCOM_EXPORT => ExportKind::Hwpx,
        "docx" => ExportKind::Docx,
        _ => return None,
    })
}

/// 내장 내보내기의 배경 일: 문서 사본으로 파일을 지어 원자적으로 쓴다(UI 를 보지 않는다).
fn export_builtin_job(kind: md_studio_export::targets::ExportKind, doc: &crate::export::DocSnapshot, path: &Path) -> Result<J, String> {
    let (bytes, _) = crate::export::build_file(kind, doc)?;
    lumi_atomic::atomic_write(path, &bytes).map_err(|e| e.to_string())?;
    Ok(json!({ "path": path.display().to_string(), "bytes": bytes.len() }))
}

type Reply = crate::ext::mcp_tools_app::Reply;

// 문서 찾기·인자 읽기는 `mcp_tools_app` 것을 쓴다(똑같은 것이 두 벌 있었다)
use crate::ext::mcp_tools_app::{arg_str, id_of, tab_of};

/// 그 탭을 지금 탭으로(편집 명령은 지금 탭에 걸린다).
fn activate(tab: &Entity<crate::tab::MdTab>, window: &mut Window, cx: &mut App) -> Result<(), String> {
    let area = AreaHandle::get(cx).ok_or("no document area")?;
    let ix = area.read(cx).tabs().iter().position(|t| t == tab).ok_or("document not found")?;
    area.update(cx, |a, cx| a.select(ix, window, cx));
    Ok(())
}

/// 절대 로컬 경로(UNC·장치 거절).
fn local_path(p: &str) -> Result<PathBuf, String> {
    let low = p.replace('/', "\\");
    if low.starts_with("\\\\") || low.starts_with("\\??\\") {
        return Err(format!("'{p}': network and device paths are not allowed"));
    }
    let path = PathBuf::from(p);
    if !path.is_absolute() {
        return Err(format!("'{p}': an absolute path is required"));
    }
    Ok(path)
}

// ───────────────────────── 막힌 경로·바깥 변경 ─────────────────────────

/// 파일에 닿는 도구가 들어가지 않을 경로: 시스템 폴더·자격 증명 폴더·파일(`lumi_filesearch::blocked_paths` — 찾기 창·SQLStudio 와 같은
/// 목록) + MDStudio 자기 설정(설정 파일·AI 대화 기록·공유 대상·스크립트·업데이트·단축키 파일)과 데이터 폴더. 문서 자기 파일(열린 탭의
/// 경로)은 검사하지 않는다 — 에이전트가 고른 경로만 본다.
pub(crate) fn guard(cx: &App) -> md_studio_mcp::paths::PathGuard {
    let mut v = lumi_filesearch::blocked_paths();
    let conf = crate::ext::ext_prefs::config_dir(cx);
    if let Some(p) = lumi_shell::prefs_path(cx) {
        v.push(p);
    }
    for name in ["ai-chats", "ai-chat-history.db", "share", "plugins", "update", crate::ext::keymap_file::FILE_NAME] {
        v.push(conf.join(name));
    }
    v.extend(crate::data_dir());
    md_studio_mcp::paths::PathGuard::new(v)
}

/// 도구 인자 가운데 파일 경로(에이전트가 고른 것).
fn path_args(tool: &str) -> &'static [&'static str] {
    match tool {
        "open_document" => &["path", "markdown_path"],
        "save_document" | "export" | "insert_image" => &["path"],
        "search_files" => &["folder"],
        _ => &[],
    }
}

/// 파일 도구가 닿을 수 있는 폴더(2026-11-13, 유상 판매 전 보강): 탐색기에 연 폴더(작업 폴더) + 열린 문서(저장된 것)의 폴더 +
/// 설정 > MCP 「허용 폴더」. 드라이브 맨 위·홈 폴더 자체·그 윗 폴더에 놓인 문서의 폴더는 저절로 넣지 않는다 — 사용자가 직접 더해야 한다.
pub(crate) fn allowed_roots(cx: &App) -> md_studio_mcp::paths::AllowedRoots {
    let mut v: Vec<PathBuf> = Vec::new();
    if let Some(p) = lumi_shell::app_prefs::<crate::Prefs>(cx) {
        v.extend(p.files.roots.iter().filter(|r| !r.trim().is_empty()).map(PathBuf::from));
    }
    if let Some(area) = AreaHandle::get(cx) {
        // 홈 폴더 자체·그 윗 폴더(`C:\Users`)에 놓인 문서의 폴더도 저절로 넣지 않는다(docs/93 M5 — 홈 전체가 열린다)
        let home = md_studio_scripts::workspace::home_dir();
        for t in area.read(cx).tabs() {
            if let Some(dir) = t.read(cx).user_path().and_then(|p| p.parent().map(Path::to_path_buf))
                && dir.parent().is_some()
                && md_studio_scripts::workspace::usable_root(&dir, home.as_deref())
            {
                v.push(dir);
            }
        }
    }
    v.extend(crate::ext::ext_prefs::ext(cx).mcp.allowed_folders.iter().filter(|r| !r.trim().is_empty()).map(PathBuf::from));
    md_studio_mcp::paths::AllowedRoots::new(v)
}

/// 막힌 경로·허용 폴더 밖을 가리키는 인자는 확인 대화상자 전에 거절한다(막힌 경로가 앞선다 — 그 오류가 더 분명하다).
pub(crate) fn check_paths(tool: &str, a: &J, cx: &App) -> Result<(), String> {
    let keys = path_args(tool);
    if keys.iter().all(|k| arg_str(a, k).is_none()) {
        return Ok(());
    }
    // 네트워크·장치 경로는 **살펴보기 전에** 거절한다 — 막힌 경로인지 보려고 실제 경로를 푸는 것만으로 SMB 접속이 일어나
    // NTLM 해시가 나간다(2026-11-11 검토: 확인 창이 없는 읽기 도구도 이 길을 탄다).
    for k in keys {
        if let Some(p) = arg_str(a, k) {
            local_path(p)?;
        }
    }
    let g = guard(cx);
    for k in keys {
        if let Some(p) = arg_str(a, k) {
            g.check(Path::new(p))?;
        }
    }
    let allowed = allowed_roots(cx);
    for k in keys {
        if let Some(p) = arg_str(a, k) {
            allowed.check(Path::new(p))?;
        }
    }
    Ok(())
}

/// `save_document` 가 문서 자기 파일에 쓸 때(경로 없음 또는 같은 경로) 그 파일이 바깥에서 바뀌었으면 `force` 없이는 거절(원본 McpToolsApp).
pub(crate) fn save_disk_check(a: &J, cx: &App) -> Result<(), String> {
    if a.get("force").and_then(J::as_bool).unwrap_or(false) {
        return Ok(());
    }
    let tab = tab_of(a, cx)?;
    let t = tab.read(cx);
    let Some(own) = t.path() else { return Ok(()) };
    let own_target = arg_str(a, "path").is_none_or(|p| Path::new(p) == own);
    if own_target && crate::ext::mcp_ui::disk_state(t) == md_studio_mcp::Disk::Changed {
        return Err(format!(
            "'{}' was changed outside MDStudio since it was read or saved; saving would replace that change. Ask the user, and pass force=true only if they agree (or reload the file in MDStudio first)",
            // 텍스트팩이면 작업 사본이 아니라 사용자가 연 `.textpack`
            t.user_path().unwrap_or_else(|| own.to_path_buf()).display()
        ));
    }
    Ok(())
}

// ───────────────────────── 서식·조각 목록 ─────────────────────────

/// `list_library` 의 서식·조각(클립아트는 2026-11-12 제거).
pub(crate) fn list_library(kind: &str, query: &str, cx: &App) -> Result<J, String> {
    let q = query.to_lowercase();
    let items: Vec<J> = match kind {
        "template" | "snippet" => {
            let k = if kind == "template" { TplKind::Document } else { TplKind::Snippet };
            crate::templates_ui::load(k, cx)
                .into_iter()
                .filter(|t| t.matches(&q))
                .map(|t| json!({ "name": t.name, "category": t.category, "summary": t.summary, "user": t.user, "tokens": crate::templates_ui::custom_tokens(&t), "blocks": crate::templates_ui::blocks_json(&t) }))
                .collect()
        }
        other => return Err(format!("unknown kind '{other}' (template, snippet)")),
    };
    Ok(json!({ "kind": kind, "items": items }))
}

/// `new_from_template`·`insert_snippet` 의 `values`(사용자 정의 토큰 → 글). 확인 창 **전에** 거절한다 — 규칙은 플러그인
/// `template.new`·`snippet.insert` 와 같은 `tokens::parse_values`(기본 토큰 이름 거절 — 사용자 정보 공유 설정 우회 막기, docs/93).
pub(crate) fn parse_values(a: &J) -> Result<md_studio_files::tokens::Values, String> {
    md_studio_files::tokens::parse_values(a.get("values"), "list_library")
}

/// 결과에 싣는 토큰 쓰임: 채운 것·값이 없어 남은 것·템플릿에 없는 열쇠(반복 블록이 있으면 반복 수 `repeats`).
fn token_report(t: &md_studio_files::templates::Template, values: &md_studio_files::tokens::Values) -> J {
    crate::templates_ui::token_report(t, values)
}

/// 확인 창 **전에** 템플릿·스니펫 호출을 끝까지 검사한다: 이름(없는 템플릿), 값(기본 토큰 이름·틀린 꼴), 블록 구조(짝이 안 맞는
/// `{{#each}}`·`{{#if}}` — 실제로 펼쳐 본다). 사용자가 [확인]을 누른 뒤에야 실패하지 않게(2026-11-20 사용자 지시).
/// 펼친 결과는 버린다 — 확인 뒤 [`run`] 이 그때의 날짜·사용자 정보로 다시 펼친다.
pub(crate) fn template_precheck(tool: &str, a: &J, cx: &App) -> Result<(), String> {
    let kind = match tool {
        "new_from_template" => TplKind::Document,
        "insert_snippet" => TplKind::Snippet,
        _ => return Ok(()),
    };
    let values = parse_values(a)?;
    let t = find_template(kind, arg_str(a, "name").ok_or("name is required")?, cx)?;
    crate::templates_ui::expanded_for_agent(&t, &values, cx).map(|_| ())
}

fn find_template(kind: TplKind, name: &str, cx: &App) -> Result<md_studio_files::templates::Template, String> {
    let all = crate::templates_ui::load(kind, cx);
    md_studio_files::templates::find(&all, name).cloned().ok_or_else(|| format!("'{name}' not found (see list_library)"))
}

// ───────────────────────── 묻지 않는 것(보기) ─────────────────────────

/// 보기 도구(접기·북마크). 모르면 `None`.
pub(crate) fn read(tool: &str, a: &J, window: &mut Window, cx: &mut App) -> Option<Result<J, String>> {
    let r = match tool {
        "fold" => (|| {
            let tab = tab_of(a, cx)?;
            activate(&tab, window, cx)?;
            if let Some(line) = a.get("line").and_then(J::as_u64).filter(|l| *l >= 1) {
                let area = AreaHandle::get(cx).ok_or("no document area")?;
                area.update(cx, |ar, cx| ar.jump_to_line(line as usize - 1, window, cx));
            }
            let id = match arg_str(a, "action").unwrap_or("") {
                "collapse" => "view.fold_current".to_string(),
                "expand" => "view.unfold_current".to_string(),
                "collapse_all" => "view.fold_all".to_string(),
                "expand_all" => "view.unfold_all".to_string(),
                "to_level" => {
                    let lv = a.get("level").and_then(J::as_u64).filter(|l| (1..=6).contains(l)).ok_or("level 1..6 is required")?;
                    format!("view.fold_level_{lv}")
                }
                other => return Err(format!("unknown action '{other}'")),
            };
            lumi_shell::dispatch(cx, &id).map_err(|e| e.to_string())?;
            Ok(json!({ "doc": id_of(&tab), "done": true }))
        })(),
        "bookmark" => (|| {
            let tab = tab_of(a, cx)?;
            activate(&tab, window, cx)?;
            let action = arg_str(a, "action").unwrap_or("");
            if action == "toggle"
                && let Some(l) = a.get("line").and_then(J::as_u64).filter(|l| *l >= 1)
            {
                let area = AreaHandle::get(cx).ok_or("no document area")?;
                area.update(cx, |ar, cx| ar.jump_to_line(l as usize - 1, window, cx));
            }
            let id = match action {
                "toggle" => "go.bookmark_toggle",
                "next" => "go.bookmark_next",
                "previous" => "go.bookmark_prev",
                "clear" => "go.bookmark_clear",
                other => return Err(format!("unknown action '{other}'")),
            };
            lumi_shell::dispatch(cx, id).map_err(|e| e.to_string())?;
            Ok(json!({ "doc": id_of(&tab), "done": true }))
        })(),
        _ => return None,
    };
    Some(r)
}

// ───────────────────────── 확인 뒤(쓰기·실행) ─────────────────────────

/// 확인 창 한 줄. 모르면 `None`.
pub(crate) fn summary(tool: &str, a: &J, doc: &str) -> Option<String> {
    Some(match tool {
        "insert_snippet" => format!("insert snippet '{}' into '{doc}'{}", arg_str(a, "name").unwrap_or(""), values_line(a)),
        "insert_image" => format!("copy image {} next to '{doc}' and insert it", arg_str(a, "path").unwrap_or("")),
        "undo" => format!("{} the last edit in '{doc}'", if a.get("redo").and_then(J::as_bool).unwrap_or(false) { "redo" } else { "undo" }),
        "new_from_template" => format!("new document from template '{}'{}", arg_str(a, "name").unwrap_or(""), values_line(a)),
        "open_url" => format!("open {}", arg_str(a, "url").unwrap_or("")),
        _ => return None,
    })
}

/// 확인 창에 보일 `values`(이름=값, 값은 40자·전체 300자에서 자름). 없으면 빈 글.
fn values_line(a: &J) -> String {
    let Some(obj) = a.get("values").and_then(J::as_object).filter(|o| !o.is_empty()) else { return String::new() };
    let clip = |s: &str, n: usize| if s.chars().count() > n { s.chars().take(n).collect::<String>() + "…" } else { s.to_string() };
    // 목록(반복 블록 값)은 항목 수만
    let shown = |v: &J| match v {
        J::String(s) => s.clone(),
        J::Array(a) => format!("[{} items]", a.len()),
        other => other.to_string(),
    };
    let parts: Vec<String> = obj.iter().map(|(k, v)| format!("{k}={}", clip(&shown(v).replace('\n', " "), 40))).collect();
    format!(" with values: {}", clip(&parts.join(", "), 300))
}

const IMAGE_EXTS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp"];

fn insert_text(tab: &Entity<crate::tab::MdTab>, text: &str, caret: Option<usize>, window: &mut Window, cx: &mut App) -> Result<(), String> {
    // 읽기 전용 탭(보기 > 읽기 전용): 편집기의 읽기 전용은 코드 편집을 막지 않는다 — 여기서 거절(MCP 검토 B2)
    if crate::tab_flags::is_read_only(tab, cx) {
        return Err(crate::ext::mcp_ui::READ_ONLY_REFUSAL.into());
    }
    activate(tab, window, cx)?;
    let editor = tab.read(cx).editor().clone();
    if !editor.read(cx).is_editable() {
        return Err("the document is read-only".into());
    }
    let sel = editor.read(cx).selected_range();
    let text = text.replace("\r\n", "\n");
    let at = sel.start + caret.unwrap_or(text.len()).min(text.len());
    editor.update(cx, |e, cx| {
        e.apply_edits(vec![(sel.clone(), text.clone())], window, cx);
        e.set_selected_range(at..at, cx);
    });
    Ok(())
}

/// 허락된 쓰기·실행(동기). 모르면 `None`.
pub(crate) fn run(tool: &str, a: &J, window: &mut Window, cx: &mut App) -> Option<Result<J, String>> {
    let r = match tool {
        "insert_snippet" => (|| {
            let tab = tab_of(a, cx)?;
            let t = find_template(TplKind::Snippet, arg_str(a, "name").ok_or("name is required")?, cx)?;
            let values = parse_values(a)?;
            let (text, caret) = crate::templates_ui::expanded_for_agent(&t, &values, cx)?;
            insert_text(&tab, &text, caret, window, cx)?;
            Ok(json!({ "doc": id_of(&tab), "inserted": text.chars().count(), "tokens": token_report(&t, &values) }))
        })(),
        "insert_image" => (|| {
            let tab = tab_of(a, cx)?;
            let doc = tab.read(cx).path().map(Path::to_path_buf).ok_or("save the document first (the image goes next to it)")?;
            let src = local_path(arg_str(a, "path").ok_or("path is required")?)?;
            let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if !IMAGE_EXTS.contains(&ext.as_str()) {
                return Err(format!("'{}': not an image ({})", src.display(), IMAGE_EXTS.join(", ")));
            }
            let data = std::fs::read(&src).map_err(|e| format!("'{}': {e}", src.display()))?;
            let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let d = image::save_bytes(Some(&doc), &name, &data, arg_str(a, "alt").unwrap_or(""), "image").map_err(|e| format!("{e:?}"))?;
            insert_text(&tab, &d.markdown(), None, window, cx)?;
            Ok(json!({ "doc": id_of(&tab), "path": d.relative }))
        })(),
        "undo" => (|| {
            let tab = tab_of(a, cx)?;
            if crate::tab_flags::is_read_only(&tab, cx) {
                return Err(crate::ext::mcp_ui::READ_ONLY_REFUSAL.into());
            }
            activate(&tab, window, cx)?;
            // 실행 취소는 초점 편집기에 걸린다 — 확인 창이 막 닫혀 초점이 돌아오기 전일 수 있어 그 탭 편집기에 먼저 초점
            let editor = tab.read(cx).editor().clone();
            editor.update(cx, |e, cx| e.focus(window, cx));
            let id = if a.get("redo").and_then(J::as_bool).unwrap_or(false) { "edit.redo" } else { "edit.undo" };
            lumi_shell::dispatch(cx, id).map_err(|e| e.to_string())?;
            Ok(json!({ "doc": id_of(&tab), "queued": true }))
        })(),
        "new_from_template" => (|| {
            let t = find_template(TplKind::Document, arg_str(a, "name").ok_or("name is required")?, cx)?;
            let values = parse_values(a)?;
            let (text, caret) = crate::templates_ui::expanded_for_agent(&t, &values, cx)?;
            let title = arg_str(a, "title").map(str::trim).filter(|s| !s.is_empty());
            let stem = title.map_or_else(|| if t.save_as.is_empty() { t.name.clone() } else { t.save_as.clone() }, str::to_string);
            let name = md_studio_files::names::with_md_ext(&md_studio_files::names::safe_file_stem(&stem));
            let area = AreaHandle::get(cx).ok_or("no document area")?;
            area.update(cx, |ar, cx| ar.new_from_text(text, name, caret, window, cx));
            let tab = area.read(cx).active_tab().ok_or("no document")?;
            Ok(json!({ "doc": id_of(&tab), "tokens": token_report(&t, &values) }))
        })(),
        _ => return None,
    };
    Some(r)
}

// ───────────────────────── 배경 작업 ─────────────────────────

/// Pandoc 형식 → 확장자. `docx` 는 넣지 않는다 — 내장 내보내기(`modules/export/src/docx.rs`)가 Pandoc 없이 한다(MCP 검토 B3).
fn pandoc_ext(format: &str) -> Option<&'static str> {
    Some(match format {
        "odt" => "odt",
        "epub" => "epub",
        "rtf" => "rtf",
        "latex" => "tex",
        "rst" => "rst",
        "asciidoc" => "adoc",
        "org" => "org",
        "ipynb" => "ipynb",
        _ => return None,
    })
}

/// `render_picture`: 다이어그램(mermaid·dot)이나 수식(TeX)을 PNG 로 구워 base64 로 돌려준다(읽기 — 문서를 바꾸지 않는다).
/// 굽기는 배경 스레드에서. 그림이 너무 크면(2 MB 넘는 PNG) 거절한다.
fn render_tool(a: J, reply: Reply, cx: &mut App) {
    use base64::Engine as _;
    const MAX_PNG: usize = 2 * 1024 * 1024;
    let kind = arg_str(&a, "kind").unwrap_or("").trim().to_ascii_lowercase();
    let source = arg_str(&a, "source").unwrap_or("").replace("\r\n", "\n");
    if source.trim().is_empty() {
        let _ = reply.send(Err("source is required".into()));
        return;
    }
    let dark = a.get("dark").and_then(J::as_bool).unwrap_or(false);
    let display = a.get("display").and_then(J::as_bool).unwrap_or(true);
    let task = cx.background_spawn(async move {
        let pic = match kind.as_str() {
            "math" | "tex" | "latex" => {
                let color = if dark { [0xe6, 0xe6, 0xe6] } else { [0x20, 0x20, 0x20] };
                md_studio_render::math_png(&source, &md_studio_render::MathOptions { display, color, ..Default::default() })
            }
            other => match md_studio_render::diagram_kind(other) {
                Some(k) => md_studio_render::diagram_png(k, &source, &md_studio_render::DiagramOptions { dark, ..Default::default() }),
                None => return Err("kind must be mermaid, dot (graphviz) or math".to_string()),
            },
        }
        .map_err(|e| format!("could not render: {e}"))?;
        if pic.png.len() > MAX_PNG {
            return Err(format!("the picture is too large ({} KB)", pic.png.len() / 1024));
        }
        Ok(json!({ "format": "png", "width": pic.width.round() as u32, "height": pic.height.round() as u32, "bytes": pic.png.len(), "png_base64": base64::engine::general_purpose::STANDARD.encode(&pic.png) }))
    });
    answer(reply, task, None, cx);
}

/// 배경 일을 기다려 답한다. 서버가 더 기다리지 않으면(클라이언트의 `notifications/cancelled`·끊김 → 답 통로가 버려짐) `stop` 을 불러
/// 일을 멈추고 답하지 않는다.
fn answer(reply: Reply, task: Task<Result<J, String>>, stop: Option<Box<dyn FnOnce() + Send>>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let done = {
            let exec = cx.background_executor().clone();
            let reply = &reply;
            let watch = async move {
                while !reply.is_closed() {
                    exec.timer(std::time::Duration::from_millis(100)).await;
                }
            };
            match futures::future::select(Box::pin(task), Box::pin(watch)).await {
                futures::future::Either::Left((r, _)) => Some(r),
                futures::future::Either::Right(_) => None,
            }
        };
        match done {
            Some(r) => cx.update(|cx| crate::ext::mcp_tools_app::finish(reply, r, cx)),
            None => {
                log::info!("MCP 배경 도구: 클라이언트가 취소함 — 멈춘다");
                if let Some(stop) = stop {
                    stop();
                }
            }
        }
    })
    .detach();
}

/// 시험이 주소 받기를 갈아 끼운다(실제 네트워크·브라우저 없이): 주소 → (제목, 마크다운).
#[cfg(test)]
pub(crate) struct UrlFetchForTest(pub std::rc::Rc<dyn Fn(&str) -> Result<(String, String), String>>);
#[cfg(test)]
impl Global for UrlFetchForTest {}

// ───────────────────────── 열기(변환 열기·묶음) ─────────────────────────

/// 탭 영역에서 그 경로(묶음이면 묶음 경로)를 쥔 탭.
fn tab_with_path(p: &Path, cx: &App) -> Option<Entity<crate::tab::MdTab>> {
    let area = AreaHandle::get(cx)?;
    let a = area.read(cx);
    a.tabs().iter().find(|t| t.read(cx).user_path().is_some_and(|q| q == p) || t.read(cx).path().is_some_and(|q| q == p)).cloned()
}

/// 열기를 걸고, 탭이 생기면(늦은 읽기·「여는 중」 줄 포함, 30초까지) 그 번호로 답한다.
fn open_and_answer(path: PathBuf, extra: J, reply: Reply, window: &mut Window, cx: &mut App) {
    let Some(area) = AreaHandle::get(cx) else {
        let _ = reply.send(Err("no document area".into()));
        return;
    };
    // AI 에이전트가 연 파일은 플러그인 이벤트 `document.opened` 를 내지 않는다(문서 속 지시로 스크립트를 돌리는 길)
    crate::ext::scripts_host::suppress(cx, |cx| area.update(cx, |ar, cx| ar.open_paths(vec![path.clone()], window, cx)));
    let key = md_studio_files::bundle::folder_bundle_of(&path).unwrap_or(path);
    window
        .spawn(cx, async move |cx| {
            let start = std::time::Instant::now();
            loop {
                let found = cx.update(|_, cx| tab_with_path(&key, cx).map(|t| id_of(&t))).ok().flatten();
                if let Some(id) = found {
                    let mut out = json!({ "doc": id });
                    if let (Some(o), Some(e)) = (out.as_object_mut(), extra.as_object()) {
                        o.extend(e.clone());
                    }
                    let _ = cx.update(|_, cx| crate::ext::mcp_tools_app::finish(reply, Ok(out), cx));
                    return;
                }
                if reply.is_closed() {
                    return;
                }
                let busy = cx.update(|_, cx| AreaHandle::get(cx).is_some_and(|a| a.read(cx).is_opening())).unwrap_or(false);
                if !busy || start.elapsed() > std::time::Duration::from_secs(30) {
                    let _ = reply.send(Err(format!("could not open '{}'", key.display())));
                    return;
                }
                cx.background_executor().timer(std::time::Duration::from_millis(50)).await;
            }
        })
        .detach();
}

/// `open_document`(원본 `ToolOpenDocument` → `OpenDocument(path, markdown_path, overwrite)`): 마크다운·글·묶음은 그대로 열고,
/// 아래한글·Word·PDF·엑셀(+ Pandoc 이 있으면 그 갈래)은 `.md` 로 바꿔 연다 — `markdown_path` 또는 같은 폴더 같은 이름, 있는 파일은
/// `overwrite` 일 때만 바꾼다. 암호 문서는 거절(묻는 창을 띄우지 않는다 — 에이전트 호출이 붙잡힌다).
pub(crate) fn open_document(a: J, reply: Reply, window: &mut Window, cx: &mut App) {
    let fail = |reply: Reply, e: String| {
        let _ = reply.send(Err(e));
    };
    let path = match arg_str(&a, "path").ok_or_else(|| "path is required".to_string()).and_then(|p| local_path(p)) {
        Ok(p) => p,
        Err(e) => return fail(reply, e),
    };
    if !md_studio_files::bundle::doc_exists(&path) && !path.is_file() {
        return fail(reply, format!("'{}' does not exist", path.display()));
    }
    // 그대로 여는 것(마크다운·글·묶음 — 폴더 묶음 포함)
    if path.is_dir() || crate::hwp_import::is_document(&path) {
        if path.is_dir() && md_studio_files::bundle::kind_of(&path) == md_studio_files::bundle::Kind::None {
            return fail(reply, format!("'{}' is a folder, not a document", path.display()));
        }
        return open_and_answer(path, json!({}), reply, window, cx);
    }
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => return fail(reply, format!("'{}': {e}", path.display())),
    };
    let kind = md_studio_export::doc_import::sniff(&bytes);
    let pandoc = if kind == md_studio_export::doc_import::DocKind::Unknown {
        match (md_studio_export::pandoc::reader_for(&path), crate::export::pandoc_in(cx)) {
            (Some(_), Some(exe)) => Some(exe),
            (Some(_), None) => return fail(reply, format!("'{}' needs Pandoc to convert, and Pandoc is not installed (Settings > External tools)", path.display())),
            // 모르는 이진 문서가 아니면 글로 연다(원본 열기 대화상자와 같다)
            (None, _) => return open_and_answer(path, json!({}), reply, window, cx),
        }
    } else {
        None
    };
    // 바꾼 .md 를 둘 자리
    let target = match arg_str(&a, "markdown_path") {
        Some(m) => match local_path(m) {
            Ok(t) if t.extension().and_then(|e| e.to_str()).is_some_and(|e| ["md", "markdown"].iter().any(|x| x.eq_ignore_ascii_case(e))) => t,
            Ok(t) => return fail(reply, format!("'{}': markdown_path must end with .md", t.display())),
            Err(e) => return fail(reply, e),
        },
        None => path.with_extension("md"),
    };
    let overwrite = a.get("overwrite").and_then(J::as_bool).unwrap_or(false);
    if target.exists() && !overwrite {
        return fail(
            reply,
            format!("a file already exists where the converted Markdown would go: {} — pass markdown_path for another place or overwrite=true", target.display()),
        );
    }
    if tab_with_path(&target, cx).is_some() {
        return fail(reply, format!("'{}' is open in another tab; close it first or pass another markdown_path", target.display()));
    }
    if !target.parent().is_some_and(Path::is_dir) {
        return fail(reply, format!("the folder for '{}' does not exist", target.display()));
    }
    let name = target.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let assets = target.with_file_name(format!("{name}.assets"));
    let prefix = format!("{name}.assets/");
    let out = target.clone();
    let src = path.clone();
    let task = cx.background_spawn(async move {
        match pandoc {
            Some(exe) => {
                md_studio_export::pandoc::import(&exe, &src, &out, Some(&format!("{name}.assets"))).map_err(|e| format!("pandoc: {e:?}"))?;
                Ok(0usize)
            }
            None => {
                use md_studio_export::doc_import::DocError;
                let parsed = md_studio_export::contained(|| md_studio_export::doc_import::to_markdown_with_password(&bytes, Some(&assets), &prefix, ""))?;
                let (_, r) = parsed.map_err(|e| match e {
                    DocError::Locked => "the file is password-protected; open it in MDStudio (File > Open) to enter the password".to_string(),
                    DocError::Distribution => "distribution-protected Hangul documents cannot be converted".to_string(),
                    e => e.to_string(),
                })?;
                lumi_atomic::atomic_write(&out, r.markdown.as_bytes()).map_err(|e| e.to_string())?;
                Ok(r.images)
            }
        }
    });
    window
        .spawn(cx, async move |cx| {
            let r: Result<usize, String> = task.await;
            // 변환하는 사이 클라이언트가 취소했으면 탭을 열지 않는다(바꾼 .md 는 남는다)
            if reply.is_closed() {
                log::info!("MCP open_document: 클라이언트가 취소함 — 열지 않는다");
                return;
            }
            let _ = cx.update(|window, cx| match r {
                Ok(images) => open_and_answer(target.clone(), json!({ "converted_from": path.display().to_string(), "markdown_path": target.display().to_string(), "images": images }), reply, window, cx),
                Err(e) => {
                    let _ = reply.send(Err(e));
                }
            });
        })
        .detach();
}

/// 배경 도구(`is_async` 가 참인 것). 쓰기·실행류는 확인 뒤에만 불린다.
pub(crate) fn run_async(tool: &str, a: J, reply: Reply, window: &mut Window, cx: &mut App) {
    match tool {
        "search_files" => {
            let folder = arg_str(&a, "folder").map(str::to_string).or_else(|| lumi_shell::app_prefs::<crate::Prefs>(cx).and_then(|p| p.files.roots.first().cloned()));
            let Some(folder) = folder.filter(|f| !f.is_empty()) else {
                let _ = reply.send(Err("no folder: pass folder or open one in the explorer".into()));
                return;
            };
            let root = match local_path(&folder) {
                Ok(p) if p.is_dir() => p,
                Ok(p) => {
                    let _ = reply.send(Err(format!("'{}' is not a folder", p.display())));
                    return;
                }
                Err(e) => {
                    let _ = reply.send(Err(e));
                    return;
                }
            };
            let max = a.get("max_results").and_then(J::as_u64).unwrap_or(200).clamp(1, 1000) as usize;
            let g = guard(cx);
            let mut req = lumi_filesearch::Request {
                roots: vec![root],
                query: arg_str(&a, "query").unwrap_or("").to_string(),
                mode: lumi_filesearch::Mode::Content,
                blocked: g.blocked().to_vec(),
                ..Default::default()
            };
            req.options.regex = a.get("regex").and_then(J::as_bool).unwrap_or(false);
            req.options.case_sensitive = a.get("case_sensitive").and_then(J::as_bool).unwrap_or(false);
            req.options.whole_word = a.get("whole_word").and_then(J::as_bool).unwrap_or(false);
            req.options.include = arg_str(&a, "glob").unwrap_or("").to_string();
            req.limits.max_matches = max;
            let gens = lumi_filesearch::Generations::new();
            let ticket = gens.next();
            let task = cx.background_spawn(async move { search_files(&req, &ticket, max, &g) });
            answer(reply, task, Some(Box::new(move || gens.cancel())), cx);
        }
        "find_files" => {
            let query = arg_str(&a, "query").unwrap_or("").trim().to_string();
            let max = a.get("max_results").and_then(J::as_u64).unwrap_or(100).clamp(1, 1000) as u32;
            let g = guard(cx);
            let allowed = allowed_roots(cx);
            let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let flag = stop.clone();
            let task = cx.background_spawn(async move { find_files(&query, max, &g, &allowed, &|| flag.load(std::sync::atomic::Ordering::SeqCst)) });
            answer(reply, task, Some(Box::new(move || stop.store(true, std::sync::atomic::Ordering::SeqCst))), cx);
        }
        "open_url" => {
            let url = arg_str(&a, "url").unwrap_or("").trim().to_string();
            #[cfg(test)]
            if let Some(fetch) = cx.try_global::<UrlFetchForTest>().map(|f| f.0.clone()) {
                let r = if md_studio_export::article::allowed_hosts(&url).is_empty() {
                    Err(lumi_i18n::t!("export.url.bad"))
                } else {
                    fetch(&url).map(|(title, md)| {
                        crate::export::web::new_document(&title, &md, window, cx);
                        json!({ "opened": true, "title": title })
                    })
                };
                crate::ext::mcp_tools_app::finish(reply, r, cx);
                return;
            }
            crate::export::web::fetch_to_document(url, window, cx, Box::new(move |r, cx| {
                crate::ext::mcp_tools_app::finish(reply, r.map(|title| json!({ "opened": true, "title": title })), cx);
            }));
        }
        "export" if builtin_kind(arg_str(&a, "format").unwrap_or("")).is_some() => {
            // 내장 형식: 문서 사본만 여기(UI)서 뜨고, 짓기·쓰기는 배경에서. 끝나면 MCP 답으로
            let r = (|| {
                let tab = tab_of(&a, cx)?;
                let format = arg_str(&a, "format").unwrap_or("");
                let kind = builtin_kind(format).ok_or("unknown format")?;
                let path = crate::ext::mcp_tools_app::check_path(arg_str(&a, "path").ok_or("path is required")?, &[format])?;
                if path.exists() && !a.get("overwrite").and_then(J::as_bool).unwrap_or(false) {
                    return Err(format!("'{}' exists; pass overwrite=true to replace it", path.display()));
                }
                let t = tab.read(cx);
                let doc = crate::export::DocSnapshot {
                    text: md_studio_document::normalize_to_lf(t.editor().read(cx).value().as_ref()),
                    title: t.title(),
                    path: t.path().map(Path::to_path_buf),
                    math: crate::media_prefs::export_math(cx),
                    // 작성자(문서 속성)도 「AI 앱에 사용자 정보 제공」이 켜져 있을 때만 — 조각·서식 토큰과 같은 규칙(docs/93 재점검 1)
                    author: if crate::ext::ext_prefs::ext(cx).mcp.share_user_info { crate::export::author(cx) } else { String::new() },
                };
                Ok((kind, doc, path))
            })();
            match r {
                Err(e) => {
                    let _ = reply.send(Err(e));
                }
                Ok((kind, doc, path)) => {
                    let task = cx.background_spawn(async move { export_builtin_job(kind, &doc, &path) });
                    answer(reply, task, None, cx);
                }
            }
        }
        "export" => {
            let r = (|| {
                let tab = tab_of(&a, cx)?;
                let format = arg_str(&a, "format").unwrap_or("");
                let ext = pandoc_ext(format).ok_or_else(|| format!("unknown format '{format}'"))?;
                let path = local_path(arg_str(&a, "path").ok_or("path is required")?)?;
                if !path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
                    return Err(format!("'{}': the extension must be .{ext} for {format}", path.display()));
                }
                if path.exists() && !a.get("overwrite").and_then(J::as_bool).unwrap_or(false) {
                    return Err(format!("'{}' exists; pass overwrite=true to replace it", path.display()));
                }
                let exe = crate::export::pandoc().ok_or("Pandoc is not installed")?;
                let t = tab.read(cx);
                let text = md_studio_document::normalize_to_lf(t.editor().read(cx).value().as_ref());
                let dir = t.path().and_then(|p| p.parent()).map(Path::to_path_buf);
                Ok((exe, text, path, dir))
            })();
            match r {
                Err(e) => {
                    let _ = reply.send(Err(e));
                }
                Ok((exe, text, path, dir)) => {
                    let task = cx.background_spawn(async move {
                        md_studio_export::pandoc::export(&exe, &text, &path, dir.as_deref())
                            .map(|_| json!({ "path": path.display().to_string() }))
                            .map_err(|e| format!("pandoc: {e:?}"))
                    });
                    answer(reply, task, None, cx);
                }
            }
        }
        "render_picture" => render_tool(a, reply, cx),
        other => {
            let _ = reply.send(Err(format!("'{other}' is not available in MDStudio")));
        }
    }
}

fn search_files(req: &lumi_filesearch::Request, ticket: &lumi_filesearch::Ticket, max: usize, guard: &md_studio_mcp::paths::PathGuard) -> Result<J, String> {
    lumi_filesearch::check(req).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let mut truncated = false;
    let summary = lumi_filesearch::run(req, ticket, &mut |ev| {
        if let lumi_filesearch::Event::Files(files) = ev {
            // 찾기 엔진이 막힌 경로 아래로 들어가지 않지만, 링크 등으로 돌아 나온 결과도 한 번 더 거른다
            for f in files.into_iter().filter(|f| !guard.is_blocked(&f.path)) {
                for l in f.lines {
                    if out.len() >= max {
                        truncated = true;
                        return;
                    }
                    out.push(json!({ "path": f.path.display().to_string(), "line": l.line, "column": l.column, "text": l.preview }));
                }
            }
        }
    });
    if matches!(summary.stop, lumi_filesearch::Stop::Cancelled) {
        return Err(md_studio_mcp::CANCELLED.into());
    }
    Ok(json!({ "matches": out, "truncated": truncated }))
}

/// 허용 폴더 밖 결과를 거른 뒤에도 `max` 개를 채울 수 있게 색인에서 받을 개수(넉넉히, 상한 있음).
fn find_fetch(max: u32) -> u32 {
    max.saturating_mul(10).clamp(max, 5000)
}

fn find_files(query: &str, max: u32, guard: &md_studio_mcp::paths::PathGuard, allowed: &md_studio_mcp::paths::AllowedRoots, cancel: &dyn Fn() -> bool) -> Result<J, String> {
    if query.is_empty() {
        return Err("query is required".into());
    }
    let client = lumi_everything::Client::new();
    if !client.status().is_ready() {
        return Err("Everything is not running (find_files needs the Everything index on Windows; use search_files for a folder)".into());
    }
    let q = lumi_everything::Query { text: query.to_string(), max_results: Some(find_fetch(max)), ..Default::default() };
    let r = client.search(&q, cancel).map_err(|e| format!("{e:?}"))?;
    Ok(found_files(&r, max, guard, allowed))
}

/// 색인 결과를 거른다(2026-11-13): 허용 폴더(`allowed_roots`) 안만 경로를 보이고, 밖은 개수만 알린다(경로는 모델에 보내지 않는다) —
/// 예전에는 디스크 전체의 파일 이름이 모델에 나갔다. 시스템·자격 증명 폴더 안 파일은 셈에도 넣지 않는다(있다는 것도 알리지 않는다).
fn found_files(r: &lumi_everything::Results, max: u32, guard: &md_studio_mcp::paths::PathGuard, allowed: &md_studio_mcp::paths::AllowedRoots) -> J {
    let mut files = Vec::new();
    let (mut inside, mut outside) = (0usize, 0usize);
    for i in &r.items {
        if !allowed.allows_listed(&i.path) {
            if !guard.is_blocked_listed(&i.path) {
                outside += 1;
            }
            continue;
        }
        if guard.is_blocked(&i.path) {
            continue;
        }
        inside += 1;
        if files.len() < max as usize {
            files.push(json!({ "path": i.path.display().to_string(), "folder": i.is_folder, "size": i.size }));
        }
    }
    // 색인이 받은 것보다 더 찾았으면(넉넉히 받은 범위 밖) 허용 폴더 안에도 더 있을 수 있다
    let truncated = inside > files.len() || (r.total as usize) > r.items.len();
    let mut out = json!({ "total": inside, "files": files, "truncated": truncated });
    if outside > 0 {
        out["outside_allowed_folders"] = json!(outside);
        out["note"] = json!(format!(
            "{outside} more match(es) are outside the folders MDStudio lets AI tools use and were left out (their paths are not shown). \
             To include them, ask the user to open that folder in MDStudio's explorer or add it under Settings > MCP > Allowed folders"
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn pandoc_formats_map_to_extensions() {
        assert_eq!(pandoc_ext("latex"), Some("tex"));
        assert_eq!(pandoc_ext("asciidoc"), Some("adoc"));
        assert_eq!(pandoc_ext("pdf"), None);
        // docx 는 내장 내보내기(Pandoc 없이) — 배경 Pandoc 갈래로 가면 안 된다(MCP 검토 B3)
        assert_eq!(pandoc_ext("docx"), None);
        assert!(builtin_kind("docx").is_some() && builtin_kind("odt").is_none());
        // 아래한글 내보내기는 숨긴 동안 MCP 형식도 아니다(Pandoc 갈래로도 가지 않는다 — 모르는 형식으로 거절)
        for f in ["hwp", "hwpx"] {
            assert_eq!(builtin_kind(f).is_some(), crate::export::HANCOM_EXPORT, "{f}");
            assert_eq!(pandoc_ext(f), None, "{f}");
        }
        // 내보내기는 형식과 상관없이 배경(2026-11-13): 내장 형식도 UI 스레드에서 짓지 않는다
        for f in ["docx", "odt", "html", "pdf", "hwp", "hwpx"] {
            assert!(is_async("export", &json!({ "format": f })), "{f}");
        }
    }

    /// find_files 거르기(2026-11-13): 허용 폴더 안만 경로를 보이고, 밖은 개수와 안내만(경로 없음), 막힌 폴더는 셈에도 없다. max 로 자르면 truncated.
    #[test]
    fn find_files_shows_only_allowed_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(tmp.path()).unwrap();
        let base = PathBuf::from(real.to_string_lossy().trim_start_matches(r"\\?\").to_string());
        let (work, other, secret) = (base.join("work"), base.join("other"), base.join("secret"));
        for d in [&work, &other, &secret] {
            std::fs::create_dir_all(d).unwrap();
        }
        let item = |p: PathBuf| lumi_everything::Item { name: String::new(), path: p, size: Some(1), modified: None, attributes: None, is_folder: false, is_root: false };
        let r = lumi_everything::Results {
            total: 5,
            offset: 0,
            items: vec![item(work.join("a.md")), item(other.join("비밀 계획.md")), item(work.join("b.md")), item(secret.join("key.md")), item(other.join("c.md"))],
        };
        let allowed = md_studio_mcp::paths::AllowedRoots::new([work.clone()]);
        let guard = md_studio_mcp::paths::PathGuard::new([secret.clone()]);
        let v = found_files(&r, 10, &guard, &allowed);
        let files: Vec<String> = v["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap().to_string()).collect();
        assert_eq!(files, [work.join("a.md").display().to_string(), work.join("b.md").display().to_string()]);
        assert_eq!((v["total"].as_u64(), v["truncated"].as_bool()), (Some(2), Some(false)));
        assert_eq!(v["outside_allowed_folders"].as_u64(), Some(2), "막힌 폴더는 세지 않는다");
        let s = v.to_string();
        assert!(s.contains("Settings > MCP > Allowed folders") && s.contains("outside the folders"), "{s}");
        assert!(!s.contains("비밀") && !s.contains("other") && !s.contains("secret"), "밖 경로는 보이지 않는다: {s}");
        // max 로 자름
        let v = found_files(&r, 1, &guard, &allowed);
        assert_eq!((v["files"].as_array().unwrap().len(), v["total"].as_u64(), v["truncated"].as_bool()), (1, Some(2), Some(true)));
        // 밖이 없으면 안내도 없다
        let v = found_files(&lumi_everything::Results { total: 1, offset: 0, items: vec![item(work.join("a.md"))] }, 10, &guard, &allowed);
        assert!(v.get("note").is_none() && v.get("outside_allowed_folders").is_none(), "{v}");
        assert_eq!(find_fetch(100), 1000);
        assert_eq!(find_fetch(1000), 5000);
        assert_eq!(find_fetch(1), 10);
    }

    /// 내장 내보내기 배경 일: UI 없이 문서 사본만으로 파일을 짓고 쓴다(배경 스레드에서 돌려도 된다).
    #[test]
    fn builtin_export_job_runs_off_the_ui_thread() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("out.html");
        let doc = crate::export::DocSnapshot { text: "# 제목\n\n본문\n".into(), title: "t".into(), path: None, math: Default::default(), author: String::new() };
        let p = path.clone();
        let r = std::thread::spawn(move || export_builtin_job(builtin_kind("html").unwrap(), &doc, &p)).join().unwrap().unwrap();
        assert_eq!(r["path"], path.display().to_string());
        assert!(r["bytes"].as_u64().unwrap() > 0);
        assert!(std::fs::read_to_string(&path).unwrap().contains("본문"));
    }

    #[test]
    fn local_paths_only() {
        assert!(local_path(r"\\server\share\a.png").is_err());
        assert!(local_path("relative.png").is_err());
    }

    #[test]
    fn content_search_finds_lines() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a.md"), "첫 줄\n찾을 말 여기\n").unwrap();
        let req = lumi_filesearch::Request { roots: vec![tmp.path().to_path_buf()], query: "찾을".into(), mode: lumi_filesearch::Mode::Content, ..Default::default() };
        let ticket = lumi_filesearch::Generations::new().next();
        let r = search_files(&req, &ticket, 10, &Default::default()).unwrap();
        assert_eq!(r["matches"].as_array().unwrap().len(), 1, "{r}");
        assert_eq!(r["matches"][0]["line"], 2);
    }

    #[test]
    fn every_more_tool_is_in_the_catalog() {
        for t in MORE_TOOLS {
            assert!(md_studio_mcp::catalog::find(t).is_some(), "{t}");
        }
    }
}
