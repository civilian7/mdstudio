//! HTML 표 모델 — `<table>`을 읽고 적는다. **병합·열 폭**을 담는다. 원본 `LumiMD.TableHtml`(+ `TableForm` 의 병합 동작).
//!
//! 원본 규칙:
//! - 파이프 표는 직사각형이고 폭 문법이 없다 → 폭을 못박거나 칸을 합치려면 HTML 로 적는다. 그 모양을 같은 편집 창에서 다룬다.
//! - **칸 속 글자는 손대지 않는다**(`<b>`·`<a>`·`<br>` 원문 그대로 싣고 그대로 적는다).
//! - **담지 못하는 것은 열지 않는다**: 중첩 표·`<caption>`·`<tfoot>`·여러 `<tbody>`·`<tr>` 밖 칸·닫히지 않은 칸.
//!   조용히 떨어뜨리면 확인 한 번에 원문이 줄어든다. 까닭은 [`ParseError`]로 돌려준다.
//! - 격자는 **먹힌 자리까지 포함해** 직사각형(`covered`). 칸 하나 합치기 1000, 펼 격자 20만 칸 상한(메모리 폭탄 방지).
//! - 열 정렬은 그 열에서 처음 만난 `text-align`. 폭은 `<col style="width: …">`. 폭이 하나라도 있으면 `<colgroup>`을 남긴다.
//! - 파이프 표로 되돌리기는 **병합이 있으면 거절**(말없이 풀면 구조가 사라진다), 칸은 실체만 풀고 `|`는 `\|`.
//! - 파이프 표 → HTML 은 글자를 이스케이프하고 폭을 고르게(합 100, 마지막 열이 나머지).
//! - 병합(원본 `MergeSelection`): 범위에 이미 합친 칸이 있으면 거절, 왼쪽 위 칸 글만 남는다(다른 칸에 글이 있으면 부르는 쪽이 묻는다).

use crate::table::{Align, Table, escape_cell};

/// 칸 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// 칸 안의 원문(태그가 들어 있을 수 있다).
    pub text: String,
    pub col_span: usize,
    pub row_span: usize,
    /// 왼쪽·위 칸에 먹힌 자리(적을 때 건너뛴다).
    pub covered: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self { text: String::new(), col_span: 1, row_span: 1, covered: false }
    }
}

/// HTML 표 하나.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct HtmlTable {
    pub rows: Vec<Vec<Cell>>,
    pub aligns: Vec<Align>,
    /// 열 폭(`30%`·`120px`), 없으면 빈 글.
    pub widths: Vec<String>,
    /// 머리글 줄 수(`<thead>` 줄 수).
    pub head_rows: usize,
}

/// 못 연 까닭.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    Nested,
    Caption,
    Tfoot,
    MultipleTbody,
    CellOutsideRow,
    Unclosed(String),
    SpanTooLarge(usize),
    GridTooLarge(usize),
    NoRows,
}

/// 병합·풀기 실패 까닭.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeError {
    /// 두 칸 이상이어야 한다.
    TooSmall,
    /// 범위에 이미 합친 칸이 있다(먼저 풀 것).
    AlreadyMerged,
    /// 합친 칸이 아니다.
    NotMerged,
    OutOfRange,
}

pub const MAX_SPAN: usize = 1000;
pub const MAX_GRID_CELLS: usize = 200_000;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

impl HtmlTable {
    pub fn col_count(&self) -> usize {
        self.aligns.len()
    }
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }
    pub fn has_merge(&self) -> bool {
        self.rows.iter().flatten().any(|c| c.col_span > 1 || c.row_span > 1)
    }

    /// 파이프 표에서(글자 이스케이프, 폭 고르게, 첫 줄 머리글).
    pub fn from_table(t: &Table) -> Self {
        let mut t = t.clone();
        t.make_rect();
        let cols = t.col_count();
        let each = if cols > 0 { 100 / cols } else { 0 };
        let widths = (0..cols).map(|c| format!("{}%", if c + 1 == cols { 100 - each * (cols - 1) } else { each })).collect();
        let rows = t.rows.iter().map(|r| r.iter().map(|s| Cell { text: escape(s), ..Default::default() }).collect()).collect();
        Self { rows, aligns: t.aligns.clone(), widths, head_rows: usize::from(t.row_count() > 0) }
    }

    /// HTML 로(줄 끝 LF, 마지막 줄에 개행 없음).
    pub fn to_html(&self) -> String {
        let cols = self.col_count();
        if cols == 0 {
            return String::new();
        }
        let mut out = String::from("<table>\n");
        if self.widths.iter().any(|w| !w.is_empty()) {
            out.push_str("  <colgroup>\n");
            for c in 0..cols {
                match self.widths.get(c).filter(|w| !w.is_empty()) {
                    Some(w) => out.push_str(&format!("    <col style=\"width: {w}\">\n")),
                    None => out.push_str("    <col>\n"),
                }
            }
            out.push_str("  </colgroup>\n");
        }
        for (r, row) in self.rows.iter().enumerate() {
            let in_head = r < self.head_rows;
            if r == 0 {
                out.push_str(if in_head { "  <thead>\n" } else { "  <tbody>\n" });
            } else if r == self.head_rows && self.head_rows > 0 {
                out.push_str("  </thead>\n  <tbody>\n");
            }
            out.push_str("    <tr>\n");
            for (c, cell) in row.iter().enumerate().take(cols) {
                if cell.covered {
                    continue;
                }
                let mut attr = String::new();
                if cell.col_span > 1 {
                    attr.push_str(&format!(" colspan=\"{}\"", cell.col_span));
                }
                if cell.row_span > 1 {
                    attr.push_str(&format!(" rowspan=\"{}\"", cell.row_span));
                }
                match self.aligns[c] {
                    Align::Center => attr.push_str(" style=\"text-align: center\""),
                    Align::Right => attr.push_str(" style=\"text-align: right\""),
                    _ => {}
                }
                let tag = if in_head { "th" } else { "td" };
                out.push_str(&format!("      <{tag}{attr}>{}</{tag}>\n", cell.text));
            }
            out.push_str("    </tr>\n");
        }
        if !self.rows.is_empty() {
            out.push_str(if self.head_rows >= self.rows.len() { "  </thead>\n" } else { "  </tbody>\n" });
        }
        out.push_str("</table>");
        out
    }

    /// 파이프 표로 — 병합이 있으면 `None`.
    pub fn to_table(&self) -> Option<Table> {
        if self.has_merge() || self.col_count() == 0 {
            return None;
        }
        let rows = self.rows.iter().map(|r| r.iter().map(|c| escape_cell(&unescape(&c.text))).collect()).collect();
        Some(Table { rows, aligns: self.aligns.clone() })
    }

    /// 칸(r,c)을 덮고 있는 주인 칸의 자리.
    pub fn anchor_of(&self, r: usize, c: usize) -> Option<(usize, usize)> {
        if !self.rows.get(r)?.get(c)?.covered {
            return Some((r, c));
        }
        for rr in (0..=r).rev() {
            for cc in (0..=c).rev() {
                let cell = &self.rows[rr][cc];
                if !cell.covered && rr + cell.row_span > r && cc + cell.col_span > c {
                    return Some((rr, cc));
                }
            }
        }
        None
    }

    /// 범위(r0..=r1, c0..=c1)를 한 칸으로 합친다. 왼쪽 위 칸 글만 남는다. 다른 칸에 글이 있었으면 `true` 를 함께 돌려준다.
    pub fn merge(&mut self, r0: usize, c0: usize, r1: usize, c1: usize) -> Result<bool, MergeError> {
        let (r0, r1) = (r0.min(r1), r0.max(r1));
        let (c0, c1) = (c0.min(c1), c0.max(c1));
        if r1 >= self.row_count() || c1 >= self.col_count() {
            return Err(MergeError::OutOfRange);
        }
        if r0 == r1 && c0 == c1 {
            return Err(MergeError::TooSmall);
        }
        let mut lost = false;
        for r in r0..=r1 {
            for c in c0..=c1 {
                let cell = &self.rows[r][c];
                if cell.covered || cell.col_span > 1 || cell.row_span > 1 {
                    return Err(MergeError::AlreadyMerged);
                }
                if (r, c) != (r0, c0) && !cell.text.trim().is_empty() {
                    lost = true;
                }
            }
        }
        for r in r0..=r1 {
            for c in c0..=c1 {
                let cell = &mut self.rows[r][c];
                if (r, c) == (r0, c0) {
                    cell.col_span = c1 - c0 + 1;
                    cell.row_span = r1 - r0 + 1;
                } else {
                    *cell = Cell { covered: true, ..Default::default() };
                }
            }
        }
        Ok(lost)
    }

    /// (r,c)를 품은 칸을 오른쪽(`right`) 또는 아래로 한 칸 늘린다(편집 창의 「오른쪽과 합치기」·「아래와 합치기」).
    /// 늘어날 자리는 합치지 않은 보통 칸이어야 한다. 사라지는 글이 있었으면 `Ok(true)`.
    pub fn extend(&mut self, r: usize, c: usize, right: bool) -> Result<bool, MergeError> {
        let (ar, ac) = self.anchor_of(r, c).ok_or(MergeError::OutOfRange)?;
        let (cs, rs) = (self.rows[ar][ac].col_span, self.rows[ar][ac].row_span);
        let cells: Vec<(usize, usize)> = if right {
            if ac + cs >= self.col_count() {
                return Err(MergeError::OutOfRange);
            }
            (ar..ar + rs).map(|rr| (rr, ac + cs)).collect()
        } else {
            if ar + rs >= self.row_count() {
                return Err(MergeError::OutOfRange);
            }
            (ac..ac + cs).map(|cc| (ar + rs, cc)).collect()
        };
        let mut lost = false;
        for &(rr, cc) in &cells {
            let x = &self.rows[rr][cc];
            if x.covered || x.col_span > 1 || x.row_span > 1 {
                return Err(MergeError::AlreadyMerged);
            }
            lost |= !x.text.trim().is_empty();
        }
        for (rr, cc) in cells {
            self.rows[rr][cc] = Cell { covered: true, ..Default::default() };
        }
        if right {
            self.rows[ar][ac].col_span += 1;
        } else {
            self.rows[ar][ac].row_span += 1;
        }
        Ok(lost)
    }

    /// (r,c)를 덮은 병합을 푼다(먹힌 자리는 빈 칸이 된다).
    pub fn split(&mut self, r: usize, c: usize) -> Result<(), MergeError> {
        let (ar, ac) = self.anchor_of(r, c).ok_or(MergeError::OutOfRange)?;
        let (cs, rs) = (self.rows[ar][ac].col_span, self.rows[ar][ac].row_span);
        if cs <= 1 && rs <= 1 {
            return Err(MergeError::NotMerged);
        }
        for rr in ar..ar + rs {
            for cc in ac..ac + cs {
                let cell = &mut self.rows[rr][cc];
                if (rr, cc) == (ar, ac) {
                    cell.col_span = 1;
                    cell.row_span = 1;
                } else {
                    *cell = Cell::default();
                }
            }
        }
        Ok(())
    }

    /// 행 하나를 `index` 자리에 끼운다(병합을 가르는 자리면 그 병합을 아래로 늘린다).
    pub fn insert_row(&mut self, index: usize) {
        let index = index.min(self.row_count());
        let cols = self.col_count();
        let mut row = vec![Cell::default(); cols];
        if index > 0 && index < self.row_count() {
            for (c, slot) in row.iter_mut().enumerate() {
                if let Some((ar, ac)) = self.anchor_of(index, c)
                    && ar < index
                {
                    *slot = Cell { covered: true, ..Default::default() };
                    if ac == c {
                        self.rows[ar][ac].row_span += 1;
                    }
                }
            }
        }
        self.rows.insert(index, row);
        if index < self.head_rows {
            self.head_rows += 1;
        }
    }

    /// 열 하나를 `index` 자리에 끼운다.
    pub fn insert_col(&mut self, index: usize) {
        let index = index.min(self.col_count());
        for r in 0..self.row_count() {
            let mut cell = Cell::default();
            if index > 0
                && index < self.col_count()
                && let Some((ar, ac)) = self.anchor_of(r, index)
                && ac < index
            {
                cell.covered = true;
                if ar == r {
                    self.rows[ar][ac].col_span += 1;
                }
            }
            self.rows[r].insert(index, cell);
        }
        self.aligns.insert(index, Align::None);
        self.widths.insert(index, String::new());
    }

    /// 행을 지운다(그 행에 걸친 병합은 줄인다; 주인이 지워지면 아래 칸이 주인이 된다). 마지막 행은 남긴다.
    pub fn delete_row(&mut self, index: usize) {
        if self.row_count() <= 1 || index >= self.row_count() {
            return;
        }
        for c in 0..self.col_count() {
            let Some((ar, ac)) = self.anchor_of(index, c) else { continue };
            if ac != c {
                continue;
            }
            let span = self.rows[ar][ac].row_span;
            if span <= 1 {
                continue;
            }
            if ar < index {
                self.rows[ar][ac].row_span -= 1;
            } else {
                // 주인 행을 지운다 → 바로 아래 칸에 글·폭을 물려준다
                let mut heir = self.rows[ar][ac].clone();
                heir.row_span -= 1;
                self.rows[ar + 1][ac] = heir;
            }
        }
        self.rows.remove(index);
        if index < self.head_rows {
            self.head_rows -= 1;
        }
    }

    /// 행 `from`을 `to` 자리로 옮긴다. 병합이 있으면 거절한다(합친 칸이 어디까지 먹는지가 달라진다 — 원본 `UpdateTools`가
    /// 병합이 있으면 구조 단추를 잠근 것과 같은 까닭). 옮겼으면 참.
    pub fn move_row(&mut self, from: usize, to: usize) -> bool {
        let n = self.row_count();
        if self.has_merge() || from >= n || to >= n || from == to {
            return false;
        }
        let row = self.rows.remove(from);
        self.rows.insert(to, row);
        true
    }

    /// 열 `from`을 `to` 자리로 옮긴다(정렬·폭도 함께). 병합이 있으면 거절. 옮겼으면 참.
    pub fn move_col(&mut self, from: usize, to: usize) -> bool {
        let n = self.col_count();
        if self.has_merge() || from >= n || to >= n || from == to {
            return false;
        }
        let a = self.aligns.remove(from);
        self.aligns.insert(to, a);
        let w = self.widths.remove(from);
        self.widths.insert(to, w);
        for r in &mut self.rows {
            let c = r.remove(from);
            r.insert(to, c);
        }
        true
    }

    /// 덩어리(보이는 글)를 (`row`, `col`)부터 덮어쓴다. 글은 이스케이프해 넣고(붙여넣은 글은 태그가 아니다), 먹힌 자리는
    /// 건너뛴다. 모자라면 행(끝에)·열(오른쪽에)을 늘린다. 쓴 범위의 마지막 (행, 열)(덩어리가 비면 `None`).
    pub fn paste_block(&mut self, row: usize, col: usize, block: &[Vec<String>]) -> Option<(usize, usize)> {
        let h = block.len();
        let w = block.iter().map(Vec::len).max().unwrap_or(0);
        if h == 0 || w == 0 || self.col_count() == 0 {
            return None;
        }
        while self.row_count() < row + h {
            self.insert_row(self.row_count());
        }
        while self.col_count() < col + w {
            self.insert_col(self.col_count());
        }
        for (i, line) in block.iter().enumerate() {
            for (j, text) in line.iter().enumerate() {
                let cell = &mut self.rows[row + i][col + j];
                if !cell.covered {
                    cell.text = escape(text);
                }
            }
        }
        Some((row + h - 1, col + w - 1))
    }

    /// 열을 지운다. 마지막 한 열은 남긴다.
    pub fn delete_col(&mut self, index: usize) {
        if self.col_count() <= 1 || index >= self.col_count() {
            return;
        }
        for r in 0..self.row_count() {
            let Some((ar, ac)) = self.anchor_of(r, index) else { continue };
            if ar != r {
                continue;
            }
            let span = self.rows[ar][ac].col_span;
            if span <= 1 {
                continue;
            }
            if ac < index {
                self.rows[ar][ac].col_span -= 1;
            } else {
                let mut heir = self.rows[ar][ac].clone();
                heir.col_span -= 1;
                self.rows[ar][ac + 1] = heir;
            }
        }
        for row in &mut self.rows {
            row.remove(index);
        }
        self.aligns.remove(index);
        self.widths.remove(index);
    }
}

struct Tag {
    name: String,
    attrs: String,
    closing: bool,
    next: usize,
}

fn next_tag(text: &str, pos: usize) -> Option<Tag> {
    let open = pos + text.get(pos..)?.find('<')?;
    let close = open + text[open..].find('>')?;
    let mut inner = text[open + 1..close].trim();
    let closing = inner.starts_with('/');
    if closing {
        inner = inner[1..].trim();
    }
    let inner = inner.strip_suffix('/').unwrap_or(inner).trim();
    let (name, attrs) = match inner.find(char::is_whitespace) {
        Some(sp) => (inner[..sp].to_ascii_lowercase(), inner[sp..].trim().to_string()),
        None => (inner.to_ascii_lowercase(), String::new()),
    };
    Some(Tag { name, attrs, closing, next: close + 1 })
}

/// 속성 값 하나(따옴표 없는 판도 받는다, `data-colspan`은 다른 속성).
fn attr_value(attrs: &str, name: &str) -> String {
    let lower = attrs.to_ascii_lowercase();
    let b = attrs.as_bytes();
    let mut from = 0;
    while let Some(i) = lower[from..].find(name).map(|i| i + from) {
        from = i + name.len();
        let ok_before = i == 0 || !(b[i - 1].is_ascii_alphabetic() || b[i - 1] == b'-');
        let mut j = i + name.len();
        while j < b.len() && b[j] == b' ' {
            j += 1;
        }
        if !ok_before || j >= b.len() || b[j] != b'=' {
            continue;
        }
        j += 1;
        while j < b.len() && b[j] == b' ' {
            j += 1;
        }
        if j >= b.len() {
            return String::new();
        }
        if b[j] == b'"' || b[j] == b'\'' {
            let q = b[j] as char;
            return attrs[j + 1..].find(q).map(|e| attrs[j + 1..j + 1 + e].trim().to_string()).unwrap_or_default();
        }
        let end = attrs[j..].find(' ').map(|e| j + e).unwrap_or(attrs.len());
        return attrs[j..end].trim().to_string();
    }
    String::new()
}

fn align_of_style(style: &str) -> Align {
    let l = style.to_ascii_lowercase();
    if !l.contains("text-align") {
        return Align::None;
    }
    if l.contains("center") {
        Align::Center
    } else if l.contains("right") {
        Align::Right
    } else if l.contains("left") {
        Align::Left
    } else {
        Align::None
    }
}

fn width_of_style(style: &str) -> String {
    let l = style.to_ascii_lowercase();
    let Some(at) = l.find("width") else { return String::new() };
    let Some(colon) = l[at..].find(':').map(|c| c + at) else { return String::new() };
    let end = l[colon..].find(';').map(|e| e + colon).unwrap_or(style.len());
    style[colon + 1..end].trim().to_string()
}

struct Raw {
    text: String,
    col_span: usize,
    row_span: usize,
    align: Align,
}

/// `<table>` 한 덩이를 읽는다. 온전히 담지 못하면 까닭.
pub fn parse(text: &str) -> Result<HtmlTable, ParseError> {
    let lower = text.to_ascii_lowercase();
    let mut raw: Vec<Vec<Raw>> = Vec::new();
    let mut widths: Vec<String> = Vec::new();
    let (mut head_rows, mut in_head, mut bodies, mut depth, mut pos, mut row_open) = (0, false, 0, 0, 0, false);
    while let Some(tag) = next_tag(text, pos) {
        pos = tag.next;
        match tag.name.as_str() {
            "table" => {
                if tag.closing {
                    depth -= 1;
                    if depth <= 0 {
                        break;
                    }
                } else {
                    depth += 1;
                    if depth > 1 {
                        return Err(ParseError::Nested);
                    }
                }
            }
            "caption" => return Err(ParseError::Caption),
            "tfoot" if !tag.closing => return Err(ParseError::Tfoot),
            "col" => widths.push(width_of_style(&attr_value(&tag.attrs, "style"))),
            "thead" => in_head = !tag.closing,
            "tbody" if !tag.closing => {
                bodies += 1;
                if bodies > 1 {
                    return Err(ParseError::MultipleTbody);
                }
            }
            "tr" => {
                if tag.closing {
                    row_open = false;
                } else {
                    raw.push(Vec::new());
                    row_open = true;
                    if in_head {
                        head_rows = raw.len();
                    }
                }
            }
            "td" | "th" if !tag.closing => {
                if !row_open {
                    return Err(ParseError::CellOutsideRow);
                }
                let end_tag = format!("</{}", tag.name);
                let Some(end) = lower[pos..].find(&end_tag).map(|e| e + pos) else {
                    return Err(ParseError::Unclosed(tag.name.clone()));
                };
                let cell_text = text[pos..end].trim().to_string();
                // 칸 안의 표는 바깥 훑기가 보지 못한다 — 글에서 직접 찾아 거절(원본 실측)
                if cell_text.to_ascii_lowercase().contains("<table") {
                    return Err(ParseError::Nested);
                }
                let span = |n| attr_value(&tag.attrs, n).parse::<usize>().unwrap_or(1).max(1);
                let (cs, rs) = (span("colspan"), span("rowspan"));
                if cs > MAX_SPAN || rs > MAX_SPAN {
                    return Err(ParseError::SpanTooLarge(MAX_SPAN));
                }
                raw.last_mut().unwrap().push(Raw {
                    text: cell_text,
                    col_span: cs,
                    row_span: rs,
                    align: align_of_style(&attr_value(&tag.attrs, "style")),
                });
                pos = lower[end..].find('>').map(|g| end + g + 1).unwrap_or(text.len());
            }
            _ => {}
        }
    }
    if raw.is_empty() {
        return Err(ParseError::NoRows);
    }
    let widest = raw.iter().map(|r| r.iter().map(|c| c.col_span).sum::<usize>()).max().unwrap_or(0);
    if widest > MAX_SPAN || widest.saturating_mul(raw.len()) > MAX_GRID_CELLS {
        return Err(ParseError::GridTooLarge(MAX_GRID_CELLS));
    }
    let n = raw.len();
    let mut grid: Vec<Vec<Cell>> = vec![Vec::new(); n];
    let mut cols = 0;
    // (격자 열, 정렬) — 원본은 날 칸 차례로 열을 셌는데 rowspan 에 먹힌 자리를 건너뛰지 않아 아래 줄 정렬이 엉뚱한 열에 붙었다
    let mut placed_aligns: Vec<(usize, Align)> = Vec::new();
    let ensure = |row: &mut Vec<Cell>, len: usize| {
        if row.len() < len {
            row.resize(len, Cell::default());
        }
    };
    for r in 0..n {
        let mut c = 0;
        for cell in &raw[r] {
            while c < grid[r].len() && grid[r][c].covered {
                c += 1;
            }
            let need = c + cell.col_span;
            for rr in r..(r + cell.row_span).min(n) {
                ensure(&mut grid[rr], need);
            }
            grid[r][c] = Cell { text: cell.text.clone(), col_span: cell.col_span, row_span: cell.row_span, covered: false };
            placed_aligns.push((c, cell.align));
            for rr in r..(r + cell.row_span).min(n) {
                for cc in c..need {
                    if (rr, cc) != (r, c) {
                        grid[rr][cc] = Cell { covered: true, ..Default::default() };
                    }
                }
            }
            c = need;
            cols = cols.max(c);
        }
    }
    if cols.saturating_mul(n) > MAX_GRID_CELLS {
        return Err(ParseError::GridTooLarge(MAX_GRID_CELLS));
    }
    for row in &mut grid {
        ensure(row, cols);
    }
    // 아래로 넘친 rowspan 을 실제 줄 수로 줄인다(왕복 때 남는 칸이 생기지 않게)
    for r in 0..n {
        for c in 0..cols {
            let rs = grid[r][c].row_span;
            if r + rs > n {
                grid[r][c].row_span = n - r;
            }
        }
    }
    let mut aligns = vec![Align::None; cols];
    for (c, a) in placed_aligns {
        if c < cols && aligns[c] == Align::None {
            aligns[c] = a;
        }
    }
    let widths = (0..cols).map(|c| widths.get(c).cloned().unwrap_or_default()).collect();
    Ok(HtmlTable { rows: grid, aligns, widths, head_rows })
}

/// 캐럿 줄을 품은 `<table>` … `</table>` 줄 범위(첫 줄, 끝 줄). 표가 아니면 `None`.
pub fn find_at(lines: &[&str], line: usize) -> Option<(usize, usize)> {
    if line >= lines.len() {
        return None;
    }
    let opens = |l: &str| l.to_ascii_lowercase().contains("<table");
    let closes = |l: &str| l.to_ascii_lowercase().contains("</table>");
    let first = (0..=line).rev().find(|&i| opens(lines[i]))?;
    // 여는 줄과 캐럿 사이에서 닫혔으면(캐럿은 표 밖) 아니다 — 여는 줄은 여는 태그 뒤의 닫힘만 센다
    let closed_before = (first..line).any(|i| if i == first { closes_after_open(lines[i]) } else { closes(lines[i]) });
    if closed_before {
        return None;
    }
    let last = (line..lines.len()).find(|&i| closes(lines[i]))?;
    Some((first, last))
}

fn closes_after_open(l: &str) -> bool {
    let low = l.to_ascii_lowercase();
    match (low.find("<table"), low.rfind("</table>")) {
        (Some(o), Some(c)) => c > o,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "<table>\n  <colgroup>\n    <col style=\"width: 30%\">\n    <col>\n  </colgroup>\n  <thead>\n    <tr>\n      <th colspan=\"2\">머리 <b>굵게</b></th>\n    </tr>\n  </thead>\n  <tbody>\n    <tr>\n      <td rowspan=\"2\">A</td>\n      <td style=\"text-align: right\">1</td>\n    </tr>\n    <tr>\n      <td style=\"text-align: right\">2</td>\n    </tr>\n  </tbody>\n</table>";

    #[test]
    fn parse_round_trip() {
        let t = parse(SRC).unwrap();
        assert_eq!((t.row_count(), t.col_count(), t.head_rows), (3, 2, 1));
        assert_eq!(t.rows[0][0].text, "머리 <b>굵게</b>");
        assert!(t.rows[0][1].covered && t.rows[2][0].covered);
        assert_eq!(t.aligns, vec![Align::None, Align::Right]);
        assert_eq!(t.widths, vec!["30%".to_string(), String::new()]);
        assert_eq!(t.to_html(), SRC, "읽은 그대로 적는다");
        assert!(t.to_table().is_none(), "병합이 있으면 파이프 표로 안 된다");
    }

    #[test]
    fn refuse_what_cannot_be_held() {
        assert_eq!(parse("<table><caption>x</caption><tr><td>a</td></tr></table>"), Err(ParseError::Caption));
        assert_eq!(parse("<table><tr><td><table><tr><td>x</td></tr></table></td></tr></table>"), Err(ParseError::Nested));
        assert_eq!(parse("<table><tbody><tr><td>a</td></tr></tbody><tbody></tbody></table>"), Err(ParseError::MultipleTbody));
        assert_eq!(parse("<table><td>a</td></table>"), Err(ParseError::CellOutsideRow));
        assert_eq!(parse("<table><tr><td colspan=5000>a</td></tr></table>"), Err(ParseError::SpanTooLarge(MAX_SPAN)));
        assert_eq!(parse("<table></table>"), Err(ParseError::NoRows));
        assert_eq!(attr_value("data-colspan=\"9\" colspan=3", "colspan"), "3");
    }

    #[test]
    fn merge_split_and_edit() {
        let pipe = Table { rows: vec![vec!["a".into(), "b".into()], vec!["1 < 2".into(), "".into()]], aligns: vec![Align::None; 2] };
        assert_eq!(HtmlTable::from_table(&pipe).to_table().unwrap().rows[1][0], "1 < 2", "이스케이프 왕복");
        let mut h = HtmlTable::from_table(&pipe);
        assert_eq!(h.widths, vec!["50%".to_string(), "50%".to_string()]);
        assert_eq!(h.rows[1][0].text, "1 &lt; 2");
        assert_eq!(h.merge(0, 0, 0, 0), Err(MergeError::TooSmall));
        assert_eq!(h.merge(0, 0, 0, 1), Ok(true), "b 가 사라진다");
        assert_eq!(h.merge(0, 0, 1, 0), Err(MergeError::AlreadyMerged));
        assert_eq!(h.anchor_of(0, 1), Some((0, 0)));
        h.insert_col(1);
        assert_eq!(h.rows[0][0].col_span, 3, "가르는 열은 병합을 늘린다");
        h.delete_col(0);
        assert_eq!(h.rows[0][0].col_span, 2, "주인 열을 지우면 오른쪽이 물려받는다");
        assert_eq!(h.rows[0][0].text, "a");
        h.split(0, 1).unwrap();
        assert!(!h.has_merge());
        assert_eq!(h.split(0, 0), Err(MergeError::NotMerged));
        assert!(h.to_table().is_some());
        assert_eq!(h.extend(0, 0, true), Ok(false));
        assert_eq!(h.rows[0][0].col_span, 2);
        assert_eq!(h.extend(0, 1, true), Err(MergeError::OutOfRange), "오른쪽 끝");
        assert_eq!(h.extend(1, 0, true), Ok(false));
        assert_eq!(h.extend(0, 0, false), Err(MergeError::AlreadyMerged), "아래 칸이 이미 합쳐져 있다");
        h.split(0, 0).unwrap();
        h.split(1, 0).unwrap();
        h.merge(0, 0, 1, 0).unwrap();
        h.insert_row(1);
        assert_eq!(h.rows[0][0].row_span, 3);
        h.delete_row(0);
        assert_eq!(h.rows[0][0].row_span, 2);
    }

    #[test]
    fn move_and_paste_respect_merges() {
        let mut t = parse(SRC).unwrap();
        assert!(!t.move_row(1, 2), "병합이 있으면 옮기지 않는다");
        // 붙여넣기: 먹힌 자리는 건너뛰고 글은 이스케이프, 모자라면 늘린다
        let block = vec![vec!["x<y".to_string(), "덮임".into(), "새 열".into()]];
        assert_eq!(t.paste_block(0, 0, &block), Some((0, 2)));
        assert_eq!(t.col_count(), 3);
        assert_eq!(t.rows[0][0].text, "x&lt;y");
        assert!(t.rows[0][1].covered && t.rows[0][1].text.is_empty());
        assert_eq!(t.rows[0][2].text, "새 열");
        let mut p = HtmlTable::from_table(&Table { rows: vec![vec!["a".into(), "b".into()], vec!["1".into(), "2".into()]], aligns: vec![Align::Left, Align::Right] });
        assert!(p.move_col(1, 0) && p.move_row(1, 0));
        assert_eq!((p.rows[0][0].text.as_str(), p.aligns[0]), ("2", Align::Right));
    }

    #[test]
    fn find_table_lines() {
        let lines = ["text", "<table>", "<tr><td>a</td></tr>", "</table>", "", "<table><tr><td>b</td></tr></table>"];
        assert_eq!(find_at(&lines, 2), Some((1, 3)));
        assert_eq!(find_at(&lines, 0), None);
        assert_eq!(find_at(&lines, 4), None);
        assert_eq!(find_at(&lines, 5), Some((5, 5)));
    }
}
