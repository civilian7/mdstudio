//! 목차 도구 창의 손질 규칙(툴킷 독립): 절 범위·하위 줄·제목 단계 올리기/내리기·목차 찾기.
//!
//! - 절: 제목 줄부터 다음 같은(또는 더 얕은) 단계 제목 직전까지(하위 절 포함) — [`section_lines`].
//! - 단계 바꾸기는 `#` 제목(ATX)만 한다. 밑줄식 제목·인용 안 제목이 섞여 있거나 1 밑·6 위로 넘치면 하지 않는다([`shift_levels`]).
//! - 찾기: 낱말(공백으로 나눔)이 모두 든 줄 + 그 조상(제목·묶음 머리 줄)만 보인다. 접힘은 무시한다(조상을 펴서 보임 —
//!   접힘 집합은 건드리지 않으므로 찾기를 지우면 원래 접힘이 그대로 돌아온다) — [`search`].

use crate::outline::{Row, RowKind};

/// `i`번째 줄(제목)의 하위 줄 범위(`rows` 차례, 바로 뒤에 이어진다).
pub fn descendants(rows: &[Row], i: usize) -> std::ops::Range<usize> {
    let Some(d) = rows.get(i).map(|r| r.depth) else { return 0..0 };
    let end = rows[i + 1..].iter().position(|r| r.depth <= d).map_or(rows.len(), |p| i + 1 + p);
    i + 1..end
}

/// 제목 줄 `i`의 절 원문 줄 범위 `[처음, 끝)`. 끝 = 같은 단계 이하 다음 제목 줄, 없으면 `line_count`. 제목이 아니면 `None`.
pub fn section_lines(rows: &[Row], i: usize, line_count: usize) -> Option<(usize, usize)> {
    let r = rows.get(i)?;
    if !matches!(r.kind, RowKind::Heading(_)) {
        return None;
    }
    let end = rows[i + 1..]
        .iter()
        .find(|n| matches!(n.kind, RowKind::Group(_)) || (matches!(n.kind, RowKind::Heading(_)) && n.depth <= r.depth))
        .filter(|n| matches!(n.kind, RowKind::Heading(_)))
        .map_or(line_count, |n| n.line);
    Some((r.line, end.max(r.line + 1)))
}

/// 제목 `i`와 그 하위 제목의 원문 줄(위에서 아래로).
pub fn section_heading_lines(rows: &[Row], i: usize) -> Vec<usize> {
    let Some(r) = rows.get(i) else { return Vec::new() };
    if !matches!(r.kind, RowKind::Heading(_)) {
        return Vec::new();
    }
    std::iter::once(r.line)
        .chain(rows[descendants(rows, i)].iter().filter(|n| matches!(n.kind, RowKind::Heading(_))).map(|n| n.line))
        .collect()
}

/// `#` 제목 줄의 (앞 공백, 단계, 나머지). 아니면 `None`.
fn atx(line: &str) -> Option<(usize, usize, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let level = rest.len() - rest.trim_start_matches('#').len();
    let after = &rest[level..];
    ((1..=6).contains(&level) && (after.is_empty() || after.starts_with([' ', '\t']))).then_some((indent, level, after))
}

/// 줄 `targets`의 `#` 제목 단계를 `delta`만큼 바꾼 새 줄들. 하나라도 `#` 제목이 아니거나 1~6 을 넘으면 `None`.
pub fn shift_levels(lines: &[&str], targets: &[usize], delta: i32) -> Option<Vec<(usize, String)>> {
    if targets.is_empty() || delta == 0 {
        return None;
    }
    targets
        .iter()
        .map(|&t| {
            let (indent, level, after) = atx(lines.get(t)?)?;
            let new = level as i32 + delta;
            (1..=6).contains(&new).then(|| (t, format!("{}{}{}", " ".repeat(indent), "#".repeat(new as usize), after)))
        })
        .collect()
}

/// 찾은 결과: 보이는 줄(`rows` 차례)과 줄마다 일치 여부.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub visible: Vec<usize>,
    pub matched: Vec<bool>,
    /// 일치한 줄 수(묶음 머리 줄 제외).
    pub count: usize,
}

/// 찾을 말을 낱말로(소문자).
pub fn query_words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// `labels`(줄마다 화면 글, 소문자)에서 낱말이 모두 든 줄과 그 조상을 고른다. 묶음 머리 줄은 일치로 치지 않는다(조상으로만).
pub fn search(rows: &[Row], labels: &[String], words: &[String]) -> Found {
    let n = rows.len();
    let mut matched = vec![false; n];
    let mut shown = vec![false; n];
    // 조상 더미: (깊이, 차례) — 제목·묶음 머리 줄만
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut count = 0;
    for (i, r) in rows.iter().enumerate() {
        while stack.last().is_some_and(|&(d, _)| d >= r.depth) {
            stack.pop();
        }
        let hit = !matches!(r.kind, RowKind::Group(_)) && !words.is_empty() && labels.get(i).is_some_and(|l| words.iter().all(|w| l.contains(w.as_str())));
        if hit {
            matched[i] = true;
            shown[i] = true;
            count += 1;
            for &(_, a) in stack.iter().rev() {
                if shown[a] {
                    break;
                }
                shown[a] = true;
            }
        }
        if matches!(r.kind, RowKind::Heading(_) | RowKind::Group(_)) {
            stack.push((r.depth, i));
        }
    }
    Found { visible: (0..n).filter(|&i| shown[i]).collect(), matched, count }
}

/// 화면 글 `label` 안에서 낱말들이 든 바이트 범위(대소문자 무시, 겹치면 합친다). 소문자로 바꿔 길이가 달라지는 글은 빈 목록.
pub fn match_ranges(label: &str, words: &[String]) -> Vec<std::ops::Range<usize>> {
    let lower = label.to_lowercase();
    if lower.len() != label.len() {
        return Vec::new();
    }
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for w in words.iter().filter(|w| !w.is_empty()) {
        let mut from = 0;
        while let Some(p) = lower[from..].find(w.as_str()) {
            let s = from + p;
            out.push(s..s + w.len());
            from = s + w.len();
        }
    }
    out.sort_by_key(|r| r.start);
    let mut merged: Vec<std::ops::Range<usize>> = Vec::new();
    for r in out {
        match merged.last_mut() {
            Some(m) if r.start <= m.end => m.end = m.end.max(r.end),
            _ => merged.push(r),
        }
    }
    merged.retain(|r| label.is_char_boundary(r.start) && label.is_char_boundary(r.end));
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::grouped_outline_rows;

    const DOC: &str = "# A\n본문\n## A1\n### A1a\n## A2\n# B\n![고양이](img/cat.png)\n\n| 이름 | 값 |\n|---|---|\n| a | 1 |\n";

    #[test]
    fn sections_and_descendants() {
        let rows = grouped_outline_rows(DOC);
        let lines = DOC.lines().count() + 1;
        let a = rows.iter().position(|r| r.text == "A").unwrap();
        let a1 = rows.iter().position(|r| r.text == "A1").unwrap();
        let b = rows.iter().position(|r| r.text == "B").unwrap();
        assert_eq!(section_lines(&rows, a, lines), Some((0, 5)));
        assert_eq!(section_lines(&rows, a1, lines), Some((2, 4)));
        // 마지막 제목은 문서 끝까지(그림·표 묶음 줄은 끝이 아니다)
        assert_eq!(section_lines(&rows, b, lines), Some((5, lines)));
        assert_eq!(descendants(&rows, a).len(), 3);
        assert_eq!(section_heading_lines(&rows, a), vec![0, 2, 3, 4]);
        assert_eq!(section_lines(&rows, 0, lines), None, "묶음 머리 줄은 절이 아니다");
    }

    #[test]
    fn shifting_levels() {
        let lines: Vec<&str> = DOC.split('\n').collect();
        let up = shift_levels(&lines, &[2, 3], -1).unwrap();
        assert_eq!(up, vec![(2, "# A1".to_string()), (3, "## A1a".to_string())]);
        assert!(shift_levels(&lines, &[0], -1).is_none(), "1 밑으로 못 간다");
        assert_eq!(shift_levels(&lines, &[0], 1).unwrap(), vec![(0, "## A".to_string())]);
        assert!(shift_levels(&["제목", "==="], &[0], 1).is_none(), "밑줄식은 하지 않는다");
        assert!(shift_levels(&["###### 6"], &[0], 1).is_none());
    }

    #[test]
    fn search_shows_ancestors() {
        let rows = grouped_outline_rows(DOC);
        let labels: Vec<String> = rows.iter().map(|r| r.text.to_lowercase()).collect();
        let f = search(&rows, &labels, &query_words("a1A"));
        let names: Vec<&str> = f.visible.iter().map(|&i| rows[i].text.as_str()).collect();
        // 묶음 머리 줄(글 없음) · A · A1 · A1a
        assert_eq!(names, vec!["", "A", "A1", "A1a"]);
        assert_eq!(f.count, 1);
        let f = search(&rows, &labels, &query_words("이름"));
        assert_eq!(f.count, 1, "표 머리글");
        assert!(search(&rows, &labels, &[]).visible.is_empty());
    }

    #[test]
    fn figure_addresses_follow_figure_order() {
        let t = crate::outline::figure_targets("![[p.png|320]] ![a](x/a.png \"t\") <img src='c.png'> `![코드](no.png)` ![b](<d e.png>)");
        assert_eq!(t, vec!["p.png", "x/a.png", "d e.png", "c.png"]);
    }

    #[test]
    fn highlight_ranges() {
        assert_eq!(match_ranges("Hello World hello", &query_words("hello")), vec![0..5, 12..17]);
        assert_eq!(match_ranges("가나다", &query_words("나")), vec![3..6]);
    }
}
