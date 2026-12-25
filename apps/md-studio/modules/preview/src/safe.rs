//! markdown-rs 를 부르는 **유일한 길**(앱 쪽): 파서가 panic 해도 앱이 죽지 않게 가둔다.
//!
//! markdown-rs 1.0.0 은 어떤 글에서 panic 한다(`a\n---\n---\nb\n===` → "Cannot push to non-parent"). 미리보기·블록 지도·각주·
//! 미리보기·내보내기·스크립트가 모두 이 함수를 지나므로 그 글을 넣어도 결과가 비거나(파싱 실패와 같게) 대비책으로 간다.
//!
//! 가둔 panic 은 앱의 panic 훅(크래시 보고서를 쓴다)에 알리지 않아야 한다 — 글자를 칠 때마다 보고서가 쌓이므로.
//! [`contained_panic`] 이 참이면 그 panic 은 이 함수가 받는 중이다(앱의 훅이 묻고 건너뛴다, `main.rs`).

use std::cell::Cell;

use markdown::ParseOptions;
use markdown::mdast::Node;

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// 지금 스레드가 [`guard`] 안이다(앱 panic 훅이 가둔 panic 을 크래시로 적지 않게 묻는다).
pub fn contained_panic() -> bool {
    DEPTH.with(|d| d.get() > 0)
}

/// `f` 를 부르되 panic 이면 `None`. 안에서 난 panic 은 [`contained_panic`] 이 참인 동안 일어난다.
pub fn guard<R>(f: impl FnOnce() -> R) -> Option<R> {
    DEPTH.with(|d| d.set(d.get() + 1));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    r.ok()
}

/// 미리보기와 같은 설정([`crate::parse_options`])으로 파싱. 실패·panic 이면 `None`.
///
/// 홀로 선 `\r` 은 공백으로 읽는다([`lone_cr_to_space`] — 편집기와 같은 줄 수). 내보내기·스크립트([`parse_with`])는 그대로다.
pub fn parse(text: &str) -> Option<Node> {
    parse_with(&lone_cr_to_space(text), &crate::parse_options())
}

/// 홀로 선 `\r`(뒤에 `\n` 이 없는 것, 옛 맥 줄 끝)을 공백 한 바이트로 바꾼 사본(없으면 빌린 그대로).
///
/// 편집기(포크 `RopeExt` 가 줄을 `LineType::LF` 로 센다 — 포크 시험 「A lone CR is an ordinary character」)는 `\n` 만 줄
/// 바꿈으로 보는데 markdown-rs 는 `\r` 도 줄 끝으로 읽어 미리보기 줄 번호(블록 지도·줄 동기화)가 편집기와 어긋났고, 그래서
/// 구간 자르기([`crate::segment`])가 그런 문서를 통째로 파싱했다(10만 줄이면 약 10초). 미리보기는 편집기에 보이는 대로 한 줄로
/// 읽는다. 바이트 길이·자리는 그대로라 파싱 결과의 자리를 원문에 그대로 쓸 수 있다. 파일에서 연 글은 이미 LF 로 맞춰지므로
/// (`md_studio_document::normalize_to_lf`) 보통은 바뀌지 않는다(빌린 그대로, 한 번 훑기).
pub fn lone_cr_to_space(text: &str) -> std::borrow::Cow<'_, str> {
    let b = text.as_bytes();
    let lone = |i: usize| b[i] == b'\r' && b.get(i + 1) != Some(&b'\n');
    let Some(first) = (0..b.len()).find(|&i| lone(i)) else { return std::borrow::Cow::Borrowed(text) };
    let mut out = b.to_vec();
    for i in first..b.len() {
        if lone(i) {
            out[i] = b' ';
        }
    }
    // ASCII 한 바이트를 ASCII 한 바이트로 바꿨을 뿐이라 UTF-8 그대로다
    std::borrow::Cow::Owned(String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned()))
}

/// [`lone_cr_to_space`] 를 제자리에서.
pub fn clear_lone_cr(text: &mut String) {
    if let std::borrow::Cow::Owned(t) = lone_cr_to_space(text) {
        *text = t;
    }
}

/// 설정을 골라 파싱(내보내기·스크립트처럼 자기 설정을 쓰는 곳). 실패·panic 이면 `None`.
///
/// 너무 깊게 겹친 글([`crate::depth::too_deep`], docs/93 M1 — 스택 넘침은 `catch_unwind` 로 못 잡는다)은 파싱하지 않고
/// 원문 보기(코드 블록 하나, [`crate::depth::plain_root`])를 돌려준다(포크 TextView 와 같은 모양 — 블록 지도가 맞는다).
pub fn parse_with(text: &str, options: &ParseOptions) -> Option<Node> {
    if crate::depth::too_deep(text) {
        return Some(crate::depth::plain_root(text));
    }
    guard(|| markdown::to_mdast(text, options).ok()).flatten()
}

/// 너무 깊은 글을 거절할 때의 까닭.
pub const TOO_DEEP: &str = "markdown nesting too deep";

/// [`parse_with`] 와 같되 실패 까닭을 글로(스크립트 API 가 오류를 돌려준다). 너무 깊은 글은 [`TOO_DEEP`] 오류.
pub fn parse_with_reason(text: &str, options: &ParseOptions) -> Result<Node, String> {
    if crate::depth::too_deep(text) {
        return Err(TOO_DEEP.to_string());
    }
    match guard(|| markdown::to_mdast(text, options).map_err(|e| e.to_string())) {
        Some(r) => r,
        None => Err("markdown parser panicked".to_string()),
    }
}

/// HTML 로(내보내기). 실패·panic 이면 `None`. 너무 깊은 글은 원문을 `<pre><code>` 로.
pub fn to_html(text: &str, options: &markdown::Options) -> Option<String> {
    if crate::depth::too_deep(text) {
        return Some(crate::depth::plain_html(text));
    }
    guard(|| markdown::to_html_with_options(text, options).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// markdown-rs 1.0.0 이 panic 하는 글.
    pub(crate) const PANICS: &str = "a\n---\n---\nb\n===\n";

    #[test]
    fn panic_is_contained_and_flagged() {
        let raw = std::panic::catch_unwind(|| markdown::to_mdast(PANICS, &crate::parse_options()).is_ok());
        assert!(raw.is_err(), "markdown-rs 결함이 고쳐졌으면 이 시험의 앞부분을 지운다");
        let seen = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        assert!(parse(PANICS).is_none());
        assert!(parse_with_reason(PANICS, &crate::parse_options()).is_err());
        assert!(guard(|| {
            seen.store(contained_panic(), std::sync::atomic::Ordering::Relaxed);
        })
        .is_some());
        assert!(seen.load(std::sync::atomic::Ordering::Relaxed));
        assert!(!contained_panic());
        assert!(parse("# 제목\n\n본문").is_some());
    }

    #[test]
    fn lone_cr_becomes_space() {
        assert!(matches!(lone_cr_to_space("a\r\nb\n"), std::borrow::Cow::Borrowed(_)));
        assert_eq!(lone_cr_to_space("\ra\rb\r\n가\r"), " a b\r\n가 ");
        let mut s = String::from("x\r\ry\r");
        clear_lone_cr(&mut s);
        assert_eq!(s, "x  y ");
        // 편집기처럼 한 줄: 제목으로 읽지 않는다
        let Some(Node::Root(r)) = parse("a\r# b") else { panic!() };
        assert!(matches!(r.children.as_slice(), [Node::Paragraph(_)]));
    }

    /// 앱 경로가 모두 이 글을 견딘다(블록 지도·각주·제목 색·한 번 파싱).
    #[test]
    fn app_paths_survive_the_panicking_text() {
        assert_eq!(crate::blocks::BlockMap::build(PANICS).len(), 0);
        let _ = crate::footnote::Footnotes::build(PANICS);
        let _ = crate::build_side(PANICS);
        assert!(crate::liveblock::live_blocks(PANICS).is_empty());
        assert!(crate::liveblock::live_inline_math(PANICS).is_empty());
        assert!(crate::livemark::live_marks(PANICS, None).is_empty());
        assert!(crate::srccolor::color_spans(PANICS).is_empty());
    }

    /// docs/93 M1: 스택을 넘기는(프로세스를 죽이는) 글·몇 제곱으로 느린 글은 파싱 앞에서 걸러 원문 보기로.
    /// 이 시험은 사전 검사를 지나는 길만 부른다(검사가 빠지면 시험 프로세스가 죽거나 몇 분 걸린다).
    #[test]
    fn deep_nesting_falls_back_to_plain_view() {
        let quotes = format!("{}a\n", ">".repeat(10_000));
        let mut list = String::new();
        for i in 0..2_000 {
            list.push_str(&"  ".repeat(i));
            list.push_str("- x\n");
        }
        // 재점검(2026-11-15): 각주 정의 뒤 인용·CR 단독 줄 끝 들여쓴 목록
        let footnote = format!("[^a]: {}x\n", "> ".repeat(20_000));
        let cr_list: String = (0..2_000).map(|i| format!("{}- x\r", "  ".repeat(i))).collect();
        // 홀로 선 `\r` 은 미리보기에서 공백(편집기처럼 한 줄 글)이라 깊지 않다 — 내보내기 길(`parse_with`)은 그대로 줄로 세어 거절한다
        let t = std::time::Instant::now();
        let Some(Node::Root(root)) = parse(&cr_list) else { panic!("한 줄 글") };
        assert!(!matches!(root.children.as_slice(), [Node::Code(_)]));
        assert!(t.elapsed() < std::time::Duration::from_secs(2), "{:?}", t.elapsed());
        assert_eq!(parse_with_reason(&cr_list, &crate::parse_options()).unwrap_err(), TOO_DEEP);
        for text in [&quotes, &list, &footnote] {
            let t = std::time::Instant::now();
            let Some(Node::Root(root)) = parse(text) else { panic!("원문 보기 뿌리") };
            assert!(matches!(root.children.as_slice(), [Node::Code(c)] if c.value == *text));
            assert_eq!(parse_with_reason(text, &crate::parse_options()).unwrap_err(), TOO_DEEP);
            assert!(to_html(text, &markdown::Options::gfm()).unwrap().starts_with("<pre><code>"));
            // 앱 경로도 견딘다
            let _ = crate::build_side(text);
            let _ = crate::livemark::live_marks(text, None);
            let _ = crate::srccolor::color_spans(text);
            assert!(t.elapsed() < std::time::Duration::from_secs(2), "{:?}", t.elapsed());
        }
        // 보통 깊이는 그대로 파싱
        let Some(Node::Root(root)) = parse("> > 인용\n\n- a\n  - b\n") else { panic!() };
        assert!(!matches!(root.children.as_slice(), [Node::Code(_)]));
    }
}
