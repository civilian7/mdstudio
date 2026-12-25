//! Delphi 마스크 문법의 숫자 서식: [`format`](실수), [`format_fixed`](소수 4자리 고정 소수), [`general`](일반 표기).
//! 결과는 Delphi RTL(Win64)의 `FormatFloat`, `FormatCurr`, `FloatToStr` 과 같다.
//!
//! 기존 Delphi 시스템(Win64)과 **같은 문자열**을 내는 것이 목적이다. 저장된 DisplayFormat 과 리포트 서식,
//! 그리고 Delphi 엔진과 Rust 엔진의 리포트 결과 비교(docs/06)가 이 결과에 기댄다.
//!
//! 동작은 Delphi 13 의 `System.SysUtils`(`FloatToTextFmt`, `FloatToDecimal`, `FloatToText`)와
//! `System.Power10`을 읽고 명세로 삼아 다시 작성했다(코드를 옮기지 않았다). 검증은 Delphi 13 Win64 로
//! 실행한 정답표(`demos/011-numfmt-delphi/expected/delphi-win64.tsv`)로 한다.
//!
//! Excel 서식 코드와 다른 점 (Delphi 쪽 규칙):
//! - 자리 표시자는 `0`, `#` 뿐이다. `?`, `%` 와 나머지 문자는 글자 그대로 찍는다(`%` 는 ×100 이 아니다).
//! - `,` 가 구역 어디에 있든 천 단위 구분을 켠다(끝의 `,` 도 ÷1000 이 아니다).
//! - 소수점은 그 자리에 숫자가 찍힐 때만 나온다(`#,##0.##` 에 1 → `1`).
//! - 구역은 원래 값의 부호로 고른다(0 구역은 정확히 0 일 때만). 빈 구역은 첫 구역을 쓴다.
//! - 빈 마스크는 `FloatToStr`(유효 15자리 General)이다.
//! - 자릿수는 Win64 `FloatToDecimal` 을 따른다: 값 × 10^(18-지수)를 double-double 곱셈과 은행가 반올림으로
//!   18자리 정수로 만든 뒤, 정밀도 17자리 안에서 '5 이상 올림'으로 자른다. 그래서 2.675 는 `0.00` 에서
//!   2.67(이진 값 2.67499…), 0.125 는 0.13 이다.
//! - Win64 RTL 의 결함도 그대로 낸다: `FormatFloat('0.00E+00', 0)` = `0.00E-01`.

use crate::delphi_pow10::{ONE_E256, ONE_EM256, ONE_EM256_OFFSET, POW10_TAB0_N, POW10_TAB0_P, POW10_TAB1_N, POW10_TAB1_P};

/// 소수점과 천 단위 구분자.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Separators {
    pub decimal: char,
    pub thousands: char,
}

impl Default for Separators {
    /// 한국어(ko-KR)와 Invariant 가 같다: `.` 와 `,`.
    fn default() -> Self {
        Separators { decimal: '.', thousands: ',' }
    }
}

/// 실수를 마스크로 서식화한다. Delphi `FormatFloat`(Win64)과 같은 문자열이다.
/// 필드 종류로는 TFloatField, TIntegerField 의 DisplayFormat 에 해당한다.
pub fn format(mask: &str, value: f64, sep: &Separators) -> String {
    format_with(mask, Num::Float(value), sep)
}

/// 소수 4자리 고정 소수(`units_e4` = 값 × 10⁴)를 마스크로 서식화한다. 반올림은 은행가 방식이다.
/// Delphi `FormatCurr` 와 같은 문자열이고, 필드 종류로는 TBCDField 의 DisplayFormat 에 해당한다.
pub fn format_fixed(mask: &str, units_e4: i64, sep: &Separators) -> String {
    format_with(mask, Num::Curr(units_e4), sep)
}

/// 유효 15자리 일반 표기(`0.3`, `1E15`, `1.5E-5`). Delphi `FloatToStr` 과 같은 문자열이다.
pub fn general(value: f64, sep: &Separators) -> String {
    let mut out = String::new();
    float_to_text_general(&mut out, Num::Float(value), 15, sep);
    out
}

#[derive(Clone, Copy)]
enum Num {
    Float(f64),
    Curr(i64),
}

impl Num {
    fn sign(self) -> std::cmp::Ordering {
        match self {
            Num::Float(v) => v.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal),
            Num::Curr(c) => c.cmp(&0),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// FloatToDecimal

/// Delphi `TFloatRec`: 값 = 0.d₀d₁d₂… × 10^exponent.
struct FloatRec {
    negative: bool,
    exponent: i32,
    /// ASCII 숫자. Delphi 의 #0 종료 대신 길이로 끝을 안다.
    digits: [u8; 21],
    len: usize,
    special: Special,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Special {
    None,
    Inf,
    Nan,
}

impl FloatRec {
    fn zero() -> FloatRec {
        FloatRec { negative: false, exponent: 0, digits: [0; 21], len: 0, special: Special::None }
    }
    fn digit(&self, i: usize) -> Option<u8> {
        if i < self.len { self.digits.get(i).copied() } else { None }
    }
}

fn float_to_decimal(v: Num, precision: i32, decimals: i32) -> FloatRec {
    match v {
        Num::Float(x) => ext_to_decimal(x, precision, decimals),
        Num::Curr(c) => curr_to_decimal(c, decimals),
    }
}

/// `MulDD`: a 를 상위 26비트와 나머지로 나눠 (hi, lo) 쌍과 곱한다. 연산 순서가 결과를 정하므로 바꾸지 않는다.
fn mul_dd(a: f64, (b_hi, b_lo): (u64, u64)) -> f64 {
    const HIGH25BITSMASK: u64 = 0xFFFF_FFFF_F800_0000;
    let a_hi = f64::from_bits(a.to_bits() & HIGH25BITSMASK);
    let a_lo = a - a_hi;
    let (bh, bl) = (f64::from_bits(b_hi), f64::from_bits(b_lo));
    if b_lo == 0 {
        a_hi * bh + a_lo * bh
    } else {
        let mut r = a_lo * bl;
        r += a_hi * bl;
        r += a_lo * bh;
        r + a_hi * bh
    }
}

/// `Power10(val, power)` (Win64): val × 10^power 를 상수표로 계산한다.
fn power10(val: f64, power: i32) -> f64 {
    let mut r = val;
    let tab = |t: &[(u64, u64)], i: usize| t.get(i).copied().unwrap_or((0, 0));
    if power > 0 {
        if power >= 632 {
            return f64::INFINITY;
        }
        let i = (power & 0x1F) as usize;
        if i != 0 {
            r = mul_dd(r, tab(&POW10_TAB0_P, i));
        }
        let p = power >> 5;
        if p != 0 {
            let i = (p & 7) as usize;
            if i != 0 {
                r = mul_dd(r, tab(&POW10_TAB1_P, i));
            }
            for _ in 0..(p >> 3) {
                r = mul_dd(r, ONE_E256);
            }
        }
    } else if power < 0 {
        let p = -power;
        if p >= 632 {
            return 0.0;
        }
        let i = (p & 0x1F) as usize;
        if i != 0 {
            r = mul_dd(r, tab(&POW10_TAB0_N, i));
        }
        let p = p >> 5;
        if p != 0 {
            let i = (p & 7) as usize;
            if i != 0 {
                r = mul_dd(r, tab(&POW10_TAB1_N, i));
            }
            for _ in 0..(p >> 3) {
                r = mul_dd(r, ONE_EM256) * f64::from_bits(ONE_EM256_OFFSET);
            }
        }
    }
    r
}

/// Delphi `Round` (반올림 방식 기본값 = 짝수 쪽)을 Int64 로.
fn round_i64(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// Win64 `FloatToDecimal` 의 double 경로 (`ExtToDecimal`).
fn ext_to_decimal(value: f64, precision: i32, decimals: i32) -> FloatRec {
    let mut rec = FloatRec::zero();
    let bits = value.to_bits();
    let mut exp = ((bits >> 52) & 0x7FF) as i32;
    rec.negative = bits >> 63 == 1;
    let mantissa = bits & 0x000F_FFFF_FFFF_FFFF;
    if exp == 0 && mantissa == 0 {
        rec.negative = false; // ±0
        return rec;
    }
    if exp == 0x7FF {
        if mantissa == 0 {
            rec.special = Special::Inf;
        } else {
            rec.special = Special::Nan;
            rec.negative = false;
        }
        return rec;
    }
    let value = value.abs();
    if exp == 0 {
        // 비정규수: 지수를 맞춘다
        let mut n = value.to_bits();
        while n & 0x0008_0000_0000_0000 == 0 {
            exp -= 1;
            n <<= 1;
        }
    }
    exp -= 0x3FF;
    // 10진 지수 추정: exp2 × log10(2) × 2^16 의 상위 16비트 + 1
    exp = ((exp * 19728) >> 16) + 1;
    rec.exponent = exp;

    let mut v = round_i64(power10(value, 18 - exp)) as f64;
    if v >= 1e18 {
        v /= 10.0;
        rec.exponent += 1;
    }
    // GetBcdBytes: 18자리(9바이트)만 남긴다
    let n = round_i64(v.abs()).rem_euclid(1_000_000_000_000_000_000);
    let mut k = n;
    for i in (0..18).rev() {
        if let Some(d) = rec.digits.get_mut(i) {
            *d = b'0' + (k % 10) as u8;
        }
        k /= 10;
    }
    rec.len = 18;

    if rec.exponent + decimals < 0 {
        rec.exponent = 0;
        rec.negative = false;
        rec.len = 0;
        return rec;
    }
    let mut j = (rec.exponent + decimals).min(precision);
    let cut_digit = if (0..18).contains(&j) { rec.digits.get(j as usize).copied().unwrap_or(b'0') } else { b'0' };
    if j >= 18 || cut_digit < b'5' {
        j = j.min(18);
        // 자르고 끝의 0을 지운다
        loop {
            rec.len = j as usize;
            j -= 1;
            if j < 0 {
                rec.negative = false;
                rec.len = 0;
                return rec;
            }
            if rec.digits.get(j as usize) != Some(&b'0') {
                return rec;
            }
        }
    } else {
        // 올림
        loop {
            rec.len = j as usize;
            j -= 1;
            if j < 0 {
                if let Some(d) = rec.digits.first_mut() {
                    *d = b'1';
                }
                rec.len = 1;
                rec.exponent += 1;
                return rec;
            }
            if let Some(d) = rec.digits.get_mut(j as usize) {
                *d += 1;
                if *d <= b'9' {
                    rec.len = j as usize + 1;
                    return rec;
                }
            }
        }
    }
}

/// `FloatToDecimal` 의 Currency 경로 (`CurrToDecimal`): 소수 4자리 고정, 은행가 반올림.
fn curr_to_decimal(value: i64, decimals: i32) -> FloatRec {
    let mut rec = FloatRec::zero();
    if value == 0 {
        return rec;
    }
    let negative = value < 0;
    let mut chars: Vec<u8> = value.unsigned_abs().to_string().into_bytes();
    let decimals = decimals.clamp(0, 4) as usize;
    if decimals < 4 {
        let cut = 4 - decimals;
        if chars.len() < cut {
            return rec;
        }
        let mut j = chars.len() - cut;
        let rounding = chars.get(j).copied().unwrap_or(b'0');
        if let Some(c) = chars.get_mut(j) {
            *c = b'0';
        }
        j += 1;
        let mut sticky = false;
        while let Some(c) = chars.get_mut(j) {
            if *c != b'0' {
                sticky = true;
                *c = b'0';
            }
            j += 1;
        }
        if rounding >= b'5' {
            // 앞 자리 (반올림 자리 바로 앞)
            let prev = chars.len() as isize - 1 - cut as isize;
            let odd = prev >= 0 && chars.get(prev as usize).is_some_and(|c| (c - b'0') % 2 == 1);
            if rounding > b'5' || sticky || odd {
                let mut k = prev;
                while k >= 0 && chars.get(k as usize) == Some(&b'9') {
                    if let Some(c) = chars.get_mut(k as usize) {
                        *c = b'0';
                    }
                    k -= 1;
                }
                if k < 0 {
                    chars.insert(0, b'1');
                } else if let Some(c) = chars.get_mut(k as usize) {
                    *c += 1;
                }
            }
        }
    }
    let exp = chars.len() as i32 - 4;
    let Some(last) = chars.iter().rposition(|&c| c != b'0') else { return rec };
    for (slot, c) in rec.digits.iter_mut().zip(chars.iter().take(last + 1)) {
        *slot = *c;
    }
    rec.len = (last + 1).min(rec.digits.len());
    rec.exponent = exp;
    rec.negative = negative;
    rec
}

// ---------------------------------------------------------------------------------------------
// FloatToText (General)

fn float_to_text_general(out: &mut String, v: Num, precision: i32, fs: &Separators) {
    let precision = match v {
        Num::Float(_) => precision.clamp(2, 17),
        Num::Curr(_) => 19,
    };
    let rec = float_to_decimal(v, precision, 9999);
    match rec.special {
        Special::Inf => {
            if rec.negative {
                out.push('-');
            }
            out.push_str("INF");
            return;
        }
        Special::Nan => {
            out.push_str("NAN");
            return;
        }
        Special::None => {}
    }
    if rec.negative {
        out.push('-');
    }
    let mut at = 0usize;
    let next = |at: &mut usize| match rec.digit(*at) {
        Some(d) => {
            *at += 1;
            char::from(d)
        }
        None => '0',
    };
    let mut n = rec.exponent;
    let mut e_notation = false;
    if n > precision || n < -3 {
        n = 1;
        e_notation = true;
    }
    if n > 0 {
        for _ in 0..n {
            out.push(next(&mut at));
        }
        if rec.digit(at).is_some() {
            out.push(fs.decimal);
            while rec.digit(at).is_some() {
                out.push(next(&mut at));
            }
        }
        if e_notation {
            // FormatExponent (General: '+' 를 쓰지 않고, 자릿수를 채우지 않는다)
            out.push('E');
            let mut e = rec.exponent - 1;
            if rec.len > 0 && e < 0 {
                e = -e;
                out.push('-');
            } else if rec.len == 0 {
                e = 0;
            }
            out.push_str(&e.to_string());
        }
    } else {
        out.push('0');
        if rec.len > 0 {
            out.push(fs.decimal);
            for _ in 0..-n {
                out.push('0');
            }
            while rec.digit(at).is_some() {
                out.push(next(&mut at));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// FloatToTextFmt

/// 구역 `index` 가 시작하는 문자 위치. 없으면 0 (첫 구역).
fn find_section(f: &[char], index: usize) -> usize {
    let mut section = 0;
    let mut c = 0;
    while section != index && c < f.len() {
        match f.get(c) {
            Some(';') => {
                section += 1;
                c += 1;
            }
            Some(&q @ ('"' | '\'')) => {
                c += 1;
                while c < f.len() && f.get(c) != Some(&q) {
                    c += 1;
                }
                if c < f.len() {
                    c += 1;
                }
            }
            _ => c += 1,
        }
    }
    if section < index || c == f.len() { 0 } else { c }
}

/// 구역을 훑어 자리 정보를 모은다 (`ScanSection`).
struct Scan {
    section: Vec<char>,
    decimal_index: i32,
    scientific: bool,
    thousand_sep: bool,
    first_digit: i32,
    last_digit: i32,
    digit_count: i32,
}

fn scan_section(f: &[char], start: usize) -> Scan {
    let mut s = Scan { section: Vec::new(), decimal_index: -1, scientific: false, thousand_sep: false, first_digit: 32767, last_digit: 0, digit_count: 0 };
    let mut c = start;
    while c < f.len() && f.get(c) != Some(&';') {
        match f.get(c).copied() {
            Some(',') => {
                s.thousand_sep = true;
                c += 1;
            }
            Some('.') => {
                if s.decimal_index == -1 {
                    s.decimal_index = s.digit_count;
                }
                c += 1;
            }
            Some(q @ ('"' | '\'')) => {
                c += 1;
                while c < f.len() && f.get(c) != Some(&q) {
                    c += 1;
                }
                if c < f.len() {
                    c += 1;
                }
            }
            Some('e' | 'E') => {
                c += 1;
                if c < f.len() && matches!(f.get(c), Some('-' | '+')) {
                    s.scientific = true;
                    c += 1;
                    while c < f.len() && f.get(c) == Some(&'0') {
                        c += 1;
                    }
                }
            }
            Some('#') => {
                s.digit_count += 1;
                c += 1;
            }
            Some('0') => {
                if s.digit_count < s.first_digit {
                    s.first_digit = s.digit_count;
                }
                s.digit_count += 1;
                s.last_digit = s.digit_count;
                c += 1;
            }
            _ => c += 1,
        }
    }
    if s.decimal_index == -1 {
        s.decimal_index = s.digit_count;
    }
    s.last_digit = (s.decimal_index - s.last_digit).min(0);
    s.first_digit = (s.decimal_index - s.first_digit).max(0);
    s.section = f.get(start..c).map(<[char]>::to_vec).unwrap_or_default();
    s
}

fn format_with(format: &str, v: Num, fs: &Separators) -> String {
    let f: Vec<char> = format.chars().collect();
    let index = match v.sign() {
        std::cmp::Ordering::Greater => 0,
        std::cmp::Ordering::Less => 1,
        std::cmp::Ordering::Equal => 2,
    };
    let mut section_start = find_section(&f, index);
    let mut scan = scan_section(&f, section_start);
    if scan.section.is_empty() {
        section_start = find_section(&f, 0);
        scan = scan_section(&f, section_start);
    }
    let (precision, digits) = if scan.scientific { (scan.digit_count, 9999) } else { (17, scan.digit_count - scan.decimal_index) };
    let rec = float_to_decimal(v, precision, digits);

    let mut out = String::with_capacity(format.len() + 24);
    if f.is_empty() || f.first() == Some(&';') || (rec.exponent >= 18 && !scan.scientific) || rec.special != Special::None {
        float_to_text_general(&mut out, v, 15, fs);
        return out;
    }
    apply_format(&mut out, &scan, &rec, section_start == 0, fs);
    out
}

/// `ApplyFormat`: 구역 글자를 차례로 찍으며 자리 표시자에 숫자를 넣는다.
fn apply_format(out: &mut String, s: &Scan, rec: &FloatRec, first_section: bool, fs: &Separators) {
    struct State<'a> {
        out: &'a mut String,
        place: i32,
        delta: i32,
        next: usize,
        rec: &'a FloatRec,
        s: &'a Scan,
        fs: &'a Separators,
    }
    impl State<'_> {
        fn write_digit(&mut self, d: char) {
            if self.place == 0 {
                self.out.push(self.fs.decimal);
                self.out.push(d);
                self.place -= 1;
            } else {
                self.out.push(d);
                self.place -= 1;
                if self.s.thousand_sep && self.place > 1 && self.place % 3 == 0 {
                    self.out.push(self.fs.thousands);
                }
            }
        }
        fn add_digit(&mut self) {
            if let Some(d) = self.rec.digit(self.next) {
                self.next += 1;
                self.write_digit(char::from(d));
            } else if self.place <= self.s.last_digit {
                self.place -= 1;
            } else {
                self.write_digit('0');
            }
        }
        fn put_fmt_digit(&mut self) {
            if self.delta < 0 {
                self.delta += 1;
                if self.place <= self.s.first_digit {
                    self.write_digit('0');
                } else {
                    self.place -= 1;
                }
            } else if self.delta == 0 {
                self.add_digit();
            } else {
                while self.delta > 0 {
                    self.add_digit();
                    self.delta -= 1;
                }
                self.add_digit();
            }
        }
    }

    if rec.negative && first_section {
        out.push('-');
    }
    let (place, delta) = if s.scientific {
        (s.decimal_index, 0)
    } else {
        let delta = rec.exponent - s.decimal_index;
        (if delta >= 0 { rec.exponent } else { s.decimal_index }, delta)
    };
    let mut st = State { out, place, delta, next: 0, rec, s, fs };
    let sec = &s.section;
    let len = sec.len();
    let mut c = 0usize;
    while c < len {
        match sec.get(c).copied() {
            Some('0' | '#') => {
                st.put_fmt_digit();
                c += 1;
            }
            Some('.' | ',') => c += 1,
            Some(q @ ('"' | '\'')) => {
                c += 1;
                // Delphi 와 같이 마지막 글자 바로 앞까지만 본다
                while c + 1 < len && sec.get(c) != Some(&q) {
                    if let Some(&ch) = sec.get(c) {
                        st.out.push(ch);
                    }
                    c += 1;
                }
                c += 1;
            }
            Some(e @ ('e' | 'E')) => {
                c += 1;
                match sec.get(c).copied() {
                    Some(sign @ ('+' | '-')) => {
                        let mut zeros = 0;
                        c += 1;
                        while sec.get(c) == Some(&'0') {
                            c += 1;
                            if zeros < 4 {
                                zeros += 1;
                            }
                        }
                        let exponent = rec.exponent - s.decimal_index;
                        st.out.push(e);
                        if sign == '+' && exponent >= 0 {
                            st.out.push('+');
                        } else if exponent < 0 {
                            st.out.push('-');
                        }
                        let digits = exponent.unsigned_abs().to_string();
                        for _ in digits.len()..zeros {
                            st.out.push('0');
                        }
                        st.out.push_str(&digits);
                    }
                    _ => st.out.push(e),
                }
            }
            Some(ch) => {
                st.out.push(ch);
                c += 1;
            }
            None => break,
        }
    }
}
