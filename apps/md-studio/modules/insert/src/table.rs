//! 마크다운 **파이프 표**를 읽고 다시 적는다(글자만 다룬다). 원본 `LumiMD.TableEdit`.
//!
//! 원본에서 가져온 규칙:
//! - **구분 행이 표의 증거다.** `|`가 있다고 표가 아니다(본문에 `|`를 쓴 문단도 흔하다).
//!   `---|:--:` 꼴 줄을 먼저 찾고 그 위 한 줄을 머리글로, 아래로 이어 간다.
//! - 표 찾기는 **캐럿 바로 아래 줄부터** 위로 훑는다(캐럿이 머리글이면 구분 행은 다음 줄이다).
//!   캐럿 **위쪽** 빈 줄에서만 끊는다(마지막 본문 줄에서도 표를 찾게).
//! - 칸 안의 `|`는 `\|`로 가리고 줄바꿈은 `<br>`. **다른 역슬래시는 건드리지 않는다**(다시 쓸 때마다 늘던 결함).
//!   푸는 쪽은 역슬래시를 다음 글자와 한 쌍으로 읽고 `\|`만 되돌린다.
//! - 칸 폭은 **한글 두 칸**으로 잰다. 구분 행은 최소 `---`. 압축(`padded=false`)은 모든 폭을 3 으로 보는 것뿐이다.
//! - 머리글(0행)은 지우지 않고, 마지막 한 열은 남긴다. 0 자리에 행을 끼우면 1 로 민다.
//! - 왕복은 항등이 아니다: 열기만 해서는 문서를 고치지 않는다(부르는 쪽이 전후를 견준다).

use crate::lines::{LineIndex, trim_cr};
use crate::width::display_width;

/// 열 정렬(구분 행의 `:` 자리).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    None,
    Left,
    Center,
    Right,
}

/// 파이프 표 하나. 첫 행이 머리글이고 늘 있다. `rows`는 직사각형으로 유지한다.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Table {
    pub rows: Vec<Vec<String>>,
    pub aligns: Vec<Align>,
}

/// 칸 원문으로 적기: `|` → `\|`, 줄바꿈 → `<br>`.
pub fn escape_cell(s: &str) -> String {
    s.replace('|', "\\|").replace("\r\n", "<br>").replace(['\n', '\r'], "<br>")
}

/// [`escape_cell`]의 반대: `\|`만 `|`로(역슬래시는 다음 글자와 한 쌍).
pub fn unescape_cell(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\'
            && let Some(&n) = it.peek()
        {
            if n != '|' {
                out.push(c);
            }
            out.push(n);
            it.next();
            continue;
        }
        out.push(c);
    }
    out
}

/// 줄 하나를 칸으로(가리지 않은 `|`에서만). 바깥 파이프가 만든 빈 칸은 뗀다. 칸은 앞뒤 공백을 걷는다.
pub fn split_row(line: &str) -> Vec<String> {
    let t = line.trim();
    let mut parts: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut it = t.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\'
            && let Some(&n) = it.peek()
        {
            cell.push(c);
            cell.push(n);
            it.next();
            continue;
        }
        if c == '|' {
            parts.push(std::mem::take(&mut cell));
            continue;
        }
        cell.push(c);
    }
    parts.push(cell);
    if parts.first().is_some_and(|p| p.trim().is_empty()) && t.starts_with('|') {
        parts.remove(0);
    }
    if parts.last().is_some_and(|p| p.trim().is_empty()) && t.ends_with('|') && !parts.is_empty() {
        parts.pop();
    }
    parts.into_iter().map(|p| p.trim().to_string()).collect()
}

fn parse_align_cell(cell: &str) -> Option<Align> {
    let t = cell.trim();
    if t.is_empty() {
        return None;
    }
    let left = t.starts_with(':');
    let right = t.ends_with(':');
    let mut core = t;
    if left {
        core = &core[1..];
    }
    if right && !core.is_empty() {
        core = &core[..core.len() - 1];
    }
    if core.is_empty() || !core.chars().all(|c| c == '-') {
        return None;
    }
    Some(match (left, right) {
        (true, true) => Align::Center,
        (true, false) => Align::Left,
        (false, true) => Align::Right,
        _ => Align::None,
    })
}

/// 표의 구분 행이면 열별 정렬.
pub fn delimiter_row(line: &str) -> Option<Vec<Align>> {
    let t = line.trim();
    if t.is_empty() || !t.contains('|') {
        return None;
    }
    let cells = split_row(t);
    if cells.is_empty() {
        return None;
    }
    cells.iter().map(|c| parse_align_cell(c)).collect()
}

fn is_body_row(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty() && t.contains('|')
}

/// `line`이 든 표 블록의 첫 줄·끝 줄(0부터). 원본 `MdFindTableBlock`.
pub fn find_block(lines: &[&str], line: usize) -> Option<(usize, usize)> {
    if lines.len() < 2 || line >= lines.len() {
        return None;
    }
    let start = (line + 1).min(lines.len() - 1);
    let mut d = start;
    while d >= 1 {
        if delimiter_row(lines[d]).is_none() {
            if d <= line && lines[d].trim().is_empty() {
                break;
            }
            d -= 1;
            continue;
        }
        if !is_body_row(lines[d - 1]) {
            d -= 1;
            continue;
        }
        let first = d - 1;
        let mut last = d;
        while last + 1 < lines.len() && is_body_row(lines[last + 1]) {
            if delimiter_row(lines[last + 1]).is_some() {
                break;
            }
            last += 1;
        }
        if line >= first && line <= last {
            return Some((first, last));
        }
        break;
    }
    None
}

/// 찾아 둔 블록을 표로 읽는다.
pub fn parse_table(lines: &[&str], first: usize, last: usize) -> Option<Table> {
    if last >= lines.len() || last < first + 1 {
        return None;
    }
    let aligns = delimiter_row(lines[first + 1])?;
    let mut rows = vec![split_row(lines[first])];
    for l in &lines[first + 2..=last] {
        rows.push(split_row(l));
    }
    let rows = rows.into_iter().map(|r| r.iter().map(|c| unescape_cell(c)).collect()).collect();
    let mut t = Table { rows, aligns };
    t.make_rect();
    Some(t)
}

/// 토큰을 채운 템플릿·스니펫 글의 표를 [`realign_tables`] 로 다시 맞추고 캐럿 자리(바이트)를 표시 글자로 지켜 옮긴다(표시가 든 표는
/// 그대로). 앱(메뉴·창·MCP)과 플러그인(`template.new`·`snippet.insert`)이 같은 이 함수를 쓴다.
pub fn realign_keep_caret(text: String, caret: Option<usize>) -> (String, Option<usize>) {
    const MARK: char = '\u{E000}';
    let Some(at) = caret.filter(|&c| c <= text.len() && text.is_char_boundary(c) && !text.contains(MARK)) else {
        return (realign_tables(&text, None), caret);
    };
    let marked = format!("{}{MARK}{}", &text[..at], &text[at..]);
    let out = realign_tables(&marked, Some(MARK));
    match out.find(MARK) {
        Some(i) => (out.replacen(MARK, "", 1), Some(i)),
        None => (text, caret),
    }
}

/// 글 안의 파이프 표를 다시 맞춘다(「표 맞추기」·기본 플러그인 「표 정렬」과 같은 규칙 — 가장 긴 칸에 맞춰 채우고 한글은 2칸).
/// 템플릿·스니펫의 토큰(`{{날짜}}` …)을 채우면 칸 길이가 바뀌어 세로 막대가 어긋나는 것을 바로잡는다(2026-11-14).
///
/// 건드리지 않는 것: 코드 울타리(```` ``` ````·`~~~`) 안, 들여 쓴 표(목록 안 등), 이미 압축 꼴(`|a|b|` — 맞추지 않기로 한 표),
/// `keep` 글자가 든 표(캐럿 표시를 넣어 둔 표 — 맞추면 표시를 뺀 뒤 한 칸 어긋난다). 줄바꿈은 LF 로 본다.
pub fn realign_tables(text: &str, keep: Option<char>) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let is_fence = |l: &str| l.trim_start().starts_with("```") || l.trim_start().starts_with("~~~");
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut fence: Option<&str> = None;
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        let lead = l.trim_start();
        if let Some(f) = fence {
            if lead.starts_with(f) {
                fence = None;
            }
            out.push(l.to_string());
            i += 1;
            continue;
        }
        if is_fence(l) {
            fence = Some(&lead[..3]);
            out.push(l.to_string());
            i += 1;
            continue;
        }
        if l.contains('|')
            && !l.starts_with([' ', '\t'])
            && let Some((first, last)) = find_block(&lines, i).filter(|(f, _)| *f == i)
            && let Some(table) = parse_table(&lines, first, last)
        {
            let block = &lines[first..=last];
            let source = block.join("\n");
            let touchable = !block.iter().any(|x| x.starts_with([' ', '\t']) || is_fence(x));
            // 맞춘 꼴로 적은 표만(구분 줄의 `----` 처럼 칸을 채운 흔적 또는 칸 끝 빈칸) — 압축 꼴로 적은 표는 그대로 둔다
            let padded = block[1].contains("----") || block.iter().any(|x| x.contains("  |"));
            if touchable && padded && keep.is_none_or(|k| !source.contains(k)) {
                out.extend(table.to_markdown(true).split('\n').map(str::to_string));
            } else {
                out.extend(block.iter().map(|x| x.to_string()));
            }
            i = last + 1;
            continue;
        }
        out.push(l.to_string());
        i += 1;
    }
    out.join("\n")
}

/// 표 블록의 위치(줄·바이트)와 읽은 표.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableAt {
    pub first_line: usize,
    pub last_line: usize,
    /// 블록 원문의 바이트 범위(끝 줄의 줄바꿈 제외).
    pub range: std::ops::Range<usize>,
    pub table: Table,
    /// 블록 원문(줄 끝 `\r` 뺀 줄들을 LF 로 이은 것) — 「이미 맞춰져 있다」 판정용.
    pub source: String,
}

/// 줄 안 캐럿(바이트) 앞의 파이프를 세어 몇 번째 칸(0부터)인지(원본 `LumiMD.CaretContext.MdPipeCellIndex`).
/// `\|` 는 칸을 가르지 않는다. 줄이 `|` 로 시작하면 그 첫 파이프는 테두리라 하나 뺀다(GFM 은 양끝 파이프를 생략해도 받는다).
pub fn pipe_cell_index(line: &str, caret: usize) -> usize {
    let stop = caret.min(line.len());
    let mut pipes = 0usize;
    let mut escaped = false;
    for b in line.as_bytes()[..stop].iter() {
        if escaped {
            escaped = false;
            continue;
        }
        match b {
            b'\\' => escaped = true,
            b'|' => pipes += 1,
            _ => {}
        }
    }
    if line.trim_start().starts_with('|') {
        pipes = pipes.saturating_sub(1);
    }
    pipes
}

impl TableAt {
    /// 캐럿(문서 바이트)이 든 칸 (행, 열) — 행은 표 모델 기준(0 = 머리글, 구분 줄도 머리글로 친다), 열은 표 범위 안으로 자른다
    /// (원본 `TMdTableContext.Row`·`Col`).
    pub fn cell_at(&self, text: &str, caret: usize) -> (usize, usize) {
        let idx = LineIndex::new(text);
        let line = idx.line_of(caret.min(text.len()));
        let row = if line <= self.first_line + 1 { 0 } else { line - self.first_line - 1 };
        let start = idx.line_start(line);
        let line_text = &text[start..idx.line_end(text, line)];
        let col = pipe_cell_index(line_text, caret.saturating_sub(start));
        (row.min(self.table.row_count().saturating_sub(1)), col.min(self.table.col_count().saturating_sub(1)))
    }
}

/// 캐럿(바이트)이 든 파이프 표.
pub fn table_at(text: &str, caret: usize) -> Option<TableAt> {
    let idx = LineIndex::new(text);
    let lines = idx.lines(text);
    let line = idx.line_of(caret);
    let (first, last) = find_block(&lines, line)?;
    let table = parse_table(&lines, first, last)?;
    let range = idx.line_start(first)..idx.line_end(text, last);
    let source = lines[first..=last].join("\n");
    Some(TableAt { first_line: first, last_line: last, range, table, source })
}

impl Table {
    /// 빈 표: 머리글 한 줄(`header(i)`가 이름) + 본문 `body_rows`줄.
    pub fn new(body_rows: usize, cols: usize, header: impl Fn(usize) -> String) -> Self {
        let cols = cols.max(1);
        let mut rows = vec![vec![String::new(); cols]; body_rows + 1];
        for (i, c) in rows[0].iter_mut().enumerate() {
            *c = header(i + 1);
        }
        Self { rows, aligns: vec![Align::None; cols] }
    }

    pub fn col_count(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0).max(self.aligns.len())
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// 모든 행을 열 수에 맞춘다(모자라면 빈칸). 행이 없으면 머리글 하나.
    pub fn make_rect(&mut self) {
        let cols = self.col_count().max(1);
        if self.rows.is_empty() {
            self.rows.push(Vec::new());
        }
        for r in &mut self.rows {
            r.resize(cols, String::new());
        }
        self.aligns.resize(cols, Align::None);
    }

    /// `index` 자리에 빈 행(0 은 머리글 자리라 1 로 민다).
    pub fn insert_row(&mut self, index: usize) {
        self.make_rect();
        let at = index.clamp(1, self.rows.len());
        let cols = self.col_count();
        self.rows.insert(at, vec![String::new(); cols]);
    }

    /// 행 지우기(머리글은 안 지운다).
    pub fn delete_row(&mut self, index: usize) {
        self.make_rect();
        if index >= 1 && index < self.rows.len() {
            self.rows.remove(index);
        }
    }

    pub fn insert_col(&mut self, index: usize) {
        self.make_rect();
        let at = index.min(self.aligns.len());
        self.aligns.insert(at, Align::None);
        for r in &mut self.rows {
            r.insert(at, String::new());
        }
    }

    /// 열 지우기(마지막 한 열은 남긴다).
    pub fn delete_col(&mut self, index: usize) {
        self.make_rect();
        if index < self.aligns.len() && self.aligns.len() > 1 {
            self.aligns.remove(index);
            for r in &mut self.rows {
                r.remove(index);
            }
        }
    }

    /// 본문 행 `from`을 `to` 자리로 옮긴다(그리드 표 편집 「행 위로·아래로」). 머리글(0)은 옮기지 않고 그 자리로도 보내지
    /// 않는다. 옮겼으면 참.
    pub fn move_row(&mut self, from: usize, to: usize) -> bool {
        self.make_rect();
        let n = self.rows.len();
        if from == 0 || to == 0 || from >= n || to >= n || from == to {
            return false;
        }
        let row = self.rows.remove(from);
        self.rows.insert(to, row);
        true
    }

    /// 열 `from`을 `to` 자리로 옮긴다(정렬도 함께). 옮겼으면 참.
    pub fn move_col(&mut self, from: usize, to: usize) -> bool {
        self.make_rect();
        let n = self.aligns.len();
        if from >= n || to >= n || from == to {
            return false;
        }
        let a = self.aligns.remove(from);
        self.aligns.insert(to, a);
        for r in &mut self.rows {
            let c = r.remove(from);
            r.insert(to, c);
        }
        true
    }

    /// 덩어리(행·칸 글)를 (`row`, `col`)부터 덮어쓴다(엑셀에서 복사한 범위 붙여넣기). 모자라면 행(끝에)·열(오른쪽에)을 늘린다.
    /// 머리글 자리에도 쓴다. 쓴 범위의 마지막 (행, 열)을 돌려준다(덩어리가 비면 `None`).
    pub fn paste_block(&mut self, row: usize, col: usize, block: &[Vec<String>]) -> Option<(usize, usize)> {
        let h = block.len();
        let w = block.iter().map(Vec::len).max().unwrap_or(0);
        if h == 0 || w == 0 {
            return None;
        }
        self.make_rect();
        while self.rows.len() < row + h {
            self.rows.push(Vec::new());
        }
        if self.aligns.len() < col + w {
            self.aligns.resize(col + w, Align::None);
        }
        self.make_rect();
        for (i, line) in block.iter().enumerate() {
            for (j, text) in line.iter().enumerate() {
                self.rows[row + i][col + j] = text.clone();
            }
        }
        Some((row + h - 1, col + w - 1))
    }

    /// 파이프 표로 적는다(줄 끝 LF, 마지막 줄 개행 없음). `padded`면 가장 긴 칸에 맞춰 채운다.
    pub fn to_markdown(&self, padded: bool) -> String {
        let mut t = self.clone();
        t.make_rect();
        let cols = t.col_count();
        let text: Vec<Vec<String>> = t.rows.iter().map(|r| r.iter().map(|c| escape_cell(c.trim())).collect()).collect();
        let mut width = vec![3usize; cols];
        if padded {
            for r in &text {
                for (j, c) in r.iter().enumerate() {
                    width[j] = width[j].max(display_width(c));
                }
            }
        }
        let mut out = String::new();
        for (i, r) in text.iter().enumerate() {
            out.push('|');
            for (j, c) in r.iter().enumerate() {
                let pad = width[j].saturating_sub(display_width(c));
                out.push(' ');
                out.push_str(c);
                out.extend(std::iter::repeat_n(' ', pad));
                out.push_str(" |");
            }
            out.push('\n');
            if i == 0 {
                out.push('|');
                for (j, w) in width.iter().enumerate() {
                    let dash = |n: usize| "-".repeat(n);
                    match t.aligns[j] {
                        Align::Left => out.push_str(&format!(" :{} |", dash(w - 1))),
                        Align::Center => out.push_str(&format!(" :{}: |", dash(w - 2))),
                        Align::Right => out.push_str(&format!(" {}: |", dash(w - 1))),
                        Align::None => out.push_str(&format!(" {} |", dash(*w))),
                    }
                }
                out.push('\n');
            }
        }
        out.pop();
        out
    }

    /// HTML 표(열 폭을 정할 수 있는 모양). `<colgroup>`에 고른 폭(합 100, 마지막 열이 나머지). 돌아오는 길은 없다.
    pub fn to_html(&self) -> String {
        let mut t = self.clone();
        t.make_rect();
        let cols = t.col_count();
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let mut out = String::from("<table>\n  <colgroup>\n");
        let each = 100 / cols;
        for c in 0..cols {
            let p = if c == cols - 1 { 100 - each * (cols - 1) } else { each };
            out.push_str(&format!("    <col style=\"width: {p}%\">\n"));
        }
        out.push_str("  </colgroup>\n");
        for (r, row) in t.rows.iter().enumerate() {
            let head = r == 0;
            if head {
                out.push_str("  <thead>\n");
            } else if r == 1 {
                out.push_str("  <tbody>\n");
            }
            out.push_str("    <tr>\n");
            for (c, cell) in row.iter().enumerate() {
                let style = match t.aligns[c] {
                    Align::Center => " style=\"text-align: center\"",
                    Align::Right => " style=\"text-align: right\"",
                    _ => "",
                };
                let tag = if head { "th" } else { "td" };
                out.push_str(&format!("      <{tag}{style}>{}</{tag}>\n", esc(cell)));
            }
            out.push_str("    </tr>\n");
            if head {
                out.push_str("  </thead>\n");
            }
        }
        if t.rows.len() > 1 {
            out.push_str("  </tbody>\n");
        }
        out.push_str("</table>");
        out
    }
}

/// 새 빈 표 글(원본 `TSCMarkdownSourceEditor.InsertTable`): `rows`는 머리글 포함 줄 수. 칸은 빈칸(`   `).
pub fn empty_table_markdown(rows: usize, cols: usize) -> String {
    let cols = cols.max(1);
    let empty = format!("|{}", "   |".repeat(cols));
    let delim = format!("|{}", " --- |".repeat(cols));
    let mut s = format!("{empty}\n{delim}");
    for _ in 1..rows.max(1) {
        s.push('\n');
        s.push_str(&empty);
    }
    s
}

/// 블록(표 등)을 선택 자리에 넣을 때 앞뒤 빈 줄을 맞춘다(원본 `PastedBlockAtCaret`).
///
/// 앞: 같은 줄에 글이 있으면 `\n\n`, 줄 머리인데 윗줄에 글이 있으면 `\n`.
/// 뒤: 같은 줄에 글이 남으면 `\n\n`, 줄 끝인데 아랫줄에 글이 있으면 `\n`.
pub fn block_at_selection(text: &str, sel: std::ops::Range<usize>, block: &str) -> String {
    let idx = LineIndex::new(text);
    let lines = idx.lines(text);
    let (from, to) = (sel.start.min(sel.end), sel.start.max(sel.end));
    let fl = idx.line_of(from);
    let tl = idx.line_of(to);
    let before = trim_cr(&text[idx.line_start(fl)..from.max(idx.line_start(fl))]);
    let after = trim_cr(&text[to.min(idx.line_end(text, tl))..idx.line_end(text, tl)]);
    let mut out = String::new();
    if !before.trim().is_empty() {
        out.push_str("\n\n");
    } else if fl > 0 && !lines[fl - 1].trim().is_empty() {
        out.push('\n');
    }
    out.push_str(block);
    if !after.trim().is_empty() {
        out.push_str("\n\n");
    } else if tl + 1 < lines.len() && !lines[tl + 1].trim().is_empty() {
        out.push('\n');
    }
    out
}

/// (8차 E 소스 안 표 위젯에서 칸 고치기) 표 줄 하나의 `col` 번째 칸(0부터, 앞 테두리 파이프는 빼고 셈) 원문 바이트 범위.
/// 가린 `\|` 는 칸을 가르지 않는다. 칸이 없으면 `None`.
pub fn cell_range(line: &str, col: usize) -> Option<std::ops::Range<usize>> {
    let b = line.as_bytes();
    let mut pipes = Vec::new();
    let mut escaped = false;
    for (i, &c) in b.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            b'\\' => escaped = true,
            b'|' => pipes.push(i),
            _ => {}
        }
    }
    let lead = line.len() - line.trim_start().len();
    let starts_with_pipe = pipes.first() == Some(&lead);
    // 칸 경계: [처음 or 앞 파이프+1, 다음 파이프 or 줄 끝)
    let mut bounds: Vec<std::ops::Range<usize>> = Vec::new();
    let mut start = if starts_with_pipe { lead + 1 } else { 0 };
    for &p in pipes.iter().skip(usize::from(starts_with_pipe)) {
        bounds.push(start..p);
        start = p + 1;
    }
    let tail = &line[start.min(line.len())..];
    if !tail.trim().is_empty() {
        bounds.push(start..line.len());
    }
    bounds.get(col).cloned()
}

/// 표 줄 `line` 의 `col` 번째 칸을 `text`(보이는 글 — `|`·줄바꿈은 [`escape_cell`])로 바꾼 줄. 칸 앞뒤 공백 한 칸씩, 다른 칸·테두리는 그대로.
pub fn rewrite_cell(line: &str, col: usize, text: &str) -> Option<String> {
    let r = cell_range(line, col)?;
    let esc = escape_cell(text.trim());
    let closed = line[r.end..].starts_with('|');
    let body = if closed { format!(" {esc} ") } else { format!(" {esc}") };
    Some(format!("{}{}{}", &line[..r.start], body, &line[r.end..]))
}

/// 칸 원문(가린 글 그대로)의 보이는 글(편집 칸에 넣을 글).
pub fn cell_text(line: &str, col: usize) -> Option<String> {
    cell_range(line, col).map(|r| unescape_cell(line[r].trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 토큰을 채워 칸 길이가 바뀐 표를 다시 맞춘다: 줄마다 같은 칸 경계(한글 2칸), 코드 블록·압축 표·표시 글자가 든 표는 그대로.
    #[test]
    fn realign_tables_fixes_filled_templates_only() {
        let src = "# 회의\n\n| 항목 | 내용 |\n| ---- | ------------------- |\n| 일시 | 2026-11-14 (토) 09:05 |\n| 장소 |                     |\n| 작성 | 홍길동          |\n\n```\n| a | b |\n| --- | --- |\n| 길고 긴 칸 | x |\n```\n\n|a|b|\n|---|---|\n|긴 칸|c|\n";
        let out = realign_tables(src, None);
        let table: Vec<&str> = out.lines().skip(2).take(5).collect();
        let edges = |l: &str| {
            let mut col = 0;
            let mut v = Vec::new();
            for ch in l.chars() {
                if ch == '|' {
                    v.push(col);
                }
                col += display_width(&ch.to_string());
            }
            v
        };
        let want = edges(table[0]);
        assert!(table.iter().all(|l| edges(l) == want), "{table:#?}");
        assert!(out.contains("```\n| a | b |\n| --- | --- |\n| 길고 긴 칸 | x |\n```"), "코드 블록 안은 그대로");
        assert!(out.ends_with("|a|b|\n|---|---|\n|긴 칸|c|\n"), "압축 표는 그대로: {out}");
        assert!(out.starts_with("# 회의\n\n"));
        // 표시 글자가 든 표는 건드리지 않는다
        let marked = src.replace("홍길동", "홍길동\u{E000}");
        assert!(realign_tables(&marked, Some('\u{E000}')).contains("| 작성 | 홍길동\u{E000}          |"));
    }

    #[test]
    fn rewrite_one_cell_keeps_the_rest() {
        assert_eq!(rewrite_cell("| a | b | c |", 1, "새 값").as_deref(), Some("| a | 새 값 | c |"));
        assert_eq!(rewrite_cell("a|b", 0, "x").as_deref(), Some(" x |b"));
        assert_eq!(rewrite_cell("a|b", 1, "y").as_deref(), Some("a| y"));
        assert_eq!(rewrite_cell("|  x\\|y  |z|", 0, "p|q").as_deref(), Some("| p\\|q |z|"));
        assert_eq!(cell_text("|  x\\|y  |z|", 0).as_deref(), Some("x|y"));
        assert_eq!(rewrite_cell("| a | b |", 5, "x"), None);
        // 빈 칸도 칸
        assert_eq!(rewrite_cell("| a |  |", 1, "b").as_deref(), Some("| a | b |"));
    }

    fn lines(s: &str) -> Vec<&str> {
        s.split('\n').collect()
    }

    #[test]
    fn pipe_cell_index_counts_unescaped_pipes() {
        assert_eq!(pipe_cell_index("| a | b | c |", 2), 0);
        assert_eq!(pipe_cell_index("| a | b | c |", 6), 1);
        assert_eq!(pipe_cell_index("| a \\| x | b |", 8), 0);
        assert_eq!(pipe_cell_index("a | b", 4), 1);
        assert_eq!(pipe_cell_index("a | b", 0), 0);
        assert_eq!(pipe_cell_index("| a |", 99), 1);
    }

    #[test]
    fn cell_at_maps_caret_to_model_row_and_col() {
        let t = "앞\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n| 3 | 4 |\n";
        let at = table_at(t, t.find("4").unwrap()).unwrap();
        assert_eq!(at.cell_at(t, t.find("4").unwrap()), (2, 1));
        assert_eq!(at.cell_at(t, t.find("| 1").unwrap() + 2), (1, 0));
        // 구분 줄은 머리글
        assert_eq!(at.cell_at(t, t.find("---").unwrap()), (0, 0));
        assert_eq!(at.cell_at(t, t.find("b |").unwrap()), (0, 1));
    }

    #[test]
    fn finds_block_from_header_and_last_row() {
        let l = lines("앞\n\n| a | b |\n| --- | :-: |\n| 1 | 2 |\n\n뒤");
        assert_eq!(find_block(&l, 2), Some((2, 4)));
        assert_eq!(find_block(&l, 4), Some((2, 4)));
        assert_eq!(find_block(&l, 0), None);
        assert_eq!(find_block(&l, 6), None);
        // 구분 행 없는 파이프 문단은 표가 아니다
        assert_eq!(find_block(&lines("a | b\nplain"), 0), None);
    }

    #[test]
    fn rect_and_structure_edits() {
        let mut t = Table::new(1, 2, |i| format!("제목 {i}"));
        t.insert_row(0);
        assert_eq!(t.row_count(), 3);
        assert_eq!(t.rows[0][0], "제목 1");
        t.delete_row(0);
        assert_eq!(t.row_count(), 3);
        t.insert_col(1);
        assert_eq!(t.col_count(), 3);
        t.delete_col(0);
        t.delete_col(0);
        t.delete_col(0);
        assert_eq!(t.col_count(), 1);
    }

    #[test]
    fn markdown_alignment_and_html() {
        let mut t = Table::new(1, 2, |i| format!("h{i}"));
        t.aligns = vec![Align::Center, Align::Right];
        t.rows[1] = vec!["가나".into(), "1".into()];
        assert_eq!(t.to_markdown(true), "| h1   | h2  |\n| :--: | --: |\n| 가나 | 1   |");
        let h = t.to_html();
        assert!(h.contains("<col style=\"width: 50%\">"));
        assert!(h.contains("<th style=\"text-align: center\">h1</th>"));
        assert!(h.ends_with("</table>"));
    }

    #[test]
    fn empty_table_and_block_spacing() {
        assert_eq!(empty_table_markdown(2, 2), "|   |   |\n| --- | --- |\n|   |   |");
        // 글 한가운데: 앞뒤 두 줄씩
        assert_eq!(block_at_selection("ab", 1..1, "T"), "\n\nT\n\n");
        // 줄 머리, 윗줄에 글
        assert_eq!(block_at_selection("x\n", 2..2, "T"), "\nT");
        // 빈 문서
        assert_eq!(block_at_selection("", 0..0, "T"), "T");
    }

    #[test]
    fn move_rows_and_cols_keep_header_and_aligns() {
        let mut t = Table { rows: vec![vec!["h1".into(), "h2".into()], vec!["a".into(), "1".into()], vec!["b".into(), "2".into()]], aligns: vec![Align::Left, Align::Right] };
        assert!(!t.move_row(1, 0), "머리글 자리로 보내지 않는다");
        assert!(!t.move_row(0, 1), "머리글은 옮기지 않는다");
        assert!(t.move_row(2, 1));
        assert_eq!(t.rows[1][0], "b");
        assert!(t.move_col(1, 0));
        assert_eq!((t.rows[0][0].as_str(), t.aligns[0]), ("h2", Align::Right));
        assert!(!t.move_col(0, 5));
    }

    #[test]
    fn paste_block_overwrites_and_grows() {
        let mut t = Table::new(1, 2, |i| format!("h{i}"));
        let block = vec![vec!["x".to_string(), "y".into(), "z".into()], vec!["가".into(), "나".into(), "다".into()]];
        assert_eq!(t.paste_block(1, 1, &block), Some((2, 3)));
        assert_eq!((t.row_count(), t.col_count()), (3, 4));
        assert_eq!(t.rows[1], vec!["", "x", "y", "z"]);
        assert_eq!(t.rows[2], vec!["", "가", "나", "다"]);
        assert_eq!(t.aligns.len(), 4);
        assert_eq!(t.paste_block(0, 0, &[]), None);
    }

    /// 칸 글 왕복: 그리드 글(줄바꿈·`|`) → 파이프 표 원문(`<br>`·`\|`) → 다시 읽으면 같은 칸.
    #[test]
    fn cell_text_round_trips_pipes_and_line_breaks() {
        let mut t = Table::new(1, 2, |i| format!("h{i}"));
        t.rows[1] = vec!["a|b".into(), "첫 줄\n둘째 줄".into()];
        let md = t.to_markdown(true);
        assert!(md.contains("a\\|b") && md.contains("첫 줄<br>둘째 줄"), "{md}");
        let back = table_at(&md, md.len()).unwrap().table;
        assert_eq!(back.rows[1][0], "a|b");
        assert_eq!(crate::tabletext::br_to_lf(&back.rows[1][1]), "첫 줄\n둘째 줄");
        // `<br/>`·대문자 꼴도 그리드에서는 줄바꿈
        assert_eq!(crate::tabletext::br_to_lf("x<BR/>y<br />z"), "x\ny\nz");
    }

    #[test]
    fn table_at_reports_byte_range() {
        let text = "x\n\n| a |\n| --- |\n| 1 |\n";
        let at = table_at(text, text.find("1").unwrap()).unwrap();
        assert_eq!(&text[at.range.clone()], "| a |\n| --- |\n| 1 |");
        assert_eq!(at.table.rows[1][0], "1");
    }
}
