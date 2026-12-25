//! 미리보기 확장 문법(툴킷 독립, docs/80 P0): 원본 LumiMD 웹 미리보기(`sc-mdview`)의 markdown-it 플러그인이 주던 문법을 옮긴다.
//!
//! 두 단계로 나눈다.
//!
//! 1. **파싱 전 글 다듬기** [`prepare_blocks`] — 줄 수를 지킨다(블록 지도·자리 맞추기·두 번 누르기가 원문 줄 번호 그대로 맞게).
//!    - `:::이름 제목` … `:::` 상자(markdown-it-container `note tip warning caution details columns` + 모르는 이름) →
//!      `~~~~lumi-box 이름 제목` 울타리. 안쪽 울타리보다 길게 잡고, 상자는 쌓기(안쪽부터 닫힘)로 짝짓는다.
//!    - `%%` 한 줄로 열고 닫는 여러 줄 주석(원본 `obsidian.ts` `commentBlockRule`) → 공백(바이트 수까지 지킨다). 닫는 줄이
//!      없으면 그대로 둔다(오타 하나로 본문이 사라지지 않게 — 원본과 같다).
//! 2. **파싱 뒤 mdast 다시 쓰기** [`transform`](포크 `MarkdownExtensions::mdast_transform` 이 부른다).
//!    - 형광펜 `==x==`·밑줄 `++x++`(markdown-it-mark·ins: 구분자 짝, 공백·다른 강조를 품을 수 있다) → `<mark>`/`<u>` 짝 HTML
//!      노드(포크가 이미 형제 HTML 꼬리표를 짝지어 표시로 바꾼다).
//!    - 아래·위첨자 `~x~`·`^x^`(markdown-it-sub·sup: 안에 공백 없음, `~~` 는 취소선 몫), 태그 `#태그`, 블록 참조 `^id`(문단 끝만)
//!      → 이름 붙은 `MdxJsxTextElement`([`SUB`]·[`SUP`]·[`TAG`]·[`BLOCK_ID`]) — 앱 인라인 플러그인이 그린다.
//!    - 원시 HTML `<sub>`/`<sup>` 짝 → 같은 [`SUB`]·[`SUP`] 요소([`crate::html_tags::pair_scripts`], docs/98 #27).
//!    - 옵시디언 주석 `%%…%%`(문단 안, 다른 표기를 넘어서도) → 지움.
//!    - 속성 `{#id .cls k=v}`(markdown-it-attrs, 원본은 `id class width height` 만 씀): 제목·문단 끝의 것은 떼고, 그림 바로 뒤
//!      `{width= height=}` 은 `<img …>` HTML 노드로.
//!
//!    - 본문 글꼴로는 깨지는 이모지(VS16 `❤️`·ZWJ `👨‍👩‍👧`·키캡 `1️⃣` — 단축 이름으로 쓴 것 포함) → 이름 붙은 요소 [`EMOJI`]
//!      (앱이 이모지 글꼴로 따로 모양을 잡아 그린다, docs/98 6.5).
//!    - (P1) 이모지 `:smile:`([`crate::emoji`], 자동 링크 글자는 빼고)과 약어([`crate::abbr`] → 이름 붙은 `MdxJsxTextElement`
//!      [`ABBR`], 속성 `title`). 약어 정의 줄은 1단계에서 공백으로 지우고, 정의는 원문에서 모아 [`transform_with`] 로 넘긴다.
//!
//! 코드·수식 안은 mdast 가 이미 `InlineCode`/`InlineMath`/`Code` 로 떼어 주므로 건드리지 않는다. 이스케이프된 글자(`\=`)·문자
//! 참조(`&amp;`)는 구분자로 보지 않는다(원문과 글 값을 맞춰 본다 — [`text_map`]).
//!
//! 덧붙여 정의 목록 [`deflist`]·상자 열 나누기 [`split_columns`]·`{#id}` 제목 찾기 [`heading_id_line`]·다듬은 글 자리 → 원문 자리
//! [`map_offset`] 을 둔다.

use std::borrow::Cow;
use std::ops::Range;

use markdown::mdast::{Html, MdxJsxTextElement, Node, Text};
use markdown::unist::{Point, Position};

/// `:::` 상자를 바꾼 울타리의 언어 이름.
pub const BOX_LANG: &str = "lumi-box";
/// 아래첨자 노드 이름.
pub const SUB: &str = "lumi-sub";
/// 위첨자 노드 이름.
pub const SUP: &str = "lumi-sup";
/// 태그 노드 이름.
pub const TAG: &str = "lumi-tag";
/// 블록 참조 노드 이름.
pub const BLOCK_ID: &str = "lumi-block-id";
/// 약어 노드 이름(속성 `title` = 풀이, P1).
pub const ABBR: &str = "lumi-abbr";
/// 이모지 글꼴로 따로 그릴 이모지 노드 이름(VS16·ZWJ·키캡 — [`crate::emoji::needs_emoji_font`], docs/98 6.5).
pub const EMOJI: &str = "lumi-emoji";

pub use crate::abbr::Abbrs;

// ── 1. 파싱 전 글 다듬기 ─────────────────────────────────────────────────────

/// 울타리 줄(코드 ``` ~~~, 수식 $$)이면 (문자, 길이, 들여쓰기 뒤 나머지).
pub(crate) fn fence_open(line: &str) -> Option<(u8, usize)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let ch = *rest.as_bytes().first()?;
    let min = match ch {
        b'`' | b'~' => 3,
        b'$' => 2,
        _ => return None,
    };
    let len = rest.bytes().take_while(|&b| b == ch).count();
    if len < min {
        return None;
    }
    if ch == b'`' && rest[len..].contains('`') {
        return None;
    }
    Some((ch, len))
}

pub(crate) fn fence_closes(line: &str, ch: u8, len: usize) -> bool {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return false;
    }
    let rest = &line[indent..];
    let n = rest.bytes().take_while(|&b| b == ch).count();
    n >= len && rest[n..].trim().is_empty()
}

/// `:::` 줄이면 (들여쓰기, 쌍점 수, 나머지).
fn colon_run(line: &str) -> Option<(usize, usize, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let n = rest.bytes().take_while(|&b| b == b':').count();
    (n >= 3).then(|| (indent, n, &rest[n..]))
}

/// 상자 여는 줄의 나머지 → (이름, 제목). `{.이름}` 꼴(Pandoc)도 받는다. 끝의 `:::`(Pandoc 꾸밈)는 버린다.
pub fn parse_box_params(rest: &str) -> Option<(String, String)> {
    let mut s = rest.trim();
    // `::: note :::` — 끝 쌍점 줄은 꾸밈
    if let Some(stripped) = s.strip_suffix(":::") {
        let t = stripped.trim_end_matches(':');
        if t.ends_with(char::is_whitespace) || t.is_empty() {
            s = t.trim_end();
        }
    }
    if s.is_empty() {
        return None;
    }
    if let Some(body) = s.strip_prefix('{') {
        let close = body.find('}')?;
        let attrs = &body[..close];
        let name = attrs.split_whitespace().find_map(|t| t.strip_prefix('.'))?.to_string();
        let title = body[close + 1..].trim().to_string();
        return valid_box_name(&name).then_some((name, title));
    }
    let name_len = s.find(char::is_whitespace).unwrap_or(s.len());
    let name = &s[..name_len];
    valid_box_name(name).then(|| (name.to_string(), s[name_len..].trim().to_string()))
}

fn valid_box_name(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

/// 상자 종류. 원본 여섯 이름 밖은 [`BoxKind::Other`](테두리 상자, 결정 D4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxKind {
    Note,
    Tip,
    Warning,
    Caution,
    Details,
    Columns,
    Other,
}

impl BoxKind {
    pub fn of(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "note" => Self::Note,
            "tip" => Self::Tip,
            "warning" => Self::Warning,
            "caution" => Self::Caution,
            "details" | "details-open" => Self::Details,
            "columns" => Self::Columns,
            _ => Self::Other,
        }
    }
}

/// 울타리 정보 칸(`lumi-box` 뒤) → (이름, 제목).
pub fn box_info(meta: Option<&str>) -> (String, String) {
    let meta = meta.unwrap_or("").trim();
    let n = meta.find(char::is_whitespace).unwrap_or(meta.len());
    (meta[..n].to_string(), meta[n..].trim().to_string())
}

struct BoxSpan {
    open: usize,
    close: Option<usize>,
    colons: usize,
    indent: usize,
    name: String,
    title: String,
    parent: Option<usize>,
    /// 안쪽 물결 울타리·자식 상자 울타리의 가장 긴 길이.
    inner: usize,
}

/// 파싱 전 글 다듬기: `:::` 상자 → `lumi-box` 울타리, `%%` 여러 줄 주석·약어 정의 줄 `*[이름]: 풀이`(P1, [`crate::abbr`]) → 공백.
/// 줄 수는 늘 같고, 주석·약어 정의는 바이트 수도 같다. 바꿀 것이 없으면 빌린 글 그대로(`:::`·`%%`·`*[` 가 없으면 훑지도 않는다).
pub fn prepare_blocks(text: &str) -> Cow<'_, str> {
    // (2026-11-10) HTML `<details>` 블록은 접는 상자(`::: details 제목`)로 읽는다 — 예전에는 글자로만 나왔다
    if text.contains("<details") {
        if let Some(boxed) = details_to_boxes(text) {
            return Cow::Owned(prepare_boxes(&boxed).into_owned());
        }
    }
    prepare_boxes(text)
}

/// `<summary>제목</summary>` 줄(앞뒤 공백 허용)의 제목.
fn summary_title(line: &str) -> Option<&str> {
    let t = line.trim();
    let rest = t.strip_prefix("<summary>")?;
    Some(rest.strip_suffix("</summary>")?.trim())
}

/// HTML `<details>` … `</details>` 블록(태그가 줄을 혼자 차지할 때만)을 `::: details 제목` … `:::` 로. 줄 수는 그대로다
/// (`<summary>` 줄이 따로 있으면 빈 줄이 된다). 울타리 코드 블록 안·들여쓴 줄(4칸 이상)·닫는 줄이 없는 것은 그대로. 바꾼 것이
/// 없으면 `None`.
fn details_to_boxes(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.split('\n').collect();
    let body = |i: usize| -> &str { lines[i].strip_suffix('\r').unwrap_or(lines[i]) };
    let n = lines.len();
    let mut out: Vec<Option<String>> = vec![None; n];
    let mut fence: Option<(u8, usize)> = None;
    // 열린 `<details>`: (여는 줄, 제목, 제목 줄)
    let mut stack: Vec<(usize, String, Option<usize>, bool)> = Vec::new();
    let mut changed = false;
    for i in 0..n {
        let line = body(i);
        if let Some((ch, len)) = fence {
            if fence_closes(line, ch, len) {
                fence = None;
            }
            continue;
        }
        if let Some(f) = fence_open(line) {
            fence = Some(f);
            continue;
        }
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent > 3 {
            continue;
        }
        let t = line.trim();
        let lower = t.to_ascii_lowercase();
        if lower == "</details>" {
            if let Some((open, title, summary, opened)) = stack.pop() {
                // `<details open>` 은 처음부터 펼친 상자(`details-open`)
                let name = if opened { "::: details-open" } else { "::: details" };
                out[open] = Some(if title.is_empty() { name.to_string() } else { format!("{name} {title}") });
                if let Some(sl) = summary {
                    out[sl] = Some(String::new());
                }
                out[i] = Some(":::".to_string());
                changed = true;
            }
        } else if lower == "<details>" || lower == "<details open>" {
            stack.push((i, String::new(), None, lower == "<details open>"));
        } else if let Some(rest) = lower.strip_prefix("<details>").or_else(|| lower.strip_prefix("<details open>")) {
            // `<details><summary>제목</summary>` 한 줄
            let at = t.len() - rest.len();
            if let Some(title) = summary_title(&t[at..]) {
                stack.push((i, title.to_string(), None, lower.starts_with("<details open>")));
            }
        } else if let Some(top) = stack.last_mut()
            && top.1.is_empty()
            && top.2.is_none()
            && let Some(title) = summary_title(t)
        {
            // 여는 줄 바로 아래(빈 줄은 건너뛰고) 첫 글 줄이 제목 줄일 때만
            if (top.0 + 1..i).all(|k| body(k).trim().is_empty()) {
                top.1 = title.to_string();
                top.2 = Some(i);
            }
        }
    }
    if !changed {
        return None;
    }
    let mut s = String::with_capacity(text.len());
    for i in 0..n {
        if i > 0 {
            s.push('\n');
        }
        match &out[i] {
            Some(new) => {
                s.push_str(new);
                if lines[i].ends_with('\r') {
                    s.push('\r');
                }
            }
            None => s.push_str(lines[i]),
        }
    }
    Some(s)
}

fn prepare_boxes(text: &str) -> Cow<'_, str> {
    let has_box = text.contains(":::");
    let has_comment = text.contains("%%");
    let has_abbr = text.contains("*[");
    if !has_box && !has_comment && !has_abbr {
        return Cow::Borrowed(text);
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let body = |i: usize| -> &str { lines[i].strip_suffix('\r').unwrap_or(lines[i]) };
    let n = lines.len();

    // 앞맺음(첫 줄 `---` … `---`/`...`)은 건드리지 않는다
    let mut i = 0;
    if body(0).trim_end() == "---"
        && let Some(end) = (1..n).find(|&j| matches!(body(j).trim_end(), "---" | "..."))
    {
        i = end + 1;
    }

    let mut fence: Option<(u8, usize)> = None;
    let mut boxes: Vec<BoxSpan> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut comments: Vec<Range<usize>> = Vec::new();
    while i < n {
        let line = body(i);
        if let Some((ch, len)) = fence {
            if fence_closes(line, ch, len) {
                fence = None;
                if ch == b'~' {
                    for &b in &stack {
                        boxes[b].inner = boxes[b].inner.max(line.trim().len());
                    }
                }
            }
            i += 1;
            continue;
        }
        if let Some((ch, len)) = fence_open(line) {
            fence = Some((ch, len));
            if ch == b'~' {
                for &b in &stack {
                    boxes[b].inner = boxes[b].inner.max(len);
                }
            }
            i += 1;
            continue;
        }
        if has_comment {
            let indent = line.len() - line.trim_start_matches(' ').len();
            if indent <= 3
                && line.trim() == "%%"
                && let Some(end) = (i + 1..n).find(|&j| body(j).trim() == "%%")
            {
                comments.push(i..end + 1);
                i = end + 1;
                continue;
            }
        }
        // 약어 정의 줄은 문단을 끊고 사라진다(원본 `abbr_def` — 빈 줄과 같은 몫)
        if has_abbr && crate::abbr::def_line(line).is_some() {
            comments.push(i..i + 1);
            i += 1;
            continue;
        }
        if has_box && let Some((indent, colons, rest)) = colon_run(line) {
            if rest.trim().is_empty() {
                if let Some(&top) = stack.last()
                    && colons >= boxes[top].colons
                {
                    boxes[top].close = Some(i);
                    stack.pop();
                }
            } else if let Some((name, title)) = parse_box_params(rest) {
                boxes.push(BoxSpan { open: i, close: None, colons, indent, name, title, parent: stack.last().copied(), inner: 0 });
                stack.push(boxes.len() - 1);
            }
        }
        i += 1;
    }
    if boxes.is_empty() && comments.is_empty() {
        return Cow::Borrowed(text);
    }

    // 울타리 길이: 안쪽 물결 울타리·자식 상자보다 하나 길게(자식이 먼저 — 뒤에서부터)
    let mut need = vec![3usize; boxes.len()];
    for b in (0..boxes.len()).rev() {
        need[b] = need[b].max(boxes[b].inner + 1).max(3);
        if let Some(p) = boxes[b].parent {
            boxes[p].inner = boxes[p].inner.max(need[b]);
            need[p] = need[p].max(need[b] + 1);
        }
    }

    let mut out: Vec<Cow<'_, str>> = lines.iter().map(|l| Cow::Borrowed(*l)).collect();
    for r in comments {
        for j in r {
            let l = lines[j];
            let cr = l.ends_with('\r');
            let mut s = " ".repeat(l.len() - cr as usize);
            if cr {
                s.push('\r');
            }
            out[j] = Cow::Owned(s);
        }
    }
    for (b, bx) in boxes.iter().enumerate() {
        let tildes = "~".repeat(need[b]);
        let pad = " ".repeat(bx.indent);
        let cr = |j: usize| if lines[j].ends_with('\r') { "\r" } else { "" };
        let title = if bx.title.is_empty() { String::new() } else { format!(" {}", bx.title) };
        out[bx.open] = Cow::Owned(format!("{pad}{tildes}{BOX_LANG} {}{title}{}", bx.name, cr(bx.open)));
        if let Some(c) = bx.close {
            out[c] = Cow::Owned(format!("{pad}{tildes}{}", cr(c)));
        }
    }
    Cow::Owned(out.join("\n"))
}

/// 다듬은 글(`prepared`)의 자리 → 원문(`original`) 자리. 두 글은 줄 수가 같으므로 같은 줄·같은 칸으로 옮긴다(바꾼 줄은 그 줄 안에서
/// 끝을 넘지 않게). 다듬은 것이 없으면 그대로다.
pub fn map_offset(prepared: &str, original: &str, offset: usize) -> usize {
    if prepared.len() == original.len() && prepared == original {
        return offset.min(original.len());
    }
    let p = prepared.as_bytes();
    let off = offset.min(p.len());
    let line = p[..off].iter().filter(|&&b| b == b'\n').count();
    let line_start = p[..off].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    let col = off - line_start;
    let o = original.as_bytes();
    let mut start = 0;
    for _ in 0..line {
        match o[start..].iter().position(|&b| b == b'\n') {
            Some(i) => start += i + 1,
            None => return original.len(),
        }
    }
    let end = o[start..].iter().position(|&b| b == b'\n').map_or(o.len(), |i| start + i);
    let mut at = (start + col).min(end);
    while !original.is_char_boundary(at) {
        at -= 1;
    }
    at
}

// ── 정의 목록 ───────────────────────────────────────────────────────────────

/// 정의 목록 항목: 용어(문단 첫 줄 — 빈 줄 뒤에 뜻풀이만 오면 없음)와 뜻풀이들(마크다운 원문).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefItem {
    pub term: Option<String>,
    pub defs: Vec<String>,
}

/// 뜻풀이 표지 줄(`:` 또는 `~` + 공백, 들여쓰기 3칸까지, 빈 뜻풀이 안 됨 — markdown-it-deflist `skipMarker`)이면 내용.
fn def_marker(line: &str) -> Option<&str> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let after = rest.strip_prefix(':').or_else(|| rest.strip_prefix('~'))?;
    if !after.starts_with([' ', '\t']) {
        return None;
    }
    let content = after.trim();
    (!content.is_empty()).then_some(content)
}

/// 문단 원문이 정의 목록인가: 「용어 한 줄 + `:   뜻`」(markdown-rs 는 둘을 문단 하나로 묶는다) 또는 빈 줄 뒤 뜻풀이만.
/// 표지가 아닌 줄은 앞 뜻풀이에 이어 붙는다(게으른 이음). 용어가 두 줄 이상이면 정의 목록이 아니다(원본과 같다).
pub fn deflist(src: &str) -> Option<DefItem> {
    let lines: Vec<&str> = src.lines().collect();
    let first = *lines.first()?;
    let (term, from) = if def_marker(first).is_some() {
        (None, 0)
    } else {
        def_marker(lines.get(1)?)?;
        (Some(first.trim().to_string()), 1)
    };
    let mut defs: Vec<String> = Vec::new();
    for line in &lines[from..] {
        match def_marker(line) {
            Some(c) => defs.push(c.to_string()),
            None => {
                let last = defs.last_mut()?;
                last.push('\n');
                last.push_str(line.trim());
            }
        }
    }
    Some(DefItem { term, defs })
}

// ── 상자 열 나누기 ──────────────────────────────────────────────────────────

/// `::: columns` 상자 안을 열로 나눈다: 바로 아래 자식 상자 하나가 열 하나(이름은 무엇이든, `::: column` 이 흔하다),
/// 상자 밖 글(빈 줄 아닌 것)은 이어진 덩어리마다 열 하나. 열이 둘 미만이면 빈 목록(나누지 않음).
/// `body` 는 다듬은 글(자식 상자는 이미 `lumi-box` 울타리)이다. 각 열은 (body 안 시작 바이트, 글).
pub fn split_columns(body: &str) -> Vec<(usize, String)> {
    let mut cols: Vec<(usize, String)> = Vec::new();
    let mut loose: Option<(usize, String)> = None;
    let mut child: Option<(u8, usize, usize, String)> = None; // (문자, 길이, 시작, 글)
    let mut fence: Option<(u8, usize)> = None;
    let mut at = 0usize;
    for raw in body.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        let start = at;
        at += raw.len();
        if let Some((ch, len, s, mut text)) = child.take() {
            if fence_closes(line, ch, len) {
                cols.push((s, text));
            } else {
                text.push_str(raw);
                child = Some((ch, len, s, text));
            }
            continue;
        }
        if let Some((ch, len)) = fence {
            if fence_closes(line, ch, len) {
                fence = None;
            }
            if let Some(l) = loose.as_mut() {
                l.1.push_str(raw);
            }
            continue;
        }
        if let Some((ch, len)) = fence_open(line) {
            if line.trim_start_matches(|c| c == ch as char || c == ' ').starts_with(BOX_LANG) {
                if let Some(l) = loose.take() {
                    cols.push(l);
                }
                child = Some((ch, len, at, String::new()));
                continue;
            }
            fence = Some((ch, len));
        }
        if line.trim().is_empty() {
            if let Some(l) = loose.take() {
                cols.push(l);
            }
            continue;
        }
        match loose.as_mut() {
            Some(l) => l.1.push_str(raw),
            None => loose = Some((start, raw.to_string())),
        }
    }
    if let Some((_, _, s, text)) = child {
        cols.push((s, text));
    }
    if let Some(l) = loose {
        cols.push(l);
    }
    if cols.len() < 2 { Vec::new() } else { cols }
}

// ── 속성 `{…}` ──────────────────────────────────────────────────────────────

/// 속성 묶음(원본이 쓰는 넷만 남긴다 — 다른 이름은 받아 버린다).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attrs {
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub width: Option<String>,
    pub height: Option<String>,
}

/// `{` `}` 안 글 → 속성. 낱말마다 `#id`·`.cls`·`이름=값`(`"…"` 따옴표 가능)이어야 한다(하나라도 아니면 속성이 아니다).
pub fn parse_attrs(inner: &str) -> Option<Attrs> {
    let mut attrs = Attrs::default();
    let mut rest = inner.trim();
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        let next = if let Some(eq) = rest.find('=').filter(|&e| !rest[..e].contains(char::is_whitespace)) {
            let key = &rest[..eq];
            let after = &rest[eq + 1..];
            let (value, next) = if let Some(q) = after.strip_prefix('"') {
                let end = q.find('"')?;
                (&q[..end], &q[end + 1..])
            } else {
                let end = after.find(char::is_whitespace).unwrap_or(after.len());
                (&after[..end], &after[end..])
            };
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                return None;
            }
            match key.to_ascii_lowercase().as_str() {
                "width" => attrs.width = Some(value.to_string()),
                "height" => attrs.height = Some(value.to_string()),
                "id" => attrs.id = Some(value.to_string()),
                "class" => attrs.classes.extend(value.split_whitespace().map(str::to_string)),
                _ => {}
            }
            next
        } else {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let word = &rest[..end];
            if let Some(id) = word.strip_prefix('#').filter(|s| !s.is_empty()) {
                attrs.id = Some(id.to_string());
            } else if let Some(c) = word.strip_prefix('.').filter(|s| !s.is_empty()) {
                attrs.classes.push(c.to_string());
            } else {
                return None;
            }
            &rest[end..]
        };
        rest = next.trim_start();
    }
    Some(attrs)
}

/// 글 끝의 속성 묶음 `… {#id .cls}` → (속성을 뗀 글의 길이(앞 공백도 뗌), 속성).
pub fn trailing_attrs(text: &str) -> Option<(usize, Attrs)> {
    let t = text.trim_end();
    let inner = t.strip_suffix('}')?;
    let open = inner.rfind('{')?;
    let attrs = parse_attrs(&inner[open + 1..])?;
    Some((t[..open].trim_end().len(), attrs))
}

/// 글 맨 앞의 속성 묶음 `{width=300}…` → (속성 끝 바이트, 속성).
pub fn leading_attrs(text: &str) -> Option<(usize, Attrs)> {
    let inner = text.strip_prefix('{')?;
    let close = inner.find('}')?;
    let attrs = parse_attrs(&inner[..close])?;
    Some((close + 2, attrs))
}

/// `{#id}` 로 아이디를 단 ATX 제목의 줄(0부터). 울타리 안은 보지 않는다.
pub fn heading_id_line(text: &str, id: &str) -> Option<usize> {
    if id.is_empty() || !text.contains('{') {
        return None;
    }
    let mut fence: Option<(u8, usize)> = None;
    for (i, raw) in text.split('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some((ch, len)) = fence {
            if fence_closes(line, ch, len) {
                fence = None;
            }
            continue;
        }
        if let Some(f) = fence_open(line) {
            fence = Some(f);
            continue;
        }
        let t = line.trim_start();
        if !t.starts_with('#') || line.len() - t.len() > 3 {
            continue;
        }
        if let Some((_, attrs)) = trailing_attrs(t)
            && attrs.id.as_deref().is_some_and(|a| a == id || a.eq_ignore_ascii_case(id))
        {
            return Some(i);
        }
    }
    None
}

// ── 2. 파싱 뒤 mdast 다시 쓰기 ───────────────────────────────────────────────

/// 문서 나무 전체에 확장 문법을 적용한다(`source` = 파싱한 글, 위치 기준). 약어는 없는 것으로 친다 — 정의 줄은 [`prepare_blocks`] 가
/// 이미 지웠으므로 원문에서 모은 정의를 [`transform_with`] 로 넘긴다.
pub fn transform(root: &mut Node, source: &str) {
    transform_with(root, source, &Abbrs::default());
}

/// [`transform`] + 문서 전체의 약어 정의([`crate::abbr::defs`] — 원문에서 모은다).
pub fn transform_with(root: &mut Node, source: &str, abbrs: &Abbrs) {
    walk(root, source, abbrs, false);
}

fn walk(node: &mut Node, source: &str, abbrs: &Abbrs, in_autolink: bool) {
    let block = matches!(node, Node::Paragraph(_) | Node::Heading(_) | Node::TableCell(_));
    let strip_block_attrs = matches!(node, Node::Paragraph(_) | Node::Heading(_));
    let inline = block
        || matches!(node, Node::Emphasis(_) | Node::Strong(_) | Node::Delete(_) | Node::Link(_) | Node::LinkReference(_));
    // 자동 링크(`<https://…>`·글 속 주소) 글자에는 이모지를 넣지 않는다(원본 `autolinkLevel`)
    let in_autolink = in_autolink
        || (matches!(node, Node::Link(_))
            && node.position().and_then(|p| source.get(p.start.offset..)).is_some_and(|s| !s.starts_with('[')));
    if inline && let Some(children) = node.children_mut() {
        if strip_block_attrs {
            strip_trailing_attrs(children, source);
        }
        let taken = std::mem::take(children);
        *children = process_level(taken, source, block, abbrs, in_autolink);
        // 원시 HTML `<sub>`/`<sup>` 짝 → 첨자 요소(docs/98 #27)
        *children = crate::html_tags::pair_scripts(std::mem::take(children));
    }
    if let Some(children) = node.children_mut() {
        for child in children {
            walk(child, source, abbrs, in_autolink);
        }
    }
}

/// 문단·제목 끝 `{…}` 을 뗀다(제목 앵커는 앱이 원문에서 찾는다 — [`heading_id_line`]).
fn strip_trailing_attrs(children: &mut Vec<Node>, source: &str) {
    let n = children.len();
    // 인라인 개체 바로 뒤의 `{…}` 은 그 개체의 것(그림 크기 — `attrs_after_inline`)
    let adjacent = n >= 2
        && !matches!(children[n - 2], Node::Text(_))
        && children[n - 2].position().map(|p| p.end.offset) == children[n - 1].position().map(|p| p.start.offset);
    let Some(Node::Text(t)) = children.last_mut() else { return };
    let Some((keep, _)) = trailing_attrs(&t.value) else { return };
    if keep == 0 && adjacent {
        return;
    }
    let Some(pos) = t.position.clone() else { return };
    let Some(raw) = source.get(pos.start.offset..pos.end.offset) else { return };
    let Some(map) = text_map(&t.value, raw) else { return };
    let end = pos.start.offset + map.src[keep];
    t.value.truncate(keep);
    t.position = Some(Position { start: pos.start.clone(), end: point_at(source, &pos.start, end) });
    if t.value.is_empty() {
        children.pop();
    }
}

/// 글 값 바이트 ↔ 원문 자리(값 바이트마다 원문 상대 자리, 끝 하나 더)와 글자 그대로인 바이트(이스케이프·문자 참조).
pub(crate) struct TextMap {
    src: Vec<usize>,
    literal: Vec<bool>,
}

/// 글 노드 값과 그 원문을 맞춰 본다. 이스케이프 `\*`, 문자 참조 `&amp;`, 이어진 줄 앞 공백·`>` 를 안다. 못 맞추면 `None`.
pub(crate) fn text_map(value: &str, raw: &str) -> Option<TextMap> {
    let v = value.as_bytes();
    let r = raw.as_bytes();
    if v == r {
        return Some(TextMap { src: (0..=v.len()).collect(), literal: vec![false; v.len()] });
    }
    let mut src = vec![0usize; v.len() + 1];
    let mut literal = vec![false; v.len()];
    let (mut i, mut j) = (0usize, 0usize);
    while j < v.len() {
        let rb = *r.get(i)?;
        if rb == b'\\' && r.get(i + 1).is_some_and(|b| b.is_ascii_punctuation()) && r[i + 1] == v[j] {
            src[j] = i;
            literal[j] = true;
            i += 2;
            j += 1;
            continue;
        }
        if rb == b'&'
            && let Some(semi) = r[i..].iter().take(34).position(|&b| b == b';')
            && semi > 1
            && r[i + 1..i + semi].iter().all(|b| b.is_ascii_alphanumeric() || *b == b'#')
            // 값에 `&` 가 그대로 있는데 `&amp;` 가 아니면 풀리지 않은(틀린) 참조 — 글자 그대로 맞춘다
            && !(v[j] == b'&' && &r[i..i + semi + 1] != b"&amp;")
        {
            // 문자 참조 하나 = 값의 글자 하나
            let clen = value[j..].chars().next().map_or(1, char::len_utf8);
            for k in j..(j + clen).min(v.len()) {
                src[k] = i;
                literal[k] = true;
            }
            i += semi + 1;
            j += clen;
            continue;
        }
        if rb == v[j] {
            src[j] = i;
            i += 1;
            j += 1;
            continue;
        }
        if matches!(rb, b' ' | b'\t' | b'>') && i > 0 {
            i += 1;
            continue;
        }
        return None;
    }
    src[v.len()] = r.len().max(i);
    Some(TextMap { src, literal })
}

/// `base` 자리(그 글 기준 바이트 `base.offset`)에서 `target` 바이트까지 간 자리.
fn point_at(source: &str, base: &Point, target: usize) -> Point {
    let bytes = source.as_bytes();
    let from = base.offset.min(bytes.len());
    let to = target.min(bytes.len()).max(from);
    let seg = &bytes[from..to];
    let nl = seg.iter().filter(|&&b| b == b'\n').count();
    let column = match seg.iter().rposition(|&b| b == b'\n') {
        Some(last) => to - (from + last + 1) + 1,
        None => base.column + (to - from),
    };
    Point { line: base.line + nl, column, offset: target }
}

/// 글 노드 하나를 다룰 자료.
struct TextItem {
    text: Text,
    map: Option<TextMap>,
    /// 지울 범위·바꿀 노드(값 바이트 범위).
    cuts: Vec<(Range<usize>, Option<Node>)>,
    /// 잘린 바이트(빨리 묻기 — 글자마다 범위 목록을 훑지 않게).
    cut_mask: Vec<bool>,
}

impl TextItem {
    fn start(&self) -> usize {
        self.text.position.as_ref().map_or(0, |p| p.start.offset)
    }
    fn abs(&self, k: usize) -> usize {
        self.start() + self.map.as_ref().map_or(k, |m| m.src[k.min(m.src.len() - 1)])
    }
    fn usable(&self) -> bool {
        self.map.is_some() && self.text.position.is_some()
    }
    fn is_literal(&self, k: usize) -> bool {
        self.map.as_ref().is_none_or(|m| m.literal.get(k).copied().unwrap_or(true))
    }
    fn is_cut(&self, k: usize) -> bool {
        self.cut_mask.get(k).copied().unwrap_or(false)
    }
    fn cut(&mut self, range: Range<usize>, node: Option<Node>) {
        let end = range.end.min(self.cut_mask.len());
        self.cut_mask[range.start.min(end)..end].fill(true);
        self.cuts.push((range, node));
    }
    /// 구분자 후보 바이트(그대로 글자·잘린 자리 아님).
    fn live(&self, k: usize, ch: u8) -> bool {
        self.text.value.as_bytes().get(k) == Some(&ch) && !self.is_literal(k) && !self.is_cut(k)
    }
    fn position(&self, source: &str, range: Range<usize>) -> Option<Position> {
        let base = &self.text.position.as_ref()?.start;
        Some(Position { start: point_at(source, base, self.abs(range.start)), end: point_at(source, base, self.abs(range.end)) })
    }
}

enum Item {
    Text(TextItem),
    Other(Node, bool),
}

fn named(name: &str, content: &str, item: &TextItem, source: &str, outer: Range<usize>, inner: Range<usize>) -> Node {
    Node::MdxJsxTextElement(MdxJsxTextElement {
        children: vec![Node::Text(Text { value: content.to_string(), position: item.position(source, inner) })],
        position: item.position(source, outer),
        name: Some(name.to_string()),
        attributes: Vec::new(),
    })
}

fn html(value: &str, position: Option<Position>) -> Node {
    Node::Html(Html { value: value.to_string(), position })
}

fn is_punct(c: char) -> bool {
    c.is_ascii_punctuation() || (!c.is_ascii() && !c.is_alphanumeric() && !c.is_whitespace())
}

/// 형광펜·밑줄 구분자(두 글자).
struct Delim {
    item: usize,
    at: usize,
    marker: u8,
    open: bool,
    close: bool,
}

fn process_level(children: Vec<Node>, source: &str, block: bool, abbrs: &Abbrs, in_autolink: bool) -> Vec<Node> {
    // 확장 문법 글자가 하나도 없으면 그대로(대부분의 문단)
    let interesting = children.iter().any(|c| match c {
        Node::Text(t) => {
            t.value.bytes().any(|b| matches!(b, b'=' | b'+' | b'~' | b'^' | b'#' | b'%' | b'{'))
                || (!in_autolink && !crate::emoji::find(&t.value, |_| true).is_empty())
                || (!in_autolink && crate::emoji::has_presentation_marks(&t.value))
                || !abbrs.find(&t.value, |_| true).is_empty()
        }
        _ => false,
    });
    if !interesting {
        return children;
    }
    let mut items: Vec<Item> = children
        .into_iter()
        .map(|node| match node {
            Node::Text(text) => {
                let mut map = text
                    .position
                    .as_ref()
                    .and_then(|p| source.get(p.start.offset..p.end.offset))
                    .and_then(|raw| text_map(&text.value, raw));
                // 이스케이프한 글자로 시작하는 글 노드는 역슬래시 뒤에서 시작한다(`\==` → 값 `==`)
                if let (Some(m), Some(p)) = (map.as_mut(), text.position.as_ref())
                    && p.start.offset > 0
                    && source.as_bytes().get(p.start.offset - 1) == Some(&b'\\')
                    && text.value.as_bytes().first().is_some_and(u8::is_ascii_punctuation)
                    && let Some(first) = m.literal.first_mut()
                {
                    *first = true;
                }
                let cut_mask = vec![false; text.value.len()];
                Item::Text(TextItem { text, map, cuts: Vec::new(), cut_mask })
            }
            other => Item::Other(other, false),
        })
        .collect();

    attrs_after_inline(&mut items, source);
    comments(&mut items);
    if block {
        block_id(&mut items, source);
    }
    let mut delims: Vec<Delim> = Vec::new();
    for ix in 0..items.len() {
        scan_text(&mut items, ix, source, block, &mut delims);
    }
    pair_delims(&mut items, source, &delims);
    // 이모지·약어(P1): 원본 markdown-it 은 둘 다 인라인 규칙 뒤의 글 토큰에 걸고, 이모지가 먼저다
    for item in &mut items {
        let Item::Text(t) = item else { continue };
        if !t.usable() {
            continue;
        }
        let value = t.text.value.clone();
        if !in_autolink {
            for (range, emoji) in crate::emoji::find(&value, |k| !t.is_literal(k) && !t.is_cut(k)) {
                let node = if crate::emoji::needs_emoji_font(emoji) {
                    named(EMOJI, emoji, t, source, range.clone(), range.clone())
                } else {
                    Node::Text(Text { value: emoji.to_string(), position: t.position(source, range.clone()) })
                };
                t.cut(range, Some(node));
            }
            // 글로 쓴 이모지 중 본문 글꼴로는 깨지는 것(VS16·ZWJ·키캡)은 따로 그릴 노드로(docs/98 6.5). 문자 참조로 쓴 것도
            for range in crate::emoji::presentation_ranges(&value) {
                if range.clone().any(|k| t.is_cut(k)) {
                    continue;
                }
                let node = named(EMOJI, &value[range.clone()], t, source, range.clone(), range.clone());
                t.cut(range, Some(node));
            }
        }
        for (range, title) in abbrs.find(&value, |k| !t.is_literal(k) && !t.is_cut(k)) {
            let node = abbr_node(&value[range.clone()], title, t, source, range.clone());
            t.cut(range, Some(node));
        }
    }
    rebuild(items, source)
}

/// 약어 노드: 이름 [`ABBR`], 글 = 약어, 속성 `title` = 풀이.
fn abbr_node(label: &str, title: &str, item: &TextItem, source: &str, range: Range<usize>) -> Node {
    use markdown::mdast::{AttributeContent, AttributeValue, MdxJsxAttribute};
    Node::MdxJsxTextElement(MdxJsxTextElement {
        children: vec![Node::Text(Text { value: label.to_string(), position: item.position(source, range.clone()) })],
        position: item.position(source, range),
        name: Some(ABBR.to_string()),
        attributes: vec![AttributeContent::Property(MdxJsxAttribute {
            name: "title".to_string(),
            value: Some(AttributeValue::Literal(title.to_string())),
        })],
    })
}

/// 약어 노드의 풀이(속성 `title`).
pub fn abbr_title(e: &MdxJsxTextElement) -> Option<&str> {
    use markdown::mdast::{AttributeContent, AttributeValue};
    e.attributes.iter().find_map(|a| match a {
        AttributeContent::Property(p) if p.name == "title" => match &p.value {
            Some(AttributeValue::Literal(s)) => Some(s.as_str()),
            _ => None,
        },
        _ => None,
    })
}

/// 인라인 개체 바로 뒤 `{…}`: 그림이면 `width`/`height` 를 `<img>` 로, 그 밖은 속성 글만 뗀다(markdown-it-attrs).
fn attrs_after_inline(items: &mut [Item], source: &str) {
    for ix in 1..items.len() {
        let (before, after) = items.split_at_mut(ix);
        let Item::Text(t) = &mut after[0] else { continue };
        let Item::Other(prev, removed) = &mut before[ix - 1] else { continue };
        if *removed || !t.usable() || !t.text.value.starts_with('{') {
            continue;
        }
        if !matches!(prev, Node::Image(_) | Node::Strong(_) | Node::Emphasis(_) | Node::Link(_) | Node::InlineCode(_) | Node::Delete(_)) {
            continue;
        }
        // 개체와 `{` 사이에 틈이 없어야 한다
        if prev.position().map(|p| p.end.offset) != Some(t.start()) {
            continue;
        }
        let Some((end, attrs)) = leading_attrs(&t.text.value) else { continue };
        if t.is_literal(0) {
            continue;
        }
        t.cut(0..end, None);
        if let Node::Image(img) = prev
            && (attrs.width.is_some() || attrs.height.is_some())
        {
            let esc = |s: &str| s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;");
            let mut tag = format!("<img src=\"{}\" alt=\"{}\"", esc(&img.url), esc(&img.alt));
            if let Some(title) = &img.title {
                tag.push_str(&format!(" title=\"{}\"", esc(title)));
            }
            if let Some(w) = &attrs.width {
                tag.push_str(&format!(" width=\"{}\"", esc(w)));
            }
            if let Some(h) = &attrs.height {
                tag.push_str(&format!(" height=\"{}\"", esc(h)));
            }
            tag.push_str(" />");
            let position = img.position.clone().map(|p| Position {
                end: t.position(source, 0..end).map_or(p.end.clone(), |q| q.end),
                start: p.start,
            });
            *prev = html(&tag, position);
        }
    }
}

/// 옵시디언 주석 `%%…%%`: 여는 `%%` 다음의 `%%` 까지(형제 노드를 넘어서도) 지운다. 닫는 것이 없으면 그대로(원본 `commentRule`).
fn comments(items: &mut [Item]) {
    // (항목, 바이트) 의 `%%` 자리들
    let mut marks: Vec<(usize, usize)> = Vec::new();
    for (ix, it) in items.iter().enumerate() {
        let Item::Text(t) = it else { continue };
        if !t.usable() {
            continue;
        }
        let b = t.text.value.as_bytes();
        let mut k = 0;
        while k + 1 < b.len() {
            if t.live(k, b'%') && t.live(k + 1, b'%') {
                marks.push((ix, k));
                k += 2;
            } else {
                k += 1;
            }
        }
    }
    let mut m = 0;
    while m + 1 < marks.len() {
        let (a_ix, a_at) = marks[m];
        let (b_ix, b_at) = marks[m + 1];
        if a_ix == b_ix {
            if let Item::Text(t) = &mut items[a_ix] {
                t.cut(a_at..b_at + 2, None);
            }
        } else {
            if let Item::Text(t) = &mut items[a_ix] {
                t.cut(a_at..t.text.value.len(), None);
            }
            for it in &mut items[a_ix + 1..b_ix] {
                match it {
                    Item::Other(_, removed) => *removed = true,
                    Item::Text(t) => {
                        let len = t.text.value.len();
                        t.cut(0..len, None);
                    }
                }
            }
            if let Item::Text(t) = &mut items[b_ix] {
                t.cut(0..b_at + 2, None);
            }
        }
        m += 2;
    }
}

/// 블록 참조 `^id`: 문단·제목·칸의 맨 끝, 앞이 공백(또는 맨 앞)일 때만(원본 `blockIdRule`).
fn block_id(items: &mut [Item], source: &str) {
    let Some(Item::Text(t)) = items.last_mut() else { return };
    if !t.usable() {
        return;
    }
    let value = t.text.value.clone();
    let body_len = value.bytes().rev().take_while(|b| b.is_ascii_alphanumeric() || *b == b'-').count();
    if body_len == 0 || body_len >= value.len() {
        return;
    }
    let caret = value.len() - body_len - 1;
    if !t.live(caret, b'^') || (caret + 1..value.len()).any(|k| t.is_literal(k) || t.is_cut(k)) {
        return;
    }
    if caret > 0 && !value[..caret].ends_with(char::is_whitespace) {
        return;
    }
    let node = named(BLOCK_ID, &value[caret..], t, source, caret..value.len(), caret..value.len());
    t.cut(caret..value.len(), Some(node));
}

/// 글 하나를 왼쪽부터 훑는다: 첨자·태그는 바로 바꾸고, 형광펜·밑줄 구분자는 모은다(짝은 형제를 넘어 [`pair_delims`]).
fn scan_text(items: &mut [Item], ix: usize, source: &str, block: bool, delims: &mut Vec<Delim>) {
    let Item::Text(t) = &mut items[ix] else { return };
    if !t.usable() {
        return;
    }
    let value = t.text.value.clone();
    let b = value.as_bytes();
    let mut k = 0;
    while k < b.len() {
        if t.is_cut(k) || t.is_literal(k) {
            k += 1;
            continue;
        }
        match b[k] {
            ch @ (b'~' | b'^') => {
                let run = (k..b.len()).take_while(|&j| t.live(j, ch)).count();
                if ch == b'~' && run >= 2 {
                    // `~~` 는 취소선 몫(짝이 없어 글로 남은 것)
                    k += run;
                    continue;
                }
                if let Some(close) = (k + 1..b.len()).find(|&j| t.live(j, ch) || t.is_cut(j))
                    && t.live(close, ch)
                    && close > k + 1
                    && !value[k + 1..close].contains(char::is_whitespace)
                    && !(k + 1..close).any(|j| t.is_cut(j))
                {
                    let name = if ch == b'~' { SUB } else { SUP };
                    let node = named(name, &value[k + 1..close], t, source, k..close + 1, k + 1..close);
                    t.cut(k..close + 1, Some(node));
                    k = close + 1;
                    continue;
                }
                k += 1;
            }
            b'#' => {
                let lead_ok = if k == 0 && block && ix == 0 {
                    true
                } else {
                    let abs = t.abs(k);
                    match source.get(..abs).and_then(|s| s.chars().next_back()) {
                        None => true,
                        Some(c) => c.is_whitespace() || matches!(c, '(' | '[' | '"' | '\'' | '‘' | '“'),
                    }
                };
                let body: usize = value[k + 1..]
                    .char_indices()
                    .take_while(|&(o, c)| {
                        (c.is_alphanumeric() || matches!(c, '_' | '/' | '-')) && !t.is_literal(k + 1 + o) && !t.is_cut(k + 1 + o)
                    })
                    .map(|(_, c)| c.len_utf8())
                    .sum();
                let tag = &value[k + 1..k + 1 + body];
                if lead_ok && body > 0 && tag.chars().any(|c| c.is_alphabetic() || c == '_') {
                    let node = named(TAG, &value[k..k + 1 + body], t, source, k..k + 1 + body, k..k + 1 + body);
                    t.cut(k..k + 1 + body, Some(node));
                    k += 1 + body;
                    continue;
                }
                k += 1;
            }
            ch @ (b'=' | b'+') => {
                let run = (k..b.len()).take_while(|&j| t.live(j, ch)).count();
                if run >= 2 {
                    let before = if k == 0 && block && ix == 0 {
                        ' '
                    } else {
                        source.get(..t.abs(k)).and_then(|s| s.chars().next_back()).unwrap_or(' ')
                    };
                    let after = source.get(t.abs(k + run - 1) + 1..).and_then(|s| s.chars().next()).unwrap_or(' ');
                    let (bw, aw) = (before.is_whitespace(), after.is_whitespace());
                    let (bp, ap) = (is_punct(before), is_punct(after));
                    let left = !aw && (!ap || bw || bp);
                    let right = !bw && (!bp || aw || ap);
                    if left || right {
                        // 홀수면 맨 앞 하나는 글자(markdown-it-mark)
                        let mut at = k + run % 2;
                        while at + 1 < k + run {
                            delims.push(Delim { item: ix, at, marker: ch, open: left, close: right });
                            at += 2;
                        }
                    }
                }
                k += run.max(1);
            }
            _ => k += 1,
        }
    }
}

/// 형광펜·밑줄 짝짓기(가까운 여는 것과, 사이에 남은 여는 것은 버림 — CommonMark 구분자 더미와 같은 꼴).
fn pair_delims(items: &mut [Item], source: &str, delims: &[Delim]) {
    let mut stack: Vec<usize> = Vec::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for (d, delim) in delims.iter().enumerate() {
        if delim.close
            && let Some(pos) = stack.iter().rposition(|&o| delims[o].marker == delim.marker)
        {
            pairs.push((stack[pos], d));
            stack.truncate(pos);
            continue;
        }
        if delim.open {
            stack.push(d);
        }
    }
    for (o, c) in pairs {
        let tag = if delims[o].marker == b'=' { "mark" } else { "u" };
        for (d, value) in [(o, format!("<{tag}>")), (c, format!("</{tag}>"))] {
            let delim = &delims[d];
            if let Item::Text(t) = &mut items[delim.item] {
                let node = html(&value, t.position(source, delim.at..delim.at + 2));
                t.cut(delim.at..delim.at + 2, Some(node));
            }
        }
    }
}

fn rebuild(items: Vec<Item>, source: &str) -> Vec<Node> {
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Item::Other(node, removed) => {
                if !removed {
                    out.push(node);
                }
            }
            Item::Text(mut t) => {
                if t.cuts.is_empty() {
                    out.push(Node::Text(t.text));
                    continue;
                }
                t.cuts.sort_by_key(|(r, _)| (r.start, r.end));
                let cuts = std::mem::take(&mut t.cuts);
                let mut at = 0;
                for (range, node) in cuts {
                    if range.start < at {
                        continue; // 겹친 것(주석 안 등)은 앞 것이 이긴다
                    }
                    if range.start > at {
                        out.push(Node::Text(Text {
                            value: t.text.value[at..range.start].to_string(),
                            position: t.position(source, at..range.start),
                        }));
                    }
                    if let Some(node) = node {
                        out.push(node);
                    }
                    at = range.end;
                }
                if at < t.text.value.len() {
                    out.push(Node::Text(Text { value: t.text.value[at..].to_string(), position: t.position(source, at..t.text.value.len()) }));
                }
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "syntax_ext_tests.rs"]
mod tests;
