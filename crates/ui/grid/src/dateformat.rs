//! 날짜·날짜시간 열 표시 서식(2026-10-28). 표시만 바꾼다 — 값·정렬·거르기·편집·기본 복사·내보내기는 원본 값이다.
//!
//! 마스크는 **Java/.NET 꼴**(대소문자 구분): `yyyy-MM-dd HH:mm:ss`. `M` = 월, `m` = 분이라 Delphi `FormatDateTime`의
//! `m`/`n` 혼동이 없다. 마스크는 한 번 훑어 토큰 목록([`DateMask`])으로 만들고, 셀을 그릴 때는 그 목록으로 `chrono`
//! 값의 칸(연·월·일·시…)을 찍기만 한다(보이는 셀만 서식).
//!
//! | 토큰 | 뜻 | 예(2026-03-07 14:05:09.123) |
//! |---|---|---|
//! | `yyyy` / `yy` | 연 4자리 / 끝 2자리 | `2026` / `26` |
//! | `MM` / `M` | 월 2자리 / 그대로 | `03` / `3` |
//! | `MMM` / `MMMM` | 월 이름 짧게 / 길게(화면 언어) | `Mar`·`3월` / `March`·`3월` |
//! | `dd` / `d` | 일 | `07` / `7` |
//! | `HH` / `H` | 24시 | `14` / `14` |
//! | `hh` / `h` | 12시(0시 → 12) | `02` / `2` |
//! | `mm` / `m` | 분 | `05` / `5` |
//! | `ss` / `s` | 초 | `09` / `9` |
//! | `S` … `SSSSSS` | 초 아래 자리(1~6, 자름) | `SSS` → `123` |
//! | `tt` | 오전/오후(화면 언어) | `PM`·`오후` |
//! | `EEE` / `EEEE` | 요일 짧게 / 길게(화면 언어) | `Sat`·`토` / `Saturday`·`토요일` |
//! | `z` / `zz` / `zzz` | 표시 시간대 오프셋(`DateTimeTz`만, 그 밖은 빈 글) | `+9` / `+09` / `+09:00` |
//! | `'…'` | 따옴표 안 글 그대로(`''` = 작은따옴표) | `'T'` → `T` |
//!
//! 그 밖 ASCII 영숫자 연속은 잘못된 마스크([`DateMaskError::Unsupported`], 토큰 이름을 알려 준다). 구두점·공백·
//! 한글 같은 ASCII 밖 글자는 그대로 찍는다(`yyyy년 M월 d일`). 날짜(`Date`) 값에 시·분·초가 든 마스크는 0으로 찍는다.
//! `DateTimeTz`는 표시 시간대(설정 `[grid] time_zone`, 기본 KST, [`crate::timezone`])의 시각으로 찍고 `z` 토큰은 그 오프셋이다. 기원전(연 < 0) 값은 서식하지 않는다(기본 표기).

use std::fmt::Write as _;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use chrono::{Datelike as _, NaiveDateTime, Timelike as _};
use lumi_data::Value;

use crate::timezone::TimeZoneSetting;

/// 마스크 최대 글자 수(숫자 마스크와 같다).
pub const MAX_MASK_CHARS: usize = 255;

/// 월·요일·오전/오후 이름의 언어.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateNames {
    Ko,
    En,
}

static NAMES: AtomicU8 = AtomicU8::new(1);

impl DateNames {
    /// 로캘 이름(`ko`, `ko-KR`, `en` …) → 언어. 모르면 영어.
    pub fn from_locale(locale: &str) -> Self {
        if locale.to_ascii_lowercase().starts_with("ko") { DateNames::Ko } else { DateNames::En }
    }

    /// 지금 화면 언어(앱이 [`set_date_names`]로 넣는다, 기본 영어).
    pub fn current() -> Self {
        if NAMES.load(Ordering::Relaxed) == 0 { DateNames::Ko } else { DateNames::En }
    }
}

/// 화면 언어가 바뀌면 앱이 부른다(셀을 다시 그릴 때 새 이름으로 찍는다).
pub fn set_date_names(names: DateNames) {
    NAMES.store(if names == DateNames::Ko { 0 } else { 1 }, Ordering::Relaxed);
}

const MONTH_SHORT_EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTH_LONG_EN: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAY_SHORT_EN: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const DAY_LONG_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const DAY_SHORT_KO: [&str; 7] = ["월", "화", "수", "목", "금", "토", "일"];
const DAY_LONG_KO: [&str; 7] = ["월요일", "화요일", "수요일", "목요일", "금요일", "토요일", "일요일"];

/// 마스크 오류.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DateMaskError {
    /// 빈 마스크(부른 쪽이 "서식 없음"으로 다룬다).
    Empty,
    TooLong,
    UnclosedQuote,
    /// 모르는 토큰(예: `Q`, `yyy`, `HHH`).
    Unsupported(String),
    /// 날짜·시각 칸이 하나도 없다(값이 보이지 않는다).
    NoFields,
}

impl DateMaskError {
    /// 메시지 키(앱 `grid.datefmt.error.*`).
    pub fn key(&self) -> &'static str {
        match self {
            DateMaskError::Empty => "empty",
            DateMaskError::TooLong => "too_long",
            DateMaskError::UnclosedQuote => "quote",
            DateMaskError::Unsupported(_) => "unsupported",
            DateMaskError::NoFields => "no_fields",
        }
    }

    /// 모르는 토큰 글(오류 메시지 인자).
    pub fn token(&self) -> Option<&str> {
        match self {
            DateMaskError::Unsupported(t) => Some(t),
            _ => None,
        }
    }
}

/// 컴파일한 토큰.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Lit(String),
    Year4,
    Year2,
    Month(u8),
    MonthShort,
    MonthLong,
    Day(u8),
    Hour24(u8),
    Hour12(u8),
    Minute(u8),
    Second(u8),
    /// 초 아래 자리 수(1~6).
    Fraction(u8),
    AmPm,
    DayShort,
    DayLong,
    /// 시간대 `z`(1)·`zz`(2)·`zzz`(3).
    Zone(u8),
}

#[derive(Debug, PartialEq, Eq)]
struct Compiled {
    mask: String,
    tokens: Vec<Token>,
}

/// 미리 컴파일한 날짜 마스크. 복제가 싸다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateMask(Arc<Compiled>);

fn token_for(c: char, n: usize) -> Option<Token> {
    let n8 = n as u8;
    Some(match (c, n) {
        ('y', 4) => Token::Year4,
        ('y', 2) => Token::Year2,
        ('M', 1 | 2) => Token::Month(n8),
        ('M', 3) => Token::MonthShort,
        ('M', 4) => Token::MonthLong,
        ('d', 1 | 2) => Token::Day(n8),
        ('H', 1 | 2) => Token::Hour24(n8),
        ('h', 1 | 2) => Token::Hour12(n8),
        ('m', 1 | 2) => Token::Minute(n8),
        ('s', 1 | 2) => Token::Second(n8),
        ('S', 1..=6) => Token::Fraction(n8),
        ('t', 2) => Token::AmPm,
        ('E', 3) => Token::DayShort,
        ('E', 4) => Token::DayLong,
        ('z', 1..=3) => Token::Zone(n8),
        _ => return None,
    })
}

impl DateMask {
    /// 마스크를 검사하고 토큰 목록으로 만든다.
    pub fn parse(mask: &str) -> Result<Self, DateMaskError> {
        if mask.trim().is_empty() {
            return Err(DateMaskError::Empty);
        }
        if mask.chars().count() > MAX_MASK_CHARS {
            return Err(DateMaskError::TooLong);
        }
        let chars: Vec<char> = mask.chars().collect();
        let mut tokens: Vec<Token> = Vec::new();
        let mut lit = String::new();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            if c == '\'' {
                // `''` = 작은따옴표 하나(따옴표 밖)
                if chars.get(i + 1) == Some(&'\'') {
                    lit.push('\'');
                    i += 2;
                    continue;
                }
                i += 1;
                let mut closed = false;
                while i < chars.len() {
                    if chars[i] == '\'' {
                        if chars.get(i + 1) == Some(&'\'') {
                            lit.push('\'');
                            i += 2;
                            continue;
                        }
                        closed = true;
                        i += 1;
                        break;
                    }
                    lit.push(chars[i]);
                    i += 1;
                }
                if !closed {
                    return Err(DateMaskError::UnclosedQuote);
                }
                continue;
            }
            if c.is_ascii_alphanumeric() {
                // 같은 글자 연속 = 토큰 하나. 모르는 글자·개수는 그 연속 전체를 알려 준다.
                let mut j = i;
                while j < chars.len() && chars[j] == c {
                    j += 1;
                }
                let run: String = chars[i..j].iter().collect();
                let Some(token) = c.is_ascii_alphabetic().then(|| token_for(c, j - i)).flatten() else {
                    // 숫자·모르는 글자는 이어진 영숫자 전체를 보인다(예: `Q1`)
                    let mut k = j;
                    while k < chars.len() && chars[k].is_ascii_alphanumeric() {
                        k += 1;
                    }
                    let shown: String = if c.is_ascii_alphabetic() && token_for(c, 1).is_some() { run } else { chars[i..k].iter().collect() };
                    return Err(DateMaskError::Unsupported(shown));
                };
                if !lit.is_empty() {
                    tokens.push(Token::Lit(std::mem::take(&mut lit)));
                }
                tokens.push(token);
                i = j;
                continue;
            }
            lit.push(c);
            i += 1;
        }
        if !lit.is_empty() {
            tokens.push(Token::Lit(lit));
        }
        if tokens.iter().all(|t| matches!(t, Token::Lit(_))) {
            return Err(DateMaskError::NoFields);
        }
        Ok(DateMask(Arc::new(Compiled { mask: mask.to_string(), tokens })))
    }

    pub fn mask(&self) -> &str {
        &self.0.mask
    }

    /// 날짜·날짜시간 값을 지금 화면 언어·기본 표시 시간대(KST)로 서식한다. 날짜 값이 아니면 `None`.
    pub fn format(&self, value: &Value) -> Option<String> {
        self.format_in(value, TimeZoneSetting::default())
    }

    /// 지금 화면 언어 + 표시 시간대([`TimeZoneSetting`], `DateTimeTz`만 바꾼다).
    pub fn format_in(&self, value: &Value, zone: TimeZoneSetting) -> Option<String> {
        self.format_with_zone(value, DateNames::current(), zone)
    }

    /// 언어를 직접 준다(시험·미리 보기). 시간대는 기본(KST).
    pub fn format_with(&self, value: &Value, names: DateNames) -> Option<String> {
        self.format_with_zone(value, names, TimeZoneSetting::default())
    }

    /// 언어와 표시 시간대를 직접 준다. `DateTimeTz`는 그 시간대의 시각으로 찍고 `z`/`zz`/`zzz`는 그 시간대 오프셋이다.
    /// `DateTime`·`Date`(시간대 없음)는 바꾸지 않는다.
    pub fn format_with_zone(&self, value: &Value, names: DateNames, tz: TimeZoneSetting) -> Option<String> {
        let (dt, zone): (NaiveDateTime, Option<i32>) = match value {
            Value::Date(d) => (d.and_hms_opt(0, 0, 0)?, None),
            Value::DateTime(dt) => (*dt, None),
            Value::DateTimeTz(dt) => {
                let shown = tz.to_display(*dt);
                (shown.naive_local(), Some(shown.offset().local_minus_utc()))
            }
            _ => return None,
        };
        if dt.year() < 0 {
            return None;
        }
        let mut out = String::with_capacity(self.0.mask.len() + 8);
        for t in &self.0.tokens {
            write_token(&mut out, t, &dt, zone, names);
        }
        Some(out)
    }
}

fn num(out: &mut String, v: u32, width: u8) {
    let _ = if width >= 2 { write!(out, "{v:0w$}", w = width as usize) } else { write!(out, "{v}") };
}

fn write_token(out: &mut String, t: &Token, dt: &NaiveDateTime, zone: Option<i32>, names: DateNames) {
    let ko = names == DateNames::Ko;
    match t {
        Token::Lit(s) => out.push_str(s),
        Token::Year4 => num(out, dt.year() as u32, 4),
        Token::Year2 => num(out, dt.year() as u32 % 100, 2),
        Token::Month(w) => num(out, dt.month(), *w),
        Token::MonthShort | Token::MonthLong if ko => {
            let _ = write!(out, "{}월", dt.month());
        }
        Token::MonthShort => out.push_str(MONTH_SHORT_EN[dt.month0() as usize]),
        Token::MonthLong => out.push_str(MONTH_LONG_EN[dt.month0() as usize]),
        Token::Day(w) => num(out, dt.day(), *w),
        Token::Hour24(w) => num(out, dt.hour(), *w),
        Token::Hour12(w) => {
            let h = dt.hour() % 12;
            num(out, if h == 0 { 12 } else { h }, *w);
        }
        Token::Minute(w) => num(out, dt.minute(), *w),
        Token::Second(w) => num(out, dt.second(), *w),
        Token::Fraction(n) => {
            // 윤초 표기(나노초 ≥ 10⁹)는 자리에서 뗀다
            let nanos = dt.nanosecond() % 1_000_000_000;
            let v = nanos / 10u32.pow(9 - *n as u32);
            num(out, v, *n);
        }
        Token::AmPm => out.push_str(match (dt.hour() < 12, ko) {
            (true, true) => "오전",
            (false, true) => "오후",
            (true, false) => "AM",
            (false, false) => "PM",
        }),
        Token::DayShort => {
            let i = dt.weekday().num_days_from_monday() as usize;
            out.push_str(if ko { DAY_SHORT_KO[i] } else { DAY_SHORT_EN[i] });
        }
        Token::DayLong => {
            let i = dt.weekday().num_days_from_monday() as usize;
            out.push_str(if ko { DAY_LONG_KO[i] } else { DAY_LONG_EN[i] });
        }
        Token::Zone(n) => {
            let Some(secs) = zone else { return };
            let sign = if secs < 0 { '-' } else { '+' };
            let (h, m) = ((secs.unsigned_abs() / 3600), (secs.unsigned_abs() / 60) % 60);
            out.push(sign);
            match n {
                1 => num(out, h, 1),
                2 => num(out, h, 2),
                _ => {
                    num(out, h, 2);
                    out.push(':');
                    num(out, m, 2);
                }
            }
        }
    }
}

/// 열의 사용자 날짜 서식("날짜 서식..." 대화상자).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ColumnDateFormat {
    /// 자동(기본): 지금 기본 표기(`yyyy-MM-dd`, `yyyy-MM-dd HH:mm:ss[.f]`).
    #[default]
    Auto,
    /// 서식 없음(원본 그대로). 날짜 열의 원본 표기는 자동과 같다.
    Plain,
    Mask(DateMask),
}

/// 자주 쓰는 마스크(대화상자 프리셋, 맨 위 "자동(기본)"·"서식 없음(원본)"은 대화상자가 따로 둔다). (키, 마스크)
/// `ko_date`는 한국어 꼴이라 마스크에 한글이 들어 있다.
pub const DATE_PRESETS: [(&str, &str); 8] = [
    ("iso_date", "yyyy-MM-dd"),
    ("slash_date", "yyyy/MM/dd"),
    ("iso_datetime", "yyyy-MM-dd HH:mm:ss"),
    ("short_date", "yy-MM-dd"),
    ("us_date", "MM/dd/yyyy"),
    ("eu_date", "dd.MM.yyyy"),
    ("ko_date", "yyyy년 M월 d일"),
    ("time12", "yyyy-MM-dd tt h:mm"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, TimeZone as _, Utc};

    fn dt(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32, ms: u32) -> Value {
        Value::DateTime(NaiveDate::from_ymd_opt(y, mo, d).unwrap().and_hms_milli_opt(h, mi, s, ms).unwrap())
    }
    fn f(mask: &str, v: &Value) -> String {
        DateMask::parse(mask).unwrap().format_with(v, DateNames::En).unwrap()
    }
    fn fk(mask: &str, v: &Value) -> String {
        DateMask::parse(mask).unwrap().format_with(v, DateNames::Ko).unwrap()
    }

    #[test]
    fn each_token() {
        let v = dt(2026, 3, 7, 14, 5, 9, 123);
        assert_eq!(f("yyyy-MM-dd HH:mm:ss", &v), "2026-03-07 14:05:09");
        assert_eq!(f("yy/M/d H:m:s", &v), "26/3/7 14:5:9");
        assert_eq!(f("hh h tt", &v), "02 2 PM");
        assert_eq!(f("SSS", &v), "123");
        assert_eq!(f("S SS SSSSSS", &v), "1 12 123000");
        assert_eq!(f("MMM MMMM EEE EEEE", &v), "Mar March Sat Saturday");
        // 한 자리 칸
        assert_eq!(f("d.M.yyyy", &dt(2026, 12, 25, 0, 0, 0, 0)), "25.12.2026");
        // 연 4자리는 0 채움, 2자리는 끝 두 자리
        assert_eq!(f("yyyy yy", &dt(987, 1, 1, 0, 0, 0, 0)), "0987 87");
        assert_eq!(f("yy", &dt(2005, 1, 1, 0, 0, 0, 0)), "05");
    }

    #[test]
    fn names_follow_language() {
        let v = dt(2026, 1, 5, 9, 0, 0, 0); // 월요일
        assert_eq!(f("MMM/MMMM EEE/EEEE tt", &v), "Jan/January Mon/Monday AM");
        assert_eq!(fk("MMM/MMMM EEE/EEEE tt", &v), "1월/1월 월/월요일 오전");
        assert_eq!(fk("yyyy년 M월 d일 (EEE)", &v), "2026년 1월 5일 (월)");
        assert_eq!(fk("tt", &dt(2026, 1, 5, 12, 0, 0, 0)), "오후");
        // 지금 언어(전역)
        set_date_names(DateNames::Ko);
        assert_eq!(DateMask::parse("tt").unwrap().format(&v).unwrap(), "오전");
        set_date_names(DateNames::En);
        assert_eq!(DateMask::parse("tt").unwrap().format(&v).unwrap(), "AM");
        assert_eq!(DateNames::from_locale("ko-KR"), DateNames::Ko);
        assert_eq!(DateNames::from_locale("en"), DateNames::En);
    }

    #[test]
    fn twelve_hour_clock() {
        let h = |hour| f("h tt", &dt(2026, 1, 1, hour, 0, 0, 0));
        assert_eq!(h(0), "12 AM");
        assert_eq!(h(1), "1 AM");
        assert_eq!(h(11), "11 AM");
        assert_eq!(h(12), "12 PM");
        assert_eq!(h(13), "1 PM");
        assert_eq!(h(23), "11 PM");
    }

    #[test]
    fn minutes_and_months_differ_by_case() {
        let v = dt(2026, 4, 1, 10, 30, 0, 0);
        assert_eq!(f("MM", &v), "04");
        assert_eq!(f("mm", &v), "30");
        assert_eq!(f("M/m", &v), "4/30");
    }

    #[test]
    fn quotes_and_literals() {
        let v = dt(2026, 3, 7, 14, 5, 9, 0);
        assert_eq!(f("yyyy-MM-dd'T'HH:mm", &v), "2026-03-07T14:05");
        assert_eq!(f("'Year' yyyy", &v), "Year 2026");
        assert_eq!(f("''yy", &v), "'26");
        assert_eq!(f("'it''s' d", &v), "it's 7");
        assert_eq!(f("yyyy년 M월 d일", &v), "2026년 3월 7일");
        assert_eq!(f("[HH:mm]", &v), "[14:05]");
    }

    #[test]
    fn errors() {
        assert_eq!(DateMask::parse(""), Err(DateMaskError::Empty));
        assert_eq!(DateMask::parse("  "), Err(DateMaskError::Empty));
        assert_eq!(DateMask::parse("yyyy 'abc"), Err(DateMaskError::UnclosedQuote));
        assert_eq!(DateMask::parse("yyy"), Err(DateMaskError::Unsupported("yyy".into())));
        assert_eq!(DateMask::parse("HHH"), Err(DateMaskError::Unsupported("HHH".into())));
        assert_eq!(DateMask::parse("yyyy Q"), Err(DateMaskError::Unsupported("Q".into())));
        assert_eq!(DateMask::parse("yyyy Q1"), Err(DateMaskError::Unsupported("Q1".into())));
        assert_eq!(DateMask::parse("yyyy 12"), Err(DateMaskError::Unsupported("12".into())));
        assert_eq!(DateMask::parse("t"), Err(DateMaskError::Unsupported("t".into())));
        assert_eq!(DateMask::parse("SSSSSSS"), Err(DateMaskError::Unsupported("SSSSSSS".into())));
        assert_eq!(DateMask::parse("'only'"), Err(DateMaskError::NoFields));
        assert_eq!(DateMask::parse("--"), Err(DateMaskError::NoFields));
        assert_eq!(DateMask::parse(&"y".repeat(MAX_MASK_CHARS + 1)), Err(DateMaskError::TooLong));
        assert_eq!(DateMaskError::Unsupported("Q".into()).token(), Some("Q"));
        for (_, m) in DATE_PRESETS {
            assert!(DateMask::parse(m).is_ok(), "{m}");
        }
    }

    #[test]
    fn value_kinds() {
        let d = Value::Date(NaiveDate::from_ymd_opt(2024, 2, 29).unwrap()); // 윤일
        assert_eq!(f("yyyy-MM-dd", &d), "2024-02-29");
        // 날짜 값에 시·분·초가 든 마스크는 0
        assert_eq!(f("yyyy-MM-dd HH:mm:ss.SSS", &d), "2024-02-29 00:00:00.000");
        assert_eq!(f("EEEE", &d), "Thursday");
        // 시간대는 DateTimeTz 만 — 표시 시간대(기본 KST)로 바꿔 찍고 z 는 그 오프셋, 그 밖은 빈 글
        let tz = Value::DateTimeTz(Utc.with_ymd_and_hms(2026, 10, 28, 23, 59, 59).unwrap());
        assert_eq!(f("yyyy-MM-dd HH:mm z|zz|zzz", &tz), "2026-10-29 08:59 +9|+09|+09:00");
        let m = DateMask::parse("yyyy-MM-dd HH:mm zzz").unwrap();
        assert_eq!(m.format_with_zone(&tz, DateNames::En, TimeZoneSetting::Utc).unwrap(), "2026-10-28 23:59 +00:00");
        assert_eq!(m.format_with_zone(&tz, DateNames::En, TimeZoneSetting::Fixed(-210)).unwrap(), "2026-10-28 20:29 -03:30");
        // 시간대 없는 값은 어느 시간대여도 그대로
        assert_eq!(m.format_with_zone(&dt(2026, 1, 1, 9, 0, 0, 0), DateNames::En, TimeZoneSetting::Fixed(-210)).unwrap(), "2026-01-01 09:00 ");
        assert_eq!(f("HH:mm zzz", &dt(2026, 1, 1, 9, 0, 0, 0)), "09:00 ");
        // 날짜가 아닌 값·기원전은 서식하지 않는다
        let m = DateMask::parse("yyyy").unwrap();
        assert_eq!(m.format_with(&Value::Int(1), DateNames::En), None);
        assert_eq!(m.format_with(&Value::Null, DateNames::En), None);
        assert_eq!(m.format_with(&Value::Text("2026-01-01".into()), DateNames::En), None);
        let bc = Value::Date(NaiveDate::from_ymd_opt(-44, 3, 15).unwrap());
        assert_eq!(m.format_with(&bc, DateNames::En), None);
        // 마이크로초까지
        let us = Value::DateTime(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap().and_hms_micro_opt(0, 0, 0, 123_456).unwrap());
        assert_eq!(f("SSSSSS|SSSS", &us), "123456|1234");
        assert_eq!(DateMask::parse("yyyy-MM").unwrap().mask(), "yyyy-MM");
    }

    #[test]
    fn many_cells_cost() {
        // 50만 셀 서식(보이는 셀만 서식하므로 실제는 화면 셀 수백 개) — 시간은 docs/24 에 기록, 여기서는 상한만
        let m = DateMask::parse("yyyy-MM-dd HH:mm:ss").unwrap();
        let v = dt(2026, 3, 7, 14, 5, 9, 123);
        let start = std::time::Instant::now();
        let mut n = 0usize;
        for _ in 0..500_000 {
            n += m.format_with(&v, DateNames::En).map_or(0, |s| s.len());
        }
        let took = start.elapsed();
        eprintln!("날짜 서식 50만 회: {took:?}");
        assert_eq!(n, 500_000 * 19);
        assert!(took.as_secs() < 30);
    }
}
