//! LaTeX 수식을 **한글(아래한글) 수식 스크립트**로 옮긴다 — 아래한글 내보내기가 인라인 수식을
//! 그림이 아닌 수식 개체로 넣으려고 쓴다. 원본 Delphi `LumiMD.HwpEqn`(`MdTexToHwpEqn`)을 명세로 이식.
//!
//! ★★ **모르면 실패다.** 옮길 줄 모르는 명령이 하나라도 있으면 통째로 실패를 돌려주고, 부르는
//!   쪽은 원문(`$…$`) 글자로 물러선다. 틀린 수식은 틀린 줄 모르고 인쇄되지만 원문은 적어도 읽힌다.
//!   「비슷한 명령」으로 짐작해 넣지 않는다.
//!
//! ★ 근거(원본 주석 그대로): 한컴 「한글 문서 파일 형식 - 수식」 revision 1.3(2018-11-08)의
//!   명령표·기호표·예제, openhwp 「appendix-i-formula」(`ROOT n OF x`, `LEFT .`, `LBRACE`/`RBRACE`).
//!   두 문서에 없는 것(가운뎃점·나블라·각괄호·바닥/천장 괄호)은 명령 이름을 짐작하지 않고 유니코드
//!   글자를 그대로 넣는다 — 한글 수식은 글자를 그대로 받는다.
//!
//! ★★ **글자는 낱자로 띄운다**(`ab` → `a b`). 한글 수식은 빈칸을 그리지 않으므로 보이는 모습은
//!   같고, 붙여 두면 `in`·`pi`·`to`·`sup` 같은 이어진 글자를 한컴이 명령으로 읽는다
//!   (LaTeX 의 i·n 이 ∈ 가 된다).

use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

/// 옮기지 못한 까닭.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EqnError {
    /// 모르는 명령·글자(`\nabla`·`\begin{foo}`·`#` 꼴 — 원문 표기 그대로).
    Unknown(String),
    /// 짝이 안 맞음(닫히지 않은 중괄호, 짝 없는 `\right` 등).
    Syntax,
}

impl fmt::Display for EqnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EqnError::Unknown(name) => f.write_str(name),
            EqnError::Syntax => f.write_str("syntax"),
        }
    }
}

impl std::error::Error for EqnError {}

/// LaTeX 수식 원문(달러 기호를 뗀 것)을 한글 수식 스크립트로 옮긴다.
///
/// 모르는 명령이 하나라도 있으면 `Err` — 처음 걸린 까닭만 돌려준다.
/// 어느 스레드에서 불러도 된다(명령표는 한 번 만들고 읽기만 한다).
pub fn tex_to_hwp(tex: &str) -> Result<String, EqnError> {
    let mut parser = Parser::new(tex);
    let script = trim_ctl(&parser.parse_seq(Stop::End)).to_string();

    if parser.fail.is_none() && script.is_empty() {
        parser.fail(EqnError::Syntax);
    }

    match parser.fail {
        Some(err) => Err(err),
        None => Ok(script),
    }
}

/// Delphi `Trim` 과 같이 빈칸 이하 글자(제어 문자 포함)만 앞뒤에서 지운다.
fn trim_ctl(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokKind {
    End,
    Cmd,
    Open,
    Close,
    Sup,
    Sub,
    Amp,
    Char,
    Hangul,
}

#[derive(Debug, Clone)]
struct Tok {
    kind: TokKind,
    text: String,
}

impl Tok {
    fn new(kind: TokKind) -> Self {
        Self { kind, text: String::new() }
    }

    fn is_cmd(&self, name: &str) -> bool {
        self.kind == TokKind::Cmd && self.text == name
    }

    fn is_char(&self, c: &str) -> bool {
        self.kind == TokKind::Char && self.text == c
    }

    fn first_char(&self) -> char {
        self.text.chars().next().unwrap_or('\0')
    }
}

/// 늘어놓기를 어디서 멈추는가.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    End,
    Close,
    Bracket,
    Right,
    EnvEnd,
}

/// 원자가 무엇이었나 — 숫자 붙이기와 큰 연산자의 FROM/TO 를 가른다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AtomKind {
    /// 아무것도 내지 않는 것(`\displaystyle`, 빈 `\text{}`).
    None,
    Normal,
    Number,
    BigOp,
}

fn is_hangul(c: char) -> bool {
    ('\u{AC00}'..='\u{D7A3}').contains(&c) || ('\u{3131}'..='\u{318E}').contains(&c)
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    env_depth: usize,
    fail: Option<EqnError>,
}

impl Parser {
    fn new(tex: &str) -> Self {
        Self { chars: tex.chars().collect(), pos: 0, env_depth: 0, fail: None }
    }

    /// 처음 걸린 까닭만 남긴다 — 그 뒤의 것은 첫 실패가 낳은 메아리다.
    fn fail(&mut self, err: EqnError) {
        if self.fail.is_none() {
            self.fail = Some(err);
        }
    }

    fn unknown(&mut self, name: impl Into<String>) {
        self.fail(EqnError::Unknown(name.into()));
    }

    fn failed(&self) -> bool {
        self.fail.is_some()
    }

    fn at(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn skip_spaces(&mut self) {
        while self.at(self.pos).is_some_and(is_space) {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Tok {
        let save = self.pos;
        let tok = self.next();
        self.pos = save;
        tok
    }

    fn next(&mut self) -> Tok {
        self.skip_spaces();

        let Some(c) = self.at(self.pos) else {
            return Tok::new(TokKind::End);
        };
        self.pos += 1;

        match c {
            '\\' => {
                let mut tok = Tok::new(TokKind::Cmd);
                match self.at(self.pos) {
                    None => tok.text.push(' '),
                    Some(n) if n.is_ascii_alphabetic() => {
                        while let Some(n) = self.at(self.pos).filter(char::is_ascii_alphabetic) {
                            tok.text.push(n);
                            self.pos += 1;
                        }
                    }
                    Some(n) => {
                        // \, \{ \\ 처럼 글자 하나짜리 명령. \ 뒤의 줄바꿈도 빈칸 명령으로 본다.
                        tok.text.push(if matches!(n, '\t' | '\n' | '\r') { ' ' } else { n });
                        self.pos += 1;
                    }
                }
                tok
            }
            '{' => Tok::new(TokKind::Open),
            '}' => Tok::new(TokKind::Close),
            '^' => Tok::new(TokKind::Sup),
            '_' => Tok::new(TokKind::Sub),
            '&' => Tok::new(TokKind::Amp),
            c if is_hangul(c) => {
                let mut tok = Tok::new(TokKind::Hangul);
                tok.text.push(c);
                while let Some(n) = self.at(self.pos).filter(|&n| is_hangul(n)) {
                    tok.text.push(n);
                    self.pos += 1;
                }
                tok
            }
            c => Tok { kind: TokKind::Char, text: c.to_string() },
        }
    }

    /// 명령의 인자 하나 — 중괄호 묶음이면 그 속, 아니면 다음 토큰 하나(숫자도 한 자리만).
    /// ★돌려주는 것은 「속」이다 — 감싸는 중괄호는 부르는 쪽이 친다.
    fn parse_arg(&mut self) -> String {
        let tok = self.next();
        match tok.kind {
            TokKind::Open => {
                let inner = self.parse_seq(Stop::Close);
                if !self.failed() && self.next().kind != TokKind::Close {
                    self.fail(EqnError::Syntax);
                }
                inner
            }
            TokKind::End | TokKind::Close | TokKind::Sup | TokKind::Sub | TokKind::Amp => {
                self.fail(EqnError::Syntax);
                String::new()
            }
            _ => self.parse_atom(&tok).0,
        }
    }

    /// 원자 하나 — 묶음·글자·명령. 첨자는 붙이지 않는다(`parse_seq` 가 붙인다).
    fn parse_atom(&mut self, tok: &Tok) -> (String, AtomKind) {
        match tok.kind {
            TokKind::Open => {
                let inner = self.parse_seq(Stop::Close);
                if self.failed() {
                    return (String::new(), AtomKind::Normal);
                }
                if self.next().kind != TokKind::Close {
                    self.fail(EqnError::Syntax);
                    return (String::new(), AtomKind::Normal);
                }
                (format!("{{{inner}}}"), AtomKind::Normal)
            }
            TokKind::Cmd => self.parse_command(&tok.text),
            TokKind::Amp => ("&".into(), AtomKind::Normal),
            // ★따옴표로 묶는다 — 아홉 자가 넘는 낱말을 한컴이 둘로 가른다(명세 1.1.2.3).
            TokKind::Hangul => (format!("\"{}\"", tok.text), AtomKind::Normal),
            TokKind::Char => {
                let c = tok.first_char();
                let text = match c {
                    '0'..='9' => return (tok.text.clone(), AtomKind::Number),
                    c if c.is_ascii_alphabetic() => tok.text.clone(),
                    '\'' => "prime".into(),
                    '~' | '+' | '-' | '=' | '<' | '>' | '(' | ')' | '[' | ']' | ',' | '.' | ';' | ':' | '/'
                    | '!' | '|' | '*' | '?' | '@' => tok.text.clone(),
                    // 유니코드 기호(×·≤ 등)는 그대로 — 한글 수식이 글자를 받는다.
                    c if (c as u32) >= 0x80 => tok.text.clone(),
                    _ => {
                        // " # ` $ % 는 한글 수식의 문법 글자이거나 LaTeX 에서 나올 수 없는 것이다.
                        self.unknown(tok.text.clone());
                        String::new()
                    }
                };
                (text, AtomKind::Normal)
            }
            _ => {
                self.fail(EqnError::Syntax);
                (String::new(), AtomKind::Normal)
            }
        }
    }

    /// `\left`·`\right`·`\big` 뒤의 괄호 하나.
    fn parse_delimiter(&mut self) -> String {
        let tok = self.next();
        match tok.kind {
            TokKind::Char if matches!(tok.first_char(), '(' | ')' | '[' | ']' | '|' | '.' | '/') => {
                return tok.text;
            }
            TokKind::Cmd => {
                return match tok.text.as_str() {
                    "{" => "LBRACE".into(),
                    "}" => "RBRACE".into(),
                    "vert" | "lvert" | "rvert" => "|".into(),
                    _ => {
                        self.unknown(format!("\\{}", tok.text));
                        String::new()
                    }
                };
            }
            _ => {}
        }
        self.fail(EqnError::Syntax);
        String::new()
    }

    fn parse_left_right(&mut self) -> String {
        let open = self.parse_delimiter();
        if self.failed() {
            return String::new();
        }
        let inner = self.parse_seq(Stop::Right);
        if self.failed() {
            return String::new();
        }
        if !self.next().is_cmd("right") {
            self.fail(EqnError::Syntax);
            return String::new();
        }
        let close = self.parse_delimiter();
        if self.failed() {
            return String::new();
        }

        // 문장부호 괄호는 붙여 쓴다(한컴 예제 `LEFT(` … `right)`). 이름 괄호(LBRACE)와 빈 쪽
        // 괄호(.)는 낱말이라 띄운다.
        let side = |word: &str, delim: &str| {
            if delim == "." || delim.chars().count() > 1 {
                format!("{word} {delim}")
            } else {
                format!("{word}{delim}")
            }
        };
        let left = side("LEFT", &open);
        let right = side("RIGHT", &close);

        if inner.is_empty() {
            format!("{left} {right}")
        } else {
            format!("{left} {inner} {right}")
        }
    }

    /// 중괄호 속을 「글자 그대로」 읽는다 — `\text`·`\begin` 의 인자.
    fn read_raw_group(&mut self) -> Option<String> {
        self.skip_spaces();
        if self.at(self.pos) != Some('{') {
            return None;
        }
        self.pos += 1;

        let start = self.pos;
        let mut depth = 1usize;
        while let Some(c) = self.at(self.pos) {
            match c {
                '\\' => {
                    self.pos += 2;
                    continue;
                }
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        let text: String = self.chars[start..self.pos].iter().collect();
                        self.pos += 1;
                        return Some(text);
                    }
                }
                _ => {}
            }
            self.pos += 1;
        }
        None
    }

    fn parse_env(&mut self) -> String {
        let Some(name) = self.read_raw_group() else {
            self.fail(EqnError::Syntax);
            return String::new();
        };
        let Some(hwp) = tables().envs.get(name.as_str()).copied() else {
            self.unknown(format!("\\begin{{{name}}}"));
            return String::new();
        };

        self.env_depth += 1;
        let inner = self.parse_seq(Stop::EnvEnd);
        self.env_depth -= 1;
        if self.failed() {
            return String::new();
        }

        let end_ok = self.next().is_cmd("end") && self.read_raw_group().as_deref() == Some(name.as_str());
        if !end_ok {
            self.fail(EqnError::Syntax);
            return String::new();
        }

        // LaTeX 는 마지막 줄 끝의 \\ 를 허용한다 — 한컴에서는 빈 줄 하나가 더 생긴다.
        let mut inner = trim_ctl(&inner);
        while let Some(rest) = inner.strip_suffix('#') {
            inner = rest.trim_end_matches(|c: char| c <= ' ');
        }

        // ★EQALIGN 은 줄마다 맞춤 자리가 하나, PILE 은 없다. 여러 칸 맞춤(a &= b & c &= d)을 짐작해
        //  옮기지 않는다 — 틀린 정렬로 찍히느니 원문이 낫다.
        let max_amp = match hwp {
            "eqalign" => Some(1),
            "pile" => Some(0),
            _ => None,
        };
        if max_amp.is_some_and(|max| max_row_amps(inner) > max) {
            self.unknown(format!("\\begin{{{name}}}"));
            return String::new();
        }

        format!("{hwp}{{{inner}}}")
    }

    fn parse_command(&mut self, name: &str) -> (String, AtomKind) {
        let t = tables();
        if let Some(&mapped) = t.symbols.get(name) {
            return (mapped.into(), AtomKind::Normal);
        }
        if let Some(&mapped) = t.big_ops.get(name) {
            return (mapped.into(), AtomKind::BigOp);
        }
        if let Some(&mapped) = t.decorations.get(name) {
            let arg = self.parse_arg();
            return (format!("{mapped} {{{arg}}}"), AtomKind::Normal);
        }

        let normal = |s: String| (s, AtomKind::Normal);
        match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" | "binom" | "dbinom" | "tbinom" => {
                let top = self.parse_arg();
                if self.failed() {
                    return normal(String::new());
                }
                let bottom = self.parse_arg();
                let op = if name.ends_with("frac") { "over" } else { "choose" };
                // ★늘 통째로 감싼다 — OVER 는 앞뒤 「항」을 잡으므로 감싸지 않으면 이웃 항까지 끌려간다.
                normal(format!("{{{{{top}}} {op} {{{bottom}}}}}"))
            }
            "sqrt" => {
                self.skip_spaces();
                if self.at(self.pos) == Some('[') {
                    self.pos += 1;
                    let index = self.parse_seq(Stop::Bracket);
                    if self.failed() {
                        return normal(String::new());
                    }
                    if !self.next().is_char("]") {
                        self.fail(EqnError::Syntax);
                        return normal(String::new());
                    }
                    let body = self.parse_arg();
                    return normal(format!("root {{{index}}} of {{{body}}}"));
                }
                let body = self.parse_arg();
                normal(format!("sqrt {{{body}}}"))
            }
            "text" | "textrm" | "textup" | "textnormal" | "mbox" => {
                let Some(text) = self.read_raw_group() else {
                    self.fail(EqnError::Syntax);
                    return normal(String::new());
                };
                // 따옴표는 한컴 묶음을 깨고, \ 와 $ 는 글자 속 수식이라 옮길 길이 없다.
                if text.contains(['"', '\\', '$']) {
                    self.unknown(format!("\\{name}"));
                    return normal(String::new());
                }
                if text.is_empty() {
                    return (String::new(), AtomKind::None);
                }
                // ★rm 은 모드라 it 로 되돌려야 뒤 글자가 로만으로 번지지 않는다(명세 1.1.1.1).
                //  따옴표 속은 빈칸이 그대로 살아난다(명세 1.1.2.7).
                normal(format!("{{rm \"{text}\" it}}"))
            }
            "mathrm" | "operatorname" | "rm" => {
                let inner = self.parse_arg();
                normal(format!("{{rm {inner} it}}"))
            }
            "mathbb" => {
                let letter = self.read_raw_group().map(|s| trim_ctl(&s).to_string());
                let mapped = match letter.as_deref() {
                    Some("R") => Some("ℝ"),
                    Some("N") => Some("ℕ"),
                    Some("Z") => Some("ℤ"),
                    Some("Q") => Some("ℚ"),
                    Some("C") => Some("ℂ"),
                    _ => None,
                };
                match mapped {
                    Some(m) => normal(m.into()),
                    None => {
                        self.unknown("\\mathbb");
                        normal(String::new())
                    }
                }
            }
            "left" => normal(self.parse_left_right()),
            "right" | "end" => {
                // 짝 없는 닫힘 — 늘어놓기가 여기서 멈추지 않았다는 것은 여는 짝이 없었다는 뜻이다.
                self.fail(EqnError::Syntax);
                normal(String::new())
            }
            "begin" => normal(self.parse_env()),
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl" | "biggr" | "Biggl"
            | "Biggr" => {
                // 크기는 버리고 괄호만 — 문장 안에서 크기를 키울 일은 드물다.
                normal(self.parse_delimiter())
            }
            "\\" => {
                if self.env_depth > 0 {
                    normal("#".into())
                } else {
                    self.unknown("\\\\");
                    normal(String::new())
                }
            }
            "pmod" => {
                let arg = self.parse_arg();
                normal(format!("( mod {{{arg}}} )"))
            }
            "displaystyle" | "textstyle" | "scriptstyle" | "limits" | "nolimits" | "!" => {
                (String::new(), AtomKind::None)
            }
            _ => {
                self.unknown(format!("\\{name}"));
                normal(String::new())
            }
        }
    }

    /// 숫자 뒤의 `.` 이 소수점인가 — 다음 `.` 바로 뒤가 숫자인지 본다(원본과 같이 위치 `pos` 부터 찾는다).
    fn is_number_dot(&self) -> bool {
        let mut after = self.pos;
        while self.at(after).is_some_and(|c| c != '.') {
            after += 1;
        }
        self.at(after + 1).is_some_and(|c| c.is_ascii_digit())
    }

    fn parse_seq(&mut self, stop: Stop) -> String {
        let mut terms: Vec<String> = Vec::new();
        let mut prev_number = false;

        while !self.failed() {
            let tok = self.peek();

            match tok.kind {
                TokKind::End => {
                    if stop != Stop::End {
                        self.fail(EqnError::Syntax);
                    }
                    break;
                }
                TokKind::Close => {
                    if stop != Stop::Close {
                        self.fail(EqnError::Syntax);
                    }
                    break;
                }
                _ => {}
            }
            if (stop == Stop::Bracket && tok.is_char("]"))
                || (stop == Stop::Right && tok.is_cmd("right"))
                || (stop == Stop::EnvEnd && tok.is_cmd("end"))
            {
                break;
            }

            let (atom, kind) = if matches!(tok.kind, TokKind::Sup | TokKind::Sub) {
                // 바탕 없는 첨자 — 빈 묶음에 붙인다.
                ("{}".to_string(), AtomKind::Normal)
            } else {
                // 숫자 사이의 소수점은 숫자로 친다(0.001).
                let number_dot = prev_number && tok.is_char(".") && self.is_number_dot();
                self.next();
                let (atom, kind) = self.parse_atom(&tok);
                (atom, if number_dot { AtomKind::Number } else { kind })
            };
            if self.failed() {
                break;
            }

            let mut sub: Option<String> = None;
            let mut sup: Option<String> = None;
            while !self.failed() {
                let is_sub = match self.peek().kind {
                    TokKind::Sub => true,
                    TokKind::Sup => false,
                    _ => break,
                };
                if (if is_sub { &sub } else { &sup }).is_some() {
                    // 같은 첨자가 두 번(x_1_2) — LaTeX 에서도 오류다.
                    self.fail(EqnError::Syntax);
                    break;
                }
                self.next();
                let arg = self.parse_arg();
                if is_sub {
                    sub = Some(arg);
                } else {
                    sup = Some(arg);
                }
            }
            if self.failed() {
                break;
            }
            if kind == AtomKind::None {
                continue;
            }

            let has_scripts = sub.is_some() || sup.is_some();
            let term = match (&sub, &sup) {
                // 한컴 예제 2.3 의 꼴 — 아래·위 끝이 연산자 위아래에 놓인다.
                (Some(s), Some(p)) if kind == AtomKind::BigOp => format!("{atom} from {{{s}}} to {{{p}}}"),
                _ if has_scripts => {
                    let mut t = wrap_base(&atom);
                    if let Some(s) = &sub {
                        t.push_str(&format!("_{{{s}}}"));
                    }
                    if let Some(p) = &sup {
                        t.push_str(&format!("^{{{p}}}"));
                    }
                    t
                }
                _ => atom,
            };

            let is_number = kind == AtomKind::Number && !has_scripts;
            match terms.last_mut() {
                Some(last) if is_number && prev_number => last.push_str(&term),
                _ => terms.push(term),
            }
            prev_number = is_number;
        }

        terms.join(" ")
    }
}

/// 옮긴 스크립트에서 줄(`#`)마다 바깥 `&` 가 몇 개인지 — 그중 가장 많은 수. 중괄호 묶음 안의 것은
/// 안쪽 행렬의 칸이고, 따옴표 안의 것은 글자라 세지 않는다.
fn max_row_amps(script: &str) -> usize {
    let mut max = 0;
    let mut depth = 0i32;
    let mut in_quote = false;
    let mut row = 0;

    for c in script.chars() {
        if c == '"' {
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            continue;
        }
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            '&' if depth == 0 => {
                row += 1;
                max = max.max(row);
            }
            '#' if depth == 0 => row = 0,
            _ => {}
        }
    }
    max
}

/// 첨자를 붙일 바탕 — 빈칸을 품으면 묶어야 첨자가 전체에 붙는다. 이미 한 묶음이면 그대로.
fn wrap_base(atom: &str) -> String {
    if !atom.contains(' ') {
        return atom.to_string();
    }
    if atom.starts_with('{') && atom.ends_with('}') {
        // 첫 「{」 의 짝이 마지막 글자인가 — 「{a} over {b}」 처럼 둘로 나뉜 것은 다시 묶는다.
        let mut depth = 0i32;
        let mut matched = None;
        for (i, c) in atom.char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        matched = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        if matched == Some(atom.len() - 1) {
            return atom.to_string();
        }
    }
    format!("{{{atom}}}")
}

struct Tables {
    /// 이름 하나가 글자 하나로 가는 것 — 그리스 문자·연산/관계·화살표·점·함수 이름.
    symbols: HashMap<&'static str, &'static str>,
    /// 글자 장식(`\hat` → `hat`).
    decorations: HashMap<&'static str, &'static str>,
    /// 큰 연산자(`\sum` → `sum`). 첨자를 FROM/TO 로 받는다.
    big_ops: HashMap<&'static str, &'static str>,
    /// 행렬·정렬 환경(`pmatrix` → `pmatrix`).
    envs: HashMap<&'static str, &'static str>,
}

pub(crate) type Pairs = &'static [(&'static str, &'static str)];

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let map = |groups: &[Pairs]| -> HashMap<&'static str, &'static str> {
            let mut m = HashMap::new();
            for &(k, v) in groups.iter().flat_map(|p| p.iter()) {
                let old = m.insert(k, v);
                debug_assert!(old.is_none(), "명령표 중복: {k}");
            }
            m
        };
        Tables {
            symbols: map(&[GREEK, OPERATORS, MISC, ARROWS, FUNCTIONS, SPACES, UNICODE_ONLY]),
            decorations: map(&[DECORATIONS]),
            big_ops: map(&[BIG_OPS]),
            envs: map(&[ENVS]),
        }
    })
}

/// 그리스 문자 — 명세 1.2.4.1·1.2.4.2. 대문자는 첫 글자만 대문자(Gamma).
pub(crate) const GREEK: Pairs = &[
    ("alpha", "alpha"), ("beta", "beta"), ("gamma", "gamma"), ("delta", "delta"), ("epsilon", "epsilon"),
    ("varepsilon", "varepsilon"), ("zeta", "zeta"), ("eta", "eta"), ("theta", "theta"), ("vartheta", "vartheta"),
    ("iota", "iota"), ("kappa", "kappa"), ("lambda", "lambda"), ("mu", "mu"), ("nu", "nu"), ("xi", "xi"),
    ("omicron", "omicron"), ("pi", "pi"), ("varpi", "varpi"), ("rho", "rho"), ("sigma", "sigma"),
    ("varsigma", "varsigma"), ("tau", "tau"), ("upsilon", "upsilon"), ("phi", "phi"), ("varphi", "varphi"),
    ("chi", "chi"), ("psi", "psi"), ("omega", "omega"),
    ("Gamma", "Gamma"), ("Delta", "Delta"), ("Theta", "Theta"), ("Lambda", "Lambda"), ("Xi", "Xi"), ("Pi", "Pi"),
    ("Sigma", "Sigma"), ("Upsilon", "Upsilon"), ("Phi", "Phi"), ("Psi", "Psi"), ("Omega", "Omega"),
];

/// 연산·관계·논리 — 명세 1.2.4.4·1.2.4.3. ★`\cup`·`\cap` 은 이항 연산이라 SMALL 꼴(예제 2.2 앞의 표).
pub(crate) const OPERATORS: Pairs = &[
    ("times", "times"), ("div", "DIV"), ("pm", "PLUSMINUS"), ("mp", "MINUSPLUS"),
    ("le", "LEQ"), ("leq", "LEQ"), ("leqslant", "LEQ"), ("ge", "GEQ"), ("geq", "GEQ"), ("geqslant", "GEQ"),
    ("ne", "!="), ("neq", "!="), ("approx", "APPROX"), ("sim", "SIM"), ("simeq", "SIMEQ"), ("cong", "CONG"),
    ("equiv", "EQUIV"), ("asymp", "ASYMP"), ("doteq", "DOTEQ"), ("propto", "PROPTO"),
    ("ll", "<<"), ("gg", ">>"), ("lll", "LLL"), ("ggg", ">>>"), ("prec", "PREC"), ("succ", "SUCC"),
    ("in", "IN"), ("notin", "notin"), ("ni", "OWNS"), ("owns", "OWNS"),
    ("subset", "SUBSET"), ("supset", "SUPSET"), ("subseteq", "SUBSETEQ"), ("supseteq", "SUPSETEQ"),
    ("sqsubset", "SQSUBSET"), ("sqsupset", "SQSUPSET"), ("sqsubseteq", "SQSUBSETEQ"), ("sqsupseteq", "SQSUPSETEQ"),
    ("cup", "SMALLUNION"), ("cap", "SMALLINTER"), ("sqcup", "SQCUP"), ("sqcap", "SQCAP"), ("uplus", "UPLUS"),
    ("oplus", "OPLUS"), ("ominus", "OMINUS"), ("otimes", "OTIMES"), ("odot", "ODOT"), ("oslash", "OSLASH"),
    ("vee", "VEE"), ("lor", "VEE"), ("wedge", "WEDGE"), ("land", "WEDGE"),
    ("circ", "CIRC"), ("bullet", "BULLET"), ("ast", "AST"), ("star", "STAR"), ("bigcirc", "BIGCIRC"),
    ("emptyset", "EMPTYSET"), ("varnothing", "EMPTYSET"), ("therefore", "THEREFORE"), ("because", "BECAUSE"),
    ("exists", "EXIST"), ("forall", "FORALL"), ("partial", "PARTIAL"), ("infty", "inf"), ("prime", "prime"),
    ("neg", "LNOT"), ("lnot", "LNOT"), ("not", "not"),
];

/// 기타 기호 — 명세 1.2.4.6·1.2.4.2(ALEPH 등).
pub(crate) const MISC: Pairs = &[
    ("aleph", "ALEPH"), ("hbar", "HBAR"), ("imath", "IMATH"), ("jmath", "JMATH"), ("ell", "ELL"), ("wp", "WP"),
    ("Im", "image"), ("Re", "REIMAGE"), ("angle", "ANGLE"), ("measuredangle", "MSANGLE"), ("triangle", "TRIANGLE"),
    ("bot", "BOT"), ("perp", "BOT"), ("top", "TOP"), ("vdash", "VDASH"), ("dashv", "HLEFT"), ("models", "MODELS"),
    ("dagger", "DAGGER"), ("ddagger", "DDAGGER"), ("diamond", "DIAMOND"),
    ("cdots", "cdots"), ("ldots", "LDOTS"), ("dots", "LDOTS"), ("vdots", "VDOTS"), ("ddots", "DDOTS"),
    ("mid", "|"), ("vert", "|"), ("Vert", "VERT"), ("|", "VERT"), ("lvert", "|"), ("rvert", "|"), ("lVert", "VERT"),
    ("rVert", "VERT"), ("{", "LBRACE"), ("}", "RBRACE"), ("%", "%"), ("colon", ":"),
];

/// 화살표 — 명세 1.2.4.5. ★대소문자가 뜻을 가른다(rarrow → · RARROW ⇒). → 는 예제 2.5 의 「->」.
pub(crate) const ARROWS: Pairs = &[
    ("to", "->"), ("rightarrow", "->"), ("leftarrow", "larrow"), ("gets", "larrow"),
    ("uparrow", "uparrow"), ("downarrow", "downarrow"), ("leftrightarrow", "lrarrow"), ("updownarrow", "udarrow"),
    ("Rightarrow", "RARROW"), ("implies", "RARROW"), ("Leftarrow", "LARROW"), ("Uparrow", "UPARROW"),
    ("Downarrow", "DOWNARROW"), ("Leftrightarrow", "LRARROW"), ("iff", "LRARROW"), ("Updownarrow", "UDARROW"),
    ("nwarrow", "nwarrow"), ("nearrow", "nearrow"), ("swarrow", "swarrow"), ("searrow", "searrow"),
    ("mapsto", "mapsto"), ("hookleftarrow", "hookleft"), ("hookrightarrow", "hookright"),
];

/// 함수 이름 — 명세 1.1.3 의 기본 함수·예약어. 한컴이 스스로 로만체로 쓴다.
/// ★`\sup`·`\inf` 는 이름 그대로 넣지 않는다 — 한컴에서 sup 은 위 첨자, inf 는 ∞ 다. 따옴표 글자로 박는다.
pub(crate) const FUNCTIONS: Pairs = &[
    ("sin", "sin"), ("cos", "cos"), ("tan", "tan"), ("cot", "cot"), ("sec", "sec"), ("csc", "csc"),
    ("arcsin", "arcsin"), ("arccos", "arccos"), ("arctan", "arctan"), ("sinh", "sinh"), ("cosh", "cosh"),
    ("tanh", "tanh"), ("coth", "coth"), ("log", "log"), ("ln", "ln"), ("lg", "lg"), ("exp", "exp"), ("det", "det"),
    ("gcd", "gcd"), ("max", "max"), ("min", "min"), ("arg", "arg"), ("deg", "deg"), ("dim", "dim"), ("hom", "hom"),
    ("ker", "ker"), ("Pr", "Pr"), ("lim", "lim"), ("bmod", "mod"), ("mod", "mod"),
    ("sup", "{rm \"sup\" it}"), ("inf", "{rm \"inf\" it}"), ("limsup", "{rm \"lim sup\" it}"),
    ("liminf", "{rm \"lim inf\" it}"),
];

/// 빈칸 — 명세 1.1.2.7(`~` 정상 빈칸, 역따옴표 1/4 빈칸).
pub(crate) const SPACES: Pairs = &[
    (",", "`"), (":", "`"), (">", "`"), (";", "~"), (" ", "~"), ("quad", "~~"), ("qquad", "~~~~"),
];

/// ★한컴 명세에 명령이 없는 것 — 이름을 짐작하지 않고 유니코드 글자를 넣는다.
pub(crate) const UNICODE_ONLY: Pairs = &[
    ("cdot", "·"), ("nabla", "∇"), ("langle", "⟨"), ("rangle", "⟩"), ("lfloor", "⌊"), ("rfloor", "⌋"),
    ("lceil", "⌈"), ("rceil", "⌉"), ("setminus", "∖"), ("parallel", "∥"), ("square", "□"), ("degree", "DEG"),
];

/// 글자 장식 — 명세 1.2.1.
pub(crate) const DECORATIONS: Pairs = &[
    ("hat", "hat"), ("widehat", "hat"), ("check", "check"), ("tilde", "tilde"), ("widetilde", "tilde"),
    ("acute", "acute"), ("grave", "grave"), ("dot", "dot"), ("ddot", "ddot"), ("bar", "bar"), ("overline", "bar"),
    ("vec", "vec"), ("overrightarrow", "vec"), ("underline", "under"),
];

/// 큰 연산자 — 명세 1.2(INT·OINT·SUM·PROD·UNION·INTER)·1.2.2(DINT·TINT).
pub(crate) const BIG_OPS: Pairs = &[
    ("sum", "sum"), ("prod", "prod"), ("coprod", "COPROD"), ("int", "int"), ("iint", "dint"), ("iiint", "tint"),
    ("oint", "oint"), ("bigcup", "UNION"), ("bigcap", "INTER"),
];

/// 행렬(명세 1.2: MATRIX·PMATRIX·BMATRIX·DMATRIX·CASES)과 정렬 — 칸 맞춤 EQALIGN(줄마다 & 하나)·
/// 가운데 쌓기 PILE. 정렬 대응은 rhwp 수식 파서와 같다(aligned·align·split → EQALIGN).
pub(crate) const ENVS: Pairs = &[
    ("matrix", "matrix"), ("pmatrix", "pmatrix"), ("bmatrix", "bmatrix"), ("vmatrix", "dmatrix"), ("cases", "cases"),
    ("aligned", "eqalign"), ("align", "eqalign"), ("align*", "eqalign"), ("split", "eqalign"),
    ("gathered", "pile"), ("gather", "pile"), ("gather*", "pile"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_are_spaced_out() {
        assert_eq!(tex_to_hwp("abc").unwrap(), "a b c");
        // 숫자는 붙인다
        assert_eq!(tex_to_hwp("123x").unwrap(), "123 x");
    }

    #[test]
    fn unknown_command_fails_whole() {
        assert_eq!(tex_to_hwp("a + \\foo + b"), Err(EqnError::Unknown("\\foo".into())));
        // 첫 실패만 남는다
        assert_eq!(tex_to_hwp("\\foo \\bar{"), Err(EqnError::Unknown("\\foo".into())));
        assert_eq!(EqnError::Syntax.to_string(), "syntax");
    }

    #[test]
    fn empty_and_unbalanced_are_syntax() {
        assert_eq!(tex_to_hwp(""), Err(EqnError::Syntax));
        assert_eq!(tex_to_hwp("   "), Err(EqnError::Syntax));
        assert_eq!(tex_to_hwp("\\displaystyle"), Err(EqnError::Syntax));
        assert_eq!(tex_to_hwp("a}"), Err(EqnError::Syntax));
        assert_eq!(tex_to_hwp("x_1_2"), Err(EqnError::Syntax));
    }

    #[test]
    fn grammar_chars_fail() {
        assert_eq!(tex_to_hwp("a # b"), Err(EqnError::Unknown("#".into())));
        assert_eq!(tex_to_hwp("a \\\\ b"), Err(EqnError::Unknown("\\\\".into())));
    }

    #[test]
    fn surrogate_and_unicode_pass_through() {
        assert_eq!(tex_to_hwp("𝑥 × y").unwrap(), "𝑥 × y");
        assert_eq!(tex_to_hwp("\\left\\{ x \\right.").unwrap(), "LEFT LBRACE x RIGHT .");
    }

    #[test]
    fn wrap_base_rules() {
        assert_eq!(wrap_base("x"), "x");
        assert_eq!(wrap_base("{a b}"), "{a b}");
        assert_eq!(wrap_base("{a} over {b}"), "{{a} over {b}}");
        assert_eq!(max_row_amps("a & b # c & d & e"), 2);
        assert_eq!(max_row_amps("a & {b & c} \"&\""), 1);
    }
}
