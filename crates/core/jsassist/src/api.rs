//! 스크립트 API 자료: 앱의 API 표(TOML, 예: MDStudio `resources/plugins-ref/scref.toml`)을 읽어 완성·호버·린트가 쓰는 표로 만든다.
//!
//! 원천은 하나다. 항목 이름(`db.select`, `r.rowCount · columns`)과 시그니처에서 멤버를 읽고, 이름만으로 모자라는 것은
//! 항목의 메타 칸(`returns`·`also`·`complete`)과 파일 머리 `[complete.*]` 표가 채운다(칸의 뜻은 파일 머리 주석).

use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;

/// 레퍼런스 항목(완성·호버에 필요한 칸만).
#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub name: String,
    /// function | method | property | global | class | option | directive | topic
    pub kind: String,
    pub sig: String,
    pub ko: String,
    pub en: String,
    #[serde(default)]
    returns: Option<Returns>,
    #[serde(default)]
    also: Vec<String>,
    #[serde(default)]
    complete: Option<Vec<String>>,
}

impl Entry {
    pub fn summary(&self, en: bool) -> &str {
        if en { &self.en } else { &self.ko }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Returns {
    All(String),
    Each(BTreeMap<String, String>),
}

impl Returns {
    fn of(&self, member: &str) -> Option<String> {
        match self {
            Returns::All(t) => Some(t.clone()),
            Returns::Each(m) => m.get(member).cloned(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct Meta {
    #[serde(default)]
    receivers: BTreeMap<String, String>,
    #[serde(default)]
    globals: BTreeMap<String, String>,
    #[serde(default)]
    classes: BTreeMap<String, String>,
    #[serde(default)]
    elements: BTreeMap<String, String>,
    #[serde(default)]
    callbacks: BTreeMap<String, String>,
    #[serde(default)]
    strings: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    complete: Meta,
    entry: Vec<Entry>,
}

/// 부르는 멤버의 인자.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// 인자 없음(`close()`): 넣을 때 `()`까지 넣는다.
    NoArgs,
    /// 인자 있음: 넣을 때 괄호 안에 캐럿.
    Args,
}

/// 멤버 하나(전역 이름 또는 타입의 멤버).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// 타입 이름(`Connection`, `fs` …). 전역이면 `None`.
    pub owner: Option<String>,
    pub name: String,
    /// 부르는 것이면 `Some`(메서드·함수), 속성이면 `None`.
    pub call: Option<Call>,
    /// 반환(또는 속성) 타입.
    pub returns: Option<String>,
    /// 레퍼런스 항목 번호([`Api::entries`]).
    pub entry: usize,
    /// 목록에 보일 시그니처(항목 시그니처 또는 `complete` 글).
    pub sig: String,
}

/// 문자열 인자 완성 종류(`[complete.strings]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringSlot {
    Sql,
    Table,
    Profile,
    Target,
    Path,
    Column,
}

impl StringSlot {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "sql" => Self::Sql,
            "table" => Self::Table,
            "profile" => Self::Profile,
            "target" => Self::Target,
            "path" => Self::Path,
            "column" => Self::Column,
            _ => return None,
        })
    }
}

/// 읽은 API 표.
#[derive(Debug, Default)]
pub struct Api {
    pub entries: Vec<Entry>,
    pub members: Vec<Member>,
    by_owner: HashMap<String, Vec<usize>>,
    globals: Vec<usize>,
    global_types: BTreeMap<String, String>,
    classes: BTreeMap<String, String>,
    elements: BTreeMap<String, String>,
    callbacks: BTreeMap<String, String>,
    strings: HashMap<(String, usize), StringSlot>,
    /// 읽다가 만난 문제(모르는 접두어 등). 시험이 비어 있음을 확인한다.
    pub problems: Vec<String>,
}

/// 멤버를 내는 항목 종류.
const MEMBER_KINDS: [&str; 4] = ["function", "method", "property", "global"];

fn is_ident(s: &str) -> bool {
    let mut it = s.chars();
    it.next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$') && it.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// `complete` 글 하나 `[타입.]이름[(인자)][ → 반환]` → (타입, 이름, 호출, 반환).
type Spec = (Option<String>, String, Option<Call>, Option<String>);

fn parse_spec(spec: &str) -> Option<Spec> {
    let (head, ret) = match spec.split_once('→') {
        Some((h, r)) => (h.trim(), Some(r.trim().to_string()).filter(|r| !r.is_empty())),
        None => (spec.trim(), None),
    };
    let (path, call) = match head.find('(') {
        Some(i) => {
            let inner = head[i + 1..].trim_end_matches(')').trim();
            (&head[..i], Some(if inner.is_empty() { Call::NoArgs } else { Call::Args }))
        }
        None => (head, None),
    };
    let (owner, name) = match path.rsplit_once('.') {
        Some((o, n)) => (Some(o.to_string()), n.to_string()),
        None => (None, path.to_string()),
    };
    (is_ident(&name) && owner.as_deref().is_none_or(is_ident)).then_some((owner, name, call, ret))
}

/// 시그니처에서 멤버의 호출 꼴: `이름()` = 인자 없음, `이름(…` = 인자 있음, 없으면 속성.
fn call_in_sig(sig: &str, name: &str) -> Option<Call> {
    let mut from = 0;
    while let Some(i) = sig[from..].find(name) {
        let at = from + i;
        let before_ok = sig[..at].chars().next_back().is_none_or(|c| !(c.is_alphanumeric() || c == '_' || c == '$'));
        let rest = &sig[at + name.len()..];
        if before_ok && rest.starts_with('(') {
            return Some(if rest.starts_with("()") { Call::NoArgs } else { Call::Args });
        }
        from = at + name.len();
    }
    None
}

impl Api {
    /// API 표(TOML) 글을 읽는다.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        let file: File = toml_edit::de::from_str(text).map_err(|e| e.to_string())?;
        let mut api = Api {
            global_types: file.complete.globals,
            classes: file.complete.classes,
            elements: file.complete.elements,
            callbacks: file.complete.callbacks,
            ..Api::default()
        };
        for (key, slot) in &file.complete.strings {
            let (callee, arg) = match key.split_once('#') {
                Some((c, n)) => (c.to_string(), n.parse().unwrap_or(0)),
                None => (key.clone(), 0),
            };
            match StringSlot::parse(slot) {
                Some(s) => {
                    api.strings.insert((callee, arg), s);
                }
                None => api.problems.push(format!("[complete.strings] {key}: 모르는 종류 {slot}")),
            }
        }
        let receivers = file.complete.receivers;
        for (ix, e) in file.entry.iter().enumerate() {
            if e.kind == "directive" {
                continue;
            }
            if let Some(list) = &e.complete {
                for spec in list {
                    match parse_spec(spec) {
                        Some((owner, name, call, returns)) => api.push(Member { owner, name, call, returns, entry: ix, sig: spec.clone() }),
                        None => api.problems.push(format!("{}: complete 글을 읽지 못함: {spec}", e.name)),
                    }
                }
                continue;
            }
            if !MEMBER_KINDS.contains(&e.kind.as_str()) {
                continue;
            }
            let mut receiver: Option<String> = None;
            for part in e.name.split(" · ") {
                let part = part.trim();
                let (owner, name) = match part.split_once('.') {
                    Some((r, n)) => {
                        let Some(t) = receivers.get(r) else {
                            api.problems.push(format!("{}: 모르는 접두어 {r}([complete.receivers])", e.name));
                            break;
                        };
                        receiver = Some(t.clone());
                        (Some(t.clone()), n.to_string())
                    }
                    None => (receiver.clone(), part.to_string()),
                };
                if !is_ident(&name) {
                    api.problems.push(format!("{}: 멤버 이름으로 읽지 못함: {part}", e.name));
                    continue;
                }
                let call = call_in_sig(&e.sig, &name);
                let returns = e.returns.as_ref().and_then(|r| r.of(&name));
                let owners: Vec<Option<String>> = std::iter::once(owner).chain(e.also.iter().map(|a| Some(a.clone()))).collect();
                for owner in owners {
                    api.push(Member { owner, name: name.clone(), call, returns: returns.clone(), entry: ix, sig: e.sig.clone() });
                }
            }
        }
        // 전역 타입 표의 이름(`fs`, `console` …)이 전역 멤버로 없으면 더한다: 항목은 그 이름으로 시작하는 첫 항목
        for (name, ty) in api.global_types.clone() {
            if api.global(&name).is_some() {
                continue;
            }
            let dotted = format!("{name}.");
            let prefix_of = |e: &Entry| {
                receivers.iter().find(|(_, t)| **t == ty).is_some_and(|(r, _)| e.name.starts_with(&format!("{r}.")))
            };
            if let Some(ix) = file.entry.iter().position(|e| e.name == name || e.name.starts_with(&dotted) || prefix_of(e)) {
                let sig = file.entry[ix].sig.clone();
                api.push(Member { owner: None, name, call: None, returns: Some(ty), entry: ix, sig });
            } else {
                api.problems.push(format!("[complete.globals] {name}: 레퍼런스 항목이 없음"));
            }
        }
        api.entries = file.entry;
        Ok(api)
    }

    fn push(&mut self, m: Member) {
        let ix = self.members.len();
        match &m.owner {
            Some(o) => self.by_owner.entry(o.clone()).or_default().push(ix),
            None => self.globals.push(ix),
        }
        self.members.push(m);
    }

    /// 전역 이름들(레퍼런스에 있는 것).
    pub fn globals(&self) -> impl Iterator<Item = &Member> {
        self.globals.iter().map(|&i| &self.members[i])
    }

    pub fn global(&self, name: &str) -> Option<&Member> {
        self.globals().find(|m| m.name == name)
    }

    /// 전역 이름의 타입(`db` → Connection). 표에 없고 반환 타입이 있는 전역 속성이면 그것.
    pub fn global_type(&self, name: &str) -> Option<String> {
        self.global_types.get(name).cloned().or_else(|| self.global(name).filter(|m| m.call.is_none()).and_then(|m| m.returns.clone()))
    }

    /// 타입의 멤버들(레퍼런스에 적은 것만). 배열 타입(`X[]`)은 비어 있다(JS 내장 배열 멤버는 [`crate::builtins`]).
    pub fn members_of(&self, ty: &str) -> impl Iterator<Item = &Member> {
        self.by_owner.get(ty).into_iter().flatten().map(|&i| &self.members[i])
    }

    pub fn member(&self, ty: &str, name: &str) -> Option<&Member> {
        self.members_of(ty).find(|m| m.name == name)
    }

    /// 레퍼런스에 멤버가 적힌 타입인가(모르는 멤버 린트는 이런 타입에서만).
    pub fn is_host_type(&self, ty: &str) -> bool {
        self.by_owner.contains_key(ty)
    }

    /// `new 이름(…)`의 타입.
    pub fn class_type(&self, name: &str) -> Option<String> {
        self.classes.get(name).cloned()
    }

    /// for…of 원소 타입: `X[]` → X, 표(`Result` → Row).
    pub fn element_of(&self, ty: &str) -> Option<String> {
        ty.strip_suffix("[]").map(str::to_string).or_else(|| self.elements.get(ty).cloned())
    }

    /// 콜백 첫 인자 타입(`Connection.transaction` → Connection).
    pub fn callback_param(&self, ty: &str, method: &str) -> Option<String> {
        self.callbacks.get(&format!("{ty}.{method}")).cloned()
    }

    /// 문자열 인자 완성 종류. `callee` = 전역 함수 이름 또는 `타입.메서드`.
    pub fn string_slot(&self, callee: &str, arg: usize) -> Option<StringSlot> {
        self.strings.get(&(callee.to_string(), arg)).copied()
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_and_sig_parsing() {
        assert_eq!(parse_spec("Cursor.next() → Row"), Some((Some("Cursor".into()), "next".into(), Some(Call::NoArgs), Some("Row".into()))));
        assert_eq!(parse_spec("path.join(...parts)"), Some((Some("path".into()), "join".into(), Some(Call::Args), None)));
        assert_eq!(parse_spec("Table.columns → Column[]"), Some((Some("Table".into()), "columns".into(), None, Some("Column[]".into()))));
        assert_eq!(parse_spec("env"), Some((None, "env".into(), None, None)));
        assert_eq!(parse_spec("a b"), None);
        assert_eq!(call_in_sig("Connection.select(sql, params?) → Result", "select"), Some(Call::Args));
        assert_eq!(call_in_sig("Connection.begin() · commit() · rollback()", "commit"), Some(Call::NoArgs));
        assert_eq!(call_in_sig("Connection.selectOne(sql)", "select"), None);
        assert_eq!(call_in_sig("Result.rowCount: number", "rowCount"), None);
    }
}
