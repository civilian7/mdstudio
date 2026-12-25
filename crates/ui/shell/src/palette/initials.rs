//! 한글 초성 검색(`ㅂㄱ` → `붙여넣기`)과 영어 약어(`cp` → `Command Palette`).
//!
//! 한글 음절 분해는 유니코드 산식(가 = U+AC00, 음절 = 가 + (초성 × 21 + 중성) × 28 + 종성)이라 표 하나로 끝난다 — 크레이트를
//! 더하지 않는다(`lumi-hangul-fix`의 초성 표는 내부 전용이고 IME 조합용이다).

/// 초성 19자(유니코드 차례, 호환 자모).
const CHO: [char; 19] = ['ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ'];

/// 한글 음절의 초성(호환 자모). 음절이 아니면 `None`.
pub fn choseong(c: char) -> Option<char> {
    let n = c as u32;
    (0xAC00..=0xD7A3).contains(&n).then(|| CHO[((n - 0xAC00) / 588) as usize])
}

/// 호환 자모 자음(ㄱ~ㅎ, 겹받침 포함)인가.
fn is_consonant_jamo(c: char) -> bool {
    ('\u{3131}'..='\u{314E}').contains(&c)
}

/// 질의가 초성 검색인가: 공백을 뺀 모든 글자가 자음 자모이고 하나 이상.
pub fn is_initials_query(q: &str) -> bool {
    let mut any = false;
    for c in q.chars().filter(|c| !c.is_whitespace()) {
        if !is_consonant_jamo(c) {
            return false;
        }
        any = true;
    }
    any
}

/// 이름의 초성 열: (초성, 이름 안 글자 번호). 한글 음절과 자모만 넣는다(공백·영숫자·기호는 뺀다).
fn initials_of(title: &str) -> Vec<(char, usize)> {
    title
        .chars()
        .enumerate()
        .filter_map(|(i, c)| choseong(c).or_else(|| is_consonant_jamo(c).then_some(c)).map(|k| (k, i)))
        .collect()
}

/// 초성 점수(높을수록 좋음)와 강조할 이름 글자 번호. 앞부분 일치 > 이어진 부분 일치 > 띄엄띄엄(차례만 맞음).
pub fn match_initials(title: &str, q: &str) -> Option<(i64, Vec<usize>)> {
    let q: Vec<char> = q.chars().filter(|c| !c.is_whitespace()).collect();
    if q.is_empty() {
        return None;
    }
    let ini = initials_of(title);
    if ini.len() < q.len() {
        return None;
    }
    let keys: Vec<char> = ini.iter().map(|(k, _)| *k).collect();
    // 이어진 일치: 가장 앞 자리
    if let Some(start) = keys.windows(q.len()).position(|w| w == q.as_slice()) {
        let idx = ini[start..start + q.len()].iter().map(|(_, i)| *i).collect();
        // 앞부분이면 300, 그 밖 200(앞에 가까울수록 조금 더)
        let score = if start == 0 { 300 } else { 200 - start.min(50) as i64 };
        return Some((score, idx));
    }
    // 띄엄띄엄: 왼쪽부터 탐욕(빈칸이 적을수록 높음)
    let mut idx = Vec::with_capacity(q.len());
    let mut at = 0;
    for qc in &q {
        let found = keys[at..].iter().position(|k| k == qc)? + at;
        idx.push(found);
        at = found + 1;
    }
    let gaps = (idx.last().copied().unwrap_or(0) + 1 - idx.len()) as i64;
    let first = idx[0] as i64;
    let score = 100 - gaps.min(40) - first.min(40);
    Some((score, idx.into_iter().map(|k| ini[k].1).collect()))
}

/// 영어 약어 일치: 낱말 첫 글자들(`Command Palette` → `cp`)이 질의로 시작하면 (점수, 강조 글자 번호).
/// 질의는 ASCII 영숫자 2글자 이상만.
pub fn match_acronym(title: &str, q: &str) -> Option<(i64, Vec<usize>)> {
    if q.len() < 2 || !q.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let mut starts: Vec<(char, usize)> = Vec::new();
    let mut prev_word = false;
    for (i, c) in title.chars().enumerate() {
        let word = c.is_ascii_alphanumeric();
        if word && !prev_word {
            starts.push((c.to_ascii_lowercase(), i));
        }
        prev_word = word;
    }
    let q: Vec<char> = q.chars().map(|c| c.to_ascii_lowercase()).collect();
    if starts.len() < q.len() || starts.iter().zip(&q).any(|((a, _), b)| a != b) {
        return None;
    }
    // 낱말 수와 같으면(약어 전체) 조금 더
    let score = 150 + 10 * q.len() as i64 + if starts.len() == q.len() { 20 } else { 0 };
    Some((score, starts[..q.len()].iter().map(|(_, i)| *i).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choseong_of_syllables() {
        assert_eq!(choseong('붙'), Some('ㅂ'));
        assert_eq!(choseong('가'), Some('ㄱ'));
        assert_eq!(choseong('힣'), Some('ㅎ'));
        assert_eq!(choseong('a'), None);
        assert_eq!(choseong('ㄱ'), None, "자모는 음절이 아니다");
    }

    #[test]
    fn initials_query_detection() {
        assert!(is_initials_query("ㅂㄱ"));
        assert!(is_initials_query("ㅍ ㅇ"));
        assert!(!is_initials_query("ㅂ기"));
        assert!(!is_initials_query("ab"));
        assert!(!is_initials_query("  "));
    }

    #[test]
    fn initials_prefix_substring_and_scattered() {
        // 앞부분
        let (s1, idx) = match_initials("파일 열기", "ㅍㅇ").unwrap();
        assert_eq!(idx, vec![0, 1]);
        // 이어진 부분(가운데)
        let (s2, idx) = match_initials("새 파일", "ㅍㅇ").unwrap();
        assert_eq!(idx, vec![2, 3]);
        // 띄엄띄엄: 붙여넣기 = ㅂㅇㄴㄱ
        let (s3, idx) = match_initials("붙여넣기", "ㅂㄱ").unwrap();
        assert_eq!(idx, vec![0, 3]);
        assert!(s1 > s2 && s2 > s3, "{s1} {s2} {s3}");
        assert!(match_initials("붙여넣기", "ㄱㅂ").is_none(), "차례가 틀리면 아님");
        assert!(match_initials("Paste", "ㅂ").is_none());
    }

    #[test]
    fn acronym_matches_word_starts() {
        let (_, idx) = match_acronym("Command Palette...", "cp").unwrap();
        assert_eq!(idx, vec![0, 8]);
        assert!(match_acronym("Command Palette", "pc").is_none());
        assert!(match_acronym("Command Palette", "c").is_none(), "한 글자는 약어 아님");
        assert!(match_acronym("toggle-theme", "tt").is_some(), "기호도 낱말 경계");
    }
}
