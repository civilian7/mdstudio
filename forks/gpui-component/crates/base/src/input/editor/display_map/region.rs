//! lumiStudio 추가 (새 파일, forks/CHANGES.md): 영역(구역) 지시어 접기.
//!
//! 지시어 꼴은 편집기 옵션 [`RegionMarkers`]로 고른다(`EditorState::region_markers`):
//! - [`RegionMarkers::Delphi`](기본): Delphi `{$REGION 이름}` … `{$ENDREGION}`만. 언어와 무관한 줄 스캔이다
//!   (여러 줄 문자열·주석 안의 지시어 줄도 후보가 된다).
//! - [`RegionMarkers::Sql`]: `{$…}` + SQL 줄 주석 `-- region 이름` … `-- endregion`(DataGrip 꼴; `--region`,
//!   `-- #region`도). 작은따옴표·큰따옴표·백틱 문자열과 `/* */` 블록 주석 안의 줄은 뺀다(`{$…}`는 블록 주석 안도 후보 —
//!   SQL 처리가 블록 주석 안 지시어도 가리므로 같은 규칙).
//! - [`RegionMarkers::Js`]: JS 줄 주석 `// #region 이름` … `// #endregion`(VS Code 꼴; `//region`, `// region`도)만.
//!   `{$…}`는 JS 문법이 아니라(블록 + 식별자) 보지 않는다. 문자열(`'` `"`는 줄 끝까지, 백틱은 여러 줄)·블록 주석 안은 뺀다.
//!
//! 끝까지 닫히지 않은 문자열·블록 주석은 없는 것으로 친다(입력 중인 `'` 하나로 아래 영역이 모두 사라지지 않게).
//!
//! 규칙(Delphi `{$REGION}`/`{$ENDREGION}`에 맞춤):
//! - 지시어는 한 줄에 혼자 있어야 한다(앞뒤 공백만 허용). `{`와 `$`, `$`와 이름은 붙어 있어야 한다.
//! - 이름은 대소문자를 가리지 않는다. `{$REGION 'Name'}`의 작은따옴표는 벗긴다.
//! - `{$ENDREGION}` 뒤의 글(`{$ENDREGION 'x'}`)은 무시한다. `{$END REGION}`은 Delphi에 없으므로 지시어가 아니다.
//! - 중첩된다(꼴이 섞여도 짝이 된다). 짝 없는 끝과 닫히지 않은 시작은 무시한다(파일 끝까지 접지 않는다).
//! - 가운데 줄이 없는 영역(바로 다음 줄이 끝)은 숨길 것이 없어 접기 후보가 아니다([`region_pairs`]에는 있다).

use ropey::Rope;

use super::folding::FoldRange;
use crate::input::rope_ext::RopeExt as _;

/// 영역 지시어 한 줄.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionDirective {
    /// `{$REGION}`(이름 없음) 또는 `{$REGION 이름}`.
    Begin(Option<String>),
    /// `{$ENDREGION}`.
    End,
}

/// 줄 하나가 영역 지시어인지 본다. 줄바꿈(`\r`, `\n`)이 붙어 있어도 된다.
pub fn parse_region_directive(line: &str) -> Option<RegionDirective> {
    let t = line.trim();
    let body = t.strip_prefix("{$")?.strip_suffix('}')?;
    if body.contains('}') {
        return None;
    }
    let keyword = |word: &str| -> Option<&str> {
        let head = body.get(..word.len())?;
        let rest = &body[word.len()..];
        (head.eq_ignore_ascii_case(word) && (rest.is_empty() || rest.starts_with(char::is_whitespace)))
            .then_some(rest)
    };
    if keyword("ENDREGION").is_some() {
        return Some(RegionDirective::End);
    }
    let rest = keyword("REGION")?.trim();
    let name = rest
        .strip_prefix('\'')
        .and_then(|r| r.strip_suffix('\''))
        .unwrap_or(rest)
        .trim();
    Some(RegionDirective::Begin((!name.is_empty()).then(|| name.to_string())))
}

/// 어떤 꼴의 영역 지시어를 볼지(편집기 언어에 맞춘다).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum RegionMarkers {
    /// `{$REGION}` … `{$ENDREGION}`만(언어 무관 줄 스캔, 예전 동작).
    #[default]
    Delphi,
    /// `{$…}` + `-- region` … `-- endregion`(SQL 줄 주석).
    Sql,
    /// `// #region` … `// #endregion`(JS 줄 주석)만.
    Js,
}

impl RegionMarkers {
    /// 줄 주석 표식.
    pub fn line_comment(self) -> Option<&'static str> {
        match self {
            RegionMarkers::Delphi => None,
            RegionMarkers::Sql => Some("--"),
            RegionMarkers::Js => Some("//"),
        }
    }

    /// `{$…}` 지시어를 보는가.
    pub fn delphi(self) -> bool {
        !matches!(self, RegionMarkers::Js)
    }
}

/// 줄 주석 꼴 지시어(`-- region 이름`, `-- endregion`, `// #region 이름`, `//endregion` …)인지 본다.
///
/// `token` 뒤 공백, 선택 `#`, 낱말 `region`/`endregion`(대소문자 무시) 뒤에 공백이나 줄 끝. 이름은 뒤 글을 다듬은 것.
pub fn parse_comment_region(line: &str, token: &str) -> Option<RegionDirective> {
    let rest = line.trim().strip_prefix(token)?.trim_start();
    let rest = rest.strip_prefix('#').unwrap_or(rest);
    let keyword = |word: &str| -> Option<&str> {
        let head = rest.get(..word.len())?;
        let tail = &rest[word.len()..];
        (head.eq_ignore_ascii_case(word)
            && (tail.is_empty() || tail.starts_with(char::is_whitespace)))
        .then_some(tail)
    };
    if keyword("endregion").is_some() {
        return Some(RegionDirective::End);
    }
    let name = keyword("region")?.trim();
    Some(RegionDirective::Begin(
        (!name.is_empty()).then(|| name.to_string()),
    ))
}

/// 줄 하나를 `markers` 규칙으로 본다(문자열·주석 안인지는 보지 않는다).
pub fn parse_region_line(line: &str, markers: RegionMarkers) -> Option<RegionDirective> {
    if markers.delphi()
        && let Some(d) = parse_region_directive(line)
    {
        return Some(d);
    }
    parse_comment_region(line, markers.line_comment()?)
}

/// 영역 하나: 접기 범위(시작 = `{$REGION}` 줄, 끝 = `{$ENDREGION}` 줄)와 이름.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub range: FoldRange,
    pub name: Option<String>,
}

/// 글에서 `{$`가 든 줄 번호들(오름차순, 중복 없음).
fn candidate_lines(text: &Rope) -> Vec<usize> {
    let mut lines = Vec::new();
    let mut offset = 0usize;
    let mut prev = 0u8;
    for chunk in text.chunks() {
        let bytes = chunk.as_bytes();
        for (i, _) in chunk.match_indices('$') {
            let before = if i == 0 { prev } else { bytes[i - 1] };
            if before == b'{' {
                let row = text.offset_to_point(offset + i).row;
                if lines.last() != Some(&row) {
                    lines.push(row);
                }
            }
        }
        if let Some(&last) = bytes.last() {
            prev = last;
        }
        offset += bytes.len();
    }
    lines
}

/// 짝이 맞은 영역 지시어 한 쌍(가운데 줄이 없어도 된다).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionPair {
    /// 시작 지시어 줄.
    pub start_line: usize,
    /// 끝 지시어 줄.
    pub end_line: usize,
    pub name: Option<String>,
}

/// 줄 하나를 지나며 바뀌는 어휘 상태(문자열·블록 주석).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lex {
    Code,
    Block,
    Quote(u8),
}

/// `line` 한 줄(줄바꿈 제외)을 지난 뒤 상태. `js`면 역슬래시 이스케이프, `'` `"`는 줄 끝에서 끝난다.
fn advance(mut state: Lex, line: &[u8], comment: &[u8], js: bool) -> Lex {
    let mut i = 0;
    while i < line.len() {
        let b = line[i];
        match state {
            Lex::Code => {
                if line[i..].starts_with(comment) {
                    break; // 줄 주석: 줄 끝까지
                }
                if line[i..].starts_with(b"/*") {
                    state = Lex::Block;
                    i += 2;
                    continue;
                }
                if matches!(b, b'\'' | b'"' | b'`') {
                    state = Lex::Quote(b);
                }
            }
            Lex::Block => {
                if line[i..].starts_with(b"*/") {
                    state = Lex::Code;
                    i += 2;
                    continue;
                }
            }
            Lex::Quote(q) => {
                if js && b == b'\\' {
                    i += 2;
                    continue;
                }
                if b == q {
                    state = Lex::Code;
                }
            }
        }
        i += 1;
    }
    if js && matches!(state, Lex::Quote(b'\'' | b'"')) {
        state = Lex::Code;
    }
    state
}

/// 줄 주석 꼴을 보는 스캐너: 줄마다 지시어를 보고 어휘 상태를 넘긴다.
struct LineScan {
    markers: RegionMarkers,
    comment: &'static str,
    js: bool,
    state: Lex,
    out: Vec<(usize, RegionDirective)>,
    /// 열린 문자열·블록 주석 안이라 뺀 줄들(그것이 끝까지 닫히지 않으면 되살린다).
    pending: Vec<(usize, RegionDirective)>,
}

impl LineScan {
    fn line(&mut self, row: usize, mut line: &[u8]) {
        if line.last() == Some(&b'\r') {
            line = &line[..line.len() - 1];
        }
        let first = line.iter().position(|b| !b.is_ascii_whitespace());
        let looks = first.is_some_and(|i| {
            (self.markers.delphi() && line[i] == b'{')
                || line[i..].starts_with(self.comment.as_bytes())
        });
        if looks
            && let Ok(s) = std::str::from_utf8(line)
            && let Some(d) = parse_region_line(s, self.markers)
        {
            let delphi_form = s.trim_start().starts_with("{$");
            match self.state {
                Lex::Code => self.out.push((row, d)),
                Lex::Block if delphi_form => self.out.push((row, d)),
                _ => self.pending.push((row, d)),
            }
        }
        let before = self.state;
        self.state = advance(self.state, line, self.comment.as_bytes(), self.js);
        if before != Lex::Code && self.state == Lex::Code {
            self.pending.clear();
        }
    }
}

/// 지시어 줄(줄 번호, 지시어) — 줄 순서.
fn directive_lines(text: &Rope, markers: RegionMarkers) -> Vec<(usize, RegionDirective)> {
    let Some(comment) = markers.line_comment() else {
        return candidate_lines(text)
            .into_iter()
            .filter_map(|row| {
                parse_region_directive(&text.slice_line(row).to_string()).map(|d| (row, d))
            })
            .collect();
    };
    let mut scan = LineScan {
        markers,
        comment,
        js: markers == RegionMarkers::Js,
        state: Lex::Code,
        out: Vec::new(),
        pending: Vec::new(),
    };
    let mut row = 0usize;
    let mut line: Vec<u8> = Vec::new();
    for chunk in text.chunks() {
        let mut rest = chunk.as_bytes();
        while let Some(nl) = rest.iter().position(|b| *b == b'\n') {
            if line.is_empty() {
                scan.line(row, &rest[..nl]);
            } else {
                line.extend_from_slice(&rest[..nl]);
                scan.line(row, &line);
                line.clear();
            }
            row += 1;
            rest = &rest[nl + 1..];
        }
        line.extend_from_slice(rest);
    }
    scan.line(row, &line);
    let LineScan { state, mut out, mut pending, .. } = scan;
    if state != Lex::Code && !pending.is_empty() {
        out.append(&mut pending);
        out.sort_by_key(|(r, _)| *r);
    }
    out
}

/// 짝이 맞은 영역 지시어 쌍(시작 줄 순서). 중첩된다. 짝 없는 끝·닫히지 않은 시작은 뺀다.
pub fn region_pairs(text: &Rope, markers: RegionMarkers) -> Vec<RegionPair> {
    let mut stack: Vec<(usize, Option<String>)> = Vec::new();
    let mut out = Vec::new();
    for (row, d) in directive_lines(text, markers) {
        match d {
            RegionDirective::Begin(name) => stack.push((row, name)),
            RegionDirective::End => {
                if let Some((start_line, name)) = stack.pop() {
                    out.push(RegionPair {
                        start_line,
                        end_line: row,
                        name,
                    });
                }
            }
        }
    }
    out.sort_by_key(|p| p.start_line);
    out
}

/// 글 전체의 영역(시작 줄 순서), `{$REGION}` 꼴만([`scan_regions_with`]의 [`RegionMarkers::Delphi`]).
pub fn scan_regions(text: &Rope) -> Vec<Region> {
    scan_regions_with(text, RegionMarkers::Delphi)
}

/// 글 전체의 접기 영역(시작 줄 순서): 짝이 맞고 가운데 줄이 있는 것.
pub fn scan_regions_with(text: &Rope, markers: RegionMarkers) -> Vec<Region> {
    region_pairs(text, markers)
        .into_iter()
        .filter(|p| p.end_line > p.start_line + 1)
        .map(|p| Region {
            range: FoldRange::new(p.start_line, p.end_line),
            name: p.name,
        })
        .collect()
}

/// 편집이 지시어 줄을 건드렸는지(`rows` 포함 범위). Delphi 꼴은 `{$`만 싸게 보고, 주석 꼴은 줄마다 판정한다.
pub(super) fn lines_touch_directive(
    text: &Rope,
    first_row: usize,
    last_row: usize,
    markers: RegionMarkers,
) -> bool {
    if markers.delphi() && lines_have_directive_mark(text, first_row, last_row) {
        return true;
    }
    let Some(comment) = markers.line_comment() else {
        return false;
    };
    let last = text.lines_len().saturating_sub(1);
    (first_row.min(last)..=last_row.min(last)).any(|row| {
        let line = text.slice_line(row).to_string();
        line.trim_start().starts_with(comment) && parse_comment_region(&line, comment).is_some()
    })
}

/// `rows`(포함 범위) 줄들에 `{$`가 있는가. 편집이 지시어를 건드렸는지 싸게 보는 데 쓴다.
pub(super) fn lines_have_directive_mark(text: &Rope, first_row: usize, last_row: usize) -> bool {
    let start = text.line_start_offset(first_row.min(text.lines_len().saturating_sub(1)));
    let end = text.line_end_offset(last_row.min(text.lines_len().saturating_sub(1)));
    if start >= end {
        return false;
    }
    let mut prev = 0u8;
    for chunk in text.slice(start..end).chunks() {
        let bytes = chunk.as_bytes();
        if (prev == b'{' && bytes.first() == Some(&b'$')) || chunk.contains("{$") {
            return true;
        }
        if let Some(&last) = bytes.last() {
            prev = last;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranges(text: &str) -> Vec<(usize, usize, Option<String>)> {
        scan_regions(&Rope::from(text))
            .into_iter()
            .map(|r| (r.range.start_line, r.range.end_line, r.name))
            .collect()
    }

    #[test]
    fn parses_directives() {
        use RegionDirective::*;
        assert_eq!(parse_region_directive("{$REGION}"), Some(Begin(None)));
        assert_eq!(parse_region_directive("  {$region 주문 집계}  \r"), Some(Begin(Some("주문 집계".into()))));
        assert_eq!(parse_region_directive("{$Region 'Name'}"), Some(Begin(Some("Name".into()))));
        assert_eq!(parse_region_directive("\t{$ENDREGION}\n"), Some(End));
        assert_eq!(parse_region_directive("{$endregion 'x'}"), Some(End));
        // 아님
        assert_eq!(parse_region_directive("{$END REGION}"), None);
        assert_eq!(parse_region_directive("{$REGIONS}"), None);
        assert_eq!(parse_region_directive("{ $REGION}"), None);
        assert_eq!(parse_region_directive("{$ REGION}"), None);
        assert_eq!(parse_region_directive("{$REGION"), None);
        assert_eq!(parse_region_directive("select 1 {$REGION}"), None);
        assert_eq!(parse_region_directive("{$REGION} select 1"), None);
        assert_eq!(parse_region_directive("{$REGION a} b}"), None);
        assert_eq!(parse_region_directive("{$IFDEF X}"), None);
        assert_eq!(parse_region_directive(""), None);
    }

    #[test]
    fn nesting_and_unpaired() {
        let text = "{$REGION 바깥}\na\n{$region 안}\nb\n{$ENDREGION}\nc\n{$EndRegion}\n";
        assert_eq!(
            ranges(text),
            vec![(0, 6, Some("바깥".into())), (2, 4, Some("안".into()))]
        );
        // 짝 없는 끝은 무시, 닫히지 않은 시작은 무시
        assert_eq!(ranges("{$ENDREGION}\n{$REGION}\na\n{$ENDREGION}\n{$REGION x}\nb\n"), vec![(1, 3, None)]);
        // 가운데 줄이 없으면 후보가 아니다
        assert_eq!(ranges("{$REGION}\n{$ENDREGION}\n"), vec![]);
        // 지시어가 아닌 줄의 `{$`
        assert_eq!(ranges("select '{$REGION}'\na\n{$ENDREGION}\n"), vec![]);
        assert_eq!(ranges(""), vec![]);
    }

    fn pairs(text: &str, m: RegionMarkers) -> Vec<(usize, usize, Option<String>)> {
        region_pairs(&Rope::from(text), m)
            .into_iter()
            .map(|p| (p.start_line, p.end_line, p.name))
            .collect()
    }

    #[test]
    fn parses_comment_forms() {
        use RegionDirective::*;
        let sql = |l| parse_comment_region(l, "--");
        assert_eq!(sql("-- region 주문 집계"), Some(Begin(Some("주문 집계".into()))));
        assert_eq!(sql("  --region\r\n"), Some(Begin(None)));
        assert_eq!(sql("-- #Region x"), Some(Begin(Some("x".into()))));
        assert_eq!(sql("--#endregion"), Some(End));
        assert_eq!(sql("-- EndRegion 끝"), Some(End));
        for no in ["-- regions", "-- region:x", "-- the region", "select 1 -- region", "-- end region", "---- region", "// region"] {
            assert_eq!(sql(no), None, "{no}");
        }
        let js = |l| parse_comment_region(l, "//");
        assert_eq!(js("// #region 설정"), Some(Begin(Some("설정".into()))));
        assert_eq!(js("\t//region"), Some(Begin(None)));
        assert_eq!(js("// #endregion"), Some(End));
        assert_eq!(js("//endregion x"), Some(End));
        assert_eq!(js("-- region"), None);
        // 꼴 고르기
        assert_eq!(parse_region_line("{$REGION a}", RegionMarkers::Js), None);
        assert_eq!(parse_region_line("-- region a", RegionMarkers::Delphi), None);
        assert_eq!(parse_region_line("{$REGION a}", RegionMarkers::Sql), Some(Begin(Some("a".into()))));
    }

    #[test]
    fn comment_regions_skip_strings_and_block_comments() {
        let sql = "-- region 바깥\nselect 1;\n{$REGION 안}\nselect '\n-- region 문자열 안\n-- endregion\n';\n{$ENDREGION}\n/*\n-- region 주석 안\nx\n-- endregion\n*/\n-- endregion\n";
        assert_eq!(
            pairs(sql, RegionMarkers::Sql),
            vec![(0, 13, Some("바깥".into())), (2, 7, Some("안".into()))]
        );
        // Delphi 꼴만 보면 주석 꼴은 없다
        assert_eq!(pairs(sql, RegionMarkers::Delphi), vec![(2, 7, Some("안".into()))]);
        // 블록 주석 안의 `{$…}`는 후보(SQL 처리 규칙과 같음)
        assert_eq!(pairs("/*\n{$REGION}\na\n{$ENDREGION}\n*/\n", RegionMarkers::Sql), vec![(1, 3, None)]);
        // 닫히지 않은 문자열은 없는 것으로(입력 중)
        assert_eq!(
            pairs("select 'abc\n-- region a\nx\n-- endregion\n", RegionMarkers::Sql),
            vec![(1, 3, Some("a".into()))]
        );
        // 줄 주석 안의 따옴표는 문자열이 아니다
        assert_eq!(pairs("-- it's\n-- region\nx\n-- endregion\n", RegionMarkers::Sql), vec![(1, 3, None)]);
        // CRLF
        assert_eq!(pairs("-- region a\r\nx\r\n-- endregion\r\n", RegionMarkers::Sql), vec![(0, 2, Some("a".into()))]);
    }

    #[test]
    fn js_regions() {
        let js = "// #region 연결\nconst a = 'x // #region';\nconst t = `\n// #region 템플릿 안\n// #endregion\n`;\n/* // #region */\nconst b = \"it\\\"s\";\n//#endregion\n{$REGION}\nx\n{$ENDREGION}\n";
        assert_eq!(pairs(js, RegionMarkers::Js), vec![(0, 8, Some("연결".into()))]);
        // `'`는 줄 끝에서 끝난다(JS)
        assert_eq!(pairs("const s = 'abc\n// #region\nx\n// #endregion\n", RegionMarkers::Js), vec![(1, 3, None)]);
        // 가운데 줄 없는 쌍은 접기 후보가 아니다
        let rope = Rope::from("// #region\n// #endregion\n");
        assert_eq!(region_pairs(&rope, RegionMarkers::Js).len(), 1);
        assert!(scan_regions_with(&rope, RegionMarkers::Js).is_empty());
    }

    #[test]
    fn touch_detection() {
        let rope = Rope::from("a\n-- region x\nb\n-- endregion\nc {$\n");
        assert!(lines_touch_directive(&rope, 1, 1, RegionMarkers::Sql));
        assert!(!lines_touch_directive(&rope, 2, 2, RegionMarkers::Sql));
        assert!(lines_touch_directive(&rope, 4, 4, RegionMarkers::Sql));
        assert!(!lines_touch_directive(&rope, 4, 4, RegionMarkers::Js));
        assert!(!lines_touch_directive(&rope, 1, 3, RegionMarkers::Delphi));
    }

    #[test]
    fn mark_across_chunks() {
        // 큰 글: 청크 경계와 무관하게 찾는다
        let mut text = "x".repeat(5000);
        text.push_str("\n{$REGION 끝}\n");
        text.push_str(&"select 1;\n".repeat(2000));
        text.push_str("{$ENDREGION}\n");
        let rope = Rope::from(text.as_str());
        let r = scan_regions(&rope);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].range.start_line, r[0].range.end_line), (1, 2002));
        assert!(lines_have_directive_mark(&rope, 1, 1));
        assert!(!lines_have_directive_mark(&rope, 2, 5));
        assert!(lines_have_directive_mark(&rope, 0, 3000));
    }
}
