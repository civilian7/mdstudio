//! 미리보기에 보내기 전의 글 다듬기 두 가지(원문은 건드리지 않는다). 원본 `LumiMD.ContentFence`(`MdUnwrapContentFences`)·
//! `LumiMD.BibleRef`(`MdParseBibleHref`·`MdBibleRefText`).
//!
//! - ```` ```content ```` 울타리: 안의 글을 코드가 아니라 마크다운으로 그리도록 여는·닫는 줄을 **빈 줄로** 바꾼다(줄 수를 지켜
//!   미리보기와 소스의 줄 동기화가 어긋나지 않게). 다른 울타리 안의 ```` ```content ````는 글자일 뿐, 닫히지 않았으면 그대로.
//!   `content` 낱말이 없으면 훑지 않는다.
//! - 성경 구절 링크 주소 `v` + 책 2·장 3·절 3자리(범위는 `-` + 8자리) → `나훔 1:1`·`잠언 31:10-31`·`잠언 31:30-32:2`.
//!   책 1~66 밖·장·절 0·거꾸로 된 범위는 구절이 아니다. 책 이름은 한국어 고정(원본도 번역 표 한 줄).

/// 울타리 줄이면 (문자, 길이, 정보).
fn parse_fence(line: &str) -> Option<(char, usize, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let ch = rest.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let len = rest.chars().take_while(|c| *c == ch).count();
    if len < 3 {
        return None;
    }
    let info = rest[len..].trim();
    (!(ch == '`' && info.contains('`'))).then_some((ch, len, info))
}

/// ```` ```content ```` 울타리의 여는·닫는 줄을 빈 줄로(LF 글).
pub fn unwrap_content_fences(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains("content") {
        return text.into();
    }
    let mut lines: Vec<&str> = text.split('\n').collect();
    let mut open: Option<(usize, char, usize, bool)> = None;
    let mut blank = Vec::new();
    for (i, raw) in lines.iter().enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        match open {
            None => {
                if let Some((ch, len, info)) = parse_fence(line) {
                    open = Some((i, ch, len, info.eq_ignore_ascii_case("content")));
                }
            }
            Some((at, ch, len, content)) => {
                if let Some((c2, l2, info)) = parse_fence(line)
                    && c2 == ch
                    && l2 >= len
                    && info.is_empty()
                {
                    if content {
                        blank.push(at);
                        blank.push(i);
                    }
                    open = None;
                }
            }
        }
    }
    if blank.is_empty() {
        return text.into();
    }
    for i in blank {
        lines[i] = if lines[i].ends_with('\r') { "\r" } else { "" };
    }
    lines.join("\n").into()
}

const BOOKS: [&str; 66] = [
    "창세기", "출애굽기", "레위기", "민수기", "신명기", "여호수아", "사사기", "룻기", "사무엘상", "사무엘하", "열왕기상", "열왕기하", "역대상", "역대하",
    "에스라", "느헤미야", "에스더", "욥기", "시편", "잠언", "전도서", "아가", "이사야", "예레미야", "예레미야애가", "에스겔", "다니엘", "호세아", "요엘",
    "아모스", "오바댜", "요나", "미가", "나훔", "하박국", "스바냐", "학개", "스가랴", "말라기", "마태복음", "마가복음", "누가복음", "요한복음", "사도행전",
    "로마서", "고린도전서", "고린도후서", "갈라디아서", "에베소서", "빌립보서", "골로새서", "데살로니가전서", "데살로니가후서", "디모데전서", "디모데후서",
    "디도서", "빌레몬서", "히브리서", "야고보서", "베드로전서", "베드로후서", "요한일서", "요한이서", "요한삼서", "유다서", "요한계시록",
];

/// 구절 하나(책·장·절).
pub type Verse = (u32, u32, u32);

fn parse_verse(s: &str) -> Option<Verse> {
    if s.len() != 8 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (b, c, v) = (s[0..2].parse().ok()?, s[2..5].parse().ok()?, s[5..8].parse().ok()?);
    ((1..=66).contains(&b) && c >= 1 && v >= 1).then_some((b, c, v))
}

/// 성경 구절 주소를 푼다(시작, 끝).
pub fn parse_bible_href(href: &str) -> Option<(Verse, Verse)> {
    let t = href.trim();
    let rest = t.strip_prefix(['v', 'V'])?;
    match rest.len() {
        8 => parse_verse(rest).map(|v| (v, v)),
        17 if rest.as_bytes()[8] == b'-' => {
            let (a, b) = (parse_verse(&rest[..8])?, parse_verse(&rest[9..])?);
            (b >= a).then_some((a, b))
        }
        _ => None,
    }
}

/// 읽는 표기. 구절 주소가 아니면 `None`.
pub fn bible_ref_text(href: &str) -> Option<String> {
    let (a, b) = parse_bible_href(href)?;
    let name = |n: u32| BOOKS[(n - 1) as usize];
    let head = format!("{} {}:{}", name(a.0), a.1, a.2);
    Some(if a == b {
        head
    } else if a.0 != b.0 {
        format!("{head}-{} {}:{}", name(b.0), b.1, b.2)
    } else if a.1 != b.1 {
        format!("{head}-{}:{}", b.1, b.2)
    } else {
        format!("{head}-{}", b.2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_fences() {
        let t = "앞\n```content\n**굵게** [링크](x)\n```\n```js\n```content\n```\n끝";
        assert_eq!(unwrap_content_fences(t), "앞\n\n**굵게** [링크](x)\n\n```js\n```content\n```\n끝");
        let open = "```content\n안 닫힘";
        assert_eq!(unwrap_content_fences(open), open);
        assert!(matches!(unwrap_content_fences("없음"), std::borrow::Cow::Borrowed(_)));
    }

    #[test]
    fn bible() {
        assert_eq!(bible_ref_text("v34001001").as_deref(), Some("나훔 1:1"));
        assert_eq!(bible_ref_text("v20031010-20031031").as_deref(), Some("잠언 31:10-31"));
        assert_eq!(bible_ref_text("v20031030-20032002").as_deref(), Some("잠언 31:30-32:2"));
        assert_eq!(bible_ref_text("v01001001-66022021").as_deref(), Some("창세기 1:1-요한계시록 22:21"));
        assert_eq!(bible_ref_text("v00000000"), None);
        assert_eq!(bible_ref_text("v20031031-20031010"), None);
        assert_eq!(bible_ref_text("https://x"), None);
    }
}
