//! 문서 정보(분량·구성). 원본 `SCMdScanStats`·`SCMdReadingMinutes`(COMPONENT `TextEditor.MarkdownScan`).
//!
//! 기준은 **본문**이다: 앞맺음과 울타리 코드 블록은 낱말·글자·제목 어디에도 들지 않는다(`lines`만은 파일 전체 줄 수).
//! 그림·링크 수는 어림이다(참조식 링크·코드 조각 안 대괄호는 가르지 않는다).

use md_studio_document::scan::{front_matter_end, split_lines};

use crate::lines::{FenceStep, Fences, is_list_item, is_table_rule, parse_atx, trim};

/// 읽기 속도(분당 글자, 공백 뺀 글자 기준). 한글은 낱말로 세면 띄어쓰기 적은 글이 짧게 나와 글자로 잰다.
pub const READ_CHARS_PER_MIN: usize = 500;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocStats {
    pub lines: usize,
    pub paragraphs: usize,
    pub words: usize,
    /// 글자(공백 포함). 원본은 UTF-16 단위였고 여기는 유니코드 글자 단위다.
    pub chars: usize,
    pub chars_no_space: usize,
    /// 단계별 제목 수(0번 칸은 H1).
    pub headings: [usize; 6],
    pub heading_count: usize,
    pub tables: usize,
    pub images: usize,
    pub links: usize,
    pub list_items: usize,
    pub quote_lines: usize,
    pub code_blocks: usize,
    pub code_lines: usize,
}

impl DocStats {
    /// 읽는 데 걸릴 만한 분. 0 이면 1분 미만.
    pub fn reading_minutes(&self) -> usize {
        self.chars_no_space / READ_CHARS_PER_MIN
    }
}

/// 원문을 훑어 문서 정보를 낸다.
pub fn scan_stats(text: &str) -> DocStats {
    let lines = split_lines(text);
    let mut s = DocStats { lines: lines.len(), ..Default::default() };
    let mut fence = Fences::default();
    let mut in_para = false;
    let mut prev_pipe = false;
    for line in lines.iter().skip(front_matter_end(&lines)) {
        let had_pipe = std::mem::replace(&mut prev_pipe, line.contains('|'));
        let prev_pipe = had_pipe;
        let step = fence.step(line);
        if step != FenceStep::None {
            if step == FenceStep::Open {
                s.code_blocks += 1;
            }
            if step == FenceStep::Inside {
                s.code_lines += 1;
            }
            in_para = false;
            continue;
        }
        if fence.inside() {
            s.code_lines += 1;
            continue;
        }
        let t = trim(line);
        if t.is_empty() {
            in_para = false;
            continue;
        }
        if !in_para {
            s.paragraphs += 1;
            in_para = true;
        }
        if let Some((level, _)) = parse_atx(line) {
            s.headings[level - 1] += 1;
            s.heading_count += 1;
        }
        // 표 구분 줄: `|` 가 있거나 윗줄(머리 줄)에 `|` 가 있을 때만 — 주제 구분선 `---` 을 표로 세던 것(2026-11-10, MCP `get_stats` 로 확인)
        if is_table_rule(line) && (t.contains('|') || prev_pipe) {
            s.tables += 1;
        }
        if is_list_item(line) {
            s.list_items += 1;
        }
        if t.starts_with('>') {
            s.quote_lines += 1;
        }
        // 그림과 링크: `](` 마다, 그 앞 마지막 `[` 앞이 `!`면 그림
        let mut from = 0;
        while let Some(p) = line[from..].find("](") {
            let at = from + p;
            match line[..at].rfind('[') {
                Some(open) if open > 0 && line.as_bytes()[open - 1] == b'!' => s.images += 1,
                _ => s.links += 1,
            }
            from = at + 2;
        }
        let mut in_word = false;
        for c in line.chars() {
            s.chars += 1;
            if c <= ' ' {
                in_word = false;
                continue;
            }
            s.chars_no_space += 1;
            if !in_word {
                s.words += 1;
                in_word = true;
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_body_only() {
        let doc = "---\ntitle: 앞맺음\n---\n# 제목\n본문 두 낱말\n\n- 하나\n- [링크](u) ![그림](p)\n\n> 인용\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```js\nlet x;\n# 코드\n```";
        let s = scan_stats(doc);
        assert_eq!(s.lines, 19);
        assert_eq!(s.headings[0], 1);
        assert_eq!(s.heading_count, 1);
        assert_eq!(s.paragraphs, 4);
        assert_eq!(s.list_items, 2);
        assert_eq!((s.links, s.images), (1, 1));
        assert_eq!(s.quote_lines, 1);
        assert_eq!(s.tables, 1);
        assert_eq!(scan_stats("글

---

| a | b |
|---|---|
| 1 | 2 |

a | b
--- | ---
1 | 2
").tables, 2, "구분선 `---` 은 표가 아니다");
        assert_eq!((s.code_blocks, s.code_lines), (1, 2));
        // 제목 2 + 본문 3 + 목록 2·3 + 인용 2 + 표 5·1·5 (앞맺음·코드는 빼고)
        assert_eq!(s.words, 23);
    }

    #[test]
    fn reading_time_by_chars() {
        let s = scan_stats(&"가".repeat(1200));
        assert_eq!((s.chars, s.chars_no_space, s.words, s.reading_minutes()), (1200, 1200, 1, 2));
        assert_eq!(scan_stats("").reading_minutes(), 0);
    }
}
