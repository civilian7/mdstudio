//! 넣을 만한 문자(이모지·기호)의 사전과 찾기·최근 목록. 원본 COMPONENT `TextEditor.SCSymbols`(자료 `Symbols.json` 그대로).
//!
//! - 목록은 자료 파일(`data/symbols.json`, 원본 사본)이다 — 코드에 박지 않는다. 실행 파일에 넣어 둔다(파일을 못 찾는 일이 없게).
//! - 찾기: 공백으로 나눈 낱말 **전부**가 이름·찾을 말·글자를 이은 글 어딘가에 있어야 한다(순서 무관, 소문자).
//! - 최근 목록은 **글자만** 담는다(최대 40, 가장 최근이 앞). 저장은 앱이 한다(이 모듈은 설정 저장소를 모른다).

use std::sync::LazyLock;

use serde::Deserialize;

/// 최근 목록 길이.
pub const RECENT_MAX: usize = 40;

/// 문자 하나.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Symbol {
    pub text: String,
    pub name: String,
    #[serde(default)]
    pub keys: String,
    /// 갈래 번호([`groups`]의 자리).
    #[serde(skip)]
    pub group: usize,
}

#[derive(Deserialize)]
struct Group {
    name: String,
    items: Vec<Symbol>,
}

#[derive(Deserialize)]
struct Data {
    groups: Vec<Group>,
}

struct Dict {
    groups: Vec<String>,
    items: Vec<Symbol>,
}

static DICT: LazyLock<Dict> = LazyLock::new(|| {
    let text = include_str!("../data/symbols.json");
    let data: Data = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or(Data { groups: Vec::new() });
    let mut groups = Vec::new();
    let mut items = Vec::new();
    for (gi, g) in data.groups.into_iter().enumerate() {
        groups.push(g.name);
        items.extend(g.items.into_iter().map(|mut s| {
            s.group = gi;
            s
        }));
    }
    Dict { groups, items }
});

/// 갈래 이름(한국어, 자료 그대로). 순서가 갈래 번호다.
pub fn groups() -> &'static [String] {
    &DICT.groups
}

/// 전부.
pub fn all() -> &'static [Symbol] {
    &DICT.items
}

/// 찾을 말과 갈래(없으면 모든 갈래)로 거른다.
pub fn matching(filter: &str, group: Option<usize>) -> Vec<&'static Symbol> {
    let words: Vec<String> = filter.trim().to_lowercase().split_whitespace().map(str::to_string).collect();
    DICT.items
        .iter()
        .filter(|s| group.is_none_or(|g| s.group == g))
        .filter(|s| {
            let hay = format!("{} {} {}", s.name.to_lowercase(), s.keys, s.text);
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

/// 글자로 찾는다.
pub fn find(text: &str) -> Option<&'static Symbol> {
    DICT.items.iter().find(|s| s.text == text)
}

/// 방금 쓴 글자를 최근 목록 맨 앞으로(목록에 없는 글자는 무시, 길이 [`RECENT_MAX`]).
pub fn touch(recent: &mut Vec<String>, text: &str) {
    if find(text).is_none() {
        return;
    }
    recent.retain(|t| t != text);
    recent.insert(0, text.to_string());
    recent.truncate(RECENT_MAX);
}

/// 최근 목록의 항목들(사전에서 사라진 글자는 건너뛴다).
pub fn recent_items(recent: &[String]) -> Vec<&'static Symbol> {
    recent.iter().filter_map(|t| find(t)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionary_loads_and_filters() {
        assert!(groups().len() >= 10, "{:?}", groups());
        assert!(all().len() > 500);
        let hits = matching("check", None);
        assert!(hits.iter().any(|s| s.text == "✅"));
        // 낱말 순서 무관
        assert_eq!(matching("빨강 하트", None).len(), matching("하트 빨강", None).len());
        assert!(matching("", Some(0)).iter().all(|s| s.group == 0));
        assert!(matching("없는말xyz", None).is_empty());
    }

    #[test]
    fn recent_moves_to_front() {
        let mut r = vec![];
        touch(&mut r, "✅");
        touch(&mut r, "◎");
        touch(&mut r, "✅");
        touch(&mut r, "목록에없음");
        assert_eq!(r, vec!["✅".to_string(), "◎".to_string()]);
        assert_eq!(recent_items(&r).len(), 2);
    }
}
