//! 자동 완성의 나머지 자리(`md_studio_editing::complete`가 다루지 않는 것). 원본 `TMdSourceCompletion.Proposal`·`ProposeWiki`·
//! `LoadSnippets`와 `LumiMD.BlockRef`(`MdLineBlockId`·`MdListBlocks`의 아이디 부분).
//!
//! - `[[#^` 뒤: 이 문서의 블록 아이디(줄 끝 `^아이디`, 영숫자·`-`, 앞은 공백이거나 줄 첫머리). 설명 = 블록 첫 줄 앞부분
//!   (아이디가 줄 홀로 있으면 위로 빈 줄을 건너 처음 만나는 글 줄). 앞맺음·울타리 안은 세지 않는다. 가운데 일치로 거른다.
//! - `:` 뒤: 이모지·기호(원본 `SCSymbolMatch` — 앞 글자가 영숫자·`/`·`:`면 내지 않음: `http://`·`키:값`). 단축코드가 아니라 글자 자체를 넣는다.
//!   최근 쓴 것 다섯까지 먼저.
//! - 직접 부를 때(Ctrl+Space) 보통 자리: 마크다운 문법 조각(h1~h6·ul·ol·todo·quote·hr·bold·italic·strike·code·link·image·
//!   footnote·codeblock·table, 이름은 영문 — 손이 먼저 안다) 다음 언어별 코드 블록(울타리째, 캐럿은 가운데 빈 줄).
//!   원본처럼 **목록에서 고를 때만** 들어간다(공백·Enter 로 펼치지 않음 — 편집기 완성이 원래 그렇다).

use md_studio_document::scan::{fence_lines, front_matter_end, split_lines};

/// 후보 하나. `caret`은 넣은 글 안의 캐럿 자리(바이트, 없으면 끝).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub insert: String,
    pub caret: Option<usize>,
    pub kind: Kind,
    /// 설명(블록 첫 줄·기호 이름) 또는 문구 키 꼬리(`Syntax`).
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Block,
    Symbol,
    /// 문법 조각(`detail`은 문구 키 꼬리: `h1`·`bold` …).
    Syntax,
    /// 언어별 코드 블록(`detail`은 언어 이름).
    CodeBlock,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completions {
    pub replace: std::ops::Range<usize>,
    pub items: Vec<Item>,
}

const BLOCK_DESC_MAX: usize = 40;
/// 기호 후보 상한(목록이 너무 길면 거르는 값이 커진다).
const SYMBOL_MAX: usize = 200;
const RECENT_TOP: usize = 5;

fn id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-'
}

/// 줄 끝의 블록 아이디(`^` 뗀 것).
pub fn line_block_id(line: &str) -> Option<&str> {
    let t = line.trim_end();
    let at = t.rfind('^')?;
    let id = &t[at + 1..];
    if id.is_empty() || !id.chars().all(id_char) {
        return None;
    }
    let before = &t[..at];
    (before.is_empty() || before.ends_with([' ', '\t'])).then_some(id)
}

/// 문서의 블록 아이디와 설명(나온 차례).
pub fn list_block_ids(text: &str) -> Vec<(String, String)> {
    let lines = split_lines(text);
    let fence = fence_lines(text);
    let from = front_matter_end(&lines);
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if i < from || fence.get(i).copied().unwrap_or(false) {
            continue;
        }
        let Some(id) = line_block_id(l) else { continue };
        let own = l.trim_end();
        let own = own[..own.len() - id.len() - 1].trim();
        let desc = if own.is_empty() {
            // 홀로 선 아이디: 위 블록(빈 줄 건너)의 첫 줄
            let mut j = i;
            while j > from && lines[j - 1].trim().is_empty() {
                j -= 1;
            }
            while j > from && !lines[j - 1].trim().is_empty() {
                j -= 1;
            }
            lines.get(j).filter(|_| j < i).map_or("", |x| x.trim()).to_string()
        } else {
            own.to_string()
        };
        let desc = if desc.chars().count() > BLOCK_DESC_MAX { format!("{}…", desc.chars().take(BLOCK_DESC_MAX).collect::<String>()) } else { desc };
        out.push((id.to_string(), desc));
    }
    out
}

/// 문법 조각 (이름, 넣을 글, 캐럿 바이트).
pub fn syntax_snippets() -> Vec<(&'static str, String, Option<usize>)> {
    let mut v: Vec<(&'static str, String, Option<usize>)> = Vec::new();
    for (n, name) in ["h1", "h2", "h3", "h4", "h5", "h6"].iter().enumerate() {
        v.push((name, format!("{} ", "#".repeat(n + 1)), None));
    }
    v.extend([
        ("ul", "- ".to_string(), None),
        ("ol", "1. ".to_string(), None),
        ("todo", "- [ ] ".to_string(), None),
        ("quote", "> ".to_string(), None),
        ("hr", "---".to_string(), None),
        ("bold", "****".to_string(), Some(2)),
        ("italic", "**".to_string(), Some(1)),
        ("strike", "~~~~".to_string(), Some(2)),
        ("code", "``".to_string(), Some(1)),
        ("link", "[]()".to_string(), Some(1)),
        ("image", "![]()".to_string(), Some(2)),
        ("footnote", "[^1]".to_string(), None),
        ("codeblock", "```text\n\n```".to_string(), Some(8)),
        ("table", "| 제목 | 제목 |\n| --- | --- |\n|  |  |".to_string(), None),
    ]);
    v
}

/// 캐럿 줄 조각만 보고 낸 답([`complete_in_line`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineAnswer {
    /// 줄만으로 끝났다(후보 또는 「자리가 아님」).
    Done(Option<Completions>),
    /// 문서 전체가 있어야 답한다(`[[#^` 블록 아이디 · 직접 부른 보통 자리의 울타리 판정) — [`complete`] 를 부른다.
    NeedsDocument,
}

/// 줄 안 마지막 `[[` 자리가 무엇인가.
enum Wiki<'a> {
    /// `[[#^` — (줄 안 `[[` 자리, `#^` 뒤에 친 글).
    Block(usize, &'a str),
    /// 닫히지 않은 `[[` 인데 블록 아이디 자리는 아니다(이 모듈은 내지 않는다).
    Other,
    /// `[[` 가 없거나 이미 닫혔다.
    None,
}

fn wiki_spot(before: &str) -> Wiki<'_> {
    let Some(w) = before.rfind("[[") else { return Wiki::None };
    let typed = &before[w + 2..];
    if typed.contains("]]") {
        return Wiki::None;
    }
    match typed.strip_prefix("#^") {
        Some(rest) => Wiki::Block(w, rest),
        None => Wiki::Other,
    }
}

/// 캐럿 줄 조각(`before` = 줄 머리부터 캐럿까지, `line_start` = 그 줄 머리의 문서 바이트)만으로 답한다.
///
/// 기호(`:`) 완성은 줄만 본다 — 글자마다 불리는 길이라 문서 전체를 넘기지 않게 나눴다(docs/94 속도 5: 예전에는 캐럿 줄에 `:` 가
/// 있으면 타자마다 글 전체를 복사했다). 블록 아이디·직접 부른 보통 자리는 [`LineAnswer::NeedsDocument`].
pub fn complete_in_line(before: &str, line_start: usize, invoked: bool, recent: &[String]) -> LineAnswer {
    let offset = line_start + before.len();
    match wiki_spot(before) {
        Wiki::Block(..) => return LineAnswer::NeedsDocument,
        Wiki::Other => return LineAnswer::Done(None),
        Wiki::None => {}
    }
    // : 기호
    if let Some(c) = before.rfind(':') {
        let word = &before[c + 1..];
        let prev = before[..c].chars().last().unwrap_or(' ');
        if !word.contains(char::is_whitespace) && !(prev.is_ascii_alphanumeric() || prev == '/' || prev == ':') && (invoked || !word.is_empty()) {
            let hits = md_studio_insert::symbols::matching(word, None);
            let mut items: Vec<Item> = Vec::new();
            for r in recent {
                if items.len() >= RECENT_TOP {
                    break;
                }
                if let Some(s) = hits.iter().find(|s| &s.text == r) {
                    items.push(Item { label: s.text.clone(), insert: s.text.clone(), caret: None, kind: Kind::Symbol, detail: s.name.clone() });
                }
            }
            for s in hits {
                if items.len() >= SYMBOL_MAX {
                    break;
                }
                if items.iter().any(|i| i.insert == s.text) {
                    continue;
                }
                items.push(Item { label: s.text.clone(), insert: s.text.clone(), caret: None, kind: Kind::Symbol, detail: s.name.clone() });
            }
            if !items.is_empty() {
                return LineAnswer::Done(Some(Completions { replace: line_start + c..offset, items }));
            }
        }
    }
    if invoked { LineAnswer::NeedsDocument } else { LineAnswer::Done(None) }
}

/// 후보를 낸다. 해당 자리가 아니면 `None`. `recent`는 최근 쓴 기호(앞이 최신).
///
/// 글자마다 부르는 쪽은 먼저 [`complete_in_line`] 을 불러 문서 전체가 필요할 때만 이것을 부른다(결과는 같다).
pub fn complete(text: &str, offset: usize, invoked: bool, recent: &[String]) -> Option<Completions> {
    let offset = offset.min(text.len());
    let line_start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let before = &text[line_start..offset];
    if let LineAnswer::Done(c) = complete_in_line(before, line_start, invoked, recent) {
        return c;
    }
    // [[#^ 블록 아이디
    if let Wiki::Block(w, rest) = wiki_spot(before) {
        let q = rest.trim().to_lowercase();
        let items = list_block_ids(text)
            .into_iter()
            .filter(|(id, _)| q.is_empty() || id.to_lowercase().contains(&q))
            .map(|(id, desc)| Item { label: format!("#^{id}"), insert: format!("#^{id}"), caret: None, kind: Kind::Block, detail: desc })
            .collect();
        return Some(Completions { replace: line_start + w + 2..offset, items });
    }
    if !invoked {
        return None;
    }
    // 보통 자리: 친 낱말(영문·숫자)로 문법·코드 블록
    let word_start = before.rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).map_or(0, |i| i + 1);
    let typed = before[word_start..].to_lowercase();
    let fence = fence_lines(text);
    let row = text[..offset].matches('\n').count();
    if fence.get(row).copied().unwrap_or(false) {
        return None;
    }
    let mut items: Vec<Item> = syntax_snippets()
        .into_iter()
        .filter(|(n, _, _)| n.starts_with(&typed))
        .map(|(n, body, caret)| Item { label: n.to_string(), insert: body, caret, kind: Kind::Syntax, detail: n.to_string() })
        .collect();
    let langs = md_studio_editing::complete::FENCE_SPECIAL.iter().chain(md_studio_editing::complete::FENCE_LANGUAGES.iter());
    for lang in langs {
        if lang.starts_with(&typed) {
            let insert = format!("```{lang}\n\n```");
            items.push(Item { label: lang.to_string(), caret: Some(lang.len() + 4), insert, kind: Kind::CodeBlock, detail: lang.to_string() });
        }
    }
    Some(Completions { replace: line_start + word_start..offset, items })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_ids() {
        assert_eq!(line_block_id("문단 끝 ^abc-1"), Some("abc-1"));
        assert_eq!(line_block_id("^solo"), Some("solo"));
        assert_eq!(line_block_id("x^no"), None);
        assert_eq!(line_block_id("a ^한글"), None);
        let t = "---\nk: ^front\n---\n문단 하나 ^p1\n\n| a |\n|---|\n^tbl\n```\n코드 ^no\n```\n";
        assert_eq!(list_block_ids(t), vec![("p1".into(), "문단 하나".into()), ("tbl".into(), "| a |".into())]);
        let c = complete(&format!("{t}[[#^t"), t.len() + 5, false, &[]).unwrap();
        assert_eq!(c.items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), vec!["#^tbl"]);
        assert_eq!(c.replace, t.len() + 2..t.len() + 5);
    }

    #[test]
    fn symbols_after_colon_only() {
        assert!(complete("http://", 7, false, &[]).is_none_or(|c| c.items.iter().all(|i| i.kind != Kind::Symbol)));
        let c = complete("웃음 :", 8, true, &[]).unwrap();
        assert!(c.items.iter().all(|i| i.kind == Kind::Symbol) && !c.items.is_empty());
    }

    /// 줄 조각만으로 답하는 길(글자마다 불린다)은 문서 전체를 넘긴 것과 같은 답을 내고, 문서가 필요한 자리만 넘긴다.
    #[test]
    fn line_only_path_matches_whole_document() {
        let doc = "# 제목\n\n문단 ^p1\n\n```\n코드\n```\n";
        let cases: [(&str, bool); 9] =
            [("웃음 :", true), ("웃음 :sm", false), ("http://", false), ("키:값", false), ("시각 12:3", false), ("[[문서", false), ("[[#제목", false), ("보통 글", false), ("끝 :", false)];
        for (line, invoked) in cases {
            let text = format!("{doc}{line}");
            let whole = complete(&text, text.len(), invoked, &[]);
            match complete_in_line(line, doc.len(), invoked, &[]) {
                LineAnswer::Done(c) => assert_eq!(c, whole, "{line:?}"),
                LineAnswer::NeedsDocument => panic!("줄만으로 끝나야 한다: {line:?}"),
            }
        }
        // 한글이 낀 줄에서도 바꿀 범위는 문서 바이트 기준이다
        let LineAnswer::Done(Some(c)) = complete_in_line("웃음 :sm", doc.len(), false, &[]) else { panic!("기호 후보가 있어야 한다") };
        assert_eq!(c.replace, doc.len() + "웃음 ".len()..doc.len() + "웃음 :sm".len());
        // 문서 전체가 필요한 자리: 블록 아이디, 직접 부른 보통 자리(울타리 안인지 본다)
        assert_eq!(complete_in_line("[[#^p", doc.len(), false, &[]), LineAnswer::NeedsDocument);
        assert_eq!(complete_in_line("bo", doc.len(), true, &[]), LineAnswer::NeedsDocument);
        assert_eq!(complete_in_line("bo", doc.len(), false, &[]), LineAnswer::Done(None));
    }

    #[test]
    fn syntax_when_invoked() {
        assert!(complete("bo", 2, false, &[]).is_none());
        let c = complete("bo", 2, true, &[]).unwrap();
        assert_eq!(c.items[0].label, "bold");
        assert_eq!(c.items[0].caret, Some(2));
        let c = complete("py", 2, true, &[]).unwrap();
        assert_eq!(c.items.iter().find(|i| i.kind == Kind::CodeBlock).unwrap().insert, "```python\n\n```");
    }
}
