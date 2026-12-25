//! 스크립트의 JSDoc(`@param`·`@returns` 타입)에서 TypeScript 선언 파일(`.d.ts`) 글을 만든다. 툴킷 독립(GPUI를 모른다).
//!
//! - 대상: 최상위 함수 선언·`const f = (…) => …`/`function` 식(각각 `export` 포함)·클래스 선언(생성자·메서드·`static`·`get`).
//!   함수 안의 함수는 내보내지 않는다. 클래스 필드·비공개(`#x`) 이름·`set` 접근자는 건너뛴다.
//! - 모양: `declare function f(a: number, b?: string): Promise<void>;` — 문서 요약이 있으면 `/** 요약 */`을 위에 붙이고,
//!   `export`가 있던 선언은 `export declare …`로 쓴다. `@typedef {T} 이름`은 `type 이름 = T;`로 옮긴다.
//! - 타입 변환: `{number}`·`{string[]}`·`{Object}`→`object`·`{?T}`→`T | null`·`{*}`→`any`·유니온·`Array<T>`·`Object<K,V>`→`Record<K, V>`·
//!   `Promise<T>`·`function(a, b): R`·`{{a: number}}` 레코드·리터럴 타입·`T=`/`[a=1]` 선택 인자·`...T` 나머지 인자.
//!   바꾸지 못하는 타입(모르는 이름, 문법 오류, 스크립트 전용 `Result` 같은 이름)은 `any /* 원래 글 */`로 쓰고 [`Dts::fallbacks`]에 센다.
//!   문서에 타입이 없는 인자는 `any`, 반환은 값을 돌려주면 `any`·아니면 `void`(`async`는 `Promise<…>`).
//! - 타입 검사는 하지 않는다(스크립트를 TS 로 검사하는 일은 후속 후보).

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use tree_sitter::Node;

use crate::jsdoc::{self, FnDoc, FnInfo, JsDoc};
use crate::syntax::{self, node_text};

/// 생성 결과.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Dts {
    /// 선언 파일 글(끝에 줄바꿈 하나). 선언이 없으면 빈 글.
    pub text: String,
    /// 내보낸 선언 수(함수·클래스·`type`).
    pub declarations: usize,
    /// `any`로 대신한 타입 글(중복 포함).
    pub fallbacks: Vec<String>,
}

/// 스크립트 전용 이름(별도 선언이 없으면 TS 가 모른다) — `any /* 이름 */`로 쓴다.
const SCRIPT_ONLY: &[&str] = &["Result", "Connection", "Cursor", "Chart", "Decimal", "Response", "RestError", "PermissionError"];

/// 그대로 쓸 수 있는 TS 표준 이름.
const KNOWN: &[&str] = &[
    "Date", "RegExp", "Error", "Map", "Set", "WeakMap", "WeakSet", "Promise", "Array", "Uint8Array", "Int32Array", "Float64Array", "ArrayBuffer",
    "Record", "Partial", "Readonly", "BigInt64Array", "Iterable", "Iterator", "AsyncIterable",
];

// ── JSDoc 타입 → TS 타입 ─────────────────────────────────

struct Conv<'a> {
    s: &'a str,
    at: usize,
    names: &'a HashSet<String>,
    fallbacks: Vec<String>,
}

/// 변환 결과.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    pub ty: String,
    /// `T=`로 끝났다(선택 인자 표시).
    pub optional: bool,
    /// `...T`로 시작했다(나머지 인자).
    pub rest: bool,
    /// `any`로 대신한 글.
    pub fallbacks: Vec<String>,
}

/// 문서 타입 글 하나를 TS 타입으로. `names` = 이 파일에서 선언한 이름(클래스·typedef).
pub fn convert_type(js: &str, names: &HashSet<String>) -> Converted {
    let mut c = Conv { s: js.trim(), at: 0, names, fallbacks: Vec::new() };
    let mut rest = false;
    c.ws();
    if c.s[c.at..].starts_with("...") {
        c.at += 3;
        rest = true;
    }
    let parsed = c.union();
    c.ws();
    let mut optional = false;
    if parsed.is_some() && c.at < c.s.len() && &c.s[c.at..] == "=" {
        c.at += 1;
        optional = true;
    }
    match parsed {
        Some(ty) if c.at >= c.s.len() => {
            let ty = if rest && !ty.ends_with("[]") { format!("{}[]", paren_if_needed(&ty)) } else { ty };
            Converted { ty, optional, rest, fallbacks: c.fallbacks }
        }
        _ => Converted { ty: format!("any /* {} */", js.trim().replace("*/", "* /")), optional: false, rest, fallbacks: vec![js.trim().to_string()] },
    }
}

/// 맨 앞 `(`가 맨 끝 `)`와 짝이다.
fn wrapped(t: &str) -> bool {
    if !t.starts_with('(') || !t.ends_with(')') {
        return false;
    }
    let mut depth = 0;
    for (i, ch) in t.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i == t.len() - 1;
                }
            }
            _ => {}
        }
    }
    false
}

fn paren_if_needed(t: &str) -> String {
    if wrapped(t) && !t.contains("=>") {
        return t.to_string();
    }
    if t.contains('|') || t.contains("=>") || t.contains('&') { format!("({t})") } else { t.to_string() }
}

impl Conv<'_> {
    fn ws(&mut self) {
        while self.at < self.s.len() && self.s.as_bytes()[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }

    fn eat(&mut self, lit: &str) -> bool {
        self.ws();
        if self.s[self.at..].starts_with(lit) {
            self.at += lit.len();
            true
        } else {
            false
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.ws();
        self.s[self.at..].chars().next()
    }

    fn union(&mut self) -> Option<String> {
        let mut parts = vec![self.postfix()?];
        while self.peek() == Some('|') {
            self.at += 1;
            parts.push(self.postfix()?);
        }
        parts.dedup();
        Some(parts.join(" | "))
    }

    fn postfix(&mut self) -> Option<String> {
        let mut t = self.primary()?;
        loop {
            self.ws();
            if self.s[self.at..].starts_with("[]") {
                self.at += 2;
                t = format!("{}[]", paren_if_needed(&t));
            } else {
                break;
            }
        }
        Some(t)
    }

    fn primary(&mut self) -> Option<String> {
        let c = self.peek()?;
        match c {
            '?' => {
                self.at += 1;
                // `?` 혼자(뒤가 `|`·`)`·`,`·끝)면 any
                match self.peek() {
                    None | Some('|') | Some(')') | Some(',') | Some('>') | Some('}') => Some("any".into()),
                    _ => {
                        let inner = self.postfix()?;
                        Some(format!("{} | null", paren_if_needed(&inner)))
                    }
                }
            }
            '!' => {
                self.at += 1;
                self.postfix()
            }
            '*' => {
                self.at += 1;
                Some("any".into())
            }
            '(' => {
                self.at += 1;
                let u = self.union()?;
                if !self.eat(")") {
                    return None;
                }
                Some(if u.contains('|') { format!("({u})") } else { u })
            }
            '{' => self.record(),
            '\'' | '"' => {
                let q = c;
                let start = self.at;
                self.at += 1;
                while self.at < self.s.len() && self.s[self.at..].chars().next() != Some(q) {
                    self.at += self.s[self.at..].chars().next()?.len_utf8();
                }
                if self.at >= self.s.len() {
                    return None;
                }
                self.at += 1;
                Some(self.s[start..self.at].to_string())
            }
            c if c.is_ascii_digit() || c == '-' => {
                let start = self.at;
                self.at += 1;
                while self.at < self.s.len() && (self.s.as_bytes()[self.at].is_ascii_digit() || self.s.as_bytes()[self.at] == b'.') {
                    self.at += 1;
                }
                Some(self.s[start..self.at].to_string())
            }
            c if c.is_alphabetic() || c == '_' || c == '$' => self.named(),
            _ => None,
        }
    }

    fn path(&mut self) -> Option<String> {
        self.ws();
        let start = self.at;
        while self.at < self.s.len() {
            let ch = self.s[self.at..].chars().next()?;
            // `.<` 는 제네릭 표시라 경로에 넣지 않는다
            if ch.is_alphanumeric() || ch == '_' || ch == '$' || (ch == '.' && !self.s[self.at + 1..].starts_with('<') && !self.s[self.at..].starts_with("...")) {
                self.at += ch.len_utf8();
            } else {
                break;
            }
        }
        (self.at > start).then(|| self.s[start..self.at].to_string())
    }

    fn generics(&mut self) -> Option<Vec<String>> {
        self.ws();
        let mut had_dot = false;
        if self.s[self.at..].starts_with(".<") {
            self.at += 1;
            had_dot = true;
        }
        let _ = had_dot;
        if !self.s[self.at..].starts_with('<') {
            return Some(Vec::new());
        }
        self.at += 1;
        let mut args = vec![self.union()?];
        while self.eat(",") {
            args.push(self.union()?);
        }
        if !self.eat(">") {
            return None;
        }
        Some(args)
    }

    fn named(&mut self) -> Option<String> {
        let name = self.path()?;
        if name == "function" || name == "Function" && self.s[self.at..].trim_start().starts_with('(') {
            return self.function_type();
        }
        let args = self.generics()?;
        let simple = |a: &str| !a.contains('|') && !a.contains("=>");
        Some(match (name.as_str(), args.as_slice()) {
            ("number" | "Number", []) => "number".into(),
            ("string" | "String", []) => "string".into(),
            ("boolean" | "Boolean" | "bool", []) => "boolean".into(),
            ("bigint" | "BigInt", []) => "bigint".into(),
            ("symbol" | "Symbol", []) => "symbol".into(),
            ("null" | "undefined" | "void" | "never" | "unknown" | "any", []) => name,
            ("Object" | "object", []) => "object".into(),
            ("Function", []) => "(...args: any[]) => any".into(),
            ("Array", [t]) if simple(t) => format!("{t}[]"),
            ("Array", []) => "any[]".into(),
            ("Object" | "object", [k, v]) => format!("Record<{k}, {v}>"),
            (n, a) if KNOWN.contains(&n) || self.names.contains(n) => {
                if a.is_empty() { name } else { format!("{name}<{}>", a.join(", ")) }
            }
            (n, _) => {
                let shown = if SCRIPT_ONLY.contains(&n) { n.to_string() } else { name.clone() };
                self.fallbacks.push(shown.clone());
                format!("any /* {shown} */")
            }
        })
    }

    fn function_type(&mut self) -> Option<String> {
        if !self.eat("(") {
            return None;
        }
        let mut params = Vec::new();
        if !self.eat(")") {
            loop {
                let rest = self.eat("...");
                // `name: type` 꼴도 받아 준다
                let save = self.at;
                let mut label = None;
                if let Some(n) = self.path()
                    && self.eat(":")
                {
                    label = Some(n);
                } else {
                    self.at = save;
                }
                let t = self.union()?;
                let i = params.len();
                params.push(match (rest, label) {
                    (true, l) => format!("...{}: {}", l.unwrap_or_else(|| "rest".into()), if t.ends_with("[]") { t } else { format!("{}[]", paren_if_needed(&t)) }),
                    (false, l) => format!("{}: {t}", l.unwrap_or_else(|| format!("arg{i}"))),
                });
                if self.eat(",") {
                    continue;
                }
                if self.eat(")") {
                    break;
                }
                return None;
            }
        }
        let ret = if self.eat(":") { self.union()? } else { "any".into() };
        Some(format!("({}) => {ret}", params.join(", ")))
    }

    fn record(&mut self) -> Option<String> {
        self.at += 1; // {
        let mut fields = Vec::new();
        if self.eat("}") {
            return Some("{}".into());
        }
        loop {
            self.ws();
            let key_start = self.at;
            let key = if matches!(self.peek(), Some('\'' | '"')) {
                self.primary()?
            } else {
                self.path()?
            };
            let _ = key_start;
            let optional = self.eat("?");
            if !self.eat(":") {
                return None;
            }
            let t = self.union()?;
            fields.push(format!("{key}{}: {t}", if optional { "?" } else { "" }));
            if self.eat(",") || self.eat(";") {
                if self.peek() == Some('}') {
                    self.at += 1;
                    break;
                }
                continue;
            }
            if self.eat("}") {
                break;
            }
            return None;
        }
        Some(format!("{{ {} }}", fields.join("; ")))
    }
}

// ── 선언 만들기 ─────────────────────────────────────────

/// `@typedef {T} 이름` 줄을 찾는다(문서 주석 안). (이름, 타입 글), 같은 이름은 처음 것만.
fn typedefs(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (name, ty) in typedefs_all(text) {
        if !out.iter().any(|(n, _)| *n == name) {
            out.push((name, ty));
        }
    }
    out
}

/// `@typedef {T} 이름` 줄 모두(같은 이름이 여럿이면 모두 — 가벼운 타입 검사가 겹친 이름을 모르는 이름으로 둔다).
pub(crate) fn typedefs_all(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = text[from..].find("@typedef") {
        let at = from + i + "@typedef".len();
        from = at;
        let rest = text[at..].trim_start();
        if !rest.starts_with('{') {
            continue;
        }
        let mut depth = 0;
        let mut end = None;
        for (k, ch) in rest.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(k);
                        break;
                    }
                }
                '\n' => break,
                _ => {}
            }
        }
        let Some(end) = end else { continue };
        let ty = rest[1..end].trim().to_string();
        let name: String = rest[end + 1..].trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect();
        if !name.is_empty() {
            out.push((name, ty));
        }
    }
    out
}

struct Ctx<'a> {
    names: HashSet<String>,
    docs: HashMap<usize, FnDoc>,
    fallbacks: &'a mut Vec<String>,
}

fn param_list(ctx: &mut Ctx, f: &FnInfo, doc: Option<&JsDoc>) -> String {
    let mut out = Vec::new();
    let mut optional_seen = false;
    for p in &f.params {
        let dp = doc.and_then(|d| d.param(&p.name));
        let conv = dp.and_then(|d| d.ty.as_deref()).map(|t| convert_type(t, &ctx.names));
        let (mut ty, mut optional) = match &conv {
            Some(c) => {
                ctx.fallbacks.extend(c.fallbacks.clone());
                (c.ty.clone(), c.optional)
            }
            None => ("any".to_string(), false),
        };
        if dp.is_some_and(|d| d.optional) || p.default.is_some() {
            optional = true;
        }
        if p.rest {
            if !ty.ends_with("[]") {
                ty = if ty == "any" { "any[]".into() } else { format!("{}[]", paren_if_needed(&ty)) };
            }
            out.push(format!("...{}: {ty}", p.name));
            continue;
        }
        // 선택 인자 뒤의 필수 인자는 TS 규칙상 `?`를 못 쓴다 → 앞의 선택 표시를 유지하고 뒤는 `| undefined`
        if optional {
            optional_seen = true;
            out.push(format!("{}?: {ty}", p.name));
        } else if optional_seen {
            out.push(format!("{}: {ty} | undefined", p.name));
        } else {
            out.push(format!("{}: {ty}", p.name));
        }
    }
    out.join(", ")
}

fn return_type(ctx: &mut Ctx, f: &FnInfo, doc: Option<&JsDoc>) -> String {
    let documented = doc.and_then(|d| d.returns.as_ref()).and_then(|(t, _)| t.as_deref());
    let inner = match documented {
        Some(t) => {
            let c = convert_type(t, &ctx.names);
            ctx.fallbacks.extend(c.fallbacks);
            Some(c.ty)
        }
        None => None,
    };
    match (f.is_async, inner) {
        (true, Some(t)) if t.starts_with("Promise<") => t,
        (true, Some(t)) => format!("Promise<{t}>"),
        (true, None) => format!("Promise<{}>", if f.returns_value { "any" } else { "void" }),
        (false, Some(t)) => t,
        (false, None) => if f.returns_value { "any".into() } else { "void".into() },
    }
}

fn summary_comment(doc: Option<&JsDoc>, indent: &str) -> String {
    let Some(d) = doc else { return String::new() };
    let s = d.summary().replace("*/", "* /");
    let mut lines = Vec::new();
    if !s.is_empty() {
        lines.push(s);
    }
    if let Some(dep) = &d.deprecated {
        lines.push(if dep.is_empty() { "@deprecated".to_string() } else { format!("@deprecated {}", dep.replace("*/", "* /")) });
    }
    match lines.len() {
        0 => String::new(),
        1 => format!("{indent}/** {} */\n", lines[0]),
        _ => {
            let mut o = format!("{indent}/**\n");
            for l in lines {
                o.push_str(&format!("{indent} * {l}\n"));
            }
            o.push_str(&format!("{indent} */\n"));
            o
        }
    }
}

fn fn_doc<'a>(ctx: &'a Ctx, name_node: Node) -> Option<&'a FnDoc> {
    ctx.docs.get(&name_node.start_byte())
}

/// 노드(선언 줄 머리)가 `export` 안에 있는가.
fn exported(n: Node) -> bool {
    n.parent().is_some_and(|p| p.kind() == "export_statement")
}

fn function_decl(ctx: &mut Ctx, name_node: Node, text: &str, export: bool) -> Option<String> {
    let fd = fn_doc(ctx, name_node)?.clone();
    let params = param_list(ctx, &fd.info, fd.doc.as_ref());
    let ret = return_type(ctx, &fd.info, fd.doc.as_ref());
    let name = node_text(name_node, text);
    Some(format!(
        "{}{}declare function {name}({params}): {ret};\n",
        summary_comment(fd.doc.as_ref(), ""),
        if export { "export " } else { "" },
    ))
}

fn class_decl(ctx: &mut Ctx, class: Node, text: &str, export: bool) -> Option<String> {
    let name_node = class.child_by_field_name("name")?;
    let name = node_text(name_node, text);
    let mut head = format!("{}declare class {name}", if export { "export " } else { "" });
    // extends: 이 파일 클래스만 그대로, 아니면 주석
    let mut c = class.walk();
    if let Some(h) = class.children(&mut c).find(|n| n.kind() == "class_heritage") {
        let base = node_text(h, text).trim_start_matches("extends").trim();
        if ctx.names.contains(base) || KNOWN.contains(&base) {
            head.push_str(&format!(" extends {base}"));
        } else {
            head.push_str(&format!(" /* extends {} */", base.replace("*/", "* /")));
            ctx.fallbacks.push(format!("extends {base}"));
        }
    }
    let body = class.child_by_field_name("body")?;
    let mut members = String::new();
    let mut bc = body.walk();
    for m in body.named_children(&mut bc) {
        if m.kind() != "method_definition" {
            continue;
        }
        let Some(mn) = m.child_by_field_name("name") else { continue };
        let mname = node_text(mn, text);
        if mname.starts_with('#') || mn.kind() == "private_property_identifier" || mn.kind() == "computed_property_name" {
            continue;
        }
        let header_end = m.child_by_field_name("body").map_or(m.end_byte(), |b| b.start_byte());
        let header = &text[m.start_byte()..header_end];
        let words: Vec<&str> = header.split(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '$')).filter(|w| !w.is_empty()).collect();
        let before_name: Vec<&str> = {
            let pre = &text[m.start_byte()..mn.start_byte()];
            pre.split_whitespace().collect()
        };
        let _ = words;
        let is_static = before_name.contains(&"static");
        let is_get = before_name.contains(&"get");
        let is_set = before_name.contains(&"set");
        if is_set {
            continue;
        }
        let Some(fd) = fn_doc(ctx, mn).cloned() else { continue };
        let params = param_list(ctx, &fd.info, fd.doc.as_ref());
        let line = if mname == "constructor" {
            format!("  constructor({params});\n")
        } else if is_get {
            let ret = return_type(ctx, &fd.info, fd.doc.as_ref());
            format!("  get {mname}(): {ret};\n")
        } else {
            let ret = return_type(ctx, &fd.info, fd.doc.as_ref());
            format!("  {}{mname}({params}): {ret};\n", if is_static { "static " } else { "" })
        };
        members.push_str(&summary_comment(fd.doc.as_ref(), "  "));
        members.push_str(&line);
    }
    // 클래스 문서
    let class_doc = jsdoc_before(text, class, export);
    Some(format!("{class_doc}{head} {{\n{members}}}\n"))
}

/// 선언 바로 위 문서 주석 요약(클래스용).
fn jsdoc_before(text: &str, class: Node, export: bool) -> String {
    let anchor = if export { class.parent().unwrap_or(class) } else { class };
    let before = &text[..anchor.start_byte()];
    let trimmed = before.trim_end();
    if !trimmed.ends_with("*/") || before[trimmed.len()..].matches('\n').count() > 1 {
        return String::new();
    }
    let Some(open) = trimmed.rfind("/**") else { return String::new() };
    let r: Range<usize> = open..trimmed.len();
    jsdoc::parse(text, &r).map(|d| summary_comment(Some(&d), "")).unwrap_or_default()
}

/// 글 전체의 선언 파일을 만든다.
pub fn generate(text: &str) -> Dts {
    let mut out = Dts::default();
    let Some(tree) = syntax::parse(text) else { return out };
    let root = tree.root_node();
    // 이 파일이 선언하는 이름(클래스·typedef): 타입으로 참조할 수 있다
    let typedefs = typedefs(text);
    let mut names: HashSet<String> = typedefs.iter().map(|(n, _)| n.clone()).collect();
    let mut rc = root.walk();
    for ch in root.named_children(&mut rc) {
        let n = if ch.kind() == "export_statement" { ch.child_by_field_name("declaration").unwrap_or(ch) } else { ch };
        if n.kind() == "class_declaration"
            && let Some(nm) = n.child_by_field_name("name")
        {
            names.insert(node_text(nm, text).to_string());
        }
    }
    let docs: HashMap<usize, FnDoc> = jsdoc::function_docs(text).into_iter().map(|f| (f.info.name_range.start, f)).collect();
    let mut fallbacks = Vec::new();
    let mut ctx = Ctx { names, docs, fallbacks: &mut fallbacks };
    let mut body = String::new();
    for (name, ty) in &typedefs {
        let c = convert_type(ty, &ctx.names);
        ctx.fallbacks.extend(c.fallbacks.clone());
        body.push_str(&format!("type {name} = {};\n", c.ty));
        out.declarations += 1;
    }
    let mut c = root.walk();
    for ch in root.named_children(&mut c) {
        let export = ch.kind() == "export_statement";
        let n = if export { ch.child_by_field_name("declaration").unwrap_or(ch) } else { ch };
        let piece = match n.kind() {
            "function_declaration" | "generator_function_declaration" => {
                n.child_by_field_name("name").and_then(|nm| function_decl(&mut ctx, nm, text, export))
            }
            "lexical_declaration" | "variable_declaration" => {
                let mut cc = n.walk();
                let decls: Vec<Node> = n.named_children(&mut cc).filter(|d| d.kind() == "variable_declarator").collect();
                // 함수 하나짜리 선언만(문서 붙이기와 같은 규칙)
                if decls.len() == 1
                    && let (Some(nm), Some(v)) = (decls[0].child_by_field_name("name"), decls[0].child_by_field_name("value"))
                    && nm.kind() == "identifier"
                    && matches!(v.kind(), "arrow_function" | "function_expression" | "function" | "generator_function")
                {
                    function_decl(&mut ctx, nm, text, export)
                } else {
                    None
                }
            }
            "class_declaration" => class_decl(&mut ctx, n, text, export),
            _ => None,
        };
        if let Some(p) = piece {
            body.push_str(&p);
            out.declarations += 1;
        }
    }
    let _ = exported;
    out.fallbacks = fallbacks;
    if out.declarations > 0 {
        let mut head = String::from("// 스크립트 JSDoc 에서 만든 선언 파일(lumi)\n");
        if !out.fallbacks.is_empty() {
            let mut uniq: Vec<String> = Vec::new();
            for f in &out.fallbacks {
                if !uniq.contains(f) {
                    uniq.push(f.clone());
                }
            }
            head.push_str(&format!("// any 로 바꾼 타입: {}\n", uniq.join(", ").replace("*/", "* /").replace('\n', " ")));
        }
        out.text = format!("{head}\n{body}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cv(js: &str) -> String {
        convert_type(js, &HashSet::new()).ty
    }

    #[test]
    fn converts_common_jsdoc_types() {
        assert_eq!(cv("number"), "number");
        assert_eq!(cv("string[]"), "string[]");
        assert_eq!(cv("Object"), "object");
        assert_eq!(cv("?string"), "string | null");
        assert_eq!(cv("*"), "any");
        assert_eq!(cv("number|string"), "number | string");
        assert_eq!(cv("(number|string)[]"), "(number | string)[]");
        assert_eq!(cv("Array<number>"), "number[]");
        assert_eq!(cv("Array.<string>"), "string[]");
        assert_eq!(cv("Object<string, number>"), "Record<string, number>");
        assert_eq!(cv("Promise<void>"), "Promise<void>");
        assert_eq!(cv("Function"), "(...args: any[]) => any");
        assert_eq!(cv("function(number, string): boolean"), "(arg0: number, arg1: string) => boolean");
        assert_eq!(cv("{a: number, b?: string}"), "{ a: number; b?: string }");
        assert_eq!(cv("'a'|'b'"), "'a' | 'b'");
        assert_eq!(cv("Date"), "Date");
        assert_eq!(cv("Boolean"), "boolean");
    }

    #[test]
    fn optional_and_rest_markers() {
        let c = convert_type("number=", &HashSet::new());
        assert!(c.optional && c.ty == "number");
        let c = convert_type("...number", &HashSet::new());
        assert!(c.rest && c.ty == "number[]");
    }

    #[test]
    fn unknown_types_fall_back_to_any_with_comment() {
        let c = convert_type("Result", &HashSet::new());
        assert_eq!(c.ty, "any /* Result */");
        assert_eq!(c.fallbacks, ["Result"]);
        let c = convert_type("Foo.Bar", &HashSet::new());
        assert_eq!(c.ty, "any /* Foo.Bar */");
        let c = convert_type("{number", &HashSet::new());
        assert!(c.ty.starts_with("any /*") && !c.fallbacks.is_empty(), "{c:?}");
        let mut names = HashSet::new();
        names.insert("Foo".to_string());
        assert_eq!(convert_type("Foo[]", &names).ty, "Foo[]");
    }

    #[test]
    fn function_declarations_arrow_consts_and_async() {
        let src = "/**\n * 더한다.\n * @param {number} a 앞\n * @param {number} [b=1]\n * @returns {number} 합\n */\nfunction add(a, b = 1) { return a + b }\n\n/** 읽는다. */\nexport const load = async (name, ...rest) => { await db.select('x') }\n\nfunction plain(x) { return x }\n";
        let d = generate(src);
        assert_eq!(d.declarations, 3);
        assert!(d.text.contains("/** 더한다. */\ndeclare function add(a: number, b?: number): number;"), "{}", d.text);
        assert!(d.text.contains("/** 읽는다. */\nexport declare function load(name: any, ...rest: any[]): Promise<void>;"), "{}", d.text);
        assert!(d.text.contains("declare function plain(x: any): any;"), "{}", d.text);
    }

    #[test]
    fn classes_methods_static_and_typedef() {
        let src = "/** @typedef {{id: number}} Row */\n\n/** 저장소. */\nclass Repo extends Base {\n  /** @param {string} n */\n  constructor(n) { this.n = n }\n  /** @returns {Row[]} */\n  all() { return [] }\n  static of(/** x */ x) { return new Repo(x) }\n  get size() { return 1 }\n  set size(v) {}\n  #hidden() {}\n}\n";
        let d = generate(src);
        assert!(d.text.contains("type Row = { id: number };"), "{}", d.text);
        assert!(d.text.contains("/** 저장소. */\ndeclare class Repo /* extends Base */ {"), "{}", d.text);
        assert!(d.text.contains("constructor(n: string);"), "{}", d.text);
        assert!(d.text.contains("all(): Row[];"), "{}", d.text);
        assert!(d.text.contains("static of(x: any): any;"), "{}", d.text);
        assert!(d.text.contains("get size(): any;"), "{}", d.text);
        assert!(!d.text.contains("hidden") && !d.text.contains("set size"), "{}", d.text);
        assert!(d.fallbacks.contains(&"extends Base".to_string()));
    }

    #[test]
    fn nothing_to_declare_gives_empty_text() {
        assert_eq!(generate("const a = 1;\nconsole.log(a);\n").text, "");
        assert_eq!(generate("function f() { function inner() {} }\n").declarations, 1);
    }

    #[test]
    fn required_after_optional_keeps_valid_typescript() {
        let src = "/**\n * @param {number} [a]\n * @param {string} b\n */\nfunction f(a, b) {}\n";
        let d = generate(src);
        assert!(d.text.contains("declare function f(a?: number, b: string | undefined): void;"), "{}", d.text);
    }
}
