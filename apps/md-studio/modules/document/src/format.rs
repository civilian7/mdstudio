//! 마크다운 서식 적용(소스 편집기): 굵게·기울임·취소선·코드·링크·제목·목록·인용·코드 블록·가로줄.
//!
//! 원본 `TSCMarkdownSourceEditor.ApplyFormat`/`WrapSelection`(COMPONENT `TextEditor.SCMarkdownSource.pas`)을 옮겼다.
//! 편집기를 모른다: 글과 선택(바이트 범위)을 받아 **편집 목록과 새 선택**을 돌려준다(호출자가 한 번에 적용 → 실행 취소 한 번).
//!
//! 규칙:
//! - 인라인 표식은 고른 글을 감싼다. 고른 것이 없으면 표식만 넣고 그 사이에 캐럿을 둔다. 이미 감싸여 있으면 벗긴다(토글).
//! - 링크는 주소를 묻지 않는다: 캐럿을 칠 자리에 둔다(모달이 글쓰기 흐름을 끊는다). 토글로 벗기지 않는다.
//! - 줄머리 표식(제목·인용·목록)은 고른 줄 전부에 붙이거나 떼며, **표식을 바꾸는 것이지 덧붙이는 것이 아니다**
//!   (먼저 기존 표식을 걷어 낸다). 같은 제목 수준을 다시 주면 본문으로(토글). 같은 목록을 다시 주면 표식을 뗀다.
//! - 가로줄·코드 블록은 줄 사이에 끼운다(캐럿이 줄 머리가 아니면 앞에 빈 줄).
//!
//! 아직 옮기지 않은 것: 빈 줄에 `---`가 붙어 윗줄이 setext 제목이 되는 경우의 분리(`SplitSetextUnderline`).

use std::ops::Range;

/// 서식 종류(원본 `TSCMarkdownFormat`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Bold,
    Italic,
    Strike,
    Paragraph,
    H1,
    H2,
    H3,
    H4,
    H5,
    H6,
    Bullet,
    Ordered,
    Task,
    Link,
    Code,
    CodeBlock,
    Quote,
    HorizontalRule,
}

/// 서식 결과: 편집(원래 글 기준 겹치지 않는 바이트 범위 → 새 글)과, 편집 뒤 글 기준 새 선택.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    pub edits: Vec<(Range<usize>, String)>,
    pub selection: Range<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Prefix {
    None,
    Heading,
    Quote,
    Bullet,
    Ordered,
    Task,
}

fn heading_level_of_format(f: Format) -> Option<usize> {
    Some(match f {
        Format::Paragraph => 0,
        Format::H1 => 1,
        Format::H2 => 2,
        Format::H3 => 3,
        Format::H4 => 4,
        Format::H5 => 5,
        Format::H6 => 6,
        _ => return None,
    })
}

/// 줄의 제목 수준(1~6, 제목이 아니면 0). `#` 뒤는 공백이거나 줄 끝이어야 한다.
pub fn heading_level_of_line(line: &str) -> usize {
    let t = line.trim_start();
    let n = t.chars().take_while(|&c| c == '#').count();
    if n == 0 || n > 6 {
        return 0;
    }
    match t[n..].chars().next() {
        None | Some(' ') => n,
        _ => 0,
    }
}

fn prefix_of(line: &str) -> Prefix {
    let t = line.trim_start();
    if heading_level_of_line(line) > 0 {
        return Prefix::Heading;
    }
    if t.starts_with('>') {
        return Prefix::Quote;
    }
    // 할 일을 글머리표보다 먼저 본다: `- [ ] ` 는 `- ` 로 시작하므로 순서를 뒤집으면 토글이 한쪽으로만 돈다
    if t.starts_with("- [ ] ") || t.starts_with("- [x] ") || t.starts_with("- [X] ") {
        return Prefix::Task;
    }
    if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") {
        return Prefix::Bullet;
    }
    let digits = t.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && t[digits..].starts_with(". ") {
        return Prefix::Ordered;
    }
    Prefix::None
}

/// 줄에서 표식을 걷어 낸 알맹이(앞 공백도 걷는다).
fn strip_prefix(line: &str) -> String {
    let t = line.trim_start();
    match prefix_of(line) {
        Prefix::Heading => t[heading_level_of_line(line)..].trim_start().to_string(),
        Prefix::Quote => t[1..].trim_start().to_string(),
        Prefix::Task => t["- [ ] ".len()..].to_string(),
        Prefix::Bullet => t[2..].to_string(),
        Prefix::Ordered => {
            let dot = t.find('.').unwrap_or(0);
            t[dot + 2..].to_string()
        }
        Prefix::None => t.to_string(),
    }
}

/// 글에서 캐럿(바이트)의 열(문자 수, 0 시작).
fn column_of(text: &str, at: usize) -> usize {
    let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    text[line_start..at].chars().count()
}

/// 캐럿 둘레의 낱말(글자·숫자·`_`, 한글 포함) 범위. 캐럿이 낱말 안이나 바로 끝에 있어야 한다.
fn word_around(text: &str, at: usize) -> Option<Range<usize>> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let start = text[..at].char_indices().rev().take_while(|(_, c)| is_word(*c)).last().map_or(at, |(i, _)| i);
    let end = at + text[at..].chars().take_while(|c| is_word(*c)).map(char::len_utf8).sum::<usize>();
    (start < end).then_some(start..end)
}

/// 표식 글자(`*`·`~`·`` ` ``)가 양쪽에 `k`개씩 붙어 있을 때 `mark` 서식이 켜져 있는가.
/// `*` 는 굵게(`**`)와 같은 글자라 개수로 가른다: 홀수 개면 기울임이 있다(`*a*`·`***a***`), 짝수면 굵게뿐이다.
fn mark_on(k: usize, mark: &str) -> bool {
    if mark == "*" { k % 2 == 1 } else { k >= mark.len() }
}

/// `range` 바로 바깥 양쪽을 감싼 `mark` 를 벗긴다(켜져 있을 때만). 캐럿은 벗긴 글 끝.
/// 안쪽을 고르거나 표식 사이에 캐럿을 두고 다시 눌렀을 때 겹쳐 감싸지 않게 한다(`**​**ab**​**` 가 되던 것).
fn unwrap_around(text: &str, range: Range<usize>, mark: &str) -> Option<Applied> {
    let ch = mark.as_bytes()[0];
    let back = text.as_bytes()[..range.start].iter().rev().take_while(|&&b| b == ch).count();
    let fwd = text.as_bytes()[range.end..].iter().take_while(|&&b| b == ch).count();
    if !mark_on(back.min(fwd), mark) {
        return None;
    }
    let start = range.start - mark.len();
    let inner = text[range.clone()].to_string();
    let end = start + inner.len();
    Some(Applied { edits: vec![(start..range.end + mark.len(), inner)], selection: end..end })
}

fn wrap(text: &str, sel: Range<usize>, mark: &str) -> Applied {
    let picked = &text[sel.clone()];
    if picked.is_empty() {
        // 캐럿이 낱말 안·끝이면 그 낱말을 감싼다(이미 감싸여 있으면 벗긴다)
        if let Some(word) = word_around(text, sel.start) {
            if let Some(off) = unwrap_around(text, word.clone(), mark) {
                return off;
            }
            let new = format!("{mark}{}{mark}", &text[word.clone()]);
            let end = word.start + new.len();
            return Applied { edits: vec![(word, new)], selection: end..end };
        }
        // 빈 표식 쌍 사이(`**|**`)면 그 쌍을 지운다
        if let Some(off) = unwrap_around(text, sel.clone(), mark) {
            return off;
        }
        // 표식만 넣고 그 사이에 캐럿: 「이제 여기에 치면 된다」
        let at = sel.start + mark.len();
        return Applied { edits: vec![(sel, format!("{mark}{mark}"))], selection: at..at };
    }
    // 고른 글 바로 바깥이 표식이면 벗긴다(안쪽만 고르고 다시 누른 경우)
    if let Some(off) = unwrap_around(text, sel.clone(), mark) {
        return off;
    }
    // 이미 감싸여 있으면 벗긴다(토글). 캐럿은 벗긴 글 끝
    let ch = mark.as_bytes()[0];
    let lead = picked.bytes().take_while(|&b| b == ch).count();
    let trail = picked.bytes().rev().take_while(|&b| b == ch).count();
    if picked.len() >= 2 * mark.len() && mark_on(lead.min(trail).min(picked.len() / 2), mark) {
        let inner = picked[mark.len()..picked.len() - mark.len()].to_string();
        let end = sel.start + inner.len();
        return Applied { edits: vec![(sel, inner)], selection: end..end };
    }
    let new = format!("{mark}{picked}{mark}");
    let end = sel.start + new.len();
    Applied { edits: vec![(sel, new)], selection: end..end }
}

fn link(text: &str, sel: Range<usize>) -> Applied {
    let picked = &text[sel.clone()];
    if picked.is_empty() {
        // 빈 껍데기를 넣고 대괄호 안에 선다 — 이름부터 친다
        let at = sel.start + 1;
        return Applied { edits: vec![(sel, "[]()".into())], selection: at..at };
    }
    let new = format!("[{picked}]()");
    // 한 줄이면 주소 자리(`](` 다음)에 선다. 여러 줄이면 끝에 둔다
    let at = if picked.contains('\n') || picked.contains('\r') { sel.start + new.len() } else { sel.start + picked.len() + 3 };
    Applied { edits: vec![(sel, new)], selection: at..at }
}

/// 서식을 적용한다. `sel`은 바이트 범위(캐럿이면 빈 범위), `fence_lang`은 코드 블록 기본 언어.
/// 적용할 것이 없으면(`None`) 아무것도 하지 않는다.
pub fn apply_format(text: &str, sel: Range<usize>, format: Format, fence_lang: &str) -> Option<Applied> {
    if sel.start > sel.end || sel.end > text.len() || !text.is_char_boundary(sel.start) || !text.is_char_boundary(sel.end) {
        return None;
    }
    match format {
        Format::Bold => return Some(wrap(text, sel, "**")),
        Format::Italic => return Some(wrap(text, sel, "*")),
        Format::Strike => return Some(wrap(text, sel, "~~")),
        Format::Code => return Some(wrap(text, sel, "`")),
        Format::Link => return Some(link(text, sel)),
        Format::HorizontalRule => {
            let mut rule = String::from("\n---\n");
            if column_of(text, sel.start) > 0 {
                rule.insert(0, '\n');
            }
            let end = sel.start + rule.len();
            return Some(Applied { edits: vec![(sel, rule)], selection: end..end });
        }
        Format::CodeBlock => {
            let picked = text[sel.clone()].to_string();
            let mut fence = format!("```{fence_lang}\n{picked}\n```\n");
            let lead = column_of(text, sel.start) > 0;
            if lead {
                fence.insert(0, '\n');
            }
            // 블록 안(고른 글)을 다시 고른 채로 둔다
            let body = sel.start + usize::from(lead) + 3 + fence_lang.len() + 1;
            let end = body + picked.len();
            return Some(Applied { edits: vec![(sel, fence)], selection: body..end });
        }
        _ => {}
    }

    // 줄머리 표식: 고른 줄 전부
    let first_start = text[..sel.start].rfind('\n').map_or(0, |i| i + 1);
    // 선택이 줄 머리에서 끝나면(여러 줄 선택 끝) 그 줄은 포함하지 않는다
    let end_at = if sel.end > sel.start && text.as_bytes()[sel.end - 1] == b'\n' { sel.end - 1 } else { sel.end };
    let last_end = text[end_at..].find('\n').map_or(text.len(), |i| end_at + i);
    let block = &text[first_start..last_end];

    let mut changed = false;
    let mut out: Vec<String> = Vec::new();
    // 번호 목록은 들여쓰기 수준마다 따로 센다(수준, 지금 번호). 얕은 줄이 오면 더 깊은 수준은 끝난다
    let mut counters: Vec<(usize, usize)> = Vec::new();
    for line in block.split('\n') {
        // 목록 서식은 줄 앞 들여쓰기를 지킨다(중첩 목록이 바깥 수준으로 끌려 나오지 않게)
        let indent = &line[..line.len() - line.trim_start().len()];
        let order = {
            counters.retain(|&(lvl, _)| lvl <= indent.len());
            match counters.last_mut() {
                Some((lvl, n)) if *lvl == indent.len() => {
                    *n += 1;
                    *n
                }
                _ => {
                    counters.push((indent.len(), 1));
                    1
                }
            }
        };
        let body = strip_prefix(line);
        let body_in = format!("{indent}{body}");
        let new = match format {
            Format::Paragraph | Format::H1 | Format::H2 | Format::H3 | Format::H4 | Format::H5 | Format::H6 => {
                let mut wanted = heading_level_of_format(format).unwrap_or(0);
                // 같은 수준을 다시 주면 본문으로
                if wanted > 0 && wanted == heading_level_of_line(line) {
                    wanted = 0;
                }
                if wanted > 0 { format!("{} {body}", "#".repeat(wanted)) } else { body }
            }
            Format::Quote => if prefix_of(line) != Prefix::Quote { format!("> {body}") } else { body },
            Format::Bullet => if prefix_of(line) != Prefix::Bullet { format!("{indent}- {body}") } else { body_in },
            Format::Task => if prefix_of(line) != Prefix::Task { format!("{indent}- [ ] {body}") } else { body_in },
            Format::Ordered => if prefix_of(line) != Prefix::Ordered { format!("{indent}{order}. {body}") } else { body_in },
            _ => return None,
        };
        if new != line {
            changed = true;
        }
        out.push(new);
    }
    if !changed {
        return None;
    }
    let joined = out.join("\n");
    let end = first_start + joined.len();
    Some(Applied { edits: vec![(first_start..last_end, joined)], selection: end..end })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, sel: Range<usize>, f: Format) -> (String, Range<usize>) {
        let a = apply_format(text, sel, f, "").expect("적용");
        let mut s = text.to_string();
        for (r, n) in a.edits.iter().rev() {
            s.replace_range(r.clone(), n);
        }
        (s, a.selection)
    }

    #[test]
    fn bold_wraps_toggles_and_inserts_pair_for_empty_selection() {
        assert_eq!(run("ab cd", 0..2, Format::Bold).0, "**ab** cd");
        assert_eq!(run("**ab** cd", 0..6, Format::Bold).0, "ab cd");
        // 캐럿이 낱말 끝·안이면 그 낱말을 감싸고, 다시 하면 벗긴다
        let (s, sel) = run("x", 1..1, Format::Bold);
        assert_eq!(s, "**x**");
        assert_eq!(sel, 5..5);
        assert_eq!(run("**x**", 3..3, Format::Bold).0, "x");
        assert_eq!(run("a 한글단어 b", 5..5, Format::Code).0, "a `한글단어` b");
        // 낱말이 없는 자리(공백 사이)는 표식 한 쌍만 넣고 그 사이에 캐럿
        let (s, sel) = run("a  b", 2..2, Format::Bold);
        assert_eq!(s, "a **** b");
        assert_eq!(sel, 4..4, "표식 사이에 캐럿");
        assert_eq!(run("한글", 0..6, Format::Italic).0, "*한글*");
        assert_eq!(run("a", 0..1, Format::Code).0, "`a`");
        assert_eq!(run("a", 0..1, Format::Strike).0, "~~a~~");
    }

    #[test]
    fn link_places_caret_for_address() {
        let (s, sel) = run("abc", 0..3, Format::Link);
        assert_eq!(s, "[abc]()");
        assert_eq!(sel, 6..6, "주소 자리");
        let (s, sel) = run("", 0..0, Format::Link);
        assert_eq!((s.as_str(), sel), ("[]()", 1..1));
    }

    #[test]
    fn headings_replace_not_stack_and_toggle_off() {
        assert_eq!(run("제목", 0..0, Format::H2).0, "## 제목");
        assert_eq!(run("# 제목", 0..0, Format::H3).0, "### 제목");
        assert_eq!(run("## 제목", 0..0, Format::H2).0, "제목", "같은 수준을 다시 주면 본문");
        assert_eq!(run("## 제목", 0..0, Format::Paragraph).0, "제목");
        assert!(apply_format("본문", 0..0, Format::Paragraph, "").is_none());
    }

    #[test]
    fn list_formats_apply_to_every_selected_line_and_toggle() {
        let (s, _) = run("a\nb\nc", 0..5, Format::Bullet);
        assert_eq!(s, "- a\n- b\n- c");
        assert_eq!(run("- a\n- b", 0..7, Format::Bullet).0, "a\nb");
        assert_eq!(run("a\nb", 0..3, Format::Ordered).0, "1. a\n2. b");
        assert_eq!(run("- a", 0..0, Format::Ordered).0, "1. a", "표식을 바꾼다");
        assert_eq!(run("- a", 0..0, Format::Task).0, "- [ ] a", "할 일은 글머리표와 구별");
        assert_eq!(run("- [ ] a", 0..0, Format::Task).0, "a");
        assert_eq!(run("a", 0..0, Format::Quote).0, "> a");
        assert_eq!(run("> a", 0..0, Format::Quote).0, "a");
    }

    #[test]
    fn selection_ending_at_line_start_excludes_that_line() {
        assert_eq!(run("a\nb\nc", 0..2, Format::Bullet).0, "- a\nb\nc");
    }

    #[test]
    fn hr_and_code_block_insert_between_lines() {
        assert_eq!(run("", 0..0, Format::HorizontalRule).0, "\n---\n");
        assert_eq!(run("ab", 2..2, Format::HorizontalRule).0, "ab\n\n---\n");
        let a = apply_format("x", 0..1, Format::CodeBlock, "rust").unwrap();
        assert_eq!(a.edits[0].1, "```rust\nx\n```\n");
        assert_eq!(&a.edits[0].1[a.selection.clone()], "x");
    }

    /// 표식 안쪽을 고르거나 표식 사이에 캐럿을 두고 다시 누르면 벗긴다(겹쳐 감싸 `****` 가 되지 않는다).
    #[test]
    fn toggle_off_from_inside_the_marks() {
        let (s, sel) = run("**ab** cd", 2..4, Format::Bold);
        assert_eq!(s, "ab cd", "안쪽을 고르고 굵게 → 해제");
        assert_eq!(sel, 2..2);
        assert_eq!(run("a **** b", 4..4, Format::Bold).0, "a  b", "빈 표식 사이 캐럿 → 표식 쌍을 지운다");
        assert_eq!(run("~~ab~~", 2..4, Format::Strike).0, "ab");
        assert_eq!(run("`ab`", 1..3, Format::Code).0, "ab");
        assert_eq!(run("*ab*", 1..3, Format::Italic).0, "ab");
        // 기울임과 굵게를 섞어 헷갈리지 않는다: `**` 는 기울임이 아니다
        assert_eq!(run("**ab**", 2..4, Format::Italic).0, "***ab***", "굵게 안에서 기울임은 더한다");
        assert_eq!(run("***ab***", 3..5, Format::Italic).0, "**ab**", "굵은 기울임에서 기울임만 뺀다");
        assert_eq!(run("***ab***", 3..5, Format::Bold).0, "*ab*", "굵은 기울임에서 굵게만 뺀다");
        assert_eq!(run("*ab*", 1..3, Format::Bold).0, "***ab***", "기울임 안에서 굵게는 더한다");
        assert_eq!(run("**ab**", 0..6, Format::Italic).0, "***ab***", "표식째 고른 굵게에 기울임을 더한다");
        assert_eq!(run("**ab**", 4..4, Format::Bold).0, "ab", "낱말 끝 캐럿 → 해제(기존)");
    }

    /// 중첩 목록 줄에 목록 서식을 주거나 떼도 들여쓰기는 그대로 둔다. 번호는 들여쓰기 수준마다 따로 센다.
    #[test]
    fn list_formats_keep_nested_indent() {
        assert_eq!(run("- a\n  - b\n  - c\n- d", 0..19, Format::Ordered).0, "1. a\n  1. b\n  2. c\n2. d");
        assert_eq!(run("1. a\n   1. b", 0..12, Format::Bullet).0, "- a\n   - b");
        assert_eq!(run("- a\n  - b", 4..4, Format::Task).0, "- a\n  - [ ] b");
        assert_eq!(run("  - [ ] b", 0..0, Format::Task).0, "  b", "떼어도 들여쓰기는 남는다");
        assert_eq!(run("  b", 0..0, Format::Bullet).0, "  - b");
    }

    #[test]
    fn keeps_utf8_boundaries() {
        assert!(apply_format("한", 1..2, Format::Bold, "").is_none());
    }
}
