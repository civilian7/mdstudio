//! 두벌식(KS X 5002) 자판 역변환: 한글 → 친 키.
//!
//! 한글 자판 상태에서 영어 낱말을 치면 IME 가 키를 자모로 바꾸고 음절로 묶는다(`select` → `ㄴ딛ㅊㅅ`). 음절을 초·중·종성
//! 호환 자모로 나누고(`hangul` 크레이트) 자모마다 키를 붙이면 친 키 순서가 그대로 돌아온다. 겹모음(ㅘ = h k)·겹받침
//! (ㄳ = r t)은 두 키, 쌍자음·ㅒ·ㅖ는 Shift 키(대문자 `R`, `O` …)다.

use hangul::HangulExt as _;

/// 호환 자모(U+3131 ㄱ ~ U+3163 ㅣ) 차례대로 두벌식 키.
const JAMO_KEYS: [&str; 51] = [
    "r", "R", "rt", "s", "sw", "sg", "e", "E", "f", "fr", "fa", "fq", "ft", "fx", "fv", "fg", "a", "q", "Q", "qt", "t", "T", "d", "w", "W",
    "c", "z", "x", "v", "g", // ㄱ ~ ㅎ
    "k", "o", "i", "O", "j", "p", "u", "P", "h", "hk", "ho", "hl", "y", "n", "nj", "np", "nl", "b", "m", "ml", "l", // ㅏ ~ ㅣ
];

/// 호환 자모 하나의 키(호환 자모가 아니면 `None`).
pub fn jamo_keys(c: char) -> Option<&'static str> {
    let i = (c as u32).checked_sub(0x3131)? as usize;
    JAMO_KEYS.get(i).copied()
}

/// 한글 음절(가~힣).
pub fn is_syllable(c: char) -> bool {
    c.is_syllable()
}

/// 호환 자모(ㄱ~ㅣ).
pub fn is_jamo(c: char) -> bool {
    jamo_keys(c).is_some()
}

/// 한글(음절 또는 호환 자모).
pub fn is_hangul(c: char) -> bool {
    is_syllable(c) || is_jamo(c)
}

/// 글자 하나의 키를 `out`에 붙인다. 한글이 아니면 ASCII 영숫자·`_`·`$`만 그대로, 그 밖은 `false`.
fn push_keys(c: char, out: &mut String) -> bool {
    if let Ok((cho, jung, jong)) = c.to_jamo() {
        for j in [Some(cho), Some(jung), jong].into_iter().flatten() {
            match jamo_keys(j) {
                Some(k) => out.push_str(k),
                None => return false,
            }
        }
        true
    } else if let Some(k) = jamo_keys(c) {
        out.push_str(k);
        true
    } else if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
        out.push(c);
        true
    } else {
        false
    }
}

/// 낱말을 친 키로 되돌린다. 한글·ASCII 영숫자·`_`·`$` 밖의 글자가 있으면 `None`.
///
/// ```
/// assert_eq!(lumi_hangul_fix::to_keys("ㄴ딛ㅊㅅ").as_deref(), Some("select"));
/// assert_eq!(lumi_hangul_fix::to_keys("햣").as_deref(), Some("git"));
/// ```
pub fn to_keys(word: &str) -> Option<String> {
    let mut out = String::with_capacity(word.len());
    word.chars().all(|c| push_keys(c, &mut out)).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_jamo_has_keys() {
        // 표가 호환 자모 51자를 모두, 차례대로 덮는다(ㄱ … ㅎ 30, ㅏ … ㅣ 21)
        let jamo: Vec<char> = (0x3131..=0x3163).filter_map(char::from_u32).collect();
        assert_eq!(jamo.len(), 51);
        let expect = [
            ('ㄱ', "r"), ('ㄲ', "R"), ('ㄳ', "rt"), ('ㄴ', "s"), ('ㄵ', "sw"), ('ㄶ', "sg"), ('ㄷ', "e"), ('ㄸ', "E"), ('ㄹ', "f"),
            ('ㄺ', "fr"), ('ㄻ', "fa"), ('ㄼ', "fq"), ('ㄽ', "ft"), ('ㄾ', "fx"), ('ㄿ', "fv"), ('ㅀ', "fg"), ('ㅁ', "a"), ('ㅂ', "q"),
            ('ㅃ', "Q"), ('ㅄ', "qt"), ('ㅅ', "t"), ('ㅆ', "T"), ('ㅇ', "d"), ('ㅈ', "w"), ('ㅉ', "W"), ('ㅊ', "c"), ('ㅋ', "z"),
            ('ㅌ', "x"), ('ㅍ', "v"), ('ㅎ', "g"), ('ㅏ', "k"), ('ㅐ', "o"), ('ㅑ', "i"), ('ㅒ', "O"), ('ㅓ', "j"), ('ㅔ', "p"),
            ('ㅕ', "u"), ('ㅖ', "P"), ('ㅗ', "h"), ('ㅘ', "hk"), ('ㅙ', "ho"), ('ㅚ', "hl"), ('ㅛ', "y"), ('ㅜ', "n"), ('ㅝ', "nj"),
            ('ㅞ', "np"), ('ㅟ', "nl"), ('ㅠ', "b"), ('ㅡ', "m"), ('ㅢ', "ml"), ('ㅣ', "l"),
        ];
        for (c, k) in expect {
            assert_eq!(jamo_keys(c), Some(k), "{c}");
        }
        assert_eq!(jamo_keys('a'), None);
        assert_eq!(jamo_keys('ㆍ'), None, "아래아(U+318D)는 두벌식 밖");
    }

    #[test]
    fn letters_round_trip() {
        // 26자 소문자 키 모두: 자모 하나씩(음절이 되지 않게 자음·모음을 따로)
        let lower = [
            ('a', 'ㅁ'), ('b', 'ㅠ'), ('c', 'ㅊ'), ('d', 'ㅇ'), ('e', 'ㄷ'), ('f', 'ㄹ'), ('g', 'ㅎ'), ('h', 'ㅗ'), ('i', 'ㅑ'), ('j', 'ㅓ'),
            ('k', 'ㅏ'), ('l', 'ㅣ'), ('m', 'ㅡ'), ('n', 'ㅜ'), ('o', 'ㅐ'), ('p', 'ㅔ'), ('q', 'ㅂ'), ('r', 'ㄱ'), ('s', 'ㄴ'), ('t', 'ㅅ'),
            ('u', 'ㅕ'), ('v', 'ㅍ'), ('w', 'ㅈ'), ('x', 'ㅌ'), ('y', 'ㅛ'), ('z', 'ㅋ'),
        ];
        for (k, j) in lower {
            assert_eq!(to_keys(&j.to_string()), Some(k.to_string()));
        }
        // Shift 가 다른 자모를 내는 일곱 키
        for (k, j) in [("Q", 'ㅃ'), ("W", 'ㅉ'), ("E", 'ㄸ'), ("R", 'ㄲ'), ("T", 'ㅆ'), ("O", 'ㅒ'), ("P", 'ㅖ')] {
            assert_eq!(to_keys(&j.to_string()).as_deref(), Some(k));
        }
    }

    #[test]
    fn syllables_split_into_keys() {
        assert_eq!(to_keys("ㄴ딛ㅊㅅ").as_deref(), Some("select"), "select (실제 IME 출력)");
        assert_eq!(to_keys("ㄴㄷㅣㄷㅊㅅ").as_deref(), Some("select"), "자모만");
        assert_eq!(to_keys("햣").as_deref(), Some("git"));
        assert_eq!(to_keys("ㄹ꺠ㅡ").as_deref(), Some("fROm"), "Shift 로 친 FROM");
        assert_eq!(to_keys("과").as_deref(), Some("rhk"), "겹모음 ㅘ");
        assert_eq!(to_keys("닭").as_deref(), Some("ekfr"), "겹받침 ㄺ");
        assert_eq!(to_keys("값").as_deref(), Some("rkqt"), "겹받침 ㅄ");
        assert_eq!(to_keys("쀍").as_deref(), Some("Qnpfr"), "쌍자음 + 겹모음 + 겹받침");
        assert_eq!(to_keys("ㅐㄱㅇㄷㄱ_ㅑㅅ든").as_deref(), Some("order_items"), "밑줄은 그대로");
        assert_eq!(to_keys("ㅅ1").as_deref(), Some("t1"), "숫자는 그대로");
        assert_eq!(to_keys("안녕").as_deref(), Some("dkssud"));
        assert_eq!(to_keys("가 나"), None, "공백");
        assert_eq!(to_keys("a.b"), None, "점");
        assert_eq!(to_keys("漢"), None, "한자");
        assert_eq!(to_keys(""), Some(String::new()));
    }
}
