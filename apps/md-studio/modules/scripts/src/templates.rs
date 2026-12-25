//! 템플릿·스니펫 앱 기능(2026-11-20): `template.list`·`template.expand`·`template.new`·`snippet.insert`.
//!
//! - **같은 규칙**: 목록은 `md_studio_files::templates::load`(메뉴·관리 창·MCP `list_library` 와 같은 폴더·숨김·차례), 채우기는
//!   `md_studio_files::tokens::fill_strict`(한 번 훑기 — 넣은 값을 다시 훑지 않는다, 반복·조건 블록 docs/101), 값 검사는 `tokens::parse_values`(MCP 와 같은 한도·
//!   기본 토큰 이름 거절), 채운 뒤 표 맞추기는 `md_studio_insert::table::realign_keep_caret`(MCP·메뉴와 같다).
//! - **기본 토큰은 값으로 못 덮는다**: 날짜·시각·년·요일·작성자·소속·이메일·커서는 앱이 채운다. `values` 에 그 이름을 주면 거절한다.
//! - **사용자 정보**: `{{작성자}}`·`{{소속}}`·`{{이메일}}` 은 설정 > MCP 「AI 앱에 사용자 정보 제공」이 켜져 있을 때만 채운다(꺼져
//!   있으면 빈 값, OS 계정 이름 폴백도 없음 — [`Library::user`] 가 `None`). 플러그인은 망(`@network`)으로 글을 보낼 수 있어 AI 앱과
//!   같은 바깥 코드로 본다(docs/93).
//! - **커서**: 새 문서·끼운 글은 `{{커서}}` 자리에 캐럿을 둔다(실행 뒤 앱이 [`crate::DocSnapshot::caret_hint`] 로). `template.expand` 는
//!   토큰을 지우고 그 자리를 돌려준다(`caret` — 줄·칸과 UTF-16 오프셋, 없으면 `null`).
//! - **값 입력 창은 띄우지 않는다**: 스크립트는 문서 사본으로 따로 돌고 실행 중에 앱 창과 주고받는 길이 없다. 값은 `values` 로 주고,
//!   사람에게 물으려면 머리 주석 `@param`(실행 전 입력 창) 또는 `sc.app.run('file.new_from_template')`(사람이 고르는 창).

use std::path::PathBuf;

use chrono::NaiveDateTime;
use md_studio_ai::textpos;
use md_studio_files::templates::{self, Template};
use md_studio_files::tokens::{self, UserInfo, Values};
use serde_json::{Value, json};

use crate::host::{DocOrigin, MAX_NEW_DOCS, Session, range_json};

/// `template.expand` 가 받는 글 크기(바이트).
pub const MAX_EXPAND_BYTES: usize = 4 * 1024 * 1024;

/// 템플릿 또는 스니펫 폴더 한 벌(배포본 언어 폴더·사용자 폴더·숨긴 배포본 열쇠).
#[derive(Clone, Debug, Default)]
pub struct Source {
    pub shipped: Option<PathBuf>,
    pub user: Option<PathBuf>,
    pub hidden: Vec<String>,
}

/// 앱이 실행 전에 싣는 템플릿·스니펫 자료. 목록은 처음 쓸 때 읽는다(스크립트 스레드 — 대부분의 실행은 읽지 않는다).
#[derive(Clone, Debug, Default)]
pub struct Library {
    pub templates: Source,
    pub snippets: Source,
    /// 사용자 정보 토큰 값. `None` = 「AI 앱에 사용자 정보 제공」이 꺼짐 → 빈 값.
    pub user: Option<UserInfo>,
    /// 시험용 고정 시각(`None` = 지금).
    pub now: Option<NaiveDateTime>,
    loaded: Option<(Vec<Template>, Vec<Template>)>,
}

impl Library {
    pub fn new(templates: Source, snippets: Source, user: Option<UserInfo>) -> Self {
        Self { templates, snippets, user, now: None, loaded: None }
    }

    fn lists(&mut self) -> &(Vec<Template>, Vec<Template>) {
        let (t, s) = (&self.templates, &self.snippets);
        self.loaded.get_or_insert_with(|| {
            (templates::load(t.shipped.as_deref(), t.user.as_deref(), &t.hidden), templates::load(s.shipped.as_deref(), s.user.as_deref(), &s.hidden))
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Template,
    Snippet,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Template => "template",
            Kind::Snippet => "snippet",
        }
    }
}

/// `host.rs` 가 넘긴다(권한은 이미 봤다).
pub(crate) fn invoke(s: &mut Session, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "template.list" => list(s, args),
        "template.expand" => expand(s, args),
        "template.new" => new_doc(s, args),
        "snippet.insert" => insert(s, args),
        _ => Err(format!("SC_E_UNSUPPORTED: '{name}'")),
    }
}

fn library(s: &mut Session) -> &mut Library {
    s.library.get_or_insert_with(Library::default)
}

fn values(op: &str, args: &Value) -> Result<Values, String> {
    tokens::parse_values(args.get("values"), "template.list").map_err(|e| format!("{op}: {e}"))
}

/// 채운다(기본 토큰 + `values` + 반복·조건 블록). 사용자 정보는 [`Library::user`], 요일 언어는 앱 화면 언어. 블록 태그 짝이
/// 맞지 않거나 결과가 너무 크면 줄 번호와 함께 거절한다(MCP 와 같은 `tokens::fill_strict`).
fn fill(s: &mut Session, text: &str, values: &Values, op: &str) -> Result<tokens::Expanded, String> {
    let lang = if s.locale.trim().is_empty() { "ko".to_string() } else { s.locale.trim().to_string() };
    let lib = library(s);
    let now = lib.now.unwrap_or_else(|| chrono::Local::now().naive_local());
    tokens::fill_strict(text, "", now, lib.user.as_ref(), &lang, values).map_err(|e| format!("{op}: {e}"))
}

fn find(s: &mut Session, kind: Kind, op: &str, args: &Value) -> Result<Template, String> {
    let name = args.get("name").and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| format!("{op}: 'name' is required"))?;
    let (t, sn) = library(s).lists();
    let all = if kind == Kind::Template { t } else { sn };
    templates::find(all, name).cloned().ok_or_else(|| format!("{op}: {} '{name}' not found (see template.list)", kind.word()))
}

/// 템플릿 본문을 채우고 표를 맞춘다 — 메뉴·MCP(`templates_ui::expanded_as`)와 같은 두 함수.
fn expand_template(s: &mut Session, t: &Template, values: &Values, op: &str) -> Result<(String, Option<usize>), String> {
    let body = templates::body(t).ok_or_else(|| format!("{op}: '{}' cannot be read", t.name))?;
    let e = fill(s, &body, values, op)?;
    Ok(md_studio_insert::table::realign_keep_caret(e.text, e.caret))
}

fn caret_json(text: &str, at: Option<usize>) -> Value {
    match at {
        Some(b) => {
            let lc = textpos::byte_to_linecol(text, b);
            json!({ "line": lc.line, "column": lc.column, "offset": textpos::byte_to_utf16(text, b) })
        }
        None => Value::Null,
    }
}

/// `template.list {kind?, query?}` → `{ items: [{ name, kind, category, summary, user, tokens, blocks }] }`. `kind` 를 빼면 둘 다(템플릿 먼저).
fn list(s: &mut Session, args: &Value) -> Result<Value, String> {
    let kinds: &[Kind] = match args.get("kind").and_then(Value::as_str).unwrap_or("") {
        "" => &[Kind::Template, Kind::Snippet],
        "template" => &[Kind::Template],
        "snippet" => &[Kind::Snippet],
        other => return Err(format!("template.list: unknown kind '{other}' (template, snippet)")),
    };
    let q = args.get("query").and_then(Value::as_str).unwrap_or("").trim().to_lowercase();
    let (t, sn) = library(s).lists();
    let mut items = Vec::new();
    for &k in kinds {
        for x in if k == Kind::Template { t } else { sn } {
            if !x.matches(&q) {
                continue;
            }
            let body = templates::body(x).unwrap_or_default();
            items.push(json!({
                "name": x.name, "kind": k.word(), "category": x.category, "summary": x.summary, "user": x.user,
                "tokens": tokens::custom_tokens(&body), "blocks": tokens::blocks_json(&body),
            }));
        }
    }
    Ok(json!({ "items": items }))
}

/// `template.expand {text, values?}` → `{ text, caret, tokens }`: 글의 토큰만 펼친다(문서·탭은 그대로, 표 맞추기도 하지 않는다).
/// `{{커서}}` 는 지우고 그 자리를 `caret` 으로(없으면 `null`).
fn expand(s: &mut Session, args: &Value) -> Result<Value, String> {
    let text = args.get("text").and_then(Value::as_str).ok_or("template.expand: 'text' is required")?;
    if text.len() > MAX_EXPAND_BYTES {
        return Err(format!("SC_E_LIMIT: template.expand takes at most {} MB of text", MAX_EXPAND_BYTES / 1024 / 1024));
    }
    let values = values("template.expand", args)?;
    let e = fill(s, text, &values, "template.expand")?;
    Ok(json!({ "caret": caret_json(&e.text, e.caret), "tokens": tokens::token_report(text, &values), "text": e.text }))
}

/// `template.new {name, values?, title?}` → `{ doc, title, caret, tokens }`: 템플릿으로 새 문서(실행이 끝나면 새 탭, 캐럿은 `{{커서}}`).
/// 제목(저장할 때 제안 이름)은 `title`, 없으면 템플릿의 `saveAs`, 없으면 템플릿 이름 — MCP `new_from_template` 과 같은 규칙.
fn new_doc(s: &mut Session, args: &Value) -> Result<Value, String> {
    const OP: &str = "template.new";
    if s.docs.iter().filter(|d| d.origin == DocOrigin::New).count() >= MAX_NEW_DOCS {
        return Err(format!("SC_E_LIMIT: a script can create at most {MAX_NEW_DOCS} documents in one run"));
    }
    let values = values(OP, args)?;
    let t = find(s, Kind::Template, OP, args)?;
    let (text, caret) = expand_template(s, &t, &values, OP)?;
    s.charge(text.len())?;
    let title = args.get("title").and_then(Value::as_str).map(str::trim).filter(|x| !x.is_empty());
    let stem = title.map_or_else(|| if t.save_as.is_empty() { t.name.clone() } else { t.save_as.clone() }, str::to_string);
    let name = md_studio_files::names::with_md_ext(&md_studio_files::names::safe_file_stem(&stem));
    let id = s.add_doc(name.clone(), None, text, DocOrigin::New);
    let d = s.docs.last_mut().expect("just added");
    if let Some(c) = caret {
        d.selection = c..c;
        d.set_caret_hint(c);
    }
    let report = tokens::token_report(&templates::body(&t).unwrap_or_default(), &values);
    Ok(json!({ "doc": id, "title": name, "caret": caret_json(&d.text, caret), "tokens": report }))
}

/// `snippet.insert {name, values?, doc?}` → `{ doc, range, caret, tokens }`: 스니펫을 커서 자리(고른 글이 있으면 그 자리)에 끼운다 —
/// `text.insert` 와 같은 자리. 캐럿은 `{{커서}}`, 없으면 끼운 글 끝.
fn insert(s: &mut Session, args: &Value) -> Result<Value, String> {
    const OP: &str = "snippet.insert";
    let ix = s.doc_index(args)?;
    let values = values(OP, args)?;
    let t = find(s, Kind::Snippet, OP, args)?;
    let (text, caret) = expand_template(s, &t, &values, OP)?;
    s.charge(text.len())?;
    let d = &mut s.docs[ix];
    let at = d.selection.clone();
    d.text = textpos::apply_edits(&d.text, &[(at.clone(), text.clone())]).map_err(|e| format!("{OP}: {e}"))?;
    let end = at.start + text.len();
    let c = at.start + caret.unwrap_or(text.len()).min(text.len());
    d.selection = c..c;
    d.set_caret_hint(c);
    let report = tokens::token_report(&templates::body(&t).unwrap_or_default(), &values);
    let d = &s.docs[ix];
    Ok(json!({
        "doc": d.id,
        "range": range_json(&d.text, &(at.start..end)),
        "caret": caret_json(&d.text, Some(c)),
        "tokens": report,
    }))
}
