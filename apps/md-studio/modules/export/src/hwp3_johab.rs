//! HWP 3.0 글자(상용 조합형 hchar, u16) → 유니코드(13차, [`crate::hwp3_import`] 용).
//!
//! 명세: 원본이 쓰던 kordoc 4.21.31(MIT) `src/hwp3/johab.ts`(그 출처는 rhwp `src/parser/hwp3/johab.rs`, MIT) — 같은 규칙을 옮겼다.
//!
//! - 한글 음절: 초·중·종 5비트씩 → U+AC00 영역. 무효 종성(예약 인덱스)은 음절을 지어내지 않는다(rhwp #2924).
//! - 아래아 음절: 완성형에 없어 초성·아래아·종성 **자모열**로(한컴 변환본과 같다).
//! - 기호·한자(조합형 0xD9~0xDE·0xE0~0xF9 머리): kordoc 은 rhwp 가 만든 5,893쌍 표(`johab-symbols.ts`)를 찾는다. 여기는 표를 들이지 않고
//!   **표준 조합형 ↔ KS X 1001 좌표 식 + `encoding_rs` EUC-KR**로 같은 값을 낸다 — kordoc 표 5,893쌍 전부를 이 식과 대조해 같음을
//!   확인했다(13차, PORTING.md 13차 절: 식 5,825쌍 + 낱자모 68쌍, 0xA4 행은 한글 영역이라 표에 없고 채움 문자 0xA4D4 만 있다).
//! - 사적 graphic 영역(0x0080~0x7FFF): kordoc `decodeHwp3Extra` 의 실측 표 그대로 + 완성형 좌표 규칙(기호행 간격 96·한자행 간격 94).

/// 인덱스 → 자모 자리. -1 은 무효(KS X 1001 조합형 정의).
const CHO_MAP: [i8; 32] = [-1, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1, -1];
const JUNG_MAP: [i8; 32] = [-1, -1, -1, 0, 1, 2, 3, 4, -1, -1, 5, 6, 7, 8, 9, 10, -1, -1, 11, 12, 13, 14, 15, 16, -1, -1, 17, 18, 19, 20, -1, -1];
const JONG_MAP: [i8; 32] = [-1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, -1, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, -1, -1];

/// 옛한글 아래아 중성 인덱스(KSSM 조합형)
const JUNG_ARAEA: u16 = 30;
const ARAEA_JAMO: u32 = 0x119E;

/// 조합형 채움 문자를 낀 낱자모(초성만·중성만·종성만) — kordoc 표 중 KS 좌표 식으로 나오지 않는 68쌍(rhwp `johab_map.rs` 머리 부분).
const JAMO: [(u16, u32); 68] = [
    (0x8441, 0x3000), (0x8442, 0x3131), (0x8443, 0x3132), (0x8444, 0x3133), (0x8445, 0x3134), (0x8446, 0x3135), (0x8447, 0x3136), (0x8448, 0x3137),
    (0x8449, 0x3139), (0x844A, 0x313A), (0x844B, 0x313B), (0x844C, 0x313C), (0x844D, 0x313D), (0x844E, 0x313E), (0x844F, 0x313F), (0x8450, 0x3140),
    (0x8451, 0x3141), (0x8453, 0x3142), (0x8454, 0x3144), (0x8455, 0x3145), (0x8456, 0x3146), (0x8457, 0x3147), (0x8458, 0x3148), (0x8459, 0x314A),
    (0x845A, 0x314B), (0x845B, 0x314C), (0x845C, 0x314D), (0x845D, 0x314E), (0x8461, 0x314F), (0x8481, 0x3150), (0x84A1, 0x3151), (0x84C1, 0x3152),
    (0x84E1, 0x3153), (0x8541, 0x3154), (0x8561, 0x3155), (0x8581, 0x3156), (0x85A1, 0x3157), (0x85C1, 0x3158), (0x85E1, 0x3159), (0x8641, 0x315A),
    (0x8661, 0x315B), (0x8681, 0x315C), (0x86A1, 0x315D), (0x86C1, 0x315E), (0x86E1, 0x315F), (0x8741, 0x3160), (0x8761, 0x3161), (0x8781, 0x3162),
    (0x87A1, 0x3163), (0x8841, 0x3131), (0x8C41, 0x3132), (0x9041, 0x3134), (0x9441, 0x3137), (0x9841, 0x3138), (0x9C41, 0x3139), (0xA041, 0x3141),
    (0xA441, 0x3142), (0xA841, 0x3143), (0xAC41, 0x3145), (0xB041, 0x3146), (0xB441, 0x3147), (0xB841, 0x3148), (0xBC41, 0x3149), (0xC041, 0x314A),
    (0xC441, 0x314B), (0xC841, 0x314C), (0xCC41, 0x314D), (0xD041, 0x314E),
];

/// KS X 1001 좌표(EUC-KR 바이트 꼴 0xA1~0xFE) → 코드포인트. 미배정 자리는 None.
fn ksc_raw(row: u8, cell: u8) -> Option<u32> {
    if !(0xA1..=0xFE).contains(&row) || !(0xA1..=0xFE).contains(&cell) {
        return None;
    }
    let pair = [row, cell];
    let s = encoding_rs::EUC_KR.decode_without_bom_handling_and_without_replacement(&pair)?;
    let mut it = s.chars();
    let c = it.next()?;
    if it.next().is_some() || c == '\u{FFFD}' {
        return None;
    }
    Some(c as u32)
}

/// 표준 KS 매핑과 한컴 관행이 갈리는 자리(kordoc `hancomVariant`, 사적 graphic 영역의 좌표 규칙에만 쓴다).
fn hancom_variant(cp: u32) -> u32 {
    match cp {
        0x223C => 0xFF5E,
        0x2299 => 0x25C9,
        c => c,
    }
}

/// 조합형 기호·한자 영역(머리 0xD9~0xDE 기호, 0xE0~0xF9 한자) — 표준 조합형 → KS 좌표.
fn johab_symbol(ch: u16) -> Option<u32> {
    let lead = (ch >> 8) as u8;
    let trail = (ch & 0xFF) as u8;
    if lead < 0xD9 {
        return JAMO.binary_search_by_key(&ch, |p| p.0).ok().map(|i| JAMO[i].1);
    }
    let base = match lead {
        0xD9..=0xDE => 0xA1 + (lead - 0xD9) * 2,
        0xE0..=0xF9 => 0xCA + (lead - 0xE0) * 2,
        _ => return None,
    };
    let (row, cell) = match trail {
        0x31..=0x7E => (base, trail - 0x31 + 0xA1),
        0x91..=0xA0 => (base, trail - 0x91 + 0xA1 + 78),
        0xA1..=0xFE => (base + 1, trail),
        _ => return None,
    };
    // 0xA4 행(한글 낱자모)은 조합형에서 한글 영역으로 쓴다 — 채움 문자 하나만 기호 영역에 있다
    if row == 0xA4 && cell != 0xD4 {
        return None;
    }
    ksc_raw(row, cell)
}

/// 아래아 음절 → 자모열. 아래아가 아니면 None.
fn araea_syllable(ch: u16) -> Option<String> {
    if ch < 0x8000 || (ch >> 5) & 0x1F != JUNG_ARAEA {
        return None;
    }
    let cho_idx = ((ch >> 10) & 0x1F) as usize;
    let cho = CHO_MAP[cho_idx];
    let jong = JONG_MAP[(ch & 0x1F) as usize];
    if jong == -1 {
        return None;
    }
    let mut out = String::new();
    if cho == -1 {
        // 초성 인덱스 1 은 채움(초성 없음) — 아래아 자모 하나만
        if cho_idx != 1 {
            return None;
        }
    } else {
        out.push(char::from_u32(0x1100 + cho as u32)?);
    }
    out.push(char::from_u32(ARAEA_JAMO)?);
    if jong > 0 {
        out.push(char::from_u32(0x11A7 + jong as u32)?);
    }
    Some(out)
}

/// hchar → 코드포인트. 매핑이 없으면 None(부르는 쪽이 건너뛴다 — `?` 로 채우지 않는다).
pub(crate) fn decode(ch: u16) -> Option<u32> {
    if ch < 0x80 {
        return Some(u32::from(ch));
    }
    if ch >= 0x8000 {
        let cho = CHO_MAP[((ch >> 10) & 0x1F) as usize];
        let jung = JUNG_MAP[((ch >> 5) & 0x1F) as usize];
        let jong = JONG_MAP[(ch & 0x1F) as usize];
        if cho != -1 && jung != -1 && jong != -1 {
            return Some(0xAC00 + cho as u32 * 588 + jung as u32 * 28 + jong as u32);
        }
        return johab_symbol(ch);
    }
    decode_extra(ch)
}

/// hchar → 글(아래아 음절은 자모 2~3개).
pub(crate) fn decode_text(ch: u16) -> Option<String> {
    if let Some(s) = araea_syllable(ch) {
        return Some(s);
    }
    decode(ch).and_then(char::from_u32).map(String::from)
}

fn ksc_symbol(ch: u16) -> Option<u32> {
    let idx = ch.checked_sub(0x3401)?;
    let row = 0xA1 + idx / 96;
    if row > 0xAC {
        return None;
    }
    ksc_raw(row as u8, (0xA1 + idx % 96) as u8).map(hancom_variant)
}

fn ksc_hanja(ch: u16) -> Option<u32> {
    let idx = ch.checked_sub(0x4000)?;
    let row = 0xCA + idx / 94;
    if row > 0xFD {
        return None;
    }
    ksc_raw(row as u8, (0xA1 + idx % 94) as u8).map(hancom_variant)
}

/// 사적 graphic 영역(0x0080~0x7FFF) — kordoc `decodeHwp3Extra` 표 그대로(실측 값). 표가 먼저, 그다음 완성형 좌표 규칙(기호 → 한자).
fn decode_extra(ch: u16) -> Option<u32> {
    let c = u32::from(ch);
    if (0x00A0..=0x00FF).contains(&ch) {
        return Some(c);
    }
    if (0x3590..=0x3599).contains(&ch) {
        return Some(0x2160 + c - 0x3590);
    }
    if (0x36E7..=0x36F0).contains(&ch) {
        return Some(0x2460 + c - 0x36E7);
    }
    if (0x37C0..=0x37C5).contains(&ch) {
        return "한글과컴퓨터".chars().nth(usize::from(ch - 0x37C0)).map(|x| x as u32);
    }
    let hit = match ch {
        0x0081 => 0x201C,
        0x0082 => 0x201D,
        0x301C => 0x2501,
        0x3013 => 0x250C,
        0x3014 => 0x252C,
        0x3015 => 0x2510,
        0x3019 => 0x2514,
        0x301B => 0x2518,
        0x301D => 0x2502,
        0x303D => 0x25A0,
        0x3366 => 0x25A1,
        0x3404 => 0x2024,
        0x3441 => 0x25A0,
        0x3446 => 0x2192,
        0x35E1 => 0x2500,
        0x3479 => 0x25B7,
        0x347A => 0x25B6,
        0x2F67 => 0x25B8,
        0x2F00 => 0x25A1,
        0x2010 | 0x2013 | 0x2103 | 0x2113 | 0x2190 | 0x2192 | 0x2193 | 0x2219 | 0x22C5 | 0x203B => c,
        0x2024 => 0x30FB,
        0x2058 => 0x25B3,
        0x205A => 0x25CB,
        0x2F08 => 0x25AA,
        0x2F11 | 0x2F14 => 0x25E6,
        0x3157 => 0x2027,
        0x0480 => 0x02D0,
        0x1F2E => 0x306E,
        0x32B0 => 0xFF70,
        0x3067 => 0x2018,
        0x3068 => 0x2019,
        0x309B => 0xFF62,
        0x309D => 0xFF63,
        0x0083 => 0x2018,
        0x0084 => 0x2019,
        0x2022 => 0x2022,
        0x2F17 => 0x2022,
        0x2F06 => 0x25A0,
        0x2014 | 0x2223 | 0x21B3 => c,
        0x3062 => 0x201C,
        0x3063 => 0x201D,
        0x3066 => 0x2027,
        0x30BB => 0x300A,
        0x30BD => 0x300B,
        0x2BCE => 0xF012B,
        0x3048 | 0x37ED => 0x2550,
        0x2E01..=0x2E07 => 0x2460 + c - 0x2E01,
        0x2E00 => 0x24EA,
        0x2E0A..=0x2E12 => 0x2460 + c - 0x2E0A,
        0x2C21..=0x2C26 => 0x24D0 + c - 0x2C21,
        0x2C40..=0x2C42 => 0x3260 + c - 0x2C40,
        _ => return ksc_symbol(ch).or_else(|| ksc_hanja(ch)),
    };
    Some(hit)
}

/// 문서 요약 등 hchar(u16 LE) 열 → 글. 0 에서 끝난다.
pub(crate) fn decode_hchar_string(bytes: &[u8]) -> String {
    let mut out = String::new();
    for c in bytes.chunks_exact(2) {
        let ch = u16::from_le_bytes([c[0], c[1]]);
        if ch == 0 {
            break;
        }
        out.push_str(&decode_text(ch).unwrap_or_default());
    }
    out
}

/// 바이트 열(ASCII 1바이트, 0x80 이상은 2바이트 조합형 — 큰 쪽 먼저) → 글. NUL 에서 끝난다(그림 이름 등).
pub(crate) fn decode_hwp3_string(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0 {
            break;
        }
        if b < 0x80 {
            out.push(char::from(b));
            i += 1;
        } else if i + 1 < bytes.len() {
            out.push_str(&decode_text(u16::from_be_bytes([b, bytes[i + 1]])).unwrap_or_default());
            i += 2;
        } else {
            i += 1;
        }
    }
    out
}

/// 시험·짓기용: 현대 한글 음절·ASCII → hchar(모르는 글자는 None).
#[cfg(test)]
pub(crate) fn encode(c: char) -> Option<u16> {
    let u = c as u32;
    if u < 0x80 {
        return Some(u as u16);
    }
    if (0xAC00..=0xD7A3).contains(&u) {
        let s = u - 0xAC00;
        let (cho, jung, jong) = ((s / 588) as i8, ((s % 588) / 28) as i8, (s % 28) as i8);
        let ci = CHO_MAP.iter().position(|&v| v == cho)? as u16;
        let ji = JUNG_MAP.iter().position(|&v| v == jung)? as u16;
        let gi = JONG_MAP.iter().position(|&v| v == jong)? as u16;
        return Some(0x8000 | ci << 10 | ji << 5 | gi);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hangul_round_trips_and_invalid_jong_is_not_invented() {
        for c in ['가', '한', '글', '힣', '뷁', 'A', '1'] {
            assert_eq!(decode_text(encode(c).unwrap()).as_deref(), Some(c.to_string().as_str()), "{c}");
        }
        // 종성 인덱스 18 은 예약 — 음절을 지어내지 않는다(기호 표에도 없다)
        let bad = 0x8000 | (2 << 10) | (3 << 5) | 18;
        assert_eq!(decode(bad), None);
    }

    /// kordoc 표에서 뽑은 값(표 머리·한가운데·끝, kordoc `johab-symbols.ts`)과 같다.
    #[test]
    fn symbols_and_hanja_match_the_kordoc_table() {
        for (k, v) in [
            (0xD931, 0x3000),
            (0xD93D, 0x223C),
            (0xD97E, 0x221A),
            (0xD991, 0x223D),
            (0xD9B1, 0x222E),
            (0xDAD4, 0x3164),
            (0xF9A1, 0x723B),
            (0xF9FE, 0x8A70),
            (0x8441, 0x3000),
            (0x87A1, 0x3163),
            (0xD041, 0x314E),
        ] {
            assert_eq!(decode(k), Some(v), "{k:04X}");
        }
        // 0xA4 행 낱자모는 기호 영역이 아니다
        assert_eq!(decode(0xDAA1), None);
    }

    #[test]
    fn araea_and_private_graphics() {
        // ᄒᆞᆫ: 초성 ㅎ(인덱스 20) + 아래아 + 종성 ㄴ(인덱스 5)
        let hn = 0x8000 | (20 << 10) | (30 << 5) | 5;
        assert_eq!(decode_text(hn).unwrap(), "\u{1112}\u{119E}\u{11AB}");
        assert_eq!(decode(0x3590), Some(0x2160));
        assert_eq!(decode(0x37C0), Some('한' as u32));
        assert_eq!(decode(0x3446), Some(0x2192));
        // 한자 좌표 규칙(kordoc 주석의 실측: 0x4F5D → 債, 0x4222 → 權)
        assert_eq!(decode(0x4F5D), Some('債' as u32));
        assert_eq!(decode(0x4222), Some('權' as u32));
    }
}
