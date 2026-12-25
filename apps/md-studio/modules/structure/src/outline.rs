//! 목차 판의 줄. 원본 `LumiMD.Outline`(`MdScanTables`·`MdScanFigures`·`MdBuildOutlineRows`)과
//! `TMdDocTab.ReorderSections`(목차에서 절을 끌어 옮기기).
//!
//! **묶음(2026-11-07)**: 목차 도구 창은 최상위 묶음 세 개 — `목차`(제목 계층) · `그림`(문서 순서 평평한 목록) · `표`(같음) —
//! 로 보인다([`groups_of`] → [`OutlineGroups::rows`]). 원본은 표·그림을 바로 앞 제목 밑에 끼웠고([`outline_rows`]가 아직 그
//! 섞인 줄을 만든다 — 묶음은 그 결과에서 한 번 훑어 뽑는다), 이제 화면은 묶음을 쓴다.
//!
//! 원본 규칙(어기면 목차가 화면과 어긋난다):
//! - 코드 블록(울타리) 안의 표·그림은 세지 않는다 — 문법 설명 문서의 예시가 목록을 차지한다. 울타리 판정은 편집기와 같은 것.
//! - 표 이름은 첫 머리글 칸 글(캡션 문법이 없다, 30자 넘으면 `…` — 2026-11-07 묶음 목록부터. 원본은 칸을 ` · `로 이었다).
//!   뛸 자리는 머리글 줄. 칸이 하나뿐이면 구분선에 `|`가 있어야 표다
//!   (그러지 않으면 수평선 `---`이 그 위 문단을 표로 만든다).
//! - 그림은 `![alt](주소)`·`<img>`·옵시디언 `![[그림.png|설명]]`(확장자로 그림인지 가름, `|320`은 폭). 이름은 alt, 비면 파일 이름.
//!   인라인 코드 안의 그림 문법은 설명이라 세지 않는다. 한 줄에 여럿이면 각각.
//! - 표·그림은 **바로 앞 제목의 한 단 안**에 선다. 첫 제목보다 앞이면 뿌리. 단계가 건너뛰어도(H1 → H3) 부모를 잃지 않는다:
//!   깊이 = 지금 열린 더 얕은 제목 수.
//! - 이름이 60자를 넘으면 `…`로 줄인다.

use std::sync::LazyLock;

use md_studio_document::scan::{Heading, fence_lines, headings, split_lines};
use regex::Regex;

const MAX_NAME: usize = 60;
/// 표 이름(첫 머리글 칸) 최대 글자 수.
const MAX_TABLE_NAME: usize = 30;
const IMAGE_EXT: [&str; 9] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "avif", "ico"];

/// 목차 줄의 갈래.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// 제목(단계 1~6).
    Heading(usize),
    Table,
    Figure,
    /// 앞맺음 `links:` 가 적은 연결 문서 하나([`crate::frontmatter::front_links`]). `text` = 적은 대상 그대로, `number` = 1부터, `line` = 원문 줄.
    Link,
    /// 최상위 묶음 머리 줄([`groups_of`]).
    Group(Group),
}

/// 목차 도구 창의 최상위 묶음.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// 제목 계층.
    Headings,
    /// 그림(문서 순서).
    Figures,
    /// 표(문서 순서).
    Tables,
    /// 연결된 문서(앞맺음 `links:`, 적은 차례).
    Links,
}

impl Group {
    /// 접힘 키(제목 키 `단계:차례:글`과 겹치지 않게 `#`로 시작 — 옛 세션의 제목 키는 그대로 유효, 옛 앱은 모르는 키로 둔다).
    pub fn key(self) -> &'static str {
        match self {
            Group::Headings => "#group:headings",
            Group::Figures => "#group:images",
            Group::Tables => "#group:tables",
            Group::Links => "#group:links",
        }
    }
}

/// 표·그림 하나(이름에 번호를 붙이는 것은 화면 쪽 — 문구가 언어마다 다르다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// 원문 줄(0부터).
    pub line: usize,
    /// 1부터 매긴 번호.
    pub number: usize,
    /// 머리글 칸·alt·파일 이름. 없으면 빈 글.
    pub name: String,
    /// 마지막 줄(표는 마지막 행, 그림은 `line`과 같다).
    pub end: usize,
}

/// 목차 한 줄(평평한 배열 — 깊이를 값으로 든다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    /// 제목이면 제목 글, 표·그림이면 [`Entry::name`].
    pub text: String,
    /// 표·그림 번호(제목은 0). 묶음 머리 줄이면 항목 수.
    pub number: usize,
    pub line: usize,
    /// 마지막 줄(표는 마지막 행, 그 밖은 `line`). 캐럿이 표 안 어느 줄에 있어도 그 표를 칠한다.
    pub end: usize,
    pub depth: usize,
}

fn shorten(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() > MAX_NAME { format!("{}…", s.chars().take(MAX_NAME).collect::<String>()) } else { s.to_string() }
}

fn strip_quote_marks(line: &str) -> &str {
    let mut s = line;
    loop {
        let t = s.trim_start();
        match t.strip_prefix('>') {
            Some(rest) => s = rest,
            None => return s,
        }
    }
}

fn strip_outer_pipes(s: &str) -> &str {
    let s = s.strip_prefix('|').unwrap_or(s);
    s.strip_suffix('|').unwrap_or(s)
}

/// 표 구분선(`|---|:--:|`)인가.
fn is_delimiter(line: &str) -> bool {
    let text = line.trim();
    if text.is_empty() {
        return false;
    }
    let has_pipe = text.contains('|');
    let mut cells = 0;
    for cell in strip_outer_pipes(text).split('|') {
        let body = cell.trim();
        if body.is_empty() {
            return false;
        }
        let n = body.chars().count();
        let mut dashes = 0;
        for (i, c) in body.chars().enumerate() {
            match c {
                '-' => dashes += 1,
                ':' if i == 0 || i == n - 1 => {}
                _ => return false,
            }
        }
        if dashes == 0 {
            return false;
        }
        cells += 1;
    }
    cells > 1 || (cells == 1 && has_pipe)
}

/// 첫 (비지 않은) 머리글 칸.
fn first_header_cell(line: &str) -> String {
    let cell = strip_outer_pipes(line.trim()).split('|').map(str::trim).find(|c| !c.is_empty()).unwrap_or("");
    if cell.chars().count() > MAX_TABLE_NAME { format!("{}…", cell.chars().take(MAX_TABLE_NAME).collect::<String>()) } else { cell.to_string() }
}

/// 인라인 코드를 공백으로 지운다(같은 길이 백틱이 닫아야 짝, 짝이 없으면 그대로).
fn blank_inline_code(line: &str) -> String {
    let mut out: Vec<char> = line.chars().collect();
    let mut i = 0;
    while i < out.len() {
        if out[i] != '`' {
            i += 1;
            continue;
        }
        let start = i;
        while i < out.len() && out[i] == '`' {
            i += 1;
        }
        let ticks = i - start;
        let mut j = i;
        let mut closed = false;
        while j < out.len() && !closed {
            if out[j] != '`' {
                j += 1;
                continue;
            }
            let run = j;
            while j < out.len() && out[j] == '`' {
                j += 1;
            }
            closed = j - run == ticks;
        }
        if closed {
            for c in &mut out[start..j] {
                *c = ' ';
            }
            i = j;
        } else {
            i = start + ticks;
        }
    }
    out.into_iter().collect()
}

/// 주소에서 파일 이름만(제목·`?`·`#` 뗌). 너무 길면(`data:`) 빈 글.
fn url_leaf(url: &str) -> String {
    let mut s = url.trim();
    if let Some(i) = s.find(' ') {
        if i > 0 {
            s = &s[..i];
        }
    }
    for sep in ['?', '#'] {
        if let Some(i) = s.find(sep) {
            if i > 0 {
                s = &s[..i];
            }
        }
    }
    if let Some(i) = s.rfind(['/', '\\']) {
        s = &s[i + 1..];
    }
    if s.chars().count() > MAX_NAME { String::new() } else { s.to_string() }
}

/// 그림 확장자인가(원본 `MdIsImageTarget`).
pub fn is_image_target(name: &str) -> bool {
    let name = name.trim();
    let name = name.split(['#', '?']).next().unwrap_or(name);
    match name.rsplit_once('.') {
        Some((_, ext)) => IMAGE_EXT.iter().any(|e| e.eq_ignore_ascii_case(ext)),
        None => false,
    }
}

fn tables_in(lines: &[&str], fence: &[bool]) -> Vec<Entry> {
    let mut out = Vec::new();
    for i in 0..lines.len().saturating_sub(1) {
        if fence.get(i).copied().unwrap_or(false) {
            continue;
        }
        let head = strip_quote_marks(lines[i]).trim();
        if head.is_empty() || !head.contains('|') || !is_delimiter(strip_quote_marks(lines[i + 1])) {
            continue;
        }
        // 표의 끝: 구분선 뒤로 빈 줄·제목·울타리 전까지(GFM 은 빈 줄이나 다른 블록이 표를 끊는다 — 근사)
        let mut end = i + 1;
        while end + 1 < lines.len() && !fence.get(end + 1).copied().unwrap_or(false) {
            let next = strip_quote_marks(lines[end + 1]).trim();
            if next.is_empty() || next.starts_with('#') {
                break;
            }
            end += 1;
        }
        out.push(Entry { line: i, number: out.len() + 1, name: first_header_cell(head), end });
    }
    out
}

static MD_IMG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[([^\]]*)\]\(([^)]*)\)").expect("그림"));
static HTML_IMG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<img\b[^>]*>").expect("img"));
static ATTR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\b(alt|src)\s*=\s*"([^"]*)"|\b(alt|src)\s*=\s*'([^']*)'"#).expect("속성"));
static EMBED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[\[([^\]\r\n]*)\]\]").expect("임베드"));

fn figures_in(lines: &[&str], fence: &[bool]) -> Vec<Entry> {
    let mut out = Vec::new();
    for (i, raw) in lines.iter().enumerate() {
        if fence.get(i).copied().unwrap_or(false) {
            continue;
        }
        let line = blank_inline_code(raw);
        if !line.contains("![") && !line.to_ascii_lowercase().contains("<img") {
            continue;
        }
        let mut names = Vec::new();
        for m in EMBED.captures_iter(&line) {
            let body = &m[1];
            let (target, label) = match body.split_once('|') {
                Some((t, l)) => (t.trim(), l.trim()),
                None => (body.trim(), ""),
            };
            if !is_image_target(target) {
                continue;
            }
            let label = if label.is_empty() || label.bytes().all(|b| b.is_ascii_digit()) { target } else { label };
            names.push(shorten(label));
        }
        for m in MD_IMG.captures_iter(&line) {
            let name = shorten(&m[1]);
            names.push(if name.is_empty() { url_leaf(&m[2]) } else { name });
        }
        for m in HTML_IMG.find_iter(&line) {
            let (mut alt, mut src) = (String::new(), String::new());
            for a in ATTR.captures_iter(m.as_str()) {
                let (key, val) = match a.get(1) {
                    Some(k) => (k.as_str(), a.get(2).map_or("", |v| v.as_str())),
                    None => (a.get(3).map_or("", |v| v.as_str()), a.get(4).map_or("", |v| v.as_str())),
                };
                if key.eq_ignore_ascii_case("alt") {
                    alt = val.to_string();
                } else {
                    src = val.to_string();
                }
            }
            let name = shorten(&alt);
            names.push(if name.is_empty() { url_leaf(&src) } else { name });
        }
        for name in names {
            out.push(Entry { line: i, number: out.len() + 1, name, end: i });
        }
    }
    out
}

/// 한 줄의 그림 주소들 — [`figures_in`]이 그 줄에서 그림을 매기는 차례(임베드 → `![..](..)` → `<img>`)와 같다.
/// 목차 그림 항목의 `n`번째(같은 줄 안 차례)의 주소는 이 결과의 `n`번째다. 주소의 제목(`"…"`)·앞뒤 `<>`는 뗀다.
pub fn figure_targets(line: &str) -> Vec<String> {
    let line = blank_inline_code(line);
    let mut out = Vec::new();
    for m in EMBED.captures_iter(&line) {
        let target = m[1].split('|').next().unwrap_or("").trim();
        if is_image_target(target) {
            out.push(target.to_string());
        }
    }
    for m in MD_IMG.captures_iter(&line) {
        let raw = m[2].trim();
        let raw = match raw.strip_prefix('<') {
            Some(r) => r.split('>').next().unwrap_or(r),
            None => raw.split_whitespace().next().unwrap_or(""),
        };
        out.push(raw.to_string());
    }
    for m in HTML_IMG.find_iter(&line) {
        let mut src = String::new();
        for a in ATTR.captures_iter(m.as_str()) {
            let (key, val) = match a.get(1) {
                Some(k) => (k.as_str(), a.get(2).map_or("", |v| v.as_str())),
                None => (a.get(3).map_or("", |v| v.as_str()), a.get(4).map_or("", |v| v.as_str())),
            };
            if key.eq_ignore_ascii_case("src") {
                src = val.to_string();
            }
        }
        out.push(src);
    }
    out
}

/// 표와 그림을 한 번에 훑는다(원본 `MdScanTablesAndFigures`).
pub fn tables_and_figures(text: &str) -> (Vec<Entry>, Vec<Entry>) {
    let lines = split_lines(text);
    let fence = fence_lines(text);
    (tables_in(&lines, &fence), figures_in(&lines, &fence))
}

/// 제목·표·그림을 목차 줄 배열로(원본 `MdBuildOutlineRows`).
pub fn build_rows(heads: &[Heading], tables: &[Entry], figures: &[Entry]) -> Vec<Row> {
    // 표·그림을 줄 차례로 한 줄에(같은 줄이면 표 먼저)
    let mut marks: Vec<(RowKind, &Entry)> = Vec::with_capacity(tables.len() + figures.len());
    let (mut ti, mut fi) = (0, 0);
    while ti < tables.len() || fi < figures.len() {
        let take_table = fi >= figures.len() || (ti < tables.len() && tables[ti].line <= figures[fi].line);
        if take_table {
            marks.push((RowKind::Table, &tables[ti]));
            ti += 1;
        } else {
            marks.push((RowKind::Figure, &figures[fi]));
            fi += 1;
        }
    }
    let mark_row = |(kind, e): (RowKind, &Entry), depth: usize| Row { kind, text: e.name.clone(), number: e.number, line: e.line, end: e.end, depth };
    let mut out = Vec::with_capacity(heads.len() + marks.len());
    let mut levels: Vec<usize> = Vec::new();
    let mut mi = 0;
    let mut last_depth: Option<usize> = None;
    let mark_depth = |d: Option<usize>| d.map_or(0, |d| d + 1);
    for h in heads {
        while mi < marks.len() && marks[mi].1.line < h.line {
            out.push(mark_row(marks[mi], mark_depth(last_depth)));
            mi += 1;
        }
        while levels.last().is_some_and(|&l| l >= h.level) {
            levels.pop();
        }
        let depth = levels.len();
        out.push(Row { kind: RowKind::Heading(h.level.clamp(1, 6)), text: h.title.clone(), number: 0, line: h.line, end: h.line, depth });
        last_depth = Some(depth);
        levels.push(h.level);
    }
    while mi < marks.len() {
        out.push(mark_row(marks[mi], mark_depth(last_depth)));
        mi += 1;
    }
    out
}

/// 원문 하나로 목차 줄 전부.
pub fn outline_rows(text: &str) -> Vec<Row> {
    let heads = headings(text);
    let (t, f) = tables_and_figures(text);
    build_rows(&heads, &t, &f)
}

/// 목차의 세 묶음(각각 문서 순서). 제목은 [`outline_rows`]의 깊이 그대로(0 = 최상위 제목), 그림·표는 깊이 0.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutlineGroups {
    pub headings: Vec<Row>,
    pub figures: Vec<Row>,
    pub tables: Vec<Row>,
    /// 연결된 문서(앞맺음 `links:`).
    pub links: Vec<Row>,
}

/// 섞인 목차 줄([`outline_rows`])을 세 묶음으로 나눈다(한 번 훑기). 번호는 이미 문서 전체에서 위에서 아래로 매겨져 있다
/// ([`tables_and_figures`]) — 제목 밑이 아니라 문서 순서. 묶음 머리 줄은 버린다(섞인 줄을 넣는다).
pub fn groups_of(rows: &[Row]) -> OutlineGroups {
    let mut g = OutlineGroups::default();
    for r in rows {
        match r.kind {
            RowKind::Heading(_) => g.headings.push(r.clone()),
            RowKind::Figure => g.figures.push(Row { depth: 0, ..r.clone() }),
            RowKind::Table => g.tables.push(Row { depth: 0, ..r.clone() }),
            RowKind::Link => g.links.push(Row { depth: 0, ..r.clone() }),
            RowKind::Group(_) => {}
        }
    }
    g
}

impl OutlineGroups {
    /// 화면에 그릴 평평한 줄: 비지 않은 묶음마다 머리 줄(깊이 0, `number` = 항목 수, `line` = 첫 항목 줄) + 항목(깊이 +1).
    /// 비어 있는 묶음은 머리 줄도 없다.
    pub fn rows(&self) -> Vec<Row> {
        let mut out = Vec::with_capacity(self.headings.len() + self.figures.len() + self.tables.len() + self.links.len() + 4);
        for (group, items) in [(Group::Headings, &self.headings), (Group::Figures, &self.figures), (Group::Tables, &self.tables), (Group::Links, &self.links)] {
            let Some(first) = items.first() else { continue };
            out.push(Row { kind: RowKind::Group(group), text: String::new(), number: items.len(), line: first.line, end: first.line, depth: 0 });
            out.extend(items.iter().map(|r| Row { depth: r.depth + 1, ..r.clone() }));
        }
        out
    }
}

/// 원문 하나로 묶은 목차 줄(목차 도구 창).
pub fn grouped_outline_rows(text: &str) -> Vec<Row> {
    let mut g = groups_of(&outline_rows(text));
    g.links = link_rows(text);
    g.rows()
}

/// 앞맺음 `links:` 의 연결 문서 줄들(깊이 0).
pub fn link_rows(text: &str) -> Vec<Row> {
    crate::frontmatter::front_links(text)
        .into_iter()
        .enumerate()
        .map(|(n, (line, target))| Row { kind: RowKind::Link, text: target, number: n + 1, line, end: line, depth: 0 })
        .collect()
}

/// 절 하나를 옮긴 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reordered {
    /// 첫 제목 줄부터 문서 끝까지 갈아 끼울 줄들.
    pub lines: Vec<String>,
    /// 갈아 끼울 시작 줄(= 첫 제목 줄).
    pub from_line: usize,
    /// 옮긴 절이 새로 놓인 줄(0부터).
    pub moved_at: usize,
}

/// 절 순서를 다시 쓴다(원본 `ReorderSections`). `order`는 옮긴 뒤 **제목 줄 번호의 차례**(표·그림 줄은 건너뜀),
/// `moved`는 옮긴 절의 원래 제목 줄.
///
/// 원본 규칙: 한 제목의 몫은 다음 제목 직전까지(단계 무관 — 자식은 제 차례에 따로 온다). 지금 제목 하나하나가 `order`에
/// 정확히 한 번씩 있어야 한다 — 아니면(옛 줄 번호) `None`(아무것도 안 고친다: 짝 없는 절이 조용히 사라지는 것을 막는다).
/// 첫 제목 앞(앞맺음·머리글)은 건드리지 않는다. 옮긴 뒤 제목 앞이 비어 있지 않으면 빈 줄 하나만 끼운다(줄을 지우지 않는다).
pub fn reorder_sections(text: &str, order: &[usize], moved: usize) -> Option<Reordered> {
    let heads = headings(text);
    if heads.is_empty() || order.is_empty() {
        return None;
    }
    let lines = split_lines(text);
    let ranges: Vec<(usize, usize)> = heads
        .iter()
        .enumerate()
        .map(|(i, h)| (h.line, heads.get(i + 1).map_or(lines.len().saturating_sub(1), |n| n.line - 1)))
        .collect();
    let at = |line: usize| heads.iter().position(|h| h.line == line);
    let mut seen = vec![false; heads.len()];
    let mut matched = 0;
    for &l in order {
        let Some(i) = at(l) else { continue };
        if seen[i] {
            return None;
        }
        seen[i] = true;
        matched += 1;
    }
    if matched != heads.len() {
        return None;
    }
    let from_line = heads[0].line;
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut moved_at = None;
    for &l in order {
        let Some(i) = at(l) else { continue };
        let (a, b) = ranges[i];
        if out.last().is_some_and(|p: &String| !p.trim().is_empty()) && lines[a].trim_start().starts_with('#') {
            out.push(String::new());
        }
        if l == moved {
            moved_at = Some(from_line + out.len());
        }
        out.extend(lines[a..=b].iter().map(|s| s.to_string()));
    }
    Some(Reordered { lines: out, from_line, moved_at: moved_at.unwrap_or(from_line) })
}

/// 목차에서 `from`번째 줄(제목)을 `to`번째 줄 앞으로 옮겼을 때의 제목 줄 차례. 하위 절(더 깊은 줄)은 함께 따라간다
/// (원본 트리 끌기 — 노드를 옮기면 자식도 함께). `to`가 옮길 무리 안이거나 제목이 아니면 `None`.
pub fn drag_order(rows: &[Row], from: usize, to: usize) -> Option<Vec<usize>> {
    let RowKind::Heading(_) = rows.get(from)?.kind else { return None };
    let depth = rows[from].depth;
    // 무리의 끝: 같거나 얕은 다음 제목, 또는 다음 묶음 머리 줄(묶은 줄에서 마지막 제목 무리가 그림·표 묶음까지 먹지 않게)
    let end = rows[from + 1..]
        .iter()
        .position(|r| r.depth <= depth && matches!(r.kind, RowKind::Heading(_) | RowKind::Group(_)))
        .map_or(rows.len(), |p| from + 1 + p);
    if (from..=end).contains(&to) && to != end {
        return None;
    }
    if to == end {
        return None;
    }
    let mut order: Vec<&Row> = rows.iter().collect();
    let block: Vec<&Row> = order.drain(from..end).collect();
    let at = if to > end { to - (end - from) } else { to };
    let at = at.min(order.len());
    order.splice(at..at, block);
    Some(order.into_iter().filter(|r| matches!(r.kind, RowKind::Heading(_))).map(|r| r.line).collect())
}

// ── 접기(목차 도구 창) ───────────────────────────────────────────────────────
//
// 접힘은 줄 번호가 아니라 **제목 정체성**으로 기억한다: `단계:같은 (단계, 글) 제목 중 몇 번째(0부터):글`. 앞에 다른 제목을 더하거나
// 본문을 고쳐 줄 번호가 바뀌어도, 절을 끌어 옮겨도 키는 그대로다. 제목 글을 고치면 새 제목이 되어 펼쳐진다(옛 키는 남아 있다가
// 글을 되돌리면 다시 접힌다). 같은 글·같은 단계 제목의 차례가 바뀌면 그 둘의 접힘이 서로 바뀔 수 있다(드문 경우 — 받아들인다).

/// 줄마다 접힘 키(제목과 묶음 머리 줄만, 표·그림은 `None`). 묶음 머리 줄은 [`Group::key`].
pub fn heading_keys(rows: &[Row]) -> Vec<Option<String>> {
    let mut seen: std::collections::HashMap<(usize, &str), usize> = std::collections::HashMap::new();
    rows.iter()
        .map(|r| {
            if let RowKind::Group(g) = r.kind {
                return Some(g.key().to_string());
            }
            let RowKind::Heading(level) = r.kind else { return None };
            let n = seen.entry((level, r.text.as_str())).or_insert(0);
            let key = format!("{level}:{n}:{}", r.text);
            *n += 1;
            Some(key)
        })
        .collect()
}

/// 줄마다 접을 것(하위 제목·표·그림)이 있는가. 제목·묶음 머리 줄 바로 다음 줄이 더 깊으면 있다(하위는 늘 바로 뒤에 온다).
pub fn has_children(rows: &[Row]) -> Vec<bool> {
    (0..rows.len())
        .map(|i| matches!(rows[i].kind, RowKind::Heading(_) | RowKind::Group(_)) && rows.get(i + 1).is_some_and(|n| n.depth > rows[i].depth))
        .collect()
}

/// 보이는 줄의 차례. `folded[i]`가 참인 제목의 하위(더 깊은 뒤 줄)는 빠진다. 한 번 훑기(O(n)).
pub fn visible_rows(rows: &[Row], folded: &[bool]) -> Vec<usize> {
    let mut out = Vec::with_capacity(rows.len());
    let mut hide_deeper_than: Option<usize> = None;
    for (i, r) in rows.iter().enumerate() {
        if let Some(d) = hide_deeper_than {
            if r.depth > d {
                continue;
            }
            hide_deeper_than = None;
        }
        out.push(i);
        if folded.get(i).copied().unwrap_or(false) {
            hide_deeper_than = Some(r.depth);
        }
    }
    out
}

/// `i`번째 줄을 품은 제목·묶음 머리 줄(가까운 것부터). 뒤로 가며 더 얕은 제목(묶은 줄이면 마지막에 묶음 머리 줄)을 모은다.
pub fn heading_ancestors(rows: &[Row], i: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let Some(mut depth) = rows.get(i).map(|r| r.depth) else { return out };
    for j in (0..i).rev() {
        if depth == 0 {
            break;
        }
        if matches!(rows[j].kind, RowKind::Heading(_) | RowKind::Group(_)) && rows[j].depth < depth {
            out.push(j);
            depth = rows[j].depth;
        }
    }
    out
}

/// 캐럿 줄이 든 절의 제목(캐럿 줄 이하에서 가장 가까운 제목).
pub fn current_heading(rows: &[Row], caret_line: usize) -> Option<usize> {
    rows.iter().rposition(|r| matches!(r.kind, RowKind::Heading(_)) && r.line <= caret_line)
}

/// 캐럿 줄에 있는 그림(그 줄의 첫 그림 — 한 줄에 여럿이면 첫 것만 칠한다).
pub fn current_figure(rows: &[Row], caret_line: usize) -> Option<usize> {
    rows.iter().position(|r| r.kind == RowKind::Figure && r.line == caret_line)
}

/// 캐럿 줄을 품은 표(머리글 줄 ~ 마지막 행).
pub fn current_table(rows: &[Row], caret_line: usize) -> Option<usize> {
    rows.iter().position(|r| r.kind == RowKind::Table && r.line <= caret_line && caret_line <= r.end)
}

/// 접힌 제목 키 집합에서 줄마다 접힘(접을 것이 없는 제목은 접힌 것으로 치지 않는다).
pub fn folded_flags(keys: &[Option<String>], kids: &[bool], folds: &std::collections::BTreeSet<String>) -> Vec<bool> {
    keys.iter().zip(kids).map(|(k, &kid)| kid && k.as_ref().is_some_and(|k| folds.contains(k))).collect()
}

/// `i`번째 줄이 보이도록 품은 제목을 모두 편다. 바뀌었으면 참. 묶음 머리 줄은 펴지 않는다(사용자가 접은 묶음은 그대로 둔다).
pub fn reveal(rows: &[Row], keys: &[Option<String>], folds: &mut std::collections::BTreeSet<String>, i: usize) -> bool {
    let mut changed = false;
    for a in heading_ancestors(rows, i) {
        if !matches!(rows[a].kind, RowKind::Heading(_)) {
            continue;
        }
        if let Some(k) = keys.get(a).and_then(Option::as_ref) {
            changed |= folds.remove(k);
        }
    }
    changed
}

/// 「목차」 묶음 머리 줄의 키인가(모두 접기는 이 묶음을 접지 않고 편다 — 최상위 제목이 보이게).
pub fn is_headings_group(k: &str) -> bool {
    k == Group::Headings.key()
}

/// 펼쳐진(접을 것이 있는데 안 접힌) 제목·그림/표 묶음이 하나라도 있는가 — 머리 줄 단추가 「모두 접기」인지 「모두 펼치기」인지
/// 정한다. 「목차」 묶음 자체는 세지 않는다(모두 접은 상태에서도 펼쳐 두는 줄이다).
pub fn any_expanded(keys: &[Option<String>], kids: &[bool], folds: &std::collections::BTreeSet<String>) -> bool {
    keys.iter().zip(kids).any(|(k, &kid)| kid && k.as_ref().is_some_and(|k| !is_headings_group(k) && !folds.contains(k)))
}

/// 모두 접기: 접을 것이 있는 제목과 그림·표 묶음을 모두 접는다(최상위 제목만 보인다. 하나를 펴면 그 아래도 한 단씩 접혀 있다 —
/// 탐색기와 같은 계단식). 「목차」 묶음은 펴 둔다(접혀 있었으면 편다).
pub fn fold_all(keys: &[Option<String>], kids: &[bool], folds: &mut std::collections::BTreeSet<String>) {
    for (k, &kid) in keys.iter().zip(kids) {
        let Some(k) = k else { continue };
        if is_headings_group(k) {
            folds.remove(k);
        } else if kid {
            folds.insert(k.clone());
        }
    }
}

/// 모두 접기/펼치기 토글(머리 줄 단추): 펼친 것이 있으면 모두 접고, 없으면 모두 편다(지금 문서의 키만 지운다 — 다른 키는 둔다).
pub fn toggle_all(keys: &[Option<String>], kids: &[bool], folds: &mut std::collections::BTreeSet<String>) {
    if any_expanded(keys, kids, folds) {
        fold_all(keys, kids, folds);
    } else {
        for k in keys.iter().flatten() {
            folds.remove(k);
        }
    }
}

/// `i`번째 줄의 부모 제목(가장 가까운 품은 제목).
pub fn parent_heading(rows: &[Row], i: usize) -> Option<usize> {
    heading_ancestors(rows, i).first().copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 앞맺음 `links:` 는 목차의 마지막 묶음 「연결된 문서」가 된다(제목·표·그림 묶음은 그대로).
    #[test]
    fn linked_documents_group_comes_last_and_only_when_present() {
        let rows = grouped_outline_rows("---
links: [a.md, b.md]
---
# 제목
");
        let kinds: Vec<RowKind> = rows.iter().map(|r| r.kind).collect();
        assert_eq!(
            kinds,
            [RowKind::Group(Group::Headings), RowKind::Heading(1), RowKind::Group(Group::Links), RowKind::Link, RowKind::Link]
        );
        let head = &rows[2];
        assert_eq!((head.number, head.depth), (2, 0), "머리 줄은 항목 수");
        assert_eq!((rows[3].text.as_str(), rows[3].number, rows[3].line, rows[3].depth), ("a.md", 1, 1, 1));
        assert_eq!(rows[4].text, "b.md");
        // 연결이 없으면 묶음도 없다
        assert!(grouped_outline_rows("# 제목
").iter().all(|r| !matches!(r.kind, RowKind::Link | RowKind::Group(Group::Links))));
        assert_eq!(Group::Links.key(), "#group:links");
    }

    #[test]
    fn tables_skip_fences_and_hr() {
        let text = "# 가\n\n| 언어 | 토큰 |\n|---|:-:|\n| a | b |\n\n문단\n---\n```\n| x | y |\n|---|---|\n```\n";
        let (t, _) = tables_and_figures(text);
        // 이름 = 첫 머리글 칸, 끝 = 마지막 행(빈 줄 앞)
        assert_eq!(t, vec![Entry { line: 2, number: 1, name: "언어".into(), end: 4 }]);
    }

    #[test]
    fn single_cell_needs_pipe() {
        assert!(!is_delimiter("---"));
        assert!(is_delimiter("|---|"));
        assert!(!is_delimiter("|-:-|"));
    }

    #[test]
    fn figures_all_forms() {
        let text = "![고양이](a/cat.png) ![](b/dog.jpg?x=1)\n<img src='c/z.png' alt=\"\">\n![[p.png|320]] ![[note.md]] `![코드](x.png)`\n";
        let (_, f) = tables_and_figures(text);
        let names: Vec<_> = f.iter().map(|e| (e.line, e.name.as_str())).collect();
        assert_eq!(names, vec![(0, "고양이"), (0, "dog.jpg"), (1, "z.png"), (2, "p.png")]);
    }

    #[test]
    fn rows_nest_under_headings() {
        let text = "![앞](a.png)\n# 가\n### 다\n| a | b |\n|---|---|\n## 나\n";
        let rows = outline_rows(text);
        let got: Vec<_> = rows.iter().map(|r| (r.kind, r.depth, r.line)).collect();
        assert_eq!(
            got,
            vec![(RowKind::Figure, 0, 0), (RowKind::Heading(1), 0, 1), (RowKind::Heading(3), 1, 2), (RowKind::Table, 2, 3), (RowKind::Heading(2), 1, 5)]
        );
    }

    #[test]
    fn reorder_moves_section_and_keeps_front() {
        let text = "---\nt: 1\n---\n# 가\n가 본문\n# 나\n나 본문";
        // 나를 가 앞으로
        let r = reorder_sections(text, &[5, 3], 5).unwrap();
        assert_eq!(r.from_line, 3);
        assert_eq!(r.lines, vec!["# 나", "나 본문", "", "# 가", "가 본문"]);
        assert_eq!(r.moved_at, 3);
        // 옛 줄 번호면 손대지 않는다
        assert!(reorder_sections(text, &[5, 4], 5).is_none());
        assert!(reorder_sections(text, &[5], 5).is_none());
    }

    #[test]
    fn drag_carries_children() {
        let text = "# A\n## A1\n# B\n";
        let rows = outline_rows(text);
        // B(2) 를 A(0) 앞으로
        assert_eq!(drag_order(&rows, 2, 0), Some(vec![2, 0, 1]));
        // A(무리 0..2) 를 끝으로
        assert_eq!(drag_order(&rows, 0, 3), Some(vec![2, 0, 1]));
        // 자기 무리 안으로는 안 됨
        assert_eq!(drag_order(&rows, 0, 1), None);
    }

    fn set(keys: &[&str]) -> std::collections::BTreeSet<String> {
        keys.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn folding_hides_descendants_only() {
        // 0 #A, 1 ##A1, 2 표, 3 ###A1a, 4 ##A2, 5 #B
        let text = "# A\n## A1\n| a | b |\n|---|---|\n### A1a\n## A2\n# B\n";
        let rows = outline_rows(text);
        assert_eq!(rows.len(), 6);
        let keys = heading_keys(&rows);
        let kids = has_children(&rows);
        assert_eq!(kids, vec![true, true, false, false, false, false]);
        // A1 접기 → 표·A1a 숨김
        let f = folded_flags(&keys, &kids, &set(&["2:0:A1"]));
        assert_eq!(visible_rows(&rows, &f), vec![0, 1, 4, 5]);
        // A 접기 → 아래 모두 숨김(B 는 보임)
        let f = folded_flags(&keys, &kids, &set(&["1:0:A", "2:0:A1"]));
        assert_eq!(visible_rows(&rows, &f), vec![0, 5]);
        // 자식 없는 제목의 키는 접힘으로 치지 않는다
        let f = folded_flags(&keys, &kids, &set(&["1:0:B"]));
        assert_eq!(visible_rows(&rows, &f), vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn identity_keys_survive_inserted_headings() {
        let a = heading_keys(&outline_rows("# 소개\n## 같은\n## 같은\n"));
        assert_eq!(a, vec![Some("1:0:소개".into()), Some("2:0:같은".into()), Some("2:1:같은".into())]);
        // 앞에 다른 제목·본문을 더해도 그 제목의 키는 같다
        let rows = outline_rows("# 머리\n본문\n\n# 소개\n## 같은\n## 같은\n");
        let b = heading_keys(&rows);
        assert_eq!(&b[1..], &a[..]);
        assert_eq!(rows[1].line, 3, "줄 번호는 바뀌었다");
    }

    #[test]
    fn reveal_unfolds_ancestors_of_current_heading() {
        let text = "# A\n## A1\n### A1a\n본문\n# B\n";
        let rows = outline_rows(text);
        let keys = heading_keys(&rows);
        let mut folds = set(&["1:0:A", "2:0:A1", "1:0:B"]);
        let cur = current_heading(&rows, 3).unwrap();
        assert_eq!(cur, 2, "캐럿 줄 3 → A1a");
        assert_eq!(heading_ancestors(&rows, cur), vec![1, 0]);
        assert!(reveal(&rows, &keys, &mut folds, cur));
        assert_eq!(folds, set(&["1:0:B"]), "조상만 편다");
        assert!(!reveal(&rows, &keys, &mut folds, cur), "이미 보이면 바뀐 것 없음");
        assert_eq!(parent_heading(&rows, 2), Some(1));
        assert_eq!(parent_heading(&rows, 0), None);
    }

    #[test]
    fn toggle_all_folds_then_unfolds() {
        let rows = outline_rows("# A\n## A1\n# B\n## B1\n### B1a\n# C\n");
        let keys = heading_keys(&rows);
        let kids = has_children(&rows);
        let mut folds = set(&["9:0:다른 문서"]);
        assert!(any_expanded(&keys, &kids, &folds));
        toggle_all(&keys, &kids, &mut folds);
        assert_eq!(folds, set(&["1:0:A", "1:0:B", "2:0:B1", "9:0:다른 문서"]), "자식 있는 제목만");
        let f = folded_flags(&keys, &kids, &folds);
        assert_eq!(visible_rows(&rows, &f), vec![0, 2, 5], "최상위만 보인다");
        assert!(!any_expanded(&keys, &kids, &folds));
        toggle_all(&keys, &kids, &mut folds);
        assert_eq!(folds, set(&["9:0:다른 문서"]), "지금 문서 키만 지운다");
    }

    /// 묶음: 제목·그림·표를 나누고, 번호는 문서 순서, 비어 있는 묶음은 머리 줄도 없다.
    #[test]
    fn groups_split_number_and_skip_empty() {
        // 줄 0 그림, 1 #가, 2 ###다, 3~5 표, 6 그림 두 개, 7 ##나, 9~10 표
        let text = "![앞](a.png)\n# 가\n### 다\n| 칸A | 칸B |\n|---|---|\n| 1 | 2 |\n![x](b.png) <img src='c.svg'>\n## 나\n\n| 둘 |\n|---|\n";
        let g = groups_of(&outline_rows(text));
        assert_eq!(g.headings.iter().map(|r| (r.text.as_str(), r.depth)).collect::<Vec<_>>(), vec![("가", 0), ("다", 1), ("나", 1)]);
        assert_eq!(g.figures.iter().map(|r| (r.number, r.line, r.text.as_str())).collect::<Vec<_>>(), vec![(1, 0, "앞"), (2, 6, "x"), (3, 6, "c.svg")]);
        assert_eq!(g.tables.iter().map(|r| (r.number, r.line, r.end, r.text.as_str())).collect::<Vec<_>>(), vec![(1, 3, 6, "칸A"), (2, 9, 10, "둘")], "GFM: 빈 줄 없이 이어진 그림 줄도 표의 행");
        let rows = g.rows();
        let got: Vec<_> = rows.iter().map(|r| (r.kind, r.depth, r.number)).collect();
        assert_eq!(
            got,
            vec![
                (RowKind::Group(Group::Headings), 0, 3),
                (RowKind::Heading(1), 1, 0),
                (RowKind::Heading(3), 2, 0),
                (RowKind::Heading(2), 2, 0),
                (RowKind::Group(Group::Figures), 0, 3),
                (RowKind::Figure, 1, 1),
                (RowKind::Figure, 1, 2),
                (RowKind::Figure, 1, 3),
                (RowKind::Group(Group::Tables), 0, 2),
                (RowKind::Table, 1, 1),
                (RowKind::Table, 1, 2),
            ]
        );
        // 빈 묶음 생략
        let only = grouped_outline_rows("# 가\n## 나\n");
        assert_eq!(only.iter().filter(|r| matches!(r.kind, RowKind::Group(_))).count(), 1);
        let pics = grouped_outline_rows("![a](a.png)\n");
        assert_eq!(pics.iter().map(|r| r.kind).collect::<Vec<_>>(), vec![RowKind::Group(Group::Figures), RowKind::Figure]);
        assert!(grouped_outline_rows("본문만\n").is_empty());
        // 문서를 고쳐 순서가 바뀌면 번호도 다시
        let g2 = groups_of(&outline_rows("![새](n.png)\n![앞](a.png)\n"));
        assert_eq!(g2.figures.iter().map(|r| (r.number, r.text.as_str())).collect::<Vec<_>>(), vec![(1, "새"), (2, "앞")]);
    }

    /// 묶은 줄의 접힘 키: 묶음은 `#group:…`, 제목 키는 섞인 줄 때와 같다(옛 세션의 제목 키가 그대로 유효).
    #[test]
    fn grouped_keys_keep_old_heading_keys() {
        let text = "# A\n## A1\n| a | b |\n|---|---|\n# A\n![p](p.png)\n";
        let old: Vec<String> = heading_keys(&outline_rows(text)).into_iter().flatten().collect();
        let rows = grouped_outline_rows(text);
        let keys = heading_keys(&rows);
        let new: Vec<String> = keys.iter().flatten().cloned().collect();
        assert_eq!(new, vec!["#group:headings", "1:0:A", "2:0:A1", "1:1:A", "#group:images", "#group:tables"]);
        assert_eq!(new.iter().filter(|k| !k.starts_with('#')).cloned().collect::<Vec<_>>(), old);
        // 옛 세션: 표가 밑에 있어 접을 수 있던 A1 은 이제 접을 것이 없다 — 키는 남지만 접힘으로 치지 않는다
        let kids = has_children(&rows);
        let f = folded_flags(&keys, &kids, &set(&["2:0:A1", "1:0:A", "모르는 키"]));
        let vis: Vec<_> = visible_rows(&rows, &f).into_iter().map(|i| rows[i].kind).collect();
        assert_eq!(
            vis,
            vec![RowKind::Group(Group::Headings), RowKind::Heading(1), RowKind::Heading(1), RowKind::Group(Group::Figures), RowKind::Figure, RowKind::Group(Group::Tables), RowKind::Table]
        );
        // 묶음 접기 → 그 묶음 항목만 숨김
        let f = folded_flags(&keys, &kids, &set(&["#group:images", "#group:headings"]));
        let vis: Vec<_> = visible_rows(&rows, &f).into_iter().map(|i| rows[i].kind).collect();
        assert_eq!(vis, vec![RowKind::Group(Group::Headings), RowKind::Group(Group::Figures), RowKind::Group(Group::Tables), RowKind::Table]);
    }

    /// 현재 항목: 제목(캐럿 줄 이하 가장 가까운) + 그 줄의 첫 그림 + 캐럿 줄을 품은 표. 묶음이 접혀 있으면 reveal 은 제목 조상만 편다.
    #[test]
    fn current_items_and_reveal_respect_groups() {
        // 0 #A, 1 ##A1, 2 그림 둘, 3~5 표
        let text = "# A\n## A1\n![x](x.png) ![y](y.png)\n| h | i |\n|---|---|\n| 1 | 2 |\n";
        let rows = grouped_outline_rows(text);
        let keys = heading_keys(&rows);
        assert_eq!(current_heading(&rows, 2).map(|i| rows[i].text.as_str()), Some("A1"));
        assert_eq!(current_figure(&rows, 2).map(|i| rows[i].text.as_str()), Some("x"), "한 줄 여럿이면 첫 그림");
        assert_eq!(current_figure(&rows, 3), None);
        for line in 3..=5 {
            assert_eq!(current_table(&rows, line).map(|i| rows[i].number), Some(1), "표 안 {line}줄");
        }
        assert_eq!(current_table(&rows, 2), None);
        let a1 = current_heading(&rows, 2).unwrap();
        // 조상 = A, 「목차」 묶음 머리 줄
        assert_eq!(heading_ancestors(&rows, a1).iter().map(|&i| rows[i].kind).collect::<Vec<_>>(), vec![RowKind::Heading(1), RowKind::Group(Group::Headings)]);
        let mut folds = set(&["1:0:A", "#group:headings"]);
        assert!(reveal(&rows, &keys, &mut folds, a1));
        assert_eq!(folds, set(&["#group:headings"]), "묶음은 펴지 않는다");
        // 그림 항목의 부모 = 그림 묶음, 묶음의 부모 없음
        let fig = current_figure(&rows, 2).unwrap();
        assert_eq!(parent_heading(&rows, fig).map(|i| rows[i].kind), Some(RowKind::Group(Group::Figures)));
        assert_eq!(parent_heading(&rows, 0), None);
    }

    /// 모두 접기 토글: 하위 제목 + 그림·표 묶음을 접고 「목차」 묶음은 펴 둔다. 모두 접힌 상태면 되살린다.
    #[test]
    fn toggle_all_folds_groups_but_keeps_headings_open() {
        let rows = grouped_outline_rows("# A\n## A1\n# B\n![p](p.png)\n| a |\n|---|\n");
        let keys = heading_keys(&rows);
        let kids = has_children(&rows);
        let mut folds = set(&["#group:headings"]);
        assert!(any_expanded(&keys, &kids, &folds));
        toggle_all(&keys, &kids, &mut folds);
        assert_eq!(folds, set(&["1:0:A", "#group:images", "#group:tables"]));
        let f = folded_flags(&keys, &kids, &folds);
        let vis: Vec<_> = visible_rows(&rows, &f).into_iter().map(|i| rows[i].kind).collect();
        assert_eq!(vis, vec![RowKind::Group(Group::Headings), RowKind::Heading(1), RowKind::Heading(1), RowKind::Group(Group::Figures), RowKind::Group(Group::Tables)]);
        assert!(!any_expanded(&keys, &kids, &folds));
        toggle_all(&keys, &kids, &mut folds);
        assert!(folds.is_empty());
        // 그림·표만 있는 문서도 묶음을 접는다
        let rows = grouped_outline_rows("![p](p.png)\n");
        let (keys, kids) = (heading_keys(&rows), has_children(&rows));
        let mut folds = set(&[]);
        toggle_all(&keys, &kids, &mut folds);
        assert_eq!(folds, set(&["#group:images"]));
    }

    /// 묶은 줄에서 끌기: 마지막 제목 무리는 그림·표 묶음을 먹지 않고, 그림 묶음 머리 줄 앞(= 제목들 끝)에 놓을 수 있다.
    #[test]
    fn drag_in_grouped_rows_stays_in_headings() {
        let text = "# A\n## A1\n# B\n![p](p.png)\n";
        let rows = grouped_outline_rows(text);
        // 0 목차, 1 A, 2 A1, 3 B, 4 그림 묶음, 5 그림
        assert_eq!(drag_order(&rows, 1, 4), Some(vec![2, 0, 1]), "A 를 제목 끝으로");
        assert_eq!(drag_order(&rows, 3, 1), Some(vec![2, 0, 1]), "B 를 A 앞으로");
        assert_eq!(drag_order(&rows, 3, 4), None, "B 바로 뒤 = 제자리");
        assert_eq!(drag_order(&rows, 5, 1), None, "그림은 끌지 않는다");
        assert_eq!(drag_order(&rows, 0, 4), None, "묶음 머리 줄도 끌지 않는다");
    }

    #[test]
    fn drag_of_folded_heading_carries_hidden_children() {
        // A(접힘) 아래 A1·표가 숨어 있어도 끌면 함께 옮겨진다(끌기는 숨김과 무관하게 전체 줄로 계산)
        let text = "# A\n## A1\n| a | b |\n|---|---|\n# B\n본문\n";
        let rows = outline_rows(text);
        let keys = heading_keys(&rows);
        let kids = has_children(&rows);
        let f = folded_flags(&keys, &kids, &set(&["1:0:A"]));
        let vis = visible_rows(&rows, &f);
        assert_eq!(vis, vec![0, 3]);
        // 보이는 끝 빈 자리(rows.len()) 로 A 를 끌면 A·A1 이 B 뒤로
        let order = drag_order(&rows, 0, rows.len()).unwrap();
        let r = reorder_sections(text, &order, 0).unwrap();
        // (숨은 A1·표까지 줄 범위가 맞다. 붙어 있던 제목 사이에 빈 줄 하나가 끼는 것은 원본 `ReorderSections` 규칙)
        assert_eq!(r.lines, vec!["# B", "본문", "", "# A", "", "## A1", "| a | b |", "|---|---|"]);
        // 접힌 A 위에 B 를 놓으면 A 의 앞(안이 아니라)
        let order = drag_order(&rows, 3, 0).unwrap();
        assert_eq!(order, vec![4, 0, 1]);
        // 옮긴 뒤에도 키는 같다
        let moved = outline_rows(&r.lines.join("\n"));
        assert!(heading_keys(&moved).contains(&Some("1:0:A".into())));
    }
}
