//! 한국어 조사 선택: 앞 낱말의 받침 유무로 "을/를", "이/가", "은/는", "과/와", "으로/로"를 고른다.
//!
//! Fluent 함수 `JOSA($낱말, "을/를")`로 노출된다(결과는 낱말 + 조사).
//! 받침을 판단할 수 없으면(기호만 있거나 빈 문자열) "을(를)" 식 병기로 대신한다.

/// 낱말 뒤에 붙일 조사를 골라 `낱말 + 조사`를 만든다. 쌍 형식은 `"받침있을때/없을때"`.
pub fn attach(word: &str, pair: &str) -> String {
    let Some((with, without)) = pair.split_once('/') else {
        return format!("{word}{pair}");
    };
    match final_consonant(word) {
        Some(Final::None) => format!("{word}{without}"),
        // "으로/로"만 ㄹ 받침을 받침 없음처럼 다룬다.
        Some(Final::Rieul) if with == "으로" => format!("{word}{without}"),
        Some(_) => format!("{word}{with}"),
        None => format!("{word}{with}({without})"),
    }
}

#[derive(PartialEq)]
enum Final {
    None,
    Rieul,
    Other,
}

/// 낱말 끝 글자의 받침을 읽는다. 뒤쪽의 괄호·공백·기호는 건너뛴다.
fn final_consonant(word: &str) -> Option<Final> {
    let c = word.chars().rev().find(|c| c.is_alphanumeric())?;
    let code = c as u32;
    if (0xAC00..=0xD7A3).contains(&code) {
        return Some(match (code - 0xAC00) % 28 {
            0 => Final::None,
            8 => Final::Rieul,
            _ => Final::Other,
        });
    }
    // 숫자는 읽는 소리 기준: 영·삼·육은 받침, 일·칠·팔은 ㄹ 받침
    match c {
        '0' | '3' | '6' => Some(Final::Other),
        '1' | '7' | '8' => Some(Final::Rieul),
        '2' | '4' | '5' | '9' => Some(Final::None),
        // 영문자: 엘, 엠, 엔만 받침이 있다(알파벳 읽기 기준)
        'L' | 'l' => Some(Final::Rieul),
        'M' | 'm' | 'N' | 'n' => Some(Final::Other),
        c if c.is_ascii_alphabetic() => Some(Final::None),
        _ => None,
    }
}
