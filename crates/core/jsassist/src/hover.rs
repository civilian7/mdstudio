//! 마우스 설명: 낱말이 스크립트 API(레퍼런스 항목)이면 그 항목, 지역 변수면 추적한 타입.
//!
//! | 자리 | 결과 |
//! |---|---|
//! | `db.select`의 `select`(받는 쪽 타입을 알 때) | 그 멤버 항목 |
//! | 전역 `connect`·`fs`·`db`(지역 선언이 가리지 않을 때) | 그 항목 |
//! | 지역 변수 `r` | 이름·타입(`r: Result`) |

use std::ops::Range;

use crate::api::Api;
use crate::infer::Analysis;
use crate::syntax::{self, node_text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hover {
    /// 낱말 범위.
    pub range: Range<usize>,
    /// 레퍼런스 항목 번호.
    pub entry: Option<usize>,
    /// 보일 이름(`r`, `db.select`).
    pub name: String,
    /// 추적한 타입(지역 변수·전역 값).
    pub ty: Option<String>,
    /// 레퍼런스에 없는 멤버의 시그니처·반환(JS 내장 멤버).
    pub builtin: bool,
}

pub fn hover(text: &str, offset: usize, api: &Api) -> Option<Hover> {
    let regions = syntax::regions(text);
    if syntax::region_at(&regions, offset).is_some() {
        return None;
    }
    let word = syntax::word_at(text, offset)?;
    let a = Analysis::new(text, api)?;
    let node = a.tree.root_node().descendant_for_byte_range(word.start, word.end)?;
    let name = node_text(node, text).to_string();
    match node.kind() {
        "property_identifier" => {
            let parent = node.parent().filter(|p| p.kind() == "member_expression")?;
            let obj = parent.child_by_field_name("object")?;
            let ty = a.type_of(obj)?;
            let m = a.member(&ty, &name)?;
            let shown = format!("{}.{}", ty.trim_start_matches(crate::infer::BUILTIN_PREFIX), name);
            Some(Hover { range: word, entry: m.entry, name: shown, ty: m.returns.clone(), builtin: m.entry.is_none() })
        }
        "identifier" | "shorthand_property_identifier" => {
            let scope = a.scopes.scope_at(word.start);
            if a.scopes.lookup(&name, scope).is_some() {
                let ty = a.name_type(&name, word.start, 0);
                return Some(Hover { range: word, entry: None, name, ty, builtin: false });
            }
            let g = api.global(&name)?;
            let ty = api.global_type(&name).or_else(|| g.returns.clone().filter(|_| g.call.is_none()));
            Some(Hover { range: word, entry: Some(g.entry), name, ty, builtin: false })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api() -> Api {
        Api::from_toml(include_str!("../tests/fixtures/api.toml")).unwrap()
    }

    fn at(src: &str) -> Option<(String, Option<String>, Option<String>)> {
        let o = src.find('‸').unwrap();
        let text = src.replace('‸', "");
        let api = api();
        hover(&text, o, &api).map(|h| (h.name, h.entry.map(|e| api.entries[e].name.clone()), h.ty))
    }

    #[test]
    fn hover_members_globals_locals() {
        assert_eq!(at("db.sel‸ect('x')"), Some(("Connection.select".into(), Some("db.select".into()), Some("Result".into()))));
        assert_eq!(at("const r = db.select('x')\nr.row‸Count"), Some(("Result.rowCount".into(), Some("r.rowCount · columns · truncated".into()), None)));
        assert_eq!(at("con‸nectProfile('a')"), Some(("connectProfile".into(), Some("connectProfile".into()), None)));
        assert_eq!(at("d‸b.close()"), Some(("db".into(), Some("db".into()), Some("Connection".into()))));
        assert_eq!(at("const r = db.select('x')\nr‸.show()"), Some(("r".into(), None, Some("Result".into()))));
        assert_eq!(at("// @allow write, d‸dl\n"), None, "예전 지시어는 레퍼런스 항목이 없다(린트가 폐지를 알린다)");
        assert_eq!(at("JSON.str‸ingify(1)").map(|h| h.0), Some("JSON.stringify".into()));
        assert_eq!(at("'db.se‸lect'"), None);
        assert_eq!(at("foo.ba‸r"), None);
    }
}
