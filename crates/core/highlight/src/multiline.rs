//! 여러 줄 문자열(2026-11-12 전수 점검): 강조 정의는 줄마다 따로 토큰을 내고 문자열을 줄 끝에서 닫는다 — Kotlin·Scala·Dart·Groovy·
//! Julia 의 `"""…"""`, C# verbatim `@"…"`·raw `"""…"""`, PowerShell here-string `@"…"@`, C++ raw `R"(…)"` 는 **둘째 줄부터 보통
//! 글**이었고 닫는 따옴표가 새 문자열을 열어 그 줄 나머지가 문자열 색이 됐다. 편집기 길([`crate::Definition::highlight_code`])에서만
//! 줄을 넘어 이어 칠한다: 문자열 토큰이 여는 꼴로 시작하고 같은 줄에서 닫히지 않으면, 닫는 꼴이 나올 때까지 문자열이고 닫힌 뒤의
//! 나머지 줄은 다시 정의로 칠한다.

/// 여는 꼴 하나.
#[derive(Clone, Copy)]
pub(crate) struct Rule {
    /// 여는 꼴(접두어 포함: `@"`·`R"`). 정의의 문자열 토큰은 접두어 뒤(`"`)에서 시작할 수 있다.
    pub(crate) open: &'static str,
    /// 닫는 꼴. 빈 글이면 C++ raw(`R"구분자(` → `)구분자"`).
    pub(crate) close: &'static str,
    /// `""` 는 닫지 않는다(C# verbatim).
    pub(crate) doubled_escape: bool,
    /// 닫는 꼴은 줄 맨 앞에만(PowerShell `"@`).
    pub(crate) close_at_line_start: bool,
}

const fn rule(open: &'static str, close: &'static str) -> Rule {
    Rule { open, close, doubled_escape: false, close_at_line_start: false }
}

const TRIPLE: &[Rule] = &[rule("\"\"\"", "\"\"\""), rule("'''", "'''")];
const TRIPLE_DOUBLE: &[Rule] = &[rule("\"\"\"", "\"\"\"")];
const CSHARP: &[Rule] = &[
    rule("\"\"\"", "\"\"\""),
    Rule { open: "@$\"", close: "\"", doubled_escape: true, close_at_line_start: false },
    Rule { open: "$@\"", close: "\"", doubled_escape: true, close_at_line_start: false },
    Rule { open: "@\"", close: "\"", doubled_escape: true, close_at_line_start: false },
];
const POWERSHELL: &[Rule] = &[
    Rule { open: "@\"", close: "\"@", doubled_escape: false, close_at_line_start: true },
    Rule { open: "@'", close: "'@", doubled_escape: false, close_at_line_start: true },
];
const CPP: &[Rule] = &[rule("R\"", ""), rule("u8R\"", ""), rule("LR\"", "")];

/// 정의 이름 → 여는 꼴들.
pub(crate) fn rules_for(def_name: &str) -> Option<&'static [Rule]> {
    Some(match def_name {
        "Kotlin" | "Scala" | "Julia" => TRIPLE_DOUBLE,
        "Dart" | "Groovy" | "Python" => TRIPLE,
        "C#" => CSHARP,
        "PowerShell" => POWERSHELL,
        "C++" | "Objective-C++" => CPP,
        _ => return None,
    })
}

/// 열린 여러 줄 문자열: 닫는 꼴.
#[derive(Clone)]
pub(crate) struct Open {
    close: String,
    doubled_escape: bool,
    at_line_start: bool,
}

impl Open {
    /// 이 줄에서 닫는 꼴이 끝나는 바이트(줄 안 위치). 없으면 `None`.
    pub(crate) fn find_close(&self, line: &str) -> Option<usize> {
        if self.at_line_start {
            return line.starts_with(self.close.as_str()).then_some(self.close.len());
        }
        let mut from = 0;
        while let Some(i) = line[from..].find(self.close.as_str()).map(|i| from + i) {
            let end = i + self.close.len();
            if self.doubled_escape && line[end..].starts_with(self.close.as_str()) {
                from = end + self.close.len();
                continue;
            }
            return Some(end);
        }
        None
    }
}

/// 줄 하나의 토큰(`toks`, 문서 바이트) 중 여기서 열리고 줄 안에서 닫히지 않는 여러 줄 문자열: (문자열 시작 바이트, 닫는 꼴).
/// `line_end` = 줄 끝 바이트.
pub(crate) fn find_open(
    code: &str,
    toks: &[(std::ops::Range<usize>, crate::TokenKind)],
    rules: &[Rule],
    line_end: usize,
) -> Option<(usize, Open)> {
    'tok: for (r, k) in toks {
        if *k != crate::TokenKind::String {
            continue;
        }
        for rule in rules {
            // 정의의 문자열 토큰은 접두어(`@`·`R`·`$`) 뒤에서 시작할 수 있다
            let quote = rule.open.find(['"', '\'']).unwrap_or(0);
            let p = match r.start.checked_sub(quote) {
                Some(p) if code.is_char_boundary(p) && code[p..].starts_with(rule.open) => p,
                // 접두어가 토큰 안에 든 경우
                _ if code[r.start..].starts_with(rule.open) => r.start,
                _ => continue,
            };
            let mut body = p + rule.open.len();
            let close = if rule.close.is_empty() {
                // C++ raw: `R"구분자(` … `)구분자"`
                let rest = &code[body..line_end];
                let Some(paren) = rest.find('(') else { continue };
                let delim = &rest[..paren];
                if delim.len() > 16 || delim.contains([' ', ')', '\\', '"']) {
                    continue;
                }
                body += paren + 1;
                format!("){delim}\"")
            } else {
                rule.close.to_string()
            };
            let open = Open { close, doubled_escape: rule.doubled_escape, at_line_start: rule.close_at_line_start };
            if body > line_end {
                continue;
            }
            if !open.at_line_start && open.find_close(&code[body..line_end]).is_some() {
                // 같은 줄에서 닫힌다 — 이 줄 뒤 문자열을 본다(`a = """x"""; b = """…`)
                continue 'tok;
            }
            return Some((p, open));
        }
    }
    None
}
