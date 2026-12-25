//! 숫자 열 표시 서식. 표시만 바꾼다 — 값·정렬·거르기·편집·기본 복사·내보내기는 원본 값이다.
//!
//! - 기본은 **자동**([`AutoNumber`]): 천 단위 쉼표 + 열 전체가 같은 소수 자릿수(Int 0, Decimal 읽은 값 scale 최댓값,
//!   Float 필요한 자릿수 최댓값 ≤ 6). 설정 > 그리드 '숫자 자동 서식'으로 끈다.
//! - 열마다 사용자 마스크([`NumberMask`], 아래)를 주면 그것이 앞선다([`ColumnNumberFormat`]).
//!
//! 엔진은 새로 만들지 않고 `lumi_numfmt::delphi`(Delphi `FormatFloat`·`FormatCurr` Win64 와 같은 글)를 쓴다.
//! 이 모듈은 마스크를 한 번 훑어(검사·구역별 소수 자릿수·퍼센트) 미리 컴파일하고, 값 종류에 맞는 길을 고른다.
//!
//! | 값 | 길 | 반올림 |
//! |---|---|---|
//! | `Int` | `format_fixed`(정확, ±922조까지) — 넘으면 서식하지 않음 | 정수라 없음 |
//! | `Float` | `format`(= `FormatFloat`) | Delphi Win64 `FloatToDecimal`(0.5 는 0에서 먼 쪽, 이진 값 기준 — 2.675 → 2.67) |
//! | `Decimal` | 마스크 소수 자릿수 ≤ 4 이거나 값 소수 ≤ 4 면 `rust_decimal` 은행가 반올림 → `format_fixed`(= `FormatCurr`, 정확) | 은행가(2.5 → 2) |
//! | `Decimal` 그 밖(소수 5자리 넘게 보이는 마스크·지수·±922조 넘음) | 유효 15자리 이하면 `format`(f64), 아니면 **서식하지 않음**(자릿수를 잃은 글을 보이지 않는다) | f64 규칙 |
//!
//! SQLStudio 확장: 따옴표 밖 `%` 가 있으면 값 × 100(Excel·사용자 기대). Delphi `FormatFloat` 은 `%` 를 글자로만 찍는다.
//! 잘못된 마스크([`MaskError`]): 255자 초과, 닫히지 않은 따옴표, 구역 넷 이상(`;` 셋), 첫 구역에 자리 표시자(`0`·`#`) 없음.

use std::sync::Arc;

use lumi_data::Value;
use lumi_numfmt::delphi::{self, Separators};
use rust_decimal::prelude::ToPrimitive as _;
use rust_decimal::{Decimal, RoundingStrategy};

/// 마스크 최대 글자 수(Excel 서식 코드 한도와 같다).
pub const MAX_MASK_CHARS: usize = 255;

/// 고정 소수(`FormatCurr`) 길에 넣을 수 있는 최대 소수 자릿수.
const FIXED_DECIMALS: u32 = 4;

/// f64 로 옮겨도 자릿수를 잃지 않는다고 보는 유효 자릿수 상한.
const F64_SAFE_DIGITS: u64 = 1_000_000_000_000_000; // 10^15

/// 마스크 오류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaskError {
    /// 빈 마스크(부른 쪽이 "서식 없음"으로 다룬다).
    Empty,
    TooLong,
    UnclosedQuote,
    TooManySections,
    /// 첫 구역에 `0`·`#` 자리 표시자가 없다(값이 보이지 않는다).
    NoDigits,
}

impl MaskError {
    /// 메시지 키(앱 `grid.numfmt.error.*`).
    pub fn key(self) -> &'static str {
        match self {
            MaskError::Empty => "empty",
            MaskError::TooLong => "too_long",
            MaskError::UnclosedQuote => "quote",
            MaskError::TooManySections => "sections",
            MaskError::NoDigits => "no_digits",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Compiled {
    mask: String,
    percent: bool,
    /// 구역(양수·음수·0)마다 소수 자릿수. `None` = 구역 없음·빈 구역(첫 구역을 쓴다).
    decimals: [Option<u32>; 3],
    /// 지수 표기(`E+`·`E-`)가 있다 → 고정 소수 길을 쓰지 않는다.
    scientific: bool,
}

/// 미리 컴파일한 숫자 마스크. 복제가 싸다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberMask(Arc<Compiled>);

/// 마스크 훑기 결과.
struct Scan {
    percent: bool,
    decimals: [Option<u32>; 3],
    scientific: bool,
    sections: usize,
    first_has_digit: bool,
    unclosed: bool,
}

fn scan(mask: &str) -> Scan {
    let mut s = Scan { percent: false, decimals: [None; 3], scientific: false, sections: 1, first_has_digit: false, unclosed: false };
    let mut quote: Option<char> = None;
    let mut sec = 0usize;
    // 지금 구역: 글자가 있었나, 소수점 뒤인가, 소수 자리 수
    let (mut any, mut after_point, mut dec) = (false, false, 0u32);
    let mut chars = mask.chars().peekable();
    let close = |sec: usize, any: bool, dec: u32, s: &mut Scan| {
        if let Some(slot) = s.decimals.get_mut(sec) {
            *slot = any.then_some(dec);
        }
    };
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => {
                quote = Some(c);
                any = true;
            }
            ';' => {
                close(sec, any, dec, &mut s);
                sec += 1;
                s.sections += 1;
                (any, after_point, dec) = (false, false, 0);
            }
            '0' | '#' => {
                any = true;
                if sec == 0 {
                    s.first_has_digit = true;
                }
                if after_point {
                    dec += 1;
                }
            }
            '.' => {
                any = true;
                after_point = true;
            }
            'E' | 'e' if matches!(chars.peek(), Some('+' | '-')) => {
                any = true;
                s.scientific = true;
                after_point = false; // 지수 자리는 소수가 아니다
            }
            '%' => {
                any = true;
                s.percent = true;
            }
            _ => any = true,
        }
    }
    close(sec, any, dec, &mut s);
    s.unclosed = quote.is_some();
    s
}

impl NumberMask {
    /// 마스크를 검사하고 컴파일한다. 앞뒤 공백만인 마스크는 [`MaskError::Empty`].
    pub fn parse(mask: &str) -> Result<Self, MaskError> {
        if mask.trim().is_empty() {
            return Err(MaskError::Empty);
        }
        if mask.chars().count() > MAX_MASK_CHARS {
            return Err(MaskError::TooLong);
        }
        let s = scan(mask);
        if s.unclosed {
            return Err(MaskError::UnclosedQuote);
        }
        if s.sections > 3 {
            return Err(MaskError::TooManySections);
        }
        if !s.first_has_digit {
            return Err(MaskError::NoDigits);
        }
        Ok(Self::build(mask, &s))
    }

    /// 검사 없이 컴파일한다(앱 코드가 정한 열 마스크 `GridColumn::display_format` — 예전처럼 그대로 쓴다).
    pub fn lenient(mask: &str) -> Self {
        Self::build(mask, &scan(mask))
    }

    fn build(mask: &str, s: &Scan) -> Self {
        NumberMask(Arc::new(Compiled { mask: mask.to_string(), percent: s.percent, decimals: s.decimals, scientific: s.scientific }))
    }

    pub fn mask(&self) -> &str {
        &self.0.mask
    }

    /// 따옴표 밖 `%`(값 × 100).
    pub fn is_percent(&self) -> bool {
        self.0.percent
    }

    /// 숫자 값을 서식한다. 숫자가 아니거나 자릿수를 잃지 않고는 서식할 수 없으면 `None`(부른 쪽이 원래 글을 쓴다).
    pub fn format(&self, value: &Value) -> Option<String> {
        let c = &*self.0;
        let sep = Separators::default();
        let scale: i64 = if c.percent { 100 } else { 1 };
        match value {
            Value::Int(i) => {
                let units = (*i as i128) * scale as i128 * 10_000;
                let units = i64::try_from(units).ok()?;
                Some(delphi::format_fixed(&c.mask, units, &sep))
            }
            Value::Float(f) => Some(delphi::format(&c.mask, *f * scale as f64, &sep)),
            Value::Decimal(d) => {
                let d = d.checked_mul(Decimal::from(scale))?;
                if let Some(units) = self.fixed_units(d) {
                    return Some(delphi::format_fixed(&c.mask, units, &sep));
                }
                if d.mantissa().unsigned_abs() < F64_SAFE_DIGITS as u128 {
                    return Some(delphi::format(&c.mask, d.to_f64()?, &sep));
                }
                None
            }
            _ => None,
        }
    }

    /// Decimal → 고정 소수 단위(값 × 10⁴). 은행가 반올림을 한 번만 한다. 안 되면 `None`.
    fn fixed_units(&self, d: Decimal) -> Option<i64> {
        let c = &*self.0;
        if c.scientific {
            return None;
        }
        let r = if d.scale() <= FIXED_DECIMALS {
            d
        } else {
            // 값을 고르는 구역(Delphi: 원래 값의 부호)의 소수 자릿수, 빈 구역이면 첫 구역
            let idx = if d.is_sign_negative() && !d.is_zero() {
                1
            } else if d.is_zero() {
                2
            } else {
                0
            };
            let dec = c.decimals.get(idx).copied().flatten().or(c.decimals[0])?;
            if dec > FIXED_DECIMALS {
                return None;
            }
            d.round_dp_with_strategy(dec, RoundingStrategy::MidpointNearestEven)
        };
        r.checked_mul(Decimal::from(10_000))?.to_i64()
    }
}

/// 자동 서식 실수 소수 자릿수 상한.
pub const AUTO_FLOAT_DECIMALS: u32 = 6;
/// 자동 서식이 보는 Decimal 소수 자릿수 상한(rust_decimal 최대 scale).
const MAX_SCALE: u32 = 28;

/// 숫자 자동 서식(기본): 천 단위 구분은 늘, 소수 자릿수는 열 전체가 같게(Int 0, Decimal 읽은 값 scale 최댓값,
/// Float 값에 필요한 자릿수 최댓값 — 상한 [`AUTO_FLOAT_DECIMALS`], 부동소수점 잡음은 무시).
///
/// Int·Decimal 은 **글자 길**(값의 10진 글에 쉼표를 넣고 0 을 채운다)이라 28자리 Decimal 도 자릿수를 잃지 않는다.
/// Decimal 값의 scale 이 열 자릿수보다 크면(편집한 값) 은행가 반올림. Float 는 `FormatFloat`(Win64) 반올림.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AutoNumber {
    pub decimals: u32,
}

impl AutoNumber {
    pub fn format(&self, value: &Value) -> Option<String> {
        let n = self.decimals as usize;
        match value {
            Value::Int(i) => {
                let mut s = group_digits(&i.to_string());
                if n > 0 {
                    s.push('.');
                    s.extend(std::iter::repeat_n('0', n));
                }
                Some(s)
            }
            Value::Decimal(d) => {
                let d = if d.scale() > self.decimals { d.round_dp_with_strategy(self.decimals, RoundingStrategy::MidpointNearestEven) } else { *d };
                let text = d.to_string();
                let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
                let mut s = group_digits(int);
                if n > 0 {
                    s.push('.');
                    s.push_str(frac);
                    s.extend(std::iter::repeat_n('0', n.saturating_sub(frac.len())));
                }
                Some(s)
            }
            Value::Float(f) if f.is_finite() => {
                let mask = if n == 0 { "#,##0".to_string() } else { format!("#,##0.{}", "0".repeat(n)) };
                Some(delphi::format(&mask, *f, &Separators::default()))
            }
            _ => None,
        }
    }
}

/// 정수 부분 글(`-1234567`)에 천 단위 쉼표를 넣는다(`-1,234,567`).
fn group_digits(int: &str) -> String {
    let (sign, digits) = int.strip_prefix('-').map_or(("", int), |d| ("-", d));
    let mut out = String::with_capacity(int.len() + digits.len() / 3);
    out.push_str(sign);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// 실수에 필요한 소수 자릿수(0..=`cap`): 그 자릿수로 반올림해도 값과 거의 같은(상대 1e-12) 가장 작은 자릿수.
/// `0.1 + 0.2`(0.30000000000000004) → 1, `1/3` → `cap`.
pub fn float_decimals(f: f64, cap: u32) -> u32 {
    if !f.is_finite() || f.fract() == 0.0 {
        return 0;
    }
    let tol = f.abs().max(1.0) * 1e-12;
    for d in 0..cap {
        let p = 10f64.powi(d as i32);
        if ((f * p).round() / p - f).abs() <= tol {
            return d;
        }
    }
    cap
}

/// 값 하나가 자동 서식에 요구하는 소수 자릿수(숫자가 아니면 `None`).
pub fn value_decimals(v: &Value) -> Option<u32> {
    match v {
        Value::Int(_) => Some(0),
        Value::Decimal(d) => Some(d.scale().min(MAX_SCALE)),
        Value::Float(f) => Some(float_decimals(*f, AUTO_FLOAT_DECIMALS)),
        _ => None,
    }
}

/// 열 값들의 자동 소수 자릿수(최댓값). 숫자 값이 하나도 없으면 `None`. 상한에 닿으면 더 보지 않는다.
pub fn auto_decimals(values: impl IntoIterator<Item = Value>) -> Option<u32> {
    let mut best: Option<u32> = None;
    for v in values {
        let Some(d) = value_decimals(&v) else { continue };
        let b = best.get_or_insert(0);
        *b = (*b).max(d);
        if *b >= MAX_SCALE || (matches!(v, Value::Float(_)) && *b >= AUTO_FLOAT_DECIMALS) {
            break;
        }
    }
    best
}

/// 열에 쓰는 숫자 표시.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NumberDisplay {
    Mask(NumberMask),
    Auto(AutoNumber),
}

impl NumberDisplay {
    /// 숫자를 서식한다(숫자가 아니거나 서식할 수 없으면 `None` → 기본 표기).
    pub fn format(&self, value: &Value) -> Option<String> {
        match self {
            NumberDisplay::Mask(m) => m.format(value),
            NumberDisplay::Auto(a) => a.format(value),
        }
    }
}

/// 열의 사용자 숫자 서식("숫자 서식..." 대화상자).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ColumnNumberFormat {
    /// 자동(기본): 설정 > 그리드 '숫자 자동 서식'이 켜져 있으면 자동, 아니면 원본.
    #[default]
    Auto,
    /// 서식 없음(원본 그대로).
    Plain,
    Mask(NumberMask),
}

/// 자주 쓰는 마스크(대화상자 프리셋, 맨 위 "자동(기본)"·"서식 없음(원본)"은 대화상자가 따로 둔다). (키, 마스크)
pub const PRESETS: [(&str, &str); 6] = [
    ("integer", "#,##0"),
    ("decimal1", "#,##0.0"),
    ("decimal2", "#,##0.00"),
    ("optional", "#,##0.###"),
    ("percent", "0.00%"),
    ("accounting", "#,##0;(#,##0);-"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn f(mask: &str, v: Value) -> String {
        NumberMask::parse(mask).unwrap().format(&v).unwrap()
    }
    fn dec(s: &str) -> Value {
        Value::Decimal(Decimal::from_str(s).unwrap())
    }

    #[test]
    fn parse_errors() {
        assert_eq!(NumberMask::parse(""), Err(MaskError::Empty));
        assert_eq!(NumberMask::parse("   "), Err(MaskError::Empty));
        assert_eq!(NumberMask::parse("\"abc"), Err(MaskError::UnclosedQuote));
        assert_eq!(NumberMask::parse("0;0;0;0"), Err(MaskError::TooManySections));
        assert_eq!(NumberMask::parse("abc"), Err(MaskError::NoDigits));
        assert_eq!(NumberMask::parse("\"0\""), Err(MaskError::NoDigits));
        assert_eq!(NumberMask::parse(&"0".repeat(MAX_MASK_CHARS + 1)), Err(MaskError::TooLong));
        assert!(NumberMask::parse("#,##0;(#,##0);-").is_ok());
        assert!(NumberMask::parse("0.00E+00").is_ok());
        for (_, m) in PRESETS.iter().filter(|(_, m)| !m.is_empty()) {
            assert!(NumberMask::parse(m).is_ok(), "{m}");
        }
    }

    #[test]
    fn presets_and_signs() {
        assert_eq!(f("#,##0", Value::Int(1234567)), "1,234,567");
        assert_eq!(f("#,##0", Value::Int(-1234567)), "-1,234,567");
        assert_eq!(f("#,##0.00", Value::Int(5)), "5.00");
        assert_eq!(f("#,##0.0", Value::Float(1234.56)), "1,234.6");
        assert_eq!(f("#,##0.###", Value::Float(1.5)), "1.5");
        assert_eq!(f("#,##0.###", Value::Float(2.0)), "2");
        assert_eq!(f("0.00%", Value::Float(0.1234)), "12.34%");
        assert_eq!(f("0.00%", dec("0.5")), "50.00%");
        assert_eq!(f("0%", Value::Int(1)), "100%");
        assert_eq!(f("#,##0;(#,##0);-", Value::Int(-1500)), "(1,500)");
        assert_eq!(f("#,##0;(#,##0);-", Value::Int(0)), "-");
        assert_eq!(f("#,##0.00", Value::Float(-0.5)), "-0.50");
    }

    #[test]
    fn rounding_by_type() {
        // Float: FormatFloat(Win64) — 0.125 → 0.13(0 에서 먼 쪽), 2.675 → 2.67(이진 값 2.67499…)
        assert_eq!(f("0.00", Value::Float(0.125)), "0.13");
        assert_eq!(f("0.00", Value::Float(2.675)), "2.67");
        // Decimal: 은행가(FormatCurr) — 0.125 → 0.12, 0.135 → 0.14, 2.5 → 2
        assert_eq!(f("0.00", dec("0.125")), "0.12");
        assert_eq!(f("0.00", dec("0.135")), "0.14");
        assert_eq!(f("0", dec("2.5")), "2");
        assert_eq!(f("0", dec("3.5")), "4");
        // 소수 5자리 넘는 Decimal 도 한 번만 반올림(0.1250001 → 0.13, 이중 반올림이면 0.12)
        assert_eq!(f("0.00", dec("0.1250001")), "0.13");
        assert_eq!(f("0.00", dec("0.12500")), "0.12");
    }

    #[test]
    fn big_numbers_keep_digits() {
        // 고정 소수 길: 18자리 Decimal 정확
        assert_eq!(f("#,##0.00", dec("123456789012345.67")), "123,456,789,012,345.67");
        // ±922조 넘는 정수: 서식하지 않는다(자릿수를 잃은 글을 보이지 않음)
        assert_eq!(NumberMask::parse("#,##0").unwrap().format(&Value::Int(i64::MAX)), None);
        assert_eq!(NumberMask::parse("#,##0").unwrap().format(&dec("1234567890123456789012345678")), None);
        // 소수 6자리 마스크 + 유효 15자리 이하 → f64 길
        assert_eq!(f("0.000000", dec("1.2345678")), "1.234568");
        // 서식할 수 없는 값 종류
        assert_eq!(NumberMask::parse("0").unwrap().format(&Value::Text("1".into())), None);
        assert_eq!(NumberMask::parse("0").unwrap().format(&Value::Null), None);
    }

    #[test]
    fn auto_format() {
        let a = |n| AutoNumber { decimals: n };
        assert_eq!(a(0).format(&Value::Int(1234567)).unwrap(), "1,234,567");
        assert_eq!(a(0).format(&Value::Int(-1234)).unwrap(), "-1,234");
        assert_eq!(a(0).format(&Value::Int(999)).unwrap(), "999");
        assert_eq!(a(0).format(&Value::Int(i64::MIN)).unwrap(), "-9,223,372,036,854,775,808");
        assert_eq!(a(2).format(&Value::Int(5)).unwrap(), "5.00");
        // Decimal: 글자 길(28자리도 정확), scale 이 작으면 0 채움, 크면 은행가 반올림
        assert_eq!(a(2).format(&dec("12.5")).unwrap(), "12.50");
        assert_eq!(a(2).format(&dec("-1234.5")).unwrap(), "-1,234.50");
        assert_eq!(a(0).format(&dec("1234567890123456789012345678")).unwrap(), "1,234,567,890,123,456,789,012,345,678");
        assert_eq!(a(4).format(&dec("123456789012345678901234.5678")).unwrap(), "123,456,789,012,345,678,901,234.5678");
        assert_eq!(a(1).format(&dec("0.25")).unwrap(), "0.2");
        assert_eq!(a(1).format(&dec("-0.04")).unwrap(), "0.0");
        // Float: FormatFloat 반올림
        assert_eq!(a(1).format(&Value::Float(0.1 + 0.2)).unwrap(), "0.3");
        assert_eq!(a(2).format(&Value::Float(1234.5)).unwrap(), "1,234.50");
        assert_eq!(a(6).format(&Value::Float(1.0 / 3.0)).unwrap(), "0.333333");
        assert_eq!(a(0).format(&Value::Null), None);
        assert_eq!(a(0).format(&Value::Float(f64::NAN)), None);
    }

    #[test]
    fn auto_decimals_by_type() {
        assert_eq!(float_decimals(0.1 + 0.2, 6), 1);
        assert_eq!(float_decimals(2.0, 6), 0);
        assert_eq!(float_decimals(1.25, 6), 2);
        assert_eq!(float_decimals(1.0 / 3.0, 6), 6);
        assert_eq!(float_decimals(-0.125, 6), 3);
        // Decimal 은 값의 scale(DB 선언 자릿수: numeric(10,2) → 12.50) 중 최댓값
        assert_eq!(auto_decimals([dec("1.5"), dec("12.50"), Value::Null, dec("3")]), Some(2));
        assert_eq!(auto_decimals([Value::Int(1), Value::Int(-2)]), Some(0));
        assert_eq!(auto_decimals([Value::Float(0.1 + 0.2), Value::Float(2.0)]), Some(1));
        assert_eq!(auto_decimals([Value::Null, Value::Text("x".into())]), None);
        assert_eq!(auto_decimals([Value::Float(1.0 / 3.0), Value::Float(0.5)]), Some(6));
    }
}
