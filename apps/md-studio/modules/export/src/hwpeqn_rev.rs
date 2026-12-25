//! 한글(아래한글) **수식 스크립트 → LaTeX**(7차 C, `.hwp` 들여오기의 수식 개체용). [`crate::hwpeqn`](LaTeX → 한글)의 거꾸로.
//!
//! - 명령표는 [`crate::hwpeqn`] 의 표를 뒤집어 쓴다(같은 근거: 한컴 「한글 문서 파일 형식 - 수식」 rev 1.3 명령표).
//!   한 한글 이름에 LaTeX 이름이 여럿이면 표에서 먼저 나온 것(`LEQ` → `\le`).
//! - 구조: `A over B`·`A atop B`·`A choose B`(앞 항·뒤 항), `sup`/`^`·`sub`/`_`, `sqrt X`·`root N of X`, 장식(`hat X`…),
//!   `left( … right)`, 큰 연산자 `sum from A to B`(또는 `_`·`^`), `lim from X`, 행렬·정렬(`matrix{a&b#c&d}`·`cases`·`eqalign`·`pile`),
//!   글꼴 `rm`·`it`·`bold`(뒤 항 하나에만), 따옴표 글(`"…"` → `\text{…}`), 빈칸 `~`·`` ` ``.
//! - ★ **모르면 실패다**(같은 원칙): 표에 없는 이름이 명령처럼 쓰였거나(대문자 섞인 낱말·괄호 짝) 짝이 안 맞으면 `Err` — 부르는 쪽은
//!   원래 스크립트를 글 그대로 둔다. 소문자 낱말은 한컴도 낱자 변수로 그리므로 글자로 옮긴다(`abc` → `abc`).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::hwpeqn::{ARROWS, BIG_OPS, DECORATIONS, ENVS, EqnError, FUNCTIONS, GREEK, MISC, OPERATORS, Pairs, SPACES, UNICODE_ONLY};

struct Rev {
    /// 한글 이름(정확히) → LaTeX 명령 이름(앞 `\` 없음) 또는 글자
    symbols: HashMap<&'static str, String>,
    decorations: HashMap<&'static str, &'static str>,
    big_ops: HashMap<&'static str, &'static str>,
    envs: HashMap<&'static str, &'static str>,
}

fn rev() -> &'static Rev {
    static REV: OnceLock<Rev> = OnceLock::new();
    REV.get_or_init(|| {
        let mut symbols = HashMap::new();
        let groups: [Pairs; 6] = [GREEK, OPERATORS, MISC, ARROWS, FUNCTIONS, UNICODE_ONLY];
        for &(tex, hwp) in groups.iter().flat_map(|g| g.iter()) {
            // 함수 중 sup·inf 처럼 따옴표 글로 박은 것은 뒤집지 않는다(따옴표 글 규칙이 받는다)
            if hwp.contains('"') {
                continue;
            }
            // 유니코드 글자로 넣은 것(· ∇ …)도 글자 → 명령
            symbols.entry(hwp).or_insert(format!("\\{tex}"));
        }
        let first = |g: Pairs| {
            let mut m = HashMap::new();
            for &(tex, hwp) in g {
                m.entry(hwp).or_insert(tex);
            }
            m
        };
        let _ = SPACES;
        Rev { symbols, decorations: first(DECORATIONS), big_ops: first(BIG_OPS), envs: first(ENVS) }
    })
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Num(String),
    Quote(String),
    Open,
    Close,
    Sup,
    Sub,
    Amp,
    Hash,
    Space(&'static str),
    Ch(String),
}

fn lex(s: &str) -> Result<Vec<Tok>, EqnError> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_alphabetic() {
            let st = i;
            while i < cs.len() && cs[i].is_ascii_alphabetic() {
                i += 1;
            }
            out.push(Tok::Word(cs[st..i].iter().collect()));
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && cs.get(i + 1).is_some_and(char::is_ascii_digit)) {
            let st = i;
            while i < cs.len() && (cs[i].is_ascii_digit() || cs[i] == '.') {
                i += 1;
            }
            out.push(Tok::Num(cs[st..i].iter().collect()));
            continue;
        }
        if c == '"' {
            let st = i + 1;
            i += 1;
            while i < cs.len() && cs[i] != '"' {
                i += 1;
            }
            if i >= cs.len() {
                return Err(EqnError::Syntax);
            }
            out.push(Tok::Quote(cs[st..i].iter().collect()));
            i += 1;
            continue;
        }
        // 두·세 글자 연산자(표에 있는 것: "->", "!=", "<<", ">>", ">>>")
        let three: String = cs[i..(i + 3).min(cs.len())].iter().collect();
        let two: String = cs[i..(i + 2).min(cs.len())].iter().collect();
        if three == ">>>" {
            out.push(Tok::Ch(three));
            i += 3;
            continue;
        }
        if matches!(two.as_str(), "->" | "!=" | "<<" | ">>" | "<=" | ">=" | "==") {
            out.push(Tok::Ch(two));
            i += 2;
            continue;
        }
        out.push(match c {
            '{' => Tok::Open,
            '}' => Tok::Close,
            '^' => Tok::Sup,
            '_' => Tok::Sub,
            '&' => Tok::Amp,
            '#' => Tok::Hash,
            '~' => Tok::Space("\\ "),
            '`' => Tok::Space("\\,"),
            _ => Tok::Ch(c.to_string()),
        });
        i += 1;
    }
    Ok(out)
}

struct P {
    t: Vec<Tok>,
    pos: usize,
}

fn wl(t: &Tok) -> Option<String> {
    if let Tok::Word(w) = t { Some(w.to_ascii_lowercase()) } else { None }
}

impl P {
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.pos)
    }
    fn peek_word(&self) -> Option<String> {
        self.peek().and_then(wl)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.t.get(self.pos).cloned();
        self.pos += 1;
        t
    }

    /// 늘어놓기 — `}`·`&`·`#`·`right` 또는 끝에서 멈춤(멈춘 토큰은 먹지 않음).
    fn seq(&mut self) -> Result<String, EqnError> {
        let mut items: Vec<String> = Vec::new();
        loop {
            match self.peek() {
                None | Some(Tok::Close) | Some(Tok::Amp) | Some(Tok::Hash) => break,
                Some(Tok::Word(w)) if w.eq_ignore_ascii_case("right") => break,
                Some(Tok::Word(w)) if matches!(w.to_ascii_lowercase().as_str(), "over" | "atop" | "choose") => {
                    let op = w.to_ascii_lowercase();
                    self.pos += 1;
                    let a = items.pop().ok_or(EqnError::Syntax)?;
                    let b = self.term()?;
                    items.push(match op.as_str() {
                        "over" => format!("\\frac{{{a}}}{{{b}}}"),
                        "choose" => format!("\\binom{{{a}}}{{{b}}}"),
                        _ => format!("\\genfrac{{}}{{}}{{0pt}}{{}}{{{a}}}{{{b}}}"),
                    });
                }
                _ => {
                    let t = self.term()?;
                    if !t.is_empty() {
                        items.push(t);
                    }
                }
            }
        }
        Ok(join(&items))
    }

    /// 항 하나 + 뒤 첨자들.
    fn term(&mut self) -> Result<String, EqnError> {
        let mut base = self.atom()?;
        loop {
            let kind = match self.peek() {
                Some(Tok::Sup) => '^',
                Some(Tok::Sub) => '_',
                Some(Tok::Word(w)) if w.eq_ignore_ascii_case("sup") => '^',
                Some(Tok::Word(w)) if w.eq_ignore_ascii_case("sub") => '_',
                _ => break,
            };
            self.pos += 1;
            let arg = self.atom()?;
            base = format!("{}{kind}{{{arg}}}", if base.is_empty() { "{}".to_string() } else { base });
        }
        Ok(base)
    }

    fn group(&mut self) -> Result<String, EqnError> {
        // 이미 Open 을 먹었다
        let inner = self.seq()?;
        match self.next() {
            Some(Tok::Close) => Ok(inner),
            _ => Err(EqnError::Syntax),
        }
    }

    fn delim(&mut self) -> Result<String, EqnError> {
        Ok(match self.next().ok_or(EqnError::Syntax)? {
            Tok::Ch(c) if c == "." => ".".into(),
            Tok::Ch(c) if matches!(c.as_str(), "(" | ")" | "[" | "]" | "|" | "/") => c,
            Tok::Ch(c) if c == "<" => "\\langle".into(),
            Tok::Ch(c) if c == ">" => "\\rangle".into(),
            Tok::Word(w) => match w.to_ascii_uppercase().as_str() {
                "LBRACE" => "\\{".into(),
                "RBRACE" => "\\}".into(),
                "VERT" => "\\|".into(),
                "LANGLE" => "\\langle".into(),
                "RANGLE" => "\\rangle".into(),
                _ => return Err(EqnError::Unknown(w)),
            },
            Tok::Open => "\\{".into(),
            Tok::Close => "\\}".into(),
            t => return Err(EqnError::Unknown(format!("{t:?}"))),
        })
    }

    fn atom(&mut self) -> Result<String, EqnError> {
        let Some(t) = self.next() else { return Err(EqnError::Syntax) };
        match t {
            Tok::Open => Ok(format!("{{{}}}", self.group()?)),
            Tok::Num(n) => Ok(n),
            Tok::Quote(q) => Ok(if q.is_empty() { String::new() } else { format!("\\text{{{}}}", q.replace(['{', '}'], "")) }),
            Tok::Space(s) => Ok(s.to_string()),
            Tok::Ch(c) => {
                if let Some(v) = rev().symbols.get(c.as_str()) {
                    return Ok(v.clone());
                }
                Ok(match c.as_str() {
                    "<=" => "\\le".into(),
                    ">=" => "\\ge".into(),
                    "==" => "\\equiv".into(),
                    "%" => "\\%".into(),
                    "$" => "\\$".into(),
                    "\\" => return Err(EqnError::Unknown("\\".into())),
                    _ => c,
                })
            }
            Tok::Sup | Tok::Sub => {
                self.pos -= 1;
                Ok(String::new())
            }
            Tok::Close | Tok::Amp | Tok::Hash => Err(EqnError::Syntax),
            Tok::Word(w) => self.word(w),
        }
    }

    fn word(&mut self, w: String) -> Result<String, EqnError> {
        let r = rev();
        let lw = w.to_ascii_lowercase();
        match lw.as_str() {
            "sqrt" => return Ok(format!("\\sqrt{{{}}}", self.term_arg()?)),
            "root" => {
                let n = self.term_arg()?;
                if self.peek_word().as_deref() != Some("of") {
                    return Err(EqnError::Syntax);
                }
                self.pos += 1;
                return Ok(format!("\\sqrt[{n}]{{{}}}", self.term_arg()?));
            }
            "left" => {
                let open = self.delim()?;
                let inner = self.seq()?;
                if self.peek_word().as_deref() != Some("right") {
                    return Err(EqnError::Syntax);
                }
                self.pos += 1;
                let close = self.delim()?;
                return Ok(format!("\\left{open} {inner} \\right{close}"));
            }
            "rm" | "it" | "bold" | "bf" => {
                // 글꼴 모드 — 뒤 항 하나에만 건다(한컴은 묶음 끝까지지만 쓰는 꼴은 대개 `rm 낱말` 이다)
                if matches!(self.peek(), None | Some(Tok::Close)) {
                    return Ok(String::new());
                }
                let arg = self.atom()?;
                return Ok(match lw.as_str() {
                    "rm" if arg.starts_with("\\text{") => arg,
                    "rm" => format!("\\mathrm{{{arg}}}"),
                    "bold" | "bf" => format!("\\mathbf{{{arg}}}"),
                    _ => arg,
                });
            }
            "lim" | "liminf" | "limsup" => {
                let mut s = format!("\\{lw}");
                if self.peek_word().as_deref() == Some("from") {
                    self.pos += 1;
                    s = format!("{s}_{{{}}}", self.term_arg()?);
                }
                return Ok(s);
            }
            _ => {}
        }
        if let Some(env) = r.envs.get(lw.as_str()) {
            if self.next() != Some(Tok::Open) {
                return Err(EqnError::Syntax);
            }
            let mut rows: Vec<Vec<String>> = vec![vec![]];
            loop {
                let cell = self.seq()?;
                rows.last_mut().unwrap().push(cell);
                match self.next() {
                    Some(Tok::Amp) => {}
                    Some(Tok::Hash) => rows.push(vec![]),
                    Some(Tok::Close) => break,
                    _ => return Err(EqnError::Syntax),
                }
            }
            let body = rows.iter().map(|r| r.join(" & ")).collect::<Vec<_>>().join(" \\\\ ");
            return Ok(format!("\\begin{{{env}}} {body} \\end{{{env}}}"));
        }
        if let Some(op) = r.big_ops.get(lw.as_str()).or_else(|| r.big_ops.get(w.as_str())) {
            let mut s = format!("\\{op}");
            if self.peek_word().as_deref() == Some("from") {
                self.pos += 1;
                s = format!("{s}_{{{}}}", self.term_arg()?);
            }
            if self.peek_word().as_deref() == Some("to") {
                self.pos += 1;
                s = format!("{s}^{{{}}}", self.term_arg()?);
            }
            return Ok(s);
        }
        if let Some(d) = r.decorations.get(lw.as_str()) {
            let arg = self.term_arg()?;
            return Ok(if *d == "underline" { format!("\\underline{{{arg}}}") } else { format!("\\{d}{{{arg}}}") });
        }
        // 기호·함수: 정확한 이름 먼저(대소문자가 뜻을 가른다 — rarrow/RARROW), 다음 소문자·대문자 꼴
        if let Some(v) = r.symbols.get(w.as_str()).or_else(|| r.symbols.get(lw.as_str())).or_else(|| r.symbols.get(w.to_ascii_uppercase().as_str())) {
            return Ok(v.clone());
        }
        match lw.as_str() {
            "inf" | "infinity" => return Ok("\\infty".into()),
            "from" | "to" | "of" => return Err(EqnError::Syntax),
            _ => {}
        }
        // 소문자 낱말(또는 한 글자) = 낱자 변수 — 한컴도 글자로 그린다. 대문자가 섞인 두 글자 넘는 낱말은 모르는 명령으로 본다
        if w.len() == 1 || w.chars().all(|c| c.is_ascii_lowercase()) {
            return Ok(w);
        }
        Err(EqnError::Unknown(w))
    }

    /// 인자 하나 — 묶음이면 안쪽, 아니면 항.
    fn term_arg(&mut self) -> Result<String, EqnError> {
        if self.peek() == Some(&Tok::Open) {
            self.pos += 1;
            return self.group();
        }
        self.term()
    }
}

fn join(items: &[String]) -> String {
    let mut out = String::new();
    for it in items {
        // 앞이 \명령 이고 뒤가 글자로 시작하면 빈칸이 있어야 한다(\alpha x)
        if out.ends_with(|c: char| c.is_ascii_alphabetic()) && it.starts_with(|c: char| c.is_ascii_alphanumeric()) {
            out.push(' ');
        } else if !out.is_empty() && !out.ends_with(' ') && !it.starts_with(['^', '_']) {
            out.push(' ');
        }
        out.push_str(it);
    }
    out
}

/// 한글 수식 스크립트를 LaTeX 로(`$…$` 없이). 모르는 명령·짝 오류면 `Err`.
pub fn hwp_to_tex(script: &str) -> Result<String, EqnError> {
    let t = lex(script)?;
    if t.is_empty() {
        return Err(EqnError::Syntax);
    }
    let mut p = P { t, pos: 0 };
    let s = p.seq()?;
    if p.pos < p.t.len() {
        return Err(EqnError::Syntax);
    }
    Ok(s.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hwpeqn::tex_to_hwp;

    #[test]
    fn basics() {
        assert_eq!(hwp_to_tex("a over b").unwrap(), "\\frac{a}{b}");
        assert_eq!(hwp_to_tex("{x+1} over {2}").unwrap(), "\\frac{{x + 1}}{{2}}");
        assert_eq!(hwp_to_tex("x^2 + y sub 1").unwrap(), "x^{2} + y_{1}");
        assert_eq!(hwp_to_tex("sqrt {b^2 - 4ac}").unwrap(), "\\sqrt{b^{2} - 4 ac}");
        assert_eq!(hwp_to_tex("root 3 of x").unwrap(), "\\sqrt[3]{x}");
        assert_eq!(hwp_to_tex("sum from {i=1} to n i").unwrap(), "\\sum_{i = 1}^{n} i");
        assert_eq!(hwp_to_tex("alpha LEQ beta").unwrap(), "\\alpha \\le \\beta");
        assert_eq!(hwp_to_tex("LEFT ( x RIGHT )").unwrap(), "\\left( x \\right)");
        assert_eq!(hwp_to_tex("pmatrix{a&b#c&d}").unwrap(), "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}");
        assert_eq!(hwp_to_tex("rm \"km\"").unwrap(), "\\text{km}");
        assert_eq!(hwp_to_tex("lim from {x->0} f").unwrap(), "\\lim_{x \\to 0} f");
    }

    #[test]
    fn unknown_fails() {
        assert!(hwp_to_tex("FOOBAR x").is_err());
        assert!(hwp_to_tex("{a").is_err());
        assert!(hwp_to_tex("").is_err());
    }

    /// LaTeX → 한글 → LaTeX 가 뜻을 지킨다(다시 한글로 옮기면 같은 스크립트).
    #[test]
    fn round_trip_through_forward_converter() {
        for tex in ["\\frac{a}{b}", "x^{2}+y_{1}", "\\sqrt{x}", "\\sum_{i=1}^{n} i^{2}", "\\alpha \\leq \\beta", "\\left( x \\right)", "\\int_{0}^{1} f"] {
            let h = tex_to_hwp(tex).unwrap();
            let back = hwp_to_tex(&h).unwrap_or_else(|e| panic!("{tex} → {h}: {e}"));
            let norm = |s: &str| s.chars().filter(|c| !c.is_whitespace() && *c != '{' && *c != '}').collect::<String>();
            assert_eq!(norm(&tex_to_hwp(&back).unwrap()), norm(&h), "{tex} → {h} → {back}");
        }
    }
}
