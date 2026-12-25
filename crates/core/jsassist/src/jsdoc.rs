//! JSDoc(docs/36 SQLDoc 와 같은 설계를 JS 에): 함수 바로 위 `/** … */` 문서 주석을 읽고, 결정적 초안을 만들고(AI 없음),
//! `@param` 이름이 실제 인자와 안 맞는지 알린다. 툴킷 독립(편집 계획은 `(범위, 새 글)` 목록).
//!
//! - **읽기** [`parse`]: 첫 단락 요약(설명), 표준 태그 `@param {타입} 이름 설명`(`[이름=기본값]` 선택 인자, `-` 구분자, `a.b` 하위 속성),
//!   `@returns`/`@return`, `@throws`, `@example`(여러 줄), `@deprecated`. 모르는 태그는 [`JsDoc::tags`]에 그대로 남긴다.
//! - **함수 찾기** [`functions`]: 함수 선언·`const f = (…) => …`·`function` 식·클래스 메서드(각각 `export` 포함). 문서 주석은
//!   그 선언 **바로 위**(사이에 공백 줄 없음)의 `/** */`만 인정한다.
//! - **생성** [`plan`]: 고른 줄이 걸친 함수(없으면 캐럿 함수)마다 블록을 넣는다. 인자 이름·기본값에서 타입을 추정한다
//!   (기본값 리터럴 → `number`·`string`·`boolean`·`Array`·`Object`·`Function`, 이름 규칙 `is*`·`count`·`cb` …, 모르면 `*`).
//!   이미 있으면 글을 건드리지 않고 **빠진 `@param`(와 값을 돌려주는데 없는 `@returns`)만** 보충한다. 요약은 비워 두고 고른다.
//! - **진단** [`mismatches`]: `@param` 이름이 인자에 없으면(구조 분해·`arguments` 쓰는 함수는 건너뜀) 정보 진단. 린트가
//!   `jsdoc-param-mismatch`로 낸다.
//! - **마우스 설명** [`hover_at`]: 같은 파일 함수의 선언 이름·호출 자리에서 요약·`@param`·`@returns`.
//!
//! - **AI 요약** [`apply_summary`]·[`ai_code`]: 앱이 "설명" 작업으로 받은 요약 한 단락을 블록의 요약 자리에 넣는 편집(블록이 없으면 [`plan`]
//!   초안과 함께)과 AI 에 보낼 함수 코드(비밀 같은 문자열 리터럴은 `"***"`로 가림, 문서 주석은 뺌). d.ts 는 [`crate::dts`].
//!
//! 안 하는 것: 타입 검사(타입 글은 읽기만, 후속 후보).

use std::collections::HashMap;
use std::ops::Range;

use tree_sitter::Node;

use crate::syntax::{self, node_text};

// ── 읽기 ────────────────────────────────────────────────

/// `@param` 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocParam {
    /// 이름(`options.limit`이면 그대로).
    pub name: String,
    pub ty: Option<String>,
    pub description: String,
    /// `[이름]`·`[이름=기본값]` 꼴.
    pub optional: bool,
    pub default: Option<String>,
    /// 이름 글자의 글 안 범위(진단 자리). 찾지 못하면 그 줄 내용 범위.
    pub name_range: Range<usize>,
}

impl DocParam {
    /// 하위 속성 표기(`a.b`·`a[].b`)를 뗀 맨 앞 이름.
    pub fn base_name(&self) -> &str {
        self.name.split(['.', '[']).next().unwrap_or(&self.name)
    }
}

/// 그 밖 태그(`@throws`·`@example`·모르는 태그 …) 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocTag {
    pub name: String,
    pub ty: Option<String>,
    pub text: String,
}

/// 읽은 문서 주석.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JsDoc {
    /// 태그 앞 글 전체(여러 단락).
    pub description: String,
    pub params: Vec<DocParam>,
    /// `@returns`/`@return`: (타입, 설명).
    pub returns: Option<(Option<String>, String)>,
    pub throws: Vec<DocTag>,
    pub examples: Vec<String>,
    /// `@deprecated`(설명, 비어 있을 수 있다).
    pub deprecated: Option<String>,
    /// 위에 없는 태그들.
    pub tags: Vec<DocTag>,
}

impl JsDoc {
    /// 요약: 설명의 첫 단락(줄을 공백으로 이은 한 줄).
    pub fn summary(&self) -> String {
        let first = self.description.split("\n\n").next().unwrap_or("");
        first.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
    }

    pub fn param(&self, name: &str) -> Option<&DocParam> {
        self.params.iter().find(|p| p.name == name)
    }
}

/// 블록 안 줄 하나.
struct Line {
    /// 이 줄 내용(`*` 머리·앞뒤 공백·`/**`·`*/` 뗀 것) 범위. 글 전체 기준.
    content: Range<usize>,
    /// 줄 끝(줄바꿈 앞, `\r` 포함하지 않음).
    end: usize,
}

fn lines_of(text: &str, r: &Range<usize>) -> Vec<Line> {
    let close = r.end.saturating_sub(2).max(r.start + 3);
    let mut out = Vec::new();
    let mut at = r.start + 3;
    loop {
        let mut end = text[at..close].find('\n').map_or(close, |i| at + i);
        let line_end = end;
        if end > at && text.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }
        let raw = &text[at..end];
        let mut cs = at + (raw.len() - raw.trim_start().len());
        if text[cs..end].starts_with('*') {
            cs += 1;
            if text[cs..end].starts_with(' ') {
                cs += 1;
            }
        }
        let ce = (cs + text[cs..end].trim_end().len()).max(cs);
        out.push(Line { content: cs.min(ce)..ce, end });
        if line_end >= close {
            break;
        }
        at = line_end + 1;
    }
    out
}

/// 태그 한 개가 차지한 줄 범위와 글.
struct RawTag {
    name: String,
    /// 태그 이름 뒤 글(여러 줄은 `\n`으로 잇는다).
    text: String,
    first: usize,
    last: usize,
}

fn raw_tags(text: &str, lines: &[Line]) -> (String, Vec<RawTag>) {
    let mut desc: Vec<&str> = Vec::new();
    let mut tags: Vec<RawTag> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let c = &text[l.content.clone()];
        if let Some(rest) = c.strip_prefix('@') {
            let name_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            tags.push(RawTag { name: rest[..name_end].to_string(), text: rest[name_end..].trim_start().to_string(), first: i, last: i });
        } else if let Some(t) = tags.last_mut() {
            // 끝의 빈 줄(닫는 `*/` 줄 포함)은 태그에 속하지 않는다: 뒤에 내용이 이어질 때만 합친다
            if c.is_empty() {
                continue;
            }
            for _ in t.last + 1..i {
                t.text.push('\n');
            }
            t.text.push('\n');
            t.text.push_str(c);
            t.last = i;
        } else {
            desc.push(c);
        }
    }
    (desc.join("\n").trim().to_string(), tags)
}

/// `{타입}`을 뗀다(중괄호 짝 맞춤). `(타입, 나머지)`.
fn take_type(s: &str) -> (Option<String>, &str) {
    let s = s.trim_start();
    if !s.starts_with('{') {
        return (None, s);
    }
    let mut depth = 0;
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return (Some(s[1..i].trim().to_string()), s[i + 1..].trim_start());
                }
            }
            _ => {}
        }
    }
    (None, s)
}

fn strip_dash(s: &str) -> String {
    let s = s.trim_start();
    s.strip_prefix('-').unwrap_or(s).trim().to_string()
}

fn parse_param(tag: &RawTag, text: &str, lines: &[Line]) -> Option<DocParam> {
    let (ty, rest) = take_type(&tag.text);
    let rest = rest.trim_start();
    let (name_tok, after, optional, default) = if let Some(inner) = rest.strip_prefix('[') {
        let close = inner.find(']')?;
        let body = &inner[..close];
        let (n, d) = match body.split_once('=') {
            Some((n, d)) => (n.trim(), Some(d.trim().to_string())),
            None => (body.trim(), None),
        };
        (n.to_string(), &inner[close + 1..], true, d)
    } else {
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        (rest[..end].to_string(), &rest[end..], false, None)
    };
    if name_tok.is_empty() {
        return None;
    }
    // 이름 자리: 첫 줄에서 찾는다(타입이 여러 줄이면 줄 내용 전체)
    let first = &lines[tag.first];
    let line_text = &text[first.content.clone()];
    let from = line_text.rfind('}').map_or_else(|| line_text.find(char::is_whitespace).unwrap_or(0), |i| i + 1);
    let name_range = line_text[from..]
        .find(name_tok.as_str())
        .map(|i| first.content.start + from + i)
        .map_or(first.content.clone(), |s| s..s + name_tok.len());
    Some(DocParam { name: name_tok, ty, description: strip_dash(after), optional, default, name_range })
}

/// 문서 주석 글(`/** … */`)을 읽는다.
pub fn parse(text: &str, comment: &Range<usize>) -> Option<JsDoc> {
    let c = text.get(comment.clone())?;
    if !c.starts_with("/**") || !c.ends_with("*/") || c.len() < 5 {
        return None;
    }
    let lines = lines_of(text, comment);
    let (description, tags) = raw_tags(text, &lines);
    let mut doc = JsDoc { description, ..Default::default() };
    for t in &tags {
        match t.name.as_str() {
            "param" | "arg" | "argument" => {
                if let Some(p) = parse_param(t, text, &lines) {
                    doc.params.push(p);
                }
            }
            "returns" | "return" => {
                let (ty, rest) = take_type(&t.text);
                doc.returns = Some((ty, strip_dash(rest)));
            }
            "throws" | "throw" | "exception" => {
                let (ty, rest) = take_type(&t.text);
                doc.throws.push(DocTag { name: "throws".into(), ty, text: strip_dash(rest) });
            }
            "example" => doc.examples.push(t.text.trim().to_string()),
            "deprecated" => doc.deprecated = Some(t.text.trim().to_string()),
            other => {
                let (ty, rest) = take_type(&t.text);
                doc.tags.push(DocTag { name: other.to_string(), ty, text: rest.trim().to_string() });
            }
        }
    }
    Some(doc)
}

// ── 함수 찾기 ───────────────────────────────────────────

/// 인자 하나(소스에서).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnParam {
    /// 이름(구조 분해는 `param1`처럼 자리 번호).
    pub name: String,
    /// 기본값 글(`= 10`의 `10`).
    pub default: Option<String>,
    pub rest: bool,
    /// `{a, b}`·`[a, b]` 구조 분해.
    pub destructured: bool,
}

/// 소스의 함수 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnInfo {
    pub name: String,
    pub params: Vec<FnParam>,
    pub is_async: bool,
    /// 값을 돌려주는 `return`이 있다(화살표 식 몸통 포함).
    pub returns_value: bool,
    /// 돌려주는 값들의 공통 타입 추정(모르면 `None`).
    pub return_type: Option<String>,
    /// `arguments`를 쓴다(인자 이름 점검을 건너뛴다).
    pub uses_arguments: bool,
    /// 문서가 붙을 선언 전체(`export` 포함) 범위.
    pub decl: Range<usize>,
    /// 이름 글자 범위.
    pub name_range: Range<usize>,
    /// 바로 위 문서 주석 범위(공백 줄 없이 붙은 `/** */`만).
    pub comment: Option<Range<usize>>,
}

/// 함수와 문서.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnDoc {
    pub info: FnInfo,
    pub doc: Option<JsDoc>,
}

fn is_fn_value(kind: &str) -> bool {
    matches!(kind, "arrow_function" | "function_expression" | "function" | "generator_function")
}

fn expr_type(n: Node, text: &str) -> Option<&'static str> {
    Some(match n.kind() {
        "number" => "number",
        "string" | "template_string" => "string",
        "true" | "false" => "boolean",
        "array" => "Array",
        "object" => "Object",
        "arrow_function" | "function_expression" | "function" => "Function",
        "regex" => "RegExp",
        "new_expression" => {
            let ctor = n.child_by_field_name("constructor").map(|c| node_text(c, text))?;
            match ctor {
                "Date" => "Date",
                "Map" => "Map",
                "Set" => "Set",
                _ => return None,
            }
        }
        _ => return None,
    })
}

/// 몸통을 훑어 (값 반환 여부, 반환 타입 추정, arguments 사용).
fn scan_body(body: Node, text: &str) -> (bool, Option<String>, bool) {
    let mut any = false;
    let mut types: Vec<Option<&'static str>> = Vec::new();
    let mut uses_args = false;
    fn walk<'a>(n: Node<'a>, text: &str, any: &mut bool, types: &mut Vec<Option<&'static str>>, uses_args: &mut bool) {
        let mut c = n.walk();
        for ch in n.children(&mut c) {
            match ch.kind() {
                // 안쪽 함수의 return 은 그 함수 것(화살표는 arguments 를 바깥 것으로 쓰지만 단순하게 건너뛴다)
                "function_declaration" | "function_expression" | "function" | "generator_function_declaration" | "generator_function"
                | "method_definition" | "class_declaration" => continue,
                "arrow_function" => continue,
                "return_statement" => {
                    let mut cc = ch.walk();
                    let val = ch.named_children(&mut cc).find(|x| x.kind() != "comment");
                    if let Some(v) = val {
                        *any = true;
                        types.push(expr_type(v, text));
                    }
                    walk(ch, text, any, types, uses_args);
                }
                "identifier" if node_text(ch, text) == "arguments" => *uses_args = true,
                _ => walk(ch, text, any, types, uses_args),
            }
        }
    }
    if body.kind() == "statement_block" {
        walk(body, text, &mut any, &mut types, &mut uses_args);
    } else {
        // 화살표 식 몸통
        any = true;
        types.push(expr_type(body, text));
        walk(body, text, &mut false, &mut Vec::new(), &mut uses_args);
    }
    let ty = match types.first() {
        Some(Some(t)) if types.iter().all(|x| x == &Some(*t)) => Some((*t).to_string()),
        _ => None,
    };
    (any, ty, uses_args)
}

fn read_params(params: Node, text: &str) -> Vec<FnParam> {
    let mut out = Vec::new();
    if params.kind() == "identifier" {
        return vec![FnParam { name: node_text(params, text).to_string(), default: None, rest: false, destructured: false }];
    }
    let mut c = params.walk();
    for (i, p) in params.named_children(&mut c).enumerate() {
        let pos = i + 1;
        let fp = match p.kind() {
            "identifier" => FnParam { name: node_text(p, text).to_string(), default: None, rest: false, destructured: false },
            "assignment_pattern" => {
                let left = p.child_by_field_name("left");
                let right = p.child_by_field_name("right").map(|r| node_text(r, text).trim().to_string());
                match left {
                    Some(l) if l.kind() == "identifier" => FnParam { name: node_text(l, text).to_string(), default: right, rest: false, destructured: false },
                    _ => FnParam { name: format!("param{pos}"), default: right, rest: false, destructured: true },
                }
            }
            "rest_pattern" => {
                let mut cc = p.walk();
                let id = p.named_children(&mut cc).find(|x| x.kind() == "identifier");
                match id {
                    Some(id) => FnParam { name: node_text(id, text).to_string(), default: None, rest: true, destructured: false },
                    None => FnParam { name: format!("param{pos}"), default: None, rest: true, destructured: true },
                }
            }
            "comment" => continue,
            _ => FnParam { name: format!("param{pos}"), default: None, rest: false, destructured: true },
        };
        out.push(fp);
    }
    out
}

/// `anchor` 바로 위에 붙은 `/** */` 주석(사이가 공백뿐이고 줄바꿈이 많아야 하나).
fn attached_comment(anchor: Node, text: &str) -> Option<Range<usize>> {
    let prev = anchor.prev_sibling().filter(|p| p.kind() == "comment")?;
    let r = prev.byte_range();
    if !text.get(r.clone())?.starts_with("/**") {
        return None;
    }
    let gap = text.get(r.end..anchor.start_byte())?;
    (gap.trim().is_empty() && gap.matches('\n').count() <= 1).then_some(r)
}

fn make_info(name_node: Node, fn_node: Node, anchor: Node, decl_end: usize, text: &str, is_async: bool) -> Option<FnInfo> {
    let params_node = fn_node.child_by_field_name("parameters").or_else(|| fn_node.child_by_field_name("parameter"));
    let params = params_node.map(|p| read_params(p, text)).unwrap_or_default();
    let body = fn_node.child_by_field_name("body")?;
    let (returns_value, return_type, uses_arguments) = scan_body(body, text);
    Some(FnInfo {
        name: node_text(name_node, text).to_string(),
        params,
        is_async,
        returns_value,
        return_type,
        uses_arguments,
        decl: anchor.start_byte()..decl_end,
        name_range: name_node.byte_range(),
        comment: attached_comment(anchor, text),
    })
}

fn has_async(n: Node, text: &str) -> bool {
    let head_end = n.child_by_field_name("body").map_or(n.end_byte(), |b| b.start_byte());
    text.get(n.start_byte()..head_end).is_some_and(|h| h.split(|c: char| !c.is_alphanumeric()).any(|w| w == "async"))
}

fn collect(n: Node, text: &str, out: &mut Vec<FnInfo>) {
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        match ch.kind() {
            "function_declaration" | "generator_function_declaration" => {
                if let Some(name) = ch.child_by_field_name("name") {
                    let anchor = ch.parent().filter(|p| p.kind() == "export_statement").unwrap_or(ch);
                    if let Some(i) = make_info(name, ch, anchor, anchor.end_byte(), text, has_async(ch, text)) {
                        out.push(i);
                    }
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                let anchor = ch.parent().filter(|p| p.kind() == "export_statement").unwrap_or(ch);
                let mut cc = ch.walk();
                let decls: Vec<Node> = ch.named_children(&mut cc).filter(|d| d.kind() == "variable_declarator").collect();
                // 선언 하나에 함수 하나일 때만(`const a = () => 1, b = 2`처럼 섞이면 문서를 붙일 곳이 모호하다)
                if decls.len() == 1
                    && let (Some(name), Some(v)) = (decls[0].child_by_field_name("name"), decls[0].child_by_field_name("value"))
                    && name.kind() == "identifier"
                    && is_fn_value(v.kind())
                    && let Some(i) = make_info(name, v, anchor, anchor.end_byte(), text, has_async(v, text))
                {
                    out.push(i);
                }
            }
            "method_definition" => {
                if let Some(name) = ch.child_by_field_name("name")
                    && let Some(i) = make_info(name, ch, ch, ch.end_byte(), text, has_async(ch, text))
                {
                    out.push(i);
                }
            }
            _ => {}
        }
        collect(ch, text, out);
    }
}

/// 글 안 모든 함수(앞에서 뒤로). 파싱에 실패하면 빈 목록.
pub fn functions(text: &str) -> Vec<FnInfo> {
    let Some(tree) = syntax::parse(text) else { return Vec::new() };
    let mut out = Vec::new();
    collect(tree.root_node(), text, &mut out);
    out.sort_by_key(|f| (f.decl.start, std::cmp::Reverse(f.decl.end)));
    out
}

/// 함수와 그 문서.
pub fn function_docs(text: &str) -> Vec<FnDoc> {
    functions(text)
        .into_iter()
        .map(|info| {
            let doc = info.comment.as_ref().and_then(|c| parse(text, c));
            FnDoc { info, doc }
        })
        .collect()
}

/// 이름 → 문서가 있는 함수(같은 이름이 여럿이면 앞의 것).
pub fn docs_by_name(text: &str) -> HashMap<String, FnDoc> {
    let mut out = HashMap::new();
    if !text.contains("/**") {
        return out;
    }
    for f in function_docs(text) {
        if f.doc.is_some() {
            out.entry(f.info.name.clone()).or_insert(f);
        }
    }
    out
}

// ── 마우스 설명 ─────────────────────────────────────────

/// 마우스 설명 내용.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsDocHover {
    pub range: Range<usize>,
    /// `name(a, b = 1)` 꼴 머리.
    pub signature: String,
    pub doc: JsDoc,
}

/// 함수 머리 글.
pub fn signature(f: &FnInfo) -> String {
    let ps: Vec<String> = f
        .params
        .iter()
        .map(|p| {
            let mut s = if p.rest { format!("...{}", p.name) } else { p.name.clone() };
            if let Some(d) = &p.default {
                s.push_str(&format!(" = {d}"));
            }
            s
        })
        .collect();
    format!("{}{}({})", if f.is_async { "async " } else { "" }, f.name, ps.join(", "))
}

/// `offset`의 낱말이 같은 파일 함수의 선언 이름·호출/참조 자리이고 그 함수에 문서가 있으면 설명을 돌려준다.
pub fn hover_at(text: &str, offset: usize) -> Option<JsDocHover> {
    if !text.contains("/**") {
        return None;
    }
    let word = syntax::word_at(text, offset)?;
    let regions = syntax::regions(text);
    if syntax::region_at(&regions, offset).is_some() {
        return None;
    }
    let name = text.get(word.clone())?;
    let tree = syntax::parse(text)?;
    let node = tree.root_node().descendant_for_byte_range(word.start, word.end)?;
    // 멤버 이름(`x.foo`)은 같은 이름 함수와 무관할 수 있어 건너뛴다(메서드 선언 이름은 허용)
    if node.kind() == "property_identifier" && node.parent().is_some_and(|p| p.kind() == "member_expression") {
        return None;
    }
    let f = docs_by_name(text).remove(name)?;
    let doc = f.doc?;
    Some(JsDocHover { range: word, signature: signature(&f.info), doc })
}

// ── 진단 ────────────────────────────────────────────────

/// 인자에 없는 `@param`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mismatch {
    pub range: Range<usize>,
    /// `@param`에 적힌 이름.
    pub name: String,
    /// 함수 이름.
    pub function: String,
    /// 비슷한 실제 인자 이름.
    pub suggest: Option<String>,
}

fn closest(name: &str, candidates: &[String]) -> Option<String> {
    crate::lint::suggest(name, candidates.iter().map(String::as_str)).map(str::to_string)
}

pub fn mismatches(text: &str) -> Vec<Mismatch> {
    let mut out = Vec::new();
    if !text.contains("@param") && !text.contains("@arg") {
        return out;
    }
    for f in function_docs(text) {
        let Some(doc) = f.doc else { continue };
        if f.info.uses_arguments || f.info.params.iter().any(|p| p.destructured) {
            continue;
        }
        let names: Vec<String> = f.info.params.iter().map(|p| p.name.clone()).collect();
        for p in &doc.params {
            if !names.iter().any(|n| n == p.base_name()) {
                out.push(Mismatch { range: p.name_range.clone(), name: p.base_name().to_string(), function: f.info.name.clone(), suggest: closest(p.base_name(), &names) });
            }
        }
    }
    out
}

// ── 생성 ────────────────────────────────────────────────

/// 인자 타입 추정: 기본값 리터럴 → 이름 규칙 → `*`.
pub fn guess_param_type(p: &FnParam) -> String {
    if p.rest {
        return "...*".into();
    }
    if let Some(d) = &p.default {
        let d = d.trim();
        let first = d.chars().next().unwrap_or(' ');
        let by_default = if d == "true" || d == "false" {
            Some("boolean")
        } else if first.is_ascii_digit() || (first == '-' && d.len() > 1 && d[1..].starts_with(|c: char| c.is_ascii_digit())) {
            Some("number")
        } else if matches!(first, '\'' | '"' | '`') {
            Some("string")
        } else if first == '[' {
            Some("Array")
        } else if first == '{' {
            Some("Object")
        } else if d.contains("=>") || d.starts_with("function") {
            Some("Function")
        } else {
            None
        };
        if let Some(t) = by_default {
            return t.into();
        }
    }
    if p.destructured {
        return "Object".into();
    }
    let n = p.name.to_lowercase();
    let starts = |ps: &[&str]| ps.iter().any(|x| n.starts_with(x) && n[x.len()..].chars().next().is_none_or(|c| p.name.chars().nth(x.len()).is_some_and(|o| o.is_uppercase()) || c == '_'));
    let is = |names: &[&str]| names.contains(&n.as_str());
    if starts(&["is", "has", "can", "should", "enable", "disable"]) || is(&["flag", "force", "verbose", "dryrun", "silent"]) {
        "boolean".into()
    } else if is(&["n", "i", "j", "k", "count", "limit", "offset", "size", "index", "idx", "num", "total", "max", "min", "timeout", "port", "len", "length", "page", "retries", "ms"]) {
        "number".into()
    } else if is(&["name", "path", "sql", "text", "str", "url", "file", "filename", "dir", "title", "message", "msg", "label", "key", "query", "host", "table", "column", "profile", "encoding", "format", "id"]) {
        "string".into()
    } else if is(&["cb", "callback", "fn", "func", "handler", "predicate", "mapper", "reducer", "compare", "comparator"]) {
        "Function".into()
    } else if is(&["opts", "options", "config", "cfg", "params", "settings", "obj", "data", "row", "record", "ctx", "context"]) {
        "Object".into()
    } else if is(&["rows", "items", "list", "args", "values", "names", "ids", "arr", "array", "columns", "records", "results", "keys"]) {
        "Array".into()
    } else {
        "*".into()
    }
}

/// 한 `@param` 줄(앞의 ` * ` 없이).
fn param_line(p: &FnParam) -> String {
    let ty = guess_param_type(p);
    let name = match (&p.default, p.rest) {
        (Some(d), _) => format!("[{}={}]", p.name, d),
        _ => p.name.clone(),
    };
    format!("@param {{{ty}}} {name}")
}

fn returns_line(f: &FnInfo) -> String {
    let ty = f.return_type.clone().unwrap_or_else(|| "*".into());
    let ty = if f.is_async { format!("Promise<{ty}>") } else { ty };
    format!("@returns {{{ty}}}")
}

fn eol_of(text: &str) -> &'static str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

fn indent_of(text: &str, at: usize) -> Option<String> {
    let ls = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let prefix = &text[ls..at];
    prefix.chars().all(|c| c == ' ' || c == '\t').then(|| prefix.to_string())
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// 생성 계획.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JsDocPlan {
    /// (바꿀 자리, 새 글) — 지금 글 기준, 앞에서 뒤로, 겹치지 않음.
    pub edits: Vec<(Range<usize>, String)>,
    /// 편집 뒤 고를 자리(첫 새 블록의 요약 자리).
    pub selection: Option<Range<usize>>,
    pub created: usize,
    pub updated: usize,
    /// 보충한 태그 줄 수.
    pub added: usize,
    /// 인자에 없는 `@param` 이름(지우지 않는다).
    pub unused: Vec<String>,
    /// 대상 함수 수.
    pub functions: usize,
}

/// 대상 함수 번호: 선택이 있으면 선언이 선택 안에서 시작하는 함수(없으면 선택을 품은 가장 안쪽), 없으면 캐럿을 품은 가장 안쪽.
fn targets(text: &str, fns: &[FnInfo], selection: &Range<usize>, caret: usize) -> Vec<usize> {
    let (a, b) = (selection.start.min(selection.end).min(text.len()), selection.end.max(selection.start).min(text.len()));
    let innermost = |at: usize| -> Option<usize> {
        (0..fns.len()).filter(|&i| fns[i].decl.start <= at && at <= fns[i].decl.end).min_by_key(|&i| fns[i].decl.len())
    };
    if a < b && !text[a..b].trim().is_empty() {
        let inside: Vec<usize> = (0..fns.len()).filter(|&i| fns[i].decl.start >= line_start(text, a) && fns[i].decl.start < b).collect();
        if !inside.is_empty() {
            return inside;
        }
        return innermost(a).into_iter().collect();
    }
    innermost(caret).into_iter().collect()
}

/// 새 블록 글과 요약 자리(블록 시작 기준 바이트).
fn render_new(f: &FnInfo, indent: &str, eol: &str) -> (String, Range<usize>) {
    let mut out = format!("{indent}/**{eol}{indent} * ");
    let sum_start = out.len();
    let sum = sum_start..sum_start;
    out.push_str(eol);
    let mut tags: Vec<String> = f.params.iter().map(param_line).collect();
    if f.returns_value {
        tags.push(returns_line(f));
    }
    if !tags.is_empty() {
        out.push_str(&format!("{indent} *{eol}"));
        for t in tags {
            out.push_str(&format!("{indent} * {t}{eol}"));
        }
    }
    out.push_str(&format!("{indent} */{eol}"));
    (out, sum)
}

/// 붙은 블록에 빠진 태그를 보충하는 편집. (편집들, 보충한 줄 수, 문서에만 있는 이름)
fn merge(text: &str, f: &FnInfo, comment: &Range<usize>, doc: &JsDoc, eol: &str) -> (Vec<(Range<usize>, String)>, usize, Vec<String>) {
    let names: Vec<&str> = f.params.iter().map(|p| p.name.as_str()).collect();
    let mut unused = Vec::new();
    if !f.uses_arguments && !f.params.iter().any(|p| p.destructured) {
        for p in &doc.params {
            if !names.contains(&p.base_name()) && !unused.contains(&p.base_name().to_string()) {
                unused.push(p.base_name().to_string());
            }
        }
    }
    let mut new_lines: Vec<String> = Vec::new();
    for p in &f.params {
        if !doc.params.iter().any(|d| d.base_name() == p.name) {
            new_lines.push(param_line(p));
        }
    }
    let missing_returns = f.returns_value && doc.returns.is_none();
    let n_params = new_lines.len();
    if missing_returns {
        new_lines.push(returns_line(f));
    }
    if new_lines.is_empty() {
        return (Vec::new(), 0, unused);
    }
    let added = new_lines.len();
    let lines = lines_of(text, comment);
    let (_, tags) = raw_tags(text, &lines);
    let indent = indent_of(text, comment.start).unwrap_or_default();
    // 한 줄 블록(`/** 설명 */`)은 여러 줄 블록으로 다시 쓴다(설명 글은 그대로)
    if lines.len() == 1 {
        let body = text[lines[0].content.clone()].to_string();
        let mut out = format!("/**{eol}");
        if !body.is_empty() {
            out.push_str(&format!("{indent} * {body}{eol}{indent} *{eol}"));
        } else {
            out.push_str(&format!("{indent} *{eol}"));
        }
        for l in &new_lines {
            out.push_str(&format!("{indent} * {l}{eol}"));
        }
        out.push_str(&format!("{indent} */"));
        let _ = n_params;
        return (vec![(comment.clone(), out)], added, unused);
    }
    // 삽입 자리: 마지막 @param 태그 줄 뒤, 없으면 첫 태그 앞, 없으면 설명 뒤(빈 줄 하나 두고)
    let last_param = tags.iter().filter(|t| matches!(t.name.as_str(), "param" | "arg" | "argument")).map(|t| t.last).max();
    let (at, lead_blank, trail_blank) = match (last_param, tags.first()) {
        (Some(i), _) => (lines[i].end + 1, false, false),
        (None, Some(t)) => (line_start(text, lines[t.first].content.start), false, false),
        (None, None) => {
            // 마지막 내용 줄 뒤. 설명이 있으면 빈 줄을 하나 둔다.
            let last_content = (0..lines.len()).rev().find(|&i| !lines[i].content.is_empty());
            match last_content {
                Some(i) if i + 1 < lines.len() => (lines[i].end + 1, true, false),
                Some(i) => (lines[i].end, true, false),
                None => (line_start(text, lines[lines.len() - 1].content.start), false, false),
            }
        }
    };
    let _ = trail_blank;
    let mut ins = String::new();
    // 닫는 `*/`가 마지막 내용 줄 끝에 붙은 경우(`/** a\n * b */`)는 줄을 나눈다
    let closes_on_content = at == lines[lines.len() - 1].end && !text[lines[lines.len() - 1].content.clone()].is_empty() && at > 0 && lines.len() > 1;
    if closes_on_content {
        ins.push_str(eol);
    }
    if lead_blank && !text[..at].trim_end().ends_with("/**") {
        ins.push_str(&format!("{indent} *{eol}"));
    }
    for (k, l) in new_lines.iter().enumerate() {
        ins.push_str(&format!("{indent} * {l}"));
        if k + 1 < new_lines.len() || !closes_on_content {
            ins.push_str(eol);
        }
    }
    if closes_on_content {
        ins.push_str(&format!("{eol}{indent} "));
    }
    (vec![(at..at, ins)], added, unused)
}

/// 생성·갱신 계획(고른 줄이 걸친 함수마다, 선택이 없으면 캐럿 함수).
pub fn plan(text: &str, selection: Range<usize>, caret: usize) -> JsDocPlan {
    let fns = functions(text);
    let eol = eol_of(text);
    let mut out = JsDocPlan::default();
    let chosen = targets(text, &fns, &selection, caret);
    out.functions = chosen.len();
    let mut first_new: Option<(usize, Range<usize>)> = None;
    for i in chosen {
        let f = &fns[i];
        match &f.comment {
            None => {
                let Some(indent) = indent_of(text, f.decl.start) else {
                    out.functions -= 1;
                    continue;
                };
                let at = line_start(text, f.decl.start);
                let (block, sum) = render_new(f, &indent, eol);
                if first_new.is_none() {
                    first_new = Some((at, sum));
                }
                out.edits.push((at..at, block));
                out.created += 1;
            }
            Some(c) => {
                let Some(doc) = parse(text, c) else { continue };
                let (edits, added, unused) = merge(text, f, c, &doc, eol);
                if added > 0 {
                    out.updated += 1;
                    out.added += added;
                }
                out.edits.extend(edits);
                for u in unused {
                    if !out.unused.contains(&u) {
                        out.unused.push(u);
                    }
                }
            }
        }
    }
    out.edits.sort_by_key(|(r, _)| r.start);
    if let Some((at, sum)) = first_new {
        let shift: isize = out.edits.iter().take_while(|(r, _)| r.start < at).map(|(r, s)| s.len() as isize - r.len() as isize).sum();
        let base = (at as isize + shift) as usize;
        out.selection = Some(base + sum.start..base + sum.end);
    }
    out
}

// ── AI 요약 채우기(docs/36 SQLDoc 와 같은 방식) ─────────────

/// 요약 한 줄을 안전한 글로(줄바꿈 하나로, `*/` 끊기).
fn safe_summary(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").replace("*/", "* /")
}

/// 붙은 블록의 요약(설명 첫 단락)을 `summary` 한 줄로 바꾸는 편집. 요약이 없으면 새로 넣는다. 빈 요약이면 `None`.
pub fn replace_summary(text: &str, comment: &Range<usize>, summary: &str) -> Option<(Range<usize>, String)> {
    let summary = safe_summary(summary);
    if summary.is_empty() || !text.get(comment.clone())?.starts_with("/**") {
        return None;
    }
    let eol = eol_of(text);
    let indent = indent_of(text, comment.start).unwrap_or_default();
    let lines = lines_of(text, comment);
    let (_, tags) = raw_tags(text, &lines);
    let first_tag = tags.first().map_or(lines.len(), |t| t.first);
    let desc = &lines[..first_tag];
    if let Some(k0) = desc.iter().position(|l| !l.content.is_empty()) {
        let k1 = desc[k0..].iter().position(|l| l.content.is_empty()).map_or(desc.len(), |n| k0 + n);
        return Some((desc[k0].content.start..desc[k1 - 1].content.end, summary));
    }
    // 설명이 없다
    if lines.len() == 1 {
        let content = text[lines[0].content.clone()].to_string();
        if content.is_empty() {
            return Some((comment.clone(), format!("/** {summary} */")));
        }
        // 한 줄 블록 `/** @param … */` → 여러 줄로
        return Some((
            comment.clone(),
            format!("/**{eol}{indent} * {summary}{eol}{indent} *{eol}{indent} * {content}{eol}{indent} */"),
        ));
    }
    let last = lines.len() - 1;
    // 빈 요약 줄(` * `, 첫 줄·마지막 줄이 아닌 것)
    if let Some((_, l)) = desc.iter().enumerate().find(|(i, _)| *i > 0 && *i != last) {
        let at = l.content.start;
        let lead = if text[..at].ends_with('*') { " " } else { "" };
        return Some((at..l.content.end, format!("{lead}{summary}")));
    }
    if lines[0].content.is_empty() {
        // `/**` 줄 다음에 요약 줄을 넣는다
        return Some((lines[0].end..lines[0].end, format!("{eol}{indent} * {summary}")));
    }
    Some((comment.start + 3..comment.start + 3, format!("{eol}{indent} * {summary}{eol}{indent} * ")))
}

/// 요약을 채울 함수: 캐럿이 문서 주석 안이면 그 주석이 붙은 함수, 아니면 캐럿을 품은 가장 안쪽 함수.
fn ai_target(text: &str, fns: &[FnInfo], caret: usize) -> Option<usize> {
    if let Some(i) = (0..fns.len()).find(|&i| fns[i].comment.as_ref().is_some_and(|c| c.start <= caret && caret <= c.end)) {
        return Some(i);
    }
    (0..fns.len()).filter(|&i| fns[i].decl.start <= caret && caret <= fns[i].decl.end).min_by_key(|&i| fns[i].decl.len()).filter(|_| !text.is_empty())
}

/// AI 에 보낼 함수 하나(이름·본문 코드 — 비밀처럼 보이는 문자열은 가림).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiCode {
    pub name: String,
    /// 선언 전체(문서 주석은 뺀다), 비밀 리터럴은 `"***"`로 가려짐, 최대 [`AI_CODE_MAX`]자.
    pub code: String,
    /// 이미 문서 블록이 붙어 있다.
    pub has_doc: bool,
}

/// 보내는 코드 길이 상한(글자).
pub const AI_CODE_MAX: usize = 12_000;

/// 캐럿 함수의 본문 코드(가림 처리). 함수가 없으면 `None`.
pub fn ai_code(text: &str, caret: usize) -> Option<AiCode> {
    let fns = functions(text);
    let f = &fns[ai_target(text, &fns, caret)?];
    let redacted = redact_range(text, f.decl.clone());
    let mut code = redacted;
    if code.chars().count() > AI_CODE_MAX {
        code = code.chars().take(AI_CODE_MAX).collect::<String>() + "\n// … (잘림)";
    }
    Some(AiCode { name: f.name.clone(), code, has_doc: f.comment.is_some() })
}

fn secret_name(name: &str) -> bool {
    let n = name.to_lowercase();
    ["pass", "pwd", "secret", "token", "apikey", "api_key", "api-key", "key", "auth", "credential", "cookie", "bearer", "private", "signature"]
        .iter()
        .any(|w| n.contains(w))
}

fn secret_value(s: &str) -> bool {
    let t = s.trim_matches(|c| c == '\'' || c == '"' || c == '`');
    let low = t.to_lowercase();
    if low.starts_with("bearer ") || low.starts_with("basic ") || low.starts_with("sk-") || low.starts_with("ghp_") || low.starts_with("xox") || low.starts_with("akia") {
        return true;
    }
    // URL 안 `user:password@`
    if let Some(i) = t.find("://") {
        let rest = &t[i + 3..];
        let host_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        if let Some(at) = rest[..host_end].find('@') {
            if rest[..at].contains(':') {
                return true;
            }
        }
    }
    // 길고 공백 없는 영숫자 섞인 덩어리(토큰·키)
    t.chars().count() >= 24
        && !t.chars().any(char::is_whitespace)
        && t.chars().any(|c| c.is_ascii_digit())
        && t.chars().any(|c| c.is_ascii_alphabetic())
        && (!t.contains('/') || t.contains("=="))
}

/// 문자열 노드가 놓인 자리의 이름(변수·속성·대입 대상).
fn owner_name(n: Node, text: &str) -> Option<String> {
    let p = n.parent()?;
    match p.kind() {
        "variable_declarator" => p.child_by_field_name("name").map(|x| node_text(x, text).to_string()),
        "pair" => p.child_by_field_name("key").map(|x| node_text(x, text).trim_matches(|c| c == '\'' || c == '"').to_string()),
        "assignment_expression" | "augmented_assignment_expression" => p.child_by_field_name("left").map(|x| node_text(x, text).to_string()),
        "arguments" => {
            // `headers.set('Authorization', 'x')`·`secret('name')` 같은 호출: 앞 인자 문자열이 비밀 이름이면 뒤 인자 가림
            let mut c = p.walk();
            let prev = p.named_children(&mut c).take_while(|x| x.id() != n.id()).last();
            prev.filter(|x| x.kind() == "string").map(|x| node_text(x, text).trim_matches(|c| c == '\'' || c == '"').to_string())
        }
        _ => None,
    }
}

fn collect_secret_literals(n: Node, text: &str, range: &Range<usize>, out: &mut Vec<Range<usize>>) {
    if n.end_byte() <= range.start || n.start_byte() >= range.end {
        return;
    }
    if matches!(n.kind(), "string" | "template_string") {
        let raw = node_text(n, text);
        let by_name = owner_name(n, text).is_some_and(|o| secret_name(&o)) && raw.trim_matches(|c| c == '\'' || c == '"' || c == '`').len() > 0;
        if by_name || secret_value(raw) {
            out.push(n.byte_range());
        }
        return;
    }
    let mut c = n.walk();
    for ch in n.children(&mut c) {
        collect_secret_literals(ch, text, range, out);
    }
}

/// `range`의 글에서 비밀처럼 보이는 문자열 리터럴을 `"***"`로 가린다(이름이 비밀 같은 변수·속성에 대입된 문자열, `Bearer …`,
/// `user:pass@` URL, 길고 공백 없는 토큰). 환경 변수 값은 코드에 없다(`env.get('이름')`의 이름만).
fn redact_range(text: &str, range: Range<usize>) -> String {
    let Some(tree) = syntax::parse(text) else { return text[range].to_string() };
    let mut hits = Vec::new();
    collect_secret_literals(tree.root_node(), text, &range, &mut hits);
    hits.sort_by_key(|r| r.start);
    let mut out = String::new();
    let mut at = range.start;
    for r in hits {
        if r.start < at || r.end > range.end {
            continue;
        }
        out.push_str(&text[at..r.start]);
        out.push_str("\"***\"");
        at = r.end;
    }
    out.push_str(&text[at..range.end]);
    out
}

/// AI 요약을 넣는 편집(하나의 편집으로 합쳐 Ctrl+Z 한 번).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummaryEdit {
    /// 지금 글에서 바꿀 자리.
    pub range: Range<usize>,
    pub new_text: String,
    /// 편집 뒤 고를 자리(요약 글).
    pub selection: Range<usize>,
    /// 블록이 없어 초안(`@param`·`@returns` 태그)과 함께 새로 만들었다.
    pub created: bool,
}

/// 캐럿 함수의 문서 블록에 `summary`를 반영한다. 블록이 없으면 [`plan`] 초안을 먼저 만들고 그 요약 자리에 넣는다.
pub fn apply_summary(text: &str, caret: usize, summary: &str) -> Option<SummaryEdit> {
    let fns = functions(text);
    let i = ai_target(text, &fns, caret)?;
    let f = &fns[i];
    let (text1, created) = match &f.comment {
        Some(_) => (text.to_string(), false),
        None => {
            let p = plan(text, f.name_range.start..f.name_range.start, f.name_range.start);
            if p.edits.is_empty() {
                return None;
            }
            let mut s = text.to_string();
            for (r, new) in p.edits.iter().rev() {
                s.replace_range(r.clone(), new);
            }
            (s, true)
        }
    };
    let fns1 = functions(&text1);
    let c = fns1.get(i)?.comment.clone()?;
    let (r, new) = replace_summary(&text1, &c, summary)?;
    let mut text2 = text1.clone();
    text2.replace_range(r.clone(), &new);
    // 앞뒤 공통 부분을 떼어 하나의 편집으로
    let a = text.as_bytes();
    let b = text2.as_bytes();
    let mut pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while !text.is_char_boundary(pre) || !text2.is_char_boundary(pre) {
        pre -= 1;
    }
    let max_suf = a.len().min(b.len()) - pre;
    let mut suf = a.iter().rev().zip(b.iter().rev()).take(max_suf).take_while(|(x, y)| x == y).count();
    while !text.is_char_boundary(a.len() - suf) || !text2.is_char_boundary(b.len() - suf) {
        suf -= 1;
    }
    let range = pre..a.len() - suf;
    let new_text = text2[pre..b.len() - suf].to_string();
    let lead = new.len() - new.trim_start().len();
    let selection = r.start + lead..r.start + new.len();
    Some(SummaryEdit { range, new_text, selection, created })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_of(src: &str) -> JsDoc {
        let r = 0..src.len();
        parse(src, &r).unwrap()
    }

    /// 계획을 적용한 글.
    fn apply(text: &str, p: &JsDocPlan) -> String {
        let mut s = text.to_string();
        for (r, new) in p.edits.iter().rev() {
            s.replace_range(r.clone(), new);
        }
        s
    }

    #[test]
    fn parses_summary_params_returns_and_tags() {
        let d = doc_of("/**\n * 합계를 구한다.\n * 둘째 줄.\n *\n * 다음 단락\n * @param {number} a 첫째\n * @param {Object} [opts={}] - 옵션\n *   이어짐\n * @param {number} opts.limit 한도\n * @returns {number} 합\n * @throws {Error} 실패\n * @example\n * sum(1, 2)\n * @deprecated 쓰지 마\n * @since 1.0\n */");
        assert_eq!(d.summary(), "합계를 구한다. 둘째 줄.");
        assert!(d.description.contains("다음 단락"));
        assert_eq!(d.params.len(), 3);
        assert_eq!((d.params[0].name.as_str(), d.params[0].ty.as_deref(), d.params[0].description.as_str()), ("a", Some("number"), "첫째"));
        assert!(d.params[1].optional && d.params[1].default.as_deref() == Some("{}"));
        assert!(d.params[1].description.starts_with("옵션"), "{:?}", d.params[1]);
        assert_eq!(d.params[2].base_name(), "opts");
        assert_eq!(d.returns, Some((Some("number".into()), "합".into())));
        assert_eq!(d.throws.len(), 1);
        assert_eq!(d.examples, ["sum(1, 2)"]);
        assert_eq!(d.deprecated.as_deref(), Some("쓰지 마"));
        assert_eq!(d.tags[0].name, "since");
        assert!(parse("/* x */", &(0..7)).is_none(), "일반 주석은 문서가 아니다");
        let one = doc_of("/** 한 줄 */");
        assert_eq!(one.summary(), "한 줄");
    }

    #[test]
    fn finds_functions_of_every_shape() {
        let src = "function a(x, y = 2) { return x }\nexport const b = async (...r) => 1\nconst c = function (o = {}) {}\nclass K {\n  m(p) { return [p] }\n  static async s() {}\n}\nconst d = 5, e = () => 1\n";
        let f = functions(src);
        let names: Vec<&str> = f.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c", "m", "s"], "선언 둘 이상 섞인 const 는 건너뛴다");
        assert_eq!(f[0].params[1].default.as_deref(), Some("2"));
        assert!(f[0].returns_value && f[1].returns_value && !f[2].returns_value);
        assert!(f[1].is_async && f[1].params[0].rest);
        assert_eq!(f[3].return_type.as_deref(), Some("Array"));
        assert!(src[f[1].decl.clone()].starts_with("export const b"));
    }

    #[test]
    fn creates_a_draft_with_guessed_types() {
        let src = "function pick(rows, limit = 10, isDry, name = 'x', cb, mystery) {\n  return rows\n}\n";
        let p = plan(src, 0..0, 3);
        assert_eq!((p.created, p.functions), (1, 1));
        let out = apply(src, &p);
        let want = "/**\n * \n *\n * @param {Array} rows\n * @param {number} [limit=10]\n * @param {boolean} isDry\n * @param {string} [name='x']\n * @param {Function} cb\n * @param {*} mystery\n * @returns {*}\n */\nfunction pick";
        assert!(out.starts_with(want), "{out}");
        let sel = p.selection.clone().unwrap();
        assert!(sel.is_empty() && out[..sel.start].ends_with(" * "), "요약 자리: {sel:?}");
    }

    #[test]
    fn keeps_indent_crlf_and_arrow_value() {
        let src = "class K {\r\n\tgo(a) { return 1 }\r\n}\r\nconst f = async n => n * 2\r\n";
        let p = plan(src, 0..src.len(), 0);
        assert_eq!(p.created, 2, "{p:?}");
        let out = apply(src, &p);
        assert!(out.contains("\t/**\r\n\t * \r\n\t *\r\n\t * @param {*} a\r\n\t * @returns {number}\r\n\t */\r\n\tgo(a)"), "{out:?}");
        assert!(out.contains("@param {number} n\r\n * @returns {Promise<*>}\r\n */\r\nconst f"), "{out:?}");
        assert!(!out.replace("\r\n", "").contains('\n'), "줄 끝 혼합 없음");
    }

    #[test]
    fn merges_only_missing_tags_and_keeps_text() {
        let src = "/**\n * 설명 그대로\n * @param {string} a 첫째\n * @throws {Error}\n */\nfunction f(a, b = true) { return 'x' }\n";
        let p = plan(src, 0..0, src.find("function").unwrap() + 3);
        assert_eq!((p.created, p.updated, p.added), (0, 1, 2));
        let out = apply(src, &p);
        assert_eq!(out, "/**\n * 설명 그대로\n * @param {string} a 첫째\n * @param {boolean} [b=true]\n * @returns {string}\n * @throws {Error}\n */\nfunction f(a, b = true) { return 'x' }\n");
        // 다시 만들면 바뀌는 것이 없다
        let p2 = plan(&out, 0..0, out.find("function").unwrap() + 3);
        assert!(p2.edits.is_empty(), "{p2:?}");
    }

    #[test]
    fn merge_handles_one_line_and_description_only_blocks() {
        let one = "/** 한 줄 */\nfunction f(a) {}\n";
        let out = apply(one, &plan(one, 0..0, one.find("function").unwrap()));
        assert_eq!(out, "/**\n * 한 줄\n *\n * @param {*} a\n */\nfunction f(a) {}\n");
        let desc = "/**\n * 설명\n */\nfunction g(a) {}\n";
        let out = apply(desc, &plan(desc, 0..0, desc.find("function").unwrap()));
        assert_eq!(out, "/**\n * 설명\n *\n * @param {*} a\n */\nfunction g(a) {}\n");
        let empty = "/**\n */\nfunction h(a) {}\n";
        let out = apply(empty, &plan(empty, 0..0, empty.find("function").unwrap()));
        assert!(out.contains(" * @param {*} a\n */\nfunction h"), "{out:?}");
    }

    #[test]
    fn selection_covers_each_declared_function_and_caret_picks_innermost() {
        let src = "function outer() {\n  function inner(x) {}\n}\nfunction other(y) {}\n";
        let caret_inner = src.find("x)").unwrap();
        assert_eq!(plan(src, 0..0, caret_inner).edits.len(), 1);
        assert!(apply(src, &plan(src, 0..0, caret_inner)).contains("  /**\n   * \n   *\n   * @param {*} x\n   */\n  function inner"));
        let all = plan(src, 0..src.len(), 0);
        assert_eq!(all.created, 3);
        assert_eq!(plan("let a = 1\n", 0..0, 2).functions, 0, "함수가 없으면 대상 없음");
    }

    #[test]
    fn detects_param_mismatches_with_a_suggestion() {
        let src = "/**\n * @param {string} nmae\n * @param {number} limit\n * @param {Object} opts.deep\n */\nfunction f(name, limit, opts) {}\n/** @param x */\nfunction g({ a }) {}\n/** @param zzz */\nfunction h() { return arguments.length }\n";
        let m = mismatches(src);
        assert_eq!(m.len(), 1, "{m:?}");
        assert_eq!((m[0].name.as_str(), m[0].function.as_str(), m[0].suggest.as_deref()), ("nmae", "f", Some("name")));
        assert_eq!(&src[m[0].range.clone()], "nmae");
        assert_eq!(plan(src, 0..0, src.find("function f").unwrap() + 3).unused, ["nmae"]);
    }

    #[test]
    fn hover_finds_documented_functions_at_declaration_and_calls() {
        let src = "/**\n * 두 수를 더한다.\n * @param {number} a 앞\n * @returns {number} 합\n */\nfunction add(a, b = 1) { return a + b }\nconst r = add(1)\nobj.add(2)\n";
        let at_decl = hover_at(src, src.find("add(a").unwrap() + 1).unwrap();
        assert_eq!(at_decl.signature, "add(a, b = 1)");
        assert_eq!(at_decl.doc.summary(), "두 수를 더한다.");
        assert!(hover_at(src, src.find("add(1)").unwrap() + 1).is_some(), "호출 자리");
        assert!(hover_at(src, src.find("add(2)").unwrap() + 1).is_none(), "멤버 접근은 건너뛴다");
        assert!(hover_at("function f() {}\nf()", 16).is_none(), "문서 없음");
    }
}

#[cfg(test)]
mod korean_tests {
    use super::*;

    #[test]
    fn merge_with_korean_text_and_mismatched_param() {
        let src = "/**\n * 인사한다.\n * @param {string} nmae 이름\n */\nfunction greet(name, times = 2) {\n  return name\n}\n\ngre";
        let p = plan(src, 0..0, src.find("return").unwrap() + 2);
        let mut s = src.to_string();
        for (r, new) in p.edits.iter().rev() {
            s.replace_range(r.clone(), new);
        }
        assert!(s.starts_with("/**\n * 인사한다.\n * @param {string} nmae 이름\n * @param {string} name\n * @param {number} [times=2]\n * @returns {*}\n */\nfunction greet"), "{s:?}");
    }
}

#[cfg(test)]
mod ai_tests {
    use super::*;

    fn splice(text: &str, e: &SummaryEdit) -> String {
        let mut s = text.to_string();
        s.replace_range(e.range.clone(), &e.new_text);
        s
    }

    #[test]
    fn summary_replaces_first_paragraph_and_keeps_tags() {
        let src = "/**
 * 낡은 요약.
 * 이어지는 줄.
 *
 * 둘째 단락.
 * @param {number} a 앞
 */
function f(a) {}
";
        let e = apply_summary(src, src.find("f(a)").unwrap(), "새 요약").unwrap();
        let out = splice(src, &e);
        assert!(out.contains(" * 새 요약
 *
 * 둘째 단락.
 * @param {number} a 앞"), "{out}");
        assert_eq!(&out[e.selection.clone()], "새 요약");
        assert!(!e.created);
    }

    #[test]
    fn summary_fills_empty_blocks_in_each_shape() {
        for (src, want) in [
            ("/** */
function f() {}
", "/** 요약 */"),
            ("/**
 */
function f() {}
", "/**
 * 요약
 */"),
            ("/**
 * @param {number} a
 */
function f(a) {}
", "요약"),
            ("/** @param {number} a */
function f(a) {}
", "요약"),
        ] {
            let e = apply_summary(src, src.find("function").unwrap() + 3, "요약").unwrap_or_else(|| panic!("{src}"));
            let out = splice(src, &e);
            assert!(out.contains(want), "{out}");
            assert!(parse(&out, &(out.find("/**").unwrap()..out.find("*/").unwrap() + 2)).is_some_and(|d| d.summary() == "요약"), "{out}");
        }
    }

    #[test]
    fn summary_without_block_creates_draft_with_tags() {
        let src = "const x = 1;
async function load(name, limit = 10) {
  return await db.select(name)
}
";
        let e = apply_summary(src, src.find("load").unwrap(), "읽는다.").unwrap();
        assert!(e.created);
        let out = splice(src, &e);
        assert!(out.contains("/**
 * 읽는다.
 *
 * @param {string} name
 * @param {number} [limit=10]
 * @returns {Promise<*>}
 */
async function load"), "{out}");
        assert_eq!(&out[e.selection.clone()], "읽는다.");
        // 한 번의 편집이다(앞 `const x` 줄은 그대로)
        assert!(e.range.start >= src.find("async").unwrap() - 1);
    }

    #[test]
    fn summary_keeps_indent_in_classes_and_blocks_end_marker() {
        let src = "class A {
  m(a) {}
}
";
        let e = apply_summary(src, src.find("m(a)").unwrap(), "끝 */ 위험").unwrap();
        let out = splice(src, &e);
        assert!(out.contains("  /**
   * 끝 * / 위험"), "{out}");
    }

    #[test]
    fn nothing_without_function_or_summary() {
        assert!(apply_summary("const a = 1;
", 3, "x").is_none());
        let src = "function f() {}
";
        assert!(apply_summary(src, 3, "   ").is_none());
        assert!(ai_code("const a = 1;
", 3).is_none());
    }

    #[test]
    fn sent_code_hides_secret_looking_literals_but_keeps_logic() {
        let src = "/** 이미 있는 문서. */
function call(url) {
  const password = 'hunter2';
  const headers = { Authorization: 'Bearer abc.def', Accept: 'json' };
  const u = 'https://bob:pw@example.com/x';
  const t = 'aB3dE5gH7jK9mN1pQ3sT5vX7zA9cD1';
  const keep = 'select * from orders';
  return rest.get(url, { headers })
}
";
        let c = ai_code(src, src.find("call").unwrap()).unwrap();
        assert!(c.has_doc && c.name == "call");
        assert!(!c.code.contains("hunter2") && !c.code.contains("abc.def") && !c.code.contains("bob:pw") && !c.code.contains("aB3dE5"), "{}", c.code);
        assert!(c.code.contains("const password = \"***\"") && c.code.contains("Accept: 'json'") && c.code.contains("select * from orders"), "{}", c.code);
        assert!(!c.code.contains("이미 있는 문서"), "문서 주석은 보내지 않는다: {}", c.code);
    }

    #[test]
    fn sent_code_is_capped() {
        let body = "x".repeat(AI_CODE_MAX + 500);
        let src = format!("function f() {{
  // {body}
}}
");
        let c = ai_code(&src, 5).unwrap();
        assert!(c.code.chars().count() <= AI_CODE_MAX + 20 && c.code.ends_with("(잘림)"));
    }
}

