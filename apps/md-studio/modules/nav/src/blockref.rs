//! 블록 참조 — 옵시디언의 `[[문서#^아이디]]` 가 가리키는 블록(원본 `LumiMD.BlockRef`).
//!
//! - 아이디는 줄 **끝**의 `^아이디`(앞은 공백이거나 줄 첫머리, 아이디는 ASCII 영숫자와 `-`). `mc^2` 는 위첨자, 가운데 `^abc` 는 글자다.
//! - 앵커 `^아이디` 의 아이디 글자도 같은 규칙 — 한글 아이디는 미리보기에 블록으로 안 그려지므로 받지 않는다.
//! - 블록 범위: 홀로 선 `^아이디` 줄은 위로 빈 줄을 건너 바로 위 블록(코드 울타리면 울타리 전체), 목록 항목·제목 줄은 그 줄 하나,
//!   그 밖(문단)은 위로 빈 줄·제목·코드 직전까지(목록 항목을 만나면 그 항목을 넣고 멈춤 — 항목 이어 쓴 줄).
//! - 앞맺음(YAML)·울타리 안의 `^` 는 세지 않는다. 아이디는 대소문자를 가리지 않고 맞춘다(원본 `SameText`).
//! - 링크를 따라가면 블록이 **시작하는** 줄로 간다(아이디가 붙은 끝 줄로 가면 문단 앞이 화면 위로 밀려난다).

/// 문서 안의 블록 하나(줄 번호는 0부터).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// `^` 를 뗀 아이디.
    pub id: String,
    /// 아이디가 적힌 줄.
    pub id_line: usize,
    /// 블록 첫 줄(따라가면 이 줄).
    pub first: usize,
    /// 블록 끝 줄(포함).
    pub last: usize,
    /// 블록 첫 줄 글(앞뒤 공백·아이디를 뗌).
    pub text: String,
}

fn id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-'
}

/// 앵커(`#` 뒤)가 블록 참조면 `^` 뗀 아이디.
pub fn block_anchor(anchor: &str) -> Option<&str> {
    let id = anchor.trim().strip_prefix('^')?;
    (!id.is_empty() && id.chars().all(id_char)).then_some(id)
}

/// 줄 끝의 블록 아이디.
pub fn line_block_id(line: &str) -> Option<&str> {
    let t = line.trim_end();
    let start = t.char_indices().rev().take_while(|(_, c)| id_char(*c)).last().map(|(i, _)| i)?;
    let before = t[..start].strip_suffix('^')?;
    (before.is_empty() || before.ends_with(char::is_whitespace)).then(|| &t[start..])
}

fn fence_mask(lines: &[&str]) -> Vec<bool> {
    let mut out = Vec::with_capacity(lines.len());
    let mut open: Option<(char, usize)> = None;
    for l in lines {
        let t = l.trim_start();
        let ch = t.chars().next().unwrap_or(' ');
        let run = if ch == '`' || ch == '~' { t.chars().take_while(|c| *c == ch).count() } else { 0 };
        match open {
            Some((c, n)) => {
                out.push(true);
                if ch == c && run >= n && t[run..].trim().is_empty() {
                    open = None;
                }
            }
            None if run >= 3 => {
                out.push(true);
                open = Some((ch, run));
            }
            None => out.push(false),
        }
    }
    out
}

/// 앞맺음 닫는 줄(없으면 `None`).
fn front_matter_end(lines: &[&str]) -> Option<usize> {
    if lines.first().map(|l| l.trim()) != Some("---") {
        return None;
    }
    (1..lines.len()).find(|&i| matches!(lines[i].trim(), "---" | "..."))
}

fn is_list_item(line: &str) -> bool {
    let t = line.trim_start().as_bytes();
    if t.len() < 2 {
        return false;
    }
    if matches!(t[0], b'-' | b'*' | b'+') {
        return t[1] == b' ';
    }
    let n = t.iter().take_while(|b| b.is_ascii_digit()).count();
    n > 0 && n + 1 < t.len() && matches!(t[n], b'.' | b')') && t[n + 1] == b' '
}

fn is_heading(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

fn block_text(line: &str) -> String {
    let t = line.trim();
    match line_block_id(t) {
        Some(id) => t[..t.len() - id.len() - 1].trim_end().to_string(),
        None => t.to_string(),
    }
}

fn lines_of(text: &str) -> Vec<&str> {
    text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect()
}

/// 문서의 블록들(나온 차례).
pub fn list_blocks(text: &str) -> Vec<Block> {
    let lines = lines_of(text);
    list_blocks_in(&lines)
}

fn list_blocks_in(lines: &[&str]) -> Vec<Block> {
    let code = fence_mask(lines);
    // `front` 는 앞맺음 닫는 줄(없으면 -1 에 해당) — 위로 올라갈 때 이 줄을 넘지 않는다
    let front = front_matter_end(lines);
    let start = front.map_or(0, |f| f + 1);
    let above = |i: usize| front.is_none_or(|f| i > f);
    let mut out = Vec::new();
    for i in start..lines.len() {
        if code[i] {
            continue;
        }
        let Some(id) = line_block_id(lines[i]) else { continue };
        let mut b = Block { id: id.to_string(), id_line: i, first: i, last: i, text: String::new() };
        if lines[i].trim() == format!("^{id}") {
            // 홀로 선 아이디 — 빈 줄을 건너 위 블록
            let mut last = i;
            while last > 0 && above(last - 1) && lines[last - 1].trim().is_empty() && !code[last - 1] {
                last -= 1;
            }
            if last > 0 && above(last - 1) {
                let last = last - 1;
                let mut first = last;
                if code[last] {
                    while first > 0 && above(first - 1) && code[first - 1] {
                        first -= 1;
                    }
                } else {
                    while first > 0 && above(first - 1) && !lines[first - 1].trim().is_empty() && !code[first - 1] {
                        first -= 1;
                    }
                }
                b.first = first;
                b.last = last;
            }
        } else if !is_list_item(lines[i]) && !is_heading(lines[i]) {
            let mut first = i;
            while first > 0 && above(first - 1) && !lines[first - 1].trim().is_empty() && !code[first - 1] && !is_heading(lines[first - 1]) {
                first -= 1;
                if is_list_item(lines[first]) {
                    break;
                }
            }
            b.first = first;
        }
        b.text = block_text(lines[b.first]);
        out.push(b);
    }
    out
}

/// 아이디(앞 `^` 있어도 됨)로 블록을 찾는다. 대소문자 무시.
pub fn find_block(text: &str, id: &str) -> Option<Block> {
    let id = id.trim();
    let id = id.strip_prefix('^').unwrap_or(id);
    if id.is_empty() {
        return None;
    }
    list_blocks(text).into_iter().find(|b| b.id.eq_ignore_ascii_case(id))
}

/// 블록 글만 오린다(아이디 표식은 앞 공백까지 뗌). 줄마다 LF 로 끝난다. 못 찾으면 `None`.
pub fn cut_block(text: &str, id: &str) -> Option<String> {
    let b = find_block(text, id)?;
    let lines = lines_of(text);
    let mut out = String::new();
    for (i, l) in lines.iter().enumerate().take(b.last + 1).skip(b.first) {
        if i == b.id_line {
            let t = l.trim_end();
            out.push_str(t[..t.len() - b.id.len() - 1].trim_end());
        } else {
            out.push_str(l);
        }
        out.push('\n');
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules() {
        assert_eq!(block_anchor("^abc-1"), Some("abc-1"));
        assert_eq!(block_anchor("^한글"), None);
        assert_eq!(line_block_id("E = mc^2"), None);
        assert_eq!(line_block_id("끝 공백 ^id   "), Some("id"));
        let b = find_block("# 제목\n첫 줄\n둘째 줄 ^p\n\n다음", "p").unwrap();
        assert_eq!((b.first, b.last), (1, 2));
        assert_eq!(cut_block("- 하나\n- 둘 ^li\n- 셋", "li").as_deref(), Some("- 둘\n"));
    }
}
