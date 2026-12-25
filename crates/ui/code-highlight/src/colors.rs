//! 미리보기 코드 블록 대체 강조기 — tree-sitter 문법이 없는 언어는 `lumi-highlight`(델파이 TextEditor 강조 정의 125종)로
//! 칠한다(docs/59).
//!
//! 앱에 들어 있는 tree-sitter 문법(앱 `Cargo.toml` 의 `gpui-kit` 기능)이 먼저 — 문법을 아는 강조가 더 정확하고 편집기와 같은
//! 색 규칙이다. 그 밖 언어(C#·C++·Pascal·PowerShell·Kotlin·PHP·Ruby·SQL 방언 …)는 포크 대체 강조기 고리
//! (`highlighter::set_code_block_fallback`)로 이 모듈이 칠한다. 색은 둘 다 같은 테마(`HighlightTheme`)의 같은 이름에서 온다.

use std::ops::Range;
use std::sync::Arc;

/// 블록 하나에서 칠할 최대 바이트. 넘으면 그 줄 다음부터는 보통 글.
/// [측정, release] 70~170 MB/s → 1 MiB 블록 약 6~15 ms(코드 블록은 한 번 칠하면 기억한다).
pub const MAX_BLOCK_BYTES: usize = 1 << 20;

/// `(언어, 코드)` → `(바이트 범위, 하이라이트 이름)`. 모르는 언어면 `None`.
pub fn spans(lang: &str, code: &str) -> Option<Vec<(Range<usize>, &'static str)>> {
    let def = lumi_highlight::for_language(lang)?;
    // 호출 어림(`이름(` → 함수 색)과 글을 보는 이름(`///`·`/**` → 문서 주석, 기호 논리 연산자 → 연산자) — tree-sitter 언어와 같은
    // 뜻이면 같은 테마 색(2026-11-12). 문서 주석 안 XML 태그(`<summary>`·`<param name="x">`)·`@param` 은 태그·속성·값 색(2026-11-12)
    // 문서 주석 안 조각은 주석 계열 색만: 태그·속성 이름 = 보통 주석 색(물러난다), 값 = 본문과 같은 문서 주석 색 — 주석이 코드보다
    // 화려하면 안 된다(2026-11-12 사용자 지적, Delphi IDE 도 문서 주석을 한 가지 주석 색으로 둔다)
    let quiet = |name: &'static str| match name {
        lumi_highlight::doc_tags::TAG | lumi_highlight::doc_tags::ATTRIBUTE => "comment",
        lumi_highlight::doc_tags::VALUE => "comment.doc",
        other => other,
    };
    Some(def.highlight_names(code, MAX_BLOCK_BYTES).into_iter().map(|(r, name)| (r, quiet(name))).collect())
}

/// 프로세스에 대체 강조기를 건다. 첫 창이 그려지기 전에(앱 `launch` 맨 앞) 부른다 — 코드 블록은 강조기마다 결과를 기억해,
/// 나중에 걸면 이미 그린 블록이 다시 칠해지지 않는다. 여러 번 불러도 된다.
pub fn install() {
    gpui_kit::component::highlighter::set_code_block_fallback(Some(Arc::new(spans)));
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    #[test]
    fn big_block_is_capped() {
        let line = "int x = 1; // c\n";
        let code = line.repeat(super::MAX_BLOCK_BYTES / line.len() + 1000);
        let spans = super::spans("c", &code).unwrap();
        let last = spans.last().unwrap().0.end;
        assert!(last <= super::MAX_BLOCK_BYTES + line.len() && last < code.len());
    }

    #[test]
    fn doc_comment_tags_take_comment_colors() {
        let code = "/// <summary>글</summary>\nvoid P() {}\n";
        let spans = super::spans("csharp", code).unwrap();
        let at = |needle: &str| {
            let start = code.find(needle).unwrap();
            spans.iter().find(|(r, _)| r.start <= start && start < r.end).map(|(_, n)| *n)
        };
        assert_eq!(at("summary>글"), Some("comment"));
        assert_eq!(at("void"), Some("keyword"));
        assert!(super::spans("no-such-language", "x").is_none());
    }
}
