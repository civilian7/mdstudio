//! `lumi-highlight`: 델파이 TextEditor 의 구문 강조 정의(JSON) 125종을 그대로 읽어 쓰는 규칙 엔진.
//!
//! - 정의: `defs/*.json`(델파이 TextEditor 정의)을 **실행 파일 밖 폴더**에서 처음 쓸 때 하나씩 읽는다([`set_defs_dir`] —
//!   앱이 설치 폴더 `resources\highlight` 를 준다, 2026-11-20 MDStudio docs/94 12.7. 예전에는 deflate 로 실행 파일에 넣었다).
//!   디버그 빌드(시험)는 폴더를 주지 않았으면 이 크레이트의 `defs/` 를 쓴다. 다른 정의를 품는 정의(`HTML with Scripts`, `Markdown`)는
//!   그 정의도 읽는다.
//! - 동작: `TextEditor.Highlighter.pas`·`.Rules.pas`·`.Import.JSON.pas` 를 명세로 다시 썼다
//!   (범위·낱말 목록·글자 집합, 토큰 트라이, 여러 줄 범위 상태 이월, YAML 낱말 모으기).
//! - 결과: `(바이트 범위, TokenKind)` — UI 툴킷에 의존하지 않는다. 색은 부르는 쪽이
//!   [`TokenKind::capture_name`] 으로 에디터 테마 이름에 맞춘다.
//!
//! ```
//! let spans = lumi_highlight::highlight("py", "def f():\n    return 1  # one").unwrap();
//! assert!(spans.iter().any(|(_, k)| *k == lumi_highlight::TokenKind::Comment));
//! ```

mod calls;
mod cpp;
mod decode;
pub mod doc_tags;
mod engine;
mod folds;
mod json;
mod kind;
mod lines;
mod multiline;
mod names;
mod numbers;
mod rules;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

pub use calls::marks_calls;
pub use decode::decode;
pub use doc_tags::doc_comment_parts;
pub use folds::fold_lines_with;
pub use json::{Json, JsonError, parse as parse_json};
pub use kind::TokenKind;
pub use names::{fence_word, resolve, resolve_path};

use rules::{Importer, Rules};

/// 정의 읽기 실패.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// JSON 으로 읽지 못함.
    Json(JsonError),
    /// `Highlighter.MainRules` 가 없다.
    NoRules,
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoadError::Json(e) => e.fmt(f),
            LoadError::NoRules => f.write_str("Highlighter.MainRules 가 없다"),
        }
    }
}

impl std::error::Error for LoadError {}

/// 준비된 강조 정의 하나.
pub struct Definition {
    name: String,
    sample: String,
    rules: Rules,
    /// `"YAML": true` 정의는 강조할 글에서 `키:` 를 모아 낱말 목록을 바꾼다 — 그때 쓸 준비 전 규칙.
    yaml_template: Option<Rules>,
    /// 줄 강조(`HighlightLine`).
    line_items: Vec<lines::LineItem>,
}

/// 줄 강조(`HighlightLine`)가 걸린 줄 하나: 정규식에 맞은 줄 전체가 한 색이다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineMark {
    /// 줄 번호(0부터).
    pub line: usize,
    /// 줄의 바이트 범위(줄바꿈 제외).
    pub range: Range<usize>,
    /// 요소로 준 항목이면 그 종류([`Definition::highlight`] 가 줄 전체를 이 종류로 칠한다).
    pub kind: Option<TokenKind>,
    /// 색으로 준 항목의 글자색·바탕색(RGB). `Log file` 의 error·warning 줄.
    pub foreground: Option<[u8; 3]>,
    pub background: Option<[u8; 3]>,
}

impl std::fmt::Debug for Definition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Definition").field("name", &self.name).finish_non_exhaustive()
    }
}

/// 정의 폴더(앱이 [`set_defs_dir`] 로 준다).
static DEFS_DIR: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

/// 정의 JSON 이 든 폴더를 정한다(`<폴더>/<이름>.json`). **처음 쓰기 전에** 부른다 — 이름 목록은 처음 쓸 때 한 번 훑는다.
/// `None` = 정의 없음(모든 언어가 강조 없이). 부르지 않으면 디버그 빌드는 이 크레이트의 `defs/`, 릴리스는 정의 없음.
pub fn set_defs_dir(dir: Option<std::path::PathBuf>) {
    *DEFS_DIR.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir.unwrap_or_default());
}

/// 지금 정의 폴더(없으면 `None`).
pub fn defs_dir() -> Option<std::path::PathBuf> {
    let set = DEFS_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone();
    match set {
        Some(d) => Some(d).filter(|d| !d.as_os_str().is_empty()),
        // 빌드한 PC 의 소스 경로는 디버그 빌드에서만 믿는다
        None if cfg!(debug_assertions) => Some(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("defs")),
        None => None,
    }
}

/// 정의 이름 전체(파일 이름 차례) — 처음 부를 때 폴더를 훑어 기억한다.
fn names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let mut v: Vec<String> = defs_dir()
            .and_then(|d| std::fs::read_dir(d).ok())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.strip_suffix(".json").map(str::to_owned))
            .collect();
        v.sort();
        v.into_iter().map(|n| &*Box::leak(n.into_boxed_str())).collect()
    })
}

/// 이름 붙은 정의의 원문 바이트. 없으면 `None`.
pub fn builtin_source(name: &str) -> Option<Vec<u8>> {
    let canonical = names().iter().find(|n| n.eq_ignore_ascii_case(name))?;
    std::fs::read(defs_dir()?.join(format!("{canonical}.json"))).ok()
}

/// 정의 이름 전체(파일 이름 차례).
pub fn builtin_names() -> impl Iterator<Item = &'static str> {
    names().iter().copied()
}

/// 정의 파일 바이트 합.
pub fn defs_size() -> usize {
    let Some(dir) = defs_dir() else { return 0 };
    names().iter().filter_map(|n| std::fs::metadata(dir.join(format!("{n}.json"))).ok()).map(|m| m.len() as usize).sum()
}

fn json_cache() -> &'static Mutex<HashMap<String, Option<Arc<Json>>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<Json>>>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// 내장 정의의 JSON(포함 `"File"` 이 부른다). 한 번 읽으면 기억한다.
fn builtin_json(name: &str) -> Option<Arc<Json>> {
    let key = name.to_ascii_lowercase();
    if let Some(hit) = json_cache().lock().ok().and_then(|c| c.get(&key).cloned()) {
        return hit;
    }
    let parsed = builtin_source(name).and_then(|bytes| json::parse(&decode::decode(&bytes)).ok()).map(Arc::new);
    if let Ok(mut c) = json_cache().lock() {
        c.insert(key, parsed.clone());
    }
    parsed
}

impl Definition {
    /// 정의 JSON 바이트를 읽는다. 포함(`"File"`)은 내장 정의에서 찾는다.
    pub fn from_bytes(name: &str, bytes: &[u8]) -> Result<Definition, LoadError> {
        let doc = json::parse(&decode::decode(bytes)).map_err(LoadError::Json)?;
        Definition::from_json(name, &doc)
    }

    /// 읽어 둔 JSON 으로 만든다.
    pub fn from_json(name: &str, doc: &Json) -> Result<Definition, LoadError> {
        let h = doc.at("Highlighter");
        let main = h.get("MainRules").filter(|m| m.is_obj()).ok_or(LoadError::NoRules)?;
        let loader = |file: &str| builtin_json(file);
        let mut importer = Importer::new(h, &loader);
        importer.import_range(0, main, false, "");
        let template = importer.rules;
        let sample: String = h.at("Sample").items().iter().map(Json::text).collect();
        let yaml = h.at("YAML").truthy();
        let mut rules = template.clone();
        rules.prepare_all();
        let line_items = lines::read(doc);
        Ok(Definition { name: name.to_owned(), sample, rules, yaml_template: yaml.then_some(template), line_items })
    }

    /// 정의 이름.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 정의에 든 예제 글(`Highlighter.Sample`).
    pub fn sample(&self) -> &str {
        &self.sample
    }

    /// 색을 줄 규칙(보통 글 아닌 요소)이 하나라도 있는가. `Text Simple` 처럼 없을 수 있다.
    pub fn has_rules(&self) -> bool {
        self.rules.attrs.iter().any(|a| a.kind != TokenKind::Plain)
    }

    /// `code` 전체를 강조한다: `(바이트 범위, 종류)`, 겹치지 않고 차례대로. 보통 글은 빠진다.
    pub fn highlight(&self, code: &str) -> Vec<(Range<usize>, TokenKind)> {
        self.highlight_limited(code, usize::MAX)
    }

    /// [`Self::highlight`] 와 같되 `max_bytes` 를 넘으면 그 줄 다음부터는 칠하지 않는다
    /// (아주 큰 코드 블록에서 그리기를 막지 않게).
    pub fn highlight_limited(&self, code: &str, max_bytes: usize) -> Vec<(Range<usize>, TokenKind)> {
        self.highlight_lines(code, max_bytes, None)
    }

    /// 줄마다 강조한다. `multi` 면 여러 줄 문자열을 줄을 넘어 잇는다([`multiline`] — 편집기 길만).
    fn highlight_lines(&self, code: &str, max_bytes: usize, multi: Option<&[multiline::Rule]>) -> Vec<(Range<usize>, TokenKind)> {
        let owned;
        let rules = match &self.yaml_template {
            Some(template) => {
                let mut r = template.clone();
                r.replace_reserved_words(yaml_keywords(code));
                r.prepare_all();
                owned = r;
                &owned
            }
            None => &self.rules,
        };
        let mut session = engine::Session::new(rules);
        let mut out = Vec::new();
        let mut spans = Vec::new();
        let mut chars = Vec::new();
        let mut offsets = Vec::new();
        let bytes = code.as_bytes();
        let mut pos = 0usize;
        // 열려 있는 여러 줄 문자열
        let mut open: Option<multiline::Open> = None;
        while pos < code.len() && pos < max_bytes {
            let end = bytes[pos..].iter().position(|&b| b == b'\n' || b == b'\r').map_or(code.len(), |i| pos + i);
            let line = &code[pos..end];
            // 여러 줄 문자열 안: 닫는 꼴까지 문자열, 나머지 줄은 다시 정의로
            let mut from = pos;
            if let Some(o) = &open {
                match o.find_close(line) {
                    None => {
                        if !line.is_empty() {
                            out.push((pos..end, TokenKind::String));
                        }
                    }
                    Some(c) => {
                        out.push((pos..pos + c, TokenKind::String));
                        from = pos + c;
                        open = None;
                    }
                }
            }
            if open.is_none() {
                let part = &code[from..end];
                chars.clear();
                offsets.clear();
                for (i, c) in part.char_indices() {
                    chars.push(c);
                    offsets.push(from + i);
                }
                offsets.push(end);
                spans.clear();
                session.line(&chars, &mut spans);
                // 줄 강조가 걸린 줄은 토큰 색을 버리고 그 요소 하나로(델파이 그리기와 같다)
                match lines::find(&self.line_items, line).and_then(|item| item.kind) {
                    Some(kind) if !line.is_empty() => out.push((pos..end, kind)),
                    _ => {
                        let first = out.len();
                        out.extend(spans.drain(..).map(|(r, k)| (offsets[r.start]..offsets[r.end], k)));
                        if let Some(rules) = multi
                            && let Some((at, o)) = multiline::find_open(code, &out[first..], rules, end)
                        {
                            // 여는 꼴부터 줄 끝까지 문자열 하나(그 뒤 토큰·여는 꼴 앞 접두어 토큰은 버린다)
                            out.truncate(first + out[first..].iter().take_while(|(r, _)| r.end <= at).count());
                            out.push((at..end, TokenKind::String));
                            open = Some(o);
                        }
                    }
                }
            }
            pos = end;
            if bytes.get(pos) == Some(&b'\r') {
                pos += 1;
            }
            if bytes.get(pos) == Some(&b'\n') {
                pos += 1;
            }
        }
        out
    }
}

impl Definition {
    /// 편집기·코드 블록용 강조: [`Self::highlight_limited`] 에 숫자 꼴 보강(지수·접미사·16진 — `numbers.rs`)과 함수 호출 어림
    /// ([`marks_calls`] 언어만 — 보통 글 속 `이름(` 의 이름을 `MethodName` 으로)을 더한다. tree-sitter 언어처럼 호출도 함수 색이 되게(2026-11-12).
    pub fn highlight_code(&self, code: &str, max_bytes: usize) -> Vec<(Range<usize>, TokenKind)> {
        let mut spans = self.highlight_lines(code, max_bytes, multiline::rules_for(&self.name));
        // 다른 언어 덩이의 바탕(`<?php … ?>`·`asm … end`)은 편집기 글자색이라 보통 글과 같다 — 빼서 그 안의 숫자·호출도 보강되게
        // (2026-11-12 전수 점검: PHP 코드 전체가 이 바탕이라 `0x1F`·`strlen(` 이 보통 글이었다)
        spans.retain(|(_, k)| *k != TokenKind::HighlightedBlock);
        if cpp::applies(&self.name) {
            spans = cpp::fix(self, code, spans, max_bytes);
        }
        if numbers::marks_numbers(&self.name) {
            spans = numbers::mark_numbers(code, spans, max_bytes);
        }
        if marks_calls(&self.name) { calls::mark_calls(code, spans, max_bytes) } else { spans }
    }

    /// 편집기·코드 블록이 바로 쓰는 `(바이트 범위, 에디터 하이라이트 이름)`: [`Self::highlight_code`] 를
    /// [`TokenKind::capture_name_in`] 으로 바꾸고, 문서 주석은 더 잘게 나눈다(2026-11-12):
    /// - 여러 줄 `/** … */` 의 둘째 줄부터도 문서 주석(엔진은 줄마다 토큰을 따로 내서 첫 줄만 `/**` 로 열렸다).
    /// - 문서 주석 안 XML 태그(`<summary>`·`<param name="x">`·`<see cref="X"/>`)·`@param` → 태그·속성·값 색([`doc_comment_parts`]).
    ///
    /// 보통 글은 빠진다. 결과는 차례대로, 겹치지 않는다.
    pub fn highlight_names(&self, code: &str, max_bytes: usize) -> Vec<(Range<usize>, &'static str)> {
        let spans = self.highlight_code(code, max_bytes);
        let mut out = Vec::with_capacity(spans.len());
        // `/**` 로 연 덩이 주석이 아직 닫히지 않았다
        let mut in_doc_block = false;
        for (range, kind) in spans {
            let text = &code[range.clone()];
            let mut name = kind.capture_name_in(text);
            if kind == TokenKind::Comment {
                let opens = text.starts_with("/**") && !text.starts_with("/**/");
                if in_doc_block {
                    name = Some(doc_tags::DOC);
                }
                if opens {
                    in_doc_block = true;
                }
                if in_doc_block && text[if opens { 3 } else { 0 }..].contains("*/") {
                    in_doc_block = false;
                }
            } else {
                in_doc_block = false;
            }
            match name {
                Some(doc_tags::DOC) => {
                    out.extend(doc_comment_parts(text).into_iter().map(|(r, n)| (range.start + r.start..range.start + r.end, n)))
                }
                Some(n) => out.push((range, n)),
                None => {}
            }
        }
        out
    }
}

impl Definition {
    /// 줄 강조(`HighlightLine`)가 걸린 줄들. 줄 강조가 없는 정의는 빈 목록.
    pub fn line_marks(&self, code: &str) -> Vec<LineMark> {
        if self.line_items.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let bytes = code.as_bytes();
        let (mut pos, mut index) = (0usize, 0usize);
        while pos < code.len() {
            let end = bytes[pos..].iter().position(|&b| b == b'\n' || b == b'\r').map_or(code.len(), |i| pos + i);
            if let Some(item) = lines::find(&self.line_items, &code[pos..end]) {
                out.push(LineMark {
                    line: index,
                    range: pos..end,
                    kind: item.kind,
                    foreground: item.foreground,
                    background: item.background,
                });
            }
            pos = end;
            if bytes.get(pos) == Some(&b'\r') {
                pos += 1;
            }
            if bytes.get(pos) == Some(&b'\n') {
                pos += 1;
            }
            index += 1;
        }
        out
    }
}

/// `PrepareYAMLHighlighter`: 줄마다 뒤에서부터 따옴표 밖 `:` 앞 낱말(`키:`·`키 :`)을 모은다.
fn yaml_keywords(code: &str) -> Vec<String> {
    let mut words = Vec::new();
    for line in code.split(['\n', '\r']) {
        let chars: Vec<char> = line.chars().collect();
        let at = |i: isize| -> char { if i < 0 { '\0' } else { chars.get(i as usize).copied().unwrap_or('\0') } };
        let mut p = chars.len() as isize;
        let mut inside = false;
        while p > 0 {
            let c = at(p);
            if c == '"' || (c == '`' && at(p - 1) == '`') {
                inside = !inside;
            }
            if !inside && c == ':' {
                p -= 1;
                let mut kw = String::from(":");
                while p >= 0 && matches!(at(p), ' ' | '\t') {
                    kw.insert(0, at(p));
                    p -= 1;
                }
                while p >= 0 && !matches!(at(p), ' ' | '\t' | '{' | '(') {
                    kw.insert(0, at(p));
                    p -= 1;
                }
                if kw.trim() != ":" {
                    words.push(kw);
                }
            }
            p -= 1;
        }
    }
    words
}

fn def_cache() -> &'static Mutex<HashMap<String, Option<Arc<Definition>>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<Arc<Definition>>>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// 내장 정의를 이름(`Python`, `SQL - PostgreSQL`, 대소문자 무시)으로. 한 번 만들면 기억한다.
pub fn definition(name: &str) -> Option<Arc<Definition>> {
    let canonical = builtin_names().find(|n| n.eq_ignore_ascii_case(name))?;
    if let Some(hit) = def_cache().lock().ok().and_then(|c| c.get(canonical).cloned()) {
        return hit;
    }
    // 만드는 동안 잠그지 않는다(포함 정의를 읽느라 다른 잠금을 쓴다)
    let built = builtin_json(canonical)
        .and_then(|doc| Definition::from_json(canonical, &doc).ok())
        .map(Arc::new);
    if let Ok(mut c) = def_cache().lock() {
        c.entry(canonical.to_owned()).or_insert_with(|| built.clone());
    }
    built
}

/// 코드 블록 언어(펜스 info string·별칭·확장자) → 내장 정의.
pub fn for_language(lang: &str) -> Option<Arc<Definition>> {
    definition(resolve(lang)?)
}

/// 코드 블록 언어로 `code` 를 강조한다. 모르는 언어면 `None`.
pub fn highlight(lang: &str, code: &str) -> Option<Vec<(Range<usize>, TokenKind)>> {
    Some(for_language(lang)?.highlight(code))
}
