//! 본문 문맥 메뉴의 「누른 자리」 판정(2026-11-12): 표·링크·그림·수식·제목 줄·목록 줄·코드 블록·선택한 텍스트.
//! 2026-11-13: 인용 줄·보통 문단 줄·빈 줄([`LineKind`])과 캐럿이 닿은 낱말([`Spot::word`])도 본다.
//!
//! 본문(글 영역)을 오른쪽으로 누르면 포크 편집기가 캐럿을 그 자리로 옮긴다(고른 글 안을 눌렀으면 선택을 그대로 둔다 —
//! 포크 `region_hit_tests.rs`). 그래서 메뉴를 채울 때의 캐럿·선택이 곧 누른 자리다.
//!
//! 규칙:
//! - 코드 블록(울타리) 안이면 코드 블록만이다 — 그 안의 `#`·`-`·`|`·링크 모양은 글이 아니라 코드다.
//! - 블록(표)·줄(제목·목록)은 **선택 시작**으로 본다(표 명령이 표를 찾는 자리와 같다). 인라인 개체(링크·그림·수식)는 고른 글이
//!   없을 때만 캐럿으로 본다(고른 글이 있으면 「선택」 묶음이 맡는다).
//! - 개체 차례는 [`crate::object::object_at`] 와 같다: 수식 → 그림 → 링크(수식 안 대괄호가 흔하다). 표 칸 안 링크는 표와 링크
//!   둘 다다(메뉴에 두 묶음이 함께 붙는다).

use std::ops::Range;
use std::path::{Path, PathBuf};

use md_studio_editing::blocks::{self, Fence, LineKind};
use md_studio_insert::{links, math, path_guard, table, table_html};

/// 표 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableKind {
    /// 파이프 표(`| a | b |`).
    Pipe,
    /// `<table>…</table>`.
    Html,
}

/// 캐럿의 인라인 개체.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inline {
    /// 링크. `range` 는 인라인 링크 `[글](주소)` 전체(위키 링크 `[[…]]` 면 `None` — 편집·풀기는 인라인 링크만).
    Link { url: String, range: Option<Range<usize>>, text: String },
    /// 그림 `![대체](주소)`.
    Image { url: String, range: Range<usize> },
    /// 수식(`$…$`·`$$` 블록).
    Math,
}

/// 누른 자리.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    /// 고른 글이 있다(공백만 고른 것은 아니다).
    pub selection: bool,
    pub table: Option<TableKind>,
    pub inline: Option<Inline>,
    pub fence: Option<Fence>,
    /// 줄 종류(선택 시작 줄).
    pub line_kind: Option<LineKind>,
    /// 판정한 줄(선택 시작 줄, 0부터).
    pub line: usize,
    /// 캐럿이 닿은 낱말(고른 글이 없을 때만, 글자·숫자·`_`, 한글 포함)의 바이트 범위.
    pub word: Option<Range<usize>>,
}

/// 누른 자리를 판정한다. `sel` = 선택(바이트, 비면 캐럿 자리), `caret` = 캐럿(바이트).
pub fn spot_at(text: &str, sel: Range<usize>, caret: usize) -> Spot {
    let clamp = |o: usize| {
        let mut o = o.min(text.len());
        while !text.is_char_boundary(o) {
            o -= 1;
        }
        o
    };
    let (s, e) = (clamp(sel.start.min(sel.end)), clamp(sel.start.max(sel.end)));
    let caret = clamp(caret);
    let line = text[..s].matches('\n').count();
    let selection = s < e && !text[s..e].trim().is_empty();
    let word = if selection { None } else { word_at(text, caret) };
    let mut spot = Spot { selection, line, word, ..Default::default() };
    if let Some(f) = blocks::fence_at(text, line) {
        spot.fence = Some(f);
        return spot;
    }
    let lines: Vec<&str> = text.split('\n').collect();
    spot.table = if table::find_block(&lines, line).is_some() {
        Some(TableKind::Pipe)
    } else if table_html::find_at(&lines, line).is_some() {
        Some(TableKind::Html)
    } else {
        None
    };
    spot.line_kind = match blocks::line_kind(text, line) {
        LineKind::Other => None,
        k => Some(k),
    };
    if !selection {
        spot.inline = inline_at(text, caret);
    }
    spot
}

/// 캐럿(바이트)이 안이나 끝에 닿은 낱말의 범위(글자·숫자·`_` — 한글 포함). 없으면 `None`.
pub fn word_at(text: &str, caret: usize) -> Option<Range<usize>> {
    if caret > text.len() || !text.is_char_boundary(caret) {
        return None;
    }
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let before: usize = text[..caret].chars().rev().take_while(|c| is_word(*c)).map(char::len_utf8).sum();
    let after: usize = text[caret..].chars().take_while(|c| is_word(*c)).map(char::len_utf8).sum();
    (before + after > 0).then(|| caret - before..caret + after)
}

fn inline_at(text: &str, caret: usize) -> Option<Inline> {
    if math::math_at(text, caret).is_some() {
        return Some(Inline::Math);
    }
    if let Some(l) = links::inline_at(text, caret) {
        return Some(if l.image { Inline::Image { url: l.url, range: l.range } } else { Inline::Link { url: l.url, range: Some(l.range), text: l.text } });
    }
    // 위키 링크 `[[이름#절|글]]`
    let ls = text[..caret].rfind('\n').map_or(0, |i| i + 1);
    let le = text[caret..].find('\n').map_or(text.len(), |i| caret + i);
    let col = text[ls..caret].chars().count();
    let raw = links::link_at(&text[ls..le], col).filter(|r| r.kind != links::RawKind::File)?;
    let url = if raw.anchor.is_empty() { raw.target } else { format!("{}#{}", raw.target, raw.anchor) };
    Some(Inline::Link { url, range: None, text: String::new() })
}

/// 링크 풀기: `[글](주소)` 을 `글` 로 바꾸는 편집(인라인 링크만).
pub fn unwrap_link(inline: &Inline) -> Option<(Range<usize>, String)> {
    match inline {
        Inline::Link { range: Some(r), text, .. } => Some((r.clone(), text.clone())),
        _ => None,
    }
}

/// 그림 주소 → 로컬 파일 경로(웹 주소면 `None`). 상대 경로는 문서 폴더 기준, `file:///`·퍼센트 인코딩을 푼다.
/// 문서 폴더가 없으면(저장 안 한 문서) 상대 경로는 `None`.
/// UNC·장치 경로(`\\서버\…`·`//서버/…`·`file://서버/…`·`\\?\…`)는 `None` — 경로를 디스크에 묻기만 해도 SMB 접속이 일어난다(docs/93 H2).
/// 돌려준 경로를 OS 로 열지는 앱이 `md_studio_nav::os_open::decide` 로 다시 가른다(정규화 후 문서 폴더·뿌리 아래만, 허용 목록 형식만 — 나머지는 폴더에서 보기).
pub fn local_image_path(url: &str, doc_dir: Option<&Path>) -> Option<PathBuf> {
    let url = url.trim();
    let low = url.to_ascii_lowercase();
    let url = if low.starts_with("file://") && url[7..].starts_with('/') {
        // `file:///C:/x` → `C:/x`, `file:///home/x` → `/home/x`, `file:////서버/…` → `//서버/…`(아래에서 거절)
        let rest = &url[7..];
        match rest.strip_prefix('/') {
            Some(r) if r.as_bytes().get(1) == Some(&b':') => r,
            _ => rest,
        }
    } else if low.starts_with("file:") {
        // `file://서버/공유/…`(호스트 있는 파일 주소)·`file:a.png` 는 받지 않는다
        return None;
    } else {
        url
    };
    let path = links::file_target(url)?;
    // 주소 뒤 `#…`·`?…` 은 파일 이름이 아니다
    let path = path.split(['#', '?']).next().unwrap_or("").to_string();
    if path.is_empty() || path_guard::is_network_or_device(&path) {
        return None;
    }
    let p = PathBuf::from(&path);
    if p.is_absolute() || (path.starts_with('/') && cfg!(not(windows))) {
        return Some(p);
    }
    Some(doc_dir?.join(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t: &str, needle: &str) -> Spot {
        let o = t.find(needle).unwrap();
        spot_at(t, o..o, o)
    }

    const DOC: &str = "# 제목 [링크](a.md)\n\n- 항목 $x^2$\n1. 번호\n\n| a | b |\n|---|---|\n| [칸](u) | ![그림](p.png) |\n\n<table>\n<tr><td>x</td></tr>\n</table>\n\n```json\n{\"a\": [1]}\n# 주석\n```\n\n[[위키#절]] 보통\n";

    #[test]
    fn spots_by_place() {
        let h = at(DOC, "제목");
        assert_eq!(h.line_kind, Some(LineKind::Heading(1)));
        assert_eq!(h.inline, None);
        let l = at(DOC, "링크");
        assert_eq!(l.line_kind, Some(LineKind::Heading(1)), "제목 줄 안 링크는 제목과 링크 둘 다");
        assert!(matches!(&l.inline, Some(Inline::Link { url, range: Some(_), text }) if url == "a.md" && text == "링크"));
        let m = at(DOC, "x^2");
        assert_eq!(m.inline, Some(Inline::Math));
        assert!(matches!(m.line_kind, Some(LineKind::ListItem(blocks::ListKind::Bullet))));
        assert!(matches!(at(DOC, "번호").line_kind, Some(LineKind::ListItem(blocks::ListKind::Numbered))));
        let cell = at(DOC, "칸");
        assert_eq!(cell.table, Some(TableKind::Pipe));
        assert!(matches!(cell.inline, Some(Inline::Link { .. })));
        let img = at(DOC, "그림");
        assert!(matches!(&img.inline, Some(Inline::Image { url, .. }) if url == "p.png"));
        assert_eq!(at(DOC, "<td>").table, Some(TableKind::Html));
        // 코드 블록 안은 코드 블록만
        let code = at(DOC, "# 주석");
        assert_eq!(code.fence.as_ref().map(|f| f.lang.as_str()), Some("json"));
        assert_eq!((code.line_kind, code.table, code.inline), (None, None, None));
        let w = at(DOC, "위키");
        assert!(matches!(&w.inline, Some(Inline::Link { url, range: None, .. }) if url == "위키#절"));
        assert_eq!(at(DOC, "보통").inline, None);
    }

    #[test]
    fn selection_skips_inline_objects_and_reads_blocks_from_its_start() {
        let s = DOC.find("[링크]").unwrap();
        let spot = spot_at(DOC, s..s + 5, s + 5);
        assert!(spot.selection);
        assert_eq!(spot.inline, None);
        assert_eq!(spot.line_kind, Some(LineKind::Heading(1)));
        // 공백만 고른 것은 선택으로 보지 않는다
        let blank = DOC.find("\n\n").unwrap();
        assert!(!spot_at(DOC, blank..blank + 2, blank + 2).selection);
    }

    #[test]
    fn words_and_plain_lines() {
        let t = "보통 글_줄 abc\n\n> 인용\n```\n코드 낱말\n```\n";
        let s = at(t, "글_줄");
        assert_eq!(s.line_kind, Some(LineKind::Paragraph));
        assert_eq!(s.word.map(|r| &t[r]), Some("글_줄"));
        // 낱말 끝(바로 뒤 공백)도 그 낱말, 낱말 사이 공백 둘 다 아니면 없음
        let end = t.find(" abc").unwrap();
        assert_eq!(spot_at(t, end..end, end).word.map(|r| &t[r]), Some("글_줄"));
        assert_eq!(word_at("a  b", 2), None);
        let eol = t.find('\n').unwrap();
        assert_eq!(spot_at(t, eol..eol, eol).word.map(|r| &t[r]), Some("abc"), "줄 끝 캐럿");
        let blank = eol + 1;
        assert_eq!(spot_at(t, blank..blank, blank).line_kind, Some(LineKind::Blank));
        assert_eq!(at(t, "인용").line_kind, Some(LineKind::Quote));
        // 코드 블록 안: 줄 종류는 없지만 낱말은 있다
        let code = at(t, "낱말");
        assert!(code.fence.is_some() && code.line_kind.is_none());
        assert_eq!(code.word.map(|r| &t[r]), Some("낱말"));
        // 고른 글이 있으면 낱말은 보지 않는다
        assert_eq!(spot_at(t, 0..6, 6).word, None);
    }

    #[test]
    fn unwrap_keeps_the_text() {
        let spot = at(DOC, "링크");
        let (r, new) = unwrap_link(spot.inline.as_ref().unwrap()).unwrap();
        assert_eq!(&DOC[r], "[링크](a.md)");
        assert_eq!(new, "링크");
        assert_eq!(unwrap_link(&Inline::Math), None);
        assert_eq!(unwrap_link(at(DOC, "위키").inline.as_ref().unwrap()), None, "위키 링크는 풀지 않는다");
    }

    #[test]
    fn image_paths() {
        let dir = Path::new("C:/문서");
        assert_eq!(local_image_path("img/a%20b.png", Some(dir)), Some(dir.join("img/a b.png")));
        assert_eq!(local_image_path("a.png#x", Some(dir)), Some(dir.join("a.png")));
        assert_eq!(local_image_path("https://x/a.png", Some(dir)), None);
        assert_eq!(local_image_path("a.png", None), None, "저장 안 한 문서의 상대 경로");
        #[cfg(windows)]
        assert_eq!(local_image_path("file:///C:/그림/a.png", None), Some(PathBuf::from("C:/그림/a.png")));
        #[cfg(windows)]
        assert_eq!(local_image_path("FILE:///C:/a.png", None), Some(PathBuf::from("C:/a.png")));
    }

    #[test]
    fn image_paths_refuse_network_and_device() {
        let dir = Path::new("C:/문서");
        for url in [
            r"\\host\share\a.png",
            "//host/share/a.png",
            "file://host/share/a.png",
            r"file:///\\host\share\a.png",
            "file:////host/share/a.png",
            r"\\?\C:\a.png",
            r"\\.\C:\a.png",
            "%5C%5Chost%5Cshare%5Ca.png",
            "file:a.png",
        ] {
            assert_eq!(local_image_path(url, Some(dir)), None, "{url}");
        }
    }
}
