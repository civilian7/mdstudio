//! 줄 단위 토큰화 — 델파이 `TTextEditorHighlighter.Next`·`TTextEditorParser.GetToken` 의 동작.
//!
//! 여러 줄 범위(블록 주석·문자열 …)는 줄 끝 상태(지금 범위)를 다음 줄로 넘긴다.

use std::ops::Range;

use crate::kind::TokenKind;
use crate::rules::{ABSOLUTE, Brk, CharSet, DEFAULT_DELIMS, Parser, RangeId, Rules, TokId, case_upper};

/// `TTextEditorHighlighter.FMaxLengthOfContinuousString`.
const MAX_CONTINUOUS: usize = 500;

/// 줄 하나의 글자와 각 글자의 바이트 위치(끝에 줄 길이 하나 더).
struct Line<'a> {
    chars: &'a [char],
}

impl Line<'_> {
    /// 델파이 `PChar` 처럼 끝 너머는 NUL.
    #[inline]
    fn at(&self, i: usize) -> char {
        self.chars.get(i).copied().unwrap_or('\0')
    }
}

fn is_rtl(c: char, allow_space: bool) -> bool {
    match c as u32 {
        9 | 32 => allow_space,
        1424..=1791 | 1872..=1919 => true,
        _ => false,
    }
}

/// 강조 한 번의 상태. 줄을 넘어 이어진다.
pub(crate) struct Session<'r> {
    rules: &'r Rules,
    range: RangeId,
    /// 범위마다 지금 닫는 토큰(델파이는 범위 객체의 `ClosingToken` 칸을 바꿔 쓴다).
    closing: Vec<Option<TokId>>,
    skip_ws: bool,
    all_delims: CharSet,
}

impl<'r> Session<'r> {
    pub(crate) fn new(rules: &'r Rules) -> Session<'r> {
        Session {
            rules,
            range: 0,
            closing: vec![None; rules.ranges.len()],
            skip_ws: false,
            all_delims: DEFAULT_DELIMS.union(ABSOLUTE),
        }
    }

    fn parent(&self, r: RangeId) -> RangeId {
        self.rules.ranges[r].parent
    }

    /// 줄 하나를 토큰화해 `(글자 범위, 종류)` 를 `out` 에 더한다(줄 안 글자 색인).
    pub(crate) fn line(&mut self, chars: &[char], out: &mut Vec<(Range<usize>, TokenKind)>) {
        let rules: &'r Rules = self.rules;
        let line = Line { chars };
        let mut run = 0usize;
        let mut bol = true;
        let mut prev_eol = false;
        // 무한 반복 방지(모든 걸음이 나아가거나 줄을 끝내지만 한 번 더 막는다)
        let mut guard = chars.len() * 4 + 16;
        loop {
            if guard == 0 {
                break;
            }
            guard -= 1;
            if prev_eol {
                while {
                    let r = &rules.ranges[self.range];
                    (r.close_on_eol || r.close_on_term) && self.range != 0
                } {
                    self.range = self.parent(self.range);
                }
                break;
            }
            // AlternativeClose: 지금 자리가 그 글로 시작하면 범위를 닫는다(글자는 먹지 않는다)
            {
                let r = &rules.ranges[self.range];
                if !r.alt_close.is_empty() {
                    for alt in &r.alt_close {
                        if alt.iter().enumerate().all(|(k, &c)| c != '\0' && line.at(run + k) == c) {
                            self.range = self.parent(self.range);
                            break;
                        }
                    }
                }
            }
            let token_pos = run;
            let close_parent = rules.ranges[self.range].close_parent;
            let c = line.at(run);
            {
                let r = &rules.ranges[self.range];
                if (!self.skip_ws && r.close_on_term && r.delimiters.has(c) && !(r.skip_ws && ABSOLUTE.has(c)))
                    || r.close_on_any_term
                {
                    self.range = self.parent(self.range);
                    if close_parent {
                        self.range = self.parent(self.range);
                    }
                }
            }
            let range = &rules.ranges[self.range];
            let slot = if (c as u32) <= 255 {
                let k = if range.case_sensitive { c } else { case_upper(c) };
                Some(k as usize)
            } else {
                match c {
                    'ç' | 'Ç' => Some('C' as usize),
                    'ı' | 'İ' => Some('I' as usize),
                    'ş' | 'Ş' => Some('S' as usize),
                    'ğ' | 'Ğ' => Some('G' as usize),
                    // ★델파이는 `SymbolList['a']` 를 쓴다 — 대소문자 구분 범위에서 a 로 시작하는
                    // 낱말·집합이 있으면 한글이 그 첫 글자로 걸리는 결함이라 기본 해석기로 둔다
                    _ => None,
                }
            };
            let code = slot.map(|s| range.symbols[s]).unwrap_or(0);
            let found = match code {
                0 => {
                    run += 1;
                    None
                }
                1 => {
                    if c != '\0' {
                        run += 1;
                    }
                    Some(range.delim_token)
                }
                n => self.trie_token(&line, &mut run, &range.parsers[n as usize - 2]),
            };
            let token = match found {
                None => {
                    let t = rules.ranges[self.range].default_token;
                    self.skip_ws = false;
                    if is_rtl(c, false) {
                        while is_rtl(line.at(run), true) {
                            run += 1;
                        }
                        while run > 1 && matches!(line.at(run - 1), '\t' | ' ') {
                            run -= 1;
                        }
                        run = run.max(token_pos + 1);
                    } else {
                        let r = &rules.ranges[self.range];
                        let delims =
                            if r.use_delims_for_text { r.delimiters.union(CharSet::from_bytes(&[0])) } else { self.all_delims };
                        let start = run;
                        if run > 0 && line.at(run - 1) > '\u{1f}' {
                            while run - start < MAX_CONTINUOUS {
                                let ch = line.at(run);
                                let prev = line.at(run - 1);
                                if delims.has(ch) || ch <= '\u{1f}' || ((prev as u32 <= 255) != (ch as u32 <= 255)) {
                                    break;
                                }
                                run += 1;
                            }
                        }
                    }
                    t
                }
                Some(tok) => {
                    let mut tok = tok;
                    if self.closing[self.range] == Some(tok) {
                        self.range = self.parent(self.range);
                    } else if let Some(rule) = rules.tokens[tok].open_rule {
                        self.range = rule;
                        self.closing[rule] = rules.tokens[tok].closing;
                        let r = &rules.ranges[rule];
                        self.skip_ws = r.skip_ws_once;
                        if !r.allowed.is_empty() {
                            while r.allowed.has(line.at(run)) {
                                run += 1;
                            }
                            self.range = r.parent;
                        } else if (r.open_bol && !bol)
                            || (r.open_eol && line.at(run) != '\0')
                            || (r.close_required && !self.close_on_line(&line, run, rule))
                        {
                            self.range = r.parent;
                            tok = rules.ranges[self.range].default_token;
                        }
                    }
                    tok
                }
            };
            if run > token_pos {
                let kind = rules.token_kind(token);
                let end = run.min(chars.len());
                if end > token_pos && kind != TokenKind::Plain {
                    match out.last_mut() {
                        Some((last, k)) if *k == kind && last.end == token_pos => last.end = end,
                        _ => out.push((token_pos..end, kind)),
                    }
                }
            }
            if bol && run >= 1 && !ABSOLUTE.has(line.at(run - 1)) {
                bol = false;
            }
            if line.at(run) == '\0' {
                prev_eol = true;
            }
        }
    }

    /// `IsCloseTokenOnLine`: 이 줄 `run` 뒤에 범위를 닫는 글이 있는가(닫는 글이 없으면 참).
    fn close_on_line(&self, line: &Line<'_>, run: usize, rule: RangeId) -> bool {
        let Some(t) = self.closing[rule] else { return true };
        let sym = &self.rules.tokens[t].symbol;
        if sym.is_empty() {
            return true;
        }
        let n = line.chars.len();
        (run..n).any(|i| sym.iter().enumerate().all(|(k, &c)| line.at(i + k) == c))
    }

    /// `TTextEditorParser.GetToken`.
    fn trie_token(&self, line: &Line<'_>, run: &mut usize, parser: &Parser) -> Option<TokId> {
        let Parser { head, sets } = parser;
        let rules = self.rules;
        let range = &rules.ranges[self.range];
        let case = |c: char| if range.case_sensitive { c } else { case_upper(c) };
        let start = *run;
        if let Some(head) = *head {
            let mut cur = head;
            let mut next_pos = start;
            let mut start_node: Option<usize> = None;
            loop {
                if let Some(sn) = start_node.take() {
                    cur = sn;
                    *run = next_pos;
                }
                let mut find = rules.nodes[cur].token.map(|_| cur);
                let mut prev_pos = *run;
                while !rules.nodes[cur].next.is_empty() && line.at(*run) != '\0' {
                    *run += 1;
                    match rules.find_node(&rules.nodes[cur].next, case(line.at(*run))) {
                        None => {
                            *run -= 1;
                            break;
                        }
                        Some(n) => cur = n,
                    }
                    if rules.nodes[cur].token.is_some() {
                        find = Some(cur);
                        prev_pos = *run;
                    }
                    if start_node.is_none() && range.delimiters.has(rules.nodes[cur].ch) {
                        start_node = Some(cur);
                        next_pos = *run;
                    }
                }
                *run = prev_pos;
                let hit = find.and_then(|f| rules.nodes[f].token.map(|t| (f, t))).filter(|&(_, t)| {
                    let esc = rules.tokens[t].attr.and_then(|a| rules.attrs[a].escape);
                    !matches!(esc, Some(e) if start > 0 && line.at(start - 1) == e)
                });
                if let Some((f, t)) = hit {
                    if line.at(*run) != '\0' {
                        *run += 1;
                    }
                    if rules.nodes[f].brk == Brk::Any || range.delimiters.has(line.at(*run)) {
                        return Some(t);
                    }
                }
                if start_node.is_none() {
                    break;
                }
            }
        }
        let mut allowed = range.delimiters;
        for &s in sets {
            allowed = allowed.minus(rules.sets[s].chars);
        }
        for &s in sets {
            *run = start;
            let set = &rules.sets[s];
            let mut c;
            loop {
                *run += 1;
                c = line.at(*run);
                if !set.chars.has(c) || c == '\0' {
                    break;
                }
            }
            if allowed.has(c) {
                return Some(set.token);
            }
        }
        *run = start + 1;
        None
    }
}
