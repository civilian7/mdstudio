//! Decimal-string rounding and the General format.
//!
//! Excel works with 15 significant digits, so numbers are first written with 15 significant
//! digits and then rounded half away from zero on that decimal string. That makes 2.675 with
//! "0.00" show 2.68 and 1.005 show 1.01, as in Excel, even though neither is exact in binary.

/// Most decimals we ever compute; placeholders beyond this are padded with zeros.
pub(crate) const MAX_DECIMALS: usize = 400;
/// Most digits [`fixed_from_digits`] keeps: the integer part of the largest double (309 digits)
/// plus [`MAX_DECIMALS`].
const KEEP_MAX: usize = 309 + MAX_DECIMALS + 1;

/// The 15 significant digits of a positive finite number and the power of ten of the first
/// digit: `a ≈ d0.d1d2… × 10^exp`.
///
/// The value is rounded to the nearest 15-digit decimal. An exact tie at the 16th digit (the exact
/// decimal expansion is 15 digits, a 5, then only zeros, as for 1234567890123455 or
/// 123456789012345.5) goes toward zero, as Excel does: `1234567890123455` shows `1234567890123450`,
/// not `…460`. Excel observed (Windows 16.0.20430, TEXT()).
pub(crate) fn decimal_digits(a: f64) -> ([u8; 15], i32) {
    if !a.is_finite() || a <= 0.0 {
        return ([0u8; 15], 0);
    }
    // Subnormals carry fewer than 53 bits, so the argument below does not hold for them.
    if a.is_normal() && let Some(r) = shortest_digits(a) {
        return r;
    }
    decimal_digits_exact(a)
}

/// Fast path of [`decimal_digits`]: when the shortest round-trip decimal of `a` (zmij) has at most
/// 15 significant digits, those digits are the answer.
///
/// Why: the shortest decimal `S` is within half an ulp of `a`. For a normal double half an ulp is
/// at most about 1.11 units of the 16th significant digit, so rounding `a` to 16 digits gives `S`
/// or `S` moved by one unit in the 16th place, never a 5 there (that needs 4.5 units). Rounding
/// that to 15 digits gives `S` back. Subnormals have less precision and take the exact path. `decimal_digits_matches_exact` checks this against
/// [`decimal_digits_exact`] on millions of values.
fn shortest_digits(a: f64) -> Option<([u8; 15], i32)> {
    let mut buf = zmij::Buffer::new();
    let s = buf.format_finite(a).as_bytes();
    let (mant, e) = match s.iter().position(|&c| c == b'e' || c == b'E') {
        Some(i) => {
            let tail = s.get(i + 1..).unwrap_or(&[]);
            let (neg, ds) = match tail.split_first() {
                Some((b'-', rest)) => (true, rest),
                Some((b'+', rest)) => (false, rest),
                _ => (false, tail),
            };
            let mag = ds.iter().try_fold(0i32, |acc, &c| c.is_ascii_digit().then(|| acc * 10 + i32::from(c - b'0')))?;
            (s.get(..i).unwrap_or(&[]), if neg { -mag } else { mag })
        }
        None => (s, 0),
    };
    let point = mant.iter().position(|&c| c == b'.').unwrap_or(mant.len());
    let mut digits = [0u8; 15];
    let (mut n, mut lead, mut seen) = (0usize, 0i32, false);
    for &c in mant {
        if c == b'.' {
            continue;
        }
        if !c.is_ascii_digit() {
            return None;
        }
        if !seen && c == b'0' {
            lead += 1;
            continue;
        }
        seen = true;
        match digits.get_mut(n) {
            Some(slot) => *slot = c - b'0',
            None if c == b'0' => continue,
            None => return None, // 16 or 17 significant digits: take the exact path
        }
        n += 1;
    }
    if !seen {
        return None;
    }
    Some((digits, point as i32 - 1 - lead + e))
}

/// [`decimal_digits`] by exact decimal expansion (the reference for the fast path).
pub(crate) fn decimal_digits_exact(a: f64) -> ([u8; 15], i32) {
    let mut digits = [0u8; 15];
    if !a.is_finite() || a <= 0.0 {
        return (digits, 0);
    }
    // 16 digits, rounded. Unless the 16th is a 5 it decides the 15th exactly (4 or less rounds
    // down, 6 or more up), so one format serves almost every number.
    let (d16, len16, exp) = significant_digits_small(a, 16);
    for (slot, d) in digits.iter_mut().zip(d16.get(..len16).unwrap_or(&[])) {
        *slot = *d;
    }
    match d16.get(15).copied().unwrap_or(0) {
        0..=4 => (digits, exp),
        5 if is_exact_tie(a) => (digits, exp),
        5 => {
            // Not a tie: round the exact value (the 16-digit rounding above may be a double rounding).
            let (d15, len15, exp15) = significant_digits_small(a, 15);
            let mut out = [0u8; 15];
            for (slot, d) in out.iter_mut().zip(d15.get(..len15).unwrap_or(&[])) {
                *slot = *d;
            }
            (out, exp15)
        }
        _ => {
            let mut exp = exp;
            let mut carry = true;
            for d in digits.iter_mut().rev() {
                if *d == 9 {
                    *d = 0;
                } else {
                    *d += 1;
                    carry = false;
                    break;
                }
            }
            if carry {
                digits = [0; 15];
                digits[0] = 1;
                exp += 1;
            }
            (digits, exp)
        }
    }
}

/// A fixed stack buffer for `write!`: no heap allocation. Long enough for `{:.31e}` of any f64.
struct StackBuf {
    b: [u8; 64],
    len: usize,
}

impl std::fmt::Write for StackBuf {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = self.len + s.len();
        let dst = self.b.get_mut(self.len..end).ok_or(std::fmt::Error)?;
        dst.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}

/// Like [`significant_digits`] for `n <= 32`, without heap allocation (this runs for every value
/// formatted). Returns the digits, how many there are, and the power of ten of the first.
fn significant_digits_small(a: f64, n: usize) -> ([u8; 32], usize, i32) {
    use std::fmt::Write as _;
    let mut out = [0u8; 32];
    let mut buf = StackBuf { b: [0; 64], len: 0 };
    if n == 0 || n > out.len() || write!(buf, "{:.*e}", n - 1, a).is_err() {
        let (v, e) = significant_digits(a, n);
        let len = v.len().min(out.len());
        for (slot, d) in out.iter_mut().zip(&v) {
            *slot = *d;
        }
        return (out, len, e);
    }
    let text = buf.b.get(..buf.len).unwrap_or(&[]);
    let e_at = text.iter().position(|&c| c == b'e').unwrap_or(text.len());
    let mut len = 0;
    for &c in text.get(..e_at).unwrap_or(&[]) {
        if c.is_ascii_digit()
            && let Some(slot) = out.get_mut(len)
        {
            *slot = c - b'0';
            len += 1;
        }
    }
    let exp_text = text.get(e_at + 1..).unwrap_or(&[]);
    let (neg, digits) = match exp_text.split_first() {
        Some((b'-', rest)) => (true, rest),
        _ => (false, exp_text),
    };
    let mag = digits.iter().fold(0i32, |acc, &c| acc.saturating_mul(10).saturating_add(i32::from(c.wrapping_sub(b'0'))));
    (out, len, if neg { -mag } else { mag })
}

/// `n` significant digits of `a` (rounded half to even on the exact binary value) and the power of
/// ten of the first.
fn significant_digits(a: f64, n: usize) -> (Vec<u8>, i32) {
    let s = format!("{:.*e}", n.saturating_sub(1), a);
    let (mant, exp) = s.split_once('e').unwrap_or((s.as_str(), "0"));
    (mant.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect(), exp.parse().unwrap_or(0))
}

/// True when `a`'s exact decimal expansion has a 5 as its 16th significant digit and only zeros after.
fn is_exact_tie(a: f64) -> bool {
    let is_tie = |ds: &[u8]| ds.get(15) == Some(&5) && ds.get(16..).is_some_and(|t| t.iter().all(|&d| d == 0));
    // A cheap screen first (30 digits), then the exact expansion: a double has at most 767
    // significant digits and Rust prints every one of them.
    let (d30, len30, _) = significant_digits_small(a, 30);
    is_tie(d30.get(..len30).unwrap_or(&[])) && is_tie(&significant_digits(a, 800).0)
}

/// Rounds the number `digits × 10^exp` (see [`decimal_digits`]) to `decimals` places, half away
/// from zero. Returns the integer digits ("" when the integer part is zero) and exactly
/// `decimals` fraction digits.
pub(crate) fn fixed_from_digits(digits: &[u8; 15], exp: i32, decimals: usize) -> (String, String) {
    let (mut int, mut frac) = (String::new(), String::new());
    fixed_from_digits_into(digits, exp, decimals, &mut int, &mut frac);
    (int, frac)
}

/// [`fixed_from_digits`] writing into the given strings (cleared first), so callers can reuse them.
pub(crate) fn fixed_from_digits_into(digits: &[u8; 15], exp: i32, decimals: usize, int: &mut String, frac: &mut String) {
    int.clear();
    frac.clear();
    let decimals_calc = decimals.min(MAX_DECIMALS);
    let keep = exp as i64 + decimals_calc as i64 + 1;
    // The kept digits live in a stack buffer (this runs for every value formatted). Slot 0 is
    // reserved for a carry out of the first digit. `keep` is at most 309 + MAX_DECIMALS.
    let mut buf = [0u8; KEEP_MAX + 1];
    let (mut start, end) = if keep <= 0 {
        if keep == 0 && digits.first().copied().unwrap_or(0) >= 5 {
            buf[1] = 1;
            (1, 2)
        } else {
            (1, 1)
        }
    } else {
        let keep = (keep as usize).min(KEEP_MAX);
        for (slot, d) in buf.iter_mut().skip(1).zip(digits.iter().take(keep)) {
            *slot = *d;
        }
        if keep < digits.len() && digits.get(keep).copied().unwrap_or(0) >= 5 {
            let mut carry = true;
            for d in buf.iter_mut().skip(1).take(keep).rev() {
                if *d == 9 {
                    *d = 0;
                } else {
                    *d += 1;
                    carry = false;
                    break;
                }
            }
            if carry {
                buf[0] = 1;
                (0, keep + 1)
            } else {
                (1, keep + 1)
            }
        } else {
            (1, keep + 1)
        }
    };
    while start < end && buf.get(start) == Some(&0) {
        start += 1;
    }
    let m = buf.get(start..end).unwrap_or(&[]);
    let digit = |d: &u8| char::from(b'0' + d);
    if m.len() <= decimals_calc {
        frac.extend(std::iter::repeat_n('0', decimals_calc - m.len()));
        frac.extend(m.iter().map(digit));
    } else {
        let split = m.len() - decimals_calc;
        int.extend(m.get(..split).unwrap_or(&[]).iter().map(digit));
        frac.extend(m.get(split..).unwrap_or(&[]).iter().map(digit));
    }
    if decimals > decimals_calc {
        frac.extend(std::iter::repeat_n('0', decimals - decimals_calc));
    }
}

/// [`fixed`] writing into the given strings (cleared first).
pub(crate) fn fixed_into(a: f64, decimals: usize, int: &mut String, frac: &mut String) {
    if !a.is_finite() || a <= 0.0 {
        int.clear();
        frac.clear();
        frac.extend(std::iter::repeat_n('0', decimals.min(MAX_DECIMALS * 4)));
        return;
    }
    let (d, e) = decimal_digits(a);
    fixed_from_digits_into(&d, e, decimals, int, frac);
}

/// Rounds a non-negative number to `decimals` places (see [`fixed_from_digits`]).
pub(crate) fn fixed(a: f64, decimals: usize) -> (String, String) {
    if !a.is_finite() || a <= 0.0 {
        return (String::new(), "0".repeat(decimals.min(MAX_DECIMALS * 4)));
    }
    let (d, e) = decimal_digits(a);
    fixed_from_digits(&d, e, decimals)
}

/// General format squeezed into `max_chars` characters. Excel shows fewer decimals, then
/// scientific notation, then "####" when a column is narrow; `None` means the caller paints "####".
pub fn format_general_fit(n: f64, max_chars: usize) -> Option<String> {
    if !n.is_finite() {
        return None;
    }
    if n == 0.0 {
        return (max_chars >= 1).then(|| "0".to_string());
    }
    let sign = if n < 0.0 { "-" } else { "" };
    let (digits, x) = decimal_digits(n.abs());
    let int_len = sign.len() + (x.max(0) as usize) + 1;
    // Fixed notation for magnitudes from 1E-4 up to what fits.
    if x >= -4 && int_len <= max_chars {
        let avail = max_chars - int_len;
        let mut decimals = if avail >= 2 { avail - 1 } else { 0 };
        loop {
            let (i, f) = fixed_from_digits(&digits, x, decimals);
            let f = f.trim_end_matches('0');
            if i.is_empty() && f.is_empty() {
                break; // rounded away to zero: use scientific
            }
            let mut s = String::from(sign);
            s.push_str(if i.is_empty() { "0" } else { &i });
            if !f.is_empty() {
                s.push('.');
                s.push_str(f);
            }
            if s.chars().count() <= max_chars {
                return Some(s);
            }
            if decimals == 0 {
                break;
            }
            decimals -= 1;
        }
    }
    for md in (0..=max_chars.min(14)).rev() {
        let mut e = x;
        let (mut mi, mut mf) = fixed_from_digits(&digits, 0, md);
        if mi.len() > 1 {
            e += 1;
            (mi, mf) = fixed_from_digits(&digits, -1, md);
        }
        let mf = mf.trim_end_matches('0');
        let mut s = String::from(sign);
        s.push_str(if mi.is_empty() { "0" } else { &mi });
        if !mf.is_empty() {
            s.push('.');
            s.push_str(mf);
        }
        s.push_str(&format!("E{}{:02}", if e < 0 { '-' } else { '+' }, e.unsigned_abs()));
        if s.chars().count() <= max_chars {
            return Some(s);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding() {
        assert_eq!(fixed(2.675, 2), ("2".into(), "68".into()));
        assert_eq!(fixed(1.005, 2), ("1".into(), "01".into()));
        assert_eq!(fixed(0.5, 0), ("1".into(), "".into()));
        assert_eq!(fixed(0.04, 1), ("".into(), "0".into()));
        assert_eq!(fixed(0.05, 1), ("".into(), "1".into()));
        assert_eq!(fixed(9.999, 2), ("10".into(), "00".into()));
        assert_eq!(fixed(0.0004, 3), ("".into(), "000".into()));
        assert_eq!(fixed(0.0005, 3), ("".into(), "001".into()));
        assert_eq!(fixed(1e20, 0).0, "100000000000000000000");
        assert_eq!(fixed(0.0, 2), ("".into(), "00".into()));
    }

    #[test]
    fn general_fit() {
        assert_eq!(format_general_fit(1e11, 11).as_deref(), Some("1E+11"));
        assert_eq!(format_general_fit(12345678901.0, 11).as_deref(), Some("12345678901"));
        assert_eq!(format_general_fit(123456789012.0, 11).as_deref(), Some("1.23457E+11"));
        assert_eq!(format_general_fit(0.1 + 0.2, 11).as_deref(), Some("0.3"));
        assert_eq!(format_general_fit(1.0 / 3.0, 11).as_deref(), Some("0.333333333"));
        assert_eq!(format_general_fit(123456.789012, 11).as_deref(), Some("123456.789"));
        assert_eq!(format_general_fit(1e-10, 11).as_deref(), Some("1E-10"));
        assert_eq!(format_general_fit(0.0000123456789, 11).as_deref(), Some("1.23457E-05"));
        assert_eq!(format_general_fit(0.0001, 11).as_deref(), Some("0.0001"));
        assert_eq!(format_general_fit(-5.0, 11).as_deref(), Some("-5"));
        assert_eq!(format_general_fit(0.0, 11).as_deref(), Some("0"));
        assert_eq!(format_general_fit(1234.5678, 6).as_deref(), Some("1234.6"));
        assert_eq!(format_general_fit(1234.5678, 4).as_deref(), Some("1235"));
        assert_eq!(format_general_fit(123456.0, 5).as_deref(), Some("1E+05"));
        assert_eq!(format_general_fit(123456.0, 3), None);
        assert_eq!(format_general_fit(9.99999999999, 5).as_deref(), Some("10"));
        assert_eq!(format_general_fit(f64::NAN, 11), None);
        assert_eq!(format_general_fit(1.7976931348623157e308, 11).as_deref(), Some("1.7977E+308"));
    }
}
