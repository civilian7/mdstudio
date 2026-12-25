//! 새 문서 템플릿·스니펫 쓰기(원본 `LumiMD.TemplateForm`). 목록 규칙은 `md_studio_files::templates`, 토큰 채우기는
//! `md_studio_files::tokens::expand`(서식·조각이 같은 규칙).
//!
//! - 배포본: 실행 파일 옆 `data/templates|snippets/<언어>`(개발 중에는 `apps/md-studio/resources/…`).
//!   사용자 것: 설정 폴더 `templates`·`snippets`(같은 상대 경로면 사용자 것이 이긴다). 사용자 폴더는 「폴더 열기」 때 만든다.
//! - 서식 = 새 문서 탭(제안 이름은 `saveAs`, 없으면 서식 이름), 조각 = 지금 커서 자리에 끼운다. `{{커서}}` 자리에 캐럿.
//! - 고르는 창과 관리 창은 한 창이다(2026-11-14, `manage::template_manager`). 여기는 목록 읽기·토큰 채우기·적용·명령 등록.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_files::templates::{self, Kind, Template};
use gpui_kit::component::notification::Notification;
use md_studio_files::tokens::{self, Values};

use crate::area::AreaHandle;
use crate::prefs::Prefs;

gpui_kit::actions!(md_templates, [NewFromTemplate, InsertSnippetFile, OpenTemplateFolder]);

fn root_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Document => "templates",
        Kind::Snippet => "snippets",
    }
}

/// 배포본 뿌리(언어 폴더까지).
fn shipped_dir(kind: Kind) -> Option<PathBuf> {
    let lang = lumi_i18n::global().locale();
    let name = root_name(kind);
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("data").join(name)));
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources").join(name);
    [exe, Some(dev)].into_iter().flatten().find_map(|root| templates::lang_dir(&root, &lang))
}

/// 사용자 뿌리(설정 폴더 아래).
fn user_dir(kind: Kind, cx: &App) -> Option<PathBuf> {
    lumi_shell::prefs_path(cx).and_then(|p| p.parent().map(|d| d.join(root_name(kind))))
}

pub(crate) fn load(kind: Kind, cx: &App) -> Vec<Template> {
    // 숨긴 배포본(서식 관리 창의 `.hidden`, 묶음 I)은 뺀다
    let mk = match kind {
        Kind::Document => md_studio_manage::templates::Kind::Document,
        Kind::Snippet => md_studio_manage::templates::Kind::Snippet,
    };
    templates::load(shipped_dir(kind).as_deref(), user_dir(kind, cx).as_deref(), &crate::manage::template_manager::hidden(mk, cx))
}

/// 본문을 읽고 토큰을 채운다. (글, 캐럿) — 값을 묻지 않는 길(자동 완성). 사용자 정의 토큰·블록 태그는 그대로 남는다.
pub(crate) fn expanded(t: &Template, cx: &App) -> Option<(String, Option<usize>)> {
    let body = templates::body(t)?;
    let (lang, now) = (lumi_i18n::global().locale(), chrono::Local::now().naive_local());
    let e = tokens::expand(&body, "", now, &user_info(cx), &lang);
    Some(realigned(e.text, e.caret))
}

/// 사람 길의 채운 결과: 글·캐럿과 짝이 맞지 않아 글 그대로 둔 블록 태그(알림용).
pub(crate) struct Filled {
    pub text: String,
    pub caret: Option<usize>,
    pub issues: Vec<tokens::BlockIssue>,
}

/// 사용자가 값 입력 창에 적은 값으로 사용자 정의 토큰·블록까지 채운다(빈 값은 `template_values::open` 가 빼서 넘긴다 — 그 토큰은
/// 남고 블록은 거짓·0번). 본문을 못 읽으면 `None`, 결과가 너무 크면 `Some(Err)`.
pub(crate) fn expanded_with(t: &Template, values: &Values, cx: &App) -> Option<Result<Filled, tokens::FillError>> {
    let body = templates::body(t)?;
    Some(fill_body(&body, Some(user_info(cx)), values, false).map(|e| {
        let (text, caret) = realigned(e.text, e.caret);
        Filled { text, caret, issues: e.issues }
    }))
}

fn user_info(cx: &App) -> md_studio_files::tokens::UserInfo {
    lumi_shell::app_prefs::<Prefs>(cx).map(|p| p.ext.user.info()).unwrap_or_default()
}

fn fill_body(body: &str, user: Option<tokens::UserInfo>, values: &Values, strict: bool) -> Result<tokens::Expanded, tokens::FillError> {
    let (lang, now) = (lumi_i18n::global().locale(), chrono::Local::now().naive_local());
    if strict { tokens::fill_strict(body, "", now, user.as_ref(), &lang, values) } else { tokens::fill(body, "", now, user.as_ref(), &lang, values) }
}

/// AI(MCP `insert_snippet`·`new_from_template`, 앱 안 에이전트도 같은 도구)가 부른 펼치기: 설정 > MCP 「AI 앱에 사용자 정보 제공」이
/// 꺼져 있으면 `{{작성자}}`·`{{소속}}`·`{{이메일}}` 을 빈 값으로 둔다. 채워 넣으면 `get_user_info` 를 막아도 AI 가 문서 읽기로
/// 이름·소속·이메일(이름이 비었으면 OS 계정 이름)을 얻는다(docs/93 재점검 1). `values` 는 사용자 정의 토큰만 채운다 — 기본 토큰
/// 이름은 `tokens::fill` 이 받지 않으므로 값으로 작성자·이메일을 덮어 이 설정을 우회할 수 없다(호출 전 `mcp_tools_more::parse_values`
/// 가 거절도 한다 — 반복 항목 필드도 같다). 블록 태그 짝이 맞지 않거나 결과가 너무 크면 줄 번호와 함께 `Err`.
pub(crate) fn expanded_for_agent(t: &Template, values: &Values, cx: &App) -> Result<(String, Option<usize>), String> {
    let share = lumi_shell::app_prefs::<Prefs>(cx).is_some_and(|p| p.ext.mcp.share_user_info);
    let body = templates::body(t).ok_or_else(|| format!("'{}' cannot be read", t.name))?;
    let e = fill_body(&body, share.then(|| user_info(cx)), values, true).map_err(|e| format!("'{}': {e}", t.name))?;
    Ok(realigned(e.text, e.caret))
}

/// 플러그인(`template.*`·`snippet.insert`)에 넘길 자료: 메뉴·MCP 와 같은 폴더·숨김 목록, 사용자 정보는 MCP 와 같은 설정
/// 「AI 앱에 사용자 정보 제공」이 켜져 있을 때만(꺼져 있으면 `None` → 빈 값, docs/93). 목록은 스크립트가 처음 쓸 때 읽는다.
pub(crate) fn plugin_library(cx: &App) -> md_studio_scripts::templates::Library {
    let source = |kind: Kind| {
        let mk = match kind {
            Kind::Document => md_studio_manage::templates::Kind::Document,
            Kind::Snippet => md_studio_manage::templates::Kind::Snippet,
        };
        md_studio_scripts::templates::Source { shipped: shipped_dir(kind), user: user_dir(kind, cx), hidden: crate::manage::template_manager::hidden(mk, cx) }
    };
    let prefs = lumi_shell::app_prefs::<Prefs>(cx);
    let share = prefs.is_some_and(|p| p.ext.mcp.share_user_info);
    md_studio_scripts::templates::Library::new(source(Kind::Document), source(Kind::Snippet), share.then(|| prefs.map(|p| p.ext.user.info()).unwrap_or_default()))
}

/// 템플릿·스니펫 본문의 사용자 정의 토큰(처음 나온 차례). 본문을 못 읽으면 빈 목록.
pub(crate) fn custom_tokens(t: &Template) -> Vec<String> {
    templates::body(t).map(|b| tokens::custom_tokens(&b)).unwrap_or_default()
}

/// 템플릿·스니펫 본문의 반복·조건 블록(`list_library` 의 `blocks`, 형식은 `tokens::blocks_json`).
pub(crate) fn blocks_json(t: &Template) -> serde_json::Value {
    templates::body(t).map(|b| tokens::blocks_json(&b)).unwrap_or_else(|| serde_json::json!([]))
}

/// 결과에 싣는 토큰 쓰임(`tokens::token_report` — 반복 블록이 있으면 `repeats`).
pub(crate) fn token_report(t: &Template, values: &Values) -> serde_json::Value {
    tokens::token_report(&templates::body(t).unwrap_or_default(), values)
}

/// 토큰을 채우면 표 칸 길이가 바뀌어 세로 막대가 어긋난다(「회의록」의 `{{날짜}} ({{요일}}) {{시각}}`·`{{작성자}}`) — 맞춘 꼴로
/// 적은 표를 「표 맞추기」와 같은 규칙으로 다시 맞춘다(2026-11-14). 캐럿 자리는 표시 글자로 지켜 옮긴다(표시가 든 표는 그대로).
pub(crate) fn realigned(text: String, caret: Option<usize>) -> (String, Option<usize>) {
    // 플러그인 `template.new`·`snippet.insert` 와 같은 함수(md-studio-insert)
    md_studio_insert::table::realign_keep_caret(text, caret)
}

/// 고른 서식을 쓴다. 사용자 정의 토큰·반복·조건 블록이 있으면 먼저 값 입력 창(`template_values::open`)을 띄우고 [확인] 뒤에 넣는다
/// ([취소]면 아무것도 하지 않는다). 없으면 바로 넣는다.
pub(crate) fn apply(kind: Kind, t: &Template, window: &mut Window, cx: &mut App) {
    let body = templates::body(t).unwrap_or_default();
    let prompts = tokens::prompts(&body);
    if prompts.is_empty() {
        apply_values(kind, t, &Values::new(), window, cx);
        return;
    }
    let has_blocks = !tokens::blocks(&body).is_empty();
    let tpl = t.clone();
    crate::template_values::open(&t.name, prompts, has_blocks, Rc::new(move |values, window, cx| apply_values(kind, &tpl, &values, window, cx)), window, cx);
}

/// 짝이 맞지 않아 글 그대로 둔 블록 태그 알림 한 줄(앞 3개).
fn issues_text(issues: &[tokens::BlockIssue]) -> String {
    let one = |i: &tokens::BlockIssue| {
        let (line, tag) = (i.line.to_string(), i.tag.clone());
        match i.kind {
            tokens::IssueKind::Unclosed => t!("templates.block_unclosed", line = line, tag = tag),
            tokens::IssueKind::Stray => t!("templates.block_stray", line = line, tag = tag),
            tokens::IssueKind::TooDeep => t!("templates.block_too_deep", line = line, tag = tag),
            tokens::IssueKind::ExtraElse => t!("templates.block_extra_else", line = line, tag = tag),
        }
    };
    let mut list: Vec<String> = issues.iter().take(3).map(|i| one(i).to_string()).collect();
    if issues.len() > 3 {
        list.push("…".into());
    }
    t!("templates.block_issues", list = list.join(", ")).to_string()
}

fn apply_values(kind: Kind, t: &Template, values: &Values, window: &mut Window, cx: &mut App) {
    let filled = match expanded_with(t, values, cx) {
        None => return,
        Some(Err(e)) => {
            log::warn!("template '{}': {e}", t.name);
            window.push_notification(Notification::error(t!("templates.block_too_large")), cx);
            return;
        }
        Some(Ok(f)) => f,
    };
    if !filled.issues.is_empty() {
        log::warn!("template '{}': {}", t.name, tokens::FillError::Issues(filled.issues.clone()));
        window.push_notification(Notification::warning(issues_text(&filled.issues)), cx);
    }
    let (text, caret) = (filled.text, filled.caret);
    let Some(area) = AreaHandle::get(cx) else { return };
    match kind {
        Kind::Document => {
            let name = if t.save_as.is_empty() { md_studio_files::names::with_md_ext(&md_studio_files::names::safe_file_stem(&t.name)) } else { t.save_as.clone() };
            area.update(cx, |a, cx| a.new_from_text(text, name, caret, window, cx));
        }
        Kind::Snippet => area.update(cx, |a, cx| a.insert_at_cursor(text, caret, window, cx)),
    }
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("file.new_from_template", NewFromTemplate).icon(Lucide::LayoutTemplate).key("secondary-shift-n").menu(menus::FILE, 105))?;
    reg.register(ActionSpec::new("edit.insert_snippet_file", InsertSnippetFile).menu(menus::EDIT, 920).enabled_when(crate::menu_ctx::write))?;
    reg.register(ActionSpec::new("file.open_template_folder", OpenTemplateFolder).menu(menus::FILE, 106))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &NewFromTemplate, cx| crate::with_window(cx, |w, cx| crate::manage::template_manager::open(md_studio_manage::templates::Kind::Document, w, cx)));
    cx.on_action(|_: &InsertSnippetFile, cx| crate::with_window(cx, |w, cx| crate::manage::template_manager::open(md_studio_manage::templates::Kind::Snippet, w, cx)));
    cx.on_action(|_: &OpenTemplateFolder, cx| {
        // 사용자 서식 폴더는 처음 열 때 만든다(원본: 쓰지 않는 빈 폴더를 미리 두지 않는다)
        let Some(dir) = user_dir(Kind::Document, cx) else { return };
        if let Err(e) = std::fs::create_dir_all(&dir) {
            let msg = t!("explorer.error.io", name = dir.display().to_string(), message = e.to_string());
            crate::with_window(cx, move |w, cx| w.push_notification(gpui_kit::component::notification::Notification::error(msg), cx));
            return;
        }
        cx.open_with_system(&dir);
    });
}

#[cfg(test)]
mod realign_tests {
    /// 「회의록」 템플릿: 토큰(날짜·요일·시각·작성자)을 채운 뒤 표 줄들이 같은 칸 경계를 가진다(한글 2칸). 캐럿은 제목 자리 그대로.
    #[test]
    fn meeting_minutes_table_lines_up_after_tokens() {
        let body = include_str!("../resources/templates/ko/팀/회의록.md");
        let now = chrono::NaiveDate::from_ymd_opt(2026, 11, 14).unwrap().and_hms_opt(9, 5, 0).unwrap();
        let user = md_studio_files::tokens::UserInfo { name: "홍길동".into(), org: String::new(), email: String::new() };
        let e = md_studio_files::tokens::expand(body, "", now, &user, "ko");
        let caret_before = e.caret.map(|c| e.text[..c].to_string());
        let (text, caret) = super::realigned(e.text, e.caret);
        let table: Vec<&str> = text.lines().filter(|l| l.starts_with('|')).take(7).collect();
        assert!(table.len() >= 3 && table.iter().any(|l| l.contains("홍길동")), "{text}");
        let edges = |l: &str| {
            let mut col = 0;
            let mut v = Vec::new();
            for ch in l.chars() {
                if ch == '|' {
                    v.push(col);
                }
                col += md_studio_insert::width::display_width(&ch.to_string());
            }
            v
        };
        let want = edges(table[0]);
        assert!(table.iter().all(|l| edges(l) == want), "{table:#?}");
        assert_eq!(caret.map(|c| text[..c].to_string()), caret_before, "캐럿(표 앞 제목 자리)은 그대로");
    }
}
