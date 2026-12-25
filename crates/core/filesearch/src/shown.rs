//! 찾기 결과를 화면에 보일 때 쓰는 순수 규칙(SQLStudio·MDStudio 의 찾기 도구 창이 함께 쓴다):
//! 일치 줄 미리 보기 글·칠할 범위, 결과 옆 폴더, 최근 찾은 글 목록, 편집기 선택으로 미리 채우기.

use std::ops::Range;
use std::path::{Path, PathBuf};

use crate::LineHit;

/// 기억하는 최근 찾은 글 수.
pub const MAX_RECENT: usize = 10;
/// 최근 글로 남기는 가장 긴 글(글자). 더 길면 남기지 않는다(붙여 넣은 큰 글).
pub const MAX_RECENT_CHARS: usize = 500;

/// 일치 줄의 화면 글과 칠할 범위(바이트). 잘린 앞뒤는 `…`. 첫 일치가 시작 줄을 넘는 여러 줄 일치(`first_end`)면 그 일치를
/// 미리 보기 끝(= 줄 끝 또는 잘린 자리)까지 칠하고, 끝에 `more(일치가 걸친 줄 수)`(예: " …(3줄)", 칠하지 않음)를 붙인다.
pub fn line_preview(h: &LineHit, more: impl FnOnce(u64) -> String) -> (String, Vec<Range<usize>>) {
    let mut text = h.preview.clone();
    let mut ranges = h.ranges.clone();
    if h.first_end.is_some()
        && let Some(first) = ranges.first_mut()
    {
        first.end = text.len();
        first.start = first.start.min(first.end);
    }
    if h.cut_start {
        text.insert(0, '…');
        let shift = '…'.len_utf8();
        ranges = ranges.into_iter().map(|r| (r.start + shift)..(r.end + shift)).collect();
    }
    if h.cut_end {
        text.push('…');
    }
    if let Some((end_line, _)) = h.first_end {
        text.push_str(&more(end_line.saturating_sub(h.line) + 1));
    }
    ranges.retain(|r| r.start < r.end);
    (text, ranges)
}

/// 경로의 파일 이름(없으면 경로 전체).
pub fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string())
}

/// 결과 옆에 보일 폴더: 그 경로를 품은 루트 기준 상대 경로(루트 바로 아래면 빈 글, 루트 밖이면 전체 폴더).
pub fn relative_dir(path: &Path, roots: &[PathBuf]) -> String {
    let parent = path.parent().unwrap_or(path);
    let root = roots.iter().filter(|r| parent.starts_with(r)).max_by_key(|r| r.components().count());
    match root {
        Some(r) => parent.strip_prefix(r).map(|p| p.display().to_string()).unwrap_or_default(),
        None => parent.display().to_string(),
    }
}

/// 찾은 글을 최근 목록 맨 앞에 둔다(같은 글은 옮김, 빈 글·너무 긴 글은 무시, 상한 [`MAX_RECENT`]).
pub fn push_recent(recent: &mut Vec<String>, query: &str) {
    if query.trim().is_empty() || query.chars().count() > MAX_RECENT_CHARS {
        return;
    }
    recent.retain(|q| q != query);
    recent.insert(0, query.to_string());
    recent.truncate(MAX_RECENT);
}

/// 파일에서 읽은 최근 목록을 다듬는다(빈 글·너무 긴 글·연속 중복 빼기, 상한).
pub fn clean_recent(recent: &mut Vec<String>) {
    recent.retain(|q| !q.trim().is_empty() && q.chars().count() <= MAX_RECENT_CHARS);
    recent.dedup();
    recent.truncate(MAX_RECENT);
}

/// 편집기에서 고른 글 → 찾을 글 미리 채우기 후보: 첫 조각이 한 줄이고 비어 있지 않으며 [`MAX_RECENT_CHARS`]자 이하일 때만.
pub fn prefill_from_selection(text: &str, pieces: &[Range<usize>]) -> Option<String> {
    let first = text.get(pieces.first()?.clone())?;
    let line = first.strip_suffix('\n').unwrap_or(first);
    let line = line.strip_suffix('\r').unwrap_or(line);
    if line.trim().is_empty() || line.contains(['\n', '\r']) || line.chars().count() > MAX_RECENT_CHARS {
        return None;
    }
    Some(line.to_string())
}

/// 찾을 글 칸 ↑↓로 최근 찾은 글을 넘기는 자리. `ix = None`이면 쓰던 글.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentCursor {
    pub ix: Option<usize>,
    /// 넘기기 전 쓰던 글.
    pub draft: String,
}

impl RecentCursor {
    /// ↑(`older`)·↓ 한 걸음: 칸에 넣을 글을 돌려준다. 넘길 일이 없으면 `None`(입력란 기본 동작). 맨 위에서 ↓를 끝까지 누르면
    /// 쓰던 글로 돌아온다.
    pub fn step(&mut self, recent: &[String], older: bool, current: &str) -> Option<String> {
        let n = recent.len();
        let next = match (self.ix, older) {
            (_, true) if n == 0 => return None,
            (None, true) => {
                self.draft = current.to_string();
                Some(0)
            }
            (Some(i), true) => Some((i + 1).min(n - 1)),
            (None, false) => return None,
            (Some(0), false) => None,
            (Some(i), false) => Some(i - 1),
        };
        self.ix = next;
        Some(match next {
            Some(i) => recent[i].clone(),
            None => std::mem::take(&mut self.draft),
        })
    }

    /// 칸 글이 바뀌었다: 고른 최근 글을 손으로 고쳤으면 그 글이 새 '쓰던 글'이 된다.
    pub fn edited(&mut self, recent: &[String], value: &str) {
        if let Some(i) = self.ix
            && recent.get(i).map(String::as_str) != Some(value)
        {
            self.ix = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LineHit;

    fn line(n: u64) -> LineHit {
        LineHit { line: n, column: 1, preview: format!("l{n}"), ranges: vec![0..1], line_ranges: vec![0..1], cut_start: false, cut_end: false, first_end: None }
    }

    #[test]
    fn multiline_hit_paints_to_line_end_and_shows_line_count() {
        let more = |n: u64| format!(" …({n}줄)");
        let (t, r) = line_preview(&line(3), more);
        assert_eq!((t.as_str(), r), ("l3", vec![0..1]));
        let h = LineHit {
            line: 3,
            column: 8,
            preview: "select *".into(),
            ranges: vec![7..8],
            line_ranges: vec![7..8],
            cut_start: false,
            cut_end: false,
            first_end: Some((5, 4)),
        };
        let (t, r) = line_preview(&h, more);
        assert_eq!(t, "select * …(3줄)");
        assert_eq!(r, vec![7..8]);
        let h = LineHit { preview: "ab cd".into(), ranges: vec![3..4], cut_start: true, cut_end: true, first_end: Some((4, 1)), ..h };
        let (t, r) = line_preview(&h, more);
        assert_eq!(t, "…ab cd… …(2줄)");
        assert_eq!(&t[r[0].clone()], "cd");
    }

    #[test]
    fn relative_dirs() {
        let roots = vec![PathBuf::from("r"), PathBuf::from("r/sub")];
        assert_eq!(relative_dir(Path::new("r/x.sql"), &roots), "");
        assert_eq!(relative_dir(Path::new("r/sub/d/x.sql"), &roots), "d");
        assert_eq!(relative_dir(Path::new("q/x.sql"), &roots), "q");
        assert_eq!(file_name(Path::new("a/b.md")), "b.md");
    }

    #[test]
    fn recent_is_mru_deduped_and_capped() {
        let mut v = Vec::new();
        for q in ["a", "b", "a", " ", ""] {
            push_recent(&mut v, q);
        }
        assert_eq!(v, ["a", "b"]);
        for i in 0..20 {
            push_recent(&mut v, &format!("q{i}"));
        }
        assert_eq!(v.len(), MAX_RECENT);
        push_recent(&mut v, &"x".repeat(MAX_RECENT_CHARS + 1));
        assert_eq!(v[0], "q19");
        let mut w = vec!["a".to_string(), "a".into(), "".into()];
        clean_recent(&mut w);
        assert_eq!(w, ["a"]);
    }

    #[test]
    fn prefill_and_cursor() {
        let t = "select a\nfrom 주문\nwhere x";
        assert_eq!(prefill_from_selection(t, &[14..20]), Some("주문".into()));
        assert_eq!(prefill_from_selection(t, &[0..13]), None);
        assert_eq!(prefill_from_selection(t, &[0..9]), Some("select a".into()));
        let recent = vec!["r0".to_string(), "r1".into()];
        let mut c = RecentCursor::default();
        assert_eq!(c.step(&recent, false, "draft"), None);
        assert_eq!(c.step(&recent, true, "draft").as_deref(), Some("r0"));
        assert_eq!(c.step(&recent, true, "r0").as_deref(), Some("r1"));
        assert_eq!(c.step(&recent, true, "r1").as_deref(), Some("r1"));
        assert_eq!(c.step(&recent, false, "r1").as_deref(), Some("r0"));
        assert_eq!(c.step(&recent, false, "r0").as_deref(), Some("draft"));
        c.step(&recent, true, "x");
        c.edited(&recent, "r0!");
        assert_eq!(c.ix, None);
    }
}
