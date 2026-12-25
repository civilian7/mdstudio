//! 파일 하나의 내용 찾기: 글로 해석한 뒤 `grep-searcher`가 줄을 찾고, 줄 안 일치 범위는 `grep-matcher`로 다시 센다.

use std::io::Read as _;
use std::path::Path;

use grep_matcher::Matcher as _;
use grep_regex::RegexMatcher;
use grep_searcher::sinks::Bytes;
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder};

use crate::text::{decode, preview};
use crate::{FileHit, LineHit, MAX_RANGES_PER_LINE, Ticket};

pub enum Outcome {
    /// (결과, 일치 수) — 남은 한도(`budget`)에서 멈췄을 수 있다
    Hit(FileHit, usize),
    NoMatch,
    /// 이진·너무 큼·못 읽음.
    Skipped,
    Cancelled,
}

pub fn searcher() -> Searcher {
    // 해석은 앞에서 끝냈다(UTF-8 조각을 넘긴다) — 이진 판단도 앞에서
    SearcherBuilder::new().line_number(true).binary_detection(BinaryDetection::none()).build()
}

fn read_limited(path: &Path, max: u64) -> Option<Vec<u8>> {
    let f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    if len > max {
        return None;
    }
    let mut buf = Vec::with_capacity(len as usize);
    // 읽는 사이 커졌어도 한도까지만
    f.take(max + 1).read_to_end(&mut buf).ok()?;
    (buf.len() as u64 <= max).then_some(buf)
}

pub fn search_file(
    path: &Path,
    matcher: &RegexMatcher,
    searcher: &mut Searcher,
    ticket: &Ticket,
    budget: usize,
    max_bytes: u64,
    multiline: bool,
) -> Outcome {
    if budget == 0 {
        return Outcome::NoMatch;
    }
    let Some(bytes) = read_limited(path, max_bytes) else { return Outcome::Skipped };
    let Some((text, encoding)) = decode(&bytes) else { return Outcome::Skipped };
    if multiline {
        return match search_multiline(&text, matcher, ticket, budget) {
            None => Outcome::Cancelled,
            Some((lines, _, _)) if lines.is_empty() => Outcome::NoMatch,
            Some((lines, count, _)) => Outcome::Hit(FileHit { path: path.to_path_buf(), encoding, lines }, count),
        };
    }
    let mut lines: Vec<LineHit> = Vec::new();
    let mut count = 0usize;
    let mut exhausted = false;
    let mut cancelled = false;
    let result = searcher.search_slice(
        matcher,
        text.as_bytes(),
        Bytes(|line_no, raw| {
            if ticket.is_cancelled() {
                cancelled = true;
                return Ok(false);
            }
            let mut end = raw.len();
            while end > 0 && matches!(raw[end - 1], b'\n' | b'\r') {
                end -= 1;
            }
            // 원래 글이 UTF-8 이므로 줄 경계(\n)에서 자른 조각도 UTF-8 이다
            let Ok(line) = std::str::from_utf8(&raw[..end]) else { return Ok(true) };
            let mut ranges = Vec::new();
            let _ = matcher.find_iter(line.as_bytes(), |m| {
                if !m.is_empty() {
                    ranges.push(m.start()..m.end());
                }
                ranges.len() < MAX_RANGES_PER_LINE
            });
            if ranges.is_empty() {
                return Ok(true);
            }
            let left = budget - count;
            if ranges.len() >= left {
                ranges.truncate(left);
                exhausted = true;
            }
            count += ranges.len();
            let column = line[..ranges[0].start].chars().count() + 1;
            let (text, shown, cut_start, cut_end) = preview(line, &ranges);
            lines.push(LineHit { line: line_no, column, preview: text, ranges: shown, line_ranges: ranges, cut_start, cut_end, first_end: None });
            Ok(!exhausted)
        }),
    );
    if cancelled {
        return Outcome::Cancelled;
    }
    if let Err(e) = result {
        log::debug!("내용 찾기 실패({}): {e}", path.display());
        return Outcome::Skipped;
    }
    if lines.is_empty() {
        return Outcome::NoMatch;
    }
    Outcome::Hit(FileHit { path: path.to_path_buf(), encoding, lines }, count)
}

/// 여러 줄 모드: 글 전체에서 일치를 찾아 **시작 줄**마다 묶는다. 줄 안 범위는 일치를 그 줄 끝에서 자른 것(줄을 넘는 부분은
/// 칠하지 않는다). 취소면 `None`, 아니면 (줄들, 일치 수, 한도를 다 썼다).
fn search_multiline(text: &str, matcher: &RegexMatcher, ticket: &Ticket, budget: usize) -> Option<(Vec<LineHit>, usize, bool)> {
    let bytes = text.as_bytes();
    let mut lines: Vec<LineHit> = Vec::new();
    // (줄 번호, 줄 시작, 줄 끝(줄 끝 문자 앞), 줄 안 범위, 첫 일치가 끝나는 (줄, 줄 안 바이트) — 시작 줄을 넘을 때만)
    type Cur = (u64, usize, usize, Vec<std::ops::Range<usize>>, Option<(u64, usize)>);
    let mut cur: Option<Cur> = None;
    let (mut line_no, mut line_start) = (1u64, 0usize);
    let (mut count, mut exhausted, mut cancelled) = (0usize, false, false);
    let flush = |cur: Option<Cur>, lines: &mut Vec<LineHit>| {
        let Some((no, a, b, ranges, first_end)) = cur else { return };
        let line = &text[a..b];
        let column = line[..ranges[0].start].chars().count() + 1;
        let (shown_text, shown, cut_start, cut_end) = preview(line, &ranges);
        lines.push(LineHit { line: no, column, preview: shown_text, ranges: shown, line_ranges: ranges, cut_start, cut_end, first_end });
    };
    let _ = matcher.find_iter(bytes, |m| {
        if ticket.is_cancelled() {
            cancelled = true;
            return false;
        }
        if m.is_empty() {
            return true;
        }
        // 시작 줄로 걸어간다(앞으로만, 글 전체를 한 번 훑는다)
        while let Some(nl) = memchr_nl(&bytes[line_start..m.start()]) {
            line_start += nl + 1;
            line_no += 1;
        }
        let line_end = match &cur {
            Some((no, _, end, _, _)) if *no == line_no => *end,
            _ => {
                let mut end = line_start + memchr_nl(&bytes[line_start..]).unwrap_or(bytes.len() - line_start);
                if end > line_start && bytes[end - 1] == b'\r' {
                    end -= 1;
                }
                end
            }
        };
        // 줄 끝 문자에서 시작한 일치(`\n…`)는 빈 범위 — 미리 보기는 칠하지 않고, 열면 그 줄을 고른다
        let start = m.start().min(line_end);
        let range = (start - line_start)..(m.end().min(line_end).max(start) - line_start);
        match &mut cur {
            Some((no, _, _, ranges, _)) if *no == line_no => {
                if ranges.len() < MAX_RANGES_PER_LINE {
                    ranges.push(range);
                }
            }
            _ => {
                flush(cur.take(), &mut lines);
                // 첫 일치가 시작 줄을 넘으면 끝 자리를 남긴다(열 때 끝까지 고른다)
                let first_end = (m.end() > line_end).then(|| {
                    let span = &bytes[line_start..m.end()];
                    let nls = span.iter().filter(|&&c| c == b'\n').count() as u64;
                    let last_start = span.iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1);
                    (line_no + nls, span.len() - last_start)
                });
                cur = Some((line_no, line_start, line_end, vec![range], first_end));
            }
        }
        count += 1;
        if count >= budget {
            exhausted = true;
            return false;
        }
        true
    });
    if cancelled {
        return None;
    }
    flush(cur, &mut lines);
    Some((lines, count, exhausted))
}

fn memchr_nl(b: &[u8]) -> Option<usize> {
    b.iter().position(|&c| c == b'\n')
}
