//! 실시간 미리보기 모드(묶음 N, 원본 `LumiMD.LivePreview`·`LiveScan` 의 소스 편집기 안 렌더 몫을 줄여서).
//!
//! 원본은 소스 편집기 안에서 표기(`**`·`#`·링크 주소)를 **감추고** 줄을 덧그렸다. 포크 편집기에는 글자를 감추거나
//! 줄 높이를 바꾸는 층이 없어(감추면 캐럿·선택·줄 배치가 원문과 어긋난다) 여기서는 **흐리게 + 꾸밈**까지만 한다:
//! 캐럿이 있는 줄이 아닌 곳의 표기 글자는 흐리게, 굵게·기울임·취소선·코드·제목·링크 글은 그 모양으로.
//! 글자는 바꾸지 않으므로 편집·실행 취소·캐럿 이동은 그대로다.
//!
//! 이 모듈은 범위만 정한다(툴킷 독립). 색·굵기는 앱이 테마로 칠한다.
//!
//! (2026-11-06) 감출 표기마다 **드러내기 그룹**([`Conceal`])도 낸다(원본 `MdLiveReveal`): 안쪽 꾸밈 표기(`**`·`` ` ``·링크 `[`·`](주소)`)는
//! 그 꾸밈 전체, 줄 머리 표기(`#`·`>`)는 그 줄 전체, 코드 블록 울타리(```` ``` ````)는 블록 전체. 캐럿·선택이 그룹(양 끝 포함)에
//! 닿을 때만 앱(포크 `ConcealReveal::Groups`)이 드러낸다.
//! (3단계) 글머리 목록 표지(`-`·`*`·`+`)와 할 일 상자(`- [ ]`·`- [x]`)는 감추는 대신 그림으로 바꿀 자리([`ConcealKind::Bullet`]·
//! [`ConcealKind::Task`], 그룹 = 줄)로 낸다 — 앱이 깊이별 •◦▪·☐/☑ 칸을 그린다(원본 `BULLET_GLYPHS`·`TASK_*_GLYPH`).
//! (4단계) 인용 표지 `>`(+ 빈칸 하나)는 막대 칸([`ConcealKind::Quote`], 원본 `QUOTE_GAP` + `QUOTE_BAR_WIDTH_96`), 알림 블록
//! (`> [!NOTE]` …, [`crate::callout`] 규칙)은 표지 `[!NOTE]` 를 종류 이름 칸([`ConcealKind::AlertTitle`])으로, 인용·알림 블록 전체는
//! 바탕 자리([`ConcealKind::QuoteArea`] — 여러 줄)로 낸다.

use std::ops::Range;

use markdown::mdast::Node;

use crate::callout::CalloutKind;

/// 범위의 꾸밈 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// 표기 글자(`**`·`#`·`` ` ``·`[`·`](주소)`·`>`) — 흐리게.
    Syntax,
    Strong,
    Emphasis,
    Strike,
    Code,
    /// 제목 글(단계 1~6).
    Heading(u8),
    /// 링크 글.
    Link,
    /// 코드 블록 여는 울타리 뒤 언어 이름(정보 글) — 흐린 꼬리표(6단계, 원본 `mlkFence`).
    FenceInfo,
    /// `==형광==` 안쪽 글(원본 `mlkHighlight` — 노랑 바탕, 2026-11-08).
    Highlight,
    /// `++밑줄++` 안쪽 글(2026-11-10 — 미리보기 확장 문법과 맞춤).
    Underline,
    /// `#태그`(표기째 — 칩 바탕).
    Tag,
    /// `%%주석%%`(표기째 — 흐리게. 미리보기는 숨긴다).
    Comment,
    /// `:::` 상자 여는 줄의 제목 글.
    BoxTitle,
}

/// 감출 표기의 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConcealKind {
    /// 그냥 감춘다(폭 0).
    Hide,
    /// 글머리 목록 표지(`-`·`*`·`+` 한 글자) — 글머리 목록 겹 깊이(1부터).
    Bullet(u8),
    /// 할 일 상자(표지부터 `]` 까지, `- [ ]`) — 체크했는가.
    Task(bool),
    /// 인용 표지 `>`(+ 뒤 빈칸 하나) — 막대 칸, 알림 블록이면 그 종류.
    Quote(Option<CalloutKind>),
    /// 알림 표지 `[!NOTE]`(+ 접기 표지 `+`/`-`) — 종류 이름 칸.
    AlertTitle(CalloutKind),
    /// 인용·알림 블록 전체(여러 줄, 감추지 않음 — 바탕 칠하기 자리, 그룹은 같은 범위).
    QuoteArea(Option<CalloutKind>),
    /// 울타리 코드 블록 전체(여러 줄, 감추지 않음 — 바탕 칠하기 자리, 6단계).
    CodeArea,
    /// 아래첨자 `~글~`(표기째) — 작은 글 칸 자리. 안쪽 글은 원문 범위에서 읽는다([`script_text`]).
    Sub,
    /// 위첨자 `^글^`(표기째).
    Sup,
    /// 이모지 단축 이름 `:smile:`·`:)`(통째) — 이모지 칸 자리. 이모지는 [`emoji_of`].
    Emoji,
    /// 각주 참조 `[^이름]`·정의 머리 `[^이름]:` — 번호(위첨자) 칸 자리(원본 `mlkFootnote`·`mlkFootnoteDef`, 2026-11-08). 이름은 원문
    /// 범위에서 읽는다([`footnote_label`]). 번호가 없는 각주(정의 없는 참조 등)는 앱이 원문 그대로 둔다.
    Footnote,
}

/// 문서 전체 각주 번호(이름 소문자 → 번호): 원본 `MdLiveFootnoteNumbers` 처럼 **줄 훑기**로 센다(파싱하지 않는다 — 각주가 수만 개인
/// 문서에서 구간 파싱([`crate::footnote::Footnotes::build_segmented`])은 정의 모양을 구간마다 붙여 몇 분이 걸렸다). 정의(줄 머리
/// `[^이름]:`, 들여쓰기 3칸까지)가 있는 이름만, 참조가 처음 나온 차례로 1, 2, …. 울타리 코드 블록 안과 `` ` `` 코드 조각 안은 세지 않는다.
pub fn footnote_numbers(text: &str) -> std::collections::HashMap<String, u32> {
    use std::collections::{HashMap, HashSet};
    let mut out = HashMap::new();
    if !text.contains("[^") {
        return out;
    }
    let mut defined: HashSet<String> = HashSet::new();
    let mut refs: Vec<String> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for line in text.lines() {
        let t = line.trim_start_matches(' ');
        let lead = line.len() - t.len();
        // 울타리 코드 블록
        let tick = t.chars().next().filter(|c| *c == '`' || *c == '~');
        if lead < 4 && let Some(c) = tick {
            let n = t.chars().take_while(|x| *x == c).count();
            if n >= 3 {
                match fence {
                    None => fence = Some((c, n)),
                    Some((fc, fnn)) if fc == c && n >= fnn && t[n..].trim().is_empty() => fence = None,
                    _ => {}
                }
                continue;
            }
        }
        if fence.is_some() || !line.contains("[^") {
            continue;
        }
        let mut body = line;
        if lead < 4 && t.starts_with("[^") && let Some(p) = t.find("]:") {
            let label = &t[2..p];
            if !label.is_empty() && !label.contains(char::is_whitespace) {
                defined.insert(label.to_lowercase());
                body = &t[p + 2..];
            }
        }
        // 참조(코드 조각 안 제외)
        let mut in_code = false;
        let b = body.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'`' {
                in_code = !in_code;
            } else if !in_code && b[i] == b'[' && b.get(i + 1) == Some(&b'^') && let Some(e) = body[i + 2..].find(']') {
                let label = &body[i + 2..i + 2 + e];
                if !label.is_empty() && !label.contains(char::is_whitespace) {
                    refs.push(label.to_lowercase());
                }
                i += 2 + e;
            }
            i += 1;
        }
    }
    let mut next = 1;
    for r in refs {
        if defined.contains(&r) && !out.contains_key(&r) {
            out.insert(r, next);
            next += 1;
        }
    }
    out
}

/// 각주 칸 원문(`[^이름]`·`[^이름]:`)의 이름.
pub fn footnote_label(src: &str) -> Option<&str> {
    let rest = src.strip_prefix("[^")?;
    let end = rest.find(']')?;
    Some(&rest[..end])
}

/// 첨자 칸 원문(`~글~`·`^글^`)의 안쪽 글.
pub fn script_text(src: &str) -> Option<&str> {
    let c = src.chars().next().filter(|c| *c == '~' || *c == '^')?;
    src.strip_prefix(c)?.strip_suffix(c).filter(|s| !s.is_empty())
}

/// 이모지 칸 원문(`:smile:`·`:)`)의 이모지.
pub fn emoji_of(src: &str) -> Option<&'static str> {
    crate::emoji::find(src, |_| true).into_iter().find(|(r, _)| r.start == 0 && r.end == src.len()).map(|(_, e)| e)
}

/// 감출 표기 하나: 원문 범위(한 줄 안)·드러내기 그룹(이 범위를 품는 원문 범위, 여러 줄일 수 있다)·종류.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conceal {
    pub range: Range<usize>,
    pub group: Range<usize>,
    pub kind: ConcealKind,
}

/// 걸어 가며 모으는 곳.
#[derive(Default)]
struct Sink {
    marks: Vec<(Range<usize>, Mark)>,
    conceals: Vec<Conceal>,
    /// 지금 들어와 있는 글머리 목록 겹 수.
    bullet_depth: u8,
    /// 지금 들어와 있는 인용 겹 수(맨 바깥 인용만 줄 머리 표지를 훑는다).
    quote_depth: u8,
}

impl Sink {
    /// 감출 표기(흐리기 꾸밈 + 그룹 달린 감추기).
    fn syntax(&mut self, range: Range<usize>, group: Range<usize>) {
        self.marks.push((range.clone(), Mark::Syntax));
        self.conceals.push(Conceal { range, group, kind: ConcealKind::Hide });
    }
}

/// `offset` 이 든 줄(줄바꿈·`\r` 앞까지).
pub(crate) fn line_of(text: &str, offset: usize) -> Range<usize> {
    let start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let end = text[offset..].find('\n').map_or(text.len(), |i| offset + i);
    let end = if end > start && text.as_bytes()[end - 1] == b'\r' { end - 1 } else { end };
    start..end.max(start)
}

fn span(n: &Node) -> Option<Range<usize>> {
    n.position().map(|p| p.start.offset..p.end.offset)
}

fn kids_span(children: &[Node]) -> Option<Range<usize>> {
    let first = span(children.first()?)?;
    let last = span(children.last()?)?;
    Some(first.start..last.end)
}

/// 앞뒤 표기 + 안쪽 꾸밈. 표기의 드러내기 그룹은 `group`.
fn wrap(out: &mut Sink, whole: Range<usize>, inner: Range<usize>, mark: Mark, group: Range<usize>) {
    if inner.start > whole.start {
        out.syntax(whole.start..inner.start, group.clone());
    }
    if inner.end > inner.start {
        out.marks.push((inner.clone(), mark));
    }
    if whole.end > inner.end {
        out.syntax(inner.end..whole.end, group);
    }
}

/// 울타리 코드 블록(```` ``` ````·`~~~`)의 여는·닫는 울타리 줄을 감춘다(그룹 = 블록 전체). 들여쓴 코드는 그대로.
fn fences(text: &str, w: Range<usize>, out: &mut Sink) {
    let src = &text[w.clone()];
    let Some(fence) = src.trim_start_matches([' ', '\t']).chars().next().filter(|c| *c == '`' || *c == '~') else { return };
    let first = line_of(text, w.start);
    let open = w.start..first.end.min(w.end);
    if open.is_empty() {
        return;
    }
    // 그룹은 블록 처음 ~ 마지막 빈 줄 아닌 글 끝(블록 끝 줄바꿈·빈 줄 유무와 무관하게 — 구간 파싱과 전체 파싱이 같게)
    let group = w.start..(w.start + src.trim_end().len()).max(open.end);
    let last = line_of(text, group.end);
    // (6단계) 여는 줄은 울타리 글자만 감추고 언어 이름(정보 글)은 흐린 꼬리표로 남긴다(원본 `mlkFence`)
    let line = &text[open.clone()];
    let lead = line.len() - line.trim_start_matches([' ', '\t']).len();
    let ticks = line[lead..].chars().take_while(|c| *c == fence).count();
    let after = lead + ticks;
    let info_at = after + (line[after..].len() - line[after..].trim_start().len());
    let info_end = line.trim_end().len();
    if info_at < info_end {
        out.syntax(open.start..open.start + info_at, group.clone());
        out.marks.push((open.start + info_at..open.start + info_end, Mark::FenceInfo));
    } else {
        out.syntax(open.clone(), group.clone());
    }
    // 블록 전체 바탕 자리(감추지 않음)
    out.conceals.push(Conceal { range: group.clone(), group: group.clone(), kind: ConcealKind::CodeArea });
    // 닫는 울타리: 마지막 줄이 울타리 글자로만 되어 있으면(목록·인용 안이면 그 표식 뒤)
    if last.start <= open.start {
        return;
    }
    let body = &text[last.clone()];
    if let Some(i) = body.find(|c: char| c != ' ' && c != '\t' && c != '>')
        && body[i..].starts_with(fence)
        && body[i..].trim_end().chars().all(|c| c == fence)
    {
        out.syntax(last.start + i..last.end.min(w.end), group);
    }
}

/// 글머리 목록 항목(원문 `w` = 항목 전체, 표지에서 시작)의 표지·할 일 상자 자리(그룹 = 그 줄).
fn list_marker(text: &str, w: Range<usize>, checked: Option<bool>, out: &mut Sink) {
    let b = text.as_bytes();
    if !matches!(b.get(w.start), Some(b'-' | b'*' | b'+')) {
        return;
    }
    let line = line_of(text, w.start);
    if let Some(done) = checked {
        // `- [ ]`: 표지 뒤 빈칸, `[`, 한 글자, `]` (원본은 이 다섯 글자를 상자 하나로 바꾼다)
        let mut i = w.start + 1;
        while i < line.end && matches!(b[i], b' ' | b'\t') {
            i += 1;
        }
        if i > w.start + 1 && i + 3 <= line.end && b.get(i) == Some(&b'[') && b.get(i + 2) == Some(&b']') {
            out.conceals.push(Conceal { range: w.start..i + 3, group: line, kind: ConcealKind::Task(done) });
            return;
        }
    }
    out.conceals.push(Conceal { range: w.start..w.start + 1, group: line, kind: ConcealKind::Bullet(out.bullet_depth.max(1)) });
}

/// 맨 바깥 인용 블록(`w`)의 줄마다 줄 머리 `>` 표지들(겹친 인용 `> >` 까지, 각 `>` + 뒤 빈칸 하나), 알림 표지, 바탕 자리.
/// 첫 줄은 블록 처음(목록 표지 뒤일 수 있다)부터, 나머지 줄은 줄 처음부터 본다. 표지 없는 이어진 줄(게으른 이음)은 그대로.
fn quote_markers(text: &str, w: Range<usize>, out: &mut Sink) {
    let src = &text[w.clone()];
    let alert = crate::callout::parse(src).map(|c| c.kind);
    let area = w.start..(w.start + src.trim_end().len()).max(w.start);
    if !area.is_empty() {
        out.conceals.push(Conceal { range: area.clone(), group: area.clone(), kind: ConcealKind::QuoteArea(alert) });
    }
    let b = text.as_bytes();
    let mut at = w.start;
    let mut first = true;
    while at < area.end {
        let line = line_of(text, at);
        let mut i = if first { at } else { line.start };
        let mut spaces = 0;
        while i < line.end && b[i] == b' ' && spaces < 3 {
            i += 1;
            spaces += 1;
        }
        while i < line.end && b[i] == b'>' {
            let start = i;
            out.marks.push((i..i + 1, Mark::Syntax));
            i += 1;
            if i < line.end && b[i] == b' ' {
                i += 1;
            }
            out.conceals.push(Conceal { range: start..i, group: line.clone(), kind: ConcealKind::Quote(alert) });
            while i < line.end && b[i] == b' ' && b.get(i + 1) == Some(&b'>') {
                i += 1;
            }
        }
        // 알림 표지: 첫 줄의 `>` 뒤 `[!종류]`(+ `+`/`-`)
        if first
            && let Some(kind) = alert
            && text[i..line.end].starts_with("[!")
            && let Some(close) = text[i..line.end].find(']')
        {
            let mut end = i + close + 1;
            if end < line.end && matches!(b[end], b'+' | b'-') {
                end += 1;
            }
            out.marks.push((i..end, Mark::Syntax));
            out.conceals.push(Conceal { range: i..end, group: line.clone(), kind: ConcealKind::AlertTitle(kind) });
        }
        first = false;
        at = line.end + 1;
        if b.get(line.end) == Some(&b'\r') {
            at += 1;
        }
    }
}

/// 글 노드 안의 표기(2026-11-08, 원본 `mlkEscape`·`mlkHighlight`·`mlkWikiLink`): 파서가 글로 두는 것들이라 원문을 훑는다.
/// - 이스케이프 `\*`: 역슬래시만 감춘다(그룹 = 두 글자).
/// - 위키 링크 `[[대상]]`·`[[대상|글]]`: 괄호(와 `대상|`)를 감추고 보일 글은 링크 꾸밈. `![[…]]`(그림 끌어오기)는 그대로.
/// - 형광 `==글==`·밑줄 `++글++` 은 [`pair_marks`](같은 부모의 글 노드들에 걸쳐 짝을 찾는다 — 안에 굵게가 들어도 되게).
/// - (2026-11-10) 첨자 `~글~`·`^글^`, 태그 `#이름`, 주석 `%%글%%`, 이모지 `:이름:` — 미리보기 확장 문법([`crate::syntax_ext`])과 같은 모양 규칙.
fn text_marks(text: &str, w: Range<usize>, out: &mut Sink) {
    let src = &text[w.clone()];
    // 이모지 단축 이름 → 이모지 칸(그룹 = 그 이름 — 닿으면 원문)
    for (r, _) in crate::emoji::find(src, |_| true) {
        let r = w.start + r.start..w.start + r.end;
        out.conceals.push(Conceal { range: r.clone(), group: r, kind: ConcealKind::Emoji });
    }
    let b = src.as_bytes();
    let base = w.start;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' if b.get(i + 1).is_some_and(|c| c.is_ascii_punctuation()) => {
                out.syntax(base + i..base + i + 1, base + i..base + i + 2);
                i += 2;
            }
            b'[' if b.get(i + 1) == Some(&b'[') && (i == 0 || b[i - 1] != b'!') => {
                let Some(close) = src[i + 2..].find("]]").map(|c| i + 2 + c) else {
                    i += 1;
                    continue;
                };
                let inner = &src[i + 2..close];
                if inner.trim().is_empty() || inner.contains('\n') || inner.contains('[') {
                    i += 2;
                    continue;
                }
                let group = base + i..base + close + 2;
                let label_at = inner.find('|').map_or(i + 2, |p| i + 2 + p + 1);
                wrap(out, group.clone(), base + label_at..base + close, Mark::Link, group);
                i = close + 2;
            }
            // 첨자 `~글~`·`^글^`: 한 글자 표기, 안쪽에 공백 없음(`~~` 는 취소선 몫)
            ch @ (b'~' | b'^') => {
                let run = b[i..].iter().take_while(|&&c| c == ch).count();
                if run != 1 || (i > 0 && b[i - 1] == ch) {
                    i += run;
                    continue;
                }
                let close = (i + 1..b.len()).find(|&j| b[j] == ch || b[j].is_ascii_whitespace());
                match close {
                    Some(j) if b[j] == ch && j > i + 1 && b.get(j + 1) != Some(&ch) => {
                        let r = base + i..base + j + 1;
                        out.conceals.push(Conceal { range: r.clone(), group: r, kind: if ch == b'~' { ConcealKind::Sub } else { ConcealKind::Sup } });
                        i = j + 1;
                    }
                    _ => i += 1,
                }
            }
            // 태그 `#이름`: 앞이 글 처음·공백·여는 괄호·따옴표, 이름은 글자·숫자·`_`·`/`·`-`(숫자만이면 아님)
            b'#' => {
                let lead_ok = match text[..base + i].chars().next_back() {
                    None => true,
                    Some(c) => c.is_whitespace() || matches!(c, '(' | '[' | '"' | '\'' | '‘' | '“'),
                };
                let body: usize = src[i + 1..].chars().take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '/' | '-')).map(char::len_utf8).sum();
                let name = &src[i + 1..i + 1 + body];
                if lead_ok && body > 0 && !name.chars().all(|c| c.is_ascii_digit()) {
                    out.marks.push((base + i..base + i + 1 + body, Mark::Tag));
                }
                i += 1 + body;
            }
            // 주석 `%%글%%`(한 글 노드 안): 표기째 흐리게
            b'%' if b.get(i + 1) == Some(&b'%') => match src[i + 2..].find("%%") {
                Some(c) => {
                    out.marks.push((base + i..base + i + 2 + c + 2, Mark::Comment));
                    i += c + 4;
                }
                None => i += 2,
            },
            _ => i += 1,
        }
    }
}

/// 형광 `==글==`·밑줄 `++글++`: 같은 부모의 글 노드들에 걸쳐 여는 표기와 닫는 표기를 짝짓는다(사이에 굵게·코드가 끼어도 된다).
/// 여는 표기 뒤·닫는 표기 앞은 빈칸이 아니어야 하고(원본 경계 규칙) 사이에 줄바꿈이 없어야 한다. 양쪽 표기를 감추고 안쪽은 꾸민다.
fn pair_marks(text: &str, children: &[Node], out: &mut Sink) {
    let b = text.as_bytes();
    for (ch, mark) in [(b'=', Mark::Highlight), (b'+', Mark::Underline)] {
        let mut open: Option<usize> = None;
        for c in children {
            let (Node::Text(_), Some(w)) = (c, span(c)) else { continue };
            let mut i = w.start;
            while i + 1 < w.end {
                if b[i] != ch {
                    i += 1;
                    continue;
                }
                let run = b[i..w.end].iter().take_while(|&&x| x == ch).count();
                if run != 2 {
                    i += run;
                    continue;
                }
                let can_open = b.get(i + 2).is_some_and(|x| !x.is_ascii_whitespace());
                let can_close = i > 0 && !b[i - 1].is_ascii_whitespace();
                match open {
                    Some(o) if can_close && i > o + 2 && !text[o..i].contains('\n') => {
                        let group = o..i + 2;
                        wrap(out, group.clone(), o + 2..i, mark, group);
                        open = None;
                    }
                    _ if can_open => open = Some(i),
                    _ => {}
                }
                i += 2;
            }
        }
    }
}

/// 줄 안 HTML 서식 태그(`<kbd>글</kbd>` …): 같은 부모 안에서 여는 태그와 닫는 태그를 짝지어 태그는 감추고 안쪽을 꾸민다
/// (미리보기 포크 `inline_html_mark` 와 같은 태그 — kbd·code·samp·tt 는 코드, u·ins 는 밑줄, b·strong, i·em, s·del·strike, mark).
fn html_pairs(text: &str, children: &[Node], out: &mut Sink) {
    fn tag(n: &Node) -> Option<(bool, String)> {
        let Node::Html(h) = n else { return None };
        let v = h.value.trim();
        let inner = v.strip_prefix('<')?.strip_suffix('>')?;
        let (close, name) = match inner.strip_prefix('/') {
            Some(n) => (true, n),
            None => (false, inner.split([' ', '\t']).next().unwrap_or("")),
        };
        (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphabetic())).then(|| (close, name.to_ascii_lowercase()))
    }
    for (ix, c) in children.iter().enumerate() {
        let Some((false, name)) = tag(c) else { continue };
        let mark = match name.as_str() {
            "kbd" | "code" | "samp" | "tt" => Mark::Code,
            "u" | "ins" => Mark::Underline,
            "b" | "strong" => Mark::Strong,
            "i" | "em" => Mark::Emphasis,
            "s" | "del" | "strike" => Mark::Strike,
            "mark" => Mark::Highlight,
            _ => continue,
        };
        let Some(close) = children[ix + 1..].iter().find(|n| tag(n).is_some_and(|(c, n)| c && n == name)) else { continue };
        if let (Some(o), Some(e)) = (span(c), span(close))
            && e.start >= o.end
            && !text[o.start..e.end].contains('\n')
        {
            let group = o.start..e.end;
            wrap(out, group.clone(), o.end..e.start, mark, group);
        }
    }
}

/// `:::` 상자와 정의 목록 줄 표기(파서가 글로 두는 줄들 — 원문을 줄마다 훑는다. 코드·수식·HTML 블록 안은 건너뛴다).
/// - `::: 종류 제목` … `:::`: 표기 `:::` 는 흐리게, 종류 이름도 흐리게, 제목은 [`Mark::BoxTitle`], 상자 전체는 바탕 자리
///   ([`ConcealKind::QuoteArea`] — note·tip·important·warning·caution 은 그 알림 색, 그 밖은 보통 인용 바탕).
/// - 정의 목록 `: 뜻풀이`: 줄 머리 `:` 를 흐리게.
fn block_ext(text: &str, root: &Node, out: &mut Sink) {
    if !text.contains(":::") && !text.contains("\n:") {
        return;
    }
    fn raw_spans(n: &Node, v: &mut Vec<Range<usize>>) {
        match n {
            Node::Code(_) | Node::Math(_) | Node::Html(_) | Node::Yaml(_) | Node::Toml(_) => v.extend(span(n)),
            _ => n.children().into_iter().flatten().for_each(|c| raw_spans(c, v)),
        }
    }
    let mut raw = Vec::new();
    raw_spans(root, &mut raw);
    let in_raw = |at: usize| raw.iter().any(|r| r.start <= at && at < r.end);
    let mut stack: Vec<(usize, Option<CalloutKind>)> = Vec::new();
    let mut at = 0;
    for line in text.split('\n') {
        let start = at;
        at += line.len() + 1;
        let body = line.trim_end_matches('\r');
        let lead = body.len() - body.trim_start_matches(' ').len();
        if lead > 3 || in_raw(start + lead) {
            continue;
        }
        let t = &body[lead..];
        let colons = t.bytes().take_while(|c| *c == b':').count();
        if colons >= 3 {
            let rest = t[colons..].trim();
            let marker = start + lead..start + lead + colons;
            out.marks.push((marker.clone(), Mark::Syntax));
            if rest.is_empty() {
                if let Some((open, kind)) = stack.pop() {
                    let area = open..start + body.len();
                    out.conceals.push(Conceal { range: area.clone(), group: area, kind: ConcealKind::QuoteArea(kind) });
                }
            } else {
                let name_at = marker.end + (t[colons..].len() - t[colons..].trim_start().len());
                let name_len = rest.find(char::is_whitespace).unwrap_or(rest.len());
                out.marks.push((name_at..name_at + name_len, Mark::Syntax));
                let title = rest[name_len..].trim_start();
                if !title.is_empty() {
                    let title_at = start + body.trim_end().len() - title.len();
                    out.marks.push((title_at..title_at + title.len(), Mark::BoxTitle));
                }
                stack.push((start + lead, CalloutKind::parse(&rest[..name_len])));
            }
        } else if colons == 1 && t[1..].starts_with([' ', '\t']) && !t[1..].trim().is_empty() && start > 0 {
            // 정의 목록 뜻풀이 줄(윗줄이 글이어야 — 문단 처음의 `: ` 는 그냥 글)
            let prev = text[..start - 1].rsplit('\n').next().unwrap_or("");
            if !prev.trim().is_empty() {
                out.marks.push((start + lead..start + lead + 1, Mark::Syntax));
            }
        }
    }
}

fn walk(text: &str, node: &Node, out: &mut Sink) {
    let whole = span(node);
    match node {
        Node::Text(_) => {
            if let Some(w) = whole {
                text_marks(text, w, out);
            }
            return;
        }
        // 각주 참조: 통째로 번호 칸(그룹 = 그 참조 — 닿으면 원문)
        Node::FootnoteReference(_) => {
            if let Some(w) = whole.filter(|w| text[w.clone()].starts_with("[^")) {
                out.conceals.push(Conceal { range: w.clone(), group: w, kind: ConcealKind::Footnote });
            }
            return;
        }
        // 각주 정의 머리 `[^이름]:` → 번호 칸(그룹 = 그 줄 — 원본 줄 머리 표기), 본문은 아래에서 그대로 훑는다
        Node::FootnoteDefinition(_) => {
            if let Some(w) = whole.clone()
                && text[w.clone()].starts_with("[^")
                && let Some(p) = text[w.clone()].find("]:")
            {
                let line = line_of(text, w.start);
                out.conceals.push(Conceal { range: w.start..w.start + p + 2, group: line, kind: ConcealKind::Footnote });
            }
        }
        Node::Code(_) => {
            if let Some(w) = whole {
                fences(text, w, out);
            }
            return;
        }
        // HTML·앞맺음·수식은 들어가지 않는다
        Node::Html(_) | Node::Yaml(_) | Node::Toml(_) | Node::Math(_) | Node::Image(_) | Node::ImageReference(_) => return,
        Node::Heading(h) => {
            // 줄 머리 표기 `#` 는 줄 전체가 그룹(원본: 제목 줄에 캐럿이 오면 `#` 가 드러난다)
            if let (Some(w), Some(k)) = (whole.clone(), kids_span(&h.children)) {
                // 닫는 `#` 꼬리는 공백 뒤만 표기로
                let tail_end = if text[k.end..w.end].trim().is_empty() { k.end } else { w.end };
                let line = line_of(text, w.start);
                wrap(out, w.start..tail_end, k, Mark::Heading(h.depth), line.start..line.end.max(tail_end));
            } else if let Some(w) = whole {
                let line = line_of(text, w.start);
                out.syntax(w.clone(), line.start..line.end.max(w.end));
            }
        }
        Node::Strong(n) => {
            if let (Some(w), Some(k)) = (whole, kids_span(&n.children)) {
                wrap(out, w.clone(), k, Mark::Strong, w);
            }
        }
        Node::Emphasis(n) => {
            if let (Some(w), Some(k)) = (whole, kids_span(&n.children)) {
                wrap(out, w.clone(), k, Mark::Emphasis, w);
            }
        }
        Node::Delete(n) => {
            if let (Some(w), Some(k)) = (whole, kids_span(&n.children)) {
                wrap(out, w.clone(), k, Mark::Strike, w);
            }
        }
        Node::InlineCode(_) => {
            if let Some(w) = whole {
                let src = &text[w.clone()];
                let ticks = src.chars().take_while(|c| *c == '`').count();
                if ticks > 0 && src.len() > ticks * 2 {
                    wrap(out, w.clone(), w.start + ticks..w.end - ticks, Mark::Code, w);
                }
            }
            return;
        }
        Node::Link(l) => {
            if let Some(w) = whole.clone() {
                let src = &text[w.clone()];
                if src.starts_with('[') {
                    if let Some(k) = kids_span(&l.children) {
                        wrap(out, w.clone(), k, Mark::Link, w);
                    }
                } else if src.starts_with('<') && src.ends_with('>') && w.len() > 2 {
                    // 자동 링크 `<주소>`: 꺾쇠를 감추고 주소는 링크 꾸밈(원본 `mlkAutoLink`)
                    wrap(out, w.clone(), w.start + 1..w.end - 1, Mark::Link, w);
                } else {
                    // 맨 주소(GFM 자동 링크): 감출 표기 없이 링크 꾸밈만
                    out.marks.push((w, Mark::Link));
                    return;
                }
                if !src.starts_with('[') {
                    return;
                }
            }
        }
        Node::List(l) => {
            if !l.ordered {
                out.bullet_depth = out.bullet_depth.saturating_add(1);
                for item in &l.children {
                    if let (Node::ListItem(li), Some(w)) = (item, span(item)) {
                        list_marker(text, w, li.checked, out);
                    }
                    walk(text, item, out);
                }
                out.bullet_depth -= 1;
                return;
            }
        }
        Node::Blockquote(_) => {
            if out.quote_depth == 0
                && let Some(w) = whole
            {
                quote_markers(text, w, out);
            }
            out.quote_depth = out.quote_depth.saturating_add(1);
            for c in node.children().into_iter().flatten() {
                walk(text, c, out);
            }
            out.quote_depth -= 1;
            return;
        }
        _ => {}
    }
    if let Some(children) = node.children() {
        if children.iter().any(|c| matches!(c, Node::Text(_))) {
            pair_marks(text, children, out);
        }
        if children.iter().any(|c| matches!(c, Node::Html(_))) {
            html_pairs(text, children, out);
        }
        for c in children {
            walk(text, c, out);
        }
    }
}

/// 꾸밀 범위들(앞에서부터). `caret_line`(0부터) 줄에 닿는 범위는 뺀다 — 고치는 줄은 원문 그대로 보인다.
pub fn live_marks(text: &str, caret_line: Option<usize>) -> Vec<(Range<usize>, Mark)> {
    let Some(root) = crate::safe::parse(text) else { return Vec::new() };
    let mut out = marks_of(&root, text);
    if let Some(line) = caret_line {
        let start = text.split('\n').take(line).map(|l| l.len() + 1).sum::<usize>().min(text.len());
        let end = text[start..].find('\n').map_or(text.len(), |i| start + i);
        out.retain(|(r, _)| r.end < start || r.start > end);
    }
    out.sort_by_key(|(r, _)| (r.start, r.end));
    out
}

/// 이미 파싱한 나무(`text` 를 파싱한 것)의 꾸밈 범위(`text` 기준 바이트, 정렬 안 함). 구간 파싱([`crate::segment`])이 나무 하나로
/// 꾸밈·위젯·문장 속 수식을 함께 뽑을 때 쓴다.
pub fn marks_of(root: &Node, text: &str) -> Vec<(Range<usize>, Mark)> {
    marks_and_conceals(root, text).0
}

/// 꾸밈 범위와 감출 표기(그룹 달린)를 한 번에(`text` 기준 바이트, 정렬 안 함).
pub fn marks_and_conceals(root: &Node, text: &str) -> (Vec<(Range<usize>, Mark)>, Vec<Conceal>) {
    let mut out = Sink::default();
    walk(text, root, &mut out);
    block_ext(text, root, &mut out);
    (out.marks, out.conceals)
}

/// 표기를 감추고 남는 보일 글(원본 `MdLiveTableCellText` = `MdLiveVisible(PlanOf(ScanLine))` — 표 위젯 칸 글). 굵게·코드·링크
/// 표기·이스케이프 역슬래시·형광 `==` 는 빠지고, 글머리 표지는 •, 할 일 상자는 ☐/☑ 이 된다. 표기가 될 글자가 없으면 파싱하지 않는다.
pub fn visible_text(src: &str) -> String {
    const MARKUP: &[char] = &['*', '_', '~', '`', '[', '<', '\\', '=', '#', '>', '-', '+', '!'];
    if !src.contains(MARKUP) {
        return src.to_string();
    }
    let Some(root) = crate::safe::parse(src) else { return src.to_string() };
    let mut conceals: Vec<Conceal> = marks_and_conceals(&root, src)
        .1
        .into_iter()
        .filter(|c| !matches!(c.kind, ConcealKind::QuoteArea(_) | ConcealKind::CodeArea))
        .collect();
    conceals.sort_by_key(|c| (c.range.start, std::cmp::Reverse(c.range.end)));
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    for c in conceals {
        if c.range.start < at {
            continue;
        }
        out.push_str(&src[at..c.range.start]);
        match c.kind {
            ConcealKind::Bullet(depth) => out.push_str(["•", "◦", "▪"][usize::from(depth.max(1) - 1) % 3]),
            ConcealKind::Task(done) => out.push(if done { '☑' } else { '☐' }),
            // 칸 글에서는 번호를 모른다 — 원문 그대로
            ConcealKind::Footnote => out.push_str(&src[c.range.clone()]),
            _ => {}
        }
        at = c.range.end;
    }
    out.push_str(&src[at..]);
    out
}

/// 문서 전체의 감출 표기(시작 순서) — 시험·구간 파싱 비교용.
pub fn live_conceals(text: &str) -> Vec<Conceal> {
    let Some(root) = crate::safe::parse(text) else { return Vec::new() };
    let mut out = marks_and_conceals(&root, text).1;
    out.sort_by_key(|c| (c.range.start, c.range.end));
    out
}

/// (2026-11-19) 실시간 미리보기에서 소프트 줄 바꿈으로 접힌 줄의 이어지는 행이 시작할 바이트(줄 처음 기준): 줄 머리 표지 —
/// 인용 `>`, 글머리 `-`·`*`·`+`(뒤 빈칸), 번호 `1.`·`1)`(숫자 9자리까지, 뒤 빈칸), 할 일 상자 `[ ]`·`[x]`, 정의 목록 `: `(줄 처음·
/// `after_text` 일 때만 — [`block_ext`] 와 같은 규칙) — 가 겹친 만큼과 그 뒤 빈칸·탭까지. 표지가 없으면 0(편집기가 앞 공백·탭만 센다).
/// `- > 인용`·`> - 목록`·`> > 겹친 인용` 처럼 겹쳐도 끝 표지 뒤까지다. 울타리 코드 블록 안 줄은 앱이 거른다(여기는 한 줄만 본다).
pub fn hang_prefix(line: &str, after_text: bool) -> usize {
    let b = line.as_bytes();
    let blank = |c: Option<&u8>| matches!(c, Some(b' ' | b'\t'));
    let skip = |mut i: usize| {
        while blank(b.get(i)) {
            i += 1;
        }
        i
    };
    let mut i = skip(0);
    let mut end = 0;
    let mut first = true;
    loop {
        match b.get(i) {
            Some(b'>') => i += 1,
            Some(b'-' | b'*' | b'+') if blank(b.get(i + 1)) => {
                i = skip(i + 1);
                if b.get(i) == Some(&b'[') && matches!(b.get(i + 1), Some(b' ' | b'x' | b'X')) && b.get(i + 2) == Some(&b']') && blank(b.get(i + 3)) {
                    i += 3;
                }
            }
            Some(b'0'..=b'9') => {
                let digits = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
                if digits > 9 || !matches!(b.get(i + digits), Some(b'.' | b')')) || !blank(b.get(i + digits + 1)) {
                    break;
                }
                i += digits + 1;
            }
            Some(b':') if first && after_text && blank(b.get(i + 1)) => i += 1,
            _ => break,
        }
        i = skip(i);
        end = i;
        first = false;
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (2026-11-19) 이어지는 행 들여쓰기 자리: 목록·할 일·번호·인용·정의 목록과 겹친 표지, 표지 아닌 것은 0.
    #[test]
    fn hang_prefix_covers_line_head_markers() {
        let at = |s: &str| hang_prefix(s, true);
        assert_eq!(at("- 글"), 2);
        assert_eq!(at("* 글"), 2);
        assert_eq!(at("+\t글"), 2);
        assert_eq!(at("- [ ] 할 일"), 6);
        assert_eq!(at("- [x] 끝"), 6);
        assert_eq!(at("1. 하나"), 3);
        assert_eq!(at("10) 열"), 4);
        assert_eq!(at("  - 중첩"), 4);
        assert_eq!(at("> 인용"), 2);
        assert_eq!(at(">인용"), 1);
        assert_eq!(at("> > 겹침"), 4);
        assert_eq!(at("- > 목록 안 인용"), 4);
        assert_eq!(at("> - 인용 안 목록"), 4);
        assert_eq!(at("> 1. 인용 안 번호"), 5);
        assert_eq!(at(": 뜻풀이"), 2);
        // 알림 표지는 들여쓰기가 아니다(이어지는 행은 종류 이름 칸 아래에서)
        assert_eq!(at("> [!NOTE] 제목"), 2);
        // 표지가 아닌 것
        assert_eq!(hang_prefix(": 뜻풀이", false), 0, "윗줄이 빈 줄이면 정의 목록이 아니다");
        assert_eq!(at("> : 안쪽"), 2, "정의 목록은 줄 처음만");
        for s in ["글", "**굵게**", "-5도", "+1", "2026.11.19", "1234567890. 너무 긴 번호", "# 제목", "---", "|a|b|", "", "    "] {
            assert_eq!(at(s), 0, "{s:?}");
        }
        // 수평선 `- - -` 은 앞 두 개까지만(줄이 짧아 접히지 않는다)
        assert_eq!(at("- - -"), 4);
        // 빈 항목
        assert_eq!(at("- "), 2);
    }

    /// (2026-11-10) 미리보기 확장 문법을 실시간 미리보기도 꾸민다: 밑줄·첨자·태그·주석·이모지, 서식이 낀 형광펜, `:::` 상자, 정의 목록.
    #[test]
    fn extended_syntax_marks() {
        let t = "가 ++밑줄++ H~2~O 9m^2^ #태그 #123 C# :smile: %%주석%% ~~지움~~ a^b ~x y~\n\n==형광 **굵게** 끝== 과 ==짧게==\n";
        let root = crate::safe::parse(t).unwrap();
        let (marks, conceals) = marks_and_conceals(&root, t);
        let m: Vec<(&str, Mark)> = marks.iter().map(|(r, k)| (&t[r.clone()], *k)).collect();
        let c: Vec<(&str, ConcealKind)> = conceals.iter().map(|c| (&t[c.range.clone()], c.kind)).collect();
        assert!(m.contains(&("밑줄", Mark::Underline)));
        assert!(m.contains(&("#태그", Mark::Tag)) && !m.iter().any(|(s, k)| *k == Mark::Tag && *s != "#태그"), "{m:?}");
        assert!(m.contains(&("%%주석%%", Mark::Comment)));
        assert!(m.contains(&("지움", Mark::Strike)));
        assert!(m.contains(&("형광 **굵게** 끝", Mark::Highlight)) && m.contains(&("짧게", Mark::Highlight)), "{m:?}");
        assert!(m.contains(&("굵게", Mark::Strong)));
        assert!(c.contains(&("~2~", ConcealKind::Sub)) && c.contains(&("^2^", ConcealKind::Sup)));
        assert!(c.contains(&(":smile:", ConcealKind::Emoji)));
        assert!(!c.iter().any(|(s, k)| matches!(k, ConcealKind::Sub | ConcealKind::Sup) && !matches!(*s, "~2~" | "^2^")), "공백·짝 없는 표기는 첨자가 아니다: {c:?}");
        assert_eq!(c.iter().filter(|(s, k)| *k == ConcealKind::Hide && matches!(*s, "==" | "++")).count(), 6, "{c:?}");
        assert_eq!(script_text("~2~"), Some("2"));
        assert_eq!(script_text("^위^"), Some("위"));
        assert_eq!(emoji_of(":smile:"), crate::emoji::lookup("smile"));
        assert_eq!(emoji_of("smile"), None);
    }

    #[test]
    fn inline_html_tags_are_hidden_and_styled() {
        let t = "키 <kbd>Ctrl</kbd>+<kbd>S</kbd> 와 <u>밑줄</u> <span>그대로</span> <b>짝 없음
";
        let root = crate::safe::parse(t).unwrap();
        let (marks, conceals) = marks_and_conceals(&root, t);
        let m: Vec<(&str, Mark)> = marks.iter().map(|(r, k)| (&t[r.clone()], *k)).collect();
        assert!(m.contains(&("Ctrl", Mark::Code)) && m.contains(&("S", Mark::Code)) && m.contains(&("밑줄", Mark::Underline)), "{m:?}");
        let hidden: Vec<&str> = conceals.iter().filter(|c| c.kind == ConcealKind::Hide).map(|c| &t[c.range.clone()]).collect();
        assert_eq!(hidden, ["<kbd>", "</kbd>", "<kbd>", "</kbd>", "<u>", "</u>"]);
    }

    #[test]
    fn boxes_and_definition_lines() {
        let t = "::: note 참고 제목\n본문\n:::\n\n::: columns\n::: column\n왼쪽\n:::\n:::\n\n용어\n:   뜻풀이\n\n```\n::: note\n```\n\n: 문단 처음\n";
        let root = crate::safe::parse(t).unwrap();
        let (marks, conceals) = marks_and_conceals(&root, t);
        let m: Vec<(&str, Mark)> = marks.iter().map(|(r, k)| (&t[r.clone()], *k)).collect();
        assert_eq!(m.iter().filter(|(s, k)| *s == ":::" && *k == Mark::Syntax).count(), 6, "코드 블록 안은 뺀다: {m:?}");
        assert!(m.contains(&("note", Mark::Syntax)) && m.contains(&("참고 제목", Mark::BoxTitle)));
        assert_eq!(m.iter().filter(|(s, k)| *s == ":" && *k == Mark::Syntax).count(), 1, "정의 목록 줄 머리만: {m:?}");
        let areas: Vec<(&str, ConcealKind)> = conceals.iter().filter(|c| matches!(c.kind, ConcealKind::QuoteArea(_))).map(|c| (&t[c.range.clone()], c.kind)).collect();
        assert!(areas.contains(&("::: note 참고 제목\n본문\n:::", ConcealKind::QuoteArea(Some(CalloutKind::Note)))), "{areas:?}");
        assert!(areas.contains(&("::: column\n왼쪽\n:::", ConcealKind::QuoteArea(None))));
        assert_eq!(areas.len(), 3);
    }

    fn shown(text: &str, caret: Option<usize>) -> Vec<(String, Mark)> {
        live_marks(text, caret).into_iter().map(|(r, m)| (text[r].to_string(), m)).collect()
    }

    #[test]
    fn inline_and_heading_marks() {
        let t = "## 제목\n\n**굵게** _기울임_ ~~지움~~ `코드` [링크](http://a.b)\n\n> 인용";
        let s = shown(t, None);
        assert!(s.contains(&("## ".into(), Mark::Syntax)));
        assert!(s.contains(&("제목".into(), Mark::Heading(2))));
        assert!(s.contains(&("굵게".into(), Mark::Strong)));
        assert!(s.contains(&("**".into(), Mark::Syntax)));
        assert!(s.contains(&("기울임".into(), Mark::Emphasis)));
        assert!(s.contains(&("지움".into(), Mark::Strike)));
        assert!(s.contains(&("코드".into(), Mark::Code)));
        assert!(s.contains(&("링크".into(), Mark::Link)));
        assert!(s.contains(&("](http://a.b)".into(), Mark::Syntax)));
        assert!(s.contains(&(">".into(), Mark::Syntax)));
    }

    /// 드러내기 그룹: 안쪽 꾸밈 = 그 꾸밈 전체, 제목·인용 표기 = 줄, 울타리 = 블록 전체.
    #[test]
    fn conceal_groups() {
        let t = "## 제목 **굵**\n\n> 인용 [링크](u)\n\n```rust\nlet x = 1;\n```\n";
        let got: Vec<(String, String)> = live_conceals(t).into_iter().map(|c| (t[c.range].to_string(), t[c.group].to_string())).collect();
        let want: Vec<(&str, &str)> = vec![
            ("## ", "## 제목 **굵**"),
            ("**", "**굵**"),
            ("**", "**굵**"),
            ("> ", "> 인용 [링크](u)"),
            ("> 인용 [링크](u)", "> 인용 [링크](u)"),
            ("[", "[링크](u)"),
            ("](u)", "[링크](u)"),
            // 6단계: 여는 울타리는 글자만(언어 이름은 흐린 꼬리표로 남는다), 블록 전체는 바탕 자리
            ("```", "```rust\nlet x = 1;\n```"),
            ("```rust\nlet x = 1;\n```", "```rust\nlet x = 1;\n```"),
            ("```", "```rust\nlet x = 1;\n```"),
        ];
        assert_eq!(got, want.into_iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>());
        // 닫지 않은 울타리: 여는 줄만, 들여쓴 코드는 없음
        let u = "```\n코드\n";
        let c = live_conceals(u);
        assert_eq!(c.iter().filter(|c| c.kind == ConcealKind::Hide).map(|c| &u[c.range.clone()]).collect::<Vec<_>>(), vec!["```"]);
        // 언어 이름은 꼬리표 꾸밈
        assert!(shown("```rust\nx\n```", None).contains(&("rust".to_string(), Mark::FenceInfo)));
        assert!(live_conceals("    들여쓴 코드\n").is_empty());
        // 글머리 목록·할 일: 깊이(겹 수)와 상자, 그룹 = 줄. 번호 목록은 그대로
        let l = "- 하나\n  * 둘\n    + 셋\n- [ ] 할\n- [x] 끝\n1. 번호\n";
        let got: Vec<(String, ConcealKind, String)> = live_conceals(l).into_iter().map(|c| (l[c.range].to_string(), c.kind, l[c.group].to_string())).collect();
        assert_eq!(
            got,
            vec![
                ("-".to_string(), ConcealKind::Bullet(1), "- 하나".to_string()),
                ("*".to_string(), ConcealKind::Bullet(2), "  * 둘".to_string()),
                ("+".to_string(), ConcealKind::Bullet(3), "    + 셋".to_string()),
                ("- [ ]".to_string(), ConcealKind::Task(false), "- [ ] 할".to_string()),
                ("- [x]".to_string(), ConcealKind::Task(true), "- [x] 끝".to_string()),
            ]
        );
        // 인용·겹친 인용·알림: 표지마다 막대(+ 빈칸), 알림 표지는 이름 칸, 블록 전체는 바탕 자리
        let q = "> 하나\n> > 겹\n\n> [!TIP] 제목\n> 본문\n";
        let got: Vec<(String, ConcealKind)> = live_conceals(q).into_iter().map(|c| (q[c.range].to_string(), c.kind)).collect();
        let tip = Some(CalloutKind::Tip);
        assert_eq!(
            got,
            vec![
                ("> ".to_string(), ConcealKind::Quote(None)),
                ("> 하나\n> > 겹".to_string(), ConcealKind::QuoteArea(None)),
                ("> ".to_string(), ConcealKind::Quote(None)),
                ("> ".to_string(), ConcealKind::Quote(None)),
                ("> ".to_string(), ConcealKind::Quote(tip)),
                ("> [!TIP] 제목\n> 본문".to_string(), ConcealKind::QuoteArea(tip)),
                ("[!TIP]".to_string(), ConcealKind::AlertTitle(CalloutKind::Tip)),
                ("> ".to_string(), ConcealKind::Quote(tip)),
            ]
        );
        // CRLF: 줄 끝 `\r` 은 감추지 않는다
        let r = "```\r\nx\r\n```\r\n";
        let c: Vec<Conceal> = live_conceals(r).into_iter().filter(|c| c.kind == ConcealKind::Hide).collect();
        assert_eq!(c.len(), 2);
        assert!(c.iter().all(|c| !r[c.range.clone()].contains('\r')));
    }

    /// (2026-11-08) 원본 `mlkEscape`·`mlkAutoLink`·`mlkWikiLink`·`mlkHighlight` 감추기와 표 칸 보일 글(`MdLiveTableCellText`).
    #[test]
    fn escapes_autolinks_wikilinks_highlight() {
        let t = "a\\*b <https://x.y> [[문서|보일 글]] [[다른]] ![[그림.png]] ==형광== == 아님 ==\n";
        let hidden: Vec<(String, String)> =
            live_conceals(t).into_iter().filter(|c| c.kind == ConcealKind::Hide).map(|c| (t[c.range].to_string(), t[c.group].to_string())).collect();
        assert_eq!(
            hidden,
            vec![
                ("\\".to_string(), "\\*".to_string()),
                ("<".into(), "<https://x.y>".into()),
                (">".into(), "<https://x.y>".into()),
                ("[[문서|".into(), "[[문서|보일 글]]".into()),
                ("]]".into(), "[[문서|보일 글]]".into()),
                ("[[".into(), "[[다른]]".into()),
                ("]]".into(), "[[다른]]".into()),
                ("==".into(), "==형광==".into()),
                ("==".into(), "==형광==".into()),
            ]
        );
        let s = shown(t, None);
        assert!(s.contains(&("형광".into(), Mark::Highlight)));
        assert!(s.contains(&("보일 글".into(), Mark::Link)));
        assert!(s.contains(&("https://x.y".into(), Mark::Link)));
    }

    #[test]
    fn footnote_refs_and_definition_heads() {
        let t = "글[^a] 끝[^없음]\n\n[^a]: 각주 **본문**\n";
        let got: Vec<(String, String)> =
            live_conceals(t).into_iter().filter(|c| c.kind == ConcealKind::Footnote).map(|c| (t[c.range].to_string(), t[c.group].to_string())).collect();
        // 정의 없는 참조는 파서가 글로 둔다 — 원문 그대로
        assert_eq!(got, vec![("[^a]".to_string(), "[^a]".to_string()), ("[^a]:".into(), "[^a]: 각주 **본문**".into())]);
        assert_eq!(footnote_label("[^a]:"), Some("a"));
        // 줄 훑기 번호 = 파싱한 번호(참조 차례, 정의 있는 것만, 코드 안 제외)
        let doc = "x[^B] y[^a] `[^c]` z[^none]\n\n```\n[^c] 코드\n```\n\n[^a]: 에이 [^c]\n[^b]: 비\n[^c]: 씨\n";
        let quick = footnote_numbers(doc);
        let parsed = crate::footnote::Footnotes::build(doc);
        for id in ["a", "b", "c", "none"] {
            assert_eq!(quick.get(id).copied(), parsed.number(id), "{id}");
        }
        // 정의 본문 안 표기도 감춘다
        assert!(live_conceals(t).iter().any(|c| c.kind == ConcealKind::Hide && &t[c.range.clone()] == "**"));
    }

    #[test]
    fn visible_text_strips_markup_like_the_original_cell_text() {
        assert_eq!(visible_text("**굵게** `코드` [링크](http://a.b) ~~지움~~"), "굵게 코드 링크 지움");
        assert_eq!(visible_text("a\\|b ==형광== <http://x>"), "a|b 형광 http://x");
        assert_eq!(visible_text("평범한 글 123"), "평범한 글 123");
        assert_eq!(visible_text("2026-11-08"), "2026-11-08");
    }

    #[test]
    fn caret_line_and_code_untouched() {
        let t = "**가**\n**나**\n```\n**코드 안**\n```";
        let s = shown(t, Some(1));
        assert!(s.contains(&("가".into(), Mark::Strong)));
        assert!(!s.contains(&("나".into(), Mark::Strong)));
        assert!(!s.iter().any(|(t, _)| t.contains("코드 안")));
    }
}
