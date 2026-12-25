//! 파싱 전 깊이 검사(docs/93 M1): 너무 깊게 겹친 글은 markdown-rs 에 넘기지 않는다.
//!
//! markdown-rs 1.0.0 은 깊은 중첩에서 스택을 넘치거나(블록 인용 `>` 1만 개, `*a ` 1만 번 → 스택 넘침 = 프로세스 종료,
//! `catch_unwind` 로 못 잡는다) 몇 제곱으로 느려진다(들여쓴 목록 500단계 ≈ 1초, 2천 단계 60초+). 그래서 파싱 앞에서 선형
//! 스캔으로 겹침 깊이를 어림하고 [`MAX_NESTING`] 을 넘으면 파싱 대신 원문 보기(코드 블록 하나, [`plain_root`])로 떨어뜨린다.
//!
//! 어림은 넉넉하게(실제보다 크게) 센다 — 넘으면 거절이므로 공격 글을 놓치지 않는 쪽:
//! - **블록 겹침**(줄마다): 줄 머리의 `>`·목록 표시(`-`·`*`·`+`·`1.`·`1)`)·각주 정의 `[^…]:` 개수 + 그 줄 앞 들여쓰기 칸 / 2.
//!   각주 정의 뒤에 이어지는 표시도 센다(`[^a]: > > …`·`[^a]: [^b]: …`, 재점검 2026-11-15). 줄 끝은 `\n`·`\r\n`·`\r`.
//!   울타리 코드 안에서도 센다(울타리 판단이 틀리면 우회되므로 — 코드 안 `>>>…` 64개는 드물다).
//!
//! 재점검(2026-11-15)에서 markdown-rs 1.0.0 을 1MB 스택(디버그·릴리스)으로 직접 돌려 본 결과, 스택을 넘긴 글은 모두 위 두
//! 셈이 잡는 겹침(인용·목록·각주 정의·강조·링크·그림·취소선, 표 칸·제목 안 강조 포함)이었다. 링크 텍스트 `[[[…`(닫히지 않음)·
//! HTML 블록·각주 참조·참조 정의·자동 링크·백틱·수식·표는 넘치지 않는다(정의 목록은 markdown-rs 에 없다). 다만 markdown-rs 는
//! 블록·구분 기호 수에 대해 대체로 몇 제곱으로 느려(같은 줄 10만 개 ≈ 10초) 수백 KB 글은 배경 파싱이 수 초 걸린다 — 이 검사의 몫이 아니다.
//! - **줄 안 겹침**(한 문단 = 빈 줄·목록·인용·제목·표 줄까지 한 덩어리): 종류(`[`·`*`·`_`·`~`)마다 min(그 자리에 열린 수, 뒤에 올 닫는 수)의 합.
//!   `~` 는 `~~` 이상만(앱은 홑 `~` 를 취소선으로 보지 않는다). 울타리 코드 안은 빼고 [`MAX_NESTING`] 과, 울타리를 무시한 셈은 [`MAX_INLINE_RAW`] 와 견준다(울타리 우회 막기).
//!
//! - **한 문단 안 비용**(재점검 2, 2026-11-15): 문단 하나 안에서는 구간으로 자를 수 없어 markdown-rs 가 제곱으로 느린 모양을 따로
//!   어림한다 — 닫히지 않은 괄호 제목([`paren_title_cost`]), 닫히지 않은 HTML 주석·처리 명령·CDATA·선언([`html_open_cost`]), 한
//!   문단 안 강조·링크 구분 기호 줄기 수([`MAX_PARA_RUNS`]). 링크·그림·참조·자동 링크·HTML 태그·백틱·수식·엔티티는 한 문단 1만 번에도
//!   0.2초 안팎이었다(릴리스 측정).
//!
//! - **한 문단의 경계**(재점검 4, 2026-11-15): 한 문단 안 셈은 [`Paragraphs`] 가 한다 — 문단이 **확실히** 끊기는 줄에서만 0 으로
//!   되돌리고, 믿을 수 있는 울타리(0열에서 연 ```` ``` ````·`~~~`) 안만 건너뛴다. 예전에는 줄 머리 모양만 보고 되돌려 `#x …`·
//!   `|…`·`2. …`·울타리가 아닌 ```` ``` ```` 뒤의 글이 통과했다(한 문단 강조 2만 개 = 10~12초). 줄기로 세는 것은 닫을 수 있는 강조와
//!   링크가 될 수 있는 대괄호뿐이고([`line_marks`]), 그 밖의 대괄호는 [`MAX_PARA_BRACKETS`], 세지 않는 강조 표시까지 합친 수는
//!   [`MAX_PARA_MARKS`] 로 본다. 표의 행에서는 끊지 않는다(그 표가 정말 표인지 줄 모양으로는 알 수 없다).
//! - **검사 자체의 비용**(재점검 4): 모든 셈은 글 길이에 선형이고 재귀하지 않는다(시험 `the_guard_itself_is_linear` — 몇 MB 한 줄,
//!   표시가 수백만 번 이어진 줄). 규칙이 실제 파싱과 어긋나지 않는지는 시험 `paragraph_cuts_never_fall_inside_a_real_paragraph`
//!   가 무작위 글을 markdown-rs 로 파싱해 견준다.
//!
//! 포크 TextView 도 같은 검사를 한다(`forks/gpui-component/crates/base/src/text/lumi_safe_parse.rs` — 같은 규칙의 사본,
//! 두 결과가 같은지는 앱 시험 `depth_guard_matches_fork` 가 본다).

use markdown::mdast::{Code, Node, Root};
use markdown::unist::Position;

/// 블록·줄 안 겹침 상한. 보통 문서는 10단계도 드물다. 64단계 들여쓴 목록 파싱은 수 ms.
pub const MAX_NESTING: usize = 64;

/// 울타리 코드를 무시하고 센 줄 안 겹침 상한(울타리 판단을 속이는 글 대비). markdown-rs 는 수천 단계에서 넘친다.
pub const MAX_INLINE_RAW: usize = 600;

/// 닫히지 않은 괄호 제목 훑기 비용 상한(바이트, [`paren_title_cost`]). markdown-rs 는 대략 초당 7천만 바이트를 훑는다 — 0.1초 남짓.
pub const MAX_TITLE_SCAN: u64 = 8_000_000;

/// 한 문단 안 강조·링크 구분 기호 줄기 상한([`scan`] 의 `runs`, 재점검 2). markdown-rs 1.0.0 은 한 문단 안 강조·링크·각주 참조
/// 수에 대해 제곱으로 느리다(`*a* ` 1만 번 39KB 1.5~2.6초·2만 번 12초, `[a](b) ` 2만 번 5초, 인용 줄로 나눠도 같다 — 릴리스).
/// 빈 줄로 나눈 문단·목록 항목·제목·표 줄은 따로라 느리지 않다. 1만이면 0.5초 남짓.
///
/// 무엇을 세는가(재점검 4, 릴리스 실측 — [`line_marks`]): 느린 것은 **짝이 맞는** 강조다. 닫을 수 있는 줄기(앞이 공백이 아닌 `*`·`_`·`~`)
/// 하나를 2로 세고(여는 쪽과 한 짝), 열기만 하는 줄기(`*p`)·어느 쪽도 아닌 줄기(` * `)·낱말 안 `_`(`a_b`)는 세지 않는다 — 4만 번에
/// 0.1초 안팎이다(닫을 수 있는 `a*b`·`a~b` 4만 번은 10초). 대괄호는 링크가 될 수 있는 것만: `](` 하나를 2로, 참조 정의일 수 있는
/// 글(`]:` 가 있다 — `[a] ` 2만 번이 정의가 있으면 3.5초, 없으면 0.2초)에서는 대괄호를 모두 하나씩.
pub const MAX_PARA_RUNS: usize = 10_000;

/// 한 문단 안 대괄호 상한(재점검 4). 링크가 되지 않는 대괄호(`[이름] [오후 3:12] …` 대화 내보내기, `[00:01:02]` 자막)도 수에 대해
/// 제곱이지만 훨씬 싸다 — 릴리스: 줄당 대괄호 4개 1만 줄(4만 개) 0.63초(대괄호 없는 같은 글 0.29초), `[a ` 4만 번 0.8초·8만 번
/// 1.9초, 5만 줄(20만 개)은 10초(대괄호 없는 글 3.7초). 예전에는 [`MAX_PARA_RUNS`] 에 함께 세어 2,500줄에서 원문 보기로 떨어졌다.
pub const MAX_PARA_BRACKETS: usize = 40_000;

/// 한 문단 안 강조 표시 줄기(닫을 수 있든 없든 모두) 상한(재점검 4). 세지 않는 줄기도 아주 많으면 짝 맞추기가 느려진다
/// (`*a ` 10만 번 + 짝 4천 개 0.95초 — 짝 4천 개만은 0.14초).
pub const MAX_PARA_MARKS: usize = 200_000;

/// 닫히지 않은 HTML 주석·처리 명령·CDATA·선언 훑기 비용 상한(바이트, [`html_open_cost`]). 초당 3~4천만 바이트 — 0.2초 남짓.
pub const MAX_HTML_SCAN: u64 = 8_000_000;

/// 파싱하면 위험할 만큼 깊은가(또는 [`paren_title_cost`] 가 상한을 넘어 오래 걸릴 글인가).
pub fn too_deep(text: &str) -> bool {
    let s = scan(text);
    s.block > MAX_NESTING
        || s.inline > MAX_NESTING
        || s.inline_raw > MAX_INLINE_RAW
        || s.runs > MAX_PARA_RUNS
        || s.brackets > MAX_PARA_BRACKETS
        || s.marks > MAX_PARA_MARKS
        || paren_title_cost(text) > MAX_TITLE_SCAN
        || html_open_cost(text) > MAX_HTML_SCAN
}

/// 앞으로만 가는 찾기의 기억. `from` 에서 찾은 답이 `to` 면 그 사이 어느 자리에서 다시 찾아도 답은 `to` 다(사이에 멈출 자리가
/// 없다) — 같은 구간을 두 번 훑지 않는다. 찾는 자리가 늘 앞으로만 가면 훑은 글자의 합은 글 길이를 넘지 않는다.
#[derive(Default)]
struct Seek(Option<(usize, usize)>);

impl Seek {
    fn get(&mut self, at: usize, find: impl FnOnce(usize) -> usize) -> usize {
        match self.0 {
            Some((from, to)) if from <= at && at <= to => to,
            _ => {
                let to = find(at);
                self.0 = Some((at, to));
                to
            }
        }
    }
}

/// `from` 뒤 처음으로 `stop` 이 참인 자리(없으면 글 끝, `from` 이 글 밖이면 `from`).
fn find_from(b: &[u8], from: usize, stop: impl Fn(u8) -> bool) -> usize {
    match b.get(from..) {
        Some(rest) => from + rest.iter().position(|&c| stop(c)).unwrap_or(rest.len()),
        None => from,
    }
}

/// [`skip_title_gap`] 과 같되 공백 줄기를 기억해 두 번 훑지 않는다(`first` 는 줄 끝 앞, `second` 는 줄 끝 뒤 공백).
fn skip_title_gap_seek(b: &[u8], j: usize, first: &mut Seek, second: &mut Seek) -> usize {
    let not_blank = |c: u8| c != b' ' && c != b'\t';
    let a = first.get(j, |p| find_from(b, p, not_blank));
    match b.get(a) {
        Some(b'\r') if b.get(a + 1) == Some(&b'\n') => second.get(a + 2, |p| find_from(b, p, not_blank)),
        Some(b'\r' | b'\n') => second.get(a + 1, |p| find_from(b, p, not_blank)),
        _ => a,
    }
}

/// 닫히지 않은 괄호 제목의 훑기 비용 어림(재점검 2026-11-15). markdown-rs 1.0.0 은 링크 `](주소 (제목` 의 괄호 제목이 닫히지
/// 않으면 링크마다 문단 끝까지 훑는다 — `[a](b (` 를 1만 번 쓴 70KB 가 5초, 제목을 다음 줄에 두면(`[a](b⏎(`) 12초(릴리스).
/// `"`·`'` 제목은 다음 링크의 따옴표가 닫아 주므로 느리지 않다. 비용 = 그런 `(` 마다 (다음 이스케이프 안 된 `)` 와 다음 빈 줄 중
/// 가까운 쪽까지의 거리)의 합. 울타리 코드·컨테이너는 가리지 않는다(넉넉한 쪽).
///
/// **선형이다**(재점검 4, 2026-11-15): `](` 마다 하는 찾기 — 주소 앞뒤 공백, 주소 끝(다음 공백·`>`), 닫는 괄호, 빈 줄 — 를 모두
/// [`Seek`] 로 기억해 같은 구간을 두 번 훑지 않는다. 예전에는 주소 끝 찾기에 기억이 없어 이 검사 자체가 제곱이었다 — 공백 없는
/// `](](](…` 한 줄이면 `](` 마다 글 끝까지 훑었다(릴리스: 4만 번 78KB 0.67초·8만 번 2.6초, `](<` 8만 번 8.3초 — 2MB 면 몇 분).
pub fn paren_title_cost(text: &str) -> u64 {
    let b = text.as_bytes();
    let n = b.len();
    let (mut cost, mut close, mut blank) = (0u64, 0usize, 0usize);
    // 찾기마다 기억 하나(같은 기억을 두 자리에서 쓰면 서로 지운다)
    let (mut gap_a, mut gap_b, mut gap_c, mut gap_d) = (Seek::default(), Seek::default(), Seek::default(), Seek::default());
    let (mut addr_end, mut angle_end) = (Seek::default(), Seek::default());
    let mut i = 0;
    while i + 1 < n {
        if b[i] != b']' || b[i + 1] != b'(' {
            i += 1;
            continue;
        }
        let mut j = skip_title_gap_seek(b, i + 2, &mut gap_a, &mut gap_b);
        // 주소: `<…>` 또는 공백 전까지
        if j < n && b[j] == b'<' {
            j = angle_end.get(j, |p| find_from(b, p, |c| c == b'>' || c == b'\n')) + 1;
        } else {
            j = addr_end.get(j, |p| find_from(b, p, is_space));
        }
        let k = skip_title_gap_seek(b, j, &mut gap_c, &mut gap_d);
        if k < n && b[k] == b'(' {
            if close <= k {
                close = k + 1;
                while close < n && !(b[close] == b')' && !escaped(b, close)) {
                    close += 1;
                }
            }
            if blank <= k {
                blank = next_blank_line(b, k);
            }
            cost += (close.min(blank) - k) as u64;
            if cost > MAX_TITLE_SCAN {
                return cost;
            }
        }
        i += 2;
    }
    cost
}

/// 닫히지 않은 HTML 주석 등의 훑기 비용 어림(재점검 2). markdown-rs 1.0.0 은 글 안 `<!--`·`<?`·`<![CDATA[`·`<!X`(선언)마다
/// 닫는 표시(`-->`·`?>`·`]]>`·`>`)를 문단 끝까지 찾는다 — 닫히지 않으면 `x <!-- b ` 1만 번(90KB) 한 줄 7초, 줄마다 나눠도 5천 번
/// 3초, 제목·표 칸 안도 같다(릴리스). 비용 = 그런 여는 표시마다 (다음 닫는 표시와 다음 빈 줄 중 가까운 쪽까지의 거리)의 합. 줄
/// 머리(HTML 블록)·코드·컨테이너는 가리지 않는다(넉넉한 쪽). 종류마다 포인터가 앞으로만 가므로 선형이다.
pub fn html_open_cost(text: &str) -> u64 {
    const CLOSERS: [&[u8]; 4] = [b"-->", b"?>", b"]]>", b">"];
    let b = text.as_bytes();
    let n = b.len();
    let (mut cost, mut close, mut blank) = (0u64, [0usize; 4], 0usize);
    let mut i = 0;
    while i + 1 < n {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        let rest = &b[i + 1..];
        let (kind, open_len) = if rest.starts_with(b"!--") {
            (0, 4)
        } else if rest[0] == b'?' {
            (1, 2)
        } else if rest.starts_with(b"![CDATA[") {
            (2, 9)
        } else if rest.len() > 1 && rest[0] == b'!' && rest[1].is_ascii_alphabetic() {
            (3, 2)
        } else {
            i += 1;
            continue;
        };
        let from = i + open_len;
        if close[kind] < from {
            let pat = CLOSERS[kind];
            close[kind] = b.get(from..).and_then(|s| s.windows(pat.len()).position(|w| w == pat)).map_or(n, |p| from + p);
        }
        if blank <= i {
            blank = next_blank_line(b, i);
        }
        cost += (close[kind].min(blank) - i) as u64;
        if cost > MAX_HTML_SCAN {
            return cost;
        }
        i += 1;
    }
    cost
}

/// 공백·탭과 줄 끝 하나(제목은 다음 줄에 올 수 있다)를 건너뛴다([`skip_title_gap_seek`] 의 기준 — 시험이 둘을 견준다).
#[cfg(test)]
fn skip_title_gap(b: &[u8], mut j: usize) -> usize {
    let mut eol = false;
    while j < b.len() {
        match b[j] {
            b' ' | b'\t' => j += 1,
            b'\r' | b'\n' if !eol => {
                eol = true;
                j += if b[j] == b'\r' && b.get(j + 1) == Some(&b'\n') { 2 } else { 1 };
            }
            _ => break,
        }
    }
    j
}

/// `at` 의 글자 앞 역슬래시가 홀수 개인가.
fn escaped(b: &[u8], at: usize) -> bool {
    b[..at].iter().rev().take_while(|&&c| c == b'\\').count() % 2 == 1
}

/// `from` 뒤 첫 빈 줄(공백·탭뿐인 줄)의 처음, 없으면 글 끝. 줄 끝은 `\n`·`\r\n`·`\r`.
fn next_blank_line(b: &[u8], from: usize) -> usize {
    let mut j = from;
    // 지금 줄 끝으로
    while j < b.len() && b[j] != b'\n' && b[j] != b'\r' {
        j += 1;
    }
    while j < b.len() {
        j += if b[j] == b'\r' && b.get(j + 1) == Some(&b'\n') { 2 } else { 1 };
        let start = j;
        while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
            j += 1;
        }
        if j >= b.len() || b[j] == b'\n' || b[j] == b'\r' {
            return start;
        }
        while j < b.len() && b[j] != b'\n' && b[j] != b'\r' {
            j += 1;
        }
    }
    b.len()
}

/// 어림한 깊이(시험·진단용).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Nesting {
    pub block: usize,
    pub inline: usize,
    pub inline_raw: usize,
    /// 한 문단 안 강조·링크 구분 기호 줄기 수의 최대([`MAX_PARA_RUNS`]).
    pub runs: usize,
    /// 한 문단 안 대괄호 수의 최대([`MAX_PARA_BRACKETS`]).
    pub brackets: usize,
    /// 한 문단 안 강조 표시 줄기(모두) 수의 최대([`MAX_PARA_MARKS`]).
    pub marks: usize,
}

/// 줄 안 겹침 셈(한 문단). 표시 줄기마다 (종류, 여는 수, 닫는 수)를 모았다가 문단이 끝나면([`Inline::flush`]) 깊이를 어림한다.
///
/// 어느 자리의 겹침은 "그때 열려 있는 수"와 "그 뒤에 올 닫는 수" 중 작은 쪽을 넘지 못한다 — 짝 없는 여는 표시
/// (한국어 `)**를`, 표의 `~52,300`)가 쌓여도 닫는 쪽이 없으면 깊이가 아니다.
#[derive(Default)]
struct Inline {
    /// 종류(0 `[`, 1 `*`, 2 `_`, 3 `~`), 여는 수, 닫는 수.
    events: Vec<(u8, u32, u32)>,
    open: [u32; 4],
    /// 홑 `~` 도 센다(원시 셈). 앱 설정은 홑 `~` 를 취소선으로 보지 않는다.
    single_tilde: bool,
}

impl Inline {
    fn push(&mut self, kind: u8, can_open: bool, can_close: bool, n: u32) {
        let k = kind as usize;
        // 닫을 수 있고 열린 것이 있으면 닫는다(파서도 그렇다), 아니면 연다
        let (o, c) = if can_close && self.open[k] > 0 {
            let c = n.min(self.open[k]);
            (if can_open { n - c } else { 0 }, c)
        } else if can_open {
            (n, 0)
        } else {
            return;
        };
        self.open[k] = self.open[k] - c + o;
        self.events.push((kind, o, c));
    }

    /// 한 줄을 더한다.
    fn scan_line(&mut self, line: &[u8]) {
        let mut i = 0;
        while i < line.len() {
            let c = line[i];
            match c {
                b'\\' => i += 1, // 다음 글자는 글자 그대로
                b'[' => self.push(0, true, false, 1),
                b']' => self.push(0, false, true, 1),
                b'*' | b'_' | b'~' => {
                    let start = i;
                    while i + 1 < line.len() && line[i + 1] == c {
                        i += 1;
                    }
                    let len = (i + 1 - start) as u32;
                    let before = if start == 0 { b' ' } else { line[start - 1] };
                    let after = line.get(i + 1).copied().unwrap_or(b' ');
                    // 왼쪽·오른쪽 기댐(CommonMark). ASCII 밖 글자는 문장 부호로 본다(유니코드 부호를 놓치지 않게 — 넉넉한 쪽)
                    let left = !is_space(after) && (!is_punct(after) || is_space(before) || is_punct(before));
                    let right = !is_space(before) && (!is_punct(before) || is_space(after) || is_punct(after));
                    let (kind, n) = match c {
                        b'*' => (1, len),
                        b'_' => (2, len),
                        _ if len < 2 && !self.single_tilde => {
                            i += 1;
                            continue;
                        }
                        _ => (3, 1),
                    };
                    self.push(kind, left, right, n);
                }
                _ => {}
            }
            i += 1;
        }
    }

    /// 문단 끝: 어림 깊이를 돌려주고 비운다.
    fn flush(&mut self) -> usize {
        let mut after = [0u64; 4];
        for &(k, _, c) in &self.events {
            after[k as usize] += c as u64;
        }
        let mut open = [0u64; 4];
        let mut peak = 0u64;
        for &(k, o, c) in &self.events {
            let k = k as usize;
            after[k] -= c as u64;
            open[k] = open[k] - c as u64 + o as u64;
            let d: u64 = (0..4).map(|j| open[j].min(after[j])).sum();
            peak = peak.max(d);
        }
        self.events.clear();
        self.open = [0; 4];
        peak as usize
    }
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

fn is_punct(b: u8) -> bool {
    b.is_ascii_punctuation() || !b.is_ascii()
}

/// 한 줄 머리: 블록 겹침 어림, 컨테이너 표시 수, 표시 뒤 나머지.
struct Head<'a> {
    depth: usize,
    markers: usize,
    rest: &'a [u8],
}

fn line_head(line: &[u8]) -> Head<'_> {
    let mut i = 0;
    let mut markers = 0usize;
    let mut lead = None;
    loop {
        let mut cols = 0usize;
        while i < line.len() && (line[i] == b' ' || line[i] == b'\t') {
            cols += if line[i] == b'\t' { 4 - cols % 4 } else { 1 };
            i += 1;
        }
        if lead.is_none() {
            lead = Some(cols);
        }
        if i >= line.len() {
            break;
        }
        let at_gap = |j: usize| j >= line.len() || line[j] == b' ' || line[j] == b'\t';
        match line[i] {
            b'>' => {
                markers += 1;
                i += 1;
            }
            b'-' | b'*' | b'+' if at_gap(i + 1) => {
                markers += 1;
                i += 1;
            }
            b'0'..=b'9' => {
                let mut j = i;
                while j < line.len() && j - i < 9 && line[j].is_ascii_digit() {
                    j += 1;
                }
                if j < line.len() && (line[j] == b'.' || line[j] == b')') && at_gap(j + 1) {
                    markers += 1;
                    i = j + 1;
                } else {
                    break;
                }
            }
            b'[' if line.get(i + 1) == Some(&b'^') => {
                // 각주 정의 `[^이름]:` 도 컨테이너다 — 뒤에 이어지는 표시(`> `·`- `·또 `[^b]:`)도 센다(재점검: 여기서 멈추면
                // `[^a]: ` + `> `×2만 이 통과해 스택 넘침)
                markers += 1;
                match footnote_label_end(line, i) {
                    Some(j) => i = j,
                    None => break,
                }
            }
            _ => break,
        }
    }
    let depth = if markers > 0 { markers + lead.unwrap_or(0) / 2 } else { 0 };
    Head { depth, markers, rest: &line[i.min(line.len())..] }
}

/// `line[at..]` 이 `[^이름]:` 이면 `:` 다음 자리. 이름은 `]` 까지(역슬래시 이스케이프 건너뜀, 1000바이트 안).
fn footnote_label_end(line: &[u8], at: usize) -> Option<usize> {
    let mut j = at + 2;
    while j < line.len() && j - at < 1000 {
        match line[j] {
            b'\\' => j += 2,
            b']' => return (line.get(j + 1) == Some(&b':')).then_some(j + 2),
            _ => j += 1,
        }
    }
    None
}

/// 줄 나누기: `\n`·`\r\n`·`\r` 모두 줄 끝(markdown-rs 와 같다 — CR 만 쓰는 글도 줄마다 센다).
fn split_lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let r = rest?;
        match r.iter().position(|&b| b == b'\n' || b == b'\r') {
            Some(k) => {
                let skip = if r[k] == b'\r' && r.get(k + 1) == Some(&b'\n') { 2 } else { 1 };
                rest = Some(&r[k + skip..]);
                Some(&r[..k])
            }
            None => {
                rest = None;
                Some(r)
            }
        }
    })
}

/// 울타리(```` ``` ````·`~~~`) 여는 줄이면 (글자, 길이).
fn fence_open(rest: &[u8]) -> Option<(u8, usize)> {
    let c = *rest.first()?;
    if c != b'`' && c != b'~' {
        return None;
    }
    let n = rest.iter().take_while(|&&b| b == c).count();
    if n < 3 || (c == b'`' && rest[n..].contains(&b'`')) {
        return None;
    }
    Some((c, n))
}

fn fence_close(rest: &[u8], (c, n): (u8, usize)) -> bool {
    let k = rest.iter().take_while(|&&b| b == c).count();
    k >= n && rest[k..].iter().all(|&b| is_space(b))
}

/// 선형 스캔으로 깊이를 어림한다. 상한을 넘으면 바로 멈춘다.
pub fn scan(text: &str) -> Nesting {
    // markdown-rs 는 글 머리의 BOM 을 건너뛴다 — 떼지 않으면 첫 줄의 표시(`>`·앞맺음 울타리)를 글로 본다
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out = Nesting::default();
    let mut fence: Option<(u8, usize)> = None;
    let mut inline = Inline::default();
    let mut raw = Inline { single_tilde: true, ..Inline::default() };
    // 한 문단 안 구분 기호 셈(재점검 2·4) — 울타리·문단 경계를 따로, 엄격하게 본다
    let mut paras = Paragraphs::new(text.as_bytes());
    for line in split_lines(text.as_bytes()) {
        if line.iter().all(|&b| is_space(b)) {
            out.inline = out.inline.max(inline.flush());
            out.inline_raw = out.inline_raw.max(raw.flush());
            paras.blank();
            continue;
        }
        let step = paras.line(line);
        let head = line_head(line);
        out.block = out.block.max(head.depth);
        let body = trim_start(head.rest);
        // 원시 셈은 문단이 확실히 끊기는 줄에서만 끊는다([`Paragraphs`] 가 정한다 — 아래 울타리·컨테이너 판단과 무관하게 안전한 쪽)
        if step.before {
            out.inline_raw = out.inline_raw.max(raw.flush());
        }
        raw.scan_line(head.rest);
        if step.after {
            out.inline_raw = out.inline_raw.max(raw.flush());
        }
        match fence {
            Some(f) => {
                if fence_close(body, f) {
                    fence = None;
                }
            }
            None => {
                if let Some(f) = fence_open(body) {
                    fence = Some(f);
                    out.inline = out.inline.max(inline.flush());
                } else {
                    // 목록·인용 줄·제목·표 줄은 보통 새 문단(인용 문단은 `>` 줄을 넘어 이어질 수 있다 — 그 우회는 원시 셈이 잡는다)
                    if head.markers > 0 || body.first().is_some_and(|&b| b == b'#' || b == b'|') {
                        out.inline = out.inline.max(inline.flush());
                    }
                    inline.scan_line(head.rest);
                }
            }
        }
        if out.block > MAX_NESTING {
            break;
        }
    }
    out.inline = out.inline.max(inline.flush());
    out.inline_raw = out.inline_raw.max(raw.flush());
    // 참조 정의일 수 있는 글(`]:` 가 어디든 있다)에서는 대괄호 하나하나가 링크가 될 수 있다
    let peak = paras.peak();
    out.runs = if text.as_bytes().windows(2).any(|w| w == b"]:") { peak.wide } else { peak.narrow };
    out.brackets = peak.brackets;
    out.marks = peak.marks;
    out
}


fn trim_end(s: &[u8]) -> &[u8] {
    &s[..s.iter().rposition(|&b| b != b' ' && b != b'\t').map_or(0, |p| p + 1)]
}

fn trim_start(s: &[u8]) -> &[u8] {

    let k = s.iter().take_while(|&&b| b == b' ' || b == b'\t').count();
    &s[k..]
}

// ───────────────────────── 한 문단 안 구분 기호 셈(재점검 2·4) ─────────────────────────

/// 한 줄(또는 한 문단)의 구분 기호 셈([`line_marks`]).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Marks {
    /// 줄기 수 — 참조 정의가 없는 글: 닫을 수 있는 강조 줄기 ×2 + `](` ×2.
    narrow: usize,
    /// 줄기 수 — 참조 정의가 있을 수 있는 글: 닫을 수 있는 강조 줄기 ×2 + 대괄호 하나씩.
    wide: usize,
    /// 대괄호 수.
    brackets: usize,
    /// 강조 표시 줄기 수(닫을 수 있든 없든).
    marks: usize,
}

impl Marks {
    fn add(&mut self, o: Marks) {
        self.narrow += o.narrow;
        self.wide += o.wide;
        self.brackets += o.brackets;
        self.marks += o.marks;
    }

    fn max(&mut self, o: Marks) {
        self.narrow = self.narrow.max(o.narrow);
        self.wide = self.wide.max(o.wide);
        self.brackets = self.brackets.max(o.brackets);
        self.marks = self.marks.max(o.marks);
    }
}

/// 한 줄의 구분 기호 셈(역슬래시 뒤 글자는 뺀다). 컨테이너 표시(`>`·`-`)를 떼지 않은 **줄 전체**를 센다 — 그 줄이 문단을 잇는
/// 줄이면 표시도 글이다(넉넉한 쪽).
///
/// 강조 줄기(`*`·`_`·`~` 연속)는 **닫을 수 없음이 확실한 것**만 뺀다(CommonMark 의 오른쪽 기댐): 앞이 공백·줄 처음이거나, 앞이
/// ASCII 문장 부호이고 뒤가 ASCII 글자·숫자인 것(`(*p`), 그리고 ASCII 낱말 안 `_`(`a_b`). ASCII 밖 글자가 닿으면 센다(유니코드
/// 공백·부호를 가리지 않는다 — 넉넉한 쪽).
fn line_marks(line: &[u8]) -> Marks {
    let mut m = Marks::default();
    let mut i = 0;
    while i < line.len() {
        match line[i] {
            b'\\' => i += 1,
            b'[' => {
                m.brackets += 1;
                m.wide += 1;
            }
            b']' => {
                m.brackets += 1;
                m.wide += 1;
                if line.get(i + 1) == Some(&b'(') {
                    m.narrow += 2;
                }
            }
            c @ (b'*' | b'_' | b'~') => {
                let start = i;
                while i + 1 < line.len() && line[i + 1] == c {
                    i += 1;
                }
                m.marks += 1;
                let before = if start == 0 { b' ' } else { line[start - 1] };
                let after = line.get(i + 1).copied().unwrap_or(b' ');
                let cannot_close = is_space(before)
                    || (before.is_ascii_punctuation() && after.is_ascii_alphanumeric())
                    || (c == b'_' && before.is_ascii_alphanumeric() && after.is_ascii_alphanumeric());
                if !cannot_close {
                    m.narrow += 2;
                    m.wide += 2;
                }
            }
            _ => {}
        }
        i += 1;
    }
    m
}

/// 줄 머리의 블록 표시([`mark_at`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// 블록을 열지 않는 글.
    Text,
    /// ATX 제목.
    Heading,
    /// 가로줄(문단 뒤 `---` 는 setext 밑줄 — 어느 쪽이든 문단이 끝난다).
    Rule,
    /// 울타리(```` ``` ````·`~~~`) 줄.
    Fence,
    /// 목록 항목: 내용이 시작하는 칸, 문단을 끊을 수 있는가(내용 있는 글머리표·`1.`), 내용이 보통 글로 시작하는가.
    Item { w: usize, sure: bool, plain: bool, bare: bool },
    /// 각주 정의 `[^이름]:`.
    FootDef,
    /// 인용 줄.
    Quote(Quoted),
}

/// 인용 표시(`>`) 뒤.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quoted {
    /// 아무것도 없다(인용 안 빈 줄 — 인용 문단이 끝난다).
    Blank,
    /// 문단을 끊는 블록(제목·가로줄·울타리·내용 있는 글머리표·`1.`·각주 정의).
    Break,
    Text,
}

/// 줄 앞 공백의 칸 수(탭은 4칸 자리까지)와 그 뒤.
fn lead_of(line: &[u8]) -> (usize, &[u8]) {
    let (mut cols, mut i) = (0usize, 0usize);
    while i < line.len() && (line[i] == b' ' || line[i] == b'\t') {
        cols += if line[i] == b'\t' { 4 - cols % 4 } else { 1 };
        i += 1;
    }
    (cols, &line[i..])
}

/// 문단 글로 시작하는가(블록을 열지 않고, 열린 문단을 끊지도 않는 줄): [`mark_at`] 이 글로 보고, HTML(`<`)·표 줄(`|`·`:`·`-`)·수식
/// 울타리(`$`)·setext 밑줄(`=`)·참조 정의(`[…]:`)일 수 있는 것이 아니다. 확실할 때만 참.
fn para_start(s: &[u8]) -> bool {
    match s.first() {
        None | Some(b'<' | b'|' | b':' | b'-' | b'+' | b'$' | b'=' | b'>' | b'\\' | b' ' | b'\t') => false,
        Some(b'[') => !s.windows(2).any(|w| w == b"]:") && shape_at(s, 0, false) == Mark::Text,
        Some(_) => shape_at(s, 0, false) == Mark::Text,
    }
}

/// `s`(줄 앞 공백을 뗀 것, `lead` 칸에서 시작)가 여는 블록. 줄 모양만 본다 — 그 블록이 정말 열리는지는 부르는 쪽이 정한다.
fn mark_at(s: &[u8], lead: usize) -> Mark {
    shape_at(s, lead, true)
}

/// [`mark_at`]. `inside` 가 거짓이면 항목의 내용은 들여다보지 않는다(`plain` 은 늘 거짓) — 내용을 보는 [`para_start`] 가 다시
/// 이 함수를 부르므로, 끝없이 들어가지 않게 한 겹에서 멈춘다(`+ + + + …` 한 줄이 수백만 겹 재귀 = 스택 넘침이 되지 않게).
fn shape_at(s: &[u8], lead: usize, inside: bool) -> Mark {
    let gap = |j: usize| s.get(j).is_none_or(|&c| c == b' ' || c == b'\t');
    // 표시(`m` 글자) 뒤 항목: 내용 칸은 표시 뒤 공백 1~4칸 다음(5칸 이상·빈 항목은 한 칸 다음)
    let item = |m: usize, one: bool| {
        let mut col = lead + m;
        let mut j = m;
        while j < s.len() && (s[j] == b' ' || s[j] == b'\t') {
            col += if s[j] == b'\t' { 4 - col % 4 } else { 1 };
            j += 1;
        }
        let content = j < s.len();
        let spaces = col - (lead + m);
        let near = content && (1..=4).contains(&spaces);
        let w = lead + m + if near { spaces } else { 1 };
        // 5칸 넘게 띄운 내용은 들여쓴 코드다(문단이 아니다)
        Mark::Item { w, sure: one && content, plain: inside && near && para_start(&s[j..]), bare: !content }
    };
    match s.first() {
        Some(b'#') => {
            let h = s.iter().take_while(|&&c| c == b'#').count();
            if h <= 6 && gap(h) { Mark::Heading } else { Mark::Text }
        }
        Some(b'`' | b'~') => {
            if fence_open(s).is_some() { Mark::Fence } else { Mark::Text }
        }
        Some(b'>') if inside => Mark::Quote(quoted(&s[1..])),
        Some(b'>') => Mark::Quote(Quoted::Text),
        Some(&c @ (b'-' | b'*' | b'_' | b'+')) => {
            let rule = c != b'+' && s.iter().all(|&x| x == c || x == b' ' || x == b'\t') && s.iter().filter(|&&x| x == c).count() >= 3;
            if rule {
                Mark::Rule
            } else if c != b'_' && gap(1) {
                item(1, true)
            } else {
                Mark::Text
            }
        }
        Some(b'0'..=b'9') => {
            let d = s.iter().take_while(|c| c.is_ascii_digit()).count();
            if d <= 9 && matches!(s.get(d), Some(b'.' | b')')) && gap(d + 1) { item(d + 1, &s[..d] == b"1") } else { Mark::Text }
        }
        Some(b'[') if s.get(1) == Some(&b'^') => {
            if footnote_label_end(s, 0).is_some() { Mark::FootDef } else { Mark::Text }
        }
        _ => Mark::Text,
    }
}

/// 인용 표시 `>` 뒤의 글 `t` 가 무엇인가. `>` 뒤 공백 하나는 표시의 일부이고, 그 뒤 3칸까지만 블록 표시가 올 수 있다. 탭이
/// 끼면 따지지 않는다([`Quoted::Text`] — 끊지 않는 쪽).
fn quoted(mut t: &[u8]) -> Quoted {
    loop {
        if t.first() == Some(&b' ') {
            t = &t[1..];
        }
        let k = t.iter().take_while(|&&c| c == b' ').count();
        t = &t[k..];
        if t.is_empty() {
            return Quoted::Blank;
        }
        if k > 3 || t[0] == b'\t' {
            return if t.iter().all(|&c| is_space(c)) { Quoted::Blank } else { Quoted::Text };
        }
        if t[0] == b'>' {
            t = &t[1..];
            continue;
        }
        return match shape_at(t, 0, false) {
            Mark::Heading | Mark::Rule | Mark::Fence | Mark::FootDef | Mark::Item { sure: true, .. } => Quoted::Break,
            _ => Quoted::Text,
        };
    }
}

/// 날 HTML 블록 가운데 **빈 줄을 넘어 이어지는 것**(주석·처리 명령·CDATA·선언·`<script>`·`<pre>`·`<style>`·`<textarea>`)을 여는
/// 줄이고, 닫는 표시가 그 줄 안(여는 표시 뒤)에 없는가. `t` 는 `<` 로 시작한다.
fn sticky_html_open(t: &[u8]) -> bool {
    const TAGS: [&[u8]; 4] = [b"script", b"pre", b"style", b"textarea"];
    const TAG_ENDS: [&[u8]; 4] = [b"</script>", b"</pre>", b"</style>", b"</textarea>"];
    let has = |from: usize, pat: &[u8]| t.get(from..).is_some_and(|r| r.windows(pat.len()).any(|w| w.eq_ignore_ascii_case(pat)));
    let rest = &t[1..];
    if rest.starts_with(b"!--") {
        !has(4, b"-->")
    } else if rest.starts_with(b"?") {
        !has(2, b"?>")
    } else if rest.starts_with(b"![CDATA[") {
        !has(9, b"]]>")
    } else if rest.first() == Some(&b'!') && rest.get(1).is_some_and(|c| c.is_ascii_alphabetic()) {
        !has(2, b">")
    } else if let Some(tag) = TAGS.iter().find(|tag| rest.len() >= tag.len() && rest[..tag.len()].eq_ignore_ascii_case(tag)) {
        !TAG_ENDS.iter().any(|end| has(1 + tag.len(), end))
    } else {
        false
    }
}

/// 앞맺음 울타리 줄(`---`·`+++` 뿐, 뒤 공백 허용)인가.
fn front_fence(line: &[u8]) -> bool {
    let end = line.iter().rposition(|&c| c != b' ' && c != b'\t').map_or(0, |p| p + 1);
    matches!(&line[..end], b"---" | b"+++")
}

/// 믿는 울타리를 닫는 줄인가: 3칸 이하 들여쓰기 뒤(`s`) 같은 글자가 `n` 개 이상, 그 뒤는 공백뿐.
fn closes_fence(lead: usize, s: &[u8], (c, n): (u8, usize)) -> bool {
    let k = s.iter().take_while(|&&b| b == c).count();
    lead <= 3 && k >= n && s[k..].iter().all(|&b| b == b' ' || b == b'\t')
}

/// 열린 목록 항목([`Paragraphs::list`]).
#[derive(Debug, Clone, Copy)]
struct OpenItem {
    /// 내용이 시작하는 칸(이보다 덜 들여쓴 줄은 이 항목을 잇지 못한다).
    w: usize,
    /// 항목의 끝이 열린 문단이다(덜 들여쓴 글 줄이 게으르게 이어질 수 있다).
    tip: bool,
    /// 바로 앞줄이 이 항목의 표시 줄이다.
    direct: bool,
    /// 항목 줄이 날 블록(HTML·믿지 못할 울타리) 안이었을 수 없다 — 그 안의 `- x` 는 항목이 아니라 글이다.
    solid: bool,
    /// 아직 내용이 없다(표시뿐인 줄). 빈 항목은 바로 뒤 빈 줄에서 끝난다 — 그 뒤 들여쓴 줄은 항목 안이 아니다.
    bare: bool,
}

/// [`Paragraphs::line`]·[`Paragraphs::blank`] 가 그 줄에서 한 일(시험이 실제 파싱 결과와 견준다).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Step {
    /// 이 줄 앞에서 문단을 끊었다.
    before: bool,
    /// 이 줄 뒤에서 문단을 끊었다(제목·가로줄).
    after: bool,
    /// 이 줄은 세지 않았다(믿는 울타리 안).
    skipped: bool,
}

/// 한 문단 안 구분 기호 셈의 상태 기계. 줄마다 [`line_marks`] 를 더하고 **문단이 확실히 끊기는 줄에서만** 0 으로 되돌린다.
///
/// 재점검 4(2026-11-15): 예전에는 줄 머리 모양만 보고 되돌려, 문단을 끊지 않는 줄(`#x …`·구분 줄 없는 `|…`·`2. …`·문단 뒤 4칸
/// 들여쓴 ```` ``` ````)마다 0 으로 돌아갔다 — 한 문단에 강조 2만 개가 통과했다(markdown-rs 10~12초, 릴리스). 울타리 안은 아예
/// 세지 않았는데, 울타리가 아닌 ```` ``` ````(HTML 블록·수식 블록·앞맺음 안)이나 컨테이너가 끝나 닫힌 울타리(`> ```` 뒤 `>` 없는
/// 줄, `- ```` 뒤 덜 들여쓴 줄) 뒤의 글이 통째로 빠졌다(각각 9~12초).
///
/// 끊는 줄 — 3칸 이하 들여쓰기에서, 어떤 맥락에서도 앞 문단을 잇지 못하는 줄만:
/// - 빈 줄, ATX 제목(`#` 뒤 공백), 가로줄, 울타리 줄, 내용 있는 글머리표(`- x`)·`1.` 항목, 각주 정의, 인용 안 빈 줄(`>`),
///   인용 표시 바로 뒤의 위 블록들(`> - x`).
/// - `2.` 같은 다른 번호·빈 항목은 문단을 끊지 못한다. 끊는 것이 확실할 때만: 앞에 열린 문단이 없거나(빈 줄·제목·가로줄·울타리 줄
///   뒤), 바로 앞줄이 더 깊은 내용 칸의 항목 줄이거나(형제 항목 — 앞 항목을 잇지 못하는 줄은 문단을 끊는 것으로 치지 않는다,
///   markdown-rs `document.rs`), 열린 항목이 이어지는 것이 확실할 때([`OpenItem`] — HTML·울타리가 끼면 쓰지 않는다).
/// - **표의 행에서는 끊지 않는다.** 행마다 따로인 것은 맞지만 그 표가 정말 표인지를 줄 모양으로는 알 수 없다: markdown-rs 1.0.0 은
///   구성들이 셈 변수를 함께 쓰는데 실패한 시도가 값을 남겨, 머리 줄·구분 줄이 맞는 표가 문단이 되기도 한다(퍼즈 시험이 찾았다 —
///   `| a |⏎> $$ x $$⏎  # head⏎| r1 | r2 |⏎  |---|---|` 뒤의 행 1만 줄은 한 문단이다, 릴리스 7.3초). 그래서 표도 한 문단처럼
///   센다 — 닫을 수 있는 강조·링크가 5천 개를 넘는 표는 원문 보기로 간다(행 1만 개 표는 정말 표여도 2.7초다).
///
/// 울타리 — 안을 세지 않는 것은 **0열에서 연 ```` ``` ````·`~~~`** 뿐이고(0열 울타리는 컨테이너 안일 수 없어 닫는 줄로만 끝난다),
/// 그것도 울타리 줄의 짝이 확실할 때만이다. 날 블록 안일 수 있는 울타리 줄(앞줄이 `<…` 인 HTML 블록, 앞맺음), 들여쓰거나 표시 뒤에
/// 있는 울타리 줄, 수식 울타리 `$$`, 빈 줄을 넘는 HTML 블록(닫히지 않은 `<!--` …)을 한 번이라도 보면 그 뒤로는 어느 울타리도 믿지
/// 않고 안을 모두 센다(`murky` — 여는 줄인지 닫는 줄인지 짝이 어긋날 수 있다). 코드 안은 문단이 아니어서 더 세는 쪽이다(오탐은
/// 빈 줄 없는 코드 한 덩어리에 닫을 수 있는 강조 줄기가 5천 개를 넘을 때뿐).
///
/// 이 규칙들이 실제 파싱과 어긋나지 않는지는 시험 `paragraph_cuts_never_fall_inside_a_real_paragraph` 가 무작위 글 수천 개(릴리스로
/// 150만 개까지 돌렸다)를 markdown-rs 로 파싱해 견준다 — 고치면 그 시험을 `MDSTUDIO_DEPTH_FUZZ` 로 크게 돌릴 것.
#[derive(Default)]
struct Paragraphs {
    cur: Marks,
    peak: Marks,
    /// 첫 줄을 지났다.
    started: bool,
    /// 앞줄 뒤에 문단이 열려 있을 수 있다(거짓이면 확실히 없다 — 빈 줄·제목·가로줄·울타리 줄 뒤, 글 처음).
    open: bool,
    prev_blank: bool,
    /// 믿는 울타리 안: (글자, 길이).
    fence: Option<(u8, usize)>,
    /// 울타리 줄의 짝을 더는 믿을 수 없다.
    murky: bool,
    /// 다음 빈 줄까지 HTML 블록 안일 수 있다.
    html: bool,
    /// 앞맺음 안일 수 있다: 연 울타리 글자(`-`·`+`, 아니면 0). 같은 글자의 울타리 줄에서 닫힌다.
    front: u8,
    list: Option<OpenItem>,
    /// 컨테이너(인용·목록·각주 정의) 표시를 믿지 않는다([`Paragraphs::new`]).
    flat: bool,
}

impl Paragraphs {
    /// `text`(BOM 을 뗀 글 전체)를 셀 기계.
    ///
    /// markdown-rs 1.0.0 은 앞맺음을 켠 설정에서 글이 `---`·`+++` 로 시작하는데 앞맺음이 닫히지 않으면(닫는 울타리 줄이 없다)
    /// **그 글 전체에서 컨테이너를 알아보지 못한다** — `---⏎- a⏎- b` 의 목록이 문단 글이 된다(인용·각주 정의도, 재점검 4 의
    /// 퍼즈 시험이 찾았다). 그런 글에서는 항목·인용 줄이 문단을 끊지 못하므로 그 표시들로는 끊지 않는다(앞맺음을 끈 설정에서는
    /// 더 세는 쪽).
    fn new(text: &[u8]) -> Self {
        let mut lines = split_lines(text);
        let first = lines.next().unwrap_or(&[]);
        let fenced = text.starts_with(b"---") || text.starts_with(b"+++");
        let closed = front_fence(first) && lines.any(|l| front_fence(l) && l[0] == first[0]);
        Self { flat: fenced && !closed, ..Self::default() }
    }

    fn cut(&mut self) {
        self.peak.max(self.cur);
        self.cur = Marks::default();
    }

    fn peak(mut self) -> Marks {
        self.cut();
        self.peak
    }

    /// 빈 줄.
    fn blank(&mut self) -> Step {
        self.started = true;
        if self.fence.is_some() {
            return Step { skipped: true, ..Step::default() };
        }
        self.cut();
        self.open = false;
        self.prev_blank = true;
        self.html = false;
        match &mut self.list {
            Some(l) if l.bare => self.list = None,
            Some(l) => {
                l.tip = false;
                l.direct = false;
            }
            None => {}
        }
        Step { before: true, ..Step::default() }
    }

    /// 빈 줄이 아닌 줄.
    fn line(&mut self, line: &[u8]) -> Step {
        let first = !std::mem::replace(&mut self.started, true);
        let (lead, s) = lead_of(line);
        if let Some(f) = self.fence {
            if closes_fence(lead, s, f) {
                self.fence = None;
                self.open = false;
            }
            return Step { skipped: true, ..Step::default() };
        }
        let prev_blank = std::mem::replace(&mut self.prev_blank, false);
        let was_open = self.open;
        let html_before = self.html;
        // 날 블록일 수 있는 것들(줄 머리와, 컨테이너 표시를 넉넉히 뗀 뒤 둘 다 본다)
        if lead == 0 && front_fence(line) {
            if first {
                self.front = line[0];
            } else if self.front == line[0] {
                self.front = 0;
            }
        }
        let body = trim_start(line_head(line).rest);
        for t in [s, body] {
            if t.first() == Some(&b'<') {
                self.html = true;
                self.murky |= sticky_html_open(t);
            }
            self.murky |= t.starts_with(b"$$");
        }
        let fence_here = fence_open(s);
        if fence_here.is_none() && fence_open(body).is_some() {
            self.murky = true;
        }
        if let Some(f) = fence_here {
            if lead == 0 && !self.murky && !html_before && self.front == 0 {
                // 믿는 울타리: 닫는 줄까지 세지 않는다
                self.cut();
                self.fence = Some(f);
                self.list = None;
                return Step { before: true, skipped: true, ..Step::default() };
            }
            self.murky = true;
        }
        let top = lead <= 3;
        let list = self.list.take();
        let mut step = Step::default();
        self.open = true;
        let mark = match if top { mark_at(s, lead) } else { Mark::Text } {
            Mark::Item { .. } | Mark::FootDef | Mark::Quote(_) if self.flat => Mark::Text,
            mark => mark,
        };
        match mark {
            Mark::Heading | Mark::Rule => {
                step.before = true;
                // 앞에 무언가 열려 있을 때의 `---` 는 setext 밑줄일 수 있고, markdown-rs 는 setext 밑줄·참조 정의 바로 뒤의 `---` 를
                // 새 문단의 첫 줄로 읽기도 한다(퍼즈 시험이 찾았다) — 뒤에서는 끊지 않는다(`-` 뿐인 줄이라 셈은 같다)
                let underline = was_open && mark == Mark::Rule && trim_end(s).iter().all(|&c| c == b'-');
                step.after = !underline;
                self.open = underline;
                self.list = list.filter(|l| lead >= l.w).map(|l| OpenItem { tip: false, direct: false, bare: false, ..l });

            }
            Mark::Fence => {
                step.before = true;
                self.open = false;
            }
            Mark::Item { w, sure, plain, bare } => {
                let clear = !(self.murky || self.html);
                let sibling = list.is_some_and(|l| lead < l.w && (l.direct || (l.solid && clear)));
                if sure || !was_open || sibling {
                    step.before = true;
                    self.list = Some(OpenItem { w, tip: plain, direct: true, solid: clear, bare });
                }
            }
            Mark::FootDef => step.before = true,
            Mark::Quote(q) => {
                step.before = q != Quoted::Text;
                self.open = q != Quoted::Blank;
            }
            Mark::Text => {
                let para = para_start(s);
                self.list = match list {
                    // 항목 안의 줄(무엇이든 항목은 열려 있다). 문단을 잇거나, 문단이 없던 자리에서 새 문단을 열면 끝이 문단이다
                    Some(l) if lead >= l.w => {
                        let starts = (prev_blank || !was_open) && lead - l.w <= 3;
                        Some(OpenItem { tip: para && (l.tip || starts), direct: false, bare: false, ..l })

                    }
                    // 덜 들여쓴 글 줄: 항목의 끝이 문단이면 게으르게 이어진다(항목은 열려 있다). 4칸 넘게 들여쓴 줄도 글 모양일 때만 —
                    // 바깥 항목 안에서는 블록을 여는 줄일 수 있다(`- a⏎   - b⏎  <탭>___` 의 가로줄은 안쪽 항목을 닫는다)
                    Some(l) if l.tip && para => Some(OpenItem { direct: false, ..l }),

                    _ => None,
                };
            }
        }
        if step.before {
            self.cut();
        }
        self.cur.add(line_marks(line));
        if step.after {
            self.cut();
        } else {
            self.peak.max(self.cur);
        }
        step
    }
}

/// 원문 보기: 글 전체를 언어 없는 코드 블록 하나로(위치는 글 전체).
pub fn plain_root(text: &str) -> Node {
    let lines = text.split('\n').count();
    let last_col = text.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    let pos = Position::new(1, 1, 0, lines, last_col, text.len());
    Node::Root(Root {
        children: vec![Node::Code(Code { value: text.to_string(), position: Some(pos.clone()), lang: None, meta: None })],
        position: Some(pos),
    })
}

/// 원문 보기 HTML(내보내기): `<pre><code>` 안에 이스케이프한 원문.
pub fn plain_html(text: &str) -> String {
    let mut s = String::with_capacity(text.len() + 32);
    s.push_str("<pre><code>");
    for ch in text.chars() {
        match ch {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            _ => s.push(ch),
        }
    }
    s.push_str("</code></pre>\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nested_list(levels: usize) -> String {
        let mut s = String::new();
        for i in 0..levels {
            s.push_str(&"  ".repeat(i));
            s.push_str("- x\n");
        }
        s
    }

    #[test]
    fn attack_texts_are_too_deep() {
        assert!(too_deep(&format!("{}a\n", ">".repeat(10_000))));
        assert!(too_deep(&format!("{}a\n", "> ".repeat(100))));
        assert!(too_deep(&nested_list(2_000)));
        assert!(too_deep(&format!("{}a\n", "- ".repeat(100))));
        assert!(too_deep(&format!("{}b{}\n", "*a ".repeat(10_000), " c*".repeat(10_000))));
        assert!(too_deep(&format!("{}x{}\n", "![".repeat(500), "](u)".repeat(500))));
        assert!(too_deep(&format!("{}x{}\n", "~~a ".repeat(200), " b~~".repeat(200))));
        // 줄마다 나눠도 한 문단이면 이어 센다
        assert!(too_deep(&format!("{}{}", "*a\n".repeat(200), "b*\n".repeat(200))));
        // 인용 줄마다 나눠도 원시 셈이 잡는다
        assert!(too_deep(&format!("{}{}", "> *a\n".repeat(700), "> b*\n".repeat(700))));
        // 울타리 안에 숨겨도(닫히지 않은 울타리 — 파서는 HTML 블록 안으로 볼 수 있다) 원시 셈이 잡는다
        assert!(too_deep(&format!("```\n{}b{}\n", "*a ".repeat(1_000), " c*".repeat(1_000))));
        // 한글 사이 강조(ASCII 밖 글자는 문장 부호로 본다)
        assert!(too_deep(&format!("{}x{}\n", "가 **나".repeat(100), "다** 라".repeat(100))));
        // 들여쓴 순서 목록·각주 정의
        let mut ol = String::new();
        for i in 0..100 {
            ol.push_str(&"   ".repeat(i));
            ol.push_str("1. x\n");
        }
        assert!(too_deep(&ol));
    }

    /// 재점검(2026-11-15): 각주 정의 뒤 표시를 세지 않던 우회와 CR 단독 줄 끝.
    #[test]
    fn footnote_and_cr_bypasses_are_too_deep() {
        let deep = [
            format!("[^a]: {}x\n", "> ".repeat(20_000)),
            format!("{}x\n", "[^a]: ".repeat(30_000)),
            format!("[^a]: {}x\n", "- ".repeat(10_000)),
            format!("[^a]: {}x\n", "> ".repeat(65)),
            format!("{}x\n", "[^a]:>".repeat(100)),
            format!("[^a]:\t{}x\n", ">\t".repeat(100)),
            format!("{}x\n", r"[^a\]b]: ".repeat(100)),
            format!("{}x\n", "> [^a]: ".repeat(40)),
            format!("{}x\n", "[^a]: > - 1. ".repeat(20)),
            (0..2_000).map(|i| format!("{}- x\r", "  ".repeat(i))).collect(),
            (0..200).map(|i| format!("{}x\r", "> ".repeat(i))).collect(),
            (0..200).map(|i| format!("{}[^a]: x\r", "    ".repeat(i))).collect(),
            (0..200).map(|i| format!("{}- x\r\n", "  ".repeat(i))).collect(),
            format!("{}{}", "*a\r".repeat(700), "b*\r".repeat(700)),
        ];
        for t in &deep {
            assert!(too_deep(t), "{:?} {:?}", &t[..t.len().min(40)], scan(t));
        }
        // 이름이 긴 각주(1000바이트 안)도 이어 센다
        assert!(too_deep(&format!("[^{}]: {}x\n", "a".repeat(990), "> ".repeat(100))));
    }

    #[test]
    fn footnotes_and_crlf_in_normal_texts_pass() {
        let doc = "본문[^1]과 [^긴 이름].\r\n\r\n[^1]: 각주 **굵게** [링크](u)\r\n    > 각주 안 인용\r\n[^긴 이름]: - 목록 각주\r\n";
        assert!(!too_deep(doc), "{:?}", scan(doc));
        assert!(!too_deep(&doc.replace("\r\n", "\r")));
        // CRLF 문단도 줄을 넘어 강조를 센다(빈 줄로 잘못 끊지 않는다)
        assert_eq!(scan("*a\r\n*b\r\nc*\r\nd*\r\n").inline, 2);
        assert!(!too_deep(&"[^n]: x\n".repeat(5_000)));
    }

    #[test]
    fn normal_texts_pass() {
        let doc = "---\ntitle: t\n---\n# 제목\n\n- a\n  - b\n    - c\n      1. d\n\n> 인용 **굵게** *기울임* [링크](u) ![그림](i.png)\n> > 안쪽\n\n\
                   | a | b |\n| - | - |\n| *x* | [y](z) |\n\n* * *\n\n```c\nint *p = *q; char **argv;\n```\n\n$$\n\\left[ x \\right]\n$$\n[^1]: 각주\n";
        assert!(!too_deep(doc), "{:?}", scan(doc));
        assert!(!too_deep(&nested_list(20)));
        // 코드 블록 안 포인터 *p 가 많아도(울타리 안은 줄 안 셈에서 뺀다)
        let code = format!("```c\n{}```\n", "x = *p;\n".repeat(300));
        assert!(!too_deep(&code), "{:?}", scan(&code));
        // 한국어 `)**를` 처럼 여는 쪽으로만 읽히는 표시가 긴 목록에 쌓여도(항목마다 새 문단), 표의 `~52,300` 어림 표기
        assert!(!too_deep(&"- **굵게(설명)**를 본다\n".repeat(1_000)));
        assert!(!too_deep(&"| `t` | 5,230 | ~52,300 |\n".repeat(1_000)));
        // 굵게가 많은 긴 문단(구분 기호 줄기 8천 — 2천 번이면 1만6천이라 원문 보기, 아래 시험)
        assert!(!too_deep(&"**굵게** 보통 _기울임_ ~~지움~~ [a](b) ".repeat(1_000)));
    }

    /// 재점검 3(2026-11-15): 한 문단 안 강조·링크가 아주 많은 글(markdown-rs 가 제곱으로 느리다)은 원문 보기. 빈 줄·목록 항목·
    /// 제목·표 줄·빈 인용 줄로 나뉜 글은 문단마다 따로 세어 통과.
    #[test]
    fn crowded_paragraphs_are_too_costly() {
        for attack in [
            "*a* ".repeat(6_000),
            "_a_\n".repeat(6_000),
            "[a](b) ".repeat(6_000),
            // 각주 참조·참조 링크는 정의가 있을 때 느리다(정의 없는 `[^a] ` 1만 번은 0.13초, 있으면 1초)
            format!("{}\n\n[^a]: x\n", "[^a] ".repeat(6_000)),
            format!("{}\n\n[a]: x\n", "[a] ".repeat(6_000)),
            "a*b ".repeat(11_000),
            "> *a* *b*\n".repeat(3_000),
            format!("- x\n{}", "  *a* *b*\n".repeat(3_000)),
            "**굵게** 보통 _기울임_ ~~지움~~ [a](b) ".repeat(2_000),
        ] {
            assert!(scan(&attack).runs > MAX_PARA_RUNS && too_deep(&attack), "{:?} {:?}", &attack[..12], scan(&attack));
        }
        for fine in [
            "*a* *b*\n\n".repeat(10_000),
            "- *a* *b*\n".repeat(10_000),
            "# *a* *b*\n".repeat(10_000),
            ">\n> *a* *b*\n".repeat(10_000),
            format!("```\n{}```\n", "*p = *q[i];\n".repeat(10_000)),
            // 역슬래시로 막은 표시는 세지 않는다
            "\\*a\\* ".repeat(10_000),
            "*a* ".repeat(4_000),
        ] {
            assert!(!too_deep(&fine), "{:?} {:?}", &fine[..12], scan(&fine));
        }
        // 닫을 수 있는 줄기 셋(×2) + `](` 하나(×2); 역슬래시 뒤 `*` 는 뺀다. 정의가 있을 수 있는 글이면 대괄호 둘을 하나씩
        let m = line_marks(b"**a** _b_ ~~c~~ [d](e) \\* x");
        assert_eq!((m.narrow, m.wide, m.brackets, m.marks), (8, 8, 2, 6));
        // 닫을 수 없음이 확실한 줄기는 세지 않는다: 앞이 공백(`*p`·` * `), 부호 뒤 글자 앞(`(*p`), ASCII 낱말 안 `_`
        assert_eq!(line_marks(b"*p = (*q) * 2; snake_case self._private **kwargs").narrow, 0);
        assert_eq!(line_marks(b"__init__(x)").narrow, 2);
        assert_eq!(line_marks(b"a* b_ c~ d*e f~g").narrow, 10);
        // ASCII 밖 글자가 닿으면 센다(넉넉한 쪽)
        assert_eq!(line_marks("가_나 (*다".as_bytes()).narrow, 4);
    }

    /// 재점검 4(2026-11-15): 문단을 끊지 않는 줄에서 셈을 0 으로 되돌리던 우회 — 모두 한 문단에 강조 2만 개다(markdown-rs
    /// 릴리스 9~12초). 울타리가 아닌 ```` ``` ````·컨테이너가 끝나 닫힌 울타리 뒤의 글도 센다.
    #[test]
    fn lines_that_do_not_break_a_paragraph_keep_counting() {
        let body = "*a* *b*\n".repeat(10_000);
        for attack in [
            // 공백 없는 `#` 은 제목이 아니다
            "#x *a* *b*\n".repeat(10_000),
            "####### *a* *b*\n".repeat(10_000),
            // 구분 줄이 없으면 표가 아니다 / 칸 수가 다르면 표가 아니다
            "|*a* *b*\n".repeat(10_000),
            "| *a* | *b* |\n".repeat(10_000),
            format!("| a | b | c |\n|---|---|\n{}", "| *a* | *b* |\n".repeat(10_000)),
            // 머리 줄·구분 줄이 맞아도 표가 아닐 수 있다(markdown-rs 의 상태 누수 — 이 글은 한 문단이다, 7.3초) — 표의 행에서는 끊지 않는다
            format!("| a |\n> $$ x $$\n  # head\n| r1 | r2 |\n  |---|---|\n{}", "| *a* | *b* |\n".repeat(10_000)),
            format!("| a | b |\n|---|---|\n{}", "| *a* | *b* |\n".repeat(10_000)),
            // 1 이 아닌 번호·빈 항목은 문단을 끊지 못한다
            format!("x\n{}", "2. *a* *b*\n".repeat(10_000)),
            format!("x\n{}", "10) *a* *b*\n".repeat(10_000)),
            format!("1. # 제목\n글\n{}", "2. *a* *b*\n".repeat(10_000)),
            // 4칸 넘게 들여쓴 줄은 게으르게 이어지는 글이다(제목·울타리·항목이 아니다)
            format!("x\n{}", "     # *a* *b*\n".repeat(10_000)),
            format!("x\n{}", "     - *a* *b*\n".repeat(10_000)),
            format!("x\n    ```\n{body}"),
            format!("x\n\t~~~\n{body}"),
            // 울타리가 아닌 울타리 줄: HTML 블록·주석·수식 블록·앞맺음 안
            format!("<div>\n```\n\n{body}"),
            format!("<span>x</span>\n```\n\n```\ncode\n```\n{body}"),
            format!("<!--\n```\n-->\n{body}"),
            format!("<?php\n\n```\n?>\n{body}"),
            format!("<pre>\n\n```\n</pre>\n{body}"),
            format!("- <!--\n```\n-->\n{body}"),
            format!("$$\n```\n$$\n{body}"),
            format!("  $$\n```\n  $$\n{body}"),
            format!("---\n```\n---\n{body}"),
            format!("---\n+++\n```\n---\n{body}"),
            format!("+++\n```\n+++\n{body}"),
            // 컨테이너가 끝나면 그 안 울타리도 끝난다
            format!("> ```\n{body}"),
            format!("- ```\n{body}"),
            format!("- x\n  ```\n{body}"),
            format!("1. x\n   ~~~\n{body}"),
            format!("[^a]: ```\n{body}"),
            // 짝이 어긋난 울타리(앞의 울타리 줄이 울타리가 아니었다)
            format!("    ```\n```\n{body}```\n"),
            format!("<div>\n```\n</div>\n\n{body}```\n"),
        ] {
            assert!(scan(&attack).runs > MAX_PARA_RUNS && too_deep(&attack), "{:?} {:?}", attack.chars().take(40).collect::<String>(), scan(&attack));
        }
    }

    /// 재점검 4(2026-11-15): 문단 경계를 엄격히 봐도 보통 문서(긴 번호 목록·표·제목 많은 문서·코드)는 통과한다 — 항목·행·제목마다 따로.
    #[test]
    fn long_normal_documents_pass() {
        let numbered: String = (1..=10_000).map(|i| format!("{i}. **항목** [링크](u) *기울임*\n")).collect();
        let wrapped: String = (1..=5_000).map(|i| format!("{i}. **항목** 첫 줄\n   이어지는 줄 *기울임*\n")).collect();
        let lazy: String = (1..=5_000).map(|i| format!("{i}. **항목** 첫 줄\n게으르게 이어지는 줄 *기울임*\n")).collect();
        let loose: String = (1..=5_000).map(|i| format!("{i}. **항목**\n\n   둘째 문단 *기울임*\n")).collect();
        let nested: String = (1..=3_000).map(|i| format!("{i}. **항목**\n   - 안쪽 *하나*\n   - 안쪽 *둘*\n")).collect();
        let nested4: String = (0..3_000).map(|_| "- **항목**\n    - 안쪽 *하나*\n    - 안쪽 [둘](u)\n").collect();
        let steps: String = (1..=2_000).map(|i| format!("{i}. **단계**\n   ```sh\n   cmd --flag *.txt\n   ```\n")).collect();
        let quoted: String = (0..5_000).map(|_| "> **인용** *한 줄*\n>\n").collect();
        for fine in [
            numbered,
            wrapped,
            lazy,
            loose,
            nested,
            nested4,
            steps,
            quoted,
            "- **굵게** *기울임* [링크](u)\n".repeat(20_000),
            "* *a* **b**\n".repeat(20_000),
            "# 제목 *a* **b**\n글 *c*\n".repeat(10_000),
            "제목 *a*\n===\n\n".repeat(10_000),
            // 표는 한 문단처럼 센다(행에서 끊지 않는다) — 강조·링크가 5천 개 안쪽인 표는 통과
            format!("| 이름 | 값 |\n|---|:-:|\n{}", "| **a** | [b](c) *d* |\n".repeat(1_600)),
            format!("글 **굵게**\n| 이름 | 값 |\n|---|---|\n{}", "| **a** | 값 |\n".repeat(4_900)),
            format!("이름 | 값\n--- | ---\n{}", "| a_b | 12,300 | ~5 | [x] |\n".repeat(20_000)),
            format!("| 이름 | 값 |\n|---|---|\n{}\n", "| **a** | *d* |\n".repeat(2_000)).repeat(20),

            "> - **항목** *a*\n".repeat(20_000),
            "[^n]: 각주 **굵게** *기울임*\n".repeat(20_000),
            "***\n*a* *b*\n".repeat(10_000),
            // 0열 울타리 안은 세지 않는다
            format!("# 코드\n\n```c\n{}```\n\n글 *a*\n\n~~~\n{}~~~\n", "x* = y*;\n".repeat(20_000), "a*b*c\n".repeat(20_000)),
            // 믿지 않는 울타리(목록 안)의 코드도 보통은 통과한다: 포인터·곱셈·snake_case 는 닫을 수 있는 줄기가 아니다
            format!("1. 단계\n   ```c\n{}   ```\n", "   int *p = (*q) * 2; char **argv; my_var_name = self._private(x);\n".repeat(20_000)),
            format!("<div align=\"center\">\n```\n{}```\n</div>\n", "SELECT user_id, order_id FROM t_orders WHERE a_b = 1;\n".repeat(20_000)),
        ] {
            assert!(!too_deep(&fine), "{:?} {:?}", fine.chars().take(40).collect::<String>(), scan(&fine));
        }
    }

    /// 재점검 4(2026-11-15, 항목 5): 링크가 되지 않는 대괄호는 [`MAX_PARA_RUNS`] 가 아니라 [`MAX_PARA_BRACKETS`] 로 본다 — 대화
    /// 내보내기(줄당 대괄호 4개, 빈 줄 없음)가 2,500줄에서 원문 보기로 떨어지던 오탐. 1만 줄까지 통과한다(릴리스 0.63초).
    #[test]
    fn plain_brackets_have_their_own_limit() {
        let kakao = |lines: usize| "[홍길동] [오후 3:12] 안녕하세요 반갑습니다\n".repeat(lines);
        assert!(!too_deep(&kakao(10_000)), "{:?}", scan(&kakao(10_000)));
        assert!(!too_deep(&"[00:01:02] 자막 한 줄입니다\n".repeat(20_000)));
        assert!(!too_deep(&"x[i] = y[j];\n".repeat(10_000)));
        assert_eq!((scan(&kakao(100)).runs, scan(&kakao(100)).brackets), (0, 400));
        // 아주 많으면 대괄호만으로도 느리다(5만 줄 = 20만 개 10초)
        assert!(scan(&kakao(50_000)).brackets > MAX_PARA_BRACKETS && too_deep(&kakao(50_000)));
        assert!(too_deep(&"[a ".repeat(41_000)));
        // 링크가 될 수 있는 대괄호는 줄기로 센다: `](`, 그리고 참조 정의가 있을 수 있는 글(`]:`)의 모든 대괄호
        assert!(too_deep(&"[a](b) ".repeat(5_001)));
        let with_def = format!("{}\n[홍길동]: https://example.com\n", kakao(2_600));
        assert!(scan(&with_def).runs > MAX_PARA_RUNS && too_deep(&with_def));
        assert!(!too_deep(&format!("{}\n\n[홍길동]: https://example.com\n", kakao(2_400))));
        // 빈 줄이 문단을 끊는다
        assert!(!too_deep(&format!("{}\n", kakao(9_000)).repeat(8)));
    }

    /// 재점검 4(2026-11-15): 세지 않는 줄기(열기만 하는 `*a`)도 아주 많으면 걸린다([`MAX_PARA_MARKS`]).
    #[test]
    fn very_many_opening_marks_are_limited() {
        assert!(!too_deep(&"*a ".repeat(100_000)));
        assert!(scan(&"*a ".repeat(200_001)).marks > MAX_PARA_MARKS && too_deep(&"*a ".repeat(200_001)));
        assert!(!too_deep(&"*a \n\n".repeat(300_000)));
    }

    /// 무작위(결정적) 줄 조각으로 만든 글 수천 개를 markdown-rs 로 실제 파싱해, 셈 기계가 **문단 한가운데서 끊거나 문단 줄을
    /// 건너뛰지 않는지** 본다 — 그러면 한 문단의 셈이 실제보다 작아져 느린 글이 통과한다(재점검 4 의 우회들이 모두 이 꼴이다).
    /// 앱이 쓰는 파싱 설정 셋(미리보기 = GFM + 수식 + 앞맺음, 스크립트 = GFM + 앞맺음, 포크 기본 = GFM)에서 모두.
    /// `MDSTUDIO_DEPTH_FUZZ=개수` 로 더 돌린다(릴리스로 수백만 개 — 드문 꼴은 100만 개에 하나쯤 나온다).

    #[test]
    fn paragraph_cuts_never_fall_inside_a_real_paragraph() {
        const LINES: &[&str] = &[
            "text *a*", "more text", "x", "- item", "- ", "-", "* star *b*", "+ plus", "+", "2. two", "1. one", "1.", "7.", "10) ten", "1) one",
            "> quote", ">", "> - q item", "> # q head", "> 2. q two", ">> deep", "> ```", "# head", "#nohead", "####### seven", "## h2 ##", "```", "```rust",
            "~~~", "````", "``` a`b", "$$", "$$ x $$", "<div>", "</div>", "<!--", "-->", "<!-- c -->", "x -->", "<?php", "?>", "<pre>", "</pre>",
            "<span>s</span> t", "<br>", "| a | b |", "|---|---|", "| a |", "|---|", "a | b", "--- | ---", ":-: | -", "|*c* d", "| r1 | r2 |", "---",
            "***", "* * *", "___", "===", "- - -", "[^a]: note", "[^a]:", "[a]: url", "[a]: url \"t", "\"", "    code", "`tick", "\\", "+++", "- [ ] task",
            "- ```", "1. ```", "[^a]: ```", "- <div>", "- $$", "1. # h", "text  ", "  ", "",
        ];
        const INDENTS: &[&str] = &["", "", "", "", " ", "  ", "   ", "    ", "     ", "\t", "  \t", "> ", ">", "- ", "1. ", "   > "];
        let preview = crate::parse_options();
        let scripts = markdown::ParseOptions { constructs: markdown::Constructs { frontmatter: true, ..markdown::Constructs::gfm() }, ..markdown::ParseOptions::gfm() };
        let options = [preview, scripts, markdown::ParseOptions::gfm()];
        let count: usize = std::env::var("MDSTUDIO_DEPTH_FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(4_000);
        // (`MDSTUDIO_DEPTH_SEED=수` 로 다른 줄기를 돌린다)
        let mut seed = 0x2545_F491_4F6C_DD1Du64 ^ std::env::var("MDSTUDIO_DEPTH_SEED").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(0).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let mut failures = Vec::new();
        for _ in 0..count {
            let n = 2 + next(11);
            let mut doc = String::new();
            // 열에 하나는 앞맺음으로 시작
            match next(10) {
                0 => doc.push_str("---\n"),
                1 => doc.push_str("+++\n"),
                _ => {}
            }
            for _ in 0..n {
                doc.push_str(INDENTS[next(INDENTS.len())]);
                doc.push_str(LINES[next(LINES.len())]);
                doc.push('\n');
            }
            for o in &options {
                if cut_inside_paragraph(&doc, o).is_some() {
                    // 줄을 하나씩 빼 가며 가장 짧은 실패 글로 줄인다
                    let mut lines: Vec<&str> = doc.lines().collect();
                    let mut i = 0;
                    while i < lines.len() {
                        let mut fewer = lines.clone();
                        fewer.remove(i);
                        if cut_inside_paragraph(&(fewer.join("\n") + "\n"), o).is_some() {
                            lines = fewer;
                        } else {
                            i += 1;
                        }
                    }
                    let small = lines.join("\n") + "\n";
                    let why = cut_inside_paragraph(&small, o).unwrap_or_default();
                    failures.push(format!("{why}\n{small:?}\n(원래 글 {doc:?})"));
                }
            }
            if failures.len() >= 5 {
                break;
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    }

    /// 실제 파싱의 문단(여러 줄 setext 제목의 글 포함) 줄 범위 안에서 셈 기계가 끊거나 건너뛴 줄이 있으면 그 까닭.
    fn cut_inside_paragraph(text: &str, options: &markdown::ParseOptions) -> Option<String> {
        fn collect(node: &Node, out: &mut Vec<(usize, usize)>) {
            match node {
                Node::Paragraph(p) => out.extend(p.position.as_ref().map(|p| (p.start.line, p.end.line))),
                // setext 제목: 밑줄 줄을 뺀 글 줄들
                Node::Heading(h) => out.extend(h.position.as_ref().filter(|p| p.end.line > p.start.line).map(|p| (p.start.line, p.end.line - 1))),
                _ => {}
            }
            for c in node.children().into_iter().flatten() {
                collect(c, out);
            }
        }
        let root = crate::safe::guard(|| markdown::to_mdast(text, options).ok()).flatten()?;
        let mut machine = Paragraphs::new(text.as_bytes());
        let steps: Vec<Step> =
            split_lines(text.as_bytes()).map(|l| if l.iter().all(|&b| is_space(b)) { machine.blank() } else { machine.line(l) }).collect();
        let mut paragraphs = Vec::new();
        collect(&root, &mut paragraphs);
        for (a, b) in paragraphs {
            // 줄 번호는 1부터
            for line in a..=b {
                let s = steps.get(line - 1)?;
                if s.skipped {
                    return Some(format!("문단 {a}~{b} 의 {line}째 줄을 건너뛰었다"));
                }
                if line > a && (s.before || steps[line - 2].after) {
                    return Some(format!("문단 {a}~{b} 을 {line}째 줄 앞에서 끊었다"));
                }
            }
        }
        None
    }

    /// 재점검 4(2026-11-15): [`paren_title_cost`] 자체가 제곱이던 결함 — 공백 없는 `](](](…` 는 `](` 마다 글 끝까지 훑었다(릴리스
    /// 8만 번 2.6초, `](<` 8만 번 8.3초). 기억([`Seek`])을 넣은 뒤로는 몇 MB 한 줄도 바로 끝난다. 다른 셈들도 같은 글로 본다.
    #[test]
    fn the_guard_itself_is_linear() {
        let big = |unit: &str, bytes: usize| unit.repeat(bytes / unit.len());
        for text in [
            big("](", 250_000),
            big("](", 6_000_000),
            big("](<", 6_000_000),
            big("](x", 6_000_000),
            // `](` 들이 긴 공백 줄기 하나를 함께 본다
            format!("{}{}(", big("](", 2_000_000), " ".repeat(2_000_000)),
            format!("{}\n{}(", big("](", 2_000_000), "\t".repeat(2_000_000)),
            big("]( ", 6_000_000),
            big("](\n", 6_000_000),
            big("](a\\", 6_000_000),
            big("<!--", 6_000_000),
            big("<!x", 6_000_000),
            big("*a ", 6_000_000),
            big("[^a]: ", 6_000_000),
            big("\\", 6_000_000),
            big("- ", 6_000_000),
            // 표시가 끝없이 이어지는 한 줄(줄 머리 읽기가 재귀하면 스택이 넘친다)
            big("+ ", 6_000_000),
            big("1. ", 6_000_000),
            big("> ", 6_000_000),
            big(">", 6_000_000),
            big("- + ", 6_000_000),
            big("> - 1. ", 6_000_000),
            big("[^a]: > ", 6_000_000),
            format!("x\n{}", big("    + ", 6_000_000)),
            big("| ", 6_000_000),
            big("<!-- --> ", 6_000_000),
            big("$$", 6_000_000),
            big("---\n", 6_000_000),
            big("\u{feff}", 6_000_000),

        ] {
            let t = std::time::Instant::now();
            let _ = (paren_title_cost(&text), html_open_cost(&text), scan(&text), too_deep(&text));
            // 디버그 빌드에서도 넉넉하다(제곱이면 몇 분~몇 시간)
            assert!(t.elapsed() < std::time::Duration::from_secs(20), "{:?} … {}바이트: {:?}", &text[..12], text.len(), t.elapsed());
        }
    }

    /// 기억을 쓰는 공백 건너뛰기가 기억 없는 것과 같은 답을 낸다(자리가 앞뒤로 오가도).
    #[test]
    fn seeking_gap_matches_the_plain_one() {
        let text = b"](  \t\n  a](\r\n\r\n b]( \r c](\n\n](x \t (  ](<y>  \n\t(z";
        let (mut a, mut b) = (Seek::default(), Seek::default());
        for j in (0..=text.len() + 1).chain((0..=text.len()).rev()).chain([3, 3, 0, 9, 4]) {
            assert_eq!(skip_title_gap_seek(text, j, &mut a, &mut b), skip_title_gap(text, j), "{j}");
        }
    }


    /// 재점검 3(2026-11-15): 닫히지 않은 HTML 주석·처리 명령·CDATA·선언이 많은 글은 원문 보기(파싱 3~10초 대신).
    #[test]
    fn unclosed_html_is_too_costly() {
        for attack in [
            "x <!-- b ".repeat(10_000),
            "x <!-- b\n".repeat(5_000),
            "x <? b ".repeat(10_000),
            "x <![CDATA[ b ".repeat(10_000),
            "x <!X b ".repeat(10_000),
            "x <!-- b\r\n".repeat(5_000),
            format!("| a |\n|---|\n| {} |\n", "x <!-- b ".repeat(5_000)),
        ] {
            let t = std::time::Instant::now();
            assert!(html_open_cost(&attack) > MAX_HTML_SCAN && too_deep(&attack), "{:?}", &attack[..12]);
            assert!(t.elapsed() < std::time::Duration::from_millis(500));
        }
        for fine in [
            "x <!-- b --> ".repeat(10_000),
            "x <? b ?> ".repeat(10_000),
            "x <!X b> ".repeat(10_000),
            // (`[`·`]` 는 구분 기호 줄기로도 센다 — 넉넉한 쪽)
            "x <![CDATA[ b ]]> ".repeat(2_000),
            "x <!-- b\n\n".repeat(10_000),
            "<a href=\"x\">b</a> <span>c</span> ".repeat(10_000),
            format!("<!-- 하나 {}", "y ".repeat(1_000_000)),
        ] {
            assert!(html_open_cost(&fine) <= MAX_HTML_SCAN && !too_deep(&fine), "{:?}", &fine[..12]);
        }
        assert_eq!(html_open_cost("<!-- a --> <? b"), 7 + 4);
        assert_eq!(html_open_cost("<!X a\n\nb>"), 6);
    }

    /// 재점검(2026-11-15): 닫히지 않은 괄호 제목이 많은 글은 원문 보기(파싱 5~12초 대신). 닫힌 제목·따옴표 제목·보통 링크는 통과.
    #[test]
    fn unclosed_paren_titles_are_too_costly() {
        for attack in [
            "[a](b (".repeat(10_000),
            "[ (](".repeat(10_000),
            "[a](<b> (".repeat(10_000),
            "[a](b\n(".repeat(10_000),
            "[a](b\r\n(".repeat(10_000),
            "[a](b (\\)".repeat(10_000),
        ] {
            let t = std::time::Instant::now();
            assert!(paren_title_cost(&attack) > MAX_TITLE_SCAN && too_deep(&attack), "{:?}", &attack[..12]);
            assert!(t.elapsed() < std::time::Duration::from_millis(500));
        }
        for fine in [
            "[a](b (x)) ".repeat(10_000),
            "[a](b \"t\") ".repeat(10_000),
            "[a](b \"".repeat(10_000),
            "[a](u) ".repeat(10_000),
            "- [a](u)\n".repeat(10_000),
            // 빈 줄이 문단을 끊는다
            "[a](b (\n\n".repeat(10_000),
            // 하나뿐인 닫히지 않은 제목은 글 끝까지 한 번
            format!("[a](b (x {}", "y ".repeat(1_000_000)),
        ] {
            assert!(paren_title_cost(&fine) <= MAX_TITLE_SCAN, "{:?}", &fine[..12]);
        }
        assert_eq!(paren_title_cost("[a](b (cd) [e](f (g"), 3 + 2);
        assert_eq!(paren_title_cost("[a](b (c\n\nd)"), 3);
    }

    /// 글 하나의 실제 파싱 결과와 셈 기계의 줄별 결정을 찍는다(퍼즈 실패를 들여다볼 때 — `MDSTUDIO_DEPTH_DOC='a\nb'`, `\n`·`\t` 는 풀어 읽는다).
    #[test]
    #[ignore]
    fn show_paragraph_cuts() {
        let Ok(doc) = std::env::var("MDSTUDIO_DEPTH_DOC") else { return };
        let doc = doc.replace("\\n", "\n").replace("\\t", "\t");
        let mut machine = Paragraphs::new(doc.as_bytes());
        println!
("줄  앞끊음 뒤끊음 건너뜀");
        for (i, l) in split_lines(doc.as_bytes()).enumerate() {
            let s = if l.iter().all(|&b| is_space(b)) { machine.blank() } else { machine.line(l) };
            println!("{:>3} {:<5} {:<5} {:<5} {:?}", i + 1, s.before, s.after, s.skipped, String::from_utf8_lossy(l));
        }
        println!("{:#?}", markdown::to_mdast(&doc, &crate::parse_options()));
    }

    /// 실제 .md 모음에서 원문 보기로 떨어지는 글이 없는가(오탐). `MDSTUDIO_DEPTH_CORPUS=폴더` 로 돌린다.
    #[test]
    #[ignore]
    fn corpus_has_no_false_positives() {
        let Ok(root) = std::env::var("MDSTUDIO_DEPTH_CORPUS") else { return };
        let (mut n, mut bad, mut worst) = (0usize, Vec::new(), (0u64, String::new()));
        let mut stack = vec![std::path::PathBuf::from(root)];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() {
                    if !p.file_name().is_some_and(|f| f == "target" || f == ".git" || f == "node_modules") {
                        stack.push(p);
                    }
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")) {
                    let Ok(t) = std::fs::read_to_string(&p) else { continue };
                    n += 1;
                    let c = paren_title_cost(&t);
                    if c > worst.0 {
                        worst = (c, p.display().to_string());
                    }
                    if too_deep(&t) {
                        bad.push(p.display().to_string());
                    }
                }
            }
        }
        println!("md {n}개, 괄호 제목 비용 최대 {} ({})", worst.0, worst.1);
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// 실측(릴리스로 돌릴 것): markdown-rs 가 모양마다 얼마나 걸리는가, 검사가 그 글을 어떻게 보는가.
    /// `cargo test --release -p md-studio-preview --lib measure_markdown_rs -- --ignored --nocapture`
    /// (`MDSTUDIO_MEASURE=이름 일부` 로 고른다.)
    #[test]
    #[ignore]
    fn measure_markdown_rs() {
        let only = std::env::var("MDSTUDIO_MEASURE").unwrap_or_default();
        let shapes: Vec<(&str, String)> = vec![
            // 항목 4: 문단을 끊지 않는 줄 머리
            ("hash-nospace 10k", "#x *a* *b*\n".repeat(5_000)),
            ("hash-nospace 20k", "#x *a* *b*\n".repeat(10_000)),
            ("pipe-notable 20k", "|*a* *b*\n".repeat(10_000)),
            ("two-dot 20k", format!("x\n{}", "2. *a* *b*\n".repeat(10_000))),
            ("lazy-fence 20k", format!("x\n    ```\n{}", "*a* *b*\n".repeat(10_000))),
            ("indent-hash 20k", format!("x\n{}", "     # *a* *b*\n".repeat(10_000))),
            ("html-fence 20k", format!("<div>\n```\n\n{}", "*a* *b*\n".repeat(10_000))),
            ("comment-fence 20k", format!("<!--\n```\n-->\n{}", "*a* *b*\n".repeat(10_000))),
            ("math-fence 20k", format!("$$\n```\n$$\n{}", "*a* *b*\n".repeat(10_000))),
            ("front-fence 20k", format!("---\n```\n---\n{}", "*a* *b*\n".repeat(10_000))),
            ("quote-fence 20k", format!("> ```\n{}", "*a* *b*\n".repeat(10_000))),
            ("item-fence 20k", format!("- ```\n{}", "*a* *b*\n".repeat(10_000))),
            ("empty-item 20k", format!("x\n{}", "-\n*a* *b*\n".repeat(10_000))),
            ("footdef 20k", format!("x\n{}", "[^a]: *a* *b*\n".repeat(10_000))),
            // 정상 문서 모양
            ("list 1..N 20k", (1..=10_000).map(|i| format!("{i}. *a* *b*\n")).collect()),
            ("table 20k", format!("| a | b |\n|---|---|\n{}", "| *a* | *b* |\n".repeat(10_000))),
            ("headings 20k", "# *a* *b*\n".repeat(10_000)),
            // 항목 5: 대괄호
            ("kakao 10k줄", "[홍길동] [오후 3:12] 안녕하세요 반갑습니다\n".repeat(10_000)),
            ("kakao 50k줄", "[홍길동] [오후 3:12] 안녕하세요 반갑습니다\n".repeat(50_000)),
            ("subtitle 50k줄", "[00:01:02] 자막 한 줄입니다\n".repeat(50_000)),
            ("[a] 20k", "[a] ".repeat(20_000)),
            ("[a] 20k + def", format!("{}\n\n[a]: x\n", "[a] ".repeat(20_000))),
            ("[a][b] 20k", "[a][b] ".repeat(10_000)),
            ("[a](b) 20k", "[a](b) ".repeat(10_000)),
            ("[^a] 20k", "[^a] ".repeat(10_000)),
            ("[ only 40k", "[a ".repeat(40_000)),
            ("] only 40k", "a] ".repeat(40_000)),
            ("a[i] code-ish 40k", "x[i] = y[j];\n".repeat(10_000)),
            ("![a] 20k", "![a] ".repeat(20_000)),
            ("[a]: 20k", "[a]: ".repeat(20_000)),
            ("[a]( 20k", "[a]( ".repeat(20_000)),
            ("[[a]] 20k", "[[a]] ".repeat(10_000)),
            // 대조: 대괄호 없는 같은 크기 글, 각주 참조(정의 있음), 강조 표시의 기댐 종류
            ("plain 10k줄", "홍길동 오후 3:12 안녕하세요 반갑습니다 한 줄\n".repeat(10_000)),
            ("plain 50k줄", "홍길동 오후 3:12 안녕하세요 반갑습니다 한 줄\n".repeat(50_000)),
            ("[^a] 20k + def", format!("{}\n\n[^a]: x\n", "[^a] ".repeat(10_000))),
            ("a_b 40k", "a_b ".repeat(40_000)),
            ("a*b 40k", "a*b ".repeat(40_000)),
            ("*a 40k", "*a ".repeat(40_000)),
            ("a* 40k", "a* ".repeat(40_000)),
            ("_a 40k", "_a ".repeat(40_000)),
            ("a_ 40k", "a_ ".repeat(40_000)),
            (" * 40k", "a * ".repeat(40_000)),
            ("~~a 40k", "~~a ".repeat(40_000)),
            ("a~b 40k", "a~b ".repeat(40_000)),
            // 짝 맞추기 비용이 무엇에 비례하는가(짝 4천 개 + 다른 것 10만 개)
            ("mix 짝 4k만", "*a* ".repeat(4_000)),
            ("mix 여는것 100k+닫는것 4k", format!("{}{}", "*a ".repeat(100_000), "a* ".repeat(4_000))),
            ("mix a_b 100k+짝 4k", format!("{}{}", "a_b ".repeat(100_000), "*a* ".repeat(4_000))),
            ("mix ' * ' 100k+짝 4k", format!("{}{}", "a * ".repeat(100_000), "*a* ".repeat(4_000))),
            ("mix 글 100k+짝 4k", format!("{}{}", "ab ".repeat(100_000), "*a* ".repeat(4_000))),
            ("mix [x] 20k+짝 4k", format!("{}{}", "[x] ".repeat(20_000), "*a* ".repeat(4_000))),
            ("mix 여는것 100k만", "*a ".repeat(100_000)),
            ("mix [ 80k", "[a ".repeat(80_000)),
            ("mix [a] 40k", "[a] ".repeat(40_000)),
            // markdown-rs 의 표 상태 누수: 앞의 실패한 구성이 남긴 셈 때문에 머리·구분 줄이 맞는 표가 문단이 된다(퍼즈 시험이 찾았다)
            ("table-leak 20k", format!("| a |\n> $$ x $$\n  # head\n| r1 | r2 |\n  |---|---|\n{}", "| *a* | *b* |\n".repeat(10_000))),
            ("def-title-fence 20k", format!("[a]: b \"t\n```\n\"\n\n{}", "*a* *b*\n".repeat(10_000))),
            ("para|table 20k", format!("x\n| a | b |\n|---|---|\n{}", "| *a* | *b* |\n".repeat(10_000))),
            ("item-heading-lazy 20k", format!("1. # h\ntext\n{}", "2. *a* *b*\n".repeat(10_000))),
        ];
        for (name, text) in shapes {
            if !name.contains(&only) {
                continue;
            }
            let t = std::time::Instant::now();
            let s = scan(&text);
            let deep = too_deep(&text);
            let scan_ms = t.elapsed().as_secs_f64() * 1000.0;
            let t = std::time::Instant::now();
            let ok = crate::safe::guard(|| markdown::to_mdast(&text, &crate::parse_options()).is_ok());
            println!("{name:24} {:>7}KB 파싱 {:>8.0}ms 검사 {scan_ms:>6.1}ms 거절={deep} runs={} {ok:?}", text.len() / 1024, t.elapsed().as_secs_f64() * 1000.0, s.runs);
        }
    }

    /// 실측(릴리스): 검사 자체가 글 길이에 선형인가. `cargo test --release -p md-studio-preview --lib measure_guard_itself -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn measure_guard_itself() {
        for (name, unit) in [("](", "]("), ("](<", "](<"), ("<!--", "<!--"), ("*a ", "*a "), ("[^a]: ", "[^a]: "), ("](x (", "](x (")] {
            for n in [20_000usize, 40_000, 80_000, 125_000, 1_000_000] {
                let text = unit.repeat(n);
                let t = std::time::Instant::now();
                let (p, h) = (paren_title_cost(&text), html_open_cost(&text));
                let cost_ms = t.elapsed().as_secs_f64() * 1000.0;
                let t = std::time::Instant::now();
                let s = scan(&text);
                println!("{name:8} ×{n:>8} {:>6}KB 비용 셈 {cost_ms:>9.1}ms 줄 셈 {:>7.1}ms ({p} {h} {s:?})", text.len() / 1024, t.elapsed().as_secs_f64() * 1000.0);
                if cost_ms > 20_000.0 {
                    break;
                }
            }
        }
    }

    #[test]
    fn plain_root_covers_whole_text() {
        let t = "a\n>b\nc";
        let Node::Root(r) = plain_root(t) else { panic!() };
        let Node::Code(c) = &r.children[0] else { panic!() };
        assert_eq!(c.value, t);
        let p = c.position.as_ref().unwrap();
        assert_eq!((p.end.line, p.end.column, p.end.offset), (3, 2, t.len()));
        assert_eq!(plain_html("<a>&"), "<pre><code>&lt;a&gt;&amp;</code></pre>\n");
    }
}
