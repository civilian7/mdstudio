// lumiStudio: 새 파일 (2026-11-02) — Pro*C `EXEC SQL … ;` 구간 찾기(`injection.exec-sql`, SQLStudio Pro*C 글 문서 안 SQL 색)
//! lumiStudio: the SQL statements embedded in Oracle Pro*C source.
//!
//! Pro*C puts SQL in C code as `EXEC SQL <statement> ;`. The C grammar cannot
//! parse those lines, so they cannot be captured by a query; this scans the
//! text instead (`#set! injection.exec-sql` on the captured root node):
//!
//! - C `//` / `/* */` comments, `"…"` / `'…'` literals and preprocessor lines
//!   (with `\` continuations) are skipped, so an `EXEC SQL` there is not one.
//! - `EXEC` (any case) followed by `SQL` starts a statement; it ends at the
//!   first `;` outside SQL quotes and comments. `EXEC SQL EXECUTE BEGIN|DECLARE`
//!   is a PL/SQL block that ends at `END-EXEC`.
//! - Each statement is one group of ranges (one SQL tree). A host variable
//!   `:name`, `:rec.field`, `:name:ind`, `:name INDICATOR :ind` takes part as
//!   its name only (`name`, `rec.field`), so the statement reads a value there.
//!
//! The application keeps its own, richer reader (`lumi_sqlassist::proc_c`);
//! this one only needs the ranges to color.

use gpui_base::input::RopeExt as _;
use ropey::Rope;
use std::ops::Range;

/// At most this many statements are returned (the caller caps the parses too).
const MAX_STATEMENTS: usize = 4096;

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b >= 0x80
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

fn ident_end(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && is_ident(b[i]) {
        i += 1;
    }
    i
}

fn word_at(b: &[u8], i: usize, word: &[u8]) -> bool {
    i + word.len() <= b.len()
        && b[i..i + word.len()].eq_ignore_ascii_case(word)
        && (i == 0 || !is_ident(b[i - 1]))
        && (i + word.len() == b.len() || !is_ident(b[i + word.len()]))
}

fn find(b: &[u8], from: usize, end: usize, pat: &[u8]) -> Option<usize> {
    if from >= end || pat.len() > end - from {
        return None;
    }
    (from..=end - pat.len()).find(|&i| &b[i..i + pat.len()] == pat)
}

/// Past whitespace and C / SQL comments.
fn skip_ws(b: &[u8], mut i: usize, end: usize) -> usize {
    loop {
        while i < end && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i + 1 < end && b[i] == b'/' && b[i + 1] == b'*' {
            i = find(b, i + 2, end, b"*/").map_or(end, |j| j + 2);
        } else if i + 1 < end && ((b[i] == b'-' && b[i + 1] == b'-') || (b[i] == b'/' && b[i + 1] == b'/')) {
            while i < end && b[i] != b'\n' {
                i += 1;
            }
        } else {
            return i;
        }
    }
}

/// Walk SQL from `from`: `f(i)` on every byte outside quotes and comments,
/// stopping when it returns `true`. Returns that byte, or `None` at `end`.
fn sql_walk(b: &[u8], from: usize, end: usize, mut f: impl FnMut(usize) -> bool) -> Option<usize> {
    let mut i = from;
    while i < end {
        match b[i] {
            b'\'' | b'"' => {
                let q = b[i];
                i += 1;
                while i < end {
                    if b[i] == q {
                        if i + 1 < end && b[i + 1] == q {
                            i += 2;
                            continue;
                        }
                        break;
                    }
                    i += 1;
                }
                i += 1;
            }
            b'-' if i + 1 < end && b[i + 1] == b'-' => {
                while i < end && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < end && b[i + 1] == b'/' => {
                while i < end && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < end && b[i + 1] == b'*' => {
                i = find(b, i + 2, end, b"*/").map_or(end, |j| j + 2);
            }
            _ => {
                if f(i) {
                    return Some(i);
                }
                i += 1;
            }
        }
    }
    None
}

/// The byte ranges of the SQL bodies of the `EXEC SQL` statements in `bytes`
/// (offsets inside `bytes`), one group per statement, host variables reduced
/// to their names.
pub(crate) fn exec_sql_byte_groups(b: &[u8]) -> Vec<Vec<Range<usize>>> {
    let n = b.len();
    let mut out = Vec::new();
    let mut line_start = true;
    let mut i = 0;
    while i < n && out.len() < MAX_STATEMENTS {
        let c = b[i];
        if c == b'\n' {
            line_start = true;
            i += 1;
            continue;
        }
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let at_line_start = std::mem::replace(&mut line_start, false);
        match c {
            b'/' if i + 1 < n && b[i + 1] == b'/' => {
                while i < n && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < n && b[i + 1] == b'*' => {
                i = find(b, i + 2, n, b"*/").map_or(n, |j| j + 2);
            }
            b'"' | b'\'' => {
                i += 1;
                while i < n && b[i] != c && b[i] != b'\n' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
            }
            b'#' if at_line_start => {
                let start = i;
                while i < n {
                    if b[i] == b'\n' {
                        let mut k = i;
                        while k > start && matches!(b[k - 1], b'\r' | b' ' | b'\t') {
                            k -= 1;
                        }
                        if k > start && b[k - 1] == b'\\' {
                            i += 1;
                            continue;
                        }
                        break;
                    }
                    i += 1;
                }
            }
            _ if is_ident_start(c) => {
                let e = ident_end(b, i);
                if word_at(b, i, b"EXEC") {
                    let k = skip_ws(b, e, n);
                    if word_at(b, k, b"SQL") {
                        let body = skip_ws(b, k + 3, n);
                        let (start, stop, next) = statement_body(b, body);
                        if stop > start {
                            out.push(host_split(b, start, stop));
                        }
                        i = next.max(e);
                        continue;
                    }
                }
                i = e;
            }
            _ => i += 1,
        }
    }
    out
}

/// (SQL start, SQL end, where scanning goes on) of the statement whose body
/// starts at `body`.
fn statement_body(b: &[u8], body: usize) -> (usize, usize, usize) {
    let n = b.len();
    if word_at(b, body, b"EXECUTE") {
        let k = skip_ws(b, body + 7, n);
        if word_at(b, k, b"BEGIN") || word_at(b, k, b"DECLARE") {
            let end_exec = sql_walk(b, k, n, |i| {
                word_at(b, i, b"END") && i + 8 <= n && b[i + 3] == b'-' && b[i + 4..i + 8].eq_ignore_ascii_case(b"EXEC")
            });
            return match end_exec {
                Some(e) => (k, trim_back(b, k, e), e + 8),
                None => (k, trim_back(b, k, n), n),
            };
        }
    }
    // `DECLARE c CURSOR [WITH HOLD] FOR <query>`: the SQL grammar reads the query.
    let mut body = body;
    if word_at(b, body, b"DECLARE") {
        let name = skip_ws(b, body + 7, n);
        let k = skip_ws(b, ident_end(b, name), n);
        if word_at(b, k, b"CURSOR") {
            let mut k = skip_ws(b, k + 6, n);
            for _ in 0..3 {
                if word_at(b, k, b"FOR") {
                    body = skip_ws(b, k + 3, n);
                    break;
                }
                k = skip_ws(b, ident_end(b, k), n);
            }
        }
    }
    match sql_walk(b, body, n, |i| b[i] == b';') {
        Some(semi) => (body, trim_back(b, body, semi), semi + 1),
        None => (body, trim_back(b, body, n), n),
    }
}

fn trim_back(b: &[u8], from: usize, mut end: usize) -> usize {
    while end > from && b[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    end
}

/// The SQL body split around host variables: `:name` → `name`, the colon and
/// an indicator (`:ind` or `INDICATOR :ind`) drop out, `[i]` too.
fn host_split(b: &[u8], start: usize, stop: usize) -> Vec<Range<usize>> {
    let mut pieces = Vec::new();
    let mut kept = start;
    let mut skip_to = 0;
    sql_walk(b, start, stop, |i| {
        if i < skip_to || b[i] != b':' {
            return false;
        }
        let prev = if i > start { b[i - 1] } else { b' ' };
        if prev == b':' || is_ident(prev) || i + 1 >= stop || !is_ident_start(b[i + 1]) {
            return false;
        }
        // name path: a.b, p->x (kept), [..] (dropped)
        let name_start = i + 1;
        let mut name_end = ident_end(b, name_start).min(stop);
        loop {
            if name_end + 1 < stop && b[name_end] == b'.' && is_ident_start(b[name_end + 1]) {
                name_end = ident_end(b, name_end + 1).min(stop);
            } else if name_end + 2 < stop && b[name_end] == b'-' && b[name_end + 1] == b'>' && is_ident_start(b[name_end + 2]) {
                name_end = ident_end(b, name_end + 2).min(stop);
            } else {
                break;
            }
        }
        let mut after = name_end;
        if after < stop && b[after] == b'[' {
            if let Some(close) = find(b, after, stop, b"]") {
                after = close + 1;
            }
        }
        if after + 1 < stop && b[after] == b':' && is_ident_start(b[after + 1]) {
            after = ident_end(b, after + 1).min(stop);
        } else {
            let k = skip_ws(b, after, stop);
            if word_at(b, k, b"INDICATOR") {
                let k2 = skip_ws(b, k + 9, stop);
                if k2 + 1 < stop && b[k2] == b':' && is_ident_start(b[k2 + 1]) {
                    after = ident_end(b, k2 + 1).min(stop);
                }
            }
        }
        if kept < i {
            pieces.push(kept..i);
        }
        pieces.push(name_start..name_end);
        kept = after;
        skip_to = after;
        false
    });
    if kept < stop {
        pieces.push(kept..stop);
    }
    pieces
}

/// [`exec_sql_byte_groups`] over `range` of `text`, as tree-sitter ranges.
pub(crate) fn exec_sql_ranges(text: &Rope, range: Range<usize>) -> Vec<Vec<tree_sitter::Range>> {
    let start = range.start.min(text.len());
    let end = range.end.min(text.len()).max(start);
    let mut bytes = Vec::with_capacity(end - start);
    for chunk in text.slice(start..end).chunks() {
        bytes.extend_from_slice(chunk.as_bytes());
    }
    // Most C files have no `EXEC`: skip the scan.
    if !bytes.windows(4).any(|w| w.eq_ignore_ascii_case(b"EXEC")) {
        return Vec::new();
    }
    exec_sql_byte_groups(&bytes)
        .into_iter()
        .map(|group| {
            let point = |offset: usize| {
                let p = text.offset_to_point(offset);
                tree_sitter::Point::new(p.row, p.column)
            };
            group
                .into_iter()
                .map(|r| tree_sitter::Range {
                    start_byte: start + r.start,
                    end_byte: start + r.end,
                    start_point: point(start + r.start),
                    end_point: point(start + r.end),
                })
                .collect()
        })
        .collect()
}

