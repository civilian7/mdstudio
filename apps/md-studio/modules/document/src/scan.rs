//! 마크다운 원문 훑기: 제목 목록(목차)·울타리 코드 블록·앞맺음. 편집기를 모른다.
//!
//! 원본 `TextEditor.MarkdownScan.pas`(COMPONENT)의 `SCMdScanHeadings`와 그 부품을 옮겼다. 규칙(어기면 목차가 화면과 달라진다):
//! - 울타리는 켰다 껐다가 아니다: 닫는 울타리는 ①같은 글자 ②여는 것보다 짧지 않고 ③정보 문자열이 없어야 한다.
//!   (바깥 `~~~` 안에 안쪽 ```` ``` ````가 있는 문법 설명 문서가 정확히 이 모양이다.) 닫히지 않은 울타리는 끝까지 코드다.
//! - 앞맺음(문서 맨 앞 `---` … `---`/`...`)은 건너뛴다: 닫는 `---`가 윗줄을 밑줄식 제목으로 만들기 때문이다.
//! - 인용 안의 제목(`> ## 제목`)도 제목이다. 네 칸 이상 들여쓴 줄은 코드다. `#` 뒤에는 공백이 있어야 제목이다.
//! - 밑줄식(Setext) 제목은 글이 있는 줄이 제목이고 다음 줄이 `===`/`---`다. 윗줄이 빈 줄·목록·인용·울타리·다른 제목이면 밑줄이 아니다.

/// 제목 하나(원문에서 찾은 것).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    /// 단계 1~6.
    pub level: usize,
    /// `#`과 앞뒤 공백·닫는 `#`을 걷어낸 글.
    pub title: String,
    /// 원문에서 이 제목이 있는 줄(0부터). 밑줄식이면 글이 있는 줄.
    pub line: usize,
}

/// 원문을 줄로 쪼갠다. CRLF·CR·LF 모두 줄바꿈. 빈 글은 줄 0개, 끝의 줄바꿈은 빈 끝줄 하나.
pub fn split_lines(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    let b = text.as_bytes();
    let mut out = Vec::new();
    let (mut start, mut i) = (0, 0);
    while i < b.len() {
        if b[i] == b'\r' || b[i] == b'\n' {
            out.push(&text[start..i]);
            if b[i] == b'\r' && i + 1 < b.len() && b[i + 1] == b'\n' {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    out.push(&text[start..]);
    out
}

/// 울타리 줄이면 (글자, 길이, 정보 문자열 유무).
fn parse_fence(line: &str) -> Option<(char, usize, bool)> {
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
    // 백틱 울타리의 정보 문자열에는 백틱이 올 수 없다(한 줄짜리 코드 조각을 울타리로 오인하지 않게)
    if marker == '`' && info.contains('`') {
        return None;
    }
    Some((marker, len, info.chars().any(|c| c > ' ')))
}

/// 줄 모양만으로 울타리인가(여는 것인지 닫는 것인지는 위에서부터 세어야 안다).
pub fn is_fence_line(line: &str) -> bool {
    parse_fence(line).is_some()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    None,
    Open,
    Close,
    Inside,
}

#[derive(Default)]
struct FenceState {
    marker: char,
    len: usize,
}

fn step_fence(line: &str, st: &mut FenceState) -> Step {
    let Some((marker, len, has_info)) = parse_fence(line) else { return Step::None };
    if st.len == 0 {
        *st = FenceState { marker, len };
        return Step::Open;
    }
    if marker == st.marker && len >= st.len && !has_info {
        st.len = 0;
        return Step::Close;
    }
    Step::Inside
}

/// 줄마다 울타리 코드 블록 안(여는·닫는 울타리 줄 포함)이면 `true`.
pub fn fence_lines(text: &str) -> Vec<bool> {
    let lines = split_lines(text);
    let mut st = FenceState::default();
    lines
        .iter()
        .map(|l| {
            let s = step_fence(l, &mut st);
            s != Step::None || st.len > 0
        })
        .collect()
}

/// 문서 맨 앞의 YAML 앞맺음이 차지한 줄 수(없으면 0, 닫는 줄이 없으면 앞맺음이 아니다). 곧 본문 첫 줄 번호.
pub fn front_matter_end(lines: &[&str]) -> usize {
    if lines.first().is_none_or(|l| l.trim_end() != "---") {
        return 0;
    }
    for (i, l) in lines.iter().enumerate().skip(1) {
        let t = l.trim_end();
        if t == "---" || t == "..." {
            return i + 1;
        }
    }
    0
}

/// 인용 표시(`>`)를 걷어 낸 줄. 겹쳐도 되고(`>> x`), 들여쓰기 네 칸 이상이면 코드라 멈춘다.
fn strip_quote(line: &str) -> &str {
    let mut cur = line;
    loop {
        let t = cur.trim_start();
        if !t.starts_with('>') || cur.len() - t.len() >= 4 {
            return cur;
        }
        cur = &t[1..];
        if let Some(r) = cur.strip_prefix(' ') {
            cur = r;
        }
    }
}

fn is_list_item(line: &str) -> bool {
    let t = line.trim_start();
    let b = t.as_bytes();
    if b.len() < 2 {
        return false;
    }
    if matches!(b[0], b'-' | b'*' | b'+') && b[1] == b' ' {
        return true;
    }
    let digits = b.iter().take_while(|c| c.is_ascii_digit()).count();
    digits > 0 && digits + 1 < b.len() && matches!(b[digits], b'.' | b')') && b[digits + 1] == b' '
}

/// 제목이면 (단계, 글).
fn parse_heading(line: &str) -> Option<(usize, String)> {
    let t = line.trim_start();
    if line.len() - t.len() >= 4 {
        return None;
    }
    let hashes = t.bytes().take_while(|&c| c == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    // `#` 뒤에는 공백이 있어야 제목이다(없으면 `#해시태그`). 줄이 `#`만으로 끝나면 빈 제목
    if t.len() > hashes && t.as_bytes()[hashes] != b' ' {
        return None;
    }
    let title = t[hashes..].trim().trim_end_matches('#').trim().to_string();
    Some((hashes, title))
}

/// 밑줄식 제목의 밑줄 줄이면 단계(`=` → 1, `-` → 2).
pub fn setext_underline(line: &str) -> Option<usize> {
    let t = line.trim_start();
    if line.len() - t.len() >= 4 {
        return None;
    }
    let t = t.trim_end();
    let c = t.chars().next()?;
    if (c != '=' && c != '-') || !t.chars().all(|x| x == c) {
        return None;
    }
    Some(if c == '=' { 1 } else { 2 })
}

fn can_take_setext_underline(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() || line.len() - line.trim_start().len() >= 4 {
        return false;
    }
    !(parse_heading(line).is_some() || setext_underline(line).is_some() || is_fence_line(line) || is_list_item(line) || t.starts_with('>'))
}

/// 제목 목록(목차).
pub fn headings(text: &str) -> Vec<Heading> {
    headings_in(&split_lines(text))
}

/// [`headings`]와 같되 이미 쪼갠 줄에서(자동 수정의 `detect`처럼 줄 목록만 가진 쪽).
pub fn headings_in(lines: &[&str]) -> Vec<Heading> {
    let mut out = Vec::new();
    let mut fence = FenceState::default();
    for i in front_matter_end(lines)..lines.len() {
        if step_fence(lines[i], &mut fence) != Step::None {
            continue;
        }
        // 울타리 안은 건너뛴다: 코드의 `# 주석`이 목차에 오르면 안 된다
        if fence.len > 0 {
            continue;
        }
        if let Some((level, title)) = parse_heading(strip_quote(lines[i])) {
            out.push(Heading { level, title, line: i });
            continue;
        }
        // 밑줄식: 제목은 이 줄이고 밑줄은 다음 줄이다
        if i + 1 < lines.len()
            && can_take_setext_underline(lines[i])
            && let Some(level) = setext_underline(lines[i + 1])
        {
            out.push(Heading { level, title: lines[i].trim().to_string(), line: i });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(text: &str) -> Vec<(usize, String, usize)> {
        headings(text).into_iter().map(|h| (h.level, h.title, h.line)).collect()
    }

    #[test]
    fn atx_headings_with_closing_hashes_and_hashtags() {
        let t = titles("# 하나\n## 둘 ##\n#해시태그\n####### 일곱\n    # 코드\n###");
        assert_eq!(t, vec![(1, "하나".into(), 0), (2, "둘".into(), 1), (3, String::new(), 5)]);
    }

    #[test]
    fn code_fences_hide_headings_and_nest_by_marker_and_length() {
        let doc = "~~~\n```\n# 안쪽 주석\n```\n# 여전히 코드\n~~~\n# 진짜";
        assert_eq!(titles(doc), vec![(1, "진짜".into(), 6)]);
        // 닫히지 않은 울타리는 끝까지 코드
        assert!(titles("```\n# a\n# b").is_empty());
        // 정보 문자열이 붙은 울타리는 닫지 못한다
        assert_eq!(titles("```\n```rust\n# 코드\n```\n# 밖"), vec![(1, "밖".into(), 4)]);
    }

    #[test]
    fn front_matter_is_skipped_but_mid_document_rule_is_not_front_matter() {
        assert_eq!(titles("---\ntitle: x\nnote: 이 줄이 제목이 되면 안 된다\n---\n# 본문"), vec![(1, "본문".into(), 4)]);
        // 닫는 줄이 없으면 앞맺음이 아니다
        assert_eq!(titles("---\n# 제목"), vec![(1, "제목".into(), 1)]);
    }

    #[test]
    fn quoted_headings_count() {
        assert_eq!(titles("> ## 인용 제목\n>> # 겹"), vec![(2, "인용 제목".into(), 0), (1, "겹".into(), 1)]);
    }

    #[test]
    fn setext_headings_point_at_the_text_line() {
        let t = titles("제목\n===\n\n부제\n---\n\n- 목록\n---\n\n---");
        assert_eq!(t, vec![(1, "제목".into(), 0), (2, "부제".into(), 3)]);
    }

    #[test]
    fn fence_lines_mark_open_close_and_inside() {
        assert_eq!(fence_lines("a\n```\nb\n```\nc"), vec![false, true, true, true, false]);
        assert_eq!(fence_lines("`한 줄 코드`\nx"), vec![false, false]);
    }

    #[test]
    fn splits_crlf_cr_lf_like_the_original() {
        assert_eq!(split_lines("a\r\nb\rc\nd"), vec!["a", "b", "c", "d"]);
        assert_eq!(split_lines("a\n"), vec!["a", ""]);
        assert!(split_lines("").is_empty());
    }
}
