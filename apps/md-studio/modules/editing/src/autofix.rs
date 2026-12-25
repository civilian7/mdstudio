//! 자동 교정: 린트 문제 중 **답이 글 안에 있는 것**만 기계가 고친다. 원본 `LumiMD.AutoFix`.
//!
//! 원본은 markdownlint(`sc_mdlint.dll`)가 낸 문제 목록을 받아 고쳤다. 여기는 아직 린터가 없어 **고칠 수 있는 여덟 규칙을
//! 직접 찾는다**([`detect`]). 그래서 「직접 고쳐야 할 문제」(답이 문서 밖에 있는 규칙) 수는 셀 수 없다(늘 0).
//!
//! 원본 규칙(그대로):
//! - 칸(column)을 믿지 않고 **줄만** 믿는다. 줄 내용을 바꾸는 규칙을 먼저 모두 돌리고, 줄을 지우는 MD012 는 맨 끝에 한 번에.
//! - 두 칸 줄 끝 공백은 줄바꿈(`<br>`)이라 손대지 않는다(「확실하지 않아 둠」).
//! - 하드 탭은 탭 정지(4칸)까지 편다. 뒤집힌 링크는 안쪽에 같은 괄호가 없는 것만 되돌린다.
//! - 언어 없는 울타리: 괘선 줄이 둘 이상이면 `boxtable`, 아니면 어림한 언어, 모르면 `text`.
//!
//! 여기서 다른 점: 원본은 markdownlint 기본값대로 코드 블록 안의 줄 끝 공백·탭도 고쳤을 것이다. 여기는 **울타리 안은
//! 건드리지 않는다**(Makefile 의 탭처럼 코드에서는 뜻이 있을 수 있다).
//!
//! MDStudio 에서 더한 규칙(2026-11-25, 예전에는 `md_studio_structure::lint` 가 보고만 했다 — 찾기와 고치기가 같은 함수를 쓰게
//! 이리로 옮겼다):
//! - MD022 제목 위·아래 빈 줄: 빈 줄을 넣는다([`heading_blank_sides`]). 밑줄식 제목은 아래만(바로 윗줄 글은 CommonMark 에서
//!   제목의 일부라 빈 줄을 넣으면 제목이 바뀐다), 인용 속 제목·앞맺음 바로 다음 제목의 위쪽은 그대로.
//! - MD026 제목 끝 문장 부호(`.,;:!` 와 전각 `。，；：！`): 지운다. 말줄임(`...`)·문자 참조(`&amp;`)·이모지 이름(`:smile:`)으로
//!   끝나면 문제로 보지 않는다(지우면 뜻이 바뀐다).
//! - MD034 맨 URL: `<…>`로 감싼다([`bare_urls`]). 인라인 코드·울타리·들여 쓴 코드·HTML 블록·앞맺음·링크 글과 주소·`<a>`
//!   안·참조 정의 줄은 보지 않는다. 끝 문장 부호(`.,:;!?*_~'`)와 짝이 없는 `)`는 URL 이 아니다(GFM 자동 링크와 같은 규칙),
//!   URL 바로 뒤에 붙은 한글(`https://a.com에서`)도 URL 이 아니다(경로 `/`·`=` 등 바로 뒤의 한글은 URL 로 본다).
//!   전자 우편 주소는 찾지 않는다.
//! - MD047 파일 끝 줄바꿈: 넣는다(끝 줄이 공백뿐이면 그 공백을 지운다).
//!
//! 한 판에 수렴: `#제목`(MD018)처럼 고친 뒤에야 제목이 되는 줄도 MD022·MD026 은 미리 제목으로 보고 함께 낸다.
//! 줄 수를 늘리는 규칙(MD022·MD047)은 줄 내용을 바꾸는 규칙 뒤, 마지막 조립 때 줄바꿈을 붙여 넣는다(줄 번호가 밀리지 않게).
//! 줄 구조를 바꾸는 MD001·MD025, 사람의 판단이 필요한 MD024·MD042·MD045·MD057 은 여기서 고치지 않는다.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::codelang::{FENCE_PLAIN, guess_code_language};
use crate::lines::{FenceStep, fence_steps, is_blank, trim};

/// 고치는 규칙(문서 전체 자동 수정 F7·한 줄 수정·MCP `auto_fix`·스크립트 `lumimd.autofix.run` 이 모두 이것).
pub const RULES: [&str; 12] = ["MD009", "MD010", "MD011", "MD012", "MD018", "MD019", "MD022", "MD023", "MD026", "MD034", "MD040", "MD047"];
/// 빈 줄 덩어리 최대(원본 린트 설정 `[MD012] maximum`과 같은 값).
pub const BLANK_MAX: usize = 2;
const TAB_STOP: usize = 4;
const HEADING_MAX: usize = 6;
/// 괘선 표에 붙이는 울타리 이름(원본 미리보기가 이 이름으로 고정폭·칸 맞추기를 건다).
pub const FENCE_BOXTABLE: &str = "boxtable";
const BOX_MIN_LINES: usize = 2;

/// 문제 하나: 규칙과 줄(0부터).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub rule: &'static str,
    pub line: usize,
}

/// 교정 한 판의 결과.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FixReport {
    pub fixed: usize,
    /// 고칠 수 있는 규칙인데 이번에는 물러섰다(두 칸 공백 등).
    pub uncertain: usize,
    /// 다루지 않는 규칙(답이 문서 밖). 린터가 없어 지금은 늘 0.
    pub unfixable: usize,
    /// 찾은 문제 수(0 이면 고칠 것이 없다).
    pub total: usize,
}

static REVERSED_LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(([^()]+)\)\[([^\[\]]+)\]").expect("뒤집힌 링크"));

/// 줄 안의 뒤집힌 링크 `(글)[주소]` 자리들(겹치지 않게 앞에서부터). 모양만 같은 **바른 글**은 뺀다 — 고치면 문서가 망가진다
/// (실제 .md 모음에서 나온 것들, `md-studio-export` 의 `tests/corpus.rs`):
/// - `[글](주소)[다음](주소)` · `[글](주소)[복사]` — 괄호가 앞 링크의 주소다(바로 앞이 `]`)
/// - `(글)[^1]` — 각주 참조
/// - `(글)[이름](주소)` · `(글)[이름][참조]` — 대괄호가 뒤 링크의 글이다(바로 뒤가 `(`·`[`)
/// - `\(글)[주소]` — 이스케이프한 괄호
/// - `` `f(x)[0]` `` — 인라인 코드 안(앞의 백틱 수가 홀수)
///
/// 고친 결과 `[글](주소)` 는 첫 규칙에 걸려 다시 잡히지 않는다(한 판에 수렴).
fn reversed_links(line: &str) -> Vec<regex::Captures<'_>> {
    let b = line.as_bytes();
    REVERSED_LINK
        .captures_iter(line)
        .filter(|c| {
            let (Some(m), Some(target)) = (c.get(0), c.get(2)) else { return false };
            let before = m.start().checked_sub(1).map(|i| b[i]);
            let after = b.get(m.end()).copied();
            !matches!(before, Some(b']' | b'\\'))
                && !matches!(after, Some(b'(' | b'['))
                && !target.as_str().starts_with('^')
                && b[..m.start()].iter().filter(|&&c| c == b'`').count() % 2 == 0
        })
        .collect()
}

/// 제목 줄 (들여쓰기, 단계, 나머지). `#` 뒤 공백은 따지지 않는다(MD018 을 찾아야 하므로).
fn split_heading(line: &str) -> Option<(&str, usize, &str)> {
    let body = line.trim_start_matches([' ', '\t']);
    if body.is_empty() {
        return None;
    }
    let level = body.bytes().take_while(|&c| c == b'#').count();
    if level == 0 || level > HEADING_MAX {
        return None;
    }
    Some((&line[..line.len() - body.len()], level, &body[level..]))
}

fn has_box_chars(line: &str) -> bool {
    line.chars().any(|c| ('\u{2500}'..='\u{257F}').contains(&c))
}

// ───────────────────────────── MD034 맨 URL ─────────────────────────────

static URL_START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"https?://").expect("URL"));
/// 링크 참조 정의 줄 `[이름]: 주소`(각주 `[^1]:`는 아님) — 주소 자리는 맨 URL 이 아니다.
static REF_DEF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ {0,3}\[[^\]^][^\]]*\]:").expect("참조 정의"));

/// 인라인 코드(같은 길이 백틱 짝) 안의 바이트를 공백으로 바꾼 줄. 바이트 자리는 그대로다(여러 바이트 글자도 통째로 공백).
/// 짝이 없는 백틱 묶음은 글자 그대로다(CommonMark).
pub fn mask_code_spans(line: &str) -> String {
    let b = line.as_bytes();
    let runs: Vec<(usize, usize)> = {
        let mut v = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'`' {
                let s = i;
                while i < b.len() && b[i] == b'`' {
                    i += 1;
                }
                v.push((s, i - s));
            } else {
                i += 1;
            }
        }
        v
    };
    if runs.is_empty() {
        return line.to_string();
    }
    let mut out = b.to_vec();
    let mut k = 0;
    while k < runs.len() {
        let (s, n) = runs[k];
        if let Some(j) = (k + 1..runs.len()).find(|&j| runs[j].1 == n) {
            let end = runs[j].0 + n;
            out[s..end].fill(b' ');
            k = j + 1;
        } else {
            k += 1;
        }
    }
    // 바꾼 것은 백틱 사이 전체(글자 경계에서 시작·끝)라 UTF-8 이 깨지지 않는다
    String::from_utf8(out).unwrap_or_else(|_| line.to_string())
}

/// `from`(스킴 `https://` 바로 뒤)부터 URL 이 끝나는 바이트 자리. 끝 문장 부호·짝 없는 `)`는 뺀다(GFM 자동 링크 규칙).
fn url_end(s: &str, from: usize) -> usize {
    let mut end = from;
    let mut prev = '/';
    let mut wide = false;
    for (off, c) in s[from..].char_indices() {
        let ok = if c.is_ascii() {
            !(c.is_ascii_whitespace() || c.is_ascii_control() || matches!(c, '<' | '>' | '"' | '`' | '[' | ']' | '{' | '}' | '|' | '\\' | '^'))
        } else if c.is_alphanumeric() {
            // 한글 등: 경로·질의 자리(`/`·`=` … 바로 뒤)에서 시작한 묶음만 URL. `https://a.com에서` 의 `에서`는 아니다
            wide || matches!(prev, '/' | '=' | '#' | '?' | '&' | '_' | '-' | '%' | '+')
        } else {
            false
        };
        if !ok {
            break;
        }
        wide = !c.is_ascii();
        prev = c;
        end = from + off + c.len_utf8();
    }
    // 끝 문장 부호와 짝이 없는 닫는 괄호
    loop {
        let url = &s[from..end];
        let Some(c) = url.chars().next_back() else { break };
        let drop = match c {
            '?' | '!' | '.' | ',' | ':' | '*' | '_' | '~' | ';' | '\'' => true,
            ')' => url.matches('(').count() < url.matches(')').count(),
            _ => false,
        };
        if !drop {
            break;
        }
        end -= c.len_utf8();
    }
    end
}

/// 줄 안의 맨 URL 자리들(앞에서부터, 겹치지 않음). MD034 찾기와 고치기가 함께 쓴다.
/// 보지 않는 자리: 인라인 코드, 참조 정의 줄, 링크 글 `[…]`·주소 `](…)`, 꺾쇠 `<…>`·따옴표·`=` 바로 뒤(속성 값),
/// HTML 태그 안과 `<a>…</a>` 안, `>` 바로 뒤(태그 내용).
pub fn bare_urls(line: &str) -> Vec<Range<usize>> {
    if !line.contains("://") || REF_DEF.is_match(line) {
        return Vec::new();
    }
    let s = mask_code_spans(line);
    // 링크·태그 판정은 줄 앞부분을 다시 훑는다 — 그 글자가 없는 줄(대부분)은 건너뛴다(URL 이 많은 긴 줄에서 제곱이 되지 않게)
    let (brackets, tags) = (s.contains('['), s.contains('<'));
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(m) = URL_START.find_at(&s, pos) {
        let start = m.start();
        let end = url_end(&s, m.end());
        pos = end.max(m.end());
        // 호스트가 글자로 시작해야 URL 이다
        if !s[m.end()..end].chars().next().is_some_and(char::is_alphanumeric) {
            continue;
        }
        let before = &s[..start];
        if matches!(before.chars().next_back(), Some('(' | '<' | '"' | '\'' | '=' | '[' | '>')) {
            continue;
        }
        if brackets {
            // 링크 주소 `](…)` 안
            if before.rfind("](").is_some_and(|p| !before[p..].contains(')')) {
                continue;
            }
            // 링크 글 `[…]` 안(닫는 `]`가 뒤에 있음)
            let depth = before.bytes().fold(0i32, |d, c| match c {
                b'[' => d + 1,
                b']' => (d - 1).max(0),
                _ => d,
            });
            if depth > 0 && s[end..].contains(']') {
                continue;
            }
        }
        if tags {
            // HTML 태그 안(`<img alt=… https://…>`)과 `<a …>…</a>` 안
            if before.rfind('<').is_some_and(|p| before[p + 1..].starts_with(|c: char| c.is_ascii_alphabetic()) && !before[p..].contains('>')) {
                continue;
            }
            let low = before.to_ascii_lowercase();
            let open_a = low.rfind("<a ").into_iter().chain(low.rfind("<a>")).max();
            if open_a.is_some_and(|p| !low[p..].contains("</a>")) {
                continue;
            }
        }
        out.push(start..end);
    }
    out
}

fn fix_bare_urls(line: &str) -> Option<String> {
    let found = bare_urls(line);
    if found.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(line.len() + found.len() * 2);
    let mut at = 0;
    for r in found {
        out.push_str(&line[at..r.start]);
        out.push('<');
        out.push_str(&line[r.clone()]);
        out.push('>');
        at = r.end;
    }
    out.push_str(&line[at..]);
    Some(out)
}

/// HTML 블록 여는 줄이면 끝 조건: `Some(true)` = `-->` 가 나오는 줄까지(주석), `Some(false)` = 빈 줄 앞까지.
/// 자동 링크(`<https://…>`)·전자 우편(`<a@b>`)은 태그가 아니다.
fn html_block_start(line: &str) -> Option<bool> {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() >= 4 || !t.starts_with('<') {
        return None;
    }
    let r = &t[1..];
    if r.starts_with("!--") {
        return Some(true);
    }
    let r = r.strip_prefix('/').unwrap_or(r);
    if r.starts_with('!') || r.starts_with('?') {
        return Some(false);
    }
    let name = r.bytes().take_while(|c| c.is_ascii_alphanumeric() || *c == b'-').count();
    if name == 0 || !r.as_bytes()[0].is_ascii_alphabetic() {
        return None;
    }
    match r.as_bytes().get(name) {
        None | Some(b' ' | b'\t' | b'>' | b'/') => Some(false),
        _ => None,
    }
}

/// 줄마다 MD034 를 볼 자리인가(HTML 블록·들여 쓴 코드 블록이면 아니다). 울타리·앞맺음은 부르는 쪽이 뺀다.
fn url_lines(lines: &[&str], skip: &[bool]) -> Vec<bool> {
    let mut out = vec![false; lines.len()];
    let mut html: Option<bool> = None;
    let mut prev_blank = true;
    let mut prev_code = false;
    for (i, line) in lines.iter().enumerate() {
        let blank = is_blank(line);
        if skip[i] {
            html = None;
            prev_blank = blank;
            prev_code = false;
            continue;
        }
        if let Some(comment) = html {
            if (comment && line.contains("-->")) || (!comment && blank) {
                html = None;
            }
            prev_blank = blank;
            prev_code = false;
            continue;
        }
        let indent: usize = line.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum();
        let code = !blank && indent >= 4 && (prev_blank || prev_code);
        if !code && let Some(comment) = html_block_start(line) {
            if !(comment && line.contains("-->")) {
                html = Some(comment);
            }
            prev_blank = blank;
            prev_code = false;
            continue;
        }
        out[i] = !code && !blank;
        prev_code = code || (prev_code && blank);
        prev_blank = blank;
    }
    out
}

// ───────────────────────────── MD026 제목 끝 문장 부호 ─────────────────────────────

const HEADING_PUNCT: [char; 10] = ['.', ',', ';', ':', '!', '。', '，', '；', '：', '！'];
static ENTITY_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#?[A-Za-z0-9]+;$").expect("문자 참조"));
static SHORTCODE_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r":[A-Za-z0-9_+\-]+:$").expect("이모지 이름"));

/// 끝 문장 부호(와 그 앞 공백)를 걷어 낸 길이. 걷을 것이 없거나 말줄임·문자 참조·이모지 이름으로 끝나면 `None`.
fn punct_cut(s: &str) -> Option<usize> {
    let mut end = s.len();
    loop {
        let cur = &s[..end];
        if cur.ends_with("...") || ENTITY_END.is_match(cur) || SHORTCODE_END.is_match(cur) {
            break;
        }
        let Some(c) = cur.chars().next_back() else { break };
        if HEADING_PUNCT.contains(&c) || (end < s.len() && (c == ' ' || c == '\t')) {
            end -= c.len_utf8();
        } else {
            break;
        }
    }
    (end < s.len()).then_some(end)
}

/// 제목 글(`#`·닫는 `#` 뺀 것)이 MD026 인가. 다 걷으면 빈 제목이 되는 것(`# !`)은 아니다.
fn heading_has_punct(title: &str) -> bool {
    punct_cut(title).is_some_and(|e| !title[..e].trim().is_empty())
}

fn fix_heading_punct(line: &str) -> Option<String> {
    let t = line.trim_end();
    let marks = |s: &str| s.trim_start_matches([' ', '\t', '>']).len();
    let atx = line.trim_start_matches([' ', '\t', '>']).starts_with('#');
    let content = if atx { t.trim_end_matches('#').trim_end() } else { t };
    let cut = punct_cut(content)?;
    let kept = &content[..cut];
    // 남은 제목 글이 비면(`# !`) 손대지 않는다
    let body = &kept[kept.len() - marks(kept)..];
    if (if atx { body.trim_start_matches('#') } else { body }).trim().is_empty() {
        return None;
    }
    Some(format!("{kept}{}", &line[content.len()..]))
}

// ───────────────────────────── MD022 제목 둘레 빈 줄 ─────────────────────────────

/// 제목 줄 `at` 둘레에 넣어야 할 빈 줄(MD022): (제목 위에 넣나, 어느 줄 뒤에 넣나). `body_from` = 본문 첫 줄(앞맺음 다음).
/// 밑줄식 제목은 아래(밑줄 다음)만 본다 — 바로 윗줄 글은 CommonMark 에서 제목의 일부라 빈 줄을 넣으면 제목 글이 바뀐다.
/// 인용 속 제목은 건드리지 않는다. 찾기([`detect`])·고치기([`auto_fix`])·앱의 한 줄 수정이 함께 쓴다.
pub fn heading_blank_sides(lines: &[&str], at: usize, body_from: usize) -> (bool, Option<usize>) {
    let Some(line) = lines.get(at) else { return (false, None) };
    let raw = line.trim_start();
    if raw.is_empty() || raw.starts_with('>') {
        return (false, None);
    }
    let atx = raw.starts_with('#');
    let last = if atx { at } else { at + 1 };
    let blank = |i: usize| lines.get(i).is_none_or(|l| is_blank(l));
    let before = atx && at > 0 && at != body_from && !blank(at - 1);
    let after = (last + 1 < lines.len() && !blank(last + 1)).then_some(last);
    (before, after)
}

/// `#제목`(MD018)처럼 공백 없는 ATX 제목 모양의 줄이면 고친 뒤의 제목 글.
fn unspaced_heading_title(line: &str) -> Option<String> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent >= 4 || line.trim_start().starts_with("#!") {
        return None;
    }
    let (_, _, rest) = split_heading(line)?;
    if rest.is_empty() || rest.starts_with([' ', '\t', '#']) {
        return None;
    }
    Some(rest.trim().trim_end_matches('#').trim().to_string())
}

/// 고칠 수 있는 문제를 찾는다(울타리 안은 MD040 말고 보지 않는다, 앞맺음 줄도 보지 않는다).
pub fn detect(lines: &[&str]) -> Vec<Issue> {
    let steps = fence_steps(lines);
    let body_from = md_studio_document::scan::front_matter_end(lines);
    // 제목(줄, 글): 목차와 같은 제목 + 고치면 제목이 되는 `#제목` 줄(한 판에 수렴하게 MD022·MD026 을 미리 낸다)
    let mut heads: Vec<(usize, String)> = md_studio_document::scan::headings_in(lines).into_iter().map(|h| (h.line, h.title)).collect();
    let skip: Vec<bool> = (0..lines.len()).map(|i| steps[i].1 || i < body_from).collect();
    let scanned = heads.len();
    for (i, line) in lines.iter().enumerate() {
        if !skip[i]
            && let Some(title) = unspaced_heading_title(line)
            && heads[..scanned].binary_search_by_key(&i, |h| h.0).is_err()
        {
            heads.push((i, title));
        }
    }
    heads.sort_by_key(|h| h.0);
    let url_ok = url_lines(lines, &skip);
    let mut head_at = heads.iter().peekable();
    let mut out = Vec::new();
    let mut blank_run = 0;
    for (i, line) in lines.iter().enumerate() {
        let (step, in_fence) = steps[i];
        if step == FenceStep::Open && parse_info_empty(line) {
            out.push(Issue { rule: "MD040", line: i });
        }
        let head = head_at.next_if(|h| h.0 == i);
        if let Some((_, title)) = head {
            let (before, after) = heading_blank_sides(lines, i, body_from);
            if before || after.is_some() {
                out.push(Issue { rule: "MD022", line: i });
            }
            if heading_has_punct(title) {
                out.push(Issue { rule: "MD026", line: i });
            }
        }
        if in_fence || i < body_from {
            blank_run = 0;
            continue;
        }
        if url_ok[i] && !bare_urls(line).is_empty() {
            out.push(Issue { rule: "MD034", line: i });
        }
        if trim(line).is_empty() {
            blank_run += 1;
            // 덩어리마다 한 건(한도를 처음 넘는 줄)
            if blank_run == BLANK_MAX + 1 {
                out.push(Issue { rule: "MD012", line: i });
            }
        } else {
            blank_run = 0;
        }
        if line.ends_with(' ') {
            let t = line.trim_end_matches(' ');
            if t.is_empty() || line.len() - t.len() != 2 {
                out.push(Issue { rule: "MD009", line: i });
            }
        }
        if line.contains('\t') {
            out.push(Issue { rule: "MD010", line: i });
        }
        if !reversed_links(line).is_empty() {
            out.push(Issue { rule: "MD011", line: i });
        }
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent < 4
            && let Some((_, _, rest)) = split_heading(line)
            && !line.trim_start().starts_with("#!")
        {
            let body = rest.trim_start_matches([' ', '\t']);
            if !rest.is_empty() && !rest.starts_with([' ', '\t']) && !rest.starts_with('#') {
                out.push(Issue { rule: "MD018", line: i });
            } else if !body.is_empty() && rest.len() - body.len() > 1 {
                out.push(Issue { rule: "MD019", line: i });
            }
            // `#` 뒤 공백이 없는 줄(MD018)도 함께 낸다 — 공백을 넣고 나면 들여 쓴 제목이라 한 판 더 돌려야 고쳐졌다(두 판 수렴)
            if indent > 0 && !rest.is_empty() && !rest.starts_with('#') {
                out.push(Issue { rule: "MD023", line: i });
            }
        }
    }
    // 끝 줄이 비어 있지 않음 = 글이 줄바꿈으로 끝나지 않음(빈 글은 줄이 없거나 빈 줄 하나)
    if lines.last().is_some_and(|l| !l.is_empty()) {
        out.push(Issue { rule: "MD047", line: lines.len() - 1 });
    }
    out
}

fn parse_info_empty(line: &str) -> bool {
    let b = trim(line);
    let m = if b.starts_with("```") {
        '`'
    } else if b.starts_with("~~~") {
        '~'
    } else {
        return false;
    };
    trim(b.trim_start_matches(m)).is_empty()
}

fn fix_trailing_space(line: &str) -> Option<String> {
    let t = line.trim_end_matches([' ', '\t']);
    if t == line || (!t.is_empty() && line.len() - t.len() == 2 && line.ends_with("  ")) {
        return None;
    }
    Some(t.to_string())
}

fn fix_hard_tab(line: &str) -> Option<String> {
    if !line.contains('\t') {
        return None;
    }
    let mut out = String::new();
    let mut col = 0;
    for c in line.chars() {
        if c == '\t' {
            let n = TAB_STOP - col % TAB_STOP;
            out.extend(std::iter::repeat_n(' ', n));
            col += n;
        } else {
            out.push(c);
            col += 1;
        }
    }
    Some(out)
}

fn fix_reversed_link(line: &str) -> Option<String> {
    let found = reversed_links(line);
    if found.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(line.len());
    let mut at = 0;
    for c in &found {
        let (m, text, target) = (c.get(0)?, c.get(1)?, c.get(2)?);
        out.push_str(&line[at..m.start()]);
        out.push('[');
        out.push_str(text.as_str());
        out.push_str("](");
        out.push_str(target.as_str());
        out.push(')');
        at = m.end();
    }
    out.push_str(&line[at..]);
    Some(out)
}

fn fix_heading_space(line: &str) -> Option<String> {
    let (indent, level, rest) = split_heading(line)?;
    if rest.is_empty() || rest.starts_with([' ', '\t']) {
        return None;
    }
    Some(format!("{indent}{} {rest}", "#".repeat(level)))
}

fn fix_heading_extra_space(line: &str) -> Option<String> {
    let (indent, level, rest) = split_heading(line)?;
    let body = rest.trim_start_matches([' ', '\t']);
    if body.is_empty() || rest.len() - body.len() <= 1 {
        return None;
    }
    Some(format!("{indent}{} {body}", "#".repeat(level)))
}

fn fix_heading_indent(line: &str) -> Option<String> {
    let body = line.trim_start_matches([' ', '\t']);
    (body != line && body.starts_with('#')).then(|| body.to_string())
}

fn fix_fence_language(lines: &[String], at: usize) -> Option<String> {
    let line = &lines[at];
    let b = trim(line);
    let marker = if b.starts_with("```") {
        "```"
    } else if b.starts_with("~~~") {
        "~~~"
    } else {
        return None;
    };
    if !trim(&b[marker.len()..]).is_empty() {
        return None;
    }
    let mut code = String::new();
    let mut box_lines = 0;
    for l in lines.iter().skip(at + 1) {
        if l.trim_start_matches([' ', '\t']).starts_with(marker) {
            break;
        }
        if has_box_chars(l) {
            box_lines += 1;
        }
        code.push_str(l);
        code.push('\n');
    }
    let lang = if box_lines >= BOX_MIN_LINES {
        FENCE_BOXTABLE
    } else {
        match guess_code_language(&code) {
            "" => FENCE_PLAIN,
            l => l,
        }
    };
    Some(format!("{}{lang}", line.trim_end_matches([' ', '\t'])))
}

/// 고친 줄들. 원래 줄마다 `Some(새 내용)` 또는 `None`(지움) — [`crate::edits::edits_from_lines`]에 그대로 넘긴다.
pub struct FixResult {
    pub lines: Vec<Option<String>>,
    pub report: FixReport,
}

/// 문제를 고친다(원본 `MdAutoFix`). 넣는 줄바꿈은 `\n` — 글의 줄 끝을 따르려면 [`auto_fix_with_newline`].
pub fn auto_fix(lines: &[&str], issues: &[Issue]) -> FixResult {
    auto_fix_with_newline(lines, issues, "\n")
}

/// [`auto_fix`]와 같되 빈 줄·끝 줄바꿈을 넣을 때(MD022·MD047) 쓸 줄 끝 `nl`(글의 줄 끝, [`crate::edits::newline_of`]).
pub fn auto_fix_with_newline(lines: &[&str], issues: &[Issue], nl: &str) -> FixResult {
    let mut cur: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    let mut report = FixReport { total: issues.len(), ..Default::default() };
    let mut drop = vec![false; cur.len()];
    let mut blank_issues = Vec::new();
    // 줄 앞·뒤에 넣을 빈 줄(MD022), 끝 줄바꿈(MD047) — 줄 내용을 모두 고친 뒤 마지막에 붙인다
    let mut before = vec![false; cur.len()];
    let mut after = vec![false; cur.len()];
    let mut eof = false;
    let body_from = md_studio_document::scan::front_matter_end(lines);
    for issue in issues {
        if !RULES.contains(&issue.rule) {
            report.unfixable += 1;
            continue;
        }
        match issue.rule {
            "MD012" => {
                blank_issues.push(issue.line);
                continue;
            }
            "MD022" => {
                let (b, a) = heading_blank_sides(lines, issue.line, body_from);
                if !b && a.is_none() {
                    report.uncertain += 1;
                    continue;
                }
                // 붙은 두 제목 사이에는 한 줄만(앞 제목의 「뒤」와 이 제목의 「앞」이 같은 자리)
                if b && !(issue.line > 0 && after[issue.line - 1]) {
                    before[issue.line] = true;
                }
                if let Some(l) = a
                    && !before.get(l + 1).copied().unwrap_or(false)
                {
                    after[l] = true;
                }
                report.fixed += 1;
                continue;
            }
            "MD047" => {
                if issue.line + 1 == lines.len() && !lines[issue.line].is_empty() {
                    eof = true;
                    report.fixed += 1;
                } else {
                    report.uncertain += 1;
                }
                continue;
            }
            _ => {}
        }
        let Some(line) = cur.get(issue.line) else {
            report.uncertain += 1;
            continue;
        };
        let fixed = match issue.rule {
            "MD009" => fix_trailing_space(line),
            "MD010" => fix_hard_tab(line),
            "MD011" => fix_reversed_link(line),
            "MD018" => fix_heading_space(line),
            "MD019" => fix_heading_extra_space(line),
            "MD023" => fix_heading_indent(line),
            "MD026" => fix_heading_punct(line),
            "MD034" => fix_bare_urls(line),
            "MD040" => fix_fence_language(&cur, issue.line),
            _ => None,
        };
        match fixed {
            Some(s) => {
                cur[issue.line] = s;
                report.fixed += 1;
            }
            None => report.uncertain += 1,
        }
    }
    // 빈 줄 덩어리: 이슈가 가리킨 줄이 속한 덩어리를 한도까지 뒤에서부터 줄인다
    let n = cur.len();
    let blank: Vec<bool> = cur.iter().map(|l| trim(l).is_empty()).collect();
    for at in blank_issues {
        if at >= n || !blank[at] {
            report.uncertain += 1;
            continue;
        }
        let mut from = at;
        while from > 0 && blank[from - 1] {
            from -= 1;
        }
        let mut to = at;
        while to + 1 < n && blank[to + 1] {
            to += 1;
        }
        let mut alive = (from..=to).filter(|&i| !drop[i]).count();
        if alive <= BLANK_MAX {
            // 앞선 이슈가 이미 줄였으면 해소, 처음부터 한도 안이면 물러선다
            if alive < to - from + 1 {
                report.fixed += 1;
            } else {
                report.uncertain += 1;
            }
            continue;
        }
        let mut c = to as isize;
        while alive > BLANK_MAX && c >= from as isize {
            if !drop[c as usize] {
                drop[c as usize] = true;
                alive -= 1;
            }
            c -= 1;
        }
        report.fixed += 1;
    }
    let last = cur.len().saturating_sub(1);
    let lines = cur
        .into_iter()
        .zip(drop)
        .enumerate()
        .map(|(i, (mut l, d))| {
            if d {
                return None;
            }
            if before[i] {
                l.insert_str(0, nl);
            }
            if after[i] {
                l.push_str(nl);
            }
            if eof && i == last {
                // 공백뿐인 끝 줄은 지우면 앞 줄의 줄바꿈으로 끝난다
                if trim(&l).is_empty() {
                    l.clear();
                } else {
                    l.push_str(nl);
                }
            }
            Some(l)
        })
        .collect();
    FixResult { lines, report }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edits::{apply, edits_from_lines};

    fn fix(text: &str) -> (String, FixReport) {
        let lines: Vec<&str> = text.split('\n').collect();
        let issues = detect(&lines);
        let r = auto_fix(&lines, &issues);
        (apply(text, &edits_from_lines(text, &r.lines)), r.report)
    }

    /// 글의 줄 끝을 따르는 앱과 같은 길(`line_spans` + `newline_of`).
    fn fix_nl(text: &str) -> (String, FixReport) {
        let lines: Vec<&str> = crate::edits::line_spans(text).into_iter().map(|(r, _)| &text[r]).collect();
        let issues = detect(&lines);
        let r = auto_fix_with_newline(&lines, &issues, crate::edits::newline_of(text));
        (apply(text, &edits_from_lines(text, &r.lines)), r.report)
    }

    fn rules(text: &str) -> Vec<(&'static str, usize)> {
        let lines: Vec<&str> = text.split('\n').collect();
        detect(&lines).into_iter().map(|i| (i.rule, i.line)).collect()
    }

    fn has(text: &str, rule: &str) -> bool {
        rules(text).iter().any(|(r, _)| *r == rule)
    }

    /// 고친 글: 고칠 수 있는 문제가 하나도 남지 않고, 다시 돌려도 그대로(한 판에 수렴).
    fn converges(src: &str) -> String {
        let (once, _) = fix_nl(src);
        let lines: Vec<&str> = crate::edits::line_spans(&once).into_iter().map(|(r, _)| &once[r]).collect();
        assert_eq!(detect(&lines), Vec::new(), "{src:?} → {once:?}");
        let (twice, r2) = fix_nl(&once);
        assert_eq!((twice.as_str(), r2.fixed), (once.as_str(), 0), "{src:?}");
        once
    }

    #[test]
    fn heading_rules() {
        let (t, r) = fix("#제목\n##   둘\n  ### 셋\n#!/bin/sh");
        assert_eq!(t, "# 제목\n\n## 둘\n\n### 셋\n\n#!/bin/sh\n");
        // MD018·MD019·MD023 + MD022 셋(붙은 제목 사이에는 빈 줄 하나) + MD047
        assert_eq!((r.fixed, r.uncertain), (7, 0));
    }

    #[test]
    fn trailing_spaces_keep_two_space_break_and_tabs_expand_to_stops() {
        let (t, r) = fix("줄바꿈  \n공백 \n   \na\tb\n(글)[주소]\n");
        assert_eq!(t, "줄바꿈  \n공백\n\na   b\n[글](주소)\n");
        assert_eq!(r.fixed, 4);
    }

    #[test]
    fn blank_runs_shrink_from_the_back_and_code_is_untouched() {
        let (t, r) = fix("a\n\n\n\n\nb\n```\nx \n\n\n\n\n```\n");
        assert_eq!(t, "a\n\n\nb\n```text\nx \n\n\n\n\n```\n");
        assert_eq!((r.fixed, r.total), (2, 2));
    }

    #[test]
    fn fence_language_prefers_boxtable_then_guess() {
        let (t, _) = fix("```\n┌──┐\n└──┘\n```\n\n~~~\nSELECT a FROM t\n~~~\n");
        assert_eq!(t, "```boxtable\n┌──┐\n└──┘\n```\n\n~~~sql\nSELECT a FROM t\n~~~\n");
    }

    #[test]
    fn bare_urls_are_wrapped() {
        for (src, want) in [
            ("주소 https://a.com 끝\n", "주소 <https://a.com> 끝\n"),
            ("끝에 마침표 https://a.com/x.\n", "끝에 마침표 <https://a.com/x>.\n"),
            ("(참고: https://a.com/wiki/Foo_(bar))\n", "(참고: <https://a.com/wiki/Foo_(bar)>)\n"),
            ("주소는https://a.com에서 보세요\n", "주소는<https://a.com>에서 보세요\n"),
            ("https://ko.wikipedia.org/wiki/서울 문서\n", "<https://ko.wikipedia.org/wiki/서울> 문서\n"),
            ("a https://x.com, b http://y.org!\n", "a <https://x.com>, b <http://y.org>!\n"),
            ("| https://a.com | b |\n", "| <https://a.com> | b |\n"),
            ("**https://a.com**\n", "**<https://a.com>**\n"),
            ("> 인용 https://a.com?q=1&r=2\n", "> 인용 <https://a.com?q=1&r=2>\n"),
            ("- 목록 https://a.com/경로/%EA 「끝」\n", "- 목록 <https://a.com/경로/%EA> 「끝」\n"),
        ] {
            assert_eq!(converges(src), want, "{src}");
        }
    }

    #[test]
    fn bare_urls_leave_code_links_html_and_front_matter_alone() {
        for ok in [
            "`https://a.com`\n",
            "``a ` https://b.com``\n",
            "[https://a.com](https://a.com)\n",
            "[보기 https://a.com](x)\n",
            "<https://a.com> 와 <https://b.com/https://c.com>\n",
            "![a](https://a.com/x.png)\n",
            "<a href=\"https://a.com\">https://a.com</a>\n",
            "앞 <a href=x>보기 https://a.com</a>\n",
            "[id]: https://a.com\n",
            "<img src=https://a.com/x.png>\n",
            "```text\nhttps://a.com\n```\n",
            "---\nurl: https://a.com\n---\n본문\n",
            "<div>\nhttps://a.com\n</div>\n",
            "<!--\nhttps://a.com\n-->\n",
            "앞\n\n    https://a.com\n",
            "https:// 만\n",
        ] {
            assert!(!has(ok, "MD034"), "{ok:?}");
            assert_eq!(fix(ok).0, ok, "{ok:?}");
        }
        // HTML 블록은 빈 줄에서 끝난다
        assert_eq!(converges("<div>\nhttps://a.com\n</div>\n\nhttps://b.com\n"), "<div>\nhttps://a.com\n</div>\n\n<https://b.com>\n");
    }

    #[test]
    fn heading_punctuation_is_removed() {
        for (src, want) in [
            ("# 제목.\n", "# 제목\n"),
            ("## 끝!! ##\n", "## 끝 ##\n"),
            ("제목：\n===\n", "제목\n===\n"),
            ("> # 인용.\n", "> # 인용\n"),
            ("# 제목 . \n", "# 제목\n"),
            ("##   여럿:\n", "## 여럿\n"),
        ] {
            assert_eq!(converges(src), want, "{src}");
        }
        for ok in ["# 계속...\n", "# Q&amp;\n", "# 웃음 :smile:\n", "# 질문?\n", "# !\n", "본문 끝.\n"] {
            assert!(!has(ok, "MD026"), "{ok:?}");
        }
    }

    #[test]
    fn headings_get_blank_lines_around() {
        for (src, want) in [
            ("앞\n## 제목\n뒤\n", "앞\n\n## 제목\n\n뒤\n"),
            ("# A\n## B\n본문\n", "# A\n\n## B\n\n본문\n"),
            // 밑줄식은 아래만(바로 윗줄은 제목의 일부)
            ("앞\n제목\n===\n뒤\n", "앞\n제목\n===\n\n뒤\n"),
            // 앞맺음 바로 다음 제목의 위쪽은 그대로
            ("---\nt: a\n---\n# 제목\n뒤\n", "---\nt: a\n---\n# 제목\n\n뒤\n"),
            // 고치면 제목이 되는 줄도 한 판에
            ("앞\n#제목.\n뒤", "앞\n\n# 제목\n\n뒤\n"),
            ("앞\r\n## 제목\r\n뒤\r\n", "앞\r\n\r\n## 제목\r\n\r\n뒤\r\n"),
        ] {
            assert_eq!(converges(src), want, "{src:?}");
        }
        assert!(!has("> # 제목\n> 본문\n", "MD022"));
        assert!(!has("```\n# 주석\n코드\n```\n", "MD022"));
    }

    #[test]
    fn final_newline_follows_the_document() {
        assert_eq!(converges("글"), "글\n");
        assert_eq!(converges("a\r\nb"), "a\r\nb\r\n");
        assert_eq!(converges("a\n   "), "a\n");
        assert_eq!(converges("a\n\t"), "a\n");
        assert!(rules("").is_empty());
        assert!(!has("a\n", "MD047"));
    }

    /// 여러 규칙이 섞인 문서도 한 판에 다 고쳐지고(남는 문제 없음) 두 판째는 그대로.
    #[test]
    fn mixed_document_converges_in_one_pass() {
        let src = "---\ntitle: 시험\n---\n#소개.\n본문 https://a.com 참고  \n글 \t탭 (글)[주소]\n## 둘:\n```\n코드 https://b.com\n```\n\n\n\n\n끝 https://c.com/x).";
        let out = converges(src);
        assert!(out.contains("# 소개\n\n본문 <https://a.com> 참고  \n"), "{out}");
        assert!(out.contains("[글](주소)\n\n## 둘\n\n```"), "{out}");
        assert!(out.contains("코드 https://b.com\n"), "울타리 안 그대로: {out}");
        assert!(out.ends_with("끝 <https://c.com/x>).\n"), "{out}");
        let crlf = src.replace('\n', "\r\n");
        assert_eq!(converges(&crlf), out.replace('\n', "\r\n"));
    }

    /// 규칙 하나만 넘겨도 그 규칙만 고친다(한 줄 수정·MCP `auto_fix rule=` 가 쓰는 길).
    #[test]
    fn single_issue_fixes_only_that_rule() {
        let text = "앞\n## 제목.\n뒤 https://a.com";
        let lines: Vec<&str> = text.split('\n').collect();
        for (rule, want) in [
            ("MD022", "앞\n\n## 제목.\n\n뒤 https://a.com"),
            ("MD026", "앞\n## 제목\n뒤 https://a.com"),
            ("MD034", "앞\n## 제목.\n뒤 <https://a.com>"),
            ("MD047", "앞\n## 제목.\n뒤 https://a.com\n"),
        ] {
            let issues: Vec<Issue> = detect(&lines).into_iter().filter(|i| i.rule == rule).collect();
            assert_eq!(issues.len(), 1, "{rule}");
            let r = auto_fix(&lines, &issues);
            assert_eq!(apply(text, &edits_from_lines(text, &r.lines)), want, "{rule}");
        }
    }

    /// 뒤집힌 링크 모양만 같은 바른 글은 건드리지 않는다(실제 .md 모음에서 문서를 망가뜨리던 것들).
    #[test]
    fn reversed_link_leaves_valid_text_alone() {
        for ok in [
            "([학 1:1](v1)[학 2:1](v2)[슥 1:1](v3))",
            "(살아 남은 사람은 옥뿐이었다.)[^1][^2]",
            "[편집기로 열기](새 콘솔 탭)[복사][닫기]",
            "(보기)[이름](주소)",
            "(보기)[이름][참조]",
            "\\(글)[주소]",
            "값은 `f(x)[0]` 이다",
        ] {
            let ok = format!("{ok}\n");
            let (t, r) = fix(&ok);
            assert_eq!((t.as_str(), r.total), (ok.as_str(), 0), "{ok}");
        }
        // 진짜 뒤집힌 링크는 고치고, 같은 줄의 바른 링크는 그대로
        let (t, r) = fix("[가](a) 와 (나)[b] 그리고 (다)[c]\n");
        assert_eq!((t.as_str(), r.fixed), ("[가](a) 와 [나](b) 그리고 [다](c)\n", 1));
    }

    /// 한 번 고친 글을 다시 돌리면 더 고칠 것이 없다(두 판째에 또 바뀌던 것: 이어진 링크, 들여 쓴 `#글`).
    #[test]
    fn second_pass_changes_nothing() {
        for src in ["(가)[a] (나)[b]", "  #제목", " ##둘\n(글)[주소] (글)[주소]", "a\t(글)[주소]  \n\n\n\n\n   #끝 "] {
            let (once, r) = fix(src);
            assert!(r.fixed > 0, "{src}");
            let (twice, r2) = fix(&once);
            assert_eq!((twice.as_str(), r2.fixed), (once.as_str(), 0), "{src} → {once}");
        }
        assert_eq!(fix("  #제목").0, "# 제목\n");
    }

    #[test]
    fn nothing_to_fix() {
        let (_, r) = fix("# 좋은 문서\n\n본문 <https://a.com>\n");
        assert_eq!(r, FixReport::default());
    }
}
