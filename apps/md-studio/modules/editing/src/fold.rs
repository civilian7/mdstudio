//! 접을 수 있는 구간: 제목 구역·울타리 코드 블록·표 본문·앞맺음·`:::` 상자. 원본 `SCMdScanFoldRanges`(상자는 여기서 더했다).
//!
//! 들여쓰기·빈 줄로 구역을 세는 일반 접기는 마크다운에 맞지 않는다(문단마다 표시가 붙고 제목 구역은 안 잡힌다).
//! - 제목 구역은 그 제목부터 **같은 수준 이하**의 다음 제목 직전까지, 끝의 빈 줄은 뺀다.
//! - 표는 구분선부터 본문 끝까지(접으면 머리글과 구분선 줄은 남는다).
//! - 한 줄짜리(끝 ≤ 시작)는 내지 않는다.

use md_studio_document::scan::{setext_underline, split_lines};

use crate::lines::{FenceStep, Fences, is_blank, is_table_rule, parse_atx};

/// 블록(울타리·표·앞맺음) 구간의 수준 — 제목(1~6)보다 깊다.
pub const BLOCK_LEVEL: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoldRange {
    pub from_line: usize,
    pub to_line: usize,
    /// 제목 단계(1~6) 또는 [`BLOCK_LEVEL`].
    pub level: usize,
}

fn add(out: &mut Vec<FoldRange>, from: usize, to: usize, level: usize, max: usize) {
    if to > from && to <= max {
        out.push(FoldRange { from_line: from, to_line: to, level });
    }
}

/// `from` 다음부터 `before` 직전까지에서 글자가 있는 마지막 줄.
fn last_content_line(lines: &[&str], from: usize, before: usize) -> usize {
    let mut r = before - 1;
    while r > from && is_blank(lines[r]) {
        r -= 1;
    }
    r
}

/// 밑줄식 제목의 **글 줄**마다 단계(밑줄 줄 자신은 0). 규칙은 `scan::headings`와 같다.
fn setext_text_levels(text: &str, lines: &[&str]) -> Vec<usize> {
    let mut v = vec![0; lines.len()];
    for h in md_studio_document::scan::headings(text) {
        let l = lines[h.line];
        // 인용 안 제목(`> ## x`)은 ATX 다 — 밑줄식 글 줄은 `>`로 시작할 수 없다
        if h.line + 1 < lines.len()
            && setext_underline(lines[h.line + 1]).is_some()
            && parse_atx(l).is_none()
            && !l.trim_start().starts_with('>')
        {
            v[h.line] = h.level;
        }
    }
    v
}

/// `:::` 상자 줄이면 콜론 뒤 글(닫는 줄은 빈 글). 들여쓰기 3칸까지, 콜론 셋 이상.
fn box_line(line: &str) -> Option<&str> {
    let t = line.trim_end();
    let lead = t.len() - t.trim_start_matches(' ').len();
    let body = &t[lead..];
    let colons = body.bytes().take_while(|b| *b == b':').count();
    (lead <= 3 && colons >= 3).then(|| body[colons..].trim())
}

/// 접기 구간(시작 줄 오름차순).
pub fn fold_ranges(text: &str) -> Vec<FoldRange> {
    let lines = split_lines(text);
    if lines.len() < 2 {
        return Vec::new();
    }
    let max = lines.len() - 1;
    let setext = setext_text_levels(text, &lines);
    let mut out = Vec::new();
    let mut scan_from = 0;
    if lines[0].trim_end() == "---" {
        for (i, l) in lines.iter().enumerate().skip(1) {
            let e = l.trim_end();
            if e == "---" || e == "..." {
                add(&mut out, 0, i, BLOCK_LEVEL, max);
                scan_from = i + 1;
                break;
            }
        }
    }
    let mut open: Vec<(usize, usize)> = Vec::new();
    let mut fence = Fences::default();
    let mut fence_start: Option<usize> = None;
    let mut table_rule: Option<usize> = None;
    let mut boxes: Vec<usize> = Vec::new();
    let mut i = scan_from;
    while i <= max {
        let line = lines[i];
        let step = fence.step(line);
        if step != FenceStep::None {
            match step {
                FenceStep::Open => {
                    fence_start = Some(i);
                    table_rule = None;
                }
                FenceStep::Close => {
                    if let Some(s) = fence_start.take() {
                        add(&mut out, s, i, BLOCK_LEVEL, max);
                    }
                    table_rule = None;
                }
                _ => {}
            }
            i += 1;
            continue;
        }
        if fence_start.is_some() {
            i += 1;
            continue;
        }
        if is_table_rule(line) {
            table_rule = Some(i);
            i += 1;
            continue;
        }
        if let Some(rule) = table_rule {
            if line.trim().contains('|') {
                i += 1;
                continue;
            }
            add(&mut out, rule, i - 1, BLOCK_LEVEL, max);
            table_rule = None;
        }
        // `:::` 상자(note·details·columns …): 여는 줄부터 닫는 줄까지 접는다(2026-11-10 — 편집기 안에서 `details` 를 접는 길)
        if let Some(rest) = box_line(line) {
            if rest.is_empty() {
                if let Some(s) = boxes.pop() {
                    add(&mut out, s, i, BLOCK_LEVEL, max);
                }
            } else {
                boxes.push(i);
            }
            i += 1;
            continue;
        }
        let level = match parse_atx(line) {
            Some((l, _)) => l,
            None if setext_underline(line).is_none() => setext[i],
            None => 0,
        };
        if level > 0 {
            while let Some(&(start, lv)) = open.last() {
                if lv < level {
                    break;
                }
                add(&mut out, start, last_content_line(&lines, start, i), lv, max);
                open.pop();
            }
            open.push((i, level));
        }
        i += 1;
    }
    if let Some(rule) = table_rule {
        add(&mut out, rule, max, BLOCK_LEVEL, max);
    }
    if let Some(s) = fence_start {
        add(&mut out, s, max, BLOCK_LEVEL, max);
    }
    while let Some((start, lv)) = open.pop() {
        add(&mut out, start, last_content_line(&lines, start, lines.len()), lv, max);
    }
    out.sort_by_key(|r| (r.from_line, std::cmp::Reverse(r.to_line)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(text: &str) -> Vec<(usize, usize, usize)> {
        fold_ranges(text).into_iter().map(|r| (r.from_line, r.to_line, r.level)).collect()
    }

    #[test]
    fn heading_sections_nest_and_drop_trailing_blanks() {
        let doc = "# A\na\n## B\nb\n\n## C\nc\n\n# D\nd";
        assert_eq!(spans(doc), vec![(0, 6, 1), (2, 3, 2), (5, 6, 2), (8, 9, 1)]);
    }

    #[test]
    fn colon_boxes_fold_and_nest() {
        let t = "글

::: details 접기
안쪽
:::

::: columns
::: column
왼쪽
:::
:::

```
::: note
```
::: 열린 채
끝";
        assert_eq!(spans(t), vec![(2, 4, BLOCK_LEVEL), (6, 10, BLOCK_LEVEL), (7, 9, BLOCK_LEVEL), (12, 14, BLOCK_LEVEL)]);
    }

    #[test]
    fn blocks_tables_and_front_matter() {
        let doc = "---\nt: 1\n---\n# A\n```\n# x\n```\n| a |\n|---|\n| 1 |\n| 2 |\nend";
        assert_eq!(spans(doc), vec![(0, 2, BLOCK_LEVEL), (3, 11, 1), (4, 6, BLOCK_LEVEL), (8, 10, BLOCK_LEVEL)]);
    }

    #[test]
    fn setext_heading_counts_on_text_line() {
        assert_eq!(spans("제목\n===\n본문\n부제\n---\n끝"), vec![(0, 5, 1), (3, 5, 2)]);
    }
}
