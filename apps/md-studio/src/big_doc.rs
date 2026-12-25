//! 큰 마크다운 문서의 창 방식 구문 해석(2026-11-12, 사용자 「대용량 파일에서의 속도가 우리가 이길 수 있는 몇 안 되는 지점」).
//!
//! tree-sitter 는 문서 전체를 읽는다 — 41 MB 마크다운은 처음 9초, 가운데를 고치면 그 뒤를 다시 읽느라 3.3초 + 인라인 문법 1.9초
//! (릴리스, 배경). 그동안 색과 접기가 늦다. 그래서 2 MB([`BIG_DOC_MIN_BYTES`]) 이상인 문서는 **화면 둘레 구간만** 해석한다(포크
//! `lumi_big_doc.rs`·`input_adapter.rs`). 포크는 언어를 모른다 — 마크다운을 아는 두 가지를 여기서 준다:
//!
//! - [`window`]: 보이는 범위 앞뒤로 [`MARGIN`] 을 둔 구간을, **해석을 시작해도 되는 줄**에서 자른다 = 울타리 코드 블록 밖의
//!   빈 줄 다음 줄. 울타리 안에서 시작하면 닫는 울타리가 여는 울타리로 읽혀 그 뒤가 통째로 코드 색이 된다. 울타리 안팎은 문서
//!   처음부터 줄 머리만 훑어 센다(41 MB 에 수십 ms, 배경).
//! - [`folds`]: 문서 전체 접기 후보 — 원본 규칙의 줄 훑기(`md_studio_editing::fold`, 접기 명령이 쓰는 것과 같다). 창 트리는 창
//!   밖을 모르므로 트리에서 뽑지 않는다.
//!
//! 한계: 인용·목록 안에 들여 쓴 울타리도 울타리로 센다(앞 공백·`>` 를 떼고 본다) — 네 칸 들여쓰기 코드 안의 ``` 줄을 울타리로
//! 잘못 셀 수 있다(드물다, 그 경우 그 창의 색만 어긋난다). HTML 블록은 따지지 않는다.

use std::ops::Range;
use std::sync::Arc;

use gpui_kit::component::highlighter::{BigDocSupport, set_big_doc_support};
use gpui_kit::component::input::{FoldRange, Rope};

/// 보이는 범위 앞뒤로 더 해석해 두는 양. 포크는 보이는 범위가 창 가장자리 64 KB 안으로 오면 새 창을 만든다.
const MARGIN: usize = 256 * 1024;
/// 안전한 줄을 이만큼 찾지 못하면(빈 줄 없는 거대한 표·울타리) 그냥 줄 처음에서 자른다 — 창이 끝없이 커지지 않게.
const CAP: usize = 1 << 20;
/// 줄마다 보는 머리 길이(울타리 표식과 빈 줄 판정에 충분하다).
const HEAD: usize = 80;

/// 앱을 띄울 때 한 번: 마크다운의 큰 문서 지원을 건다.
pub(crate) fn install() {
    set_big_doc_support("markdown", Some(BigDocSupport { window: Arc::new(window), folds: Some(Arc::new(folds)) }));
}

/// 문서 전체 접기 후보(배경 스레드).
fn folds(text: &Rope) -> Vec<FoldRange> {
    // 아주 큰 문서(32 MB~)는 접기 후보를 만들지 않는다 — 글 전체 사본과 후보 90만 개가 일시·상시로 수백 MB 다(2026-11-18, 큰 파일 모드)
    if text.len() >= crate::lint_marks::LINT_MAX_BYTES {
        return Vec::new();
    }
    md_studio_editing::fold::fold_ranges(&text.to_string()).into_iter().filter(|f| f.to_line > f.from_line).map(|f| FoldRange::new(f.from_line, f.to_line)).collect()
}

/// 열린 울타리(표식 글자, 길이).
type Fence = (u8, usize);

/// 줄 머리(`head`, 줄 전체 길이 `len`)가 울타리를 열거나 닫는가를 반영한다.
fn step_fence(open: &mut Option<Fence>, head: &[u8], len: usize) {
    let lead = head.iter().take_while(|b| matches!(b, b' ' | b'\t' | b'>')).count();
    let body = &head[lead..];
    let Some(&marker) = body.first().filter(|b| matches!(b, b'`' | b'~')) else { return };
    let run = body.iter().take_while(|b| **b == marker).count();
    if run < 3 {
        return;
    }
    let rest = &body[run..];
    match *open {
        None => {
            // 백틱 울타리의 정보 글에는 백틱이 올 수 없다(한 줄 인라인 코드 ```x``` 는 울타리가 아니다)
            if marker == b'`' && rest.contains(&b'`') {
                return;
            }
            *open = Some((marker, run));
        }
        Some((m, n)) => {
            // 닫는 울타리: 같은 글자, 여는 것 이상 길이, 뒤는 공백뿐(머리 안에서 줄이 끝나야 안다)
            if m == marker && run >= n && len <= HEAD && rest.iter().all(|b| b.is_ascii_whitespace()) {
                *open = None;
            }
        }
    }
}

/// `wanted`(보이는 바이트 범위)를 담는 창. 처음은 안전한 줄 처음, 끝은 안전한 줄 처음이거나 글 끝.
pub(crate) fn window(text: &Rope, wanted: Range<usize>) -> Range<usize> {
    let len = text.len();
    let want_start = wanted.start.min(len).saturating_sub(MARGIN);
    let want_end = (wanted.end.min(len) + MARGIN).min(len);
    // 훑는 상태
    let mut open: Option<Fence> = None;
    let mut prev_blank = true; // 문서 처음은 안전하다
    let (mut start, mut end) = (0usize, None::<usize>);
    // 안전하지 않아도 되는 대비책: `want_start` 이하의 마지막 줄 처음
    let mut line_before = 0usize;
    // 지금 줄
    let (mut line_start, mut line_len) = (0usize, 0usize);
    let mut head: Vec<u8> = Vec::with_capacity(HEAD);

    let mut offset = 0usize;
    'scan: while offset < len {
        let (chunk, chunk_start) = text.chunk(offset);
        let bytes = &chunk.as_bytes()[offset - chunk_start..];
        let mut at = 0usize;
        while at < bytes.len() {
            // 줄 처음에서: 여기서 시작해도 되는가
            if line_len == 0 && head.is_empty() {
                let here = offset + at;
                debug_assert_eq!(here, line_start);
                if here <= want_start {
                    line_before = here;
                }
                if prev_blank && open.is_none() {
                    if here <= want_start {
                        start = here;
                    } else if here >= want_end {
                        end = Some(here);
                        break 'scan;
                    }
                }
                // 안전한 끝을 너무 오래 못 찾으면 줄 처음에서 자른다
                if here >= want_end + CAP {
                    end = Some(here);
                    break 'scan;
                }
            }
            let rest = &bytes[at..];
            let nl = rest.iter().position(|b| *b == b'\n');
            let seg = &rest[..nl.unwrap_or(rest.len())];
            let room = HEAD - head.len();
            head.extend_from_slice(&seg[..seg.len().min(room)]);
            line_len += seg.len();
            match nl {
                Some(i) => {
                    step_fence(&mut open, &head, line_len);
                    prev_blank = line_len <= HEAD && head.iter().all(|b| b.is_ascii_whitespace());
                    at += i + 1;
                    line_start = offset + at;
                    line_len = 0;
                    head.clear();
                }
                // 줄이 다음 조각으로 이어진다(남은 글이 비어 있지 않았으니 줄 길이가 0 이 아니다 — 줄 처음 판정은 다시 돌지 않는다)
                None => at = bytes.len(),
            }
        }
        offset = chunk_start + chunk.len();
    }
    // 안전한 처음이 너무 멀면(빈 줄 없는 긴 구간) 가까운 줄 처음에서
    if want_start - start > CAP {
        start = line_before;
    }
    start..end.unwrap_or(len)
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// 문단·제목·울타리가 섞인 글(약 `kib` KiB). 울타리 안에도 빈 줄과 `# ` 줄이 있다.
    fn doc(kib: usize) -> String {
        let mut s = String::new();
        let mut i = 0;
        while s.len() < kib * 1024 {
            s.push_str(&format!("# 제목 {i}\n\n문단 {i} 의 글이다. 조금 길게 써서 줄을 채운다.\n\n"));
            if i % 7 == 3 {
                s.push_str("```bash\n# 울타리 안의 샵 줄\n\necho 빈 줄 뒤\n```\n\n");
            }
            i += 1;
        }
        s
    }

    /// `at` 이 울타리 안인가(처음부터 센다 — 시험의 기준).
    fn inside_fence(text: &str, at: usize) -> bool {
        let mut open = false;
        let mut pos = 0;
        for line in text.split_inclusive('\n') {
            if pos >= at {
                break;
            }
            if line.starts_with("```") {
                open = !open;
            }
            pos += line.len();
        }
        open
    }

    #[test]
    fn small_text_is_one_window() {
        let t = "# 제목\n\n글\n";
        assert_eq!(window(&Rope::from(t), 0..3), 0..t.len());
        assert_eq!(window(&Rope::from(""), 0..0), 0..0);
    }

    #[test]
    fn window_holds_the_view_and_starts_and_ends_at_safe_lines() {
        let t = doc(3 * 1024);
        let rope = Rope::from(t.as_str());
        for mid in [0, t.len() / 3, t.len() / 2, t.len() - 2000] {
            let mid = (mid..).find(|i| t.is_char_boundary(*i)).unwrap();
            let wanted = mid..(mid + 3000).min(t.len());
            let w = window(&rope, wanted.clone());
            assert!(w.start <= wanted.start && w.end >= wanted.end, "{wanted:?} ⊂ {w:?}");
            // 여유: 문서 처음·끝이 아니면 앞뒤로 MARGIN 가까이, 너무 크지도 않다
            assert!(w.start == 0 || wanted.start - w.start >= MARGIN, "앞 여유 {w:?}");
            assert!(w.end == t.len() || w.end - wanted.end >= MARGIN, "뒤 여유 {w:?}");
            assert!(w.len() <= 2 * MARGIN + 3000 + 64 * 1024, "창 크기 {}", w.len());
            for edge in [w.start, w.end] {
                if edge == 0 || edge == t.len() {
                    continue;
                }
                assert!(t.is_char_boundary(edge));
                assert_eq!(&t[edge - 2..edge], "\n\n", "빈 줄 다음 줄 처음: {edge}");
                assert!(!inside_fence(&t, edge), "울타리 밖: {edge}");
            }
        }
    }

    #[test]
    fn fence_rules() {
        let step = |open: Option<Fence>, line: &str| {
            let mut o = open;
            step_fence(&mut o, &line.as_bytes()[..line.len().min(HEAD)], line.len());
            o
        };
        assert_eq!(step(None, "```rust"), Some((b'`', 3)));
        assert_eq!(step(None, "  > ~~~~"), Some((b'~', 4)), "인용·들여쓰기 안");
        assert_eq!(step(None, "```x``` 인라인"), None);
        assert_eq!(step(None, "``두 개"), None);
        assert_eq!(step(Some((b'`', 3)), "```"), None, "닫힘");
        assert_eq!(step(Some((b'`', 4)), "```"), Some((b'`', 4)), "짧으면 안 닫힌다");
        assert_eq!(step(Some((b'`', 3)), "~~~"), Some((b'`', 3)), "다른 글자");
        assert_eq!(step(Some((b'`', 3)), "```rust"), Some((b'`', 3)), "뒤에 글이 있으면 안 닫힌다");
    }

    #[test]
    fn long_run_without_blank_lines_is_capped() {
        // 빈 줄 없는 4 MiB 표
        let mut t = String::from("# 처음\n\n");
        while t.len() < 4 << 20 {
            t.push_str("| 하나 | 둘 | 셋 |\n");
        }
        let rope = Rope::from(t.as_str());
        let mid = t.len() / 2;
        let w = window(&rope, mid..mid + 100);
        assert!(w.start <= mid && w.end >= mid + 100);
        assert!(w.len() <= 2 * (MARGIN + CAP) + 4096, "창 크기 {}", w.len());
        assert!(w.start == 0 || t.as_bytes()[w.start - 1] == b'\n', "줄 처음");
    }
}
