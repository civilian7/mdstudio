//! 줄 하나를 보는 작은 판정들(원본 `TextEditor.MarkdownScan`의 내부 함수). 문서 훑기(`md_studio_document::scan`)가
//! 감춘 부품 중 여기서 더 필요한 것만 같은 규칙으로 다시 둔다.

/// Delphi `Trim`과 같은 공백(코드 값이 공백 이하인 글자).
pub(crate) fn is_ws(c: char) -> bool {
    c <= ' '
}

pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(is_ws)
}

pub(crate) fn is_blank(s: &str) -> bool {
    trim(s).is_empty()
}

/// 울타리 줄에서 본 한 걸음.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FenceStep {
    None,
    Open,
    Close,
    /// 울타리 모양이지만 지금 블록을 닫지 못하는 줄(코드 한 줄).
    Inside,
}

/// 울타리 줄이면 (글자, 길이, 정보 문자열 유무). 규칙은 `scan.rs`와 같다.
pub(crate) fn parse_fence(line: &str) -> Option<(char, usize, bool)> {
    let indent = line.bytes().take_while(|&c| c == b' ').count();
    if indent >= 4 {
        return None;
    }
    let rest = &line[indent..];
    let marker = rest.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let len = rest.chars().take_while(|&c| c == marker).count();
    if len < 3 {
        return None;
    }
    let info = &rest[len..];
    if marker == '`' && info.contains('`') {
        return None;
    }
    Some((marker, len, info.chars().any(|c| c > ' ')))
}

/// 위에서부터 울타리를 센다.
#[derive(Default)]
pub(crate) struct Fences {
    marker: char,
    len: usize,
}

impl Fences {
    pub(crate) fn step(&mut self, line: &str) -> FenceStep {
        let Some((marker, len, has_info)) = parse_fence(line) else { return FenceStep::None };
        if self.len == 0 {
            self.marker = marker;
            self.len = len;
            return FenceStep::Open;
        }
        if marker == self.marker && len >= self.len && !has_info {
            self.len = 0;
            return FenceStep::Close;
        }
        FenceStep::Inside
    }

    pub(crate) fn inside(&self) -> bool {
        self.len > 0
    }
}

/// 줄마다 울타리 걸음.
pub(crate) fn fence_steps(lines: &[&str]) -> Vec<(FenceStep, bool)> {
    let mut f = Fences::default();
    lines
        .iter()
        .map(|l| {
            let s = f.step(l);
            (s, s != FenceStep::None || f.inside())
        })
        .collect()
}

/// 제목이면 (단계, 글). 인용 표시는 걷지 않는다(문서 정보가 쓰는 원본 `ParseHeading`).
pub(crate) fn parse_atx(line: &str) -> Option<(usize, String)> {
    let t = line.trim_start();
    if line.len() - t.len() >= 4 {
        return None;
    }
    let hashes = t.bytes().take_while(|&c| c == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    if t.len() > hashes && t.as_bytes()[hashes] != b' ' {
        return None;
    }
    let title = t[hashes..].trim().trim_end_matches('#').trim().to_string();
    Some((hashes, title))
}

/// 표 구분선(`|---|:--:|`)인가: `-`가 있고 `| - : 공백` 말고는 없다.
pub(crate) fn is_table_rule(line: &str) -> bool {
    let t = trim(line);
    !t.is_empty() && t.contains('-') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

/// 목록 항목의 시작인가(`- `·`* `·`+ `·`1. `·`1) `).
pub(crate) fn is_list_item(line: &str) -> bool {
    let b = line.trim_start().as_bytes();
    if b.len() < 2 {
        return false;
    }
    if matches!(b[0], b'-' | b'*' | b'+') && b[1] == b' ' {
        return true;
    }
    let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
    digits > 0 && digits + 1 < b.len() && matches!(b[digits], b'.' | b')') && b[digits + 1] == b' '
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fences_nest_by_marker_and_length() {
        let lines = ["~~~", "```", "x", "```", "~~~", "y"];
        let steps: Vec<_> = fence_steps(&lines).into_iter().map(|(s, _)| s).collect();
        assert_eq!(steps, [FenceStep::Open, FenceStep::Inside, FenceStep::None, FenceStep::Inside, FenceStep::Close, FenceStep::None]);
        let inside: Vec<_> = fence_steps(&lines).into_iter().map(|(_, i)| i).collect();
        assert_eq!(inside, [true, true, true, true, true, false]);
    }

    #[test]
    fn small_line_predicates() {
        assert!(is_table_rule("| --- | :-: |"));
        assert!(!is_table_rule("| a | b |"));
        assert!(is_list_item("  - a") && is_list_item("12) x") && !is_list_item("-x") && !is_list_item("1.x"));
        assert_eq!(parse_atx("## 제목 ##"), Some((2, "제목".into())));
        assert_eq!(parse_atx("#태그"), None);
        assert_eq!(parse_atx("    # 코드"), None);
    }
}
