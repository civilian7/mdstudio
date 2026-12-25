//! 아주 작은 타입 추적(docs/27 9.3): 대입 꼴만 본다. 일반 JS 타입 추론은 하지 않는다 — 모르면 `None`.
//!
//! | 꼴 | 타입 |
//! |---|---|
//! | 전역 `db`·`fs`·`rest` … | `[complete.globals]` |
//! | `connect(…)`·`connectProfile(…)`·`x.open()` … | 레퍼런스 `returns` |
//! | `const r = db.select(…)`, 나중 대입 `r = …` | 오른쪽 식의 타입(캐럿 앞 마지막 것) |
//! | `for (const row of r)` | 원소 타입(`Result` → Row, `X[]` → X) |
//! | `db.transaction(tx => …)`, `r.map(row => …)`, `rows.filter(x => …)` | `[complete.callbacks]`, 배열 원소 |
//! | `new Decimal(…)` | `[complete.classes]` |
//! | `r.toObjects()[0]` | 원소 |

use tree_sitter::{Node, Tree};

use crate::api::{Api, Call};
use crate::builtins;
use crate::syntax::{self, DeclSource, Scopes, node_text};

/// 추적 깊이 한도(서로 기대는 대입 고리 막기).
const MAX_DEPTH: usize = 12;

/// 멤버 보기(레퍼런스 멤버 또는 JS 내장 멤버).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberView {
    pub name: String,
    pub call: Option<Call>,
    pub returns: Option<String>,
    /// 레퍼런스 시그니처(내장은 없음).
    pub sig: Option<String>,
    /// 레퍼런스 항목 번호.
    pub entry: Option<usize>,
}

/// 내장 정적 객체 타입 이름 접두어(`%JSON`).
pub const BUILTIN_PREFIX: char = '%';

/// 한 글의 분석(트리 + 범위).
pub struct Analysis<'a> {
    pub text: &'a str,
    pub tree: Tree,
    pub scopes: Scopes,
    pub api: &'a Api,
}

impl<'a> Analysis<'a> {
    pub fn new(text: &'a str, api: &'a Api) -> Option<Self> {
        let tree = syntax::parse(text)?;
        let scopes = Scopes::analyze(&tree, text);
        Some(Self { text, tree, scopes, api })
    }

    /// 타입의 멤버들.
    pub fn members(&self, ty: &str) -> Vec<MemberView> {
        let builtin = |list: &[(&str, Option<Call>, Option<&str>)], same: &str| -> Vec<MemberView> {
            list.iter()
                .map(|(n, c, r)| MemberView {
                    name: n.to_string(),
                    call: *c,
                    returns: r.map(|r| match r {
                        "same" => same.to_string(),
                        "elem" => same.strip_suffix("[]").unwrap_or(same).to_string(),
                        other => other.to_string(),
                    }),
                    sig: None,
                    entry: None,
                })
                .collect()
        };
        if ty.ends_with("[]") {
            return builtin(builtins::ARRAY, ty);
        }
        if ty == "string" {
            return builtin(builtins::STRING, ty);
        }
        if let Some(obj) = ty.strip_prefix(BUILTIN_PREFIX) {
            return builtins::statics(obj)
                .map(|(n, c, r)| MemberView { name: n.to_string(), call: c, returns: r.map(str::to_string), sig: None, entry: None })
                .collect();
        }
        self.api
            .members_of(ty)
            .map(|m| MemberView { name: m.name.clone(), call: m.call, returns: m.returns.clone(), sig: Some(m.sig.clone()), entry: Some(m.entry) })
            .collect()
    }

    pub fn member(&self, ty: &str, name: &str) -> Option<MemberView> {
        self.members(ty).into_iter().find(|m| m.name == name)
    }

    /// 전역 이름의 타입(지역 선언이 가리면 쓰지 않는다 — 부르는 쪽이 먼저 지역을 본다).
    fn global_type(&self, name: &str) -> Option<String> {
        if let Some(t) = self.api.global_type(name) {
            return Some(t);
        }
        if builtins::STATICS.iter().any(|(o, ..)| *o == name) {
            return Some(format!("{BUILTIN_PREFIX}{name}"));
        }
        None
    }

    /// 식의 타입.
    pub fn type_of(&self, node: Node) -> Option<String> {
        self.type_at(node, 0)
    }

    fn node(&self, range: std::ops::Range<usize>) -> Option<Node<'_>> {
        syntax::node_at_range(&self.tree, range)
    }

    fn type_at(&self, node: Node, depth: usize) -> Option<String> {
        if depth > MAX_DEPTH {
            return None;
        }
        let d = depth + 1;
        match node.kind() {
            "identifier" => self.name_type(node_text(node, self.text), node.start_byte(), d),
            "parenthesized_expression" | "await_expression" => node.named_child(0).and_then(|n| self.type_at(n, d)),
            "string" | "template_string" => Some("string".into()),
            "new_expression" => {
                let c = node.child_by_field_name("constructor")?;
                (c.kind() == "identifier").then(|| self.api.class_type(node_text(c, self.text))).flatten()
            }
            "subscript_expression" => {
                let t = self.type_at(node.child_by_field_name("object")?, d)?;
                self.api.element_of(&t)
            }
            "member_expression" => {
                let t = self.type_at(node.child_by_field_name("object")?, d)?;
                let p = node.child_by_field_name("property")?;
                self.member(&t, node_text(p, self.text)).filter(|m| m.call.is_none()).and_then(|m| m.returns)
            }
            "call_expression" => {
                let f = node.child_by_field_name("function")?;
                match f.kind() {
                    "identifier" => {
                        let name = node_text(f, self.text);
                        if self.scopes.lookup(name, self.scopes.scope_at(f.start_byte())).is_some() {
                            return None;
                        }
                        self.api.global(name).and_then(|m| m.returns.clone())
                    }
                    "member_expression" => {
                        let t = self.type_at(f.child_by_field_name("object")?, d)?;
                        let p = f.child_by_field_name("property")?;
                        self.member(&t, node_text(p, self.text)).and_then(|m| m.returns)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// 이름의 타입(캐럿 `at`에서 보이는 선언 → 그 앞 마지막 대입, 없으면 전역).
    pub fn name_type(&self, name: &str, at: usize, depth: usize) -> Option<String> {
        if depth > MAX_DEPTH {
            return None;
        }
        let scope = self.scopes.scope_at(at);
        let decl = self.scopes.lookup(name, scope);
        // 캐럿 앞 마지막 대입(같은 선언 또는 둘 다 전역)
        let assign = self
            .scopes
            .assigns
            .iter()
            .filter(|(r, rhs)| {
                let rf = &self.scopes.refs[*r];
                rf.name == name && rf.decl == decl && rhs.end <= at
            })
            .max_by_key(|(_, rhs)| rhs.start);
        let from_decl = decl.map(|i| &self.scopes.decls[i]).filter(|d| !d.destructured);
        let decl_start = from_decl.map(|d| d.range.start);
        if let Some((_, rhs)) = assign
            && decl_start.is_none_or(|s| rhs.start > s)
            && let Some(t) = self.node(rhs.clone()).and_then(|n| self.type_at(n, depth + 1))
        {
            return Some(t);
        }
        match from_decl {
            Some(dc) => match &dc.source {
                DeclSource::Init(r) => self.node(r.clone()).and_then(|n| self.type_at(n, depth + 1)),
                DeclSource::ForOf(r) => {
                    let t = self.node(r.clone()).and_then(|n| self.type_at(n, depth + 1))?;
                    self.api.element_of(&t)
                }
                DeclSource::Param { function, index } => self.param_type(function.clone(), *index, depth + 1),
                DeclSource::None => None,
            },
            None if decl.is_none() => self.global_type(name),
            None => None,
        }
    }

    /// 콜백 매개변수 타입: 함수가 `받는쪽.메서드(…)`의 인자일 때.
    fn param_type(&self, function: std::ops::Range<usize>, index: usize, depth: usize) -> Option<String> {
        let f = self.node(function)?;
        let args = f.parent().filter(|p| p.kind() == "arguments")?;
        let call = args.parent().filter(|p| p.kind() == "call_expression")?;
        let callee = call.child_by_field_name("function").filter(|c| c.kind() == "member_expression")?;
        let t = self.type_at(callee.child_by_field_name("object")?, depth)?;
        let method = node_text(callee.child_by_field_name("property")?, self.text);
        if t.ends_with("[]") && builtins::ARRAY_CALLBACKS.contains(&method) {
            let want = if method == "reduce" { 1 } else { 0 };
            return (index == want).then(|| self.api.element_of(&t)).flatten();
        }
        (index == 0).then(|| self.api.callback_param(&t, method)).flatten()
    }

    /// 결과(`Result`·`Row`)를 만든 SELECT 글: 변수 → 초기값·for…of·콜백을 따라 `db.select('…')`의 첫 인자 글.
    pub fn origin_sql(&self, node: Node) -> Option<String> {
        self.origin_at(node, 0)
    }

    fn origin_at(&self, node: Node, depth: usize) -> Option<String> {
        if depth > MAX_DEPTH {
            return None;
        }
        let d = depth + 1;
        match node.kind() {
            "identifier" => {
                let name = node_text(node, self.text);
                let decl = self.scopes.lookup(name, self.scopes.scope_at(node.start_byte()))?;
                let dc = &self.scopes.decls[decl];
                match &dc.source {
                    DeclSource::Init(r) | DeclSource::ForOf(r) => self.node(r.clone()).and_then(|n| self.origin_at(n, d)),
                    DeclSource::Param { function, .. } => {
                        let f = self.node(function.clone())?;
                        let call = f.parent()?.parent().filter(|p| p.kind() == "call_expression")?;
                        let callee = call.child_by_field_name("function").filter(|c| c.kind() == "member_expression")?;
                        let method = node_text(callee.child_by_field_name("property")?, self.text);
                        if method == "each" {
                            return first_string_arg(call, self.text);
                        }
                        self.origin_at(callee.child_by_field_name("object")?, d)
                    }
                    DeclSource::None => None,
                }
            }
            "parenthesized_expression" | "await_expression" => node.named_child(0).and_then(|n| self.origin_at(n, d)),
            "subscript_expression" => self.origin_at(node.child_by_field_name("object")?, d),
            "call_expression" => {
                let callee = node.child_by_field_name("function").filter(|c| c.kind() == "member_expression")?;
                let method = node_text(callee.child_by_field_name("property")?, self.text);
                match method {
                    "select" | "selectOne" | "query" | "cursor" => first_string_arg(node, self.text),
                    // 결과에서 결과로(toObjects·row·fetch·next·filter …): 받는 쪽을 따라간다
                    _ => self.origin_at(callee.child_by_field_name("object")?, d),
                }
            }
            _ => None,
        }
    }
}

/// 호출의 첫 인자가 문자열 글자(따옴표·대입 없는 템플릿)면 그 내용.
pub fn first_string_arg(call: Node, text: &str) -> Option<String> {
    let args = call.child_by_field_name("arguments")?;
    let first = args.named_child(0)?;
    string_value(first, text)
}

/// 문자열 글자 노드의 내용(`${}` 있는 템플릿은 `None`).
pub fn string_value(node: Node, text: &str) -> Option<String> {
    match node.kind() {
        "string" => {
            let t = node_text(node, text);
            Some(t.get(1..t.len().saturating_sub(1)).unwrap_or_default().to_string())
        }
        "template_string" => {
            let mut c = node.walk();
            if node.named_children(&mut c).any(|n| n.kind() == "template_substitution") {
                return None;
            }
            let t = node_text(node, text);
            Some(t.get(1..t.len().saturating_sub(1)).unwrap_or_default().to_string())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::expression_ending_at;

    fn api() -> Api {
        Api::from_toml(include_str!("../tests/fixtures/api.toml")).unwrap()
    }

    /// `‸` 앞 식(점 앞)의 타입.
    fn ty(src: &str) -> Option<String> {
        let at = src.find('‸').unwrap();
        // 완성처럼 쓰는 중인 `x.` 뒤에 자리 이름을 넣는다
        let text = src.replace('‸', "_p");
        let api = api();
        let a = Analysis::new(&text, &api).unwrap();
        let end = text[..at].trim_end_matches('.').len();
        let n = expression_ending_at(&a.tree, end)?;
        a.type_of(n)
    }

    #[test]
    fn assignment_patterns() {
        assert_eq!(ty("db.‸").as_deref(), Some("Connection"));
        assert_eq!(ty("const r = db.select('x')\nr.‸").as_deref(), Some("Result"));
        assert_eq!(ty("let c = connect('profile:a').open()\nc.‸").as_deref(), Some("Connection"));
        assert_eq!(ty("const p = connectProfile('a')\np.‸").as_deref(), Some("Connection"));
        assert_eq!(ty("db = connectProfile('a')\ndb.‸").as_deref(), Some("Connection"));
        assert_eq!(ty("const r = db.select('x')\nfor (const row of r) { row.‸ }").as_deref(), Some("Row"));
        assert_eq!(ty("const c = db.select('x').chart('bar')\nc.‸").as_deref(), Some("Chart"));
        assert_eq!(ty("const t = db.table('x')\nt.‸").as_deref(), Some("Table"));
        assert_eq!(ty("const t = db.table('x')\nt.columns[0].‸").as_deref(), Some("Column"));
        assert_eq!(ty("const t = db.table('x')\nt.columns.map(c => c.‸)").as_deref(), Some("Column"));
        assert_eq!(ty("const r = fs.readCsv('a.csv')\nr.‸").as_deref(), Some("Result"));
        assert_eq!(ty("const k = db.query('x')\nk.‸").as_deref(), Some("Cursor"));
        assert_eq!(ty("const k = db.query('x')\nfor (const x of k) x.‸").as_deref(), Some("Row"));
        assert_eq!(ty("db.transaction(tx => { tx.‸ })").as_deref(), Some("Connection"));
        assert_eq!(ty("db.select('x').map((row, i) => row.‸)").as_deref(), Some("Row"));
        assert_eq!(ty("const res = rest.get('https://a')\nres.‸").as_deref(), Some("Response"));
        assert_eq!(ty("const api = rest('https://a')\napi.get('/x').‸").as_deref(), Some("Response"));
        assert_eq!(ty("const d = new Decimal('1.5')\nd.add(1).‸").as_deref(), Some("Decimal"));
        assert_eq!(ty("const rows = db.select('x').toObjects()\nrows.filter(x => x.a)[0].‸").as_deref(), Some("Row"));
        assert_eq!(ty("JSON.‸").as_deref(), Some("%JSON"));
        // 모르는 것은 모른다
        assert_eq!(ty("const x = foo()\nx.‸"), None);
        assert_eq!(ty("function f(db) { db.‸ }"), None);
        // 나중 대입이 이긴다(캐럿 앞 것만)
        assert_eq!(ty("let x = db.select('a')\nx = db.table('t')\nx.‸").as_deref(), Some("Table"));
        assert_eq!(ty("let x = db.select('a')\nx.‸\nx = db.table('t')").as_deref(), Some("Result"));
    }

    #[test]
    fn origin_sql_follows_variables() {
        let api = api();
        let text = "const r = db.select('SELECT a, b AS c FROM t')\nfor (const row of r) row.x\nr.map(q => q.y)";
        let a = Analysis::new(text, &api).unwrap();
        for at in [text.find("row.x").unwrap() + 3, text.find("q.y").unwrap() + 1] {
            let n = expression_ending_at(&a.tree, at).unwrap();
            assert_eq!(a.origin_sql(n).as_deref(), Some("SELECT a, b AS c FROM t"), "{}", node_text(n, text));
        }
    }
}
