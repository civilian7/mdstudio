//! 문서 주석 안 꾸밈(2026-11-12, 사용자 요청 「델파이 `/// <summary>…</summary>` 같은 삼중 주석 안의 하이라이터 개선」):
//! 문서 주석 토큰 하나(`/// <summary>글</summary>`)를 [본문][태그][속성 이름][속성 값] 조각으로 나눠 조각마다 에디터 하이라이트
//! 이름을 준다.
//!
//! **색은 주석 계열만 쓴다(2026-11-12 사용자 지적 「주석이 본 코드를 가린다 — 주석보다 본 코드가 훨씬 잘 보여야 한다」)**: 처음에는
//! 태그 = 키워드 색·속성 = 어노테이션 색·값 = 문자열 색으로 칠했더니 주석 줄이 코드보다 화려해졌다. Delphi IDE 는 문서 주석 안
//! 태그를 따로 칠하지 않는다(색 항목이 `Comment` 하나 — 설치본 `coreide370.bpl` 의 항목 목록으로 확인). 그래서:
//!
//! 이 크레이트는 조각에 제 이름(`comment.doc.tag`·`comment.doc.attribute`·`comment.doc.value`)을 주고, 색은 앱이 정한다
//! (MDStudio `code_colors::spans`):
//!
//! - 본문·속성 값(그리고 `///`·`'''`·`/**`·` * `·`*/` 표시) → `comment.doc`(문서 주석 색 그대로) — 읽을 글.
//! - 태그(`<`·`</`·태그 이름·`=`·`>`·`/>`)와 속성 이름 → `comment`(보통 주석 색 — 어두운 테마에서 본문보다 물러난 회색, 밝은
//!   테마는 두 색이 같아 한 덩어리).
//! - Javadoc·Doxygen `@param`·`{@link …}` 의 `@이름` → 태그와 같다.
//!
//! 태그로 보는 것은 XML 꼴이 다 맞을 때뿐이다: `<` 바로 뒤에 `/`? + 이름, 속성은 `이름="값"`(`'값'`)만, 같은 토큰(한 줄) 안에서 `>`·`/>` 로
//! 닫힘. 그래서 본문의 `a < b`·`a<b and c>d` 는 그대로 본문이다. 여러 줄에 걸친 태그는 줄마다 따로 보므로 칠하지 않는다.

use std::ops::Range;

/// 본문·표시의 이름.
pub const DOC: &str = "comment.doc";
/// 태그(꺾쇠·이름·`=`·`@이름`)의 이름.
pub const TAG: &str = "comment.doc.tag";
/// 속성 이름의 이름.
pub const ATTRIBUTE: &str = "comment.doc.attribute";
/// 속성 값(따옴표 포함)의 이름.
pub const VALUE: &str = "comment.doc.value";

/// 문서 주석 토큰 글 `text` → `(바이트 범위, 하이라이트 이름)`, `text` 를 빈틈없이 차례대로 덮는다(빈 글이면 빈 목록).
/// 이웃한 같은 이름 조각은 하나로 합친다.
pub fn doc_comment_parts(text: &str) -> Vec<(Range<usize>, &'static str)> {
    let bytes = text.as_bytes();
    let mut out: Vec<(Range<usize>, &'static str)> = Vec::new();
    let mut push = |range: Range<usize>, name: &'static str| {
        if range.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((last, n)) if *n == name && last.end == range.start => last.end = range.end,
            _ => out.push((range, name)),
        }
    };
    let mut i = 0;
    let mut body = 0; // 아직 내보내지 않은 본문의 시작
    while i < bytes.len() {
        match bytes[i] {
            b'<' => {
                if let Some(parts) = xml_tag(bytes, i) {
                    push(body..i, DOC);
                    let end = parts.last().map_or(i, |(r, _)| r.end);
                    for (r, n) in parts {
                        push(r, n);
                    }
                    i = end;
                    body = i;
                    continue;
                }
            }
            b'@' if (i == 0 || matches!(bytes[i - 1], b' ' | b'\t' | b'{' | b'*' | b'/'))
                && bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic) =>
            {
                let end = i + 1 + bytes[i + 1..].iter().take_while(|b| b.is_ascii_alphanumeric()).count();
                push(body..i, DOC);
                push(i..end, TAG);
                i = end;
                body = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    push(body..bytes.len(), DOC);
    out
}

fn is_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_name(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':')
}

/// `bytes[start] == b'<'` 에서 XML 태그 하나를 읽는다: 여는(`<a>`·`<a b="c">`), 닫는(`</a>`), 빈(`<a b="c"/>`) 태그.
/// 꼴이 다 맞지 않으면 `None`(본문으로 둔다).
fn xml_tag(bytes: &[u8], start: usize) -> Option<Vec<(Range<usize>, &'static str)>> {
    let at = |i: usize| bytes.get(i).copied();
    let skip_ws = |mut i: usize| {
        while matches!(at(i), Some(b' ' | b'\t')) {
            i += 1;
        }
        i
    };
    let name_end = |i: usize| i + bytes[i..].iter().take_while(|&&b| is_name(b)).count();
    let mut parts = Vec::new();
    let mut i = start + 1;
    let closing = at(i) == Some(b'/');
    if closing {
        i += 1;
    }
    if !at(i).is_some_and(is_name_start) {
        return None;
    }
    i = name_end(i);
    parts.push((start..i, TAG));
    loop {
        let ws = skip_ws(i);
        match at(ws) {
            Some(b'>') => {
                parts.push((i..ws + 1, TAG));
                return Some(parts);
            }
            Some(b'/') if !closing && at(ws + 1) == Some(b'>') => {
                parts.push((i..ws + 2, TAG));
                return Some(parts);
            }
            // 속성은 앞에 공백이 있어야 하고 닫는 태그에는 없다
            Some(b) if !closing && ws > i && is_name_start(b) => {
                parts.push((i..ws, TAG));
                let attr_end = name_end(ws);
                parts.push((ws..attr_end, ATTRIBUTE));
                let eq = skip_ws(attr_end);
                if at(eq) != Some(b'=') {
                    return None;
                }
                let quote_at = skip_ws(eq + 1);
                let quote = at(quote_at).filter(|q| matches!(q, b'"' | b'\''))?;
                let close = bytes[quote_at + 1..].iter().position(|&b| b == quote)? + quote_at + 1;
                parts.push((attr_end..quote_at, TAG));
                parts.push((quote_at..close + 1, VALUE));
                i = close + 1;
            }
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::doc_comment_parts;

    /// 조각을 `이름:글` 로 이어 본다.
    fn show(text: &str) -> Vec<String> {
        let parts = doc_comment_parts(text);
        // 빈틈없이 차례대로 덮는다
        let mut at = 0;
        for (r, _) in &parts {
            assert_eq!(r.start, at, "{text:?}");
            at = r.end;
        }
        assert_eq!(at, text.len(), "{text:?}");
        parts.into_iter().map(|(r, n)| format!("{n}:{}", &text[r])).collect()
    }

    #[test]
    fn summary_line() {
        assert_eq!(
            show("/// <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>"),
            ["comment.doc:/// ", "comment.doc.tag:<summary>", "comment.doc:같은 줄의 연락처 메일 주소. 비면 놓지 않는다.", "comment.doc.tag:</summary>"]
        );
    }

    #[test]
    fn attributes_and_empty_tags() {
        assert_eq!(
            show("/// <param name=\"A\">값</param>"),
            ["comment.doc:/// ", "comment.doc.tag:<param ", "comment.doc.attribute:name", "comment.doc.tag:=", "comment.doc.value:\"A\"", "comment.doc.tag:>", "comment.doc:값", "comment.doc.tag:</param>"]
        );
        assert_eq!(
            show("/// 글 <see cref='TFoo.Run' /> 끝"),
            ["comment.doc:/// 글 ", "comment.doc.tag:<see ", "comment.doc.attribute:cref", "comment.doc.tag:=", "comment.doc.value:'TFoo.Run'", "comment.doc.tag: />", "comment.doc: 끝"]
        );
        assert_eq!(
            show("/// <exception cref=\"EFoo\">a</exception><returns>b</returns>"),
            [
                "comment.doc:/// ",
                "comment.doc.tag:<exception ",
                "comment.doc.attribute:cref",
                "comment.doc.tag:=",
                "comment.doc.value:\"EFoo\"",
                "comment.doc.tag:>",
                "comment.doc:a",
                "comment.doc.tag:</exception><returns>",
                "comment.doc:b",
                "comment.doc.tag:</returns>"
            ]
        );
        assert_eq!(show("''' <para/>"), ["comment.doc:''' ", "comment.doc.tag:<para/>"]);
    }

    #[test]
    fn plain_less_than_is_body() {
        for text in [
            "/// a < b 이고 c > d",
            "/// a<b and c>d",
            "/// <",
            "/// <summary 끝나지 않음",
            "/// <a b=\"열린 값>",
            "/// <a b>",
            "/// <a b=c>",
            "/// </a b=\"c\">",
            "/// <1a>",
            "/// <<>>",
        ] {
            assert_eq!(show(text), [format!("comment.doc:{text}")], "{text:?}");
        }
    }

    #[test]
    fn at_tags() {
        assert_eq!(show(" * @param x 값"), ["comment.doc: * ", "comment.doc.tag:@param", "comment.doc: x 값"]);
        assert_eq!(show("/** {@link Foo} */"), ["comment.doc:/** {", "comment.doc.tag:@link", "comment.doc: Foo} */"]);
        // 메일 주소는 태그가 아니다
        assert_eq!(show("/// a@b.com"), ["comment.doc:/// a@b.com"]);
        assert_eq!(show("/// @ 혼자"), ["comment.doc:/// @ 혼자"]);
    }

    #[test]
    fn empty() {
        assert!(doc_comment_parts("").is_empty());
    }

    /// 강조 정의 언어 전체 길(`Definition::highlight_names`): `needle` 첫 바이트가 받는 이름.
    fn name_at(lang: &str, code: &str, needle: &str) -> Option<&'static str> {
        let start = code.find(needle).unwrap_or_else(|| panic!("{lang}: {needle:?}"));
        let def = crate::for_language(lang).unwrap_or_else(|| panic!("{lang}: 정의 없음"));
        let names = def.highlight_names(code, usize::MAX);
        // 차례대로, 겹치지 않는다
        assert!(names.windows(2).all(|w| w[0].0.end <= w[1].0.start), "{lang}");
        names.into_iter().find(|(r, _)| r.start <= start && start < r.end).map(|(_, n)| n)
    }

    #[test]
    fn definitions_split_xml_doc_comments() {
        let cases: &[(&str, &str)] = &[
            ("pascal", "    /// <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>\n    /// <param name=\"A\">값</param>\nprocedure P(A: string);\n"),
            ("csharp", "/// <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>\n/// <param name=\"A\">값</param>\nvoid P(string A) {}\n"),
            ("c", "/// <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>\n/// <param name=\"A\">값</param>\nvoid P(int A);\n"),
            ("cpp", "/// <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>\n/// <param name=\"A\">값</param>\nvoid P(int A);\n"),
            ("fsharp", "/// <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>\n/// <param name=\"A\">값</param>\nlet p a = a\n"),
            ("vb", "''' <summary>같은 줄의 연락처 메일 주소. 비면 놓지 않는다.</summary>\n''' <param name=\"A\">값</param>\nSub P(A As String)\n"),
        ];
        for (lang, code) in cases {
            assert_eq!(name_at(lang, code, "<summary>"), Some("comment.doc.tag"), "{lang}");
            assert_eq!(name_at(lang, code, "summary>같은"), Some("comment.doc.tag"), "{lang}");
            assert_eq!(name_at(lang, code, "같은 줄"), Some("comment.doc"), "{lang}");
            assert_eq!(name_at(lang, code, "</summary>"), Some("comment.doc.tag"), "{lang}");
            assert_eq!(name_at(lang, code, "name="), Some("comment.doc.attribute"), "{lang}");
            assert_eq!(name_at(lang, code, "\"A\""), Some("comment.doc.value"), "{lang}");
            assert_eq!(name_at(lang, code, "값"), Some("comment.doc"), "{lang}");
        }
        // 보통 주석 안의 꺾쇠는 그대로 보통 주석
        assert_eq!(name_at("pascal", "// <summary>x</summary>\n", "<summary>"), Some("comment"));
        assert_eq!(name_at("csharp", "//// <summary>x</summary>\n", "<summary>"), Some("comment"));
    }

    #[test]
    fn multi_line_block_doc_comments() {
        let code = "/**\n * 설명 a < b\n * @param x 값\n * @return <b>결과</b>\n */\nint f(int x);\n/* 보통\n * @param y\n */\nint g;\n";
        assert_eq!(name_at("c", code, "/**"), Some("comment.doc"));
        assert_eq!(name_at("c", code, "설명"), Some("comment.doc"));
        assert_eq!(name_at("c", code, "< b"), Some("comment.doc"));
        assert_eq!(name_at("c", code, "@param x"), Some("comment.doc.tag"));
        assert_eq!(name_at("c", code, " x 값"), Some("comment.doc"));
        assert_eq!(name_at("c", code, "<b>"), Some("comment.doc.tag"));
        assert_eq!(name_at("c", code, " */\nint f"), Some("comment.doc"));
        assert_eq!(name_at("c", code, "int f"), Some("keyword"));
        // `/*` 덩이는 문서 주석이 아니다(태그도 칠하지 않는다)
        assert_eq!(name_at("c", code, "/* 보통"), Some("comment"));
        assert_eq!(name_at("c", code, "@param y"), Some("comment"));
        // 한 줄 `/** */` 뒤는 닫혔다
        let one = "/** a */\n/* b\n c */\n";
        assert_eq!(name_at("c", one, " c */"), Some("comment"));
    }
}
