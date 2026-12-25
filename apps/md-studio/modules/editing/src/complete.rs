//! 소스 자동 완성의 후보(일부). 원본 `TMdSourceCompletion.Proposal`·`ProposeWiki`.
//!
//! 옮긴 자리:
//! - 울타리 여는 줄(` ``` ` 뒤): 이 앱이 따로 다루는 이름(다이어그램·괘선 표·박스 트리)을 먼저, 그다음 언어 이름.
//!   원본처럼 거르기는 여기서 한다(앞글자 일치), 후보에 ` ``` `는 붙이지 않는다.
//! - 위키링크 `[[#`: 이 문서의 제목(가운데 일치). 원본도 다른 문서 이름은 걷었다(2026-10-10).
//!
//! 옮기지 않은 자리: `[[#^` 블록 아이디(`LumiMD.BlockRef`), `:` 기호·이모지(`TextEditor.SCSymbols`), 마크다운 문법·조각글
//! 목록(앱 `src/editing/complete.rs`).

use std::ops::Range;

use md_studio_document::scan::headings;

/// 후보 설명 종류(앱이 문구로 바꾼다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Detail {
    /// 이 앱이 따로 다루는 울타리 이름(원본 `MdFenceSpecialKinds`) — 문구 키 꼬리.
    Special(&'static str),
    /// 구문 강조 언어.
    Language,
    /// 이름은 알려 주지만 이 빌드에 문법이 없어 칠하지 않는 언어(13차, [`FENCE_PLAIN`]) — 목록에 「강조 없음」으로 보인다.
    PlainLanguage,
    /// 제목(단계, 1부터의 줄).
    Heading { level: usize, line: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub insert: String,
    pub detail: Detail,
}

/// 바꿀 범위와 후보들.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Completions {
    pub replace: Range<usize>,
    pub items: Vec<Item>,
}

/// 이 앱이 따로 다루는 울타리 이름(알려 줄 값어치가 큰 차례).
pub const FENCE_SPECIAL: [&str; 6] = ["mermaid", "dot", "graphviz", "boxtable", "boxtable-image", "boxtree"];

/// 흔한 언어 이름(원본은 강조 정의 파일에서 읽었다).
pub const FENCE_LANGUAGES: [&str; 26] = [
    "bash", "c", "cpp", "csharp", "css", "diff", "go", "html", "java", "javascript", "json", "kotlin", "lua", "markdown", "php", "powershell",
    "python", "ruby", "rust", "sql", "text", "toml", "typescript", "xml", "yaml", "zig",
];

/// 후보를 낸다. 해당 자리가 아니면 `None`. `invoked`는 사용자가 직접 부른 것(Ctrl+Space)이다 —
/// 울타리 뒤에 아직 아무것도 치지 않았으면 직접 부를 때만 낸다(` ``` ` + Enter 로 빈 울타리를 만들려는 사람에게
/// 첫 후보 `mermaid`가 들어가지 않게).
/// [`FENCE_LANGUAGES`] 중 칠하지 않는 것(13차): `text`(일부러 글만) + 이 빌드에 tree-sitter 문법이 없는 것.
/// cpp·csharp·kotlin·php·ruby 는 포크에 문법이 있으나 켜지 않았다(실행 파일 +3.3·+5.2·+5.6·+1.0·+2.0 MB — PORTING.md 13차 절),
/// powershell 은 포크에 문법이 없다. 앱 시험이 포크 레지스트리(정적으로 켠 문법)와 이 표가 맞는지 본다.
pub const FENCE_PLAIN: [&str; 7] = ["cpp", "csharp", "kotlin", "php", "powershell", "ruby", "text"];

pub fn complete(text: &str, offset: usize, invoked: bool) -> Option<Completions> {
    let offset = offset.min(text.len());
    let line_start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let before = &text[line_start..offset];
    let lead = before.trim_start();
    if lead.starts_with("```") {
        let ticks = lead.chars().take_while(|&c| c == '`').count();
        let info_at = offset - (lead.len() - ticks);
        let typed = text[info_at..offset].trim().to_lowercase();
        if typed.is_empty() && !invoked {
            return None;
        }
        let start = offset - text[info_at..offset].trim_start().len();
        let mut items: Vec<Item> = FENCE_SPECIAL
            .iter()
            .filter(|n| n.starts_with(&typed))
            .map(|n| Item { label: n.to_string(), insert: n.to_string(), detail: Detail::Special(n) })
            .collect();
        items.extend(
            FENCE_LANGUAGES
                .iter()
                .filter(|n| n.starts_with(&typed) && !FENCE_SPECIAL.contains(n))
                .map(|n| Item {
                    label: n.to_string(),
                    insert: n.to_string(),
                    detail: if FENCE_PLAIN.contains(n) { Detail::PlainLanguage } else { Detail::Language },
                }),
        );
        return Some(Completions { replace: start..offset, items });
    }
    let wiki = before.rfind("[[")?;
    let after = &before[wiki + 2..];
    if after.contains("]]") || after.contains('|') {
        return None;
    }
    let hash = after.find('#')?;
    if !after[..hash].trim().is_empty() || after[hash + 1..].trim_start().starts_with('^') {
        return None;
    }
    let typed = after[hash + 1..].trim().to_lowercase();
    let items = headings(text)
        .into_iter()
        .filter(|h| typed.is_empty() || h.title.to_lowercase().contains(&typed))
        .map(|h| Item { label: format!("#{}", h.title), insert: format!("#{}", h.title), detail: Detail::Heading { level: h.level, line: h.line + 1 } })
        .collect();
    Some(Completions { replace: line_start + wiki + 2..offset, items })
}

/// 글자 입력이 완성을 다시 물을 때인가. 편집기 목록은 스스로 거르지 않으므로 글자마다 묻는다(공백·줄바꿈 제외);
/// 자리가 아니면 [`complete`]가 `None`을 내 목록이 닫힌다.
pub fn is_trigger(new_text: &str) -> bool {
    !new_text.is_empty() && new_text.chars().count() <= 4 && !new_text.chars().any(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unhighlighted_fence_languages_say_so() {
        let t = "```p";
        let c = complete(t, t.len(), false).unwrap();
        let get = |n: &str| c.items.iter().find(|i| i.label == n).map(|i| i.detail.clone());
        assert_eq!(get("python"), Some(Detail::Language));
        assert_eq!(get("php"), Some(Detail::PlainLanguage));
        assert_eq!(get("powershell"), Some(Detail::PlainLanguage));
    }

    #[test]
    fn fence_languages_put_special_kinds_first() {
        let t = "text\n```b";
        let c = complete(t, t.len(), false).unwrap();
        assert_eq!(c.replace, 8..9);
        let labels: Vec<&str> = c.items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["boxtable", "boxtable-image", "boxtree", "bash"]);
        let c = complete("```", 3, true).unwrap();
        assert_eq!((c.replace.clone(), c.items[0].label.as_str()), (3..3, "mermaid"));
        assert!(complete("```", 3, false).is_none());
    }

    #[test]
    fn wiki_heading_refs_in_this_document() {
        let t = "# 개요\n## 설치 방법\n본문 [[#설";
        let c = complete(t, t.len(), false).unwrap();
        assert_eq!(&t[c.replace.clone()], "#설");
        assert_eq!(c.items, vec![Item { label: "#설치 방법".into(), insert: "#설치 방법".into(), detail: Detail::Heading { level: 2, line: 2 } }]);
        // 다른 문서 이름·블록 아이디·닫힌 링크는 후보를 내지 않는다
        for t in ["[[문서#", "[[#^id", "[[#a]] ", "[[x|#"] {
            assert!(complete(t, t.len(), false).is_none_or(|c| c.items.is_empty()), "{t}");
        }
        assert!(complete("평범한 글", 6, true).is_none());
    }
}
