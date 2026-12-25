//! 이모지 단축 이름 `:smile:` → 😄 (docs/80 P1, 원본 `sc-mdview` 의 `markdown-it-emoji` `full`).
//!
//! 이름 표는 원본이 쓰던 `markdown-it-emoji` 3.1.0 `lib/data/full.mjs` 를 그대로 옮긴 자료(`data/emoji.tsv`, MIT — 고지
//! `data/LICENSE-markdown-it-emoji`)다. 새 크레이트를 들이지 않았다: 원본과 **같은 이름 1,903개**가 맞아야 해서다
//! (gemoji 계열 크레이트는 이름 몇 개가 다르다).
//!
//! 판정은 원본 `replace.mjs` 그대로:
//! - `:이름:` 과 감정 기호 단축(`:)`·`<3`·`:D` … `shortcuts.mjs`) 중 **가장 왼쪽·가장 긴 것** 하나(원본 정규식은 이름을 거꾸로 정렬해
//!   이어 붙였다 — 같은 자리에서 맞는 것끼리는 긴 것이 먼저다).
//! - 감정 기호 단축은 앞뒤가 공백·문장 부호·제어 문자(유니코드 Z·P·Cc)일 때만(`http://` 의 `:/` 를 막는다). 맞았는데 앞뒤가 틀리면 그
//!   자리는 건너뛴다(짧은 것으로 다시 찾지 않는다 — 원본과 같다).
//! - 코드·수식 안은 mdast 가 `InlineCode`/`InlineMath` 로 떼어 주므로 보지 않는다. 자동 링크 글자도 보지 않는다(`syntax_ext`).

use std::collections::HashMap;
use std::ops::Range;
use std::sync::OnceLock;

const DATA: &str = include_str!("../data/emoji.tsv");

/// 감정 기호 단축(원본 `lib/data/shortcuts.mjs`) → 이름.
const SHORTCUTS: &[(&str, &[&str])] = &[
    ("angry", &[">:(", ">:-("]),
    ("blush", &[":\")", ":-\")"]),
    ("broken_heart", &["</3", "<\\3"]),
    ("confused", &[":/", ":-/"]),
    ("cry", &[":'(", ":'-(", ":,(", ":,-("]),
    ("frowning", &[":(", ":-("]),
    ("heart", &["<3"]),
    ("imp", &["]:(", "]:-("]),
    ("innocent", &["o:)", "O:)", "o:-)", "O:-)", "0:)", "0:-)"]),
    ("joy", &[":')", ":'-)", ":,)", ":,-)", ":'D", ":'-D", ":,D", ":,-D"]),
    ("kissing", &[":*", ":-*"]),
    ("laughing", &["x-)", "X-)"]),
    ("neutral_face", &[":|", ":-|"]),
    ("open_mouth", &[":o", ":-o", ":O", ":-O"]),
    ("rage", &[":@", ":-@"]),
    ("smile", &[":D", ":-D"]),
    ("smiley", &[":)", ":-)"]),
    ("smiling_imp", &["]:)", "]:-)"]),
    ("sob", &[":,'(", ":,'-(", ";(", ";-("]),
    ("stuck_out_tongue", &[":P", ":-P"]),
    ("sunglasses", &["8-)", "B-)"]),
    ("sweat", &[",:(", ",:-("]),
    ("sweat_smile", &[",:)", ",:-)"]),
    ("unamused", &[":s", ":-S", ":z", ":-Z", ":$", ":-$"]),
    ("wink", &[";)", ";-)"]),
];

struct Table {
    names: HashMap<&'static str, &'static str>,
    /// (단축, 이모지) — 긴 것 먼저.
    shortcuts: Vec<(&'static str, &'static str)>,
    longest_name: usize,
}

fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        let names: HashMap<&'static str, &'static str> = DATA
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once('\t'))
            .collect();
        let mut shortcuts: Vec<(&'static str, &'static str)> =
            SHORTCUTS.iter().flat_map(|(name, list)| list.iter().filter_map(|s| Some((*s, *names.get(name)?)))).collect();
        shortcuts.sort_by_key(|(s, _)| std::cmp::Reverse(s.len()));
        let longest_name = names.keys().map(|k| k.len()).max().unwrap_or(0);
        Table { names, shortcuts, longest_name }
    })
}

/// 단축 이름의 이모지(`smile` → 😄). 콜론은 붙이지 않는다.
pub fn lookup(name: &str) -> Option<&'static str> {
    table().names.get(name).copied()
}

/// 이름 표 크기(시험·도움말).
pub fn len() -> usize {
    table().names.len()
}

/// 원본 `ZPCc`(유니코드 공백·문장 부호·제어 문자) 근사: 공백·제어 문자, ASCII 문장 부호(기호 `$+<=>^`|~` 는 유니코드 S 라 뺀다),
/// 그 밖 ASCII 아닌 글자 중 글자·숫자가 아닌 것.
fn zpcc(c: char) -> bool {
    if c.is_whitespace() || c.is_control() {
        return true;
    }
    if c.is_ascii() {
        return c.is_ascii_punctuation() && !"$+<=>^`|~".contains(c);
    }
    !c.is_alphanumeric()
}

/// 글에서 바꿀 자리(바이트 범위, 이모지). `usable(k)` 가 거짓인 바이트(이스케이프한 글자·이미 바꾼 자리)를 걸치는 것은 뺀다.
pub fn find(text: &str, usable: impl Fn(usize) -> bool) -> Vec<(Range<usize>, &'static str)> {
    let t = table();
    let b = text.as_bytes();
    // 빨리 묻기: 이름·단축은 모두 `:`·`<`·`;`·`)` 중 하나를 품는다
    if !b.iter().any(|&c| matches!(c, b':' | b'<' | b';' | b')')) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut k = 0;
    while k < b.len() {
        // 후보 첫 글자: 기호 여섯, 또는 `o: x- 8- B- 0:` 처럼 다음 글자가 `:`·`-` 인 글자
        let lead = matches!(b[k], b':' | b'<' | b'>' | b']' | b';' | b',')
            || (matches!(b[k], b'o' | b'O' | b'0' | b'x' | b'X' | b'8' | b'B') && matches!(b.get(k + 1), Some(b':' | b'-')));
        if !lead {
            k += 1;
            continue;
        }
        // 이 자리에서 맞는 가장 긴 후보: (끝, 이모지, 단축인가)
        let mut best: Option<(usize, &'static str, bool)> = None;
        if b[k] == b':' {
            let limit = (k + 2 + t.longest_name).min(b.len());
            if let Some(rel) = b[k + 1..limit].iter().position(|&c| c == b':')
                && rel > 0
                && let Some(e) = text.get(k + 1..k + 1 + rel).and_then(lookup)
            {
                best = Some((k + rel + 2, e, false));
            }
        }
        for (s, e) in &t.shortcuts {
            if best.is_some_and(|(end, _, _)| end - k >= s.len()) {
                break;
            }
            if s.as_bytes()[0] == b[k] && b[k..].starts_with(s.as_bytes()) {
                best = Some((k + s.len(), e, true));
                break;
            }
        }
        let Some((end, emoji, shortcut)) = best else {
            k += 1;
            continue;
        };
        let ok = (k..end).all(&usable)
            && (!shortcut
                || (text[..k].chars().next_back().is_none_or(zpcc) && text[end..].chars().next().is_none_or(zpcc)));
        if ok {
            out.push((k..end, emoji));
        }
        k = end;
    }
    out
}

// ── 이모지 표현 구간(docs/98 6.5, #8·#9) ────────────────────────────────────────

/// 그림 문자(Extended_Pictographic 근사 — 넓게 잡는다: [`needs_emoji_font`] 가 변형 선택자·ZWJ·키캡을 함께 요구하므로
/// 여기 걸려도 혼자서는 바뀌지 않는다).
fn is_pictographic(c: char) -> bool {
    matches!(c as u32,
        0xA9 | 0xAE | 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x24C2 | 0x2934 | 0x2935 | 0x3030 | 0x303D | 0x3297 | 0x3299
        | 0x2190..=0x21FF | 0x2300..=0x23FF | 0x25A0..=0x25FF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0x1F000..=0x1FAFF)
}

/// 자소(grapheme) 하나를 이모지 글꼴로 따로 그려야 하는가.
///
/// 미리보기 본문 글꼴(D2Coding)과 Windows DirectWrite 로는 다음이 깨진다(docs/98 6.5 에서 확인):
/// - **변형 선택자 VS16**(`❤️`·`⚠️`): 본문 글꼴에 흑백 글리프(`U+2764`·`U+26A0`)가 있어 대체 글꼴로 넘어가지 않는다.
/// - **키캡**(`1️⃣`): 숫자는 본문 글꼴, `U+20E3` 만 대체 글꼴로 갈라져 겹친다.
/// - **ZWJ 연쇄**(`👨‍👩‍👧`): 앞뒤에 한글이 있으면 DirectWrite 가 이모지를 한글 문자 체계로 묶어 모양을 잡다가 연쇄가 조각난다
///   (글꼴을 이모지 글꼴로 바꿔도 같은 줄 안에서는 그대로 — 따로 모양을 잡아야 한다).
///
/// 코드포인트 하나짜리 이모지(`😀`)·피부색 조합(`👍🏽`)은 대체 글꼴로 이미 바르게 나와 건드리지 않는다. 변형 선택자 없는
/// `❤` 는 유니코드 기본이 글자 표현이라 본문 글꼴 그대로 둔다(웹도 글꼴 목록에 그 글리프가 있으면 그 글꼴로 그린다). 국기(지역
/// 표시 기호 둘)는 Windows 이모지 글꼴에 없어 바꿔도 소용이 없다.
pub fn needs_emoji_font(grapheme: &str) -> bool {
    let mut chars = grapheme.chars();
    let Some(first) = chars.next() else { return false };
    let rest = chars.as_str();
    if rest.is_empty() {
        return false;
    }
    if matches!(first, '0'..='9' | '#' | '*') {
        return rest.contains('\u{20E3}');
    }
    is_pictographic(first) && rest.chars().any(|c| matches!(c, '\u{FE0F}' | '\u{200D}' | '\u{20E3}'))
}

/// 글에서 이모지 글꼴로 따로 그릴 자소 범위(바이트, [`needs_emoji_font`]). 변형 선택자·ZWJ·키캡이 없는 글은 바로 빈 목록.
pub fn presentation_ranges(text: &str) -> Vec<Range<usize>> {
    use unicode_segmentation::UnicodeSegmentation as _;
    if !has_presentation_marks(text) {
        return Vec::new();
    }
    text.grapheme_indices(true).filter(|(_, g)| needs_emoji_font(g)).map(|(at, g)| at..at + g.len()).collect()
}

/// 빨리 묻기: VS16(`EF B8 8F`)·ZWJ(`E2 80 8D`)·키캡(`E2 83 A3`) 바이트가 있는가.
pub fn has_presentation_marks(text: &str) -> bool {
    let b = text.as_bytes();
    b.windows(3).any(|w| matches!(w, [0xEF, 0xB8, 0x8F] | [0xE2, 0x80, 0x8D] | [0xE2, 0x83, 0xA3]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// docs/98 6.5: 이모지 글꼴로 따로 그릴 것만 고른다.
    #[test]
    fn emoji_presentation_graphemes() {
        // 변형 선택자 VS16 → 따로
        assert!(needs_emoji_font("\u{2764}\u{FE0F}"), "❤️");
        assert!(needs_emoji_font("\u{26A0}\u{FE0F}"), "⚠️");
        assert!(needs_emoji_font("\u{A9}\u{FE0F}"), "©️");
        // 변형 선택자 없음 = 글자 표현 → 본문 글꼴 그대로
        assert!(!needs_emoji_font("\u{2764}"), "❤");
        assert!(!needs_emoji_font("\u{26A0}"), "⚠");
        assert!(!needs_emoji_font("\u{2764}\u{FE0E}"), "VS15 = 글자 표현");
        // ZWJ 연쇄
        assert!(needs_emoji_font("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"), "👨‍👩‍👧");
        assert!(needs_emoji_font("\u{1F469}\u{1F3FD}\u{200D}\u{1F4BB}"), "👩🏽‍💻");
        assert!(needs_emoji_font("\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}"), "🏳️‍🌈");
        // 키캡(VS16 있든 없든)
        assert!(needs_emoji_font("1\u{FE0F}\u{20E3}"), "1️⃣");
        assert!(needs_emoji_font("#\u{20E3}"));
        assert!(!needs_emoji_font("1\u{FE0F}"), "키캡 없는 숫자");
        // 이미 바른 것 → 그대로
        assert!(!needs_emoji_font("\u{1F600}"), "😀");
        assert!(!needs_emoji_font("\u{1F44D}\u{1F3FD}"), "👍🏽");
        assert!(!needs_emoji_font("\u{1F1F0}\u{1F1F7}"), "🇰🇷");
        // 글자 + ZWJ(인도계 문자 결합 등)·글자 + VS16 은 이모지가 아니다
        assert!(!needs_emoji_font("a\u{200D}"));
        assert!(!needs_emoji_font("\u{0915}\u{094D}\u{200D}"), "क्‍");
        assert!(!needs_emoji_font("가\u{FE0F}"));
        assert!(!needs_emoji_font(""));
        assert!(!needs_emoji_font("가"));
    }

    #[test]
    fn presentation_ranges_in_mixed_text() {
        let text = "하트 \u{2764}\u{FE0F} 가족 \u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} 엄지 \u{1F44D}\u{1F3FD} 키캡 1\u{FE0F}\u{20E3}웃음 \u{1F600} text \u{2764}";
        let got: Vec<&str> = presentation_ranges(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(got, ["\u{2764}\u{FE0F}", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}", "1\u{FE0F}\u{20E3}"]);
        assert!(presentation_ranges("한글 English 123 \u{1F600} \u{2764}").is_empty());
        assert!(!has_presentation_marks("한글 English \u{1F600}"));
        assert!(has_presentation_marks("\u{26A0}\u{FE0F}"));
        // 단축 이름 표의 값도 같은 판정(`:warning:` = ⚠️, `:heart:` = ❤️, `:rocket:` = 🚀 그대로)
        assert!(needs_emoji_font(lookup("warning").unwrap()));
        assert!(needs_emoji_font(lookup("heart").unwrap()));
        assert!(!needs_emoji_font(lookup("rocket").unwrap()));
    }

    fn apply(text: &str) -> String {
        let mut out = String::new();
        let mut at = 0;
        for (r, e) in find(text, |_| true) {
            out.push_str(&text[at..r.start]);
            out.push_str(e);
            at = r.end;
        }
        out.push_str(&text[at..]);
        out
    }

    #[test]
    fn names_and_table() {
        assert_eq!(len(), 1903);
        assert_eq!(lookup("smile"), Some("😄"));
        assert_eq!(lookup("+1"), Some("👍"));
        assert_eq!(apply("안녕 :smile: :+1: :heart:"), "안녕 😄 👍 ❤️");
        // 모르는 이름은 그대로
        assert_eq!(apply(":없는이름: :nope_nope:"), ":없는이름: :nope_nope:");
        // 붙어 있어도 이름 사이는 이어진다(원본 정규식과 같다)
        assert_eq!(apply("a:smile::smile:b"), "a😄😄b");
    }

    #[test]
    fn shortcuts_need_boundaries() {
        assert_eq!(apply("좋아요 :) 그리고 <3"), "좋아요 😃 그리고 ❤️");
        assert_eq!(apply(":-D 끝"), "😄 끝");
        // 글자 앞뒤에 붙은 단축은 아님(http:// 의 `:/`)
        assert_eq!(apply("http://a.b 예:)"), "http://a.b 예:)");
        assert_eq!(apply("a:)"), "a:)");
        assert_eq!(apply(":)b"), ":)b");
        // 이름이 단축보다 길면 이름(`:sob:` 이 `:s` 가 되지 않는다)
        assert_eq!(apply(":sob:"), "😭");
    }

    #[test]
    fn unusable_bytes_block_matches() {
        // 이스케이프한 콜론(바이트 0)은 쓸 수 없다
        let text = ":smile:";
        assert!(find(text, |k| k != 0).is_empty());
        assert_eq!(find(text, |_| true).len(), 1);
    }
}
