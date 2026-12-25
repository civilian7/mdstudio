//! 큰 문서의 **구간 파싱** 자를 자리 표: 화면에 보이는 줄 둘레만 파싱해도 문서 전체를 파싱한 것과 같은 결과가 나오게 자를
//! 자리를 고른다(큰 문서에서도 한 번의 계산이 문서 크기와 무관하게). 미리보기 창 구간 보기([`crate::view_window`])와 각주 번호
//! 구간 파싱([`crate::footnote`])·실시간 미리보기의 꾸밈·위젯([`scan_segment`], 2026-11-08 부활)이 쓴다.
//!
//! 마크다운은 맥락이 있어 아무 줄에서나 자를 수 없다. **안전한 시작 줄**([`SegmentIndex::safe_starts`]):
//! - 바로 윗줄이 빈 줄(공백·탭만)이고, 이 줄은 비지 않았고 맨 앞 글자가 공백·탭이 아니다(0열) — 목록 항목·인용·HTML 6/7형·
//!   들여쓴 코드·표·문단은 빈 줄 뒤 0열 줄에서 모두 끝난다(목록 항목의 이어지는 글은 들여쓰므로 빠진다).
//! - 날(raw) 블록 밖: 울타리 코드(```` ``` ````·`~~~`), 블록 수식(`$$`), 빈 줄을 넘는 HTML 1~5형(`<!--`·`<?`·`<!X`·`<![CDATA[`·
//!   `<script|pre|style|textarea>`), 앞맺음(YAML `---`·TOML `+++`). 여는 줄 자체는 시작이 될 수 있다(두 파싱 모두 거기서 연다).
//!   줄 모양만으로는 정할 수 없는 두 가지를 해석 네 개(× 두 갈래)로 함께 따라가 **어느 하나라도 안이면** 시작으로 쓰지 않는다
//!   (보수적: 시작을 덜 고를 뿐 결과가 달라지지 않는다): ① 목록 항목이 열린 채 들여써(1~3칸) 연 날 블록은 항목 안일 수도
//!   있다(최상위 → 닫는 줄까지 / 항목 안 → 0열 글 줄에서 끝) ② `<태그` 줄이 HTML 6/7형 블록이면 빈 줄까지 그 안의 `$$`·
//!   ```` ``` ```` 는 HTML 글이다(6형 블록 태그는 늘, 7형은 최상위 문단 뒤가 아닐 때만 — 목록·인용·각주 안 문단 뒤 0열 줄은
//!   markdown-rs 가 컨테이너를 닫고 연다, 표 줄은 문단이 아니다).
//! - `---`·`+++` 로 시작하는 줄은 빼낸다(구간 맨 앞이면 앞맺음으로 읽히므로). 닫히지 않은 앞맺음 모양으로 시작하는 문서는
//!   markdown-rs 가 문서 전체를 다르게 읽어 한 구간으로 본다.
//!
//! 구간 끝도 안전한 시작 줄 바로 앞에서 자른다(그 줄 앞이 빈 줄이라 모든 블록이 닫혀 있다). 그래서 구간 텍스트를 파싱한 결과는
//! 그 구간 안 줄에 대해 전체 파싱과 같다(시험 `tests::segments_match_whole_parse`·`random_documents_match_whole_parse` — 무작위
//! 문서 15만 개로도 확인). 문서의 링크·각주 참조 정의(`[이름]: 주소`)는 구간 밖에 있어도 제목 글(`[이름]` → 참조)에 영향을
//! 주므로 모양만 모아(`[이름]: x`) 구간 앞(문서 처음 구간이면 뒤)에 붙여 파싱하고 위치를 되돌린다.
//!
//! 알려진 차이(markdown-rs 1.0.0 결함 — 전체 파싱이 규격과 다르게 읽고 구간 파싱은 규격대로 읽는다): 인용·목록·각주 안 문단에
//! 빈 줄 없이 이어진 표 구분 줄(`|---|`, 게으른 줄)이 있으면 그 뒤 HTML 1~5형 블록이 빈 줄에서 끝나고 인용 안 표가 표가 아니게
//! 된다. 또 markdown-rs 가 panic 하는 글(`a\n---\n---\nb\n===`)은 빈 결과로 넘긴다.
//!
//! 대비책(빈 줄이 오래 없는 문서 — 긴 목록·긴 표·빈 줄 없는 글): 안전한 시작이 [`MAX_EXTEND`] 줄 안에 없으면 **약한 경계**
//! (날 블록 밖 0열 ATX 제목 `#`)를 쓴다. HTML 6/7형 블록 안의 `#` 줄에서는 결과가 달라질 수 있지만 아주 드물다. 그것도 없으면
//! [`HARD_EXTEND`] 줄 안의 안전한 시작까지 넓히고, 그래도 없으면 억지 경계(0열 글 줄, [`HARD_STEP`] 줄마다)에서 자른다 — 그
//! 둘레 블록은 전체 파싱과 조금 다를 수 있다(예전에는 문서 끝까지 넓혀 같았지만 긴 목록 10만 줄이면 파싱이 10초였다).
//!
//! 줄은 `\n` 으로 센다(편집기 줄 번호와 같다). 홀로 선 `\r`(옛 맥 줄 끝)은 편집기처럼 보통 글자로 본다 — 미리보기 파싱
//! ([`crate::safe::parse`])이 공백으로 바꿔 읽으므로 이 표도 바꾼 글로 만든다([`crate::safe::lone_cr_to_space`], 바이트 자리는
//! 같다). 예전에는 그런 문서를 한 구간으로 봐 `\r` 하나로 구간 보기가 무력해졌다(10만 줄 통째 파싱 약 10초).

use std::ops::Range;

/// 안전한 시작을 찾아 뒤로(앞으로) 넓히는 최대 줄 수(넘으면 대비책).
pub const MAX_EXTEND: usize = 1500;

/// 멀리 있는 안전한 시작을 찾아 넓히는 최대 줄 수. 그 안에도 없으면 **억지 경계**([`HARD_STEP`] 줄마다 고른 0열 줄)에서 자른다 —
/// 빈 줄·제목 없는 긴 목록·긴 문단은 구간이 문서 끝까지 넓어져 markdown-rs 가 줄 수에 대해 몇 제곱으로 느렸다(`- a` 10만 줄
/// 약 10초, docs/93 재점검). 억지 경계에서 자르면 그 둘레 블록이 문서 전체 파싱과 조금 다를 수 있다(목록이 두 개로 보이는 정도).
pub const HARD_EXTEND: usize = 4 * MAX_EXTEND;

/// 억지 경계 간격(줄).
pub const HARD_STEP: usize = 256;

/// 파싱할 구간(줄·바이트, 끝은 들지 않음).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Segment {
    pub start_line: usize,
    pub end_line: usize,
    pub start_byte: usize,
    pub end_byte: usize,
}

impl Segment {
    pub fn lines(&self) -> Range<usize> {
        self.start_line..self.end_line
    }

    pub fn bytes(&self) -> Range<usize> {
        self.start_byte..self.end_byte
    }
}

/// 문서 한 판의 줄 처음·안전한 시작 줄 표(글이 바뀔 때만 다시 만든다).
#[derive(Clone, Debug, Default)]
pub struct SegmentIndex {
    /// 줄 처음 바이트(`\n` 기준, 줄 수만큼).
    starts: Vec<usize>,
    len: usize,
    /// 안전한 시작 줄(오름차순, 0 은 늘 든다).
    safe: Vec<u32>,
    /// 약한 경계(오름차순, 대비책).
    weak: Vec<u32>,
    /// 억지 경계(오름차순, 마지막 대비책 — [`HARD_EXTEND`]): 날 블록·HTML 블록 밖 0열 글 줄을 [`HARD_STEP`] 줄마다 하나.
    hard: Vec<u32>,
    /// 안전한 시작 중 목록 항목 표식 줄이 아닌 것(미리보기 창 — 빈 줄 뒤 목록 항목은 앞 목록에 이어질 수 있어 맨 위 블록이
    /// 갈린다. 각주 번호 구간 파싱은 [`Self::safe_starts`] 를 쓴다).
    safe_blocks: Vec<u32>,
    /// 문서의 링크·각주 참조 정의 모양 줄을 `[이름]: x` 꼴로 모은 것(구간 뒤에 덧붙인다 — 아래에서 정의된 `[이름]` 이 제목 글에서
    /// 참조로 읽히도록).
    defs: String,
    /// `defs` 에 든 정의의 원래 줄(미리보기 창이 진짜 주소를 가진 정의 줄을 옮겨 쓴다, [`crate::view_window`]).
    def_lines: Vec<u32>,
    /// 문서 끝에서 날 블록이 열린 채인가(그러면 문서 끝 구간 뒤에는 덧붙이지 않는다 — 덧붙인 글이 블록 안으로 들어가므로).
    open_at_end: bool,
    /// 큰 최상위 표(머리 줄, 끝 줄 — 끝은 들지 않음, 오름차순). 미리보기 창이 표 안 행 경계에서 자른다([`crate::view_window`]) —
    /// 표 안에는 빈 줄이 없어 안전한 시작이 없고, 표 파싱은 글보다 훨씬 느리다(2,000행 표 하나 1.2초).
    tables: Vec<(u32, u32)>,
}

/// 이보다 줄 수가 적은 표는 적지 않는다(행 경계에서 자를 일이 없다).
const TABLE_MIN_LINES: usize = 64;

/// 표 줄의 칸 수(GFM: 백슬래시로 감싸지 않은 `|` 로 나눈다, 맨 앞·맨 뒤 `|` 는 테두리).
fn table_cells(line: &str) -> usize {
    let t = line.trim_matches([' ', '\t', '\r']);
    let b = t.as_bytes();
    let mut pipes = 0usize;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 1,
            b'|' => pipes += 1,
            _ => {}
        }
        i += 1;
    }
    let lead = usize::from(t.starts_with('|'));
    let trail = usize::from(t.len() > 1 && t.ends_with('|') && !t.ends_with("\\|"));
    (pipes + 1).saturating_sub(lead + trail)
}

/// 날 블록(빈 줄을 넘는 블록) 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Raw {
    Fence { marker: u8, len: usize },
    Math { len: usize },
    Html { end: &'static str, ci: bool },
}

#[derive(Clone, Copy, Debug)]
struct Open {
    raw: Raw,
    indent: usize,
    /// 목록 항목이 열려 있을 때 들여써 연 것(항목 안일 수도 있다).
    item: bool,
}

/// 한 줄의 모양(한 번만 계산해 네 해석이 나눠 쓴다). 대부분의 줄(글)은 첫 글자만 보고 끝난다.
#[derive(Clone, Copy, Debug, Default)]
struct Shape {
    blank: bool,
    /// 앞 공백(탭이 끼면 4 이상).
    lead: usize,
    /// 0열(앞 공백·탭 없음).
    col0: bool,
    /// 날 블록을 여는 줄(그 줄에서 닫히지 않음).
    opens: Option<Open>,
    /// 목록 항목 표식·각주 정의(컨테이너를 연다).
    container_item: bool,
    /// 인용 표시 `>` 로 시작.
    quote: bool,
    /// ATX 제목·주제 구분선(문단이 아닌 한 줄 블록).
    leaf: bool,
    atx: bool,
    /// HTML 1~5형 블록 줄(그 줄에서 닫혀도).
    html15: bool,
    /// HTML 블록 태그 줄: 6형이면 6, 7형 모양(태그 하나로 끝남)이면 7, 아니면 0.
    tag: u8,
    /// GFM 표 구분 줄(앞줄에 `|` 가 있을 때만 — 표 머리 + 구분 줄).
    delim: bool,
}

/// 앞 공백 바이트 수. 앞 공백 사이에 탭이 있으면 4(탭은 다음 4칸 자리까지라 늘 들여쓴 코드 — 날 블록 여는·닫는 줄이 아니다).
fn lead(line: &str) -> usize {
    let n = line.bytes().take_while(|&b| b == b' ').count();
    if line.as_bytes().get(n) == Some(&b'\t') { n.max(4) } else { n }
}

fn run_of(s: &[u8], c: u8) -> usize {
    s.iter().take_while(|&&b| b == c).count()
}

fn find_ci(hay: &str, needle: &str) -> bool {
    hay.as_bytes().windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// `prev` = 바로 윗줄(표 구분 줄 판정에만 — 윗줄에 `|` 가 있어야 표다).
fn shape(line: &str, prev: &str) -> Shape {
    let b = line.as_bytes();
    let mut spaces = 0;
    while spaces < b.len() && b[spaces] == b' ' {
        spaces += 1;
    }
    let tab = spaces < b.len() && b[spaces] == b'\t';
    let lead = if tab { spaces.max(4) } else { spaces };
    let col0 = spaces == 0 && !tab;
    let mut k = spaces;
    while k < b.len() && matches!(b[k], b' ' | b'\t' | b'\r') {
        k += 1;
    }
    if k == b.len() {
        return Shape { blank: true, lead, col0, ..Shape::default() };
    }
    if lead >= 4 {
        return Shape { lead, col0, ..Shape::default() };
    }
    let first = b[spaces];
    // 글 줄(대부분): 첫 글자가 블록 표식이 될 수 없다
    if !matches!(first, b'`' | b'~' | b'$' | b'<' | b'-' | b'*' | b'+' | b'#' | b'>' | b'[' | b'|' | b'=' | b'_' | b':' | b'0'..=b'9') {
        return Shape { lead, col0, ..Shape::default() };
    }
    let rest = &line[spaces..];
    let atx = is_atx_heading(rest);
    Shape {
        blank: false,
        lead,
        col0,
        opens: opens(line),
        container_item: is_list_marker(line) || is_footnote_def(line),
        quote: first == b'>',
        leaf: atx || is_thematic(rest),
        atx,
        html15: first == b'<' && html_1to5(rest).is_some(),
        tag: if first == b'<' { html_tag(rest) } else { 0 },
        delim: matches!(first, b'|' | b'-' | b':') && is_table_delim(line) && prev.contains('|'),
    }
}

/// 이 줄이 날 블록을 여는가(여는 줄 안에서 닫히면 `None`).
fn opens(line: &str) -> Option<Open> {
    let indent = lead(line);
    if indent >= 4 {
        return None;
    }
    let rest = line[indent..].trim_end_matches('\r');
    let b = rest.as_bytes();
    let first = *b.first()?;
    match first {
        b'`' | b'~' => {
            let len = run_of(b, first);
            if len < 3 || (first == b'`' && rest[len..].contains('`')) {
                return None;
            }
            Some(Open { raw: Raw::Fence { marker: first, len }, indent, item: false })
        }
        b'$' => {
            let len = run_of(b, b'$');
            if len < 2 || rest[len..].contains('$') {
                return None;
            }
            Some(Open { raw: Raw::Math { len }, indent, item: false })
        }
        b'<' => {
            let (opener, raw) = html_1to5(rest)?;
            if closes_text(raw, &rest[opener..]) { None } else { Some(Open { raw, indent, item: false }) }
        }
        _ => None,
    }
}

/// HTML 1~5형 블록을 여는 글(들여쓰기를 걷어 낸 줄)이면 (여는 표식 길이, 끝 표식).
fn html_1to5(rest: &str) -> Option<(usize, Raw)> {
    let b = rest.as_bytes();
    let (opener, end, ci): (usize, &'static str, bool) = if rest.starts_with("<!--") {
        (4, "-->", false)
    } else if rest.starts_with("<?") {
        (2, "?>", false)
    } else if rest.starts_with("<![CDATA[") {
        (9, "]]>", false)
    } else if rest.len() > 2 && rest.starts_with("<!") && b[2].is_ascii_alphabetic() {
        (2, ">", false)
    } else {
        let name_len = b.iter().skip(1).take_while(|c| c.is_ascii_alphabetic()).count();
        let name = &b[1..1 + name_len];
        let end = ["script", "pre", "style", "textarea"].into_iter().find(|t| name.eq_ignore_ascii_case(t.as_bytes()))?;
        if !matches!(b.get(1 + name_len), None | Some(b' ' | b'\t' | b'>' | b'\r')) {
            return None;
        }
        let end = match end {
            "script" => "</script>",
            "pre" => "</pre>",
            "style" => "</style>",
            _ => "</textarea>",
        };
        (1 + name_len, end, true)
    };
    Some((opener, Raw::Html { end, ci }))
}

fn closes_text(raw: Raw, text: &str) -> bool {
    match raw {
        Raw::Html { end, ci: true } => find_ci(text, end),
        Raw::Html { end, ci: false } => text.contains(end),
        _ => false,
    }
}

/// 열린 날 블록이 이 줄에서 닫히는가(닫는 줄은 블록 안이다).
fn closes(open: &Open, line: &str) -> bool {
    let (marker, len) = match open.raw {
        Raw::Fence { marker, len } => (marker, len),
        Raw::Math { len } => (b'$', len),
        raw => return closes_text(raw, line),
    };
    let indent = lead(line);
    if indent >= 4 {
        return false;
    }
    let rest = line[indent..].trim_end_matches(['\r', ' ', '\t']).as_bytes();
    let run = run_of(rest, marker);
    run >= len && run == rest.len()
}

/// HTML 6형(블록 태그 — 문단을 끊는다) 이름.
const HTML_BLOCK_TAGS: &[&str] = &[
    "address", "article", "aside", "base", "basefont", "blockquote", "body", "caption", "center", "col", "colgroup", "dd", "details",
    "dialog", "dir", "div", "dl", "dt", "fieldset", "figcaption", "figure", "footer", "form", "frame", "frameset", "h1", "h2", "h3",
    "h4", "h5", "h6", "head", "header", "hr", "html", "iframe", "legend", "li", "link", "main", "menu", "menuitem", "nav", "noframes",
    "ol", "optgroup", "option", "p", "param", "search", "section", "summary", "table", "tbody", "td", "tfoot", "th", "thead", "title",
    "tr", "track", "ul",
];

/// `<태그`·`</태그` 줄(들여쓰기를 걷어 낸 글): 6형 블록 태그면 6, 태그 하나로 끝나는 7형 모양이면 7, 아니면 0.
fn html_tag(rest: &str) -> u8 {
    let rest = rest.trim_end_matches(['\r', ' ', '\t']);
    let b = rest.as_bytes();
    let at = if b.get(1) == Some(&b'/') { 2 } else { 1 };
    let name_len = b.iter().skip(at).take_while(|c| c.is_ascii_alphanumeric() || **c == b'-').count();
    if name_len == 0 || !b[at].is_ascii_alphabetic() {
        return 0;
    }
    let name = &b[at..at + name_len];
    let after = b.get(at + name_len).copied();
    if HTML_BLOCK_TAGS.iter().any(|t| name.eq_ignore_ascii_case(t.as_bytes())) && matches!(after, None | Some(b' ' | b'\t' | b'>' | b'/')) {
        return 6;
    }
    if rest.ends_with('>') { 7 } else { 0 }
}

/// GFM 표 구분 줄(`|---|:--:|` — `|`·`-`·`:`·공백만, `-` 가 하나 이상).
fn is_table_delim(line: &str) -> bool {
    let t = line.trim_matches([' ', '\t', '\r']);
    lead(line) < 4 && t.contains('-') && t.bytes().all(|c| matches!(c, b'|' | b'-' | b':' | b' ' | b'\t'))
}

/// 주제 구분선·밑줄(`---`·`***`·`___`·`===`, 사이 공백 허용, 셋 이상).
fn is_thematic(rest: &str) -> bool {
    let mut it = rest.bytes().filter(|c| !matches!(c, b' ' | b'\t' | b'\r'));
    let Some(first) = it.next() else { return false };
    let mut n = 1;
    for c in it {
        if c != first {
            return false;
        }
        n += 1;
    }
    n >= 3 && matches!(first, b'-' | b'*' | b'_' | b'=')
}

/// 날 블록 한 해석. `items` 가 참이면 목록 항목이 열린 채 들여써 연 날 블록이 0열 글 줄에서 끝난다(항목 안 해석).
/// `html` 이 참이면 HTML 6/7형 블록을 따라 빈 줄까지 여는 줄을 무시한다(그 안의 `$$`·```` ``` ````는 HTML 글이다).
/// 어느 쪽이 맞는지는 줄만 보고 알 수 없어 네 해석을 함께 돌린다.
struct RawScan {
    open: Option<Open>,
    items: bool,
    html: bool,
    in_html: bool,
    /// 이 해석에서 목록 항목이 열려 있을 수 있는가(해석마다 '안' 이 달라 따로 센다).
    in_list: bool,
    prev_blank: bool,
    /// 앞줄이 문단(HTML 7형이 끊지 못한다)인가.
    para: bool,
    /// 그 문단이 최상위인가(목록·인용 안 문단 뒤 0열 줄은 markdown-rs 가 컨테이너를 닫고 HTML 7형을 연다 — 시험으로 확인).
    para_top: bool,
    /// 표 안인가(GFM 표 줄은 문단이 아니다 — 표 뒤 HTML 7형은 열린다).
    in_table: bool,
}

impl RawScan {
    fn new(items: bool, html: bool) -> Self {
        Self { open: None, items, html, in_html: false, in_list: false, prev_blank: false, para: false, para_top: false, in_table: false }
    }

    /// 이 줄이 날 블록 안인가(여는 줄은 안이 아니다, 닫는 줄은 안).
    fn step(&mut self, line: &str, s: &Shape) -> bool {
        // HTML 6/7형 블록 안 줄은 목록 표식이 아니다
        let html_content = self.in_html;
        let inside = self.inside(line, s);
        if !inside && !html_content {
            // 0열의 다른 블록(날 블록·HTML·제목·구분선·인용)은 게으른 이어짐이 될 수 없어 목록을 닫는다
            let block = self.open.is_some() || self.in_html || s.leaf || s.html15 || (s.quote && s.col0);
            if s.container_item {
                self.in_list = true;
            } else if !s.blank && s.col0 && (self.prev_blank || block) {
                self.in_list = false;
            }
        }
        self.prev_blank = s.blank;
        inside
    }

    fn inside(&mut self, line: &str, s: &Shape) -> bool {
        if let Some(open) = self.open {
            // 항목 안 해석: 0열 글 줄은 닫는 표시(```` ``` ````)여도 항목을 먼저 끝낸다(날 블록은 게으른 이어짐이 없다 — 그 줄은
            // 최상위에서 새로 연다. `\r` 섞은 무작위 문서로 찾았다)
            let ends_item = self.items && open.item && !s.blank && s.col0;
            if !ends_item && closes(&open, line) {
                self.open = None;
                self.para = false;
                return true;
            }
            if !ends_item {
                self.para = false;
                return true;
            }
            self.open = None;
        }
        if self.in_html {
            self.in_html = !s.blank;
            self.para = false;
            return false;
        }
        self.open = s.opens.map(|o| Open { item: self.in_list && o.indent > 0, ..o });
        let after_para = self.para && self.para_top;
        self.in_html = self.open.is_none() && self.html && (s.tag == 6 || (s.tag == 7 && !after_para));
        // 다음 줄을 위해: 이 줄이 문단(이나 문단 이어짐)인가 — 빈 줄·날 블록 여는 줄·HTML·제목·구분선·문단 밖 들여쓴 코드는 아니다
        let was_para = self.para;
        let mut para = !(s.blank || self.open.is_some() || self.in_html || s.leaf || s.html15 || (s.lead >= 4 && !was_para && !self.in_list));
        if was_para && s.delim {
            self.in_table = true;
            para = false;
        } else if self.in_table {
            // 표 줄은 빈 줄·다른 블록까지 이어진다
            self.in_table = para;
            para = false;
        }
        self.para = para;
        // 목록 항목·인용 줄은 문단을 끊고 컨테이너 문단을 연다
        let container = s.quote || s.container_item;
        self.para_top = if container { false } else if was_para { self.para_top } else { s.col0 };
        false
    }
}

/// 각주 정의 줄(`[^이름]:` — 목록 항목처럼 들여쓴 이어짐을 갖는 컨테이너).
fn is_footnote_def(line: &str) -> bool {
    lead(line) < 4 && line.trim_start_matches(' ').starts_with("[^") && line.contains("]:")
}

/// 목록 항목 표식 줄(들여쓰기 3칸까지, `-`·`*`·`+` 또는 숫자 + `.`·`)` 뒤 공백·줄 끝).
fn is_list_marker(line: &str) -> bool {
    let indent = lead(line);
    if indent >= 4 {
        return false;
    }
    let b = line[indent..].trim_end_matches('\r').as_bytes();
    let after = match b.first() {
        Some(b'-' | b'*' | b'+') => 1,
        Some(c) if c.is_ascii_digit() => {
            let d = b.iter().take_while(|c| c.is_ascii_digit()).count();
            if d > 9 || !matches!(b.get(d), Some(b'.' | b')')) {
                return false;
            }
            d + 1
        }
        _ => return false,
    };
    matches!(b.get(after), None | Some(b' ' | b'\t'))
}

/// 앞맺음이 차지한 줄 수(YAML `---` … `---`/`...`, TOML `+++` … `+++`, 닫는 줄이 없으면 0).
fn front_matter_lines(text: &str) -> usize {
    let mut it = text.split('\n').map(|l| l.trim_end_matches(['\r', ' ', '\t']));
    let close: &[&str] = match it.next() {
        Some("---") => &["---", "..."],
        Some("+++") => &["+++"],
        _ => return 0,
    };
    it.position(|l| close.contains(&l)).map_or(0, |i| i + 2)
}

/// 참조 정의 모양 줄(`[이름]:` — 인용 표시 `>`·들여쓰기 3칸까지 걷어 냄)의 `[이름]`.
fn def_label(line: &str) -> Option<&str> {
    let t = line.trim_start_matches(|c: char| c == '>' || c == ' ');
    if lead(line) >= 4 || !t.starts_with('[') {
        return None;
    }
    let close = t.find("]:")?;
    let label = &t[..close + 1];
    (label.len() > 2 && label.len() <= 1000 && !label[1..close].contains(['[', ']'])).then_some(label)
}

fn is_atx_heading(line: &str) -> bool {
    let b = line.as_bytes();
    let n = run_of(b, b'#');
    (1..=6).contains(&n) && matches!(b.get(n), None | Some(b' ' | b'\t' | b'\r'))
}

impl SegmentIndex {
    /// 문서를 한 번 훑어 표를 만든다.
    pub fn new(text: &str) -> Self {
        // 홀로 선 `\r` 은 미리보기 파싱처럼 공백으로(줄 수·바이트 자리는 그대로 — `\n` 기준)
        let neutral = crate::safe::lone_cr_to_space(text);
        let text: &str = &neutral;
        let mut starts = Vec::with_capacity(text.len() / 48 + 1);
        starts.push(0);
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        let n = starts.len();
        let line = |i: usize| {
            let end = if i + 1 < n { starts[i + 1] - 1 } else { text.len() };
            &text[starts[i]..end]
        };
        let fm = front_matter_lines(text);
        // 닫히지 않은 앞맺음 모양(`---`·`+++` 로 시작)은 markdown-rs 가 문서 전체를 다르게 읽는다(뒤의 각주 정의가 링크 정의가
        // 되는 것을 시험으로 확인) → 한 구간
        let open_fm = fm == 0 && matches!(line(0).trim_end_matches(['\r', ' ', '\t']), "---" | "+++");
        if open_fm {
            return Self { starts, len: text.len(), safe: vec![0], weak: Vec::new(), hard: Vec::new(), safe_blocks: vec![0], defs: String::new(), def_lines: Vec::new(), open_at_end: true, tables: Vec::new() };
        }
        let mut scans = [RawScan::new(false, false), RawScan::new(true, false), RawScan::new(false, true), RawScan::new(true, true)];
        let mut safe = vec![0u32];
        let mut safe_blocks = vec![0u32];
        let mut weak = Vec::new();
        let mut hard: Vec<u32> = Vec::new();
        let mut prev_blank = false;
        let (mut defs, mut prev_def, mut prev_atx, mut seen) = (String::new(), false, false, std::collections::HashSet::new());
        // 앞줄이 날 블록을 닫은 줄인가(모든 해석에서 날 블록 안이었고 닫힘 — 닫는 울타리 뒤 줄은 새 블록이라 정의가 올 수 있다)
        let mut prev_closed = false;
        let mut def_lines = Vec::new();
        // 열린 최상위 표의 머리 줄. 표는 빈 줄이나 다른 블록(제목·울타리·인용·목록·HTML)에서 끝난다 — 0열 글 줄은 `|` 가 없어도 행이다
        let (mut tables, mut table): (Vec<(u32, u32)>, Option<usize>) = (Vec::new(), None);
        let close_table = |table: &mut Option<usize>, end: usize, tables: &mut Vec<(u32, u32)>| {
            if let Some(h) = table.take()
                && end - h >= TABLE_MIN_LINES
            {
                tables.push((h as u32, end as u32));
            }
        };
        for i in 0..n {
            let l = line(i);
            let s = shape(l, if i > 0 { line(i - 1) } else { "" });
            let blank = s.blank;
            // 네 해석 모두 차례로 돌린다(한쪽이 먼저 끝나도 다른 쪽 상태는 이어 간다). 앞맺음 안은 건너뛴다
            let mut in_raw = false;
            let mut all_raw = i >= fm;
            // 어느 해석에서든 HTML 6/7형 블록 안 줄이면 약한 경계(제목)로 쓰지 않는다(그 `#` 줄은 HTML 글이다)
            let in_html = scans.iter().any(|s| s.in_html);
            if i >= fm {
                for scan in &mut scans {
                    let r = scan.step(l, &s);
                    in_raw |= r;
                    all_raw &= r;
                }
            }
            let inside = i < fm || in_raw;
            let row = !inside && !blank && s.col0 && !s.leaf && s.opens.is_none() && !s.quote && !s.container_item && !s.html15 && s.tag == 0;
            if table.is_some() && !row {
                close_table(&mut table, i, &mut tables);
            }
            // 표 시작: 머리 줄이 빈 줄 뒤 0열 `|` 줄(= 방금 넣은 안전한 시작)이고 이 줄이 칸 수가 같은 구분 줄
            if table.is_none() && i > 0 && !inside && s.delim && l.starts_with(['|', '-', ':']) && safe_blocks.last() == Some(&(i as u32 - 1)) {
                let head = line(i - 1);
                if head.starts_with('|') && table_cells(head) == table_cells(l) {
                    table = Some(i - 1);
                }
            }
            if i > 0 && !inside && !blank && !l.starts_with([' ', '\t']) && !l.starts_with("---") && !l.starts_with("+++") {
                if prev_blank {
                    safe.push(i as u32);
                    if !is_list_marker(l) {
                        safe_blocks.push(i as u32);
                    }
                } else if s.atx && !in_html {
                    weak.push(i as u32);
                }
                if !in_html && hard.last().is_none_or(|&h| i - h as usize >= HARD_STEP) {
                    hard.push(i as u32);
                }
            }
            // 정의는 블록 처음에만 온다(문단을 끊지 못한다): 빈 줄·다른 정의·ATX 제목·닫힌 날 블록 뒤 또는 첫 줄
            let def = if inside || blank || !l.trim_start_matches([' ', '>']).starts_with('[') { None } else { def_label(l) };
            if let Some(label) = def
                && (i == 0 || i == fm || prev_blank || prev_def || prev_atx || prev_closed)
                && seen.insert(label.to_string())
            {
                defs.push_str(label);
                // 각주 정의 뒤 줄은 그 정의의 게으른 이어짐이 되므로 빈 줄로 띄운다
                defs.push_str(": x\n\n");
                def_lines.push(i as u32);
            }
            prev_def = def.is_some();
            prev_atx = s.atx;
            prev_blank = blank;
            prev_closed = all_raw && scans.iter().all(|s| s.open.is_none() && !s.in_html);
        }
        close_table(&mut table, n, &mut tables);
        let open_at_end = scans.iter().any(|s| s.open.is_some());
        Self { starts, len: text.len(), safe, weak, hard, safe_blocks, defs, def_lines, open_at_end, tables }
    }

    /// 참조 정의 줄들(문서 차례, 이름마다 처음 것만).
    pub fn def_lines(&self) -> &[u32] {
        &self.def_lines
    }

    /// 문서 끝에서 날 블록이 열린 채인가(그 뒤에 글을 덧붙이면 블록 안으로 들어간다).
    pub fn open_at_end(&self) -> bool {
        self.open_at_end
    }

    /// 바이트 자리 → 줄(0부터).
    pub fn line_of_byte(&self, byte: usize) -> usize {
        self.starts.partition_point(|&s| s <= byte).saturating_sub(1)
    }

    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// 안전한 시작 줄들(오름차순, 시험·진단용).
    pub fn safe_starts(&self) -> &[u32] {
        &self.safe
    }

    /// 약한 경계들(오름차순).
    pub fn weak_starts(&self) -> &[u32] {
        &self.weak
    }

    fn byte_of(&self, line: usize) -> usize {
        self.starts.get(line).copied().unwrap_or(self.len)
    }

    fn make(&self, start: usize, end: usize) -> Segment {
        Segment { start_line: start, end_line: end, start_byte: self.byte_of(start), end_byte: self.byte_of(end) }
    }

    /// 줄 범위(끝은 들지 않음, 문서 밖은 자름)의 바이트 범위.
    pub fn byte_range(&self, lines: Range<usize>) -> Range<usize> {
        let n = self.line_count();
        self.byte_of(lines.start.min(n))..self.byte_of(lines.end.min(n))
    }

    /// 줄 `line` 이 큰 표의 본문 행(머리·구분 줄 뒤)이면 그 표의 (머리 줄, 끝 줄).
    pub fn table_row_at(&self, line: usize) -> Option<(usize, usize)> {
        let i = self.tables.partition_point(|&(h, _)| (h as usize) <= line).checked_sub(1)?;
        let (h, e) = (self.tables[i].0 as usize, self.tables[i].1 as usize);
        (line >= h + 2 && line < e).then_some((h, e))
    }

    /// 줄 범위 그대로의 구간(경계가 안전한지는 부르는 쪽이 안다 — 표 행 경계).
    pub fn lines_segment(&self, lines: Range<usize>) -> Segment {
        let n = self.line_count();
        self.make(lines.start.min(n), lines.end.min(n))
    }

    /// 문서 전체.
    pub fn whole(&self) -> Segment {
        self.make(0, self.line_count())
    }

    /// `[a, b]` 줄 사이 경계 중 가장 큰 것(`from_back`) 또는 가장 작은 것.
    fn pick(list: &[u32], a: usize, b: usize, from_back: bool) -> Option<usize> {
        if a > b {
            return None;
        }
        let lo = list.partition_point(|&x| (x as usize) < a);
        let hi = list.partition_point(|&x| (x as usize) <= b);
        let s = &list[lo..hi];
        (if from_back { s.last() } else { s.first() }).map(|&x| x as usize)
    }

    /// 보이는 줄 `visible` 위아래로 `margin` 줄씩 넓힌 뒤 안전한 경계로 맞춘 구간(실시간 미리보기 — 꾸밈·위젯은 목록 항목 줄에서
    /// 잘라도 같다). 보이는 줄은 늘 든다.
    pub fn segment_for(&self, visible: Range<usize>, margin: usize) -> Segment {
        self.segment_in(&self.safe, visible, margin)
    }

    /// 보이는 줄 `visible` 위아래로 `margin` 줄씩 넓힌 뒤 **맨 위 블록**도 문서 전체와 같게 자를 경계(목록 항목 줄에서는 자르지
    /// 않는다 — 미리보기 창)로 맞춘 구간. 보이는 줄은 늘 든다(대비책이 다 실패해도 멀리까지 넓힐 뿐 줄이지 않는다).
    pub fn block_segment_for(&self, visible: Range<usize>, margin: usize) -> Segment {
        self.segment_in(&self.safe_blocks, visible, margin)
    }

    fn segment_in(&self, safe: &[u32], visible: Range<usize>, margin: usize) -> Segment {
        let n = self.line_count();
        let vis_start = visible.start.min(n.saturating_sub(1));
        let vis_end = visible.end.clamp(vis_start + 1, n);
        let want_start = vis_start.saturating_sub(margin);
        let want_end = (vis_end + margin).min(n);
        // 시작: 원하는 자리 앞(가까운 것) → 원하는 자리와 보이는 줄 사이 → 약한 경계 → 멀리 있는 안전한 시작(문서 처음)
        // — 그것이 [`HARD_EXTEND`] 줄보다 멀면 억지 경계. 억지 경계도 **원하는 자리 앞의 것부터** 본다(재점검 4, 2026-11-15):
        // 예전에는 보이는 줄에 가장 가까운 것을 골라 여유 줄(`margin`)이 사라졌다 — 방금 만든 구간이 「여유가 모자란다」로
        // 판정돼(`ViewWindow::covers`) 스크롤할 때마다 구간을 다시 만들었다
        let start = Self::pick(safe, want_start.saturating_sub(MAX_EXTEND), want_start, true)
            .or_else(|| Self::pick(safe, want_start, vis_start, false))
            .or_else(|| Self::pick(&self.weak, want_start.saturating_sub(MAX_EXTEND), vis_start, true))
            .unwrap_or_else(|| {
                let far = Self::pick(safe, 0, want_start, true).unwrap_or(0);
                if want_start - far > HARD_EXTEND {
                    Self::pick(&self.hard, want_start.saturating_sub(MAX_EXTEND), want_start, true)
                        .or_else(|| Self::pick(&self.hard, want_start + 1, vis_start, false))
                        .unwrap_or(far)
                } else {
                    far
                }
            });
        // 끝(그 줄 앞에서 자름): 원하는 자리가 문서 끝이면 문서 끝(문서 끝은 늘 안전하다 — 예전에는 그 앞 마지막 경계에서 잘라 문서
        // 끝 블록이 구간에 들지 않았다) → 원하는 자리 뒤(가까운 것) → 보이는 줄과 원하는 자리 사이 → 약한 경계 → 멀리 → 문서 끝
        let end = if want_end >= n { Some(n) } else { None }
            .or_else(|| Self::pick(safe, want_end, want_end + MAX_EXTEND, false))
            .or_else(|| Self::pick(safe, vis_end, want_end, true))
            .or_else(|| Self::pick(&self.weak, vis_end, want_end + MAX_EXTEND, false))
            .or_else(|| {
                let far = Self::pick(safe, want_end, n, false).unwrap_or(n);
                if far - want_end > HARD_EXTEND {
                    // 끝도 원하는 자리 뒤의 것부터(여유 줄을 지킨다), 없을 때만 보이는 줄과 원하는 자리 사이의 가장 먼 것
                    Self::pick(&self.hard, want_end, want_end + MAX_EXTEND, false)
                        .or_else(|| Self::pick(&self.hard, vis_end + 1, want_end.saturating_sub(1), true))
                        .or(Some(far))
                } else {

                    Some(far)
                }
            })
            .filter(|&e| e > start)
            .unwrap_or(n);
        self.make(start, end)
    }
}

/// 구간 글에 구간 밖 참조 정의 모양(`[이름]: x`)을 붙인 파싱 원문과, 원문 안에서 구간 글이
/// 시작하는 바이트(붙인 정의 뒤). 구간 글은 `원문[앞 바이트..앞 바이트 + 구간 길이]`. 각주 번호 구간 파싱([`crate::footnote`])이 쓴다.
pub fn segment_source<'a>(text: &'a str, index: &SegmentIndex, seg: &Segment) -> (std::borrow::Cow<'a, str>, usize) {
    let end = seg.end_byte.min(text.len());
    let start = seg.start_byte.min(end);
    // 홀로 선 `\r` 은 붙이기 전에 공백으로(문서 끝 `\r` 뒤에 `\n` 을 붙이면 CRLF 가 되어 문서 전체 파싱과 달라진다)
    let slice = crate::safe::lone_cr_to_space(text.get(start..end).unwrap_or(""));
    if index.defs.is_empty() || (seg.start_line == 0 && seg.end_line >= index.line_count()) {
        (slice, 0)
    } else if seg.start_line > 0 {
        (std::borrow::Cow::Owned(format!("{}\n{slice}", index.defs)), index.defs.len() + 1)
    } else {
        (std::borrow::Cow::Owned(format!("{slice}\n\n{}", index.defs)), 0)
    }
}

/// 실시간 미리보기 구간 하나를 파싱한 결과(위치는 **문서** 기준 바이트·줄, 2026-11-08 부활).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveScan {
    /// 꾸밈 범위(앞에서부터).
    pub marks: Vec<(Range<usize>, crate::livemark::Mark)>,
    /// 감출 표기와 드러내기 그룹(시작 순서, `livemark::Conceal`).
    pub conceals: Vec<crate::livemark::Conceal>,
    /// 위젯 자리(줄 순서).
    pub blocks: Vec<crate::liveblock::LiveBlock>,
    /// 문장 속 수식 자리와 LaTeX.
    pub inline_math: Vec<(Range<usize>, String)>,
}

/// `text`(문서 전체)의 `seg` 구간만 한 번 파싱해 꾸밈·위젯·문장 속 수식을 뽑는다. `seg` 가 문서 전체면
/// [`crate::livemark::live_marks`](`caret_line = None`)·[`crate::liveblock::live_blocks`]·[`crate::liveblock::live_inline_math`] 와 같다.
/// 구간 밖 참조 정의를 붙이는 규칙은 [`segment_source`] 와 같다.
pub fn scan_segment(text: &str, index: &SegmentIndex, seg: &Segment) -> LiveScan {
    use crate::liveblock::{LiveBlock, blocks_of, inline_math_of};
    use crate::livemark::{Conceal, marks_and_conceals};
    let end = seg.end_byte.min(text.len());
    let start = seg.start_byte.min(end);
    if text.get(start..end).is_none() {
        return LiveScan::default();
    }
    let (src, pre_bytes) = segment_source(text, index, seg);
    let pre_lines = src[..pre_bytes].matches('\n').count();
    // markdown-rs 1.0.0 은 어떤 글에서 panic 한다 — 꾸밈은 없어도 그만이라 앱이 죽지 않게 가둔다(`safe`)
    let Some(root) = crate::safe::parse(&src) else { return LiveScan::default() };
    // 붙인 정의에서 나온 것은 버리고 문서 위치로 되돌린다
    let (lo, hi) = (pre_bytes, pre_bytes + (end - start));
    let nlines = seg.end_line - seg.start_line;
    let inside = |r: &Range<usize>| r.start >= lo && r.end <= hi;
    let shift = |r: Range<usize>| r.start - lo + start..r.end - lo + start;
    let (marks, conceals) = marks_and_conceals(&root, &src);
    let mut marks: Vec<_> = marks.into_iter().filter(|(r, _)| inside(r)).map(|(r, m)| (shift(r), m)).collect();
    marks.sort_by_key(|(r, _)| (r.start, r.end));
    let mut conceals: Vec<Conceal> = conceals
        .into_iter()
        .filter(|c| inside(&c.range))
        .map(|c| Conceal { range: shift(c.range), group: shift(c.group.start.max(lo)..c.group.end.min(hi)), kind: c.kind })
        .collect();
    conceals.sort_by_key(|c| (c.range.start, c.range.end));
    LiveScan {
        marks,
        conceals,
        blocks: blocks_of(&root, &src)
            .into_iter()
            .filter(|b| b.first_line >= pre_lines && b.first_line < pre_lines + nlines.max(1))
            .map(|b| LiveBlock { first_line: b.first_line - pre_lines + seg.start_line, last_line: b.last_line - pre_lines + seg.start_line, ..b })
            .collect(),
        inline_math: inline_math_of(&root, &src).into_iter().filter(|(r, _)| inside(r)).map(|(r, t)| (shift(r), t)).collect(),
    }
}

impl LiveScan {
    /// 다른 판의 결과 중 `keep` 줄 범위 안에 있고 `seg` 밖인 것을 이 결과에 더한다(스크롤로 구간이 바뀌어도 앞서 본 곳이
    /// 깜빡이지 않게 — 같은 글 판일 때만 부를 것). 결과는 다시 정렬한다.
    pub fn merge_outside(&mut self, other: &LiveScan, seg: &Segment, keep_bytes: Range<usize>, keep_lines: Range<usize>) {
        let out_b = |r: &Range<usize>| (r.end <= seg.start_byte || r.start >= seg.end_byte) && r.start >= keep_bytes.start && r.end <= keep_bytes.end;
        self.marks.extend(other.marks.iter().filter(|(r, _)| out_b(r)).cloned());
        self.marks.sort_by_key(|(r, _)| (r.start, r.end));
        self.conceals.extend(other.conceals.iter().filter(|c| out_b(&c.range)).cloned());
        self.conceals.sort_by_key(|c| (c.range.start, c.range.end));
        self.inline_math.extend(other.inline_math.iter().filter(|(r, _)| out_b(r)).cloned());
        self.inline_math.sort_by_key(|(r, _)| r.start);
        self.blocks.extend(
            other
                .blocks
                .iter()
                .filter(|b| (b.last_line < seg.start_line || b.first_line >= seg.end_line) && b.first_line >= keep_lines.start && b.last_line < keep_lines.end)
                .cloned(),
        );
        self.blocks.sort_by_key(|b| b.first_line);
    }
}

#[cfg(test)]
#[path = "segment_tests.rs"]
pub(crate) mod tests;
