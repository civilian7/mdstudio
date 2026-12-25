//! JS 내장(엔진이 주는 것) 이름: 키워드·전역 객체·자주 쓰는 정적·인스턴스 멤버. 스크립트 API(레퍼런스)와 달리 설명은
//! 없고 이름만 낸다(docs/27 9.3: ES2025 탐침을 통과한 quickjs-ng 기준, `Intl`은 넣지 않는다).

use crate::api::Call;

/// 키워드(문장 자리 완성).
pub const KEYWORDS: &[&str] = &[
    "const", "let", "var", "function", "return", "if", "else", "for", "of", "in", "while", "do", "break", "continue", "switch",
    "case", "default", "try", "catch", "finally", "throw", "new", "typeof", "instanceof", "delete", "void", "class", "extends",
    "import", "export", "from", "true", "false", "null", "undefined", "this",
];

/// 내장 전역(값·함수·생성자).
pub const GLOBALS: &[(&str, Option<Call>)] = &[
    ("Array", None),
    ("Object", None),
    ("JSON", None),
    ("Math", None),
    ("Number", None),
    ("String", None),
    ("Boolean", None),
    ("Date", None),
    ("Map", None),
    ("Set", None),
    ("RegExp", None),
    ("Error", None),
    ("TypeError", None),
    ("RangeError", None),
    ("Symbol", None),
    ("BigInt", Some(Call::Args)),
    ("Promise", None),
    ("parseInt", Some(Call::Args)),
    ("parseFloat", Some(Call::Args)),
    ("isNaN", Some(Call::Args)),
    ("isFinite", Some(Call::Args)),
    ("encodeURIComponent", Some(Call::Args)),
    ("decodeURIComponent", Some(Call::Args)),
    ("NaN", None),
    ("Infinity", None),
    ("globalThis", None),
];

/// 내장 객체의 정적 멤버: (객체, 멤버, 호출, 반환).
pub const STATICS: &[(&str, &str, Option<Call>, Option<&str>)] = &[
    ("JSON", "parse", Some(Call::Args), None),
    ("JSON", "stringify", Some(Call::Args), Some("string")),
    ("Math", "abs", Some(Call::Args), None),
    ("Math", "ceil", Some(Call::Args), None),
    ("Math", "floor", Some(Call::Args), None),
    ("Math", "round", Some(Call::Args), None),
    ("Math", "trunc", Some(Call::Args), None),
    ("Math", "max", Some(Call::Args), None),
    ("Math", "min", Some(Call::Args), None),
    ("Math", "pow", Some(Call::Args), None),
    ("Math", "sqrt", Some(Call::Args), None),
    ("Math", "sign", Some(Call::Args), None),
    ("Math", "log", Some(Call::Args), None),
    ("Math", "random", Some(Call::NoArgs), None),
    ("Math", "PI", None, None),
    ("Object", "keys", Some(Call::Args), Some("string[]")),
    ("Object", "values", Some(Call::Args), None),
    ("Object", "entries", Some(Call::Args), None),
    ("Object", "assign", Some(Call::Args), None),
    ("Object", "freeze", Some(Call::Args), None),
    ("Object", "fromEntries", Some(Call::Args), None),
    ("Array", "isArray", Some(Call::Args), None),
    ("Array", "from", Some(Call::Args), None),
    ("Array", "of", Some(Call::Args), None),
    ("Number", "isInteger", Some(Call::Args), None),
    ("Number", "isFinite", Some(Call::Args), None),
    ("Number", "parseFloat", Some(Call::Args), None),
    ("Number", "parseInt", Some(Call::Args), None),
    ("Number", "MAX_SAFE_INTEGER", None, None),
    ("String", "fromCharCode", Some(Call::Args), Some("string")),
    ("Date", "now", Some(Call::NoArgs), None),
    ("Date", "parse", Some(Call::Args), None),
];

/// 배열 인스턴스 멤버: (멤버, 호출, 반환 꼴). 반환 꼴 `same` = 같은 배열 타입, `elem` = 원소 타입.
pub const ARRAY: &[(&str, Option<Call>, Option<&str>)] = &[
    ("length", None, None),
    ("map", Some(Call::Args), None),
    ("filter", Some(Call::Args), Some("same")),
    ("forEach", Some(Call::Args), None),
    ("reduce", Some(Call::Args), None),
    ("find", Some(Call::Args), Some("elem")),
    ("findIndex", Some(Call::Args), None),
    ("some", Some(Call::Args), None),
    ("every", Some(Call::Args), None),
    ("includes", Some(Call::Args), None),
    ("indexOf", Some(Call::Args), None),
    ("join", Some(Call::Args), Some("string")),
    ("push", Some(Call::Args), None),
    ("pop", Some(Call::NoArgs), Some("elem")),
    ("shift", Some(Call::NoArgs), Some("elem")),
    ("slice", Some(Call::Args), Some("same")),
    ("splice", Some(Call::Args), Some("same")),
    ("sort", Some(Call::Args), Some("same")),
    ("reverse", Some(Call::NoArgs), Some("same")),
    ("concat", Some(Call::Args), Some("same")),
    ("flat", Some(Call::Args), None),
    ("flatMap", Some(Call::Args), None),
    ("at", Some(Call::Args), Some("elem")),
    ("keys", Some(Call::NoArgs), None),
    ("values", Some(Call::NoArgs), None),
    ("entries", Some(Call::NoArgs), None),
];

/// 배열 메서드 중 콜백 첫 인자가 원소인 것.
pub const ARRAY_CALLBACKS: &[&str] = &["map", "filter", "forEach", "reduce", "find", "findIndex", "some", "every", "flatMap", "sort"];

/// 문자열 인스턴스 멤버.
pub const STRING: &[(&str, Option<Call>, Option<&str>)] = &[
    ("length", None, None),
    ("trim", Some(Call::NoArgs), Some("string")),
    ("trimStart", Some(Call::NoArgs), Some("string")),
    ("trimEnd", Some(Call::NoArgs), Some("string")),
    ("split", Some(Call::Args), Some("string[]")),
    ("replace", Some(Call::Args), Some("string")),
    ("replaceAll", Some(Call::Args), Some("string")),
    ("includes", Some(Call::Args), None),
    ("startsWith", Some(Call::Args), None),
    ("endsWith", Some(Call::Args), None),
    ("toUpperCase", Some(Call::NoArgs), Some("string")),
    ("toLowerCase", Some(Call::NoArgs), Some("string")),
    ("padStart", Some(Call::Args), Some("string")),
    ("padEnd", Some(Call::Args), Some("string")),
    ("slice", Some(Call::Args), Some("string")),
    ("substring", Some(Call::Args), Some("string")),
    ("indexOf", Some(Call::Args), None),
    ("repeat", Some(Call::Args), Some("string")),
    ("at", Some(Call::Args), Some("string")),
];

/// 모든 객체가 가진 멤버(모르는 멤버 린트에서 빼는 것).
pub const OBJECT_MEMBERS: &[&str] = &["toString", "valueOf", "toJSON", "constructor", "hasOwnProperty", "toLocaleString"];

/// 내장 정적 멤버(객체 이름으로).
pub fn statics(object: &str) -> impl Iterator<Item = (&'static str, Option<Call>, Option<&'static str>)> + '_ {
    STATICS.iter().filter(move |(o, ..)| *o == object).map(|(_, m, c, r)| (*m, *c, *r))
}

pub fn is_builtin_global(name: &str) -> bool {
    GLOBALS.iter().any(|(g, _)| *g == name) || KEYWORDS.contains(&name)
}
