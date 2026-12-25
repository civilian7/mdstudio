//! 구문 도구: tree-sitter-javascript 파싱, 문자열·주석 자리 찾기(낱말 스캔, 덜 쓴 글에도), 이름 범위(스코프)·선언·참조.
//!
//! 범위 분석은 린트(쓰지 않는 변수·선언 전 사용)와 타입 추적(변수 → 초기값)이 함께 쓴다. 일반 JS 의미 분석을 다 하지
//! 않는다: `with`·`eval`은 보지 않고, `var`는 함수 범위, `let`/`const`/`class`는 블록 범위, 함수 선언은 둘러싼 블록 범위로 본다.

use std::ops::Range;

use tree_sitter::{Node, Parser, Tree};

/// 글을 파싱한다(언어 설정 실패는 없다고 본다: 같은 크레이트 문법).
pub fn parse(text: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_javascript::LANGUAGE.into()).ok()?;
    parser.parse(text, None)
}

pub fn node_text<'a>(node: Node, text: &'a str) -> &'a str {
    text.get(node.byte_range()).unwrap_or_default()
}

/// `range`와 정확히 같은 범위의 가장 바깥 노드.
pub fn node_at_range<'t>(tree: &'t Tree, range: Range<usize>) -> Option<Node<'t>> {
    let mut n = tree.root_node().descendant_for_byte_range(range.start, range.end)?;
    if n.byte_range() != range {
        return None;
    }
    while let Some(p) = n.parent() {
        if p.byte_range() == range {
            n = p;
        } else {
            break;
        }
    }
    Some(n)
}

/// 식 노드 종류(받는 쪽 찾기에 쓴다).
pub fn is_expression(kind: &str) -> bool {
    matches!(
        kind,
        "identifier"
            | "member_expression"
            | "call_expression"
            | "subscript_expression"
            | "parenthesized_expression"
            | "new_expression"
            | "await_expression"
            | "this"
            | "string"
            | "template_string"
            | "array"
            | "object"
    )
}

/// `end`에서 끝나는 가장 큰 식(`db.select('x')` + `.`이면 그 호출식).
pub fn expression_ending_at(tree: &Tree, end: usize) -> Option<Node<'_>> {
    if end == 0 {
        return None;
    }
    let mut n = tree.root_node().descendant_for_byte_range(end - 1, end - 1)?;
    // 잎에서 시작: 끝이 맞는 식이 나올 때까지 올라간다
    while !(n.end_byte() == end && is_expression(n.kind())) {
        let p = n.parent()?;
        if p.end_byte() > end && !is_expression(p.kind()) && p.kind() != "arguments" && p.kind() != "template_substitution" {
            return None;
        }
        n = p;
        if n.end_byte() > end {
            return None;
        }
    }
    while let Some(p) = n.parent() {
        if p.end_byte() == end && is_expression(p.kind()) {
            n = p;
        } else {
            break;
        }
    }
    Some(n)
}

// ── 낱말 스캔: 문자열·주석 자리(트리가 깨진 글에도 동작) ──

/// 글 안 영역 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionKind {
    LineComment,
    BlockComment,
    /// 따옴표(`'` 또는 `"`) 문자열.
    Quote(u8),
    /// 템플릿 문자열의 글 조각(`${…}` 밖).
    Template,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub kind: RegionKind,
    /// 여는 기호부터 닫는 기호까지(닫히지 않았으면 줄 끝·글 끝까지).
    pub range: Range<usize>,
    pub closed: bool,
}

impl Region {
    /// 글 내용(따옴표 안) 범위.
    pub fn content(&self) -> Range<usize> {
        let open = match self.kind {
            RegionKind::LineComment | RegionKind::BlockComment => 2,
            RegionKind::Quote(_) | RegionKind::Template => 1,
        };
        let close = match (self.kind, self.closed) {
            (_, false) | (RegionKind::LineComment, _) => 0,
            (RegionKind::BlockComment, true) => 2,
            _ => 1,
        };
        let s = (self.range.start + open).min(self.range.end);
        s..self.range.end.saturating_sub(close).max(s)
    }

    /// 캐럿이 이 영역 안(내용 자리)에 있는가.
    pub fn holds(&self, offset: usize) -> bool {
        let c = self.content();
        c.start <= offset && offset <= c.end && (offset < self.range.end || !self.closed || matches!(self.kind, RegionKind::LineComment))
    }
}

/// 문자열·주석·정규식 영역을 앞에서부터 읽는다. 정규식은 영역으로 내지 않고 건너뛴다(`/` 앞이 값이면 나눗셈).
pub fn regions(text: &str) -> Vec<Region> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    // 템플릿 `${` 깊이: 중괄호 수 스택
    let mut tmpl: Vec<usize> = Vec::new();
    let mut braces = 0usize;
    let mut last_sig: u8 = b'(';
    while i < b.len() {
        let c = b[i];
        match c {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                let s = i;
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                let e = if i > s && b[i - 1] == b'\r' { i - 1 } else { i };
                out.push(Region { kind: RegionKind::LineComment, range: s..e, closed: true });
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let s = i;
                i += 2;
                let mut closed = false;
                while i < b.len() {
                    if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                        i += 2;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                out.push(Region { kind: RegionKind::BlockComment, range: s..i, closed });
                continue;
            }
            b'/' if !(last_sig.is_ascii_alphanumeric() || matches!(last_sig, b')' | b']' | b'}' | b'_' | b'$') || last_sig >= 0x80) => {
                // 정규식: 같은 줄 안 닫는 `/`(문자 클래스 안 `/`는 무시)
                i += 1;
                let mut class = false;
                while i < b.len() && b[i] != b'\n' {
                    match b[i] {
                        b'\\' => i += 1,
                        b'[' => class = true,
                        b']' => class = false,
                        b'/' if !class => break,
                        _ => {}
                    }
                    i += 1;
                }
                i += 1;
                while i < b.len() && b[i].is_ascii_alphabetic() {
                    i += 1;
                }
                last_sig = b'a';
                continue;
            }
            b'\'' | b'"' => {
                let s = i;
                i += 1;
                let mut closed = false;
                while i < b.len() && b[i] != b'\n' {
                    if b[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if b[i] == c {
                        i += 1;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                let e = i.min(b.len());
                out.push(Region { kind: RegionKind::Quote(c), range: s..e, closed });
                last_sig = b'a';
                continue;
            }
            b'`' => {
                i = template_piece(b, i, &mut out);
                if out.last().is_some_and(|r| r.closed && b.get(i.wrapping_sub(2)) == Some(&b'$')) {
                    // `${`에서 멈춤
                    tmpl.push(braces);
                    braces += 1;
                }
                last_sig = b'a';
                continue;
            }
            b'{' => braces += 1,
            b'}' => {
                braces = braces.saturating_sub(1);
                if tmpl.last() == Some(&braces) {
                    tmpl.pop();
                    // 템플릿 이어 읽기(`}`부터)
                    i = template_piece(b, i, &mut out);
                    if out.last().is_some_and(|r| r.closed && b.get(i.wrapping_sub(2)) == Some(&b'$')) {
                        tmpl.push(braces);
                        braces += 1;
                    }
                    last_sig = b'a';
                    continue;
                }
            }
            _ => {}
        }
        if !c.is_ascii_whitespace() {
            last_sig = c;
        }
        i += 1;
    }
    out
}

/// 템플릿 조각 하나(`` ` `` 또는 `}`에서 시작, `` ` `` 또는 `${`에서 끝). 끝난 뒤 자리를 돌려준다.
/// `${`에서 멈춘 조각은 `closed`이고 끝 두 글자가 `${`다.
fn template_piece(b: &[u8], start: usize, out: &mut Vec<Region>) -> usize {
    let mut i = start + 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'`' => {
                out.push(Region { kind: RegionKind::Template, range: start..i + 1, closed: true });
                return i + 1;
            }
            b'$' if b.get(i + 1) == Some(&b'{') => {
                out.push(Region { kind: RegionKind::Template, range: start..i + 2, closed: true });
                return i + 2;
            }
            _ => i += 1,
        }
    }
    out.push(Region { kind: RegionKind::Template, range: start..b.len(), closed: false });
    b.len()
}

/// 캐럿이 든 문자열·주석 영역.
pub fn region_at(regions: &[Region], offset: usize) -> Option<&Region> {
    regions.iter().find(|r| r.range.start < offset && r.holds(offset))
}

// ── 범위(스코프)·선언·참조 ──

/// 선언 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclKind {
    Const,
    Let,
    Var,
    Function,
    Class,
    Param,
    Catch,
    Import,
}

/// 선언에서 타입을 얻는 곳.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclSource {
    /// 초기값 식 범위.
    Init(Range<usize>),
    /// `for (… of 식)`의 식 범위(원소 타입).
    ForOf(Range<usize>),
    /// 함수(콜백) 노드 범위와 인자 번호.
    Param { function: Range<usize>, index: usize },
    None,
}

#[derive(Debug, Clone)]
pub struct Decl {
    pub name: String,
    pub kind: DeclKind,
    /// 이름 범위.
    pub range: Range<usize>,
    pub scope: usize,
    pub source: DeclSource,
    /// 구조 분해(`const { a } = …`)로 나온 이름이면 초기값 타입이 이 이름의 타입이 아니다.
    pub destructured: bool,
    pub exported: bool,
}

#[derive(Debug, Clone)]
pub struct ScopeInfo {
    pub range: Range<usize>,
    pub parent: Option<usize>,
    /// 함수 경계(함수·화살표·메서드)인가.
    pub function: bool,
}

/// 참조(이름을 읽는 자리).
#[derive(Debug, Clone)]
pub struct Reference {
    pub name: String,
    pub range: Range<usize>,
    pub scope: usize,
    /// 풀린 선언 번호.
    pub decl: Option<usize>,
    /// 대입의 왼쪽(`x = …`)인가.
    pub write: bool,
}

#[derive(Debug, Default)]
pub struct Scopes {
    pub scopes: Vec<ScopeInfo>,
    pub decls: Vec<Decl>,
    pub refs: Vec<Reference>,
    /// 대입 `이름 = 식`: (참조 번호, 오른쪽 식 범위).
    pub assigns: Vec<(usize, Range<usize>)>,
    decl_ranges: std::collections::HashSet<(usize, usize)>,
}

fn is_function(kind: &str) -> bool {
    matches!(
        kind,
        "function_declaration" | "function_expression" | "function" | "arrow_function" | "method_definition" | "generator_function_declaration" | "generator_function"
    )
}

fn opens_scope(kind: &str) -> bool {
    is_function(kind) || matches!(kind, "program" | "statement_block" | "for_statement" | "for_in_statement" | "catch_clause" | "class_body" | "switch_body")
}

impl Scopes {
    pub fn analyze(tree: &Tree, text: &str) -> Self {
        let mut s = Scopes::default();
        let root = tree.root_node();
        s.scopes.push(ScopeInfo { range: root.byte_range(), parent: None, function: true });
        s.walk(root, 0, text, 0);
        s.resolve();
        s
    }

    /// 캐럿 자리의 가장 안쪽 범위.
    pub fn scope_at(&self, offset: usize) -> usize {
        let mut best = 0;
        for (i, sc) in self.scopes.iter().enumerate() {
            if sc.range.start <= offset && offset <= sc.range.end && sc.range.len() <= self.scopes[best].range.len() {
                best = i;
            }
        }
        best
    }

    /// `name`을 `scope`에서 바깥으로 찾는다.
    pub fn lookup(&self, name: &str, scope: usize) -> Option<usize> {
        let mut cur = Some(scope);
        while let Some(sc) = cur {
            if let Some(d) = self.decls.iter().rposition(|d| d.scope == sc && d.name == name) {
                return Some(d);
            }
            cur = self.scopes[sc].parent;
        }
        None
    }

    /// 캐럿에서 보이는 선언들(안쪽 먼저, 같은 이름은 하나).
    pub fn visible(&self, offset: usize) -> Vec<&Decl> {
        let mut out: Vec<&Decl> = Vec::new();
        let mut cur = Some(self.scope_at(offset));
        while let Some(sc) = cur {
            for d in self.decls.iter().filter(|d| d.scope == sc) {
                // 블록 범위 선언은 앞에 있어야 쓸 수 있다(함수·var·매개변수는 어디서나)
                let ready = matches!(d.kind, DeclKind::Function | DeclKind::Var | DeclKind::Param | DeclKind::Import | DeclKind::Catch) || d.range.end <= offset;
                if ready && !out.iter().any(|o| o.name == d.name) {
                    out.push(d);
                }
            }
            cur = self.scopes[sc].parent;
        }
        out
    }

    fn function_scope(&self, mut scope: usize) -> usize {
        while !self.scopes[scope].function {
            match self.scopes[scope].parent {
                Some(p) => scope = p,
                None => break,
            }
        }
        scope
    }

    #[allow(clippy::too_many_arguments)]
    fn declare(&mut self, name: &str, kind: DeclKind, range: Range<usize>, scope: usize, source: DeclSource, destructured: bool, exported: bool) {
        self.decl_ranges.insert((range.start, range.end));
        self.decls.push(Decl { name: name.to_string(), kind, range, scope, source, destructured, exported });
    }

    /// 패턴(식별자·구조 분해) 안 이름들을 선언한다.
    #[allow(clippy::too_many_arguments)]
    fn declare_pattern(&mut self, node: Node, text: &str, kind: DeclKind, scope: usize, source: &DeclSource, exported: bool, top: bool) {
        match node.kind() {
            "identifier" | "shorthand_property_identifier_pattern" => {
                let src = if top { source.clone() } else { DeclSource::None };
                self.declare(node_text(node, text), kind, node.byte_range(), scope, src, !top, exported);
            }
            "assignment_pattern" => {
                if let Some(l) = node.child_by_field_name("left") {
                    self.declare_pattern(l, text, kind, scope, source, exported, top);
                }
            }
            "pair_pattern" => {
                if let Some(v) = node.child_by_field_name("value") {
                    self.declare_pattern(v, text, kind, scope, source, exported, false);
                }
            }
            "object_pattern" | "array_pattern" | "rest_pattern" | "object_assignment_pattern" => {
                let mut c = node.walk();
                for ch in node.named_children(&mut c) {
                    self.declare_pattern(ch, text, kind, scope, source, exported, false);
                }
            }
            _ => {}
        }
    }

    fn params(&mut self, func: Node, text: &str, scope: usize) {
        let fr = func.byte_range();
        if let Some(p) = func.child_by_field_name("parameter") {
            self.declare_pattern(p, text, DeclKind::Param, scope, &DeclSource::Param { function: fr.clone(), index: 0 }, false, true);
        }
        if let Some(ps) = func.child_by_field_name("parameters") {
            let mut c = ps.walk();
            for (i, p) in ps.named_children(&mut c).filter(|n| n.kind() != "comment").enumerate() {
                self.declare_pattern(p, text, DeclKind::Param, scope, &DeclSource::Param { function: fr.clone(), index: i }, false, true);
            }
        }
    }

    fn walk(&mut self, node: Node, scope: usize, text: &str, depth: usize) {
        if depth > 1500 {
            return;
        }
        let kind = node.kind();
        let exported = node.parent().is_some_and(|p| p.kind() == "export_statement");
        // 선언 이름(둘러싼 범위에)
        match kind {
            "function_declaration" | "generator_function_declaration" | "class_declaration" => {
                if let Some(n) = node.child_by_field_name("name") {
                    let k = if kind == "class_declaration" { DeclKind::Class } else { DeclKind::Function };
                    self.declare(node_text(n, text), k, n.byte_range(), scope, DeclSource::None, false, exported);
                }
            }
            "lexical_declaration" | "variable_declaration" => {
                let k = if kind == "variable_declaration" {
                    DeclKind::Var
                } else if node.child(0).is_some_and(|c| c.kind() == "const") {
                    DeclKind::Const
                } else {
                    DeclKind::Let
                };
                let target = if k == DeclKind::Var { self.function_scope(scope) } else { scope };
                let mut c = node.walk();
                for d in node.named_children(&mut c).filter(|n| n.kind() == "variable_declarator") {
                    let src = d.child_by_field_name("value").map_or(DeclSource::None, |v| DeclSource::Init(v.byte_range()));
                    if let Some(n) = d.child_by_field_name("name") {
                        self.declare_pattern(n, text, k, target, &src, exported, true);
                    }
                    // 초기값 안 참조
                    if let Some(v) = d.child_by_field_name("value") {
                        self.walk(v, scope, text, depth + 1);
                    }
                }
                return;
            }
            "import_specifier" => {
                let n = node.child_by_field_name("alias").or_else(|| node.child_by_field_name("name"));
                if let Some(n) = n.filter(|n| n.kind() == "identifier") {
                    self.declare(node_text(n, text), DeclKind::Import, n.byte_range(), 0, DeclSource::None, false, false);
                }
                return;
            }
            "namespace_import" | "import_clause" => {
                let mut c = node.walk();
                for ch in node.named_children(&mut c) {
                    if ch.kind() == "identifier" {
                        self.declare(node_text(ch, text), DeclKind::Import, ch.byte_range(), 0, DeclSource::None, false, false);
                    } else {
                        self.walk(ch, scope, text, depth + 1);
                    }
                }
                return;
            }
            _ => {}
        }
        let mut inner = scope;
        if opens_scope(kind) && kind != "program" {
            self.scopes.push(ScopeInfo { range: node.byte_range(), parent: Some(scope), function: is_function(kind) });
            inner = self.scopes.len() - 1;
            if is_function(kind) {
                self.params(node, text, inner);
                // 함수 식 자기 이름은 그 안에서만
                if matches!(kind, "function_expression" | "function" | "generator_function")
                    && let Some(n) = node.child_by_field_name("name")
                {
                    self.declare(node_text(n, text), DeclKind::Function, n.byte_range(), inner, DeclSource::None, false, false);
                }
            }
            if kind == "for_in_statement"
                && let Some(left) = node.child_by_field_name("left")
            {
                let decl_kind = node.child_by_field_name("kind").map(|k| node_text(k, text));
                let k = match decl_kind {
                    Some("const") => Some(DeclKind::Const),
                    Some("let") => Some(DeclKind::Let),
                    Some("var") => Some(DeclKind::Var),
                    _ => None,
                };
                let of = node.child_by_field_name("operator").is_some_and(|o| node_text(o, text) == "of");
                let src = match (of, node.child_by_field_name("right")) {
                    (true, Some(r)) => DeclSource::ForOf(r.byte_range()),
                    _ => DeclSource::None,
                };
                if let Some(k) = k {
                    let target = if k == DeclKind::Var { self.function_scope(scope) } else { inner };
                    self.declare_pattern(left, text, k, target, &src, false, true);
                    // 오른쪽·본문만 읽는다
                    let mut c = node.walk();
                    for ch in node.named_children(&mut c) {
                        if ch.byte_range() != left.byte_range() {
                            self.walk(ch, inner, text, depth + 1);
                        }
                    }
                    return;
                }
            }
            if kind == "catch_clause"
                && let Some(p) = node.child_by_field_name("parameter")
            {
                self.declare_pattern(p, text, DeclKind::Catch, inner, &DeclSource::None, false, true);
            }
        }
        // 참조
        match kind {
            "identifier" => {
                let parent = node.parent();
                let pk = parent.map(|p| p.kind()).unwrap_or_default();
                // 선언 자리(이미 선언한 이름 범위)와 이름표는 참조가 아니다
                let r = node.byte_range();
                let is_decl_name = matches!(pk, "labeled_statement" | "break_statement" | "continue_statement")
                    || self.decl_ranges.contains(&(r.start, r.end));
                if !is_decl_name {
                    let write = parent.is_some_and(|p| {
                        matches!(pk, "assignment_expression" | "augmented_assignment_expression") && p.child_by_field_name("left").is_some_and(|l| l.byte_range() == node.byte_range())
                    });
                    self.refs.push(Reference { name: node_text(node, text).to_string(), range: node.byte_range(), scope: inner, decl: None, write: write && pk == "assignment_expression" });
                    if write
                        && pk == "assignment_expression"
                        && let Some(r) = parent.and_then(|p| p.child_by_field_name("right"))
                    {
                        self.assigns.push((self.refs.len() - 1, r.byte_range()));
                    }
                }
            }
            "shorthand_property_identifier" => {
                self.refs.push(Reference { name: node_text(node, text).to_string(), range: node.byte_range(), scope: inner, decl: None, write: false });
            }
            _ => {}
        }
        let mut c = node.walk();
        let children: Vec<Node> = node.children(&mut c).collect();
        for ch in children {
            self.walk(ch, inner, text, depth + 1);
        }
    }

    fn resolve(&mut self) {
        for i in 0..self.refs.len() {
            let (name, scope) = (self.refs[i].name.clone(), self.refs[i].scope);
            self.refs[i].decl = self.lookup(&name, scope);
        }
    }

    /// 참조가 `scope`까지 올라가는 동안 함수 경계를 지나는가(클로저 안이면 나중에 불릴 수 있다).
    pub fn crosses_function(&self, from: usize, to: usize) -> bool {
        let mut cur = Some(from);
        while let Some(sc) = cur {
            if sc == to {
                return false;
            }
            if self.scopes[sc].function {
                return true;
            }
            cur = self.scopes[sc].parent;
        }
        false
    }
}

/// 오프셋에 걸친 식별자 낱말 범위(JS 식별자 글자: 글자·숫자·`_`·`$`, 한글 포함).
pub fn word_before(text: &str, offset: usize) -> Range<usize> {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let start = text[..offset].char_indices().rev().take_while(|(_, c)| is_ident_char(*c)).last().map_or(offset, |(i, _)| i);
    start..offset
}

pub fn word_at(text: &str, offset: usize) -> Option<Range<usize>> {
    let r = word_before(text, offset);
    let end = r.end + text[r.end..].chars().take_while(|c| is_ident_char(*c)).map(char::len_utf8).sum::<usize>();
    (r.start < end).then_some(r.start..end)
}

pub fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_strings_comments_templates_regex() {
        let t = "const a = 'x\\'y' // 주석\nconst b = `a${f('q')}b` /* c */ / 2; const re = /'/g; const s = \"z";
        let r = regions(t);
        let kinds: Vec<_> = r.iter().map(|r| (r.kind, &t[r.range.clone()])).collect();
        assert_eq!(
            kinds,
            vec![
                (RegionKind::Quote(b'\''), "'x\\'y'"),
                (RegionKind::LineComment, "// 주석"),
                (RegionKind::Template, "`a${"),
                (RegionKind::Quote(b'\''), "'q'"),
                (RegionKind::Template, "}b`"),
                (RegionKind::BlockComment, "/* c */"),
                (RegionKind::Quote(b'"'), "\"z"),
            ]
        );
        assert!(!r.last().unwrap().closed);
        // 닫히지 않은 문자열 끝 = 캐럿 자리
        assert!(region_at(&r, t.len()).is_some());
        // 닫는 따옴표 뒤는 아니다
        let q = &r[0];
        assert!(region_at(&r, q.range.end).is_none_or(|x| x != q));
    }

    #[test]
    fn scopes_resolve_blocks_params_and_for_of() {
        let t = "const r = db.select('x');\nfor (const row of r) { console.log(row); }\nfunction f(a, { b }) { let c = a; return c + b; }\nlet unused = 1;";
        let tree = parse(t).unwrap();
        let s = Scopes::analyze(&tree, t);
        let names: Vec<_> = s.decls.iter().map(|d| (d.name.as_str(), d.kind)).collect();
        assert!(names.contains(&("r", DeclKind::Const)) && names.contains(&("row", DeclKind::Const)), "{names:?}");
        assert!(names.contains(&("a", DeclKind::Param)) && names.contains(&("b", DeclKind::Param)) && names.contains(&("f", DeclKind::Function)));
        let row = s.decls.iter().position(|d| d.name == "row").unwrap();
        assert!(matches!(s.decls[row].source, DeclSource::ForOf(_)));
        // row 참조는 for 안에서 풀린다
        assert!(s.refs.iter().any(|r| r.name == "row" && r.decl == Some(row)));
        // db·console 은 전역(풀리지 않음)
        assert!(s.refs.iter().any(|r| r.name == "db" && r.decl.is_none()));
        let unused = s.decls.iter().position(|d| d.name == "unused").unwrap();
        assert!(!s.refs.iter().any(|r| r.decl == Some(unused)));
    }

    #[test]
    fn expression_before_dot() {
        let t = "db.select('a').";
        let tree = parse(t).unwrap();
        let n = expression_ending_at(&tree, t.len() - 1).unwrap();
        assert_eq!(n.kind(), "call_expression");
        assert_eq!(node_text(n, t), "db.select('a')");
        let t = "const x = 1;\ndb.";
        let tree = parse(t).unwrap();
        let n = expression_ending_at(&tree, t.len() - 1).unwrap();
        assert_eq!(node_text(n, t), "db");
    }
}
