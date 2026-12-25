//! 두벌식 조합: 친 키(영문 자판 상태로 친 한글, `gksrmf`) → 한글(`한글`).
//!
//! 키 → 호환 자모는 [`crate::keys`] 표를 거꾸로 쓰고(Shift 는 `Q W E R T O P`만 다른 자모, 그 밖 대문자는 소문자와 같다),
//! 자모 열을 IME 와 같은 규칙으로 음절로 묶는다: 초성 + 중성(겹모음 ㅘ ㅙ ㅚ ㅝ ㅞ ㅟ ㅢ) + 종성(겹받침 ㄳ ㄵ ㄶ ㄺ ㄻ ㄼ ㄽ ㄾ
//! ㄿ ㅀ ㅄ). 받침 뒤에 모음이 오면 그 자음은 다음 음절 초성으로 넘어간다(`dlqfur` → `입력`). ㄸ·ㅃ·ㅉ 은 받침이 될 수 없다.
//! 음절 코드는 유니코드 산식(가 + (초성 × 21 + 중성) × 28 + 종성).

/// 키 하나의 호환 자모(영문자가 아니면 `None`).
pub fn key_jamo(c: char) -> Option<char> {
    let shifted = match c {
        'Q' => Some('ㅃ'),
        'W' => Some('ㅉ'),
        'E' => Some('ㄸ'),
        'R' => Some('ㄲ'),
        'T' => Some('ㅆ'),
        'O' => Some('ㅒ'),
        'P' => Some('ㅖ'),
        _ => None,
    };
    if shifted.is_some() {
        return shifted;
    }
    let lower = c.to_ascii_lowercase();
    if !lower.is_ascii_lowercase() {
        return None;
    }
    (0x3131u32..=0x3163)
        .filter_map(char::from_u32)
        .find(|&j| crate::keys::jamo_keys(j).is_some_and(|k| k.len() == 1 && k.starts_with(lower)))
}

/// 초성 19자(유니코드 차례).
const CHO: [char; 19] = ['ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ'];
/// 중성 21자.
const JUNG: [char; 21] = [
    'ㅏ', 'ㅐ', 'ㅑ', 'ㅒ', 'ㅓ', 'ㅔ', 'ㅕ', 'ㅖ', 'ㅗ', 'ㅘ', 'ㅙ', 'ㅚ', 'ㅛ', 'ㅜ', 'ㅝ', 'ㅞ', 'ㅟ', 'ㅠ', 'ㅡ', 'ㅢ', 'ㅣ',
];
/// 종성 27자(0 = 없음 다음부터).
const JONG: [char; 27] = [
    'ㄱ', 'ㄲ', 'ㄳ', 'ㄴ', 'ㄵ', 'ㄶ', 'ㄷ', 'ㄹ', 'ㄺ', 'ㄻ', 'ㄼ', 'ㄽ', 'ㄾ', 'ㄿ', 'ㅀ', 'ㅁ', 'ㅂ', 'ㅄ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅊ',
    'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];

fn is_vowel(j: char) -> bool {
    JUNG.contains(&j)
}

fn compound_vowel(a: char, b: char) -> Option<char> {
    Some(match (a, b) {
        ('ㅗ', 'ㅏ') => 'ㅘ',
        ('ㅗ', 'ㅐ') => 'ㅙ',
        ('ㅗ', 'ㅣ') => 'ㅚ',
        ('ㅜ', 'ㅓ') => 'ㅝ',
        ('ㅜ', 'ㅔ') => 'ㅞ',
        ('ㅜ', 'ㅣ') => 'ㅟ',
        ('ㅡ', 'ㅣ') => 'ㅢ',
        _ => return None,
    })
}

fn compound_final(a: char, b: char) -> Option<char> {
    Some(match (a, b) {
        ('ㄱ', 'ㅅ') => 'ㄳ',
        ('ㄴ', 'ㅈ') => 'ㄵ',
        ('ㄴ', 'ㅎ') => 'ㄶ',
        ('ㄹ', 'ㄱ') => 'ㄺ',
        ('ㄹ', 'ㅁ') => 'ㄻ',
        ('ㄹ', 'ㅂ') => 'ㄼ',
        ('ㄹ', 'ㅅ') => 'ㄽ',
        ('ㄹ', 'ㅌ') => 'ㄾ',
        ('ㄹ', 'ㅍ') => 'ㄿ',
        ('ㄹ', 'ㅎ') => 'ㅀ',
        ('ㅂ', 'ㅅ') => 'ㅄ',
        _ => return None,
    })
}

fn syllable(cho: char, jung: char, jong: Option<char>) -> Option<char> {
    let c = CHO.iter().position(|&x| x == cho)? as u32;
    let v = JUNG.iter().position(|&x| x == jung)? as u32;
    let f = match jong {
        Some(j) => JONG.iter().position(|&x| x == j)? as u32 + 1,
        None => 0,
    };
    char::from_u32(0xAC00 + (c * 21 + v) * 28 + f)
}

/// 친 키를 두벌식으로 묶는다. **모든 키가 완성 음절에 들어가면** 그 한글, 낱자모가 남거나 영문자 밖 글자가 있으면 `None`.
///
/// ```
/// assert_eq!(lumi_hangul_fix::compose("gksrmfdmf").as_deref(), Some("한글을"));
/// assert_eq!(lumi_hangul_fix::compose("dlqfur").as_deref(), Some("입력"));
/// assert_eq!(lumi_hangul_fix::compose("hello"), None);
/// ```
pub fn compose(keys: &str) -> Option<String> {
    let jamo: Vec<char> = keys.chars().map(key_jamo).collect::<Option<_>>()?;
    let mut out = String::new();
    let mut i = 0;
    while i < jamo.len() {
        let cho = jamo[i];
        if is_vowel(cho) || !CHO.contains(&cho) {
            return None; // 초성 없는 모음, 또는 겹자음 낱자
        }
        let mut v = *jamo.get(i + 1).filter(|j| is_vowel(**j))?;
        i += 2;
        if let Some(c) = jamo.get(i).and_then(|&n| compound_vowel(v, n)) {
            v = c;
            i += 1;
        }
        // 받침: 뒤에 모음이 오지 않는 자음만
        let next_is_vowel = |k: usize| jamo.get(k).is_some_and(|j| is_vowel(*j));
        let mut jong = None;
        if let Some(&c1) = jamo.get(i)
            && !is_vowel(c1)
            && !next_is_vowel(i + 1)
            && JONG.contains(&c1)
        {
            jong = Some(c1);
            i += 1;
            if let Some(&c2) = jamo.get(i)
                && !next_is_vowel(i + 1)
                && let Some(cf) = compound_final(c1, c2)
            {
                jong = Some(cf);
                i += 1;
            }
        }
        out.push(syllable(cho, v, jong)?);
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_to_jamo() {
        for c in 'a'..='z' {
            let j = key_jamo(c).unwrap_or_else(|| panic!("{c}"));
            assert_eq!(crate::keys::jamo_keys(j), Some(c.to_string().as_str()), "{c} → {j}");
        }
        for (k, j) in [('Q', 'ㅃ'), ('W', 'ㅉ'), ('E', 'ㄸ'), ('R', 'ㄲ'), ('T', 'ㅆ'), ('O', 'ㅒ'), ('P', 'ㅖ'), ('A', 'ㅁ'), ('K', 'ㅏ')] {
            assert_eq!(key_jamo(k), Some(j), "{k}");
        }
        assert_eq!(key_jamo('1'), None);
        assert_eq!(key_jamo('_'), None);
    }

    #[test]
    fn composes_like_the_ime() {
        for (keys, want) in [
            ("gksrmfdmf", "한글을"),
            ("dlqfur", "입력"),
            ("dkssud", "안녕"),
            ("rhk", "과"),
            ("ekfr", "닭"),
            ("rkqt", "값"),
            ("dlfrdj", "읽어"),
            ("Qnpfr", "쀍"),
            ("dmlrus", "의견"),
            ("rkfk", "가라"),
            ("ekfrdl", "닭이"),
            ("TkdEkf", "쌍딸"),
            ("dO", "얘"),
            ("dP", "예"),
            ("tkdydwk", "사용자"),
            ("qhdks", "보안"),
            ("RkRk", "까까"),
        ] {
            assert_eq!(compose(keys).as_deref(), Some(want), "{keys}");
        }
    }

    #[test]
    fn leftovers_mean_no() {
        for keys in ["hello", "star", "id", "k", "ㄱ", "rt", "rkr1", "test_x", "", "gksrmf dl", "Ekfr"] {
            // Ekfr → 딹? ㄸ+ㅏ+ㄺ = 딹 — 이것은 완성 음절이다(아래 따로)
            if keys == "Ekfr" {
                assert_eq!(compose(keys).as_deref(), Some("딹"));
                continue;
            }
            assert_eq!(compose(keys), None, "{keys}");
        }
        assert_eq!(compose("rEk"), None, "ㄸ 은 받침이 되지 못해 ㄱ 이 낱자로 남는다");
        assert_eq!(compose("rock").as_deref(), Some("개차"), "영어 낱말도 묶일 수 있다 — 거르기는 suggest_hangul");
    }
}
