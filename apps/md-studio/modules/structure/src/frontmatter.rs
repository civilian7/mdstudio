//! 문서 맨 앞 YAML 앞맺음 → 속성 목록(값 종류별, 읽기만 — 목차 창 「속성」 편집 쪽은 2026-11-07 뺐다: 사람이 직접 적는 편이 빠르다). 원본 `LumiMD.FrontMatter`(`MdReadProperties`).
//!
//! 원본 규칙(사례 뭉치 `properties.json`이 지킨다):
//! - 첫 줄 `---`, 닫는 `---`/`...`가 있어야 앞맺음이다(닫지 않으면 수평선일 수 있다 — 속성도 오류도 없음).
//! - 루트가 지도가 아니거나 YAML 이 깨졌으면(별칭 폭탄 포함) 속성 없이 까닭 한 줄.
//! - 값 종류는 값에서만: 따옴표로 감싼 것은 글, 맨 `true/false`는 체크, 수·`YYYY-MM-DD`·`YYYY-MM-DDTHH:MM(:SS)`.
//!   여러 줄 글(`|`·`>`)·지도·중첩 목록은 복잡(읽기 전용). `tags`·`tag`는 글이어도 목록(쉼표·공백으로 가름),
//!   `aliases`·`alias`는 쉼표로. 흐름형(`[a, b]`)·한 줄 글이면 다시 쓸 때도 한 줄(`flow`).
//! - 키 줄은 「들여쓰지 않은 `키:`」로 찾는다. 못 찾으면 복잡.
//!
//! YAML 해석은 `serde_yaml_ng`(별칭 폭탄 예산이 있다)가 모양만 맡고, 스칼라 글은 원문 줄에서 그대로 읽는다(`3.10`이 `3.1`이
//! 되지 않게, 따옴표 여부를 알게).

use std::sync::LazyLock;

use regex::Regex;
use serde_yaml_ng::Value;

/// 값 종류(원본 `TMdPropKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Text,
    Number,
    Date,
    DateTime,
    Check,
    List,
    Complex,
}

impl PropKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Number => "number",
            Self::Date => "date",
            Self::DateTime => "datetime",
            Self::Check => "check",
            Self::List => "list",
            Self::Complex => "complex",
        }
    }
}

/// 속성 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    pub key: String,
    pub kind: PropKind,
    /// 스칼라 글(목록·복잡이면 빈 글).
    pub text: String,
    pub items: Vec<String>,
    /// 한 줄 꼴(흐름형 목록 또는 한 줄 글로 적은 tags).
    pub flow: bool,
    /// 키 줄(0부터, 원문 기준). 못 찾으면 `None`.
    pub line: Option<usize>,
}

/// 앞맺음 읽기 결과.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Properties {
    /// 앞맺음이 있는가.
    pub present: bool,
    /// 닫는 줄(0부터).
    pub close_line: usize,
    pub items: Vec<Property>,
    /// 깨진 앞맺음의 까닭(`not-map` 또는 파서 문구). 있으면 `items`는 빈다.
    pub error: Option<String>,
}

const SPACE_SPLIT: [&str; 2] = ["tags", "tag"];
const COMMA_SPLIT: [&str; 2] = ["aliases", "alias"];

fn lines_of(text: &str) -> Vec<&str> {
    let v: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    if v.is_empty() { vec![""] } else { v }
}

/// 앞맺음 닫는 줄. 없으면 `None`.
pub fn front_close(lines: &[&str]) -> Option<usize> {
    if lines.len() < 2 || lines[0].trim_end() != "---" {
        return None;
    }
    lines.iter().enumerate().skip(1).find(|(_, l)| matches!(l.trim_end(), "---" | "...")).map(|(i, _)| i)
}

/// 문서의 **연결 문서**(`links:`·`link:` 키, 대소문자 무시) → (원문 줄 0부터, 대상) 목록, 적은 차례 그대로(같은 대상은 한 번).
///
/// 적을 곳 둘(목차의 「연결된 문서」가 쓴다):
/// - **앞맺음**(맨 앞 `---` 사이): `links: [a.md, b.md]`. 키 앞에 `-- ` 를 붙여도 된다(`-- links: …`).
/// - **머리 줄**: 앞맺음이 없을 때 파일 맨 앞(빈 줄은 건너뜀)의 `-- links: a.md, b.md` 줄들. 다른 글이 나오면 거기서 끝 —
///   본문 가운데의 `-- links:` 는 연결이 아니다. 머리 줄은 미리보기에 글로 보인다(앞맺음은 안 보인다).
///
/// 값 꼴 셋: 흐름형 `[a.md, b.md]`, 쉼표 글 `a.md, b.md`, 블록 목록(앞맺음에서 `links:` 다음 줄들의 `- a.md`). 이름에 쉼표·공백이
/// 있으면 따옴표로 감싼다(`"a, b.md"`). 대상은 쓴 그대로 — 어디서 찾을지는 앱이 위키링크와 같은 규칙으로 정한다
/// (`md_studio_nav::resolve`, `abc.md#제목` 앵커도 같다).
pub fn front_links(text: &str) -> Vec<(usize, String)> {
    let lines = lines_of(text);
    // 찾을 구간과 「`--` 표시가 꼭 있어야 하는가」(머리 줄은 있어야 한다 — 평범한 첫 줄 `links: x` 는 연결이 아니다)
    let (lo, hi, need_dash) = match front_close(&lines) {
        Some(close) => (1, close, false),
        None => {
            let mut end = 0;
            while end < lines.len() && (lines[end].trim().is_empty() || lines[end].trim_start().starts_with("--")) {
                end += 1;
            }
            (0, end, true)
        }
    };
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut push = |line: usize, item: &str| {
        let item = item.trim();
        if !item.is_empty() && !out.iter().any(|(_, t)| t == item) {
            out.push((line, item.to_string()));
        }
    };
    let mut i = lo;
    while i < hi {
        // `-- links: …` 의 앞 `--` 를 뗀다
        let raw = lines[i].trim_start();
        let (probe, dashed) = match raw.strip_prefix("--") {
            Some(r) => (r.trim_start(), true),
            None => (lines[i], false),
        };
        let key = if need_dash && !dashed { None } else { top_key(probe) };
        let Some((key, colon)) = key else {
            i += 1;
            continue;
        };
        if !matches!(key.to_ascii_lowercase().as_str(), "links" | "link") {
            i += 1;
            continue;
        }
        let rest = probe[colon + 1..].trim();
        if (rest.is_empty() || rest.starts_with('#')) && !need_dash {
            // 블록 목록: 이어지는 `- 항목` 줄들(빈 줄·주석 줄은 건너뛰고 다른 줄이 나오면 끝)
            let mut j = i + 1;
            while j < hi {
                let t = lines[j].trim();
                if let Some(item) = t.strip_prefix('-').filter(|r| r.is_empty() || r.starts_with([' ', '\t'])) {
                    for it in split_items(item) {
                        push(j, &it);
                    }
                } else if !t.is_empty() && !t.starts_with('#') {
                    break;
                }
                j += 1;
            }
            i = j;
            continue;
        }
        for it in split_items(rest) {
            push(i, &it);
        }
        i += 1;
    }
    out
}

/// 글 한 군데를 바꾸는 편집(바이트 범위를 `text` 로).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkEdit {
    pub range: std::ops::Range<usize>,
    pub text: String,
}

/// 항목을 값에 쓰는 꼴: 쉼표·따옴표·앞뒤 대괄호·` #` 가 있으면 따옴표로 감싼다(읽는 쪽 [`split_items`]가 풀 수 있게).
fn format_item(item: &str) -> String {
    let needs = item.contains([',', '"', '\'']) || item.contains(" #") || item.starts_with(['[', ']', '#']) || item.ends_with(']');
    if !needs {
        item.to_string()
    } else if item.contains('"') {
        format!("'{item}'")
    } else {
        format!("\"{item}\"")
    }
}

/// 연결 문서 `target` 을 문서의 연결 목록에 더하는 편집. 이미 있으면 `None`.
///
/// **한 줄에 하나씩, 있던 순서 그대로 두고 새 것을 맨 뒤에** 다시 쓴다: 이미 있던 연결(흐름형·쉼표 글·블록 목록·`-- links:` 어느
/// 꼴이든)을 적힌 차례대로 모으고 새 것을 끝에 붙여, 그 자리를 아래 꼴로 바꾼다. 예전(2026-11-09)에는 이름 내림차순으로 다시
/// 정렬했는데, 목차에서 끌어 바꾼 순서가 등록할 때마다 풀려 없앴다(2026-11-12 사용자 결정 「뒤에 붙임」).
/// ```text
/// links:
///   - 먼저 있던 것.md
///   - 새로 등록한 것.md
/// ```
/// 앞맺음 없이 `-- links:` 머리 줄만 쓰던 문서는 머리 줄 꼴을 지켜 한 줄씩(`-- links: a.md`)으로 다시 쓰고, 앞맺음은 있는데 `links:` 가
/// 없으면 닫는 `---` 앞에 새 블록을, 앞맺음이 없으면 맨 앞에 `---`·블록·`---` 를 만든다. 줄 끝은 문서의 것(CRLF/LF)을 따른다.
/// 연결 줄 사이에 끼어 있던 다른 줄(주석 등)은 연결 뒤에 그대로 남는다. 연결 줄 뒤에 붙은 주석은 사라진다.
pub fn add_link(text: &str, target: &str) -> Option<LinkEdit> {
    let target = target.trim();
    if target.is_empty() || front_links(text).iter().any(|(_, t)| t == target) {
        return None;
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    // 줄마다 (시작, 끝) — 끝은 `\n`·`\r` 앞. `lines_of` 와 같은 줄 나눔
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut start = 0usize;
    for piece in text.split('\n') {
        let end = start + piece.strip_suffix('\r').map_or(piece.len(), str::len);
        spans.push((start, end));
        start += piece.len() + 1;
    }
    let lines = lines_of(text);
    let (lo, hi, need_dash, close) = match front_close(&lines) {
        Some(close) => (1, close, false, Some(close)),
        None => {
            let mut end = 0;
            while end < lines.len() && (lines[end].trim().is_empty() || lines[end].trim_start().starts_with("--")) {
                end += 1;
            }
            (0, end, true, None)
        }
    };
    // 연결 항목: (키 줄, 마지막 줄) — 블록 목록이면 마지막 `- 항목` 줄까지
    let mut entries: Vec<(usize, usize)> = Vec::new();
    let mut i = lo;
    while i < hi {
        let raw = lines[i].trim_start();
        let (probe, dashed) = match raw.strip_prefix("--") {
            Some(r) => (r.trim_start(), true),
            None => (lines[i], false),
        };
        let key = if need_dash && !dashed { None } else { top_key(probe) };
        let Some((key, colon)) = key else {
            i += 1;
            continue;
        };
        if !matches!(key.to_ascii_lowercase().as_str(), "links" | "link") {
            i += 1;
            continue;
        }
        let rest = probe[colon + 1..].trim();
        let mut last = i;
        if (rest.is_empty() || rest.starts_with('#')) && !need_dash {
            for j in i + 1..hi {
                let t = lines[j].trim();
                if t.strip_prefix('-').is_some_and(|r| r.is_empty() || r.starts_with([' ', '\t'])) {
                    last = j;
                } else if !t.is_empty() && !t.starts_with('#') {
                    break;
                }
            }
        }
        entries.push((i, last));
        i = last + 1;
    }
    // 모든 연결: 있던 것은 적힌 차례 그대로(같은 것이 두 번 적혀 있었으면 처음 것만), 새 것은 맨 뒤
    let mut items: Vec<String> = Vec::new();
    for (_, t) in front_links(text) {
        if !items.contains(&t) {
            items.push(t);
        }
    }
    items.push(target.to_string());
    let header_form = need_dash && !entries.is_empty();
    let new_lines: Vec<String> = if header_form {
        items.iter().map(|it| format!("-- links: {}", format_item(it))).collect()
    } else {
        std::iter::once("links:".to_string()).chain(items.iter().map(|it| format!("  - {}", format_item(it)))).collect()
    };
    if let (Some(&(first, _)), Some(&(_, last))) = (entries.first(), entries.last()) {
        // 연결 줄들의 자리를 새 줄들로 바꾼다 — 그 사이에 끼어 있던 연결 아닌 줄은 뒤에 남긴다
        let in_entry = |l: usize| entries.iter().any(|&(s, e)| l >= s && l <= e);
        let mut out = new_lines;
        out.extend((first..=last).filter(|&l| !in_entry(l)).map(|l| lines[l].to_string()));
        return Some(LinkEdit { range: spans[first].0..spans[last].1, text: out.join(eol) });
    }
    match close {
        // 앞맺음은 있는데 `links:` 가 없다 → 닫는 줄 앞에 새 블록
        Some(c) => Some(LinkEdit { range: spans[c].0..spans[c].0, text: format!("{}{eol}", new_lines.join(eol)) }),
        // 앞맺음이 없다 → 맨 앞에 만든다
        None => Some(LinkEdit { range: 0..0, text: format!("---{eol}{}{eol}---{eol}", new_lines.join(eol)) }),
    }
}

/// 끌어 옮길 수 있는 연결 줄의 꼴(목차 「연결된 문서」 끌어 놓기 — 같은 꼴끼리만 옮긴다).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinkLine {
    /// 블록 목록 항목 줄(`  - a.md`).
    Item,
    /// 값이 하나인 키 줄(`links: a.md`·`-- links: a.md`).
    Key,
}

/// 연결 줄 하나의 꼴 — 그 줄에 연결이 **하나뿐**일 때만(흐름형 `[a, b]`·쉼표 글 `a, b` 처럼 여럿이면 줄을 옮겨도 뜻이 통하지 않는다).
fn link_line_form(line: &str) -> Option<LinkLine> {
    let t = line.trim();
    if let Some(item) = t.strip_prefix('-').filter(|r| r.starts_with([' ', '\t'])) {
        return (split_items(item).len() == 1).then_some(LinkLine::Item);
    }
    let probe = match line.trim_start().strip_prefix("--") {
        Some(r) => r.trim_start(),
        None => line,
    };
    let (_, colon) = top_key(probe)?;
    (split_items(&probe[colon + 1..]).len() == 1).then_some(LinkLine::Key)
}

/// 끌어 옮길 수 있는 연결 줄들: (원문 줄 0부터, 꼴), 줄 차례. [`front_links`] 가 읽은 줄 가운데 연결이 하나뿐인 줄만.
/// 원문은 연결이 든 머리 쪽 줄까지만 나눈다(큰 문서에서 본문 전체를 줄로 펴지 않게 — 다만 [`front_links`] 자체는 편다).
pub fn movable_link_lines(text: &str) -> Vec<(usize, LinkLine)> {
    let links = front_links(text);
    let Some(max) = links.iter().map(|(l, _)| *l).max() else { return Vec::new() };
    let lines: Vec<&str> = text.split('\n').take(max + 1).map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let mut out: Vec<(usize, LinkLine)> = Vec::new();
    for (l, _) in &links {
        if out.last().is_some_and(|(p, _)| p == l) || links.iter().filter(|(x, _)| x == l).count() > 1 {
            continue;
        }
        if let Some(form) = lines.get(*l).and_then(|s| link_line_form(s)) {
            out.push((*l, form));
        }
    }
    out
}

/// 연결 줄 `from` 을 연결 줄 `to` 의 앞(`after` 면 뒤)으로 옮기는 편집 한 번과 옮긴 줄의 새 줄 번호(0부터).
///
/// 둘 다 [`movable_link_lines`] 에 든 줄이고 **꼴이 같아야** 한다(블록 항목은 블록 항목끼리, 키 줄은 키 줄끼리 — 섞으면 YAML 이
/// 깨진다). 바뀌는 것이 없으면(제자리) `None`. 편집 범위는 두 줄 사이만이고, 그 사이 다른 줄(주석·다른 키)은 그대로 남는다.
/// 줄 끝은 문서의 것(CRLF/LF)을 따른다.
pub fn move_link_line(text: &str, from: usize, to: usize, after: bool) -> Option<(LinkEdit, usize)> {
    if from == to {
        return None;
    }
    let movable = movable_link_lines(text);
    let form = |l: usize| movable.iter().find(|(x, _)| *x == l).map(|(_, f)| *f);
    let f = form(from)?;
    if form(to)? != f {
        return None;
    }
    // 옮긴 뒤 「from」이 들어갈 자리(from 을 뺀 줄 차례에서)
    let insert = if to > from { if after { to } else { to - 1 } } else if after { to + 1 } else { to };
    if insert == from {
        return None;
    }
    let (lo, hi) = (from.min(to), from.max(to));
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut start = 0usize;
    for piece in text.split('\n').take(hi + 1) {
        let end = start + piece.strip_suffix('\r').map_or(piece.len(), str::len);
        spans.push((start, end));
        start += piece.len() + 1;
    }
    let mut part: Vec<&str> = (lo..=hi).map(|l| &text[spans[l].0..spans[l].1]).collect();
    let moved = part.remove(from - lo);
    part.insert(insert - lo, moved);
    Some((LinkEdit { range: spans[lo].0..spans[hi].1, text: part.join(eol) }, insert))
}

/// 속성에 넣을 값(MCP `set_front_matter`).
#[derive(Clone, Debug, PartialEq)]
pub enum PropValue {
    /// 글·수·참거짓을 YAML 값 한 줄로(필요하면 따옴표를 친다).
    Scalar(String),
    /// 블록 목록(한 줄에 하나).
    List(Vec<String>),
}

/// YAML 값 한 줄: 맨 값으로 쓰면 뜻이 달라지는 글(빈 글·앞뒤 공백·`: `·` #`·특수 글자로 시작·참거짓·null·수 모양)은 큰따옴표로 감싼다.
fn yaml_scalar(v: &str) -> String {
    let plain_ok = !v.is_empty()
        && v.trim() == v
        && !v.contains(": ")
        && !v.contains(" #")
        && !v.ends_with(':')
        && !v.contains(['\n', '\r', '"'])
        && !v.starts_with(['-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'', '%', '@', '`'])
        && !matches!(v.to_ascii_lowercase().as_str(), "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "~");
    if plain_ok { v.to_string() } else { format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "")) }
}

/// 맨 수·참거짓은 따옴표 없이 쓴다(부르는 쪽이 수·참거짓으로 준 값).
fn yaml_literal(v: &str) -> bool {
    NUMBER.is_match(v) || matches!(v, "true" | "false")
}

/// 앞맺음 속성 `key` 를 `value` 로 바꾸거나(없으면 닫는 줄 앞에 더한다) `None` 이면 지우는 편집. 바뀌는 것이 없으면 `None`.
/// 앞맺음이 없으면 맨 앞에 만든다(지우기는 `None`). 키 줄과 그 아래 이어진 줄(들여쓴 줄·`- 항목`)을 통째로 바꾼다. 다른 속성·주석은
/// 그대로다. 줄 끝은 문서의 것을 따른다. `literal` = 값이 수·참거짓이라 따옴표 없이 쓴다.
pub fn set_property(text: &str, key: &str, value: Option<&PropValue>, literal: bool) -> Option<LinkEdit> {
    let key = key.trim();
    if key.is_empty() || key.contains(['\n', ':']) {
        return None;
    }
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut start = 0usize;
    for piece in text.split('\n') {
        let end = start + piece.strip_suffix('\r').map_or(piece.len(), str::len);
        spans.push((start, end));
        start += piece.len() + 1;
    }
    let lines = lines_of(text);
    let new_lines: Option<Vec<String>> = value.map(|v| match v {
        PropValue::Scalar(sv) => vec![format!("{key}: {}", if literal && yaml_literal(sv) { sv.clone() } else { yaml_scalar(sv) })],
        PropValue::List(items) if items.is_empty() => vec![format!("{key}: []")],
        PropValue::List(items) => std::iter::once(format!("{key}:")).chain(items.iter().map(|it| format!("  - {}", yaml_scalar(it)))).collect(),
    });
    let Some(close) = front_close(&lines) else {
        // 앞맺음이 없다: 지울 것은 없고, 넣을 때는 맨 앞에 만든다
        let new = new_lines?;
        return Some(LinkEdit { range: 0..0, text: format!("---{eol}{}{eol}---{eol}{eol}", new.join(eol)) });
    };
    // 그 키의 줄 범위(키 줄 ~ 이어진 줄)
    let found = (1..close).find(|&i| top_key(lines[i]).is_some_and(|(k, _)| k.eq_ignore_ascii_case(key))).map(|i| {
        let mut last = i;
        for j in i + 1..close {
            let l = lines[j];
            if l.trim().is_empty() || l.starts_with([' ', '\t']) || l.trim_start().starts_with('-') && top_key(l).is_none() {
                if !l.trim().is_empty() {
                    last = j;
                }
            } else {
                break;
            }
        }
        (i, last)
    });
    match (found, new_lines) {
        (Some((a, b)), Some(new)) => {
            let old = text[spans[a].0..spans[b].1].to_string();
            let new = new.join(eol);
            (old != new).then(|| LinkEdit { range: spans[a].0..spans[b].1, text: new })
        }
        // 지우기: 줄 끝까지(다음 줄 시작 앞)
        (Some((a, b)), None) => Some(LinkEdit { range: spans[a].0..spans[b + 1].0, text: String::new() }),
        (None, Some(new)) => Some(LinkEdit { range: spans[close].0..spans[close].0, text: format!("{}{eol}", new.join(eol)) }),
        (None, None) => None,
    }
}

/// `[a, "b, c"]`·`a, b` → 항목들(바깥 `[]` 벗김, 따옴표 밖 쉼표로 나눔, 따옴표 벗김).
fn split_items(s: &str) -> Vec<String> {
    let s = s.trim();
    let s = s.strip_prefix('[').map(|r| r.strip_suffix(']').unwrap_or(r)).unwrap_or(s);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') if cur.trim().is_empty() => {
                cur.clear();
                quote = Some(c);
            }
            (None, ',') => out.push(std::mem::take(&mut cur)),
            (None, c) => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// 들여쓰지 않은 `키:` 줄이면 (키, 콜론 바이트 자리).
fn top_key(line: &str) -> Option<(String, usize)> {
    let first = line.chars().next()?;
    if matches!(first, ' ' | '\t' | '#' | '-') {
        return None;
    }
    if first == '"' || first == '\'' {
        let end = line[1..].find(first)? + 1;
        let after = end + 1 + line[end + 1..].len() - line[end + 1..].trim_start_matches(' ').len();
        return line[after..].starts_with(':').then(|| (line[1..end].to_string(), after));
    }
    let b = line.as_bytes();
    for i in 0..b.len() {
        if b[i] == b':' && (i + 1 == b.len() || b[i + 1] == b' ' || b[i + 1] == b'\t') {
            let key = line[..i].trim_end();
            return (!key.is_empty()).then(|| (key.to_string(), i));
        }
    }
    None
}

static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[-+]?(\d+(\.\d*)?|\.\d+)([eE][-+]?\d+)?$").expect("수"));
static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}$").expect("날짜"));
static DATETIME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2})?$").expect("시각"));

/// 키 줄 콜론 뒤 원문 값(줄 끝 주석 `#`은 맨 값일 때만 뗀다).
fn raw_value(line: &str, colon: usize) -> &str {
    let v = line[colon + 1..].trim();
    if v.starts_with('"') || v.starts_with('\'') {
        return v;
    }
    match v.find(" #") {
        Some(i) => v[..i].trim_end(),
        None if v.starts_with('#') => "",
        None => v,
    }
}

fn unquote(v: &str) -> Option<String> {
    let q = v.chars().next()?;
    if (q == '"' || q == '\'') && v.len() >= 2 && v.ends_with(q) {
        let inner = &v[1..v.len() - 1];
        return Some(if q == '\'' { inner.replace("''", "'") } else { inner.replace("\\\"", "\"").replace("\\\\", "\\") });
    }
    None
}

fn scalar_kind(raw: &str) -> PropKind {
    if raw.starts_with('|') || raw.starts_with('>') {
        return PropKind::Complex;
    }
    if raw.starts_with('"') || raw.starts_with('\'') {
        return PropKind::Text;
    }
    if raw.eq_ignore_ascii_case("true") || raw.eq_ignore_ascii_case("false") {
        PropKind::Check
    } else if NUMBER.is_match(raw) {
        PropKind::Number
    } else if DATE.is_match(raw) {
        PropKind::Date
    } else if DATETIME.is_match(raw) {
        PropKind::DateTime
    } else {
        PropKind::Text
    }
}

fn split_list(text: &str, spaces: bool) -> Vec<String> {
    text.split(|c: char| c == ',' || (spaces && (c == ' ' || c == '\t'))).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

fn scalar_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::Null => None,
        Value::Tagged(t) => scalar_text(&t.value),
        _ => None,
    }
}

/// 문서 제목(탭에 보일 이름): 앞맺음의 `title:`(키 앞 `-- ` 도 받는다), 앞맺음이 없으면 파일 맨 앞 머리 줄의 `-- title:`.
/// 값의 따옴표는 뗀다. 없거나 비었으면 `None`. `head` 는 문서 앞부분만 줘도 된다(제목은 맨 앞에 있다) — 닫는 `---` 가 `head`
/// 밖이어도 그 앞의 `title:` 은 읽는다.
pub fn doc_title(head: &str) -> Option<String> {
    let value = |line: &str| -> Option<String> {
        let line = line.strip_prefix("--").map_or(line, str::trim_start);
        let (key, rest) = line.split_once(':')?;
        if !key.trim_end().eq_ignore_ascii_case("title") || key.starts_with([' ', '\t']) {
            return None;
        }
        let v = rest.trim();
        // 줄 끝 주석(` #…`)은 값이 아니다 — 따옴표 안의 `#` 는 값이다
        let v = if v.starts_with(['"', '\'']) { v } else { v.split(" #").next().unwrap_or(v).trim_end() };
        let v = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')).or_else(|| v.strip_prefix('\'').and_then(|x| x.strip_suffix('\''))).unwrap_or(v).trim();
        (!v.is_empty()).then(|| v.to_string())
    };
    let mut lines = head.lines().map(|l| l.trim_end_matches('\r'));
    let first = lines.next()?;
    if first.trim_end() == "---" {
        // 앞맺음: 닫는 줄까지의 맨 위 단계 키
        return lines.take_while(|l| !matches!(l.trim_end(), "---" | "...")).find_map(value);
    }
    // 머리 줄: 빈 줄이거나 `--` 로 시작하는 줄이 이어지는 동안
    std::iter::once(first).chain(lines).take_while(|l| l.trim().is_empty() || l.trim_start().starts_with("--")).filter(|l| l.trim_start().starts_with("--")).find_map(|l| value(l.trim_start()))
}

/// 원문에서 속성을 읽는다.
pub fn read_properties(text: &str) -> Properties {
    let lines = lines_of(text);
    let Some(close) = front_close(&lines) else { return Properties::default() };
    let mut out = Properties { present: true, close_line: close, ..Default::default() };
    let yaml = lines[1..close].join("\n");
    if yaml.trim().is_empty() {
        return out;
    }
    let root: Value = match serde_yaml_ng::from_str(&yaml) {
        Ok(v) => v,
        Err(e) => {
            out.error = Some(e.to_string());
            return out;
        }
    };
    let map = match root {
        Value::Null => return out,
        Value::Mapping(m) => m,
        _ => {
            out.error = Some("not-map".into());
            return out;
        }
    };
    for (k, node) in map {
        let Some(key) = scalar_text(&k) else { continue };
        let found = (1..close).find(|&i| top_key(lines[i]).is_some_and(|(kk, _)| kk == key));
        let raw = found.and_then(|i| top_key(lines[i]).map(|(_, c)| raw_value(lines[i], c).to_string())).unwrap_or_default();
        let spaced = SPACE_SPLIT.iter().any(|s| s.eq_ignore_ascii_case(&key));
        let list_key = spaced || COMMA_SPLIT.iter().any(|s| s.eq_ignore_ascii_case(&key));
        let mut p = Property { key, kind: PropKind::Text, text: String::new(), items: vec![], flow: false, line: found };
        match &node {
            Value::Null => {
                if list_key {
                    p.kind = PropKind::List;
                    p.flow = true;
                }
            }
            Value::Sequence(seq) => {
                p.kind = PropKind::List;
                p.flow = raw.starts_with('[');
                for item in seq {
                    match item {
                        Value::Null => {}
                        Value::Sequence(_) | Value::Mapping(_) => {
                            p.kind = PropKind::Complex;
                            p.items.clear();
                            p.flow = false;
                            break;
                        }
                        other => p.items.extend(scalar_text(other)),
                    }
                }
            }
            Value::Mapping(_) => p.kind = PropKind::Complex,
            scalar => {
                if list_key {
                    p.kind = PropKind::List;
                    p.flow = true;
                    p.items = split_list(&scalar_text(scalar).unwrap_or_default(), spaced);
                } else {
                    p.kind = scalar_kind(&raw);
                    if p.kind != PropKind::Complex {
                        p.text = unquote(&raw).unwrap_or_else(|| scalar_text(scalar).filter(|_| raw.is_empty()).unwrap_or(raw.clone()));
                    }
                }
            }
        }
        if p.line.is_none() {
            p.kind = PropKind::Complex;
            p.text.clear();
            p.items.clear();
        }
        out.items.push(p);
    }
    out
}

#[cfg(test)]
mod set_property_tests {
    use super::*;

    fn apply(text: &str, key: &str, value: Option<PropValue>, literal: bool) -> Option<String> {
        set_property(text, key, value.as_ref(), literal).map(|e| format!("{}{}{}", &text[..e.range.start], e.text, &text[e.range.end..]))
    }

    #[test]
    fn sets_adds_removes_and_creates() {
        let doc = "---\ntitle: 옛 제목\ntags:\n  - a\n  - b\n# 주석\ndraft: true\n---\n\n본문\n";
        assert_eq!(apply(doc, "title", Some(PropValue::Scalar("새: 제목".into())), false).unwrap(), doc.replace("title: 옛 제목", "title: \"새: 제목\""));
        assert_eq!(apply(doc, "TAGS", Some(PropValue::List(vec!["x".into(), "y z".into()])), false).unwrap(), doc.replace("tags:\n  - a\n  - b", "TAGS:\n  - x\n  - y z"));
        assert_eq!(apply(doc, "draft", Some(PropValue::Scalar("false".into())), true).unwrap(), doc.replace("draft: true", "draft: false"));
        assert_eq!(apply(doc, "draft", Some(PropValue::Scalar("false".into())), false).unwrap(), doc.replace("draft: true", "draft: \"false\""), "글로 준 false 는 따옴표");
        assert_eq!(apply(doc, "author", Some(PropValue::Scalar("홍길동".into())), false).unwrap(), doc.replace("draft: true\n", "draft: true\nauthor: 홍길동\n"));
        assert_eq!(apply(doc, "tags", None, false).unwrap(), doc.replace("tags:\n  - a\n  - b\n", ""));
        assert_eq!(apply(doc, "title", Some(PropValue::Scalar("옛 제목".into())), false), None, "같은 값이면 편집 없음");
        assert_eq!(apply(doc, "없는키", None, false), None);
        assert_eq!(apply("본문\n", "title", Some(PropValue::Scalar("t".into())), false).unwrap(), "---\ntitle: t\n---\n\n본문\n");
        assert_eq!(apply("본문\n", "title", None, false), None);
        // 바꾼 글은 다시 읽힌다
        let out = apply(doc, "count", Some(PropValue::Scalar("3".into())), true).unwrap();
        assert!(read_properties(&out).error.is_none() && out.contains("count: 3\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(text: &str) -> Vec<(usize, String)> {
        front_links(text)
    }

    /// 앞맺음 `links:`: 흐름형·쉼표 글·블록 목록, 따옴표, 대소문자 무시 키·`link:`, 중복 제거, 앞맺음 밖은 무시.
    #[test]
    fn front_links_forms() {
        let s = |v: &[(usize, &str)]| v.iter().map(|(l, t)| (*l, t.to_string())).collect::<Vec<_>>();
        assert_eq!(targets("---
links: [abc.md, bcd.md]
---
본문"), s(&[(1, "abc.md"), (1, "bcd.md")]));
        assert_eq!(targets("---
title: t
LINK: abc.md, bcd.md#제목
---
"), s(&[(2, "abc.md"), (2, "bcd.md#제목")]));
        assert_eq!(targets("---
link: abc
---
"), s(&[(1, "abc")]), "확장자 없는 이름도 그대로(위키링크 규칙이 풀어 준다)");
        assert_eq!(targets("---
links:
  - a.md
  # 주석

  - \"b, c.md\"
- d.md
tags: x
---
"), s(&[(2, "a.md"), (5, "b, c.md"), (6, "d.md")]));
        assert_eq!(targets("---
links: ['x y.md', \"z.md\"]
---
"), s(&[(1, "x y.md"), (1, "z.md")]));
        assert_eq!(targets("---
links: a.md, a.md
---
"), s(&[(1, "a.md")]), "같은 대상은 한 번");
        assert!(targets("---
links:
---
").is_empty(), "빈 값");
        assert!(targets("---
title: t
---
links: a.md
").is_empty(), "앞맺음 밖은 연결이 아니다");
        assert!(targets("links: a.md
").is_empty(), "앞맺음도 `--` 머리 줄도 아니다");
        assert!(targets("---
links: a.md
").is_empty(), "닫지 않은 앞맺음은 앞맺음이 아니다");
        assert!(targets("---
  links: a.md
---
").is_empty(), "들여쓴 키는 아니다");
    }

    fn applied(text: &str, target: &str) -> Option<String> {
        let e = add_link(text, target)?;
        let mut out = text.to_string();
        out.replace_range(e.range, &e.text);
        Some(out)
    }

    /// 연결 더하기: 한 줄에 하나씩, 있던 순서 그대로 + 새 것은 맨 뒤 — 있던 꼴(흐름형·쉼표 글·블록 목록·`-- links:`)은 모아서 합친다.
    /// 결과는 다시 읽힌다.
    #[test]
    fn add_link_rewrites_one_per_line_and_appends() {
        // 앞맺음 없음 → 맨 앞에 만든다(CRLF 문서는 CRLF)
        assert_eq!(applied("# 제목\n", "a.md").unwrap(), "---\nlinks:\n  - a.md\n---\n# 제목\n");
        assert_eq!(applied("# 제목\r\n", "a.md").unwrap(), "---\r\nlinks:\r\n  - a.md\r\n---\r\n# 제목\r\n");
        assert_eq!(applied("", "a.md").unwrap(), "---\nlinks:\n  - a.md\n---\n");
        // 앞맺음은 있고 links 가 없다 → 닫는 줄 앞
        assert_eq!(applied("---\ntitle: t\n---\n본문\n", "a.md").unwrap(), "---\ntitle: t\nlinks:\n  - a.md\n---\n본문\n");
        // 흐름형·빈 흐름형·쉼표 글 → 블록 목록으로, 있던 차례 + 새 것은 맨 뒤
        assert_eq!(applied("---\nlinks: [a.md]\n---\n", "b.md").unwrap(), "---\nlinks:\n  - a.md\n  - b.md\n---\n");
        assert_eq!(applied("---\nlinks: [c.md, a.md]\n---\n", "b.md").unwrap(), "---\nlinks:\n  - c.md\n  - a.md\n  - b.md\n---\n");
        assert_eq!(applied("---\nlinks: []\n---\n", "b.md").unwrap(), "---\nlinks:\n  - b.md\n---\n");
        assert_eq!(applied("---\nlinks: a.md, c.md\n---\n", "b.md").unwrap(), "---\nlinks:\n  - a.md\n  - c.md\n  - b.md\n---\n");
        // 블록 목록: 뒤따르는 다른 키는 그대로, 있던 줄의 차례도 그대로(끌어 바꾼 순서가 풀리지 않는다)
        assert_eq!(
            applied("---\nlinks:\n  - b.md\n  - a.md\ntags: x\n---\n", "c.md").unwrap(),
            "---\nlinks:\n  - b.md\n  - a.md\n  - c.md\ntags: x\n---\n"
        );
        assert_eq!(applied("---\nlinks:\ntags: x\n---\n", "c.md").unwrap(), "---\nlinks:\n  - c.md\ntags: x\n---\n");
        // 연결 줄 사이에 낀 다른 줄은 연결 뒤에 남는다
        assert_eq!(applied("---\nlink: a.md\ntags: x\nlinks: [b.md]\n---\n", "c.md").unwrap(), "---\nlinks:\n  - a.md\n  - b.md\n  - c.md\ntags: x\n---\n");
        // 경로·앵커가 붙어도 적은 그대로 맨 뒤에
        assert_eq!(
            applied("---\nlinks: [../z.md]\n---\n", "sub/Y.md#절").unwrap(),
            "---\nlinks:\n  - ../z.md\n  - sub/Y.md#절\n---\n"
        );
        assert_eq!(applied("---\nlinks: [B.md]\n---\n", "a.md").unwrap(), "---\nlinks:\n  - B.md\n  - a.md\n---\n");
        // `-- links:` 머리 줄은 머리 줄 꼴로 한 줄씩
        assert_eq!(applied("-- links: [a.md]\n\n# 제목\n", "b.md").unwrap(), "-- links: a.md\n-- links: b.md\n\n# 제목\n");
        assert_eq!(applied("-- links: a.md, c.md\n# 제목\n", "b.md").unwrap(), "-- links: a.md\n-- links: c.md\n-- links: b.md\n# 제목\n");
        assert_eq!(applied("---\n-- links: [a.md]\n---\n", "b.md").unwrap(), "---\nlinks:\n  - a.md\n  - b.md\n---\n", "앞맺음 안은 블록 목록");
        // 이미 있으면 없음, 이름에 쉼표는 따옴표로 감싸 다시 읽힌다
        assert!(add_link("---\nlinks: [a.md]\n---\n", "a.md").is_none());
        assert!(add_link("-- links: a.md\n", " a.md ").is_none());
        let t = applied("---\nlinks: [a.md]\n---\n", "x, y.md").unwrap();
        assert_eq!(t, "---\nlinks:\n  - a.md\n  - \"x, y.md\"\n---\n");
        assert_eq!(front_links(&t).iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>(), ["a.md", "x, y.md"]);
        // 여러 번 더하면 더한 차례대로 읽힌다
        let mut t = "# 제목\n".to_string();
        for n in ["a.md", "../b.md", "하위/c d.md", "B2.md"] {
            t = applied(&t, n).unwrap();
        }
        assert_eq!(front_links(&t).iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>(), ["a.md", "../b.md", "하위/c d.md", "B2.md"], "{t}");
    }

    /// 문서 제목: 앞맺음 `title:`·머리 줄 `-- title:`, 따옴표·주석·대소문자, 없으면 없음.
    #[test]
    fn doc_title_from_front_matter_or_header_line() {
        assert_eq!(doc_title("---\ntitle: 설계 메모\ntags: [a]\n---\n# 본문\n").as_deref(), Some("설계 메모"));
        assert_eq!(doc_title("---\ntags: [a]\nTitle: \"따옴표: 든 제목\"  \n---\n").as_deref(), Some("따옴표: 든 제목"));
        assert_eq!(doc_title("---\n-- title: '머리표 키'\n---\n").as_deref(), Some("머리표 키"));
        assert_eq!(doc_title("---\ntitle: 제목 # 주석\n---\n").as_deref(), Some("제목"));
        // 앞맺음 없이 머리 줄
        assert_eq!(doc_title("-- title: 마크다운 샘플 문서 카탈로그\n-- links: a.md\n\n# 본문\n").as_deref(), Some("마크다운 샘플 문서 카탈로그"));
        assert_eq!(doc_title("-- links: a.md\r\n-- title: 둘째 줄\r\n# 본문\r\n").as_deref(), Some("둘째 줄"));
        // 없음: 본문의 title, 들여 쓴 키, 빈 값, 닫힌 뒤의 title
        assert_eq!(doc_title("# 본문\n-- title: 본문 뒤\n"), None);
        assert_eq!(doc_title("---\nmeta:\n  title: 안쪽\n---\n"), None);
        assert_eq!(doc_title("---\ntitle:\n---\n"), None);
        assert_eq!(doc_title("---\ntags: [a]\n---\ntitle: 본문\n"), None);
        assert_eq!(doc_title(""), None);
        // 앞부분만 줘도(닫는 줄이 밖) 읽는다
        assert_eq!(doc_title("---\ntitle: 앞부분\ntags: [").as_deref(), Some("앞부분"));
    }

    fn moved(text: &str, from: usize, to: usize, after: bool) -> Option<(String, usize)> {
        let (e, at) = move_link_line(text, from, to, after)?;
        let mut out = text.to_string();
        out.replace_range(e.range, &e.text);
        Some((out, at))
    }

    /// 끌 수 있는 연결 줄: 연결이 하나뿐인 블록 항목 줄·키 줄. 흐름형·쉼표 글로 여럿 적은 줄은 빠진다.
    #[test]
    fn movable_link_lines_are_single_link_lines() {
        use LinkLine::*;
        assert_eq!(movable_link_lines("---\nlinks:\n  - c.md\n  - b.md\n  - a.md\n---\n# 제목\n"), [(2, Item), (3, Item), (4, Item)]);
        assert_eq!(movable_link_lines("---\nlinks: [a.md, b.md]\n---\n"), []);
        assert_eq!(movable_link_lines("---\nlinks: a.md, b.md\n---\n"), []);
        assert_eq!(movable_link_lines("---\nlinks: [a.md]\nlink: b.md\n---\n"), [(1, Key), (2, Key)]);
        assert_eq!(movable_link_lines("-- links: a.md\n-- links: b.md, c.md\n-- link: d.md\n\n# 제목\n"), [(0, Key), (2, Key)]);
        // 블록 안 항목이 흐름형이면 그 줄만 빠진다, 같은 줄에 같은 대상 둘(읽기는 하나)도 여럿으로 본다
        assert_eq!(movable_link_lines("---\nlinks:\n  - [x.md, y.md]\n  - z.md\n---\n"), [(3, Item)]);
        assert_eq!(movable_link_lines("---\nlinks: a.md, a.md\n---\n"), []);
        assert_eq!(movable_link_lines("# 제목\n"), []);
    }

    /// 연결 줄 옮기기: 앞/뒤, 위로/아래로, 제자리는 없음, 꼴이 다르거나 끌 수 없는 줄은 없음, 사이 줄은 그대로, CRLF 보존, 결과는 다시 읽힌다.
    #[test]
    fn move_link_line_reorders_lines() {
        let doc = "---\nlinks:\n  - c.md\n  - b.md\n  - a.md\n---\n# 제목\n";
        // a(4) 를 c(2) 앞으로
        assert_eq!(moved(doc, 4, 2, false).unwrap(), ("---\nlinks:\n  - a.md\n  - c.md\n  - b.md\n---\n# 제목\n".into(), 2));
        // c(2) 를 a(4) 뒤로 / a(4) 앞으로
        assert_eq!(moved(doc, 2, 4, true).unwrap(), ("---\nlinks:\n  - b.md\n  - a.md\n  - c.md\n---\n# 제목\n".into(), 4));
        assert_eq!(moved(doc, 2, 4, false).unwrap(), ("---\nlinks:\n  - b.md\n  - c.md\n  - a.md\n---\n# 제목\n".into(), 3));
        // 제자리: 자기 자신, 바로 다음 줄 앞, 바로 앞 줄 뒤
        assert!(move_link_line(doc, 3, 3, false).is_none());
        assert!(move_link_line(doc, 2, 3, false).is_none());
        assert!(move_link_line(doc, 3, 2, true).is_none());
        // 편집 범위는 두 줄 사이만
        let (e, _) = move_link_line(doc, 3, 4, true).unwrap();
        assert_eq!(&doc[e.range.clone()], "  - b.md\n  - a.md");
        assert_eq!(e.text, "  - a.md\n  - b.md");
        // 사이에 낀 주석·다른 블록 항목은 그대로(두 `links:` 블록 사이도 항목끼리는 옮긴다)
        let two = "---\nlinks:\n  - a.md\n# 주석\ntags: x\nlink:\n  - b.md\n---\n";
        assert_eq!(moved(two, 2, 6, true).unwrap().0, "---\nlinks:\n# 주석\ntags: x\nlink:\n  - b.md\n  - a.md\n---\n");
        assert_eq!(front_links(&moved(two, 6, 2, false).unwrap().0).iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(), ["b.md", "a.md"]);
        // 꼴이 다르면(키 줄 ↔ 블록 항목) 없음, 흐름형 줄(연결 둘)은 끌 수도 놓을 수도 없다
        let mixed = "---\nlink: k.md\nlinks:\n  - a.md\n  - b.md\n---\n";
        assert!(move_link_line(mixed, 3, 1, false).is_none());
        assert!(move_link_line(mixed, 1, 4, true).is_none());
        let flow = "---\nlinks: [x.md, y.md]\nlink: z.md\n---\n";
        assert!(move_link_line(flow, 2, 1, false).is_none());
        assert!(move_link_line(flow, 1, 2, true).is_none());
        // 연결 줄이 아닌 줄(제목·앞맺음 밖)로는 없음
        assert!(move_link_line(doc, 2, 6, false).is_none());
        // 머리 줄 꼴(`-- links:`), CRLF 는 CRLF
        let head = "-- links: a.md\r\n-- links: b.md\r\n\r\n# 제목\r\n";
        assert_eq!(moved(head, 1, 0, false).unwrap().0, "-- links: b.md\r\n-- links: a.md\r\n\r\n# 제목\r\n");
    }

    /// `-- links: …` 꼴: 앞맺음 안(키 앞 `--`)과 앞맺음 없는 파일의 머리 줄 둘 다.
    #[test]
    fn front_links_with_dashes() {
        let s = |v: &[(usize, &str)]| v.iter().map(|(l, t)| (*l, t.to_string())).collect::<Vec<_>>();
        // 머리 줄(앞맺음 없음)
        assert_eq!(targets("-- links: [01-readme-oss-project.md]

# 제목
"), s(&[(0, "01-readme-oss-project.md")]));
        assert_eq!(targets("
-- LINK: abc.md, bcd.md
-- link: c.md
본문
-- links: 늦음.md
"), s(&[(1, "abc.md"), (1, "bcd.md"), (2, "c.md")]), "본문이 나오면 끝");
        assert!(targets("# 제목
-- links: a.md
").is_empty(), "본문 가운데는 연결이 아니다");
        assert!(targets("-- 그냥 주석
# 제목
").is_empty());
        // 앞맺음 안에서도 `--` 가 붙어도 된다
        assert_eq!(targets("---
-- links: [a.md]
title: t
---
"), s(&[(1, "a.md")]));
        // 앞맺음이 있으면 그 밖의 `--` 줄은 보지 않는다
        assert!(targets("---
title: t
---
-- links: a.md
").is_empty());
    }

    /// 원본 사례 뭉치 `test/specs/properties.json`의 `read` 사례(옮겨 적음).
    #[test]
    fn spec_cases() {
        let spec: serde_json::Value = serde_json::from_str(include_str!("../tests/properties.json")).expect("사례");
        for c in spec.as_array().unwrap() {
            if c["fn"] != "read" {
                continue;
            }
            let md = c["markdown"].as_str().unwrap();
            let got = read_properties(md);
            let want: Vec<String> = c["expect"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
            let have: Vec<String> = got
                .items
                .iter()
                .map(|p| {
                    let val = if p.kind == PropKind::List { p.items.join(",") } else { p.text.clone() };
                    let mut s = format!("{}|{}|{}", p.key, p.kind.id(), val);
                    if p.flow {
                        s.push_str("|flow");
                    }
                    s
                })
                .collect();
            assert_eq!(have, want, "사례 {}", c["case"]);
            if let Some(front) = c.get("front") {
                assert_eq!(got.present, front.as_bool().unwrap(), "사례 {} front", c["case"]);
            }
            if c.get("error").is_some() {
                assert!(got.error.is_some(), "사례 {} error", c["case"]);
            }
        }
    }
}
