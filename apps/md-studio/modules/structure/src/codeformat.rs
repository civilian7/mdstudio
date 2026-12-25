//! JSON·XML 서식 정리(펼치기)·한 줄로 줄이기. 원본 `LumiMD.CodeFormat`(`MdFormatCode`).
//!
//! 원본 규칙:
//! - 트리를 만들지 않고 한 번 훑으며 바로 쓴다(재귀 없음 — 아주 깊은 문서도 스택이 넘치지 않는다). 문자열·수는 원문 조각을
//!   그대로 옮긴다(큰 정수·소수 표기가 변하지 않는다).
//! - 고치기 전에 검증한다: 문법이 틀리면 결과 없이 줄·칸(1부터, 글자 단위)과 까닭을 돌려준다.
//! - JSON: 스칼라만 든 배열이 80자 안이면 한 줄(`[1, 2, 3]`). 빈 객체·배열은 `{}`·`[]`. 원문 끝이 줄바꿈이면 결과도.
//! - XML: 요소만 든 요소는 자식마다 줄을 바꿔 들여쓴다. 글자가 하나라도 섞인 요소·CDATA·`xml:space="preserve"`는 안쪽을
//!   원문 그대로. 공백뿐인 글 조각은 걷는다. 루트는 하나.
//!
//! 오류 문구는 화면 쪽이 번역하도록 [`ErrorKind`]로 돌려준다.

/// 서식기 갈래.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeKind {
    Json,
    Xml,
}

impl CodeKind {
    /// 울타리 정보·확장자로 갈래(`json`·`jsonc`·`json5`는 JSON 아님 — 주석을 다루지 않는다).
    pub fn from_name(name: &str) -> Option<Self> {
        let n = name.trim().trim_start_matches('.').to_ascii_lowercase();
        match n.as_str() {
            "json" | "geojson" | "webmanifest" => Some(Self::Json),
            "xml" | "svg" | "xsd" | "xsl" | "xslt" | "plist" | "csproj" | "dproj" | "xaml" => Some(Self::Xml),
            _ => None,
        }
    }
}

/// 실패 까닭(인자는 문구에 넣을 글).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    JsonUnicode,
    JsonEscape(String),
    StrEol,
    StrOpen,
    UnexpectedChar(String),
    BadValue(String),
    StrayCloser(String),
    CloserMismatch(String),
    KeyString,
    Colon,
    Trailing,
    CommaOrClose,
    UnclosedBracket,
    NoValue,
    /// 닫히지 않은 주석·처리 명령·CDATA(`comment`·`pi`·`cdata`).
    Unterminated(&'static str),
    LtInTag,
    TagOpen,
    DeclOpen,
    TextOutsideRoot,
    LtAtEnd,
    CdataOutsideRoot,
    StrayEndTag,
    EndTagMismatch { got: String, open: String },
    NoTagName,
    MultiRoot,
    UnclosedTag(String),
    NoRoot,
}

/// 실패 자리(줄·칸 1부터)와 까닭.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatError {
    pub line: usize,
    pub col: usize,
    pub kind: ErrorKind,
}

/// 한 줄 배열 상한(글자).
const INLINE_ARRAY_MAX: usize = 80;

type Fail = (usize, ErrorKind);

fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\r' | '\t')
}

/// 펼치거나(`minify = false`) 줄인다. `indent`는 1~8(벗어나면 2).
pub fn format_code(kind: CodeKind, text: &str, minify: bool, indent: usize) -> Result<String, FormatError> {
    let indent = if (1..=8).contains(&indent) { indent } else { 2 };
    let chars: Vec<char> = text.chars().collect();
    let r = match kind {
        CodeKind::Json => json(&chars, minify, indent),
        CodeKind::Xml => xml(&chars, minify, indent),
    };
    r.map_err(|(at, kind)| {
        let at = at.min(chars.len());
        let mut line = 1;
        let mut last = 0;
        for (i, &c) in chars[..at].iter().enumerate() {
            if c == '\n' {
                line += 1;
                last = i + 1;
            }
        }
        FormatError { line, col: at - last + 1, kind }
    })
}

fn skip_string(s: &[char], start: usize) -> Result<usize, Fail> {
    let mut p = start + 1;
    while p < s.len() {
        match s[p] {
            '"' => return Ok(p + 1),
            '\\' => {
                p += 1;
                if p >= s.len() {
                    break;
                }
                match s[p] {
                    '"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't' => p += 1,
                    'u' => {
                        for _ in 0..4 {
                            p += 1;
                            if p >= s.len() || !s[p].is_ascii_hexdigit() {
                                return Err((p, ErrorKind::JsonUnicode));
                            }
                        }
                        p += 1;
                    }
                    c => return Err((p, ErrorKind::JsonEscape(c.to_string()))),
                }
            }
            '\n' => return Err((start, ErrorKind::StrEol)),
            _ => p += 1,
        }
    }
    Err((start, ErrorKind::StrOpen))
}

fn skip_scalar(s: &[char], start: usize) -> Result<usize, Fail> {
    let mut p = start;
    while p < s.len() && !is_ws(s[p]) && !matches!(s[p], ',' | ']' | '}' | ':' | '"' | '{' | '[') {
        p += 1;
    }
    let tok: String = s[start..p].iter().collect();
    let ok = match tok.chars().next() {
        Some('t') => tok == "true",
        Some('f') => tok == "false",
        Some('n') => tok == "null",
        Some('-' | '0'..='9') => {
            let b = tok.as_bytes();
            let mut q = 0;
            if b.get(q) == Some(&b'-') {
                q += 1;
            }
            let mut good = true;
            match b.get(q) {
                Some(b'0') => q += 1,
                Some(b'1'..=b'9') => {
                    while b.get(q).is_some_and(u8::is_ascii_digit) {
                        q += 1;
                    }
                }
                _ => good = false,
            }
            if good && b.get(q) == Some(&b'.') {
                q += 1;
                if !b.get(q).is_some_and(u8::is_ascii_digit) {
                    good = false;
                }
                while b.get(q).is_some_and(u8::is_ascii_digit) {
                    q += 1;
                }
            }
            if good && matches!(b.get(q), Some(b'e' | b'E')) {
                q += 1;
                if matches!(b.get(q), Some(b'+' | b'-')) {
                    q += 1;
                }
                if !b.get(q).is_some_and(u8::is_ascii_digit) {
                    good = false;
                }
                while b.get(q).is_some_and(u8::is_ascii_digit) {
                    q += 1;
                }
            }
            good && q == b.len()
        }
        _ => false,
    };
    if ok {
        Ok(p)
    } else if tok.is_empty() {
        Err((start, ErrorKind::UnexpectedChar(s.get(start).map(|c| c.to_string()).unwrap_or_default())))
    } else {
        Err((start, ErrorKind::BadValue(tok)))
    }
}

/// `[` 다음 자리부터 보아, 스칼라만 담고 상한 안인가.
fn array_fits_inline(s: &[char], from: usize) -> bool {
    let mut q = from;
    let mut count = 0;
    while q < s.len() && count <= INLINE_ARRAY_MAX {
        match s[q] {
            '{' | '[' => return false,
            ']' => return count <= INLINE_ARRAY_MAX,
            '"' => {
                q += 1;
                count += 1;
                while q < s.len() && s[q] != '"' && count <= INLINE_ARRAY_MAX {
                    if s[q] == '\\' {
                        q += 1;
                        count += 1;
                    }
                    q += 1;
                    count += 1;
                }
                q += 1;
            }
            c if is_ws(c) => q += 1,
            _ => {
                q += 1;
                count += 1;
            }
        }
    }
    false
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Js {
    Top,
    ColonValue,
    Elem,
    ElemOrEnd,
    KeyOrEnd,
    Key,
    Colon,
    After,
}

/// 0 = 객체, 1 = 배열, 2 = 한 줄 배열.
fn json(s: &[char], minify: bool, indent: usize) -> Result<String, Fail> {
    let mut out = String::with_capacity(s.len() + s.len() / 2 + 64);
    let mut stack: Vec<u8> = Vec::new();
    let mut just_opened = false;
    let mut state = Js::Top;
    let mut p = 0;
    if s.first() == Some(&'\u{FEFF}') {
        p += 1;
    }
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', depth * indent));
    };
    loop {
        while p < s.len() && is_ws(s[p]) {
            p += 1;
        }
        if p >= s.len() {
            break;
        }
        let c = s[p];
        let begin_element = |out: &mut String, stack: &[u8], after_comma: bool| {
            if stack.last() == Some(&2) {
                if after_comma {
                    out.push(' ');
                }
            } else if !minify {
                newline(out, stack.len());
            }
        };
        let close = |out: &mut String, stack: &mut Vec<u8>, just: bool, closer: char| -> Result<(), Fail> {
            let Some(&kind) = stack.last() else { return Err((p, ErrorKind::StrayCloser(closer.to_string()))) };
            if (closer == '}' && kind != 0) || (closer == ']' && kind == 0) {
                return Err((p, ErrorKind::CloserMismatch(closer.to_string())));
            }
            stack.pop();
            if !just && kind != 2 && !minify {
                newline(out, stack.len());
            }
            out.push(closer);
            Ok(())
        };
        match state {
            Js::Top | Js::ColonValue | Js::Elem | Js::ElemOrEnd => {
                if state == Js::ElemOrEnd && c == ']' {
                    close(&mut out, &mut stack, just_opened, ']')?;
                    just_opened = false;
                    state = Js::After;
                    p += 1;
                    continue;
                }
                if matches!(state, Js::Elem | Js::ElemOrEnd) {
                    begin_element(&mut out, &stack, state == Js::Elem);
                }
                just_opened = false;
                match c {
                    '{' => {
                        stack.push(0);
                        out.push('{');
                        just_opened = true;
                        state = Js::KeyOrEnd;
                        p += 1;
                    }
                    '[' => {
                        stack.push(if !minify && array_fits_inline(s, p + 1) { 2 } else { 1 });
                        out.push('[');
                        just_opened = true;
                        state = Js::ElemOrEnd;
                        p += 1;
                    }
                    '"' => {
                        let q = skip_string(s, p)?;
                        out.extend(&s[p..q]);
                        p = q;
                        state = Js::After;
                    }
                    _ => {
                        let q = skip_scalar(s, p)?;
                        out.extend(&s[p..q]);
                        p = q;
                        state = Js::After;
                    }
                }
            }
            Js::KeyOrEnd | Js::Key => {
                if state == Js::KeyOrEnd && c == '}' {
                    close(&mut out, &mut stack, just_opened, '}')?;
                    just_opened = false;
                    state = Js::After;
                    p += 1;
                    continue;
                }
                if c != '"' {
                    return Err((p, ErrorKind::KeyString));
                }
                just_opened = false;
                begin_element(&mut out, &stack, state == Js::Key);
                let q = skip_string(s, p)?;
                out.extend(&s[p..q]);
                p = q;
                state = Js::Colon;
            }
            Js::Colon => {
                if c != ':' {
                    return Err((p, ErrorKind::Colon));
                }
                out.push(':');
                if !minify {
                    out.push(' ');
                }
                state = Js::ColonValue;
                p += 1;
            }
            Js::After => {
                if stack.is_empty() {
                    return Err((p, ErrorKind::Trailing));
                }
                match c {
                    ',' => {
                        out.push(',');
                        state = if stack.last() == Some(&0) { Js::Key } else { Js::Elem };
                        p += 1;
                    }
                    '}' | ']' => {
                        close(&mut out, &mut stack, just_opened, c)?;
                        just_opened = false;
                        state = Js::After;
                        p += 1;
                    }
                    _ => return Err((p, ErrorKind::CommaOrClose)),
                }
            }
        }
    }
    if !stack.is_empty() {
        return Err((s.len(), ErrorKind::UnclosedBracket));
    }
    if state != Js::After {
        return Err((s.len(), ErrorKind::NoValue));
    }
    if !minify && s.last() == Some(&'\n') {
        out.push('\n');
    }
    Ok(out)
}

fn starts(s: &[char], at: usize, pat: &str) -> bool {
    let mut i = at;
    for c in pat.chars() {
        if s.get(i) != Some(&c) {
            return false;
        }
        i += 1;
    }
    true
}

fn find_end(s: &[char], from: usize, term: &str, what: &'static str) -> Result<usize, Fail> {
    let n = term.chars().count();
    (from..=s.len().saturating_sub(n)).find(|&q| starts(s, q, term)).map(|q| q + n).ok_or((from, ErrorKind::Unterminated(what)))
}

fn skip_tag(s: &[char], from: usize) -> Result<usize, Fail> {
    let mut quote = None;
    for (q, &c) in s.iter().enumerate().skip(from) {
        match quote {
            Some(qc) if c == qc => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '>' => return Ok(q + 1),
            None if c == '<' => return Err((q, ErrorKind::LtInTag)),
            None => {}
        }
    }
    Err((from, ErrorKind::TagOpen))
}

fn skip_decl(s: &[char], from: usize) -> Result<usize, Fail> {
    let (mut bracket, mut quote) = (0i32, None);
    for (q, &c) in s.iter().enumerate().skip(from) {
        match quote {
            Some(qc) if c == qc => quote = None,
            Some(_) => {}
            None => match c {
                '"' | '\'' => quote = Some(c),
                '[' => bracket += 1,
                ']' => bracket -= 1,
                '>' if bracket <= 0 => return Ok(q + 1),
                _ => {}
            },
        }
    }
    Err((from, ErrorKind::DeclOpen))
}

fn name_end(s: &[char], from: usize) -> usize {
    let mut q = from;
    while q < s.len() && !is_ws(s[q]) && s[q] != '>' && s[q] != '/' {
        q += 1;
    }
    q
}

struct Frame {
    name: String,
    inline: bool,
    has_child: bool,
}

fn xml(s: &[char], minify: bool, indent: usize) -> Result<String, Fail> {
    let mut out = String::with_capacity(s.len() + s.len() / 4 + 64);
    let mut stack: Vec<Frame> = Vec::new();
    let mut p = 0;
    if s.first() == Some(&'\u{FEFF}') {
        p += 1;
    }
    let mut saw_root = false;
    let begin_node = |out: &mut String, stack: &mut Vec<Frame>| {
        if stack.last().is_some_and(|f| f.inline) {
            return;
        }
        if let Some(f) = stack.last_mut() {
            f.has_child = true;
        }
        if minify {
            return;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.extend(std::iter::repeat_n(' ', stack.len() * indent));
    };
    while p < s.len() {
        if s[p] != '<' {
            let end = (p..s.len()).find(|&i| s[i] == '<').unwrap_or(s.len());
            let all_ws = s[p..end].iter().all(|&c| is_ws(c));
            if stack.last().is_some_and(|f| f.inline) {
                out.extend(&s[p..end]);
            } else if !all_ws {
                let Some(top) = stack.last_mut() else { return Err((p, ErrorKind::TextOutsideRoot)) };
                top.inline = true;
                out.extend(&s[p..end]);
            }
            p = end;
            continue;
        }
        if p + 1 >= s.len() {
            return Err((p, ErrorKind::LtAtEnd));
        }
        let q;
        if starts(s, p, "<!--") {
            q = find_end(s, p + 4, "-->", "comment")?;
            begin_node(&mut out, &mut stack);
            out.extend(&s[p..q]);
        } else if starts(s, p, "<![CDATA[") {
            q = find_end(s, p + 9, "]]>", "cdata")?;
            let Some(top) = stack.last_mut() else { return Err((p, ErrorKind::CdataOutsideRoot)) };
            top.inline = true;
            out.extend(&s[p..q]);
        } else if s[p + 1] == '?' {
            q = find_end(s, p + 2, "?>", "pi")?;
            begin_node(&mut out, &mut stack);
            out.extend(&s[p..q]);
        } else if s[p + 1] == '!' {
            q = skip_decl(s, p + 2)?;
            begin_node(&mut out, &mut stack);
            out.extend(&s[p..q]);
        } else if s[p + 1] == '/' {
            let to = name_end(s, p + 2);
            q = skip_tag(s, to)?;
            let name: String = s[p + 2..to].iter().collect();
            let Some(top) = stack.pop() else { return Err((p, ErrorKind::StrayEndTag)) };
            if top.name != name {
                return Err((p, ErrorKind::EndTagMismatch { got: name, open: top.name }));
            }
            let raw = top.inline || !top.has_child;
            if !raw && !minify {
                out.push('\n');
                out.extend(std::iter::repeat_n(' ', stack.len() * indent));
            }
            out.extend(&s[p..q]);
        } else {
            let to = name_end(s, p + 1);
            if to == p + 1 {
                return Err((p, ErrorKind::NoTagName));
            }
            q = skip_tag(s, to)?;
            let self_closing = s[q - 2] == '/';
            let parent_inline = stack.last().is_some_and(|f| f.inline);
            if stack.is_empty() && saw_root {
                return Err((p, ErrorKind::MultiRoot));
            }
            begin_node(&mut out, &mut stack);
            out.extend(&s[p..q]);
            if stack.is_empty() {
                saw_root = true;
            }
            if !self_closing {
                let tag: String = s[p..q].iter().collect();
                let preserve = parent_inline || tag.contains("xml:space=\"preserve");
                stack.push(Frame { name: s[p + 1..to].iter().collect(), inline: preserve, has_child: false });
            }
        }
        p = q;
    }
    if let Some(top) = stack.last() {
        return Err((s.len(), ErrorKind::UnclosedTag(top.name.clone())));
    }
    if !saw_root {
        return Err((s.len(), ErrorKind::NoRoot));
    }
    if !minify && s.last() == Some(&'\n') {
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_pretty_and_minify() {
        let src = r#"{"a":1.50,"b":[1,2,3],"c":{},"d":[{"x":true}],"e":"가\"나"}"#;
        let pretty = format_code(CodeKind::Json, src, false, 2).unwrap();
        assert_eq!(pretty, "{\n  \"a\": 1.50,\n  \"b\": [1, 2, 3],\n  \"c\": {},\n  \"d\": [\n    {\n      \"x\": true\n    }\n  ],\n  \"e\": \"가\\\"나\"\n}");
        assert_eq!(format_code(CodeKind::Json, &pretty, true, 2).unwrap(), src);
    }

    #[test]
    fn json_errors_have_position() {
        let e = format_code(CodeKind::Json, "{\n  \"a\": 01\n}", false, 2).unwrap_err();
        assert_eq!((e.line, e.col, e.kind), (2, 8, ErrorKind::BadValue("01".into())));
        let e = format_code(CodeKind::Json, "[1, 2", false, 2).unwrap_err();
        assert_eq!(e.kind, ErrorKind::UnclosedBracket);
        let e = format_code(CodeKind::Json, "{a: 1}", false, 2).unwrap_err();
        assert_eq!(e.kind, ErrorKind::KeyString);
        assert_eq!(format_code(CodeKind::Json, "1 2", false, 2).unwrap_err().kind, ErrorKind::Trailing);
    }

    #[test]
    fn xml_pretty_keeps_mixed_content() {
        let src = "<?xml version=\"1.0\"?><a><b>글 <i>안</i></b><c/><!-- 주석 --></a>\n";
        let pretty = format_code(CodeKind::Xml, src, false, 2).unwrap();
        assert_eq!(pretty, "<?xml version=\"1.0\"?>\n<a>\n  <b>글 <i>안</i></b>\n  <c/>\n  <!-- 주석 -->\n</a>\n");
        assert_eq!(format_code(CodeKind::Xml, &pretty, true, 2).unwrap(), src.trim_end());
    }

    #[test]
    fn xml_errors() {
        let e = format_code(CodeKind::Xml, "<a>\n<b></c></a>", false, 2).unwrap_err();
        assert_eq!((e.line, e.kind), (2, ErrorKind::EndTagMismatch { got: "c".into(), open: "b".into() }));
        assert_eq!(format_code(CodeKind::Xml, "<a/><b/>", false, 2).unwrap_err().kind, ErrorKind::MultiRoot);
        assert_eq!(format_code(CodeKind::Xml, "", false, 2).unwrap_err().kind, ErrorKind::NoRoot);
    }
}
