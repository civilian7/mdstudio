//! 한영 자동 교정(docs/24 '한영 자동 교정'). 툴킷 독립(GPUI 를 모른다).
//!
//! 한국어 사용자가 한영 전환을 잊고 영어 낱말을 한글 자판 상태로 치면(`select` → `ㄴ딛ㅊㅅ`, `git` → `햣`) 낱말이 끝나는
//! 때(공백·Enter·구두점) 친 키로 되돌려([`to_keys`]) **알려진 어휘**([`Vocab`])에 있을 때만 바꾼다([`suggest`]).
//!
//! 오탐을 막는 규칙(모두 [`suggest`] 안):
//! - 한글이 한 글자는 있어야 하고, 한글·ASCII 영숫자·`_`·`$` 밖의 글자가 있으면 건드리지 않는다.
//! - 되돌린 키가 두 글자 이상이고 영문자·`_`·`$`로 시작해야 한다.
//! - 낱말 자체가 어휘에 있으면(한글 테이블·열 이름 등) 그대로 둔다.
//! - 모두 완성된 음절이라 진짜 한국어처럼 보이면(`and` → `뭉`, `when` → `조두`, `db` → `유`) **강한 어휘**만 쓴다(자주 쓰는 SQL
//!   키워드·JS 이름). 스키마 이름·드문 키워드는 자모가 낱으로 남는 꼴(`ㅑㅇ` = `id`)일 때만.
//! - 대소문자만 다른 후보가 여럿이면(`Result`·`result`) 키 대소문자와 같은 것, 없으면 건드리지 않는다.
//!
//! 문자열·주석·인용 식별자 안인지, 별칭 자리인지는 언어마다 앱이 판단한다(`lumi_sqlassist::word_slot`,
//! `lumi_jsassist::syntax::regions`).

mod compose;
mod english;
mod keys;

use std::collections::HashMap;

pub use compose::{compose, key_jamo};
pub use english::{COMMON_ENGLISH, EnglishWords};
pub use keys::{is_hangul, is_jamo, is_syllable, jamo_keys, to_keys};

/// 낱말을 이루는 글자(한글·ASCII 영숫자·`_`·`$`).
pub fn is_word_char(c: char) -> bool {
    is_hangul(c) || c.is_ascii_alphanumeric() || c == '_' || c == '$'
}

/// 낱말을 끝내는 글자: 공백·줄 바꿈·구두점·괄호·연산자. 낱말 글자·따옴표가 아닌 것.
pub fn is_boundary(c: char) -> bool {
    !is_word_char(c) && !matches!(c, '\'' | '"' | '`') && (c.is_whitespace() || c.is_ascii_punctuation())
}

/// 한 낱말로 보는 최대 글자 수(더 길면 낱말로 보지 않는다).
pub const MAX_WORD_CHARS: usize = 48;

/// `text` 끝에서 끝나는 낱말의 시작 바이트. 한글이 없거나, 너무 길거나(앞에 낱말 글자가 더 있음) 비면 `None`.
pub fn word_ending_at(text: &str) -> Option<usize> {
    let mut start = text.len();
    let mut count = 0;
    let mut hangul = false;
    for (i, c) in text.char_indices().rev() {
        if !is_word_char(c) {
            break;
        }
        count += 1;
        if count > MAX_WORD_CHARS {
            return None;
        }
        hangul |= is_hangul(c);
        start = i;
    }
    (start < text.len() && hangul).then_some(start)
}

/// 모두 완성된 한글 음절인 낱말(진짜 한국어처럼 보임).
pub fn looks_korean(word: &str) -> bool {
    !word.is_empty() && word.chars().all(is_syllable)
}

/// 어휘 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 대소문자를 가리지 않는 키워드(SQL). 바꾼 글은 키 대소문자를 따른다(Shift 로 친 키가 있으면 대문자, 아니면 소문자).
    Keyword,
    /// 이름(테이블·열·JS 이름). 저장된 철자 그대로 넣는다.
    Name,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    text: String,
    kind: Kind,
    strong: bool,
}

/// 교정 어휘. 찾기는 소문자 키로(대소문자 무시).
#[derive(Debug, Clone, Default)]
pub struct Vocab {
    map: HashMap<String, Vec<Entry>>,
    exact: std::collections::HashSet<String>,
}

impl Vocab {
    pub fn new() -> Self {
        Self::default()
    }

    fn add(&mut self, text: &str, kind: Kind, strong: bool) {
        if text.is_empty() {
            return;
        }
        self.exact.insert(text.to_string());
        // 한글이 든 이름은 찾을 일이 없다(되돌린 키는 ASCII) — '낱말 자체가 어휘' 판단에만 쓴다
        if !text.is_ascii() {
            return;
        }
        let list = self.map.entry(text.to_ascii_lowercase()).or_default();
        match list.iter_mut().find(|e| e.text == text && e.kind == kind) {
            Some(e) => e.strong |= strong,
            None => list.push(Entry { text: text.to_string(), kind, strong }),
        }
    }

    /// 키워드를 더한다(대소문자 무시). `strong`이면 한국어처럼 보이는 낱말도 바꾼다.
    pub fn add_keyword(&mut self, word: &str, strong: bool) {
        self.add(word, Kind::Keyword, strong);
    }

    /// 이름을 더한다(철자 그대로).
    pub fn add_name(&mut self, name: &str, strong: bool) {
        self.add(name, Kind::Name, strong);
    }

    /// 그 글 그대로 어휘에 있다(한글 이름 포함).
    pub fn contains(&self, word: &str) -> bool {
        self.exact.contains(word)
    }

    pub fn is_empty(&self) -> bool {
        self.exact.is_empty()
    }

    /// 대소문자를 가리지 않고 어휘에 있다(영문 낱말).
    pub fn knows_ignore_case(&self, word: &str) -> bool {
        self.map.contains_key(&word.to_ascii_lowercase())
    }

    pub fn len(&self) -> usize {
        self.exact.len()
    }
}

/// 교정 제안: 한글 자판으로 친 `word`의 영어 낱말. 어휘에 없거나 규칙(모듈 설명)에 걸리면 `None`.
pub fn suggest(word: &str, vocab: &Vocab) -> Option<String> {
    if !word.chars().any(is_hangul) || vocab.contains(word) {
        return None;
    }
    let keys = to_keys(word)?;
    if keys.len() < 2 || !keys.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$') {
        return None;
    }
    let natural = looks_korean(word);
    let found: Vec<&Entry> = vocab.map.get(&keys.to_ascii_lowercase())?.iter().filter(|e| e.strong || !natural).collect();
    // 철자까지 같은 이름이 먼저
    if let Some(e) = found.iter().find(|e| e.kind == Kind::Name && e.text == keys) {
        return Some(e.text.clone());
    }
    let names: Vec<&str> = found.iter().filter(|e| e.kind == Kind::Name).map(|e| e.text.as_str()).collect();
    let keyword = found.iter().any(|e| e.kind == Kind::Keyword);
    if keyword {
        return Some(if keys.chars().any(|c| c.is_ascii_uppercase()) { keys.to_ascii_uppercase() } else { keys.to_ascii_lowercase() });
    }
    match names.as_slice() {
        [one] => Some(one.to_string()),
        _ => None,
    }
}

/// 영→한 판정에 쓰는 둘레 정보.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Nearby {
    /// 같은 줄(주석·문자열) 앞쪽에 이미 한글 음절이 있다.
    pub korean: bool,
}

/// 영→한 교정 제안: 영문 자판으로 친 한글 `word`(`gksrmf`)의 한글(`한글`). 모듈 [`compose`] 규칙으로 **모든 키가 완성
/// 음절**이 되어야 하고, 다음이면 바꾸지 않는다:
/// - 영문자 밖 글자가 있거나 두 글자 미만.
/// - Shift 로 다른 자모가 나오지 않는 키(Q W E R T O P 밖)가 대문자(`TODO`, `Hello` — 한글을 칠 때 누르지 않는 Shift).
/// - 영어 낱말 목록(`english`)이나 어휘(`vocab`: 키워드·식별자·문서에 쓴 낱말)에 있다(대소문자 무시).
/// - 둘레에 한글이 없는데(`nearby.korean`) 두 음절·다섯 키 미만(짧은 외톨이 낱말은 확신이 없다).
pub fn suggest_hangul(word: &str, nearby: Nearby, english: &EnglishWords, vocab: &Vocab) -> Option<String> {
    if word.len() < 2 || !word.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    if word.chars().any(|c| c.is_ascii_uppercase() && !matches!(c, 'Q' | 'W' | 'E' | 'R' | 'T' | 'O' | 'P')) {
        return None;
    }
    if english.contains(word) || vocab.knows_ignore_case(word) {
        return None;
    }
    let hangul = compose(word)?;
    let syllables = hangul.chars().count();
    if !nearby.korean && (syllables < 2 || word.len() < 5) {
        return None;
    }
    Some(hangul)
}

/// `text` 끝에서 끝나는 영문 낱말(영문자만)의 시작 바이트. 앞 글자가 영숫자·`_`·`$`·한글이면(식별자·섞인 낱말) `None`.
pub fn ascii_word_ending_at(text: &str) -> Option<usize> {
    let start = text.len() - text.chars().rev().take_while(|c| c.is_ascii_alphabetic()).map(char::len_utf8).sum::<usize>();
    if start == text.len() || text.len() - start > MAX_WORD_CHARS {
        return None;
    }
    let before = text[..start].chars().next_back();
    (!before.is_some_and(|c| is_word_char(c) || c.is_alphanumeric())).then_some(start)
}

/// 한→영 교정 제안(어휘 없이, 글 모양으로): 한글 자판 상태로 친 영어 낱말(`table` → `ㅅ뮤ㅣㄷ`)을 친 키로 되돌린다.
/// 일반 문서에는 「알려진 낱말」 목록이 없으므로([`suggest`]는 어휘가 있어야 한다) **한국어일 수 없는 모양**만 바꾼다:
///
/// - 한글만으로 된 낱말이고, 글자가 되지 못한 **낱자(호환 자모)가 둘 이상** 섞여 있다. 낱자 하나는 한국어 오타에 흔하다
///   (`했ㅅ브니다`) — 건드리지 않는다. 온전한 음절뿐인 것(`git` → `햣`)도 진짜 한국어일 수 있어 건드리지 않는다.
/// - 낱자뿐이고 세 글자 이하면 초성체·감탄(`ㅋㅋㅋ`·`ㄱㅅ`·`ㅠㅠ`)으로 본다.
/// - 되돌린 키가 영어 낱말 모양이어야 한다: 세 글자 이상, 소문자(첫 글자만 대문자 허용 — 쌍자음·`ㅒ`·`ㅖ` 는 Shift 라 대문자가
///   된다), 모음 `a e i o u` 가 하나는 있고, 자음이 다섯 넘게 이어지지 않고, 같은 글자가 세 번 이어지지 않는다. 한국어를 친
///   키는 모음 대부분이 영어 자음 글자(`ㅏ`=k, `ㅓ`=j, `ㅗ`=h, `ㅜ`=n, `ㅡ`=m, `ㅣ`=l)라 자음이 길게 이어진다.
///
/// ```
/// assert_eq!(lumi_hangul_fix::suggest_english_by_shape("ㅅ뮤ㅣㄷ").as_deref(), Some("table"));
/// assert_eq!(lumi_hangul_fix::suggest_english_by_shape("햣"), None);
/// assert_eq!(lumi_hangul_fix::suggest_english_by_shape("ㅋㅋㅋ"), None);
/// ```
pub fn suggest_english_by_shape(word: &str) -> Option<String> {
    if word.is_empty() || !word.chars().all(is_hangul) {
        return None;
    }
    let total = word.chars().count();
    let lone = word.chars().filter(|c| is_jamo(*c)).count();
    if lone < 2 || (lone == total && total <= 3) {
        return None;
    }
    let keys = to_keys(word)?;
    if keys.len() < 3 || !keys.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    if keys.chars().skip(1).any(|c| c.is_ascii_uppercase()) {
        return None;
    }
    let lower = keys.to_ascii_lowercase();
    let vowel = |c: char| matches!(c, 'a' | 'e' | 'i' | 'o' | 'u');
    if !lower.chars().any(vowel) {
        return None;
    }
    let (mut run, mut same, mut prev) = (0usize, 0usize, '\0');
    for c in lower.chars() {
        run = if vowel(c) || c == 'y' { 0 } else { run + 1 };
        same = if c == prev { same + 1 } else { 1 };
        prev = c;
        if run > 5 || same >= 3 {
            return None;
        }
    }
    Some(keys)
}

#[cfg(test)]
mod shape_tests {
    use super::suggest_english_by_shape as s;

    #[test]
    fn english_typed_on_the_korean_layout_comes_back() {
        for (typed, want) in [("ㅅ뮤ㅣㄷ", "table"), ("ㅗ디ㅣㅐ", "hello"), ("ㅡㄷ그먕", "mermaid"), ("침ㄴㄴ", "class"), ("ㄴㅅㅁㅅㄷ", "state"), ("ㅡㅁ가애주", "markdown")] {
            assert_eq!(s(typed).as_deref(), Some(want), "{typed}");
        }
    }

    #[test]
    fn korean_and_slang_and_typos_stay() {
        // 온전한 음절뿐, 낱자 하나(오타), 초성체·감탄, 낱자가 섞인 한국어
        for typed in ["햣", "안녕하세요", "했ㅅ브니다", "안녕ㅎ", "ㅋㅋㅋ", "ㄱㅅ", "ㅠㅠ", "ㅋㅋㅋㅋㅋ", "ㅎㅎㅎㅎ", "ㄱㅅㄱㅅ", "ㅋㅋ안녕", "ㅇㅋㅇㅋ"] {
            assert_eq!(s(typed), None, "{typed}");
        }
        // 영문·숫자가 섞이면 보지 않는다
        assert_eq!(s("aㅅㅁ"), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocab() -> Vocab {
        let mut v = Vocab::new();
        for k in ["SELECT", "FROM", "WHERE", "AND", "OR", "WHEN", "THEN", "END", "ORDER", "BY", "COUNT"] {
            v.add_keyword(k, true);
        }
        for k in ["DO", "GO", "ID"] {
            v.add_keyword(k, false); // 드문 키워드
        }
        v.add_name("customers", false);
        v.add_name("id", false);
        v.add_name("rk", false); // 완성 음절 '가'가 되는 이름
        v.add_name("고객", false);
        v.add_name("saveAsExcel", true);
        v.add_name("db", true);
        v.add_name("Result", true);
        v.add_name("result", true);
        v
    }

    #[test]
    fn fixes_known_words() {
        let v = vocab();
        assert_eq!(suggest("ㄴ딛ㅊㅅ", &v).as_deref(), Some("select"));
        assert_eq!(suggest("ㄴㄷㅣㄷㅊㅅ", &v).as_deref(), Some("select"), "자모만으로 적힌 것도");
        assert_eq!(suggest("ㄹ꺠ㅡ", &v).as_deref(), Some("FROM"), "Shift 로 친 키가 있으면 대문자");
        assert_eq!(suggest("ㄹ개ㅡ", &v).as_deref(), Some("from"));
        assert_eq!(suggest("ㅊㅁ넌ㅅㅐㅡㄷㄱㄴ", &v), None, "어휘에 없음(customers 철자 아님)");
        assert_eq!(suggest("체ㅕㅜㅅ", &v).as_deref(), None, "cpunt 오타는 어휘에 없음");
        assert_eq!(suggest("채ㅕㅜㅅ", &v).as_deref(), Some("count"));
        assert_eq!(suggest("ㅊㅕㄴㅅㅐㅡㄷㄱㄴ", &v).as_deref(), Some("customers"));
        assert_eq!(suggest("ㅑㅇ", &v).as_deref(), Some("id"), "이름이 키워드보다 먼저(철자 같음)");
        assert_eq!(suggest("ㄴㅁㅍㄷㅁㄴㄸㅌㅊ디", &v).as_deref(), Some("saveAsExcel"), "JS 이름은 저장된 철자");
        assert_eq!(suggest("유", &v).as_deref(), Some("db"), "강한 이름은 완성 음절이어도");
    }

    #[test]
    fn leaves_korean_alone() {
        let v = vocab();
        assert_eq!(suggest("안녕", &v), None, "dkssud 은 어휘에 없음");
        assert_eq!(suggest("고객", &v), None, "한글 이름 그 자체");
        assert_eq!(suggest("가", &v), None, "rk: 한 글자 음절 + 약한 이름");
        assert_eq!(suggest("애", &v), None, "do: 완성 음절 + 드문 키워드");
        assert_eq!(suggest("해", &v), None, "go");
        assert_eq!(suggest("뭉", &v).as_deref(), Some("and"), "and 는 강한 키워드");
        assert_eq!(suggest("ㅐㄱ", &v).as_deref(), Some("or"));
        assert_eq!(suggest("조두", &v).as_deref(), Some("when"));
        assert_eq!(suggest("ㅁ", &v), None, "한 키");
        assert_eq!(suggest("select", &v), None, "한글 없음");
        assert_eq!(suggest("ㅅ.ㅑㅇ", &v), None, "낱말 밖 글자");
        assert_eq!(suggest("1ㅁ", &v), None, "숫자로 시작");
    }

    #[test]
    fn ambiguous_case_needs_exact_keys() {
        let mut v = Vocab::new();
        v.add_name("Result", true);
        v.add_name("result", true);
        assert_eq!(suggest("ㄱㄷㄴㅕㅣㅅ", &v).as_deref(), Some("result"), "키와 철자가 같은 것");
        let mut v = Vocab::new();
        v.add_name("Result", true);
        v.add_name("RESULT", true);
        assert_eq!(suggest("ㄱㄷㄴㅕㅣㅅ", &v), None, "대소문자만 다른 후보 둘, 철자 같은 것 없음");
    }

    #[test]
    fn reverse_user_example_and_false_positives() {
        let en = EnglishWords::common();
        let v = vocab();
        let alone = Nearby::default();
        let near = Nearby { korean: true };
        assert_eq!(suggest_hangul("gksrmfdmf", alone, &en, &v).as_deref(), Some("한글을"));
        assert_eq!(suggest_hangul("dlqfur", near, &en, &v).as_deref(), Some("입력"), "앞에 한글이 있으면 짧아도");
        assert_eq!(suggest_hangul("dlqfur", alone, &en, &v).as_deref(), Some("입력"), "여섯 키·두 음절");
        assert_eq!(suggest_hangul("dmf", alone, &en, &v), None, "외톨이 한 음절");
        assert_eq!(suggest_hangul("dmf", near, &en, &v).as_deref(), Some("을"));
        // 영어
        for w in ["rock", "world", "hello", "star", "to", "so", "go", "do", "TODO", "Hello", "World", "rocks"] {
            assert_eq!(suggest_hangul(w, near, &en, &v), None, "{w}");
        }
        // 식별자·키워드·문서 낱말
        assert_eq!(suggest_hangul("customers", near, &en, &v), None);
        assert_eq!(suggest_hangul("rk", near, &en, &v), None, "어휘의 이름");
        assert_eq!(suggest_hangul("gksrmf1", near, &en, &v), None, "숫자");
        assert_eq!(suggest_hangul("tkdydwk", alone, &en, &v).as_deref(), Some("사용자"));
        assert_eq!(suggest_hangul("Tkd", near, &en, &v).as_deref(), Some("쌍"), "Shift 쌍자음");
    }

    #[test]
    fn ascii_words_at_end() {
        assert_eq!(ascii_word_ending_at("-- gksrmf"), Some(3));
        assert_eq!(ascii_word_ending_at("-- 한글gksrmf"), None, "한글에 붙은 영문");
        assert_eq!(ascii_word_ending_at("x_gks"), None, "식별자 조각");
        assert_eq!(ascii_word_ending_at("a1b"), None);
        assert_eq!(ascii_word_ending_at("-- "), None);
        assert_eq!(ascii_word_ending_at("'dlqfur"), Some(1));
    }

    #[test]
    fn words_and_boundaries() {
        assert_eq!(word_ending_at("SELECT ㄴ딛ㅊㅅ"), Some(7));
        assert_eq!(word_ending_at("x.ㅑㅇ"), Some(2));
        assert_eq!(word_ending_at("abc"), None, "한글 없음");
        assert_eq!(word_ending_at("ㅁ "), None, "끝이 공백");
        assert_eq!(word_ending_at(&"ㅁ".repeat(MAX_WORD_CHARS + 1)), None, "너무 김");
        assert_eq!(word_ending_at(&"ㅁ".repeat(MAX_WORD_CHARS)), Some(0));
        for c in [' ', '\n', '\t', '(', ')', ',', '.', ';', '=', '+', '*', '<'] {
            assert!(is_boundary(c), "{c:?}");
        }
        for c in ['a', '_', 'ㄱ', '가', '\'', '"', '`', '한'] {
            assert!(!is_boundary(c), "{c:?}");
        }
        assert!(!is_boundary('漢'), "한자는 낱말 글자도 경계도 아님");
        assert!(looks_korean("안녕"));
        assert!(!looks_korean("ㄴ딛ㅊㅅ"));
    }
}
