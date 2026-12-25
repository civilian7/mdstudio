//! 앱 기능(`sc.invoke(이름, 인자)`)의 호스트 쪽. 문서는 실행 전에 뜬 사본([`DocSnapshot`])이고 스크립트는 사본을 고친다.
//! 위치 표기: 줄·칸(줄 1부터, 칸 = 코드 포인트 1부터), UTF-16 오프셋(`start`/`end`). 원본 `LumiMD.PluginOps`.

use std::ops::Range;

use md_studio_ai::textpos::{self, LineCol};
use serde_json::{Value, json};

use crate::{Manifest, op_category};

/// 사본이 어디서 왔나.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum DocOrigin {
    /// 실행 전에 열려 있던 탭.
    #[default]
    Tab,
    /// `document.new` 로 만든 문서(끝나면 새 탭).
    New,
    /// `document.open` 으로 연 파일(끝나면 그 파일을 탭으로 연다).
    Opened(String),
}

/// 실행 하나가 만들 수 있는 새 문서 수.
pub const MAX_NEW_DOCS: usize = 32;

/// 실행 하나가 써 넣을 수 있는 글 합계(바이트): `document.new`·`text.insert`·`text.replace`·`workspace.write` 로 넘긴 글을 모두 더한다.
/// QuickJS 메모리 한도는 JS 힙에만 걸리고 문서 사본·쓰기 요청은 Rust 쪽이라, 루프 하나가 앱 메모리를 다 쓰지 않게(2026-11-15 보안 점검 M12).
pub const MAX_WRITE_TOTAL: u64 = 256 * 1024 * 1024;

/// `lumimd.markdown.import` 한 번에 받는 HTML 크기(바이트).
pub const MAX_IMPORT_BYTES: usize = 16 * 1024 * 1024;

/// `document.save` 요청(끝나면 앱이 글을 넣은 뒤 저장한다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveRequest {
    pub doc: i64,
    /// 다른 이름으로 저장할 절대 경로(없으면 제 파일).
    pub path: Option<String>,
}

/// 실행 전에 뜬 문서 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct DocSnapshot {
    /// 앱이 정한 번호(실행 동안 같다).
    pub id: i64,
    pub title: String,
    pub path: Option<String>,
    /// 문서 글(LF).
    pub text: String,
    /// 고른 범위(바이트). 캐럿만 있으면 빈 범위.
    pub selection: Range<usize>,
    pub origin: DocOrigin,
    /// `template.new`·`snippet.insert` 가 남긴 `{{커서}}` 자리(바이트)와 그때 글의 지문. [`DocSnapshot::caret_hint`].
    pub(crate) caret: Option<(usize, u64)>,
}

impl DocSnapshot {
    /// 열린 탭의 사본.
    pub fn tab(id: i64, title: impl Into<String>, path: Option<String>, text: impl Into<String>, selection: Range<usize>) -> Self {
        Self { id, title: title.into(), path, text: text.into(), selection, origin: DocOrigin::Tab, caret: None }
    }

    /// 실행이 끝난 뒤 앱이 캐럿을 둘 자리(바이트): 템플릿·스니펫의 `{{커서}}` 자리. 그 뒤에 플러그인이 이 문서 글을 또 고쳤으면
    /// (지문이 다르면) 자리가 틀릴 수 있으므로 `None` — 앱은 늘 하던 대로 둔다.
    pub fn caret_hint(&self) -> Option<usize> {
        let (at, digest) = self.caret?;
        (digest == text_digest(&self.text) && at <= self.text.len() && self.text.is_char_boundary(at)).then_some(at)
    }

    pub(crate) fn set_caret_hint(&mut self, at: usize) {
        self.caret = Some((at, text_digest(&self.text)));
    }
}

fn text_digest(text: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// 실행 하나의 상태: 문서 사본들 + 지금 문서 + 새로 만들 문서.
#[derive(Clone, Debug, Default)]
pub struct Session {
    pub docs: Vec<DocSnapshot>,
    /// 지금 문서 번호(`doc` 을 안 주면 이것).
    pub active: Option<i64>,
    /// `document.save` 요청들(차례대로).
    pub saves: Vec<SaveRequest>,
    /// `document.open`·`document.save` 가 건드릴 수 없는 폴더·파일(앱이 채운다 — 앱 설정·데이터·플러그인 폴더, 사용자 프로필의
    /// 프로그램 설정 폴더, 열쇠 폴더 …). 문서 확장자(`.json`·`.txt`)만으로는 남의 프로그램 설정을 고치는 것을 못 막는다.
    pub blocked: Vec<std::path::PathBuf>,
    /// 앱 구성 사본(`app.describe` 가 돌려준다 — 실행 전에 앱이 채운다, 권한 `app.read`·`app.commands` 가 있을 때만).
    pub app: Value,
    /// `app.command.run` 요청들(끝나면 앱이 글을 넣고 저장한 뒤 차례대로 실행한다).
    pub commands: Vec<String>,
    /// `ui.status.set` 의 마지막 요청(끝나면 상태 표시줄 칸에 건다).
    pub status: Option<crate::StatusRequest>,
    /// `ui.notify` 요청들.
    pub notices: Vec<crate::Notice>,
    /// `ui.findings.add` 발견 사항(점검형 — 끝나면 「점검 결과」 탭, `hostapi.rs`).
    pub findings: Vec<crate::hostapi::Finding>,
    /// `ui.findings.add` 를 한 번이라도 불렀나(빈 목록이어도 — 「점검했고 문제 없음」).
    pub findings_reported: bool,
    /// 한도([`crate::hostapi::MAX_FINDINGS`])를 넘어 버린 발견 사항 수.
    pub findings_dropped: usize,
    /// 이 플러그인의 저장소 사본(`sc.storage` — 앱이 실행 전에 싣는다, 없으면 처음 쓸 때 빈 저장소). `storage.rs`.
    pub storage: Option<serde_json::Map<String, Value>>,
    /// 저장소를 고쳤나(성공으로 끝나면 앱이 파일로 쓴다).
    pub storage_changed: bool,
    /// `workspace.*`·`document.open/save {path}` 가 하위 폴더까지 닿는 뿌리(앱이 채운다 — 사용자가 연 작업 폴더). `workspace.rs`.
    pub roots: Vec<std::path::PathBuf>,
    /// 작업 폴더 밖에서 열린 문서의 폴더 범위(그 폴더의 파일 + 문서가 가리키는 경로 — 하위 폴더 전체가 아니다). `None` 이면 아직
    /// 만들지 않음 — [`crate::start`] 가 실행 전 문서 글로 한 번 만든다([`Session::scope_open_documents`]). `workspace.rs`.
    pub doc_scopes: Option<Vec<crate::workspace::DocScope>>,
    /// `workspace.read` 로 읽은 합계(바이트).
    pub read_total: u64,
    /// `workspace.read` 로 읽은 파일과 그 글의 지문(쓰기 요청이 견준다).
    pub read_digests: Vec<(std::path::PathBuf, String)>,
    /// `workspace.write` 요청들(끝나면 앱이 쓴다).
    pub writes: Vec<crate::workspace::FileWrite>,
    /// 템플릿·스니펫 자료(`template.*`·`snippet.insert` — 앱이 그 권한이 있는 플러그인에만 채운다, `templates.rs`). `None` 이면 빈 목록.
    pub library: Option<crate::templates::Library>,
    /// 앱 화면 언어(`ko`·`en` …, `app.locale` — 비면 `ko`). 앱이 실행마다 채운다.
    pub locale: String,
    /// 설치한 교정표(`lumimd.corrections.get` — 앱이 실행마다 `<설정 폴더>/corrections` 를 읽어 채운다, `pack.rs`).
    pub corrections: Vec<crate::pack::CorrectionTable>,
    /// 이 실행이 써 넣은 글 합계(바이트, [`MAX_WRITE_TOTAL`]).
    pub written_total: u64,
}

impl Session {
    /// 써 넣을 글 `n` 바이트를 실행 합계에 더한다(넘으면 오류 — 합계는 그대로).
    pub(crate) fn charge(&mut self, n: usize) -> Result<(), String> {
        let next = self.written_total.saturating_add(n as u64);
        if next > MAX_WRITE_TOTAL {
            return Err(format!("SC_E_LIMIT: a run can write at most {} MB of text", MAX_WRITE_TOTAL / 1024 / 1024));
        }
        self.written_total = next;
        Ok(())
    }

    /// `document.new` 로 만든 문서들의 마지막 글.
    pub fn new_doc_texts(&self) -> Vec<String> {
        self.docs.iter().filter(|d| d.origin == DocOrigin::New).map(|d| d.text.clone()).collect()
    }
}

fn arg_doc(args: &Value) -> Option<i64> {
    args.get("doc").and_then(Value::as_i64)
}

pub(crate) fn range_json(text: &str, r: &Range<usize>) -> Value {
    let (s, e) = (textpos::byte_to_linecol(text, r.start), textpos::byte_to_linecol(text, r.end));
    json!({
        "start": { "line": s.line, "column": s.column },
        "end": { "line": e.line, "column": e.column },
    })
}

fn linecol(v: &Value) -> Option<LineCol> {
    Some(LineCol { line: v.get("line")?.as_u64()? as usize, column: v.get("column")?.as_u64()? as usize })
}

impl Session {
    pub(crate) fn doc_index(&self, args: &Value) -> Result<usize, String> {
        let want = arg_doc(args).or(self.active).ok_or("no active document")?;
        self.docs.iter().position(|d| d.id == want).ok_or_else(|| format!("document {want} not found"))
    }

    /// 새 문서가 받을 번호(있는 것 뒤).
    fn next_id(&self) -> i64 {
        self.docs.iter().map(|d| d.id).max().unwrap_or(0) + 1
    }

    pub(crate) fn add_doc(&mut self, title: String, path: Option<String>, text: String, origin: DocOrigin) -> i64 {
        let id = self.next_id();
        let end = text.len();
        self.docs.push(DocSnapshot { id, title, path, text, selection: end..end, origin, caret: None });
        id
    }

    /// 앱 기능 하나를 부른다. 권한은 매니페스트로 본다. 오류 문구는 스크립트에 예외로 간다.
    pub fn invoke(&mut self, manifest: &Manifest, name: &str, args: &Value) -> Result<Value, String> {
        let Some(category) = op_category(name) else {
            return Err(format!("SC_E_UNSUPPORTED: '{name}' is not available in MDStudio"));
        };
        if !manifest.allows(category) {
            return Err(format!("SC_E_DENIED: '{name}' needs the '{category}' permission (`@permissions` in the header comment)"));
        }
        match name {
            "document.list" => Ok(json!({
                "documents": self.docs.iter().map(|d| json!({ "doc": d.id, "title": d.title, "path": d.path, "active": Some(d.id) == self.active })).collect::<Vec<_>>()
            })),
            "document.get" => {
                let d = &self.docs[self.doc_index(args)?];
                Ok(json!({ "doc": d.id, "title": d.title, "path": d.path, "active": Some(d.id) == self.active, "length": d.text.encode_utf16().count() }))
            }
            "document.new" => {
                // 끝나면 앱이 그 수만큼 탭을 만든다 — 한도를 둔다(루프 실수로 탭 수천 개가 열리지 않게)
                if self.docs.iter().filter(|d| d.origin == DocOrigin::New).count() >= MAX_NEW_DOCS {
                    return Err(format!("SC_E_LIMIT: a script can create at most {MAX_NEW_DOCS} documents in one run"));
                }
                let text = args.get("text").or_else(|| args.get("content")).and_then(Value::as_str).unwrap_or("").replace("\r\n", "\n");
                self.charge(text.len())?;
                let title = args.get("title").and_then(Value::as_str).unwrap_or("").to_string();
                let id = self.add_doc(title, None, text, DocOrigin::New);
                Ok(json!({ "doc": id }))
            }
            "app.describe" => crate::hostapi::describe(self, args),
            "app.command.run" => crate::hostapi::command_run(self, args),
            "ui.status.set" => crate::hostapi::status_set(self, args),
            "ui.notify" => crate::hostapi::notify(self, args),
            "ui.findings.add" => crate::hostapi::findings_add(self, args),
            "lumimd.corrections.get" => Ok(json!({ "tables": self.corrections })),
            "app.locale" => Ok(json!({ "locale": if self.locale.trim().is_empty() { "ko" } else { self.locale.trim() } })),
            "storage.get" | "storage.set" | "storage.delete" | "storage.keys" | "storage.clear" => crate::storage::invoke(self, name, args),
            "workspace.files" => crate::workspace::files(self, args),
            "workspace.read" => crate::workspace::read(self, args),
            "workspace.exists" => crate::workspace::exists(self, args),
            "workspace.write" => crate::workspace::write(self, args),
            "template.list" | "template.expand" | "template.new" | "snippet.insert" => crate::templates::invoke(self, name, args),
            "document.open" => crate::ops::document_open(self, args),
            "document.save" => crate::ops::document_save(self, args),
            "lumimd.lint.list" => {
                let d = &self.docs[self.doc_index(args)?];
                Ok(crate::ops::lint_list(&d.text))
            }
            "lumimd.autofix.run" => {
                let ix = self.doc_index(args)?;
                crate::ops::autofix_run(&mut self.docs[ix])
            }
            "lumimd.numbering.run" => {
                let ix = self.doc_index(args)?;
                crate::ops::numbering_run(&mut self.docs[ix], args)
            }
            "lumimd.markdown.import" => {
                let html = args.get("html").and_then(Value::as_str).ok_or("lumimd.markdown.import: 'html' is required")?;
                if html.len() > MAX_IMPORT_BYTES {
                    return Err(format!("SC_E_LIMIT: lumimd.markdown.import takes at most {} MB of HTML", MAX_IMPORT_BYTES / 1024 / 1024));
                }
                let markdown = md_studio_export::contained(|| md_studio_export::html2md::html_to_markdown(html))
                    .map_err(|e| format!("lumimd.markdown.import: {e}"))?;
                Ok(json!({ "markdown": markdown }))
            }
            "text.get" => Ok(json!({ "text": self.docs[self.doc_index(args)?].text })),
            "text.selection" => {
                let d = &self.docs[self.doc_index(args)?];
                let r = d.selection.clone();
                Ok(json!({
                    "text": d.text.get(r.clone()).unwrap_or(""),
                    "range": range_json(&d.text, &r),
                    "start": textpos::byte_to_utf16(&d.text, r.start),
                    "end": textpos::byte_to_utf16(&d.text, r.end),
                }))
            }
            "text.insert" => {
                let ix = self.doc_index(args)?;
                let ins = args.get("text").and_then(Value::as_str).ok_or("text.insert: 'text' is required")?.replace("\r\n", "\n");
                self.charge(ins.len())?;
                let d = &mut self.docs[ix];
                let at = match args.get("at") {
                    Some(v) => {
                        let lc = linecol(v).ok_or("text.insert: 'at' must be {line, column}")?;
                        let b = textpos::linecol_to_byte(&d.text, lc).ok_or("text.insert: 'at' is outside the document")?;
                        b..b
                    }
                    None => d.selection.clone(),
                };
                d.text = textpos::apply_edits(&d.text, &[(at.clone(), ins.clone())]).map_err(|e| format!("text.insert: {e}"))?;
                let end = at.start + ins.len();
                d.selection = end..end;
                Ok(json!({ "range": range_json(&d.text, &(at.start..end)) }))
            }
            "text.replace" => {
                let ix = self.doc_index(args)?;
                let d = &mut self.docs[ix];
                let edits = args.get("edits").and_then(Value::as_array).ok_or("text.replace: 'edits' must be an array")?;
                let mut plan = Vec::with_capacity(edits.len());
                for e in edits {
                    let r = e.get("range").ok_or("text.replace: each edit needs 'range'")?;
                    let (s, en) = (r.get("start").and_then(linecol), r.get("end").and_then(linecol));
                    let (Some(s), Some(en)) = (s, en) else { return Err("text.replace: range must be {start:{line,column}, end:{line,column}}".into()) };
                    let (Some(sb), Some(eb)) = (textpos::linecol_to_byte(&d.text, s), textpos::linecol_to_byte(&d.text, en)) else {
                        return Err("text.replace: range is outside the document".into());
                    };
                    if eb < sb {
                        return Err("text.replace: range end is before start".into());
                    }
                    let t = e.get("text").and_then(Value::as_str).unwrap_or("").replace("\r\n", "\n");
                    plan.push((sb..eb, t));
                }
                if plan.is_empty() {
                    return Ok(json!({ "changed": 0, "count": 0 }));
                }
                let bytes: usize = plan.iter().map(|(_, t)| t.len()).sum();
                self.charge(bytes)?;
                let d = &mut self.docs[ix];
                d.text = textpos::apply_edits(&d.text, &plan).map_err(|e| format!("text.replace: {e}"))?;
                d.selection = d.selection.start.min(d.text.len())..d.selection.start.min(d.text.len());
                while !d.text.is_char_boundary(d.selection.start) {
                    d.selection = d.selection.start - 1..d.selection.start - 1;
                }
                Ok(json!({ "changed": plan.len(), "count": plan.len() }))
            }
            "lumimd.ast.get" => {
                let d = &self.docs[self.doc_index(args)?];
                let types: Vec<String> =
                    args.get("types").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
                Ok(json!({ "nodes": crate::ast::nodes(&d.text, &types)? }))
            }
            "lumimd.outline.get" => {
                let d = &self.docs[self.doc_index(args)?];
                Ok(json!({ "headings": crate::ast::outline(&d.text)? }))
            }
            "lumimd.stats.get" => {
                let d = &self.docs[self.doc_index(args)?];
                Ok(json!({
                    "chars": d.text.chars().filter(|c| *c != '\n').count(),
                    "words": d.text.split_whitespace().count(),
                    "lines": d.text.lines().count(),
                }))
            }
            _ => Err(format!("SC_E_UNSUPPORTED: '{name}'")),
        }
    }
}
