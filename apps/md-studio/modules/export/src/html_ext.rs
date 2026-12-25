//! HTML 내보내기의 확장 문법(docs/80 P0·P1 — 미리보기와 같은 문법을 HTML 에도 낸다).
//!
//! markdown-rs 는 확장 문법을 모르므로 두 번에 나눠 옮긴다.
//! 1. [`prepare`] — 파싱 전 글: `:::` 상자를 `<div class="box …">`·`<details>` 짝 HTML 줄로(안쪽은 그대로 Markdown 이라 중첩·서식이 산다).
//!    `%%` 주석·약어 정의 줄은 미리보기와 같은 규칙으로 지운다(`syntax_ext::prepare_blocks`).
//! 2. [`finish`] — 만들어진 HTML: `> [!NOTE]` 알림 → `blockquote.alert`, 글 부분(코드·링크·`pre` 밖)의 `==형광펜==`·`++밑줄++`·
//!    `^위^`·`~아래~`·`:이모지:`·약어·`#태그`.
//!
//! 한계: 형광펜·첨자는 서식(`**`)을 가로지르지 못한다(한 글 덩이 안만). 정의 목록·상자 열 나누기·`{#id}` 속성은 아직 옮기지 않는다.

use md_studio_preview::abbr::Abbrs;
use md_studio_preview::callout::CalloutKind;
use md_studio_preview::{abbr, emoji, syntax_ext};

use crate::ast::escape_html;

/// 상자 이름 → (class 종류, 기본 제목 한/영). 원본 여섯 이름 밖은 테두리 상자.
fn box_label(name: &str, ko: bool) -> Option<&'static str> {
    Some(match (name.to_ascii_lowercase().as_str(), ko) {
        ("note", true) => "참고",
        ("note", false) => "Note",
        ("tip", true) => "도움말",
        ("tip", false) => "Tip",
        ("warning", true) => "주의",
        ("warning", false) => "Warning",
        ("caution", true) => "경고",
        ("caution", false) => "Caution",
        _ => return None,
    })
}

fn alert_label(k: CalloutKind, ko: bool) -> &'static str {
    match (k, ko) {
        (CalloutKind::Note, true) => "참고",
        (CalloutKind::Tip, true) => "도움말",
        (CalloutKind::Important, true) => "중요",
        (CalloutKind::Warning, true) => "주의",
        (CalloutKind::Caution, true) => "경고",
        (CalloutKind::Note, false) => "Note",
        (CalloutKind::Tip, false) => "Tip",
        (CalloutKind::Important, false) => "Important",
        (CalloutKind::Warning, false) => "Warning",
        (CalloutKind::Caution, false) => "Caution",
    }
}

fn alert_class(k: CalloutKind) -> &'static str {
    match k {
        CalloutKind::Note => "note",
        CalloutKind::Tip => "tip",
        CalloutKind::Important => "important",
        CalloutKind::Warning => "warning",
        CalloutKind::Caution => "caution",
    }
}

// ───────────────────────── 1. 파싱 전 ─────────────────────────

/// 울타리 여는 줄 → (문자, 길이, 나머지). 들여쓰기 3칸까지.
fn fence_open(line: &str) -> Option<(u8, usize, &str)> {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return None;
    }
    let ch = *t.as_bytes().first()?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let n = t.bytes().take_while(|&b| b == ch).count();
    let rest = &t[n..];
    (n >= 3 && !(ch == b'`' && rest.contains('`'))).then_some((ch, n, rest))
}

fn fence_closes(line: &str, ch: u8, len: usize) -> bool {
    match fence_open(line) {
        Some((c, n, rest)) => c == ch && n >= len && rest.trim().is_empty(),
        None => false,
    }
}

// ───────────────────────── 0. 원문 줄 다듬기(2026-11-10, 내보낸 결과물을 눈으로 보고 찾은 것) ─────────────────────────

/// 한 줄을 코드 조각(`` ` `` 사이) 밖 부분만 `f` 로 바꾼다.
fn outside_code(line: &str, f: &mut dyn FnMut(&str) -> String) -> String {
    if !line.contains('`') {
        return f(line);
    }
    let mut out = String::new();
    let mut rest = line;
    let mut in_code = false;
    while let Some(a) = rest.find('`') {
        let run = rest[a..].bytes().take_while(|b| *b == b'`').count();
        let seg = &rest[..a];
        if in_code { out.push_str(seg) } else { out.push_str(&f(seg)) }
        out.push_str(&rest[a..a + run]);
        in_code = !in_code;
        rest = &rest[a + run..];
    }
    if in_code { out.push_str(rest) } else { out.push_str(&f(rest)) }
    out
}

/// 줄 안 `%%주석%%` 을 지운다.
fn strip_comments(t: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(a) = rest.find("%%") {
        match rest[a + 2..].find("%%") {
            Some(e) => {
                out.push_str(rest[..a].trim_end_matches(' '));
                rest = &rest[a + 2 + e + 2..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// 줄 끝 `{#아이디}`·`{.이름}` 속성(제목 줄). 돌려주는 값 = (속성을 뗀 줄, 아이디).
fn heading_attr(line: &str) -> Option<(&str, Option<&str>)> {
    let t = line.trim_end();
    let open = t.rfind('{')?;
    let inner = t.strip_suffix('}')?.get(open + 1..)?;
    if inner.is_empty() || !inner.split_whitespace().all(|w| w.starts_with('#') || w.starts_with('.')) {
        return None;
    }
    let id = inner.split_whitespace().find_map(|w| w.strip_prefix('#')).filter(|i| !i.is_empty());
    Some((t[..open].trim_end(), id))
}

/// 내보내기 전 원문 다듬기(울타리 코드 블록 밖, 줄 수는 그대로):
/// - 줄 안 `%%주석%%` 지움, 문단 끝 블록 참조 ` ^이름` 지움, 그림 뒤 `{width=…}` 속성 지움
/// - 제목 줄 끝 `{#아이디}`: HTML 은 닻(`<a id>`)으로, 쪽 나눔 글은 지움
/// - 형광펜·밑줄 `==글==`·`++글++`: HTML 은 꼬리표로(안에 굵게가 들어도 되게), 쪽 나눔 글은 표기만 지움(`tags` 면 꼬리표로 남긴다 — PDF)
/// - 정의 목록(`용어` 다음 줄 `: 뜻풀이`): 굵은 용어 + 줄 바꿈 + 들여 쓴 뜻풀이
fn tidy_source(md: &str, html: bool, tags: bool) -> String {
    if !["%%", "{", "==", "++", "\n:", " ^"].iter().any(|k| md.contains(k)) {
        return md.to_string();
    }
    let mut out: Vec<String> = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    // 바로 윗줄이 정의 목록의 용어·뜻풀이 줄인가
    let mut in_def = false;
    for raw in md.split('\n') {
        let (line, cr) = match raw.strip_suffix('\r') {
            Some(l) => (l, "\r"),
            None => (raw, ""),
        };
        if let Some((ch, len)) = fence {
            if fence_closes(line, ch, len) {
                fence = None;
            }
            out.push(raw.to_string());
            continue;
        }
        if let Some((ch, len, _)) = fence_open(line) {
            fence = Some((ch, len));
            in_def = false;
            out.push(raw.to_string());
            continue;
        }
        if line.starts_with("    ") || line.starts_with('\t') {
            out.push(raw.to_string());
            continue;
        }
        let mut l = line.to_string();
        // 제목 속성
        if l.trim_start().starts_with('#')
            && let Some((head, id)) = heading_attr(&l)
        {
            l = match id.filter(|_| html) {
                Some(id) => format!("{head} <a id=\"{}\"></a>", escape_html(id)),
                None => head.to_string(),
            };
        }
        if l.contains("%%") || l.contains("==") || l.contains("++") || l.contains("){") {
            l = outside_code(&l, &mut |seg| {
                let mut t = if seg.contains("%%") { strip_comments(seg) } else { seg.to_string() };
                if t.contains("==") || t.contains("++") {
                    t = if html || tags {
                        pair(&pair(&t, "==", "<mark>", "</mark>", true), "++", "<ins>", "</ins>", true)
                    } else {
                        unwrap_pair(&unwrap_pair(&t, "=="), "++")
                    };
                }
                // 그림 크기 속성 `![글](주소){width=320}`
                while let Some(a) = t.find("){") {
                    match t[a + 2..].find('}') {
                        Some(e) if t[a + 2..a + 2 + e].split_whitespace().all(|w| w.starts_with("width=") || w.starts_with("height=")) && e > 0 => {
                            t.replace_range(a + 1..a + 2 + e + 1, "");
                        }
                        _ => break,
                    }
                }
                t
            });
        }
        // 문단 끝 블록 참조 ` ^이름`
        if let Some(a) = l.rfind(" ^") {
            let id = &l[a + 2..];
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                l.truncate(a);
            }
        }
        // 정의 목록
        let is_def = l.starts_with(':') && l[1..].starts_with([' ', '\t']) && !l[1..].trim().is_empty();
        if is_def && let Some(prev) = out.last_mut().filter(|p| !p.trim().is_empty()) {
            let body = prev.trim_end_matches('\r').to_string();
            if !in_def {
                *prev = format!("**{}**\\{cr}", body.trim());
            } else if !body.ends_with('\\') {
                *prev = format!("{body}\\{cr}");
            }
            l = format!("\u{2003}{}", l[1..].trim());
            in_def = true;
        } else {
            in_def = false;
        }
        out.push(format!("{l}{cr}"));
    }
    out.join("\n")
}

/// `:::` 상자를 HTML 줄로 바꾼 Markdown(바꿀 것이 없으면 `prepare_blocks` 결과 그대로).
pub fn prepare(md: &str, ko: bool) -> String {
    let md = &tidy_source(md, true, true);
    let p = syntax_ext::prepare_blocks(md);
    if !p.contains(syntax_ext::BOX_LANG) {
        return p.into_owned();
    }
    let mut out: Vec<String> = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    // 열린 상자: (울타리 길이, 닫는 꼬리표)
    let mut boxes: Vec<(usize, &'static str)> = Vec::new();
    for raw in p.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if let Some((ch, len)) = fence {
            if fence_closes(line, ch, len) {
                fence = None;
            }
            out.push(raw.to_string());
            continue;
        }
        let t = line.trim();
        if let Some(&(len, close)) = boxes.last()
            && t.len() == len
            && t.bytes().all(|b| b == b'~')
        {
            boxes.pop();
            out.push(String::new());
            out.push(close.to_string());
            out.push(String::new());
            continue;
        }
        if let Some((ch, len, rest)) = fence_open(line) {
            if ch == b'~' && rest.trim_start().starts_with(syntax_ext::BOX_LANG) {
                let (name, title) = syntax_ext::box_info(Some(rest.trim_start().trim_start_matches(syntax_ext::BOX_LANG)));
                let (open, close) = open_box(&name, &title, ko);
                out.push(open);
                out.push(String::new());
                boxes.push((len, close));
            } else {
                fence = Some((ch, len));
                out.push(raw.to_string());
            }
            continue;
        }
        out.push(raw.to_string());
    }
    // 닫는 줄이 없는 상자는 글 끝에서 닫는다
    while let Some((_, close)) = boxes.pop() {
        out.push(String::new());
        out.push(close.to_string());
    }
    out.join("\n")
}

fn open_box(name: &str, title: &str, ko: bool) -> (String, &'static str) {
    let kind = name.to_ascii_lowercase();
    if kind == "details" {
        let t = if title.is_empty() { if ko { "자세히" } else { "Details" }.to_string() } else { escape_html(title) };
        return (format!("<details class=\"box box-details\"><summary>{t}</summary>"), "</details>");
    }
    let class = if box_label(&kind, ko).is_some() { kind.as_str() } else if kind == "columns" || kind == "column" { kind.as_str() } else { "other" };
    let head = match (title.is_empty(), box_label(&kind, ko)) {
        (false, _) => format!("<p class=\"box-title\">{}</p>", escape_html(title)),
        (true, Some(l)) => format!("<p class=\"box-title\">{l}</p>"),
        (true, None) if class == "other" => format!("<p class=\"box-title\">{}</p>", escape_html(name)),
        (true, None) => String::new(),
    };
    (format!("<div class=\"box box-{class}\">{head}"), "</div>")
}

// ───────────────────────── 1'. 쪽 나눔 내보내기(PDF·docx·HWP): mdast 용 평탄화 ─────────────────────────

/// 상자·알림을 보통 인용(굵은 제목 줄 + `>` 본문)으로 바꾼 Markdown. 약어 정의·`%%` 주석은 지운다. 바꿀 것이 없으면 그대로.
/// (`ast::parse` 가 부른다 — 쪽 나눔 내보내기는 HTML 꼬리표를 못 그린다.)
pub fn flatten(md: &str) -> String {
    flatten_with(md, false)
}

/// [`flatten`] 과 같되 `marks` 면 형광펜·밑줄을 지우지 않고 줄 안 꼬리표(`<mark>`·`<ins>`)로 남긴다 — 그 꼬리표를 그릴 줄 아는
/// 내보내기(PDF)가 쓴다(2026-11-10).
pub fn flatten_with(md: &str, marks: bool) -> String {
    let md = &tidy_source(md, false, marks);
    let p = syntax_ext::prepare_blocks(md);
    let has_box = p.contains(syntax_ext::BOX_LANG);
    let has_alert = p.contains("[!");
    if !has_box && !has_alert {
        return p.into_owned();
    }
    let mut out: Vec<String> = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    let mut boxes: Vec<usize> = Vec::new();
    let quote = |d: usize| "> ".repeat(d);
    for raw in p.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let d = boxes.len();
        if let Some((ch, len)) = fence {
            if fence_closes(line, ch, len) {
                fence = None;
            }
            out.push(format!("{}{line}", quote(d)));
            continue;
        }
        let t = line.trim();
        if let Some(&len) = boxes.last()
            && t.len() == len
            && t.bytes().all(|b| b == b'~')
        {
            boxes.pop();
            out.push(String::new());
            continue;
        }
        if let Some((ch, len, rest)) = fence_open(line) {
            if ch == b'~' && rest.trim_start().starts_with(syntax_ext::BOX_LANG) {
                let (name, title) = syntax_ext::box_info(Some(rest.trim_start().trim_start_matches(syntax_ext::BOX_LANG)));
                // 열 나누기(`columns`·`column`)는 이름을 제목으로 쓰지 않는다(쪽 나눔 글에서는 위아래로 놓인 인용)
                let plain = title.is_empty() && matches!(name.to_ascii_lowercase().as_str(), "columns" | "column");
                let label = if title.is_empty() { box_label(&name, true).map(str::to_string).unwrap_or(name) } else { title };
                out.push(String::new());
                if !plain {
                    out.push(format!("{}**{label}**", quote(d + 1)));
                    out.push(quote(d + 1).trim_end().to_string());
                }
                boxes.push(len);
            } else {
                fence = Some((ch, len));
                out.push(format!("{}{line}", quote(d)));
            }
            continue;
        }
        // `> [!NOTE] 제목` → `> **제목**`
        if has_alert
            && let Some(rest) = t.strip_prefix('>').map(str::trim_start)
            && let Some(inner) = rest.strip_prefix("[!")
            && let Some(c) = inner.find(']')
            && let Some(kind) = CalloutKind::parse(&inner[..c])
        {
            let title = inner[c + 1..].trim_start_matches(['+', '-']).trim();
            let label = if title.is_empty() { alert_label(kind, true) } else { title };
            out.push(format!("{}> **{label}**", quote(d)));
            continue;
        }
        out.push(format!("{}{line}", quote(d)));
    }
    out.join("\n")
}

/// 글 덩이의 확장 문법(이모지·형광펜·밑줄·첨자)을 쪽 나눔 글로 풀어 쓴다. 코드는 mdast 가 따로 떼어 주므로 건드리지 않는다.
pub fn flatten_text(t: &str) -> String {
    let mut s = t.to_string();
    if s.contains(':') || s.contains("<3") || s.contains(';') || s.contains(')') {
        let list: Vec<_> = emoji::find(&s, |_| true).into_iter().map(|(r, e)| (r, e.to_string())).collect();
        if let Some(n) = replace_ranges(&s, list.into_iter()) {
            s = n;
        }
    }
    if s.contains("==") || s.contains("++") {
        s = unwrap_pair(&s, "==");
        s = unwrap_pair(&s, "++");
    }
    if s.contains('^') {
        s = script(&s, '^', SUP);
    }
    if s.contains('~') {
        s = script(&s, '~', SUB);
    }
    s
}

const SUP: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ";
const SUB: &str = "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₙᵢ";
const PLAIN: &str = "0123456789+-=()ni";

/// `x^2^` → `x²`: 안의 글자가 모두 유니코드 첨자로 있을 때만. 아니면 그대로 둔다.
fn script(t: &str, d: char, table: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(a) = rest.find(d) {
        let after = &rest[a + 1..];
        let hit = after.find(d).filter(|&e| {
            let inner = &after[..e];
            !inner.is_empty() && !inner.contains(char::is_whitespace) && !after[e + 1..].starts_with(d) && !rest[..a].ends_with(d)
        });
        let mapped = hit.and_then(|e| {
            after[..e]
                .chars()
                .map(|c| PLAIN.chars().position(|p| p == c).and_then(|i| table.chars().nth(i)))
                .collect::<Option<String>>()
                .map(|m| (e, m))
        });
        match mapped {
            Some((e, m)) => {
                out.push_str(&rest[..a]);
                out.push_str(&m);
                rest = &after[e + 1..];
            }
            None => {
                out.push_str(&rest[..a + 1]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn unwrap_pair(t: &str, d: &str) -> String {
    let mut out = String::new();
    let mut rest = t;
    while let Some(a) = rest.find(d) {
        let after = &rest[a + d.len()..];
        match after.find(d).filter(|&e| e > 0 && !after.starts_with(char::is_whitespace) && !after[..e].ends_with(char::is_whitespace)) {
            Some(e) => {
                out.push_str(&rest[..a]);
                out.push_str(&after[..e]);
                rest = &after[e + d.len()..];
            }
            None => {
                out.push_str(&rest[..a + d.len()]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

// ───────────────────────── 2. 만든 HTML 다듬기 ─────────────────────────

/// 알림·글 부분 확장 문법을 입힌다.
pub fn finish(html: &str, abbrs: &Abbrs, ko: bool) -> String {
    let mut h = alerts(html, ko);
    if h.contains("==") || h.contains("++") || h.contains('^') || h.contains('~') {
        h = map_text(&h, &mut |t| Some(inline_marks(t)));
    }
    if h.contains(':') || h.contains("<3") || h.contains(';') || h.contains(')') {
        h = map_text(&h, &mut |t| replace_ranges(t, emoji::find(t, |_| true).into_iter().map(|(r, e)| (r, e.to_string()))));
    }
    if !abbrs.is_empty() {
        h = map_text(&h, &mut |t| {
            replace_ranges(t, abbrs.find(t, |_| true).into_iter().map(|(r, title)| (r.clone(), format!("<abbr title=\"{}\">{}</abbr>", escape_html(title), &t[r]))))
        });
    }
    if h.contains('#') {
        h = map_text(&h, &mut |t| Some(tags(t)));
    }
    h
}

/// 본문 약어 정의(미리보기와 같은 규칙: 앞맺음·울타리 코드 안은 제외).
pub fn abbr_defs(md: &str) -> Abbrs {
    abbr::defs(md)
}

fn replace_ranges(t: &str, ranges: impl Iterator<Item = (std::ops::Range<usize>, String)>) -> Option<String> {
    let mut out = String::new();
    let mut at = 0;
    let mut any = false;
    for (r, s) in ranges {
        if r.start < at {
            continue;
        }
        out.push_str(&t[at..r.start]);
        out.push_str(&s);
        at = r.end;
        any = true;
    }
    any.then(|| {
        out.push_str(&t[at..]);
        out
    })
}

/// `> [!NOTE] 제목` → `<blockquote class="alert alert-note">` + 제목 줄.
fn alerts(html: &str, ko: bool) -> String {
    const OPEN: &str = "<blockquote>\n<p>[!";
    if !html.contains(OPEN) {
        return html.to_string();
    }
    let mut out = String::with_capacity(html.len() + 64);
    let mut rest = html;
    while let Some(at) = rest.find(OPEN) {
        out.push_str(&rest[..at]);
        let after = &rest[at + OPEN.len()..];
        let kind = after.find(']').and_then(|c| CalloutKind::parse(&after[..c]).map(|k| (k, c)));
        let Some((kind, close)) = kind else {
            out.push_str(OPEN);
            rest = after;
            continue;
        };
        let mut tail = &after[close + 1..];
        tail = tail.strip_prefix(['+', '-']).unwrap_or(tail);
        let end_p = tail.find("</p>");
        let end_nl = tail.find('\n');
        let (end, newline) = match (end_nl, end_p) {
            (Some(n), Some(p)) if n < p => (n, true),
            (Some(n), None) => (n, true),
            (_, Some(p)) => (p, false),
            (None, None) => (tail.len(), false),
        };
        let title = tail[..end].trim();
        let label = if title.is_empty() { alert_label(kind, ko).to_string() } else { title.to_string() };
        out.push_str(&format!("<blockquote class=\"alert alert-{}\">\n<p class=\"alert-title\">{label}</p>", alert_class(kind)));
        if newline {
            out.push_str("\n<p>");
            rest = &tail[end + 1..];
        } else {
            rest = tail.get(end + 4..).unwrap_or("");
        }
    }
    out.push_str(rest);
    out
}

/// 글 부분(코드·`pre`·링크·`script`·`style`·`kbd` 밖)에만 `f` 를 건다. `None` 이면 그대로.
fn map_text(html: &str, f: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(html.len());
    let mut skip = 0usize;
    let mut i = 0;
    let b = html.as_bytes();
    while i < b.len() {
        if b[i] == b'<' {
            if html[i..].starts_with("<!--") {
                let end = html[i..].find("-->").map(|e| i + e + 3).unwrap_or(b.len());
                out.push_str(&html[i..end]);
                i = end;
                continue;
            }
            let end = html[i..].find('>').map(|e| i + e + 1).unwrap_or(b.len());
            let tag = &html[i..end];
            let closing = tag.starts_with("</");
            let name: String = tag.trim_start_matches('<').trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
            if matches!(name.as_str(), "code" | "pre" | "a" | "script" | "style" | "kbd" | "samp" | "abbr") && !tag.ends_with("/>") {
                if closing {
                    skip = skip.saturating_sub(1);
                } else {
                    skip += 1;
                }
            }
            out.push_str(tag);
            i = end;
        } else {
            let end = html[i..].find('<').map(|e| i + e).unwrap_or(b.len());
            let text = &html[i..end];
            if skip == 0
                && let Some(s) = f(text)
            {
                out.push_str(&s);
            } else {
                out.push_str(text);
            }
            i = end;
        }
    }
    out
}

/// 두 글자 구분자 쌍 `==x==`·`++x++`, 한 글자 `^x^`·`~x~`(안에 공백 없음).
fn inline_marks(t: &str) -> String {
    let mut s = t.to_string();
    s = pair(&s, "==", "<mark>", "</mark>", true);
    s = pair(&s, "++", "<ins>", "</ins>", true);
    s = pair(&s, "^", "<sup>", "</sup>", false);
    s = pair(&s, "~", "<sub>", "</sub>", false);
    s
}

fn pair(t: &str, d: &str, open: &str, close: &str, spaces_inside: bool) -> String {
    if !t.contains(d) {
        return t.to_string();
    }
    let mut out = String::new();
    let mut rest = t;
    while let Some(a) = rest.find(d) {
        let after = &rest[a + d.len()..];
        // 같은 글자가 이어지면(`~~`, `===`) 구분자가 아님
        let doubled = d.len() == 1 && (after.starts_with(d) || rest[..a].ends_with(d));
        let found = (!doubled).then(|| after.find(d)).flatten().filter(|&e| {
            let inner = &after[..e];
            let ok_edges = !inner.is_empty() && !inner.starts_with(char::is_whitespace) && !inner.ends_with(char::is_whitespace);
            let ok_gap = spaces_inside || !inner.contains(char::is_whitespace);
            // 닫는 쪽 뒤에 같은 글자가 더 붙으면 안 된다
            ok_edges && ok_gap && !(d.len() == 1 && after[e + d.len()..].starts_with(d))
        });
        match found {
            Some(e) => {
                out.push_str(&rest[..a]);
                out.push_str(open);
                out.push_str(&after[..e]);
                out.push_str(close);
                rest = &after[e + d.len()..];
            }
            None => {
                out.push_str(&rest[..a + d.len()]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `#태그`(앞이 글머리·공백·여는 괄호, 숫자만은 제외).
fn tags(t: &str) -> String {
    let b = t.as_bytes();
    let mut out = String::new();
    let mut at = 0;
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'#' && (i == 0 || matches!(b[i - 1], b' ' | b'\t' | b'\n' | b'(' | b'>')) {
            let body: String = t[i + 1..].chars().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '/')).collect();
            if !body.is_empty() && body.chars().any(|c| !c.is_ascii_digit()) {
                out.push_str(&t[at..i]);
                out.push_str(&format!("<span class=\"tag\">#{body}</span>"));
                i += 1 + body.len();
                at = i;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&t[at..]);
    out
}

/// 확장 문법용 스타일(알림 색은 미리보기와 같은 다섯 색, 바탕은 8% 섞기).
pub fn ext_css() -> String {
    let mut s = String::from(
        "mark{background:#fff3a3;padding:0 2px;} ins{text-decoration:underline;} abbr[title]{text-decoration:underline dotted;cursor:help;}\n\
span.tag{background:#eef2f7;color:#35506e;border-radius:10px;padding:0 7px;font-size:.92em;}\n\
.box,blockquote.alert{margin:10px 0;padding:6px 14px;border-left:3px solid #8a8a8a;background:rgba(138,138,138,.08);color:inherit;}\n\
.box>p:first-child,blockquote.alert>p:first-child{margin-top:4px;} .box-title,.alert-title{font-weight:600;margin:4px 0;}\n\
details.box>summary{cursor:pointer;font-weight:600;} .box-other{border:1px solid #c8c8c8;border-left-width:1px;background:none;}\n\
.box-columns{display:flex;gap:18px;border:none;background:none;padding:0;} .box-columns>.box-column{flex:1 1 0;min-width:0;border:none;background:none;padding:0;margin:0;}\n\
li:has(>input[type=checkbox]){list-style:none;margin-left:-1.3em;}\n\
pre.boxtext{line-height:normal;} pre.boxtext code{font-family:'D2Coding','D2Coding ligature',Consolas,monospace;}\n",
    );
    for (k, c) in CalloutKind::ALL.iter().map(|k| (alert_class(*k), k.rgb())) {
        let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
        let rule = format!("border-left-color:#{c:06x};background:rgba({r},{g},{b},.08);");
        s.push_str(&format!("blockquote.alert-{k},.box-{k}{{{rule}}} .alert-{k}>.alert-title,.box-{k}>.box-title{{color:#{c:06x};}}\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(md: &str) -> String {
        crate::html::body_html(md)
    }

    /// (2026-11-10) 내보낸 결과물에 그대로 드러나던 표기들.
    #[test]
    fn source_tidy_for_export() {
        let md = "# 제목 {#top}\n\n글 %%숨김%% 끝 `%%코드%%` ^blk-1\n\n==형광 **굵게**== ++밑줄++\n\n용어\n:   뜻풀이\n\n![그림](a.png){width=120}\n\n```\n%%그대로%% {#x}\n```\n";
        let h = run(md);
        assert!(h.contains("<a id=\"top\"></a>") && !h.contains("{#top}"), "{h}");
        assert!(!h.contains("숨김") && h.contains("<code>%%코드%%</code>") && !h.contains("^blk-1"), "{h}");
        assert!(h.contains("<mark>형광 <strong>굵게</strong></mark>") && h.contains("<ins>밑줄</ins>"), "{h}");
        assert!(h.contains("<strong>용어</strong>") && h.contains("뜻풀이") && !h.contains(":   뜻"), "{h}");
        assert!(!h.contains("{width=120}"), "{h}");
        assert!(h.contains("%%그대로%% {#x}"), "코드 블록 안은 그대로: {h}");
        let flat = flatten(md);
        assert!(flat.contains("# 제목\n") && flat.contains("형광 **굵게** 밑줄") && !flat.contains("숨김"), "{flat}");
        assert_eq!(flat.matches('\n').count(), md.matches('\n').count(), "줄 수는 그대로");
        // 열 나누기: 이름을 제목으로 쓰지 않는다
        let cols = "::: columns\n::: column\n왼쪽\n:::\n::: column\n오른쪽\n:::\n:::\n";
        let h = run(cols);
        assert!(h.contains("box-columns") && h.contains("box-column\"") && !h.contains(">column<") && !h.contains(">columns<"), "{h}");
        assert!(!flatten(cols).contains("**column"), "{}", flatten(cols));
        // 괘선 코드 블록에만 표시
        let boxed = crate::html::mark_box_blocks(&run("```\n┌─┐\n│가│\n└─┘\n```\n\n```\nplain\n```\n"));
        assert_eq!(boxed.matches("<pre class=\"boxtext\">").count(), 1, "{boxed}");
        assert_eq!(boxed.matches("<pre><code").count(), 1, "{boxed}");
        // 쪽 나눔 글: 꼬리표를 남기는 갈래(PDF)
        assert!(flatten_with(md, true).contains("<mark>형광 **굵게**</mark> <ins>밑줄</ins>"), "{}", flatten_with(md, true));
    }

    #[test]
    fn marks_scripts_and_not_in_code() {
        let h = run("==표시== ++밑줄++ H~2~O x^2^ `==코드==` ~~지움~~ 2 ^ 3 ^ 4");
        assert!(h.contains("<mark>표시</mark>"), "{h}");
        assert!(h.contains("<ins>밑줄</ins>"), "{h}");
        assert!(h.contains("H<sub>2</sub>O") && h.contains("x<sup>2</sup>"), "{h}");
        assert!(h.contains("<code>==코드==</code>"), "코드 안은 그대로: {h}");
        assert!(h.contains("<del>지움</del>"), "{h}");
        assert!(h.contains("2 ^ 3 ^ 4"), "공백이 든 것은 첨자 아님: {h}");
    }

    #[test]
    fn emoji_abbr_and_tags() {
        let h = run("좋다 :smile: 와 HTML 입니다 #할일 #2024\n\n*[HTML]: Hyper Text Markup Language\n\n`:smile:`");
        assert!(h.contains("😄"), "{h}");
        assert!(h.contains("<abbr title=\"Hyper Text Markup Language\">HTML</abbr>"), "{h}");
        assert!(h.contains("<span class=\"tag\">#할일</span>"), "{h}");
        assert!(!h.contains("tag\">#2024"), "숫자만은 태그 아님: {h}");
        assert!(!h.contains("*[HTML]"), "정의 줄은 사라진다: {h}");
        assert!(h.contains("<code>:smile:</code>"), "{h}");
    }

    #[test]
    fn colon_boxes_nest_and_keep_markdown() {
        let h = run("::: warning 조심\n본문 **굵게**\n\n:::: details 더보기\n- 하나\n::::\n\n:::\n\n끝");
        assert!(h.contains("<div class=\"box box-warning\"><p class=\"box-title\">조심</p>"), "{h}");
        assert!(h.contains("<strong>굵게</strong>"), "{h}");
        assert!(h.contains("<details class=\"box box-details\"><summary>더보기</summary>"), "{h}");
        assert!(h.contains("<li>하나</li>") && h.contains("</details>") && h.contains("</div>"), "{h}");
        assert!(h.rfind("</div>").unwrap() < h.find("끝").unwrap(), "닫는 줄에서 상자가 닫힌다(글 끝까지 열려 있지 않다): {h}");
        assert!(!h.contains("lumi-box") && !h.contains(":::"), "{h}");
    }

    #[test]
    fn github_alerts_become_boxes() {
        let h = run("> [!TIP]\n> 본문\n> 둘째\n\n> [!WARNING]- 제목\n> 내용\n\n> [!UNKNOWN]\n> x\n\n> 그냥 인용");
        assert!(h.contains("<blockquote class=\"alert alert-tip\">\n<p class=\"alert-title\">도움말</p>\n<p>본문"), "{h}");
        assert!(h.contains("alert-warning\">\n<p class=\"alert-title\">제목</p>\n<p>내용"), "{h}");
        assert!(h.contains("[!UNKNOWN]"), "{h}");
        assert!(h.contains("<blockquote>\n<p>그냥 인용"), "{h}");
    }

    #[test]
    fn flatten_boxes_alerts_and_text() {
        let f = flatten("::: tip 팁\n본문\n\n:::: note\n안쪽\n::::\n:::\n\n> [!WARNING] 조심\n> 내용\n");
        assert!(f.contains("> **팁**") && f.contains("> 본문"), "{f}");
        assert!(f.contains("> > **참고**") && f.contains("> > 안쪽"), "{f}");
        assert!(f.contains("> **조심**") && !f.contains("[!WARNING]"), "{f}");
        assert_eq!(flatten_text("좋다 :smile: x^2^ H~2~O ==강조== ++밑줄++"), "좋다 😄 x² H₂O 강조 밑줄");
        assert_eq!(flatten_text("a^b c^ 그대로"), "a^b c^ 그대로");
    }

    #[test]
    fn page_exports_read_extended_syntax_through_ast_parse() {
        let root = crate::ast::parse("::: tip\n본문 :smile: H~2~O\n:::\n\n`:smile:`\n");
        let t = crate::ast::plain_text(&root);
        assert!(t.contains("팁") || t.contains("도움말"), "{t}");
        assert!(t.contains("😄") && t.contains("H₂O"), "{t}");
        assert!(!t.contains(":::") && !t.contains("lumi-box"), "{t}");
        let kept = format!("{root:?}");
        assert!(kept.contains("InlineCode") && kept.contains("\":smile:\""), "코드 안은 그대로: {kept}");
    }

    #[test]
    fn code_fences_inside_boxes_and_unclosed_boxes() {
        let h = run("::: note\n```\n:::\n==x==\n```\n\n끝나지 않는 상자");
        assert!(h.contains("<div class=\"box box-note\">"), "{h}");
        assert!(h.contains("==x=="), "코드 안은 그대로: {h}");
        assert!(h.trim_end().ends_with("</div>"), "{h}");
    }
}
