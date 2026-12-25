"""demos/011 의 Delphi 정답표에서 사례를 골라 crates/core/numfmt/tests/delphi.rs 를 만든다."""
import io
import sys
from decimal import Decimal

root = sys.argv[1]
rows = [l.split("\t") for l in io.open(root + "/demos/011-numfmt-delphi/expected/delphi-win64.tsv", encoding="utf-8").read().splitlines()]
num = [r for r in rows if r[0] == "num"]
cur = [r for r in rows if r[0] == "cur" and not r[4].startswith("EXC")]
inputs = {"0", "1", "-1", "0.5", "2.5", "-2.5", "0.125", "1.005", "2.675", "1234.5", "1234567.891", "-0.004", "1E15", "1.5E-5", "123456789012.345"}


def rs(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def lit(v):
    return v if any(c in v for c in ".E") else v + ".0"


sel = [r for r in num if r[3] in inputs]
sel_c = [r for r in cur if r[3] in {"0.5", "2.5", "-2.5", "0.125", "1.005", "1234.5", "-1234.5"}]
out = [
    "//! Delphi 13 Win64 로 실행한 결과 (demos/011-numfmt-delphi/expected/delphi-win64.tsv 에서 골랐다).",
    "//! 전체 대조는 demos/011 의 tests/delphi_dialect.rs 가 한다. 다시 만들기: tools/gen_delphi_tests.py",
    "",
    "use lumi_numfmt::delphi::{Separators, general, format_fixed, format};",
    "",
    "/// (마스크, 값, Delphi FormatFloat 결과)",
    "const FLOAT: &[(&str, f64, &str)] = &[",
]
out += [f"    ({rs(r[2])}, {lit(r[3])}, {rs(r[4])})," for r in sel]
out += ["];", "", "/// (마스크, Currency 내부 값(×10⁴), Delphi FormatCurr 결과)", "const CURR: &[(&str, i64, &str)] = &["]
out += [f"    ({rs(r[2])}, {int(Decimal(r[3]) * 10000)}, {rs(r[4])})," for r in sel_c]
out += ["];", ""]
out.append(r'''#[test]
fn format_float_cases() {
    let fs = Separators::default();
    for &(mask, v, want) in FLOAT {
        assert_eq!(format(mask, v, &fs), want, "{mask} {v}");
    }
}

#[test]
fn format_curr_cases() {
    let fs = Separators::default();
    for &(mask, c, want) in CURR {
        assert_eq!(format_fixed(mask, c, &fs), want, "{mask} {c}");
    }
}

#[test]
fn float_to_str_cases() {
    let fs = Separators::default();
    assert_eq!(general(0.1 + 0.2, &fs), "0.3");
    assert_eq!(general(1e15, &fs), "1E15");
    assert_eq!(general(1.5e-5, &fs), "1.5E-5");
    assert_eq!(general(-f64::INFINITY, &fs), "-INF");
    assert_eq!(general(f64::NAN, &fs), "NAN");
}

/// 구분자는 Separators 를 따른다 (독일식: 소수점 ',', 천 단위 '.').
#[test]
fn separators() {
    let de = Separators { decimal: ',', thousands: '.' };
    assert_eq!(format("#,##0.00", 1234567.891, &de), "1.234.567,89");
}

/// 임의의 마스크와 값에서 패닉하지 않는다.
#[test]
fn fuzz_no_panic() {
    let parts = ["0", "#", ",", ".", "E+", "e-", "0", ";", "\"x\"", "'y'", "%", "?", "원", "E", "-", " "];
    let values = [0.0, -0.0, 1.0, -1.0, 0.5, 2.675, 1e-320, 5e-324, 1e300, -1e308, f64::MAX, f64::MIN_POSITIVE, f64::NAN, f64::INFINITY, 123456789012345678.0];
    let fs = Separators::default();
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    for _ in 0..20_000 {
        let mut mask = String::new();
        for _ in 0..(state % 12) {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            mask.push_str(parts[(state % parts.len() as u64) as usize]);
        }
        for &v in &values {
            let _ = format(&mask, v, &fs);
            let _ = format_fixed(&mask, (v.clamp(-9e14, 9e14) * 1e4) as i64, &fs);
        }
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    }
}''')
io.open(root + "/crates/core/numfmt/tests/delphi.rs", "w", encoding="utf-8", newline="").write("\n".join(out) + "\n")
print(len(sel), len(sel_c))
