//! JS 린트(docs/27 'JS 편집기 기능'): 작은 기본 규칙 세트. tree-sitter 트리와 [`crate::syntax::Scopes`] 위의 얕은 분석이다
//! (평가: oxc 는 린터가 crates.io 에 없고 파서·의미 분석만 +1.1MB, 직접 규칙 + 이미 링크된 tree-sitter 는 +0).
//!
//! | 코드 | 심각도 | 내용 | 빠른 수정 |
//! |---|---|---|---|
//! | `no-unused-vars` | 경고 | 선언했지만 읽지 않는 이름(`_`로 시작·`export`·매개변수 제외) | 끄기 |
//! | `no-use-before-define` | 경고 | `let`/`const`/`class`를 선언 앞에서 씀(같은 함수 안, 클로저 제외) | 끄기 |
//! | `eqeqeq` | 경고 | `==`·`!=`(`== null` 제외) | `===`·`!==`로 |
//! | `no-await` | 정보 | `await`·`async`: 스크립트 API 는 동기라 필요 없다 | 끄기 |
//! | `no-async-transaction` | 경고 | `db.transaction(async …)`: 콜백이 끝나기 전에 커밋된다 | 끄기 |
//! | `allow-directive-obsolete` | 정보 | 머리 `// @allow …` 줄: 더 이상 쓰이지 않는다(권한은 앱의 스크립트 권한에서 정한다, 2026-11-14) | 그 줄 지우기 |
//! | `unknown-member` | 경고 | 스크립트 API 객체(`db`·`r`·`fs` …)에 없는 멤버. 비슷한 이름을 알려 준다 | 그 이름으로 |
//! | `unknown-rule` | 정보 | 끄기 주석의 없는 규칙 이름 | 그 규칙으로 |
//! | `jsdoc-param-mismatch` | 정보 | 함수 위 JSDoc `@param` 이름이 실제 인자에 없음(구조 분해·`arguments` 함수 제외) | 비슷한 인자 이름으로 |
//! | `jsdoc-arg-count` | 정보 | 같은 파일 JSDoc 함수를 필수 인자보다 적게, 또는 인자 수보다 많이 부름([`crate::typecheck`]) | 끄기 |
//! | `jsdoc-arg-type` | 경고 | 인자(리터럴·변수·같은 파일 함수 호출 결과 …)의 종류가 `@param` 타입이 받을 수 없는 것(`{number}`에 `'7'`) | 끄기 |
//! | `jsdoc-return-type` | 경고 | `@returns {T}` 함수가 T 가 받을 수 없는 종류의 값을 `return` | 끄기 |
//!
//! 끄기 주석은 SQL 린트와 같은 문법이다: `// lumi-disable-line 규칙`, `// lumi-disable-next-line 규칙`,
//! `// lumi-disable 규칙`(그 문장). 규칙을 적지 않으면 모든 규칙. 문법 읽기는 `crate::suppress::parse_directive`.
//! 구문 오류(`syntax`)는 끌 수 없다.

use std::ops::Range;

use crate::suppress::{DISABLE_NEXT_LINE, Scope, parse_directive};
use tree_sitter::Node;

use crate::api::Api;
use crate::builtins;
use crate::infer::Analysis;
use crate::syntax::{self, DeclKind, RegionKind, node_text};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// 진단 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub range: Range<usize>,
    pub severity: Severity,
    pub code: &'static str,
    /// 한국어 기본 문구.
    pub message: String,
    /// 문구 키(앱 `jslint-<키>`), 같은 규칙에 문구가 여럿이면 `코드.변형`.
    pub message_id: &'static str,
    pub args: Vec<(&'static str, String)>,
}

impl Diagnostic {
    pub(crate) fn new(range: Range<usize>, severity: Severity, code: &'static str, message: impl Into<String>) -> Self {
        Self { range, severity, code, message: message.into(), message_id: code, args: Vec::new() }
    }

    pub(crate) fn variant(mut self, id: &'static str) -> Self {
        self.message_id = id;
        self
    }

    pub(crate) fn arg(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.args.push((name, value.into()));
        self
    }

    /// 문구 인자 값.
    pub fn arg_value(&self, name: &str) -> Option<&str> {
        self.args.iter().find(|(n, _)| *n == name).map(|(_, v)| v.as_str())
    }
}

pub mod codes {
    pub const SYNTAX: &str = "syntax";
    pub const NO_UNUSED_VARS: &str = "no-unused-vars";
    pub const NO_USE_BEFORE_DEFINE: &str = "no-use-before-define";
    pub const EQEQEQ: &str = "eqeqeq";
    pub const NO_AWAIT: &str = "no-await";
    pub const NO_ASYNC_TRANSACTION: &str = "no-async-transaction";
    /// 예전 머리 지시어 `// @allow …`(권한을 요청·부여하지 않는다 — 앱의 스크립트 권한, docs/27 '권한 모델').
    pub const ALLOW_DIRECTIVE_OBSOLETE: &str = "allow-directive-obsolete";
    pub const UNKNOWN_MEMBER: &str = "unknown-member";
    pub const UNKNOWN_RULE: &str = "unknown-rule";
    pub const JSDOC_PARAM_MISMATCH: &str = "jsdoc-param-mismatch";
    pub const JSDOC_ARG_COUNT: &str = "jsdoc-arg-count";
    pub const JSDOC_ARG_TYPE: &str = "jsdoc-arg-type";
    pub const JSDOC_RETURN_TYPE: &str = "jsdoc-return-type";
}

/// 끌 수 있는 규칙 전부.
pub const RULES: &[&str] = &[
    codes::NO_UNUSED_VARS,
    codes::NO_USE_BEFORE_DEFINE,
    codes::EQEQEQ,
    codes::NO_AWAIT,
    codes::NO_ASYNC_TRANSACTION,
    codes::ALLOW_DIRECTIVE_OBSOLETE,
    codes::UNKNOWN_MEMBER,
    codes::UNKNOWN_RULE,
    codes::JSDOC_PARAM_MISMATCH,
    codes::JSDOC_ARG_COUNT,
    codes::JSDOC_ARG_TYPE,
    codes::JSDOC_RETURN_TYPE,
];

/// 낼 수 있는 문구 키 전부(앱이 다국어 문구가 다 있는지 시험한다).
pub const MESSAGE_IDS: &[&str] = &[
    "syntax.missing",
    "syntax.unexpected",
    codes::NO_UNUSED_VARS,
    codes::NO_USE_BEFORE_DEFINE,
    codes::EQEQEQ,
    codes::NO_AWAIT,
    "no-await.async",
    codes::NO_ASYNC_TRANSACTION,
    codes::ALLOW_DIRECTIVE_OBSOLETE,
    codes::UNKNOWN_MEMBER,
    "unknown-member.suggest",
    codes::UNKNOWN_RULE,
    "unknown-rule.suggest",
    codes::JSDOC_PARAM_MISMATCH,
    "jsdoc-param-mismatch.suggest",
    "jsdoc-arg-count.exact",
    "jsdoc-arg-count.range",
    "jsdoc-arg-count.min",
    codes::JSDOC_ARG_TYPE,
    codes::JSDOC_RETURN_TYPE,
];

/// 예전 머리 지시어 `// @allow …` 줄들(첫 코드 줄 앞 `//` 줄 — `lumi_script_db::legacy_allow_lines`와 같은 규칙): 줄 범위
/// (줄바꿈 포함, 지우기용)와 주석 글 범위(진단 밑줄).
pub fn legacy_allow_directives(text: &str) -> Vec<(Range<usize>, Range<usize>)> {
    let mut out = Vec::new();
    let mut pos = 0;
    for line in text.split_inclusive('\n') {
        let t = line.trim();
        if !t.is_empty() {
            let Some(body) = t.strip_prefix("//") else { break };
            if body.trim_start().starts_with("@allow") {
                let lead = line.len() - line.trim_start().len();
                let shown = pos + lead..pos + lead + t.len();
                out.push((pos..pos + line.len(), shown));
            }
        }
        pos += line.len();
    }
    out
}

/// 린트(끄기 주석 적용 뒤).
pub fn lint(text: &str, api: &Api) -> Vec<Diagnostic> {
    let Some(a) = Analysis::new(text, api) else { return Vec::new() };
    let mut out = Vec::new();
    unused_and_tdz(&a, &mut out);
    for (_, shown) in legacy_allow_directives(text) {
        out.push(Diagnostic::new(
            shown,
            Severity::Info,
            codes::ALLOW_DIRECTIVE_OBSOLETE,
            "'@allow'는 더 이상 쓰이지 않습니다 — 권한은 스크립트 권한에서 정합니다",
        ));
    }
    walk(&a, a.tree.root_node(), &mut out, 0);
    jsdoc_rule(text, &mut out);
    typecheck_rule(text, &mut out);
    let mut out = suppress(text, &a, out);
    out.sort_by_key(|d| (d.range.start, std::cmp::Reverse(d.severity)));
    out
}

/// 가벼운 타입 검사: JSDoc 함수 호출의 인자 수(`jsdoc-arg-count`)·리터럴 타입(`jsdoc-arg-type`).
fn typecheck_rule(text: &str, out: &mut Vec<Diagnostic>) {
    use crate::typecheck::Kind;
    for i in crate::typecheck::check_calls(text) {
        out.push(match i.kind {
            Kind::Count { function, min, max, given } => {
                let (id, msg) = match max {
                    Some(m) if m == min => ("jsdoc-arg-count.exact", format!("함수 '{function}'는 인자 {min}개를 받는데 {given}개를 줬습니다")),
                    Some(m) => ("jsdoc-arg-count.range", format!("함수 '{function}'는 인자 {min}~{m}개를 받는데 {given}개를 줬습니다")),
                    None => ("jsdoc-arg-count.min", format!("함수 '{function}'는 인자 {min}개 이상이 필요한데 {given}개를 줬습니다")),
                };
                let d = Diagnostic::new(i.range, Severity::Info, codes::JSDOC_ARG_COUNT, msg).variant(id).arg("function", function).arg("min", min.to_string()).arg("given", given.to_string());
                match max {
                    Some(m) => d.arg("max", m.to_string()),
                    None => d,
                }
            }
            Kind::Type { function, param, expected, found } => Diagnostic::new(
                i.range,
                Severity::Warning,
                codes::JSDOC_ARG_TYPE,
                format!("함수 '{function}'의 인자 '{param}'은(는) {{{expected}}}인데 {}을(를) 줬습니다", found.name()),
            )
            .arg("function", function)
            .arg("param", param)
            .arg("expected", expected)
            .arg("found", found.name()),
            Kind::Return { function, expected, found } => Diagnostic::new(
                i.range,
                Severity::Warning,
                codes::JSDOC_RETURN_TYPE,
                format!("함수 '{function}'는 @returns {{{expected}}}인데 {}을(를) 돌려줍니다", found.name()),
            )
            .arg("function", function)
            .arg("expected", expected)
            .arg("found", found.name()),
        });
    }
}

/// `@param` 이름이 인자에 없으면 정보 진단(`jsdoc-param-mismatch`).
fn jsdoc_rule(text: &str, out: &mut Vec<Diagnostic>) {
    for m in crate::jsdoc::mismatches(text) {
        let d = match &m.suggest {
            Some(s) => Diagnostic::new(
                m.range.clone(),
                Severity::Info,
                codes::JSDOC_PARAM_MISMATCH,
                format!("@param '{}'은(는) 함수 '{}'의 인자가 아닙니다. '{s}'인가요?", m.name, m.function),
            )
            .variant("jsdoc-param-mismatch.suggest")
            .arg("name", m.name.clone())
            .arg("function", m.function.clone())
            .arg("suggest", s.clone()),
            None => Diagnostic::new(
                m.range.clone(),
                Severity::Info,
                codes::JSDOC_PARAM_MISMATCH,
                format!("@param '{}'은(는) 함수 '{}'의 인자가 아닙니다", m.name, m.function),
            )
            .arg("name", m.name.clone())
            .arg("function", m.function.clone()),
        };
        out.push(d);
    }
}

fn unused_and_tdz(a: &Analysis, out: &mut Vec<Diagnostic>) {
    let s = &a.scopes;
    let mut read = vec![false; s.decls.len()];
    for r in &s.refs {
        if let Some(d) = r.decl {
            if !r.write {
                read[d] = true;
            }
            let dc = &s.decls[d];
            if matches!(dc.kind, DeclKind::Const | DeclKind::Let | DeclKind::Class) && r.range.start < dc.range.start && !s.crosses_function(r.scope, dc.scope) {
                out.push(
                    Diagnostic::new(r.range.clone(), Severity::Warning, codes::NO_USE_BEFORE_DEFINE, format!("'{}'을(를) 선언 전에 씁니다", r.name))
                        .arg("name", r.name.clone()),
                );
            }
        }
    }
    for (i, d) in s.decls.iter().enumerate() {
        if read[i] || d.exported || d.name.starts_with('_') || matches!(d.kind, DeclKind::Param | DeclKind::Catch) {
            continue;
        }
        out.push(
            Diagnostic::new(d.range.clone(), Severity::Warning, codes::NO_UNUSED_VARS, format!("'{}'을(를) 쓰지 않습니다", d.name))
                .arg("name", d.name.clone()),
        );
    }
}

fn first_child_of_kind<'t>(node: Node<'t>, kind: &str) -> Option<Node<'t>> {
    let mut c = node.walk();
    node.children(&mut c).find(|n| n.kind() == kind)
}

fn walk(a: &Analysis, node: Node, out: &mut Vec<Diagnostic>, depth: usize) {
    if depth > 1500 {
        return;
    }
    let text = a.text;
    match node.kind() {
        "binary_expression" => {
            if let Some(op) = node.child_by_field_name("operator") {
                let o = node_text(op, text);
                if o == "==" || o == "!=" {
                    let is_null = |n: Option<Node>| n.is_some_and(|n| n.kind() == "null" || (n.kind() == "identifier" && node_text(n, text) == "undefined"));
                    if !is_null(node.child_by_field_name("left")) && !is_null(node.child_by_field_name("right")) {
                        let want = if o == "==" { "===" } else { "!==" };
                        out.push(
                            Diagnostic::new(op.byte_range(), Severity::Warning, codes::EQEQEQ, format!("'{o}' 대신 '{want}'를 쓰세요"))
                                .arg("op", o)
                                .arg("want", want),
                        );
                    }
                }
            }
        }
        "await_expression" => {
            let kw = node.child(0).map_or(node.byte_range(), |c| c.byte_range());
            out.push(Diagnostic::new(kw, Severity::Info, codes::NO_AWAIT, "스크립트 API는 동기라 await가 필요 없습니다"));
        }
        "function_declaration" | "function_expression" | "function" | "arrow_function" | "method_definition" => {
            if let Some(kw) = first_child_of_kind(node, "async") {
                let in_tx = transaction_callback(a, node);
                if in_tx {
                    out.push(Diagnostic::new(
                        kw.byte_range(),
                        Severity::Warning,
                        codes::NO_ASYNC_TRANSACTION,
                        "db.transaction 콜백은 async면 안 됩니다(끝나기 전에 커밋됨)",
                    ));
                } else {
                    out.push(
                        Diagnostic::new(kw.byte_range(), Severity::Info, codes::NO_AWAIT, "스크립트 API는 동기라 async가 필요 없습니다")
                            .variant("no-await.async"),
                    );
                }
            }
        }
        "member_expression" => member_rule(a, node, out),
        _ => {}
    }
    let mut c = node.walk();
    let children: Vec<Node> = node.children(&mut c).collect();
    for ch in children {
        walk(a, ch, out, depth + 1);
    }
}

/// 함수가 `Connection.transaction(…)`의 인자인가.
fn transaction_callback(a: &Analysis, func: Node) -> bool {
    let Some(call) = func.parent().filter(|p| p.kind() == "arguments").and_then(|p| p.parent()) else { return false };
    let Some(callee) = call.child_by_field_name("function").filter(|c| c.kind() == "member_expression") else { return false };
    let method = callee.child_by_field_name("property").map(|p| node_text(p, a.text));
    method == Some("transaction") && callee.child_by_field_name("object").and_then(|o| a.type_of(o)).as_deref() == Some("Connection")
}

/// 이름과 가장 비슷한 후보(대소문자만 다르면 그것, 아니면 편집 거리 2 이하 — 긴 이름은 3).
pub fn suggest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let lower = name.to_lowercase();
    let limit = if name.chars().count() >= 8 { 3 } else { 2 };
    let mut best: Option<(usize, &str)> = None;
    for c in candidates {
        let d = if c.to_lowercase() == lower { 0 } else { strsim::damerau_levenshtein(&lower, &c.to_lowercase()) };
        if d <= limit && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c)
}

fn member_rule(a: &Analysis, node: Node, out: &mut Vec<Diagnostic>) {
    let text = a.text;
    let (Some(obj), Some(prop)) = (node.child_by_field_name("object"), node.child_by_field_name("property")) else { return };
    if prop.kind() != "property_identifier" || prop.is_missing() {
        return;
    }
    // 대입 대상(`x.y = …`)은 사용자가 더하는 속성일 수 있다
    if node.parent().is_some_and(|p| p.kind() == "assignment_expression" && p.child_by_field_name("left").is_some_and(|l| l.byte_range() == node.byte_range())) {
        return;
    }
    let Some(ty) = a.type_of(obj) else { return };
    if !a.api.is_host_type(&ty) {
        return;
    }
    let name = node_text(prop, text);
    let members = a.members(&ty);
    if members.iter().any(|m| m.name == name) || builtins::OBJECT_MEMBERS.contains(&name) {
        return;
    }
    let names: Vec<&str> = members.iter().map(|m| m.name.as_str()).collect();
    match suggest(name, names.iter().copied()) {
        Some(s) => out.push(
            Diagnostic::new(prop.byte_range(), Severity::Warning, codes::UNKNOWN_MEMBER, format!("{ty}에 '{name}'이(가) 없습니다. '{s}'인가요?"))
                .variant("unknown-member.suggest")
                .arg("type", ty.clone())
                .arg("name", name)
                .arg("suggest", s),
        ),
        None => out.push(
            Diagnostic::new(prop.byte_range(), Severity::Warning, codes::UNKNOWN_MEMBER, format!("{ty}에 '{name}'이(가) 없습니다"))
                .arg("type", ty.clone())
                .arg("name", name),
        ),
    }
}

/// 쓰는 중인 낱말의 진단을 뺀다: 캐럿에서 끝나는 `unknown-member`·`no-unused-vars`(`r.sa‸`, `const tot‸`).
pub fn without_typing(diags: Vec<Diagnostic>, caret: usize) -> Vec<Diagnostic> {
    diags
        .into_iter()
        .filter(|d| !(d.range.end == caret && matches!(d.code, codes::UNKNOWN_MEMBER | codes::NO_UNUSED_VARS)))
        .collect()
}

// ── 끄기 주석 ──

/// 끄기 주석 하나.
#[derive(Debug, Clone)]
struct Off {
    scope: Scope,
    rules: Vec<String>,
    line: usize,
    /// 문장 범위(`lumi-disable`).
    statement: Option<Range<usize>>,
}

fn line_of(text: &str, at: usize) -> usize {
    text[..at.min(text.len())].matches('\n').count()
}

/// 주석 자리 뒤 첫 문장(또는 주석을 품은 문장) 범위.
fn statement_after(a: &Analysis, at: usize) -> Option<Range<usize>> {
    let is_stmt = |k: &str| k.ends_with("_statement") || k.ends_with("_declaration");
    let mut best: Option<Range<usize>> = None;
    let mut stack = vec![a.tree.root_node()];
    while let Some(n) = stack.pop() {
        if is_stmt(n.kind()) && n.start_byte() <= at && at < n.end_byte() && n.kind() != "expression_statement" {
            best = Some(n.byte_range());
        }
        if is_stmt(n.kind()) && n.start_byte() >= at {
            return Some(best.map_or(n.byte_range(), |b| b.start..b.end.max(n.end_byte())));
        }
        let mut c = n.walk();
        let ch: Vec<Node> = n.children(&mut c).collect();
        for x in ch.into_iter().rev() {
            if x.end_byte() > at {
                stack.push(x);
            }
        }
    }
    best
}

fn suppress(text: &str, a: &Analysis, diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let mut offs = Vec::new();
    let mut unknown = Vec::new();
    for r in syntax::regions(text).iter().filter(|r| r.kind == RegionKind::LineComment) {
        let body_start = r.range.start + 2;
        let Some((scope, rules)) = parse_directive(&text[body_start..r.range.end]) else { continue };
        for (name, rr) in &rules {
            if !RULES.iter().any(|x| x.eq_ignore_ascii_case(name)) {
                let range = body_start + rr.start..body_start + rr.end;
                match suggest(name, RULES.iter().copied()) {
                    Some(s) => unknown.push(
                        Diagnostic::new(range, Severity::Info, codes::UNKNOWN_RULE, format!("알 수 없는 규칙 '{name}'입니다. '{s}'인가요?"))
                            .variant("unknown-rule.suggest")
                            .arg("name", name.clone())
                            .arg("suggest", s),
                    ),
                    None => unknown.push(
                        Diagnostic::new(range, Severity::Info, codes::UNKNOWN_RULE, format!("알 수 없는 규칙 '{name}'입니다(끄기 주석 무시됨)"))
                            .arg("name", name.clone()),
                    ),
                }
            }
        }
        let statement = (scope == Scope::Statement).then(|| statement_after(a, r.range.end)).flatten();
        offs.push(Off { scope, rules: rules.into_iter().map(|(n, _)| n).collect(), line: line_of(text, r.range.start), statement });
    }
    if offs.is_empty() {
        return diags;
    }
    let mut out: Vec<Diagnostic> = diags
        .into_iter()
        .filter(|d| {
            let line = line_of(text, d.range.start);
            !offs.iter().any(|o| {
                let covers = o.rules.is_empty() || o.rules.iter().any(|r| r.eq_ignore_ascii_case(d.code));
                covers
                    && match o.scope {
                        Scope::Line => o.line == line,
                        Scope::NextLine => o.line + 1 == line,
                        Scope::Statement => o.statement.as_ref().is_some_and(|s| s.start <= d.range.start && d.range.start < s.end),
                    }
            })
        })
        .collect();
    out.extend(unknown);
    out
}

// ── 빠른 수정 ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixKind {
    /// `==` → `===`.
    StrictEquality,
    /// 예전 머리 지시어 줄(`// @allow …`) 지우기.
    RemoveDirective,
    /// 비슷한 멤버 이름으로.
    RenameMember,
    /// 끄기 주석 규칙 이름 고치기.
    ReplaceRule,
    /// 위 줄에 `// lumi-disable-next-line 규칙`.
    DisableLine,
    /// 타입 문제: JSDoc `@param`·`@returns` 타입에 준 종류를 더하기(`arg` = 새 타입).
    WidenDocType,
    /// 타입 문제: 리터럴 값을 문서 타입이 받는 꼴로(`'7'` → `7`, `arg` = 새 값).
    ConvertValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickFix {
    pub kind: FixKind,
    pub range: Range<usize>,
    pub new_text: String,
    /// 넣은 뒤 캐럿(글 전체 기준). `None`이면 바꾼 글 끝.
    pub caret: Option<usize>,
    /// 문구 인자(규칙 이름·지시어 줄·새 이름).
    pub arg: String,
}

/// 진단(`code`, `range`)의 빠른 수정. 글을 다시 린트해 그 진단을 찾는다.
pub fn quick_fixes(text: &str, api: &Api, code: &str, range: Range<usize>) -> Vec<QuickFix> {
    let diags = lint(text, api);
    let Some(d) = diags.iter().find(|d| d.code == code && d.range == range) else { return Vec::new() };
    let mut out = Vec::new();
    match d.code {
        codes::EQEQEQ => {
            let want = d.arg_value("want").unwrap_or("===").to_string();
            out.push(QuickFix { kind: FixKind::StrictEquality, range: d.range.clone(), new_text: want.clone(), caret: None, arg: want });
        }
        codes::ALLOW_DIRECTIVE_OBSOLETE => {
            if let Some((line, shown)) = legacy_allow_directives(text).into_iter().find(|(_, r)| *r == d.range) {
                out.push(QuickFix { kind: FixKind::RemoveDirective, range: line, new_text: String::new(), caret: None, arg: text[shown].to_string() });
            }
            return out;
        }
        codes::UNKNOWN_MEMBER | codes::JSDOC_PARAM_MISMATCH => {
            if let Some(s) = d.arg_value("suggest") {
                out.push(QuickFix { kind: FixKind::RenameMember, range: d.range.clone(), new_text: s.to_string(), caret: None, arg: s.to_string() });
            }
        }
        codes::JSDOC_ARG_TYPE | codes::JSDOC_RETURN_TYPE => {
            if let Some(fix) = crate::typecheck::type_fix(text, d.range.clone()) {
                if let Some(v) = fix.convert {
                    out.push(QuickFix { kind: FixKind::ConvertValue, range: d.range.clone(), new_text: v.clone(), caret: None, arg: v });
                }
                if let Some((r, ty)) = fix.widen {
                    out.push(QuickFix { kind: FixKind::WidenDocType, range: r, new_text: ty.clone(), caret: None, arg: ty });
                }
            }
        }
        codes::UNKNOWN_RULE => {
            if let Some(s) = d.arg_value("suggest") {
                out.push(QuickFix { kind: FixKind::ReplaceRule, range: d.range.clone(), new_text: s.to_string(), caret: None, arg: s.to_string() });
            }
            return out;
        }
        _ => {}
    }
    out.push(disable_line(text, d.range.start, d.code));
    out
}

/// "이 줄에서 끄기": 진단 줄 위에 `// lumi-disable-next-line 규칙`(같은 들여쓰기). 위 줄이 이미 그 주석이면 규칙만 덧붙인다.
fn disable_line(text: &str, at: usize, code: &str) -> QuickFix {
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    if line_start > 0 {
        let prev_start = text[..line_start - 1].rfind('\n').map_or(0, |i| i + 1);
        let prev = &text[prev_start..line_start - 1];
        let prev = prev.strip_suffix('\r').unwrap_or(prev);
        if let Some(i) = prev.find("//")
            && prev.trim_start().starts_with("//")
            && prev[i + 2..].trim_start().starts_with(DISABLE_NEXT_LINE)
        {
            let end = prev_start + prev.trim_end().len();
            return QuickFix { kind: FixKind::DisableLine, range: end..end, new_text: format!(", {code}"), caret: None, arg: code.to_string() };
        }
    }
    let indent: String = text[line_start..].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    QuickFix {
        kind: FixKind::DisableLine,
        range: line_start..line_start,
        new_text: format!("{indent}// {DISABLE_NEXT_LINE} {code}\n"),
        caret: None,
        arg: code.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api() -> Api {
        Api::from_toml(include_str!("../tests/fixtures/api.toml")).unwrap()
    }

    fn codes_of(text: &str) -> Vec<(&'static str, String)> {
        lint(text, &api()).into_iter().map(|d| (d.code, text[d.range].to_string())).collect()
    }

    fn apply(text: &str, f: &QuickFix) -> String {
        format!("{}{}{}", &text[..f.range.start], f.new_text, &text[f.range.end..])
    }

    /// 타입 문제 빠른 수정: 값 바꾸기(`'7'` → `7`)·문서 타입 넓히기(`{number}` → `{number|string}`, `T=` → `(T|…)=`), `@returns`도.
    #[test]
    fn type_quick_fixes_convert_value_and_widen_doc_type() {
        let api = api();
        let fixes = |text: &str, code: &str, at: &str| -> Vec<(FixKind, String)> {
            let d = lint(text, &api).into_iter().find(|d| d.code == code && &text[d.range.clone()] == at).unwrap_or_else(|| panic!("{code} {at}"));
            quick_fixes(text, &api, code, d.range).into_iter().filter(|f| f.kind != FixKind::DisableLine).map(|f| (f.kind, apply(text, &f))).collect()
        };
        let src = "/**\n * @param {number} n 수\n * @param {string=} s 글\n */\nfunction f(n, s) { return n }\nf('7', 3)\n";
        let got = fixes(src, codes::JSDOC_ARG_TYPE, "'7'");
        assert_eq!(got[0], (FixKind::ConvertValue, src.replace("f('7', 3)", "f(7, 3)")));
        assert_eq!(got[1], (FixKind::WidenDocType, src.replace("{number}", "{number|string}")));
        let got = fixes(src, codes::JSDOC_ARG_TYPE, "3");
        assert_eq!(got[0], (FixKind::ConvertValue, src.replace("f('7', 3)", "f('7', '3')")));
        assert_eq!(got[1], (FixKind::WidenDocType, src.replace("{string=}", "{(string|number)=}")));
        // 숫자가 아닌 글은 바꾸지 않고 넓히기만
        let src2 = "/** @param {number} n */\nfunction g(n) { return n }\ng('abc')\n";
        assert_eq!(fixes(src2, codes::JSDOC_ARG_TYPE, "'abc'"), [(FixKind::WidenDocType, src2.replace("{number}", "{number|string}"))]);
        // @returns
        let src3 = "/**\n * @returns {Array<number>} 값\n */\nfunction h() { return 'x' }\nh()\n";
        assert_eq!(fixes(src3, codes::JSDOC_RETURN_TYPE, "'x'"), [(FixKind::WidenDocType, src3.replace("{Array<number>}", "{Array<number>|string}"))]);
        let src4 = "/** @returns {boolean} */\nfunction k() { return 'true' }\nk()\n";
        assert_eq!(fixes(src4, codes::JSDOC_RETURN_TYPE, "'true'")[0], (FixKind::ConvertValue, src4.replace("return 'true'", "return true")));
    }

    #[test]
    fn unused_and_use_before_define() {
        let c = codes_of("const a = 1\nlet b = 2\nconsole.log(a)\nfunction f(x) { return 1 }\nconst _skip = 3\nexport const e = 4");
        assert_eq!(c, vec![(codes::NO_UNUSED_VARS, "b".into()), (codes::NO_UNUSED_VARS, "f".into())]);
        let c = codes_of("console.log(x)\nconst x = 1\nfunction g() { return y }\nconst y = 2\ng()");
        assert_eq!(c, vec![(codes::NO_USE_BEFORE_DEFINE, "x".into())]);
        // for…of 변수도 쓰이면 괜찮다
        assert!(codes_of("for (const row of db.select('x')) console.log(row)").is_empty());
    }

    #[test]
    fn equality_await_and_transaction() {
        let c = codes_of("const a = 1\nif (a == 1 || a != 2 || a == null) {}");
        assert_eq!(c, vec![(codes::EQEQEQ, "==".into()), (codes::EQEQEQ, "!=".into())]);
        let c = codes_of("const r = await db.select('x')\nr.show()");
        assert_eq!(c, vec![(codes::NO_AWAIT, "await".into())]);
        let c = codes_of("db.transaction(async (tx) => { tx.execute('DELETE FROM t') })");
        assert_eq!(c, vec![(codes::NO_ASYNC_TRANSACTION, "async".into())]);
        let c = codes_of("async function f() {}\nf()");
        assert_eq!(c, vec![(codes::NO_AWAIT, "async".into())]);
    }

    #[test]
    fn legacy_allow_directives_are_obsolete() {
        // 권한이 필요한 호출에도 지시어를 넣으라고 하지 않는다(권한은 앱의 스크립트 권한)
        assert!(codes_of("db.execute('DELETE FROM t')\nrest.get('https://a.example.com/x')\nfs.writeText('a.txt', 'x')").is_empty());
        let t = "// title: 정리\n// @allow write\n  // @allow net api.example.com\ndb.execute('DELETE FROM t')\n// @allow ddl\n";
        assert_eq!(
            codes_of(t),
            vec![(codes::ALLOW_DIRECTIVE_OBSOLETE, "// @allow write".into()), (codes::ALLOW_DIRECTIVE_OBSOLETE, "// @allow net api.example.com".into())],
            "머리 주석 줄만(코드 뒤 주석은 그냥 주석)"
        );
        let d = lint(t, &api());
        assert_eq!(d[0].severity, Severity::Info);
        let f = quick_fixes(t, &api(), d[0].code, d[0].range.clone());
        assert_eq!(f.len(), 1, "지우기만(끄기 주석 없음)");
        assert_eq!(f[0].kind, FixKind::RemoveDirective);
        assert_eq!(apply(t, &f[0]), "// title: 정리\n  // @allow net api.example.com\ndb.execute('DELETE FROM t')\n// @allow ddl\n");
    }

    #[test]
    fn unknown_members_with_suggestion() {
        let d = lint("const r = db.select('x')\nconsole.log(r.rowcount, r.columns, r.toString())\ndb.selectt('x')\nr.foo = 1", &api());
        let got: Vec<_> = d.iter().map(|d| (d.code, d.arg_value("suggest"))).collect();
        assert_eq!(got, vec![(codes::UNKNOWN_MEMBER, Some("rowCount")), (codes::UNKNOWN_MEMBER, Some("select"))]);
        // 행(열 이름)·모르는 타입은 보지 않는다
        assert!(codes_of("for (const row of db.select('x')) console.log(row.anything)\nconst o = {}\no.zzz").is_empty());
    }

    #[test]
    fn typing_word_is_not_reported() {
        let t = "const r = db.select('x')
r.sa";
        let d = lint(t, &api());
        assert!(d.iter().any(|d| d.code == codes::UNKNOWN_MEMBER));
        assert!(!without_typing(d.clone(), t.len()).iter().any(|d| d.code == codes::UNKNOWN_MEMBER));
        assert_eq!(without_typing(d.clone(), 3).len(), d.len());
    }

    #[test]
    fn suppression_comments() {
        let t = "const a = 1\n// lumi-disable-next-line eqeqeq\nif (a == 2) {}\nif (a == 3) {} // lumi-disable-line\n// lumi-disable eqeqeq\nif (a == 4) {\n  a == 5\n}\nif (a == 6) {}";
        let c = codes_of(t);
        assert_eq!(c, vec![(codes::EQEQEQ, "==".into())]);
        assert_eq!(lint(t, &api())[0].range.start, t.rfind("==").unwrap());
        let d = lint("// lumi-disable-next-line eqeqe\nconst a = 1\nif (a == 1) {}", &api());
        assert!(d.iter().any(|d| d.code == codes::UNKNOWN_RULE && d.arg_value("suggest") == Some("eqeqeq")));
    }

    #[test]
    fn fixes() {
        let t = "const a = 1\nif (a == 1) {}";
        let d = lint(t, &api());
        let f = quick_fixes(t, &api(), d[0].code, d[0].range.clone());
        assert_eq!(f[0].kind, FixKind::StrictEquality);
        assert_eq!(apply(t, &f[0]), "const a = 1\nif (a === 1) {}");
        assert_eq!(apply(t, &f[1]), "const a = 1\n// lumi-disable-next-line eqeqeq\nif (a == 1) {}");
        // 멤버 이름
        let t = "db.selectt('x')";
        let d = lint(t, &api());
        let f = quick_fixes(t, &api(), d[0].code, d[0].range.clone());
        assert_eq!(apply(t, &f[0]), "db.select('x')");
        // 이미 끄기 주석이 있으면 덧붙인다
        let t = "const a = 1\nconst b = 2\n// lumi-disable-next-line eqeqeq\nif (a == b) console.log(c)\nconst c = 1";
        let d = lint(t, &api());
        let tdz = d.iter().find(|d| d.code == codes::NO_USE_BEFORE_DEFINE).unwrap();
        let f = quick_fixes(t, &api(), tdz.code, tdz.range.clone());
        assert!(apply(t, f.last().unwrap()).contains("// lumi-disable-next-line eqeqeq, no-use-before-define\n"));
    }
}
