//! 본문 문맥 메뉴가 쓰는 줄·블록 판정과 그 편집(2026-11-12, 「누른 자리에 맞는」 문맥 메뉴).
//!
//! - [`fence_at`]: 그 줄이 든 울타리 코드 블록(여는 줄·닫는 줄·언어·본문 범위).
//! - [`line_kind`]: 그 줄이 `#` 제목·목록 항목(글머리표·번호·할 일)·인용(`>`)·보통 문단 줄·빈 줄인지. 코드 블록 안·앞머리
//!   (front matter)면 늘 [`LineKind::Other`].
//! - [`section_range`]: 제목 줄에서 시작하는 절(다음 같은·높은 수준 제목 앞까지)의 바이트 범위.
//! - [`list_kind_edits`]: 목록 종류 바꾸기 — 누른 항목과 **같은 단계의 형제 항목 모두**(목록 하나)를 바꾼다. 번호는 1부터
//!   다시 매긴다. 이어지는 줄(항목에 딸린 줄)의 들여쓰기는 그대로 둔다.
//! - [`task_state`]·[`task_toggle_edit`]: 할 일 항목의 완료 여부와 그 상자 바꾸기(2026-11-13).
//! - [`unquote_edits`]: 인용 풀기 — 누른 줄이 든 인용 블록(이어진 `>` 줄들)에서 `>` 한 단계를 걷는다(2026-11-13).
//! - [`code_block_edit`]: 보통 문단(이어진 문단 줄들)을 울타리 코드 블록으로 감싼다(2026-11-13).
//!
//! 글은 `\n` 으로 나눈 줄이고(줄 끝 `\r` 은 줄 글에 남는다), 범위는 모두 글 전체의 바이트다.

use std::ops::Range;

use crate::indent::atx;
use crate::lines::{FenceStep, fence_steps};

/// 줄 시작 바이트들.
fn line_starts(lines: &[&str]) -> Vec<usize> {
    let mut starts = Vec::with_capacity(lines.len());
    let mut at = 0;
    for l in lines {
        starts.push(at);
        at += l.len() + 1;
    }
    starts
}

fn strip_cr(line: &str) -> &str {
    line.strip_suffix('\r').unwrap_or(line)
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// 울타리 코드 블록.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fence {
    /// 여는 줄 번호.
    pub open_line: usize,
    /// 닫는 줄 번호(닫히지 않았으면 `None` — 글 끝까지).
    pub close_line: Option<usize>,
    /// 언어(정보 문자열의 첫 낱말, 없으면 빈 글).
    pub lang: String,
    /// 언어 낱말의 바이트 범위(없으면 울타리 표식 바로 뒤의 빈 범위 — 넣을 자리).
    pub lang_range: Range<usize>,
    /// 본문(여는 줄 다음 줄 처음부터 닫는 줄 앞 줄 끝까지, 마지막 줄바꿈 제외)의 바이트 범위.
    pub body: Range<usize>,
}

/// 줄 `line` 이 든 울타리 코드 블록(여는 줄·닫는 줄 포함). 아니면 `None`.
pub fn fence_at(text: &str, line: usize) -> Option<Fence> {
    let lines: Vec<&str> = text.split('\n').collect();
    if line >= lines.len() {
        return None;
    }
    let steps = fence_steps(&lines);
    if !steps[line].1 {
        return None;
    }
    let open = (0..=line).rev().find(|&i| steps[i].0 == FenceStep::Open)?;
    let close = (open + 1..lines.len()).find(|&i| steps[i].0 == FenceStep::Close);
    if close.is_some_and(|c| c < line) {
        return None;
    }
    let starts = line_starts(&lines);
    // 정보 문자열: 앞 공백 · 표식 줄 · 공백 · 언어 낱말
    let opener = strip_cr(lines[open]);
    let indent = opener.len() - opener.trim_start_matches(' ').len();
    let marker = opener[indent..].chars().next().unwrap_or('`');
    let run_end = indent + opener[indent..].len() - opener[indent..].trim_start_matches(marker).len();
    let info_start = run_end + (opener[run_end..].len() - opener[run_end..].trim_start().len());
    let lang_len = opener[info_start..].find(char::is_whitespace).unwrap_or(opener.len() - info_start);
    let lang = opener[info_start..info_start + lang_len].to_string();
    let lang_range = if lang.is_empty() { starts[open] + run_end..starts[open] + run_end } else { starts[open] + info_start..starts[open] + info_start + lang_len };
    let body_start = if open + 1 < lines.len() { starts[open + 1] } else { text.len() };
    let body_end = match close {
        Some(c) if c > open + 1 => starts[c - 1] + strip_cr(lines[c - 1]).len(),
        Some(_) => body_start,
        None => text.len(),
    };
    Some(Fence { open_line: open, close_line: close, lang, lang_range, body: body_start..body_end.max(body_start) })
}

/// 목록 항목 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    /// `-`·`*`·`+`
    Bullet,
    /// `1.`·`1)`
    Numbered,
    /// `- [ ]`·`- [x]`(번호 할 일 `1. [ ]` 도)
    Task,
}

/// 줄 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// `#` 제목(단계 1~6).
    Heading(usize),
    /// 목록 항목 줄.
    ListItem(ListKind),
    /// 인용 줄(`>`로 시작, 앞 공백 3칸까지).
    Quote,
    /// 보통 문단 줄(제목·목록·인용·표·HTML·수식 블록·가로줄·링크 정의·들여 쓴 코드가 아닌 글 줄).
    Paragraph,
    /// 빈 줄(공백만 있는 줄 포함).
    Blank,
    /// 그 밖(코드 블록 안·앞머리·표 줄·HTML 줄·가로줄 …).
    Other,
}

/// 목록 항목 머리의 모양.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    /// 앞 공백(바이트).
    indent: usize,
    /// 표식(`-`, `3.` …)의 줄 안 바이트 범위.
    marker: Range<usize>,
    /// 번호 표식의 구분 글자(`.`·`)`), 글머리표면 `None`.
    delim: Option<char>,
    /// 할 일 상자 `[ ]`/`[x]` 의 줄 안 범위.
    task: Option<Range<usize>>,
    /// 내용이 시작하는 줄 안 바이트(표식·상자·뒤 공백 다음).
    content: usize,
}

fn parse_item(line: &str) -> Option<Item> {
    let line = strip_cr(line);
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    let t = &line[indent..];
    let (mlen, delim) = if t.starts_with(['-', '*', '+']) {
        (1, None)
    } else {
        let digits = t.len() - t.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 || digits > 9 {
            return None;
        }
        let d = t[digits..].chars().next().filter(|c| matches!(c, '.' | ')'))?;
        (digits + 1, Some(d))
    };
    let after = &t[mlen..];
    if !(after.is_empty() || after.starts_with([' ', '\t'])) {
        return None;
    }
    // 글머리표 줄 `---`·`***` 같은 가로줄은 항목이 아니다(`- ` 다음이 공백이므로 이미 걸러진다)
    let marker = indent..indent + mlen;
    let mut content = marker.end + (after.len() - after.trim_start_matches([' ', '\t']).len());
    let rest = &line[content..];
    let mut task = None;
    for b in ["[ ]", "[x]", "[X]"] {
        if let Some(r) = rest.strip_prefix(b)
            && (r.is_empty() || r.starts_with([' ', '\t']))
        {
            task = Some(content..content + 3);
            content += 3 + (r.len() - r.trim_start_matches([' ', '\t']).len());
            break;
        }
    }
    Some(Item { indent, marker, delim, task, content })
}

fn kind_of(item: &Item) -> ListKind {
    if item.task.is_some() {
        ListKind::Task
    } else if item.delim.is_some() {
        ListKind::Numbered
    } else {
        ListKind::Bullet
    }
}

/// 줄 `line` 의 종류(코드 블록 안·앞머리면 [`LineKind::Other`]).
pub fn line_kind(text: &str, line: usize) -> LineKind {
    let lines: Vec<&str> = text.split('\n').collect();
    if line >= lines.len() {
        return LineKind::Other;
    }
    Kinds::new(&lines).at(line)
}

/// 줄 종류 판정에 쓰는 글 전체 정보(울타리 걸음·앞머리 끝 줄).
struct Kinds<'a> {
    lines: &'a [&'a str],
    steps: Vec<(FenceStep, bool)>,
    /// 앞머리(`---` … `---`/`...`, `+++` … `+++`)의 닫는 줄.
    front_end: Option<usize>,
}

impl<'a> Kinds<'a> {
    fn new(lines: &'a [&'a str]) -> Self {
        let first = lines.first().map_or("", |l| strip_cr(l).trim_end());
        let front_end = match first {
            "---" => (1..lines.len()).find(|&i| matches!(strip_cr(lines[i]).trim_end(), "---" | "...")),
            "+++" => (1..lines.len()).find(|&i| strip_cr(lines[i]).trim_end() == "+++"),
            _ => None,
        };
        Self { lines, steps: fence_steps(lines), front_end }
    }

    fn code(&self, i: usize) -> bool {
        self.steps[i].1
    }

    fn at(&self, i: usize) -> LineKind {
        let l = self.lines[i];
        if self.code(i) || self.front_end.is_some_and(|e| i <= e) {
            return LineKind::Other;
        }
        if is_blank(l) {
            return LineKind::Blank;
        }
        if let Some((_, level)) = atx(l) {
            return LineKind::Heading(level);
        }
        if quote_marker(l).is_some() {
            return LineKind::Quote;
        }
        if let Some(item) = parse_item(l) {
            return LineKind::ListItem(kind_of(&item));
        }
        if plain_text_line(l) { LineKind::Paragraph } else { LineKind::Other }
    }
}

/// 인용 표식 `>`(앞 공백 3칸까지)과 그 뒤 공백 하나의 줄 안 범위.
fn quote_marker(line: &str) -> Option<Range<usize>> {
    let line = strip_cr(line);
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 || !line[indent..].starts_with('>') {
        return None;
    }
    let after = indent + 1;
    let end = if line[after..].starts_with([' ', '\t']) { after + 1 } else { after };
    Some(indent..end)
}

/// 보통 글 줄인가(문단에 들 수 있는 줄). 표 줄(`|`)·HTML(`<`)·수식 블록(`$$`)·가로줄/밑줄 제목(`---`·`===`)·
/// 링크·각주 정의(`[이름]: …`)·4칸 들여 쓴 코드·`:::` 블록은 아니다.
fn plain_text_line(line: &str) -> bool {
    let line = strip_cr(line);
    let lead_spaces = line.len() - line.trim_start_matches(' ').len();
    if lead_spaces >= 4 || line[lead_spaces..].starts_with('\t') {
        return false;
    }
    let t = line.trim();
    if t.starts_with(['|', '<']) || t.starts_with("$$") || t.starts_with(":::") {
        return false;
    }
    if t.chars().all(|c| matches!(c, '-' | '*' | '_' | '=' | ' ' | '\t')) {
        return false;
    }
    // 링크·각주 정의 `[이름]: 주소`
    if t.starts_with('[')
        && let Some(close) = t.find("]:")
        && !t[1..close].contains(']')
    {
        return false;
    }
    true
}

/// 할 일 항목 줄 `line` 의 완료 여부(`[x]`·`[X]` = 완료). 할 일 항목이 아니면 `None`.
pub fn task_state(text: &str, line: usize) -> Option<bool> {
    let (l, task) = task_box(text, line)?;
    Some(&l[task] != "[ ]")
}

fn task_box(text: &str, line: usize) -> Option<(&str, Range<usize>)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let l = *lines.get(line)?;
    if fence_steps(&lines)[line].1 {
        return None;
    }
    let task = parse_item(l)?.task?;
    Some((l, task))
}

/// 할 일 상자 바꾸기: `[ ]` ↔ `[x]`(상자 안 한 글자만 바꾼다). 할 일 항목이 아니면 `None`.
pub fn task_toggle_edit(text: &str, line: usize) -> Option<(Range<usize>, String)> {
    let (l, task) = task_box(text, line)?;
    let start = text.split('\n').take(line).map(|l| l.len() + 1).sum::<usize>() + task.start + 1;
    let new = if &l[task] == "[ ]" { "x" } else { " " };
    Some((start..start + 1, new.to_string()))
}

/// 인용 풀기: 줄 `line` 이 든 인용 블록(위아래로 이어진 `>` 줄들 — 빈 줄·다른 줄에서 멈춘다)의 줄마다 `>` 한 단계와 그 뒤
/// 공백 하나를 걷는다(앞 공백은 둔다, 겹 인용 `>>` 은 한 단계만). 인용 줄이 아니면 빈 벡터.
pub fn unquote_edits(text: &str, line: usize) -> Vec<(Range<usize>, String)> {
    let lines: Vec<&str> = text.split('\n').collect();
    if line >= lines.len() {
        return Vec::new();
    }
    let kinds = Kinds::new(&lines);
    let quote = |i: usize| kinds.at(i) == LineKind::Quote;
    if !quote(line) {
        return Vec::new();
    }
    let mut first = line;
    while first > 0 && quote(first - 1) {
        first -= 1;
    }
    let mut last = line;
    while last + 1 < lines.len() && quote(last + 1) {
        last += 1;
    }
    let starts = line_starts(&lines);
    (first..=last)
        .filter_map(|i| quote_marker(lines[i]).map(|r| (starts[i] + r.start..starts[i] + r.end, String::new())))
        .collect()
}

/// 줄 `line` 이 든 보통 문단(위아래로 이어진 [`LineKind::Paragraph`] 줄들)의 첫 줄·끝 줄. 문단 줄이 아니면 `None`.
pub fn paragraph_lines(text: &str, line: usize) -> Option<(usize, usize)> {
    let lines: Vec<&str> = text.split('\n').collect();
    if line >= lines.len() {
        return None;
    }
    let kinds = Kinds::new(&lines);
    let para = |i: usize| kinds.at(i) == LineKind::Paragraph;
    if !para(line) {
        return None;
    }
    let mut first = line;
    while first > 0 && para(first - 1) {
        first -= 1;
    }
    let mut last = line;
    while last + 1 < lines.len() && para(last + 1) {
        last += 1;
    }
    Some((first, last))
}

/// 코드 블록으로: 줄 `line` 이 든 보통 문단을 ```` ``` ```` 울타리로 감싸는 편집과 새 캐럿(여는 울타리 끝 — 바로 언어를
/// 칠 수 있다). 줄 끝은 그 글의 줄 끝(`\r\n`/`\n`)을 따른다. 문단 줄이 아니면 `None`.
pub fn code_block_edit(text: &str, line: usize) -> Option<(Range<usize>, String, usize)> {
    let (first, last) = paragraph_lines(text, line)?;
    let lines: Vec<&str> = text.split('\n').collect();
    let starts = line_starts(&lines);
    let nl = if lines[first].ends_with('\r') { "\r\n" } else { "\n" };
    let start = starts[first];
    let end = starts[last] + strip_cr(lines[last]).len();
    let new = format!("```{nl}{}{nl}```", &text[start..end]);
    Some((start..end, new, start + 3))
}

/// 제목 줄 `line` 의 절: 그 줄 처음부터 다음 같은·높은 수준 제목 줄 처음(없으면 글 끝)까지. 제목 줄이 아니면 `None`.
pub fn section_range(text: &str, line: usize) -> Option<Range<usize>> {
    let lines: Vec<&str> = text.split('\n').collect();
    let steps = fence_steps(&lines);
    let code = |i: usize| steps[i].1;
    if line >= lines.len() || code(line) {
        return None;
    }
    let (_, level) = atx(lines[line])?;
    let starts = line_starts(&lines);
    let end = (line + 1..lines.len()).find(|&i| !code(i) && atx(lines[i]).is_some_and(|(_, l)| l <= level)).map_or(text.len(), |i| starts[i]);
    Some(starts[line]..end)
}

/// 목록 종류 바꾸기: 줄 `line` 의 항목과 같은 단계 형제 항목 모두를 `to` 로. 항목 줄이 아니거나 바꿀 것이 없으면 빈 벡터.
///
/// - 형제: 위아래로 가며 자기보다 덜 들여 쓴 줄(상위 항목·문단)을 만나기 전까지의, 같은 들여쓰기 항목들(빈 줄은 건넌다).
///   자기 들여쓰기가 0 이면 들여 쓰지 않은 목록 아닌 줄에서 멈춘다. 코드 블록 안 줄은 보지 않는다.
/// - 글머리표: 원래 글머리표 글자를 지키고 번호에서 오면 `-`. 번호: 원래 구분 글자(`.`/`)`)를 지키고 1부터. 할 일: `- [ ] `
///   (이미 할 일이면 상자 그대로). 할 일에서 다른 종류로 가면 상자를 뺀다.
pub fn list_kind_edits(text: &str, line: usize, to: ListKind) -> Vec<(Range<usize>, String)> {
    let lines: Vec<&str> = text.split('\n').collect();
    if line >= lines.len() {
        return Vec::new();
    }
    let steps = fence_steps(&lines);
    let code = |i: usize| steps[i].1;
    if code(line) {
        return Vec::new();
    }
    let Some(me) = parse_item(lines[line]) else { return Vec::new() };
    let mine = me.indent;
    let lead = |l: &str| l.len() - l.trim_start_matches([' ', '\t']).len();
    // 형제 범위를 넘는 줄인가(덜 들여 쓴 줄 — 들여쓰기 0 목록에서는 목록 아닌 줄)
    let stops = |i: usize| {
        let l = lines[i];
        if is_blank(l) || code(i) {
            return false;
        }
        let w = lead(l);
        w < mine || (mine == 0 && w == 0 && parse_item(l).is_none())
    };
    let mut first = line;
    while first > 0 && !stops(first - 1) {
        first -= 1;
    }
    let mut last = line;
    while last + 1 < lines.len() && !stops(last + 1) {
        last += 1;
    }
    let starts = line_starts(&lines);
    let mut number = 0usize;
    let mut edits = Vec::new();
    for i in first..=last {
        if code(i) {
            continue;
        }
        let Some(item) = parse_item(lines[i]) else { continue };
        if item.indent != mine {
            continue;
        }
        number += 1;
        let l = strip_cr(lines[i]);
        let indent = &l[..item.indent];
        let old_marker = &l[item.marker.clone()];
        let bullet = if item.delim.is_none() { old_marker } else { "-" };
        let prefix = match to {
            ListKind::Bullet => format!("{indent}{bullet} "),
            ListKind::Numbered => format!("{indent}{number}{} ", item.delim.or(me.delim).unwrap_or('.')),
            ListKind::Task => {
                let b = item.task.clone().map_or("[ ]", |r| &l[r]);
                format!("{indent}{bullet} {b} ")
            }
        };
        // 내용이 없는 항목(`-`만)은 끝 공백을 남기지 않는다
        let prefix = if item.content >= l.len() { prefix.trim_end().to_string() } else { prefix };
        if l[..item.content] != prefix {
            edits.push((starts[i]..starts[i] + item.content, prefix));
        }
    }
    edits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edits::apply;

    #[test]
    fn fences_are_found_with_language_and_body() {
        let t = "앞\n\n```json  title=\"a\"\n{\"a\":1}\n[2]\n```\n뒤\n~~~\n코드\n";
        let f = fence_at(t, 3).expect("본문 줄");
        assert_eq!((f.open_line, f.close_line), (2, Some(5)));
        assert_eq!(f.lang, "json");
        assert_eq!(&t[f.lang_range.clone()], "json");
        assert_eq!(&t[f.body.clone()], "{\"a\":1}\n[2]");
        assert_eq!(fence_at(t, 2), Some(f.clone()), "여는 줄");
        assert_eq!(fence_at(t, 5), Some(f), "닫는 줄");
        assert_eq!(fence_at(t, 6), None);
        assert_eq!(fence_at(t, 0), None);
        // 닫히지 않은 울타리·언어 없음: 넣을 자리는 표식 바로 뒤
        let open = fence_at(t, 8).expect("닫히지 않은 블록");
        assert_eq!(open.close_line, None);
        assert_eq!(open.lang, "");
        assert_eq!(open.lang_range, t.find("~~~").unwrap() + 3..t.find("~~~").unwrap() + 3);
        assert_eq!(&t[open.body], "코드\n");
        // 빈 본문
        let e = "```\n```\n";
        assert_eq!(fence_at(e, 0).map(|f| f.body), Some(4..4));
    }

    #[test]
    fn line_kinds() {
        let t = "# 제목\n- 글머리\n3) 번호\n* [x] 할 일\n보통\n```\n# 주석\n- 코드\n```\n#붙음\n";
        assert_eq!(line_kind(t, 0), LineKind::Heading(1));
        assert_eq!(line_kind(t, 1), LineKind::ListItem(ListKind::Bullet));
        assert_eq!(line_kind(t, 2), LineKind::ListItem(ListKind::Numbered));
        assert_eq!(line_kind(t, 3), LineKind::ListItem(ListKind::Task));
        assert_eq!(line_kind(t, 4), LineKind::Paragraph);
        assert_eq!(line_kind(t, 6), LineKind::Other, "코드 블록 안 # 줄");
        assert_eq!(line_kind(t, 7), LineKind::Other, "코드 블록 안 - 줄");
        assert_eq!(line_kind(t, 9), LineKind::Paragraph, "# 뒤 공백 없음은 보통 글");
        assert_eq!(line_kind(t, 10), LineKind::Blank, "글 끝 빈 줄");
        assert_eq!(line_kind(t, 99), LineKind::Other);
    }

    #[test]
    fn quote_paragraph_blank_and_other_lines() {
        let t = "---\ntitle: 앞머리\n---\n\n> 인용\n   >> 겹 인용\n보통 글\r\n   \n| a | b |\n<div>\n$$\n***\n===\n[참조]: http://x\n    들여 쓴 코드\n:::note\n[링크](u) 로 시작하는 글\n";
        let k = |n: usize| line_kind(t, n);
        assert_eq!((k(0), k(1), k(2)), (LineKind::Other, LineKind::Other, LineKind::Other), "앞머리");
        assert_eq!(k(3), LineKind::Blank);
        assert_eq!((k(4), k(5)), (LineKind::Quote, LineKind::Quote));
        assert_eq!(k(6), LineKind::Paragraph, "CRLF 줄");
        assert_eq!(k(7), LineKind::Blank, "공백만 있는 줄");
        for n in 8..=15 {
            assert_eq!(k(n), LineKind::Other, "{n}: {:?}", t.split('\n').nth(n));
        }
        assert_eq!(k(16), LineKind::Paragraph, "링크로 시작해도 정의가 아니면 글");
        // 닫히지 않은 `---` 는 앞머리가 아니다(가로줄)
        assert_eq!(line_kind("---\n글\n", 1), LineKind::Paragraph);
    }

    #[test]
    fn task_boxes_toggle() {
        let t = "- [ ] 남음\n* [x] 끝남\n- 보통\n```\n- [ ] 코드\n```\n";
        assert_eq!((task_state(t, 0), task_state(t, 1), task_state(t, 2), task_state(t, 4)), (Some(false), Some(true), None, None));
        assert_eq!(apply(t, &[task_toggle_edit(t, 0).unwrap()]), t.replacen("- [ ] 남음", "- [x] 남음", 1));
        assert_eq!(apply(t, &[task_toggle_edit(t, 1).unwrap()]), t.replacen("* [x] 끝남", "* [ ] 끝남", 1));
        assert_eq!(task_toggle_edit(t, 2), None);
        assert_eq!(task_toggle_edit(t, 4), None, "코드 블록 안");
        assert_eq!(apply("1. [X] 번호\r\n", &[task_toggle_edit("1. [X] 번호\r\n", 0).unwrap()]), "1. [ ] 번호\r\n");
    }

    #[test]
    fn unquote_strips_one_level_of_the_whole_quote() {
        let t = "앞\n\n> 가\n>나\n  > > 다\n\n> 딴 인용\n";
        assert_eq!(apply(t, &unquote_edits(t, 3)), "앞\n\n가\n나\n  > 다\n\n> 딴 인용\n");
        assert!(unquote_edits(t, 0).is_empty(), "인용 줄이 아님");
        assert!(unquote_edits("```\n> 코드\n```\n", 1).is_empty(), "코드 블록 안");
    }

    #[test]
    fn paragraphs_become_code_blocks() {
        let t = "# 제목\n첫 줄\n둘째 줄\n\n- 목록\n";
        assert_eq!(paragraph_lines(t, 2), Some((1, 2)));
        let (r, new, caret) = code_block_edit(t, 1).unwrap();
        let out = apply(t, &[(r.clone(), new)]);
        assert_eq!(out, "# 제목\n```\n첫 줄\n둘째 줄\n```\n\n- 목록\n");
        assert_eq!(&out[..caret], "# 제목\n```", "캐럿은 여는 울타리 끝");
        assert_eq!(code_block_edit(t, 0), None, "제목 줄");
        assert_eq!(code_block_edit(t, 3), None, "빈 줄");
        let crlf = "글\r\n";
        let (r, new, _) = code_block_edit(crlf, 0).unwrap();
        assert_eq!(apply(crlf, &[(r, new)]), "```\r\n글\r\n```\r\n");
    }

    #[test]
    fn sections_stop_at_same_or_higher_heading() {
        let t = "# 가\n글\n## 나\n```\n# 코드\n```\n### 다\n## 라\n# 마\n";
        let at = |n: &str| t[..t.find(n).unwrap()].matches('\n').count();
        assert_eq!(&t[section_range(t, at("## 나")).unwrap()], "## 나\n```\n# 코드\n```\n### 다\n");
        assert_eq!(&t[section_range(t, at("# 가")).unwrap()], "# 가\n글\n## 나\n```\n# 코드\n```\n### 다\n## 라\n");
        assert_eq!(&t[section_range(t, at("# 마")).unwrap()], "# 마\n");
        assert_eq!(section_range(t, at("글")), None);
    }

    fn convert(t: &str, needle: &str, to: ListKind) -> String {
        let line = t[..t.find(needle).unwrap()].matches('\n').count();
        apply(t, &list_kind_edits(t, line, to))
    }

    #[test]
    fn list_kinds_convert_the_whole_list_level() {
        let t = "앞 문단\n\n- 가\n- 나\n  딸린 줄\n  1. 안쪽\n  2. 안쪽 둘\n- 다\n\n뒤 문단\n";
        assert_eq!(convert(t, "- 나", ListKind::Numbered), "앞 문단\n\n1. 가\n2. 나\n  딸린 줄\n  1. 안쪽\n  2. 안쪽 둘\n3. 다\n\n뒤 문단\n");
        assert_eq!(convert(t, "- 가", ListKind::Task), "앞 문단\n\n- [ ] 가\n- [ ] 나\n  딸린 줄\n  1. 안쪽\n  2. 안쪽 둘\n- [ ] 다\n\n뒤 문단\n");
        // 안쪽 목록만(바깥 항목은 그대로)
        assert_eq!(convert(t, "2. 안쪽", ListKind::Bullet), "앞 문단\n\n- 가\n- 나\n  딸린 줄\n  - 안쪽\n  - 안쪽 둘\n- 다\n\n뒤 문단\n");
        // 할 일 → 글머리표는 상자를 빼고, 체크 표시는 할 일끼리 지킨다
        let task = "* [x] 끝남\n* [ ] 남음\n";
        assert_eq!(convert(task, "남음", ListKind::Bullet), "* 끝남\n* 남음\n");
        assert_eq!(convert(task, "남음", ListKind::Numbered), "1. 끝남\n2. 남음\n");
        assert_eq!(convert(task, "남음", ListKind::Task), task, "같은 종류면 그대로");
        // 번호 → 글머리표·할 일, 구분 글자 지킴
        let num = "1) 하나\n7) 둘\n";
        assert_eq!(convert(num, "둘", ListKind::Numbered), "1) 하나\n2) 둘\n", "번호를 다시 매긴다");
        assert_eq!(convert(num, "하나", ListKind::Task), "- [ ] 하나\n- [ ] 둘\n");
        // 빈 줄을 사이에 둔 느슨한 목록도 한 목록, 다른 목록(문단 뒤)은 건드리지 않는다
        let loose = "- 가\n\n- 나\n\n문단\n\n- 딴 목록\n";
        assert_eq!(convert(loose, "나", ListKind::Numbered), "1. 가\n\n2. 나\n\n문단\n\n- 딴 목록\n");
        // CRLF·내용 없는 항목
        let crlf = "- 가\r\n-\r\n";
        assert_eq!(convert(crlf, "가", ListKind::Numbered), "1. 가\r\n2.\r\n");
        // 항목 줄이 아니면 아무것도 안 한다
        assert!(list_kind_edits(t, 0, ListKind::Bullet).is_empty());
    }
}
