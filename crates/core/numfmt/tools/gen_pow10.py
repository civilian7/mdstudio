"""Delphi Win64 Power10 의 double-double 상수표를 정확한 유리수 계산으로 만든다.

정의: hi = 10^n 을 유효 27비트로 자른(0 쪽) double, lo = 10^n - hi 에 가장 가까운 double.
1e-256 은 2^850 을 곱한 값으로 같은 방식으로 나누고, 마지막에 2^-850 을 곱한다.

사용: python tools/gen_pow10.py            → Rust 상수를 출력한다 (src/delphi_pow10.rs 에 붙여 넣는다)
      python tools/gen_pow10.py --check F  → F(Delphi System.pas)의 표와 비트 단위로 같은지 본다
"""
import re
import struct
import sys
from fractions import Fraction


def nearest_double(x: Fraction) -> float:
    """x 에 가장 가까운 double (짝수 쪽 동률). float(Fraction) 은 정확히 반올림한다."""
    return float(x)


def bits(f: float) -> int:
    return struct.unpack("<Q", struct.pack("<d", f))[0]


def trunc_bits(x: Fraction, n_bits: int) -> Fraction:
    """양수 x 를 유효 n_bits 비트로 자른다(0 쪽)."""
    if x == 0:
        return x
    e = 0
    while x >= 2 ** (e + 1):
        e += 1
    while x < 2 ** e:
        e -= 1
    scale = Fraction(2) ** (e - n_bits + 1)
    return Fraction(int(x / scale)) * scale


def split(x: Fraction):
    hi = trunc_bits(x, 27)
    lo = x - hi
    return bits(nearest_double(hi)), bits(nearest_double(lo)) if lo != 0 else 0


def tables():
    t0p = [split(Fraction(10) ** i) for i in range(32)]
    t0n = [split(Fraction(1, 10 ** i)) for i in range(32)]
    t1p = [split(Fraction(10) ** (32 * i)) for i in range(8)]
    t1n = [split(Fraction(1, 10 ** (32 * i))) for i in range(8)]
    e256 = split(Fraction(10) ** 256)
    em256 = split(Fraction(2) ** 850 / Fraction(10) ** 256)
    offset = bits(float(Fraction(1, 2 ** 850)))
    return t0p, t0n, t1p, t1n, e256, em256, offset


def emit():
    t0p, t0n, t1p, t1n, e256, em256, offset = tables()

    def arr(name, t, doc):
        rows = ",\n".join(f"    (0x{h:016X}, 0x{l:016X})" for h, l in t)
        return f"/// {doc}\npub(crate) const {name}: [(u64, u64); {len(t)}] = [\n{rows},\n];\n"

    print("// tools/gen_pow10.py 가 만든다. 손으로 고치지 않는다.\n")
    print(arr("POW10_TAB0_P", t0p, "10^i (i = 0..31) 의 (hi, lo) 비트"))
    print(arr("POW10_TAB0_N", t0n, "10^-i (i = 0..31) 의 (hi, lo) 비트"))
    print(arr("POW10_TAB1_P", t1p, "10^(32·i) (i = 0..7) 의 (hi, lo) 비트"))
    print(arr("POW10_TAB1_N", t1n, "10^-(32·i) (i = 0..7) 의 (hi, lo) 비트"))
    print(f"/// 1e256 의 (hi, lo) 비트\npub(crate) const ONE_E256: (u64, u64) = (0x{e256[0]:016X}, 0x{e256[1]:016X});")
    print(f"/// 1e-256 × 2^850 의 (hi, lo) 비트\npub(crate) const ONE_EM256: (u64, u64) = (0x{em256[0]:016X}, 0x{em256[1]:016X});")
    print(f"/// 2^-850 의 비트\npub(crate) const ONE_EM256_OFFSET: u64 = 0x{offset:016X};")


def check(path):
    src = open(path, encoding="utf-8", errors="replace").read()
    t0p, t0n, t1p, t1n, e256, em256, offset = tables()

    def delphi_table(name):
        m = re.search(name + r"\s*:\s*array\[[^\]]*\][^=]*=\s*\((.*?)\);", src, re.S)
        pairs = re.findall(r"\(\$([0-9A-Fa-f]{16}),\s*\$([0-9A-Fa-f]{16})\)", m.group(1))
        return [(int(a, 16), int(b, 16)) for a, b in pairs]

    def const(name):
        return int(re.search(name + r"\s*:\s*UInt64\s*=\s*\$([0-9A-Fa-f]+)", src).group(1), 16)

    ok = True
    for name, mine in [("Pow10Tab0P", t0p), ("Pow10Tab0N", t0n), ("Pow10Tab1P", t1p), ("Pow10Tab1N", t1n)]:
        theirs = delphi_table(name)
        for i, (a, b) in enumerate(zip(mine, theirs)):
            # 표의 0 번째 칸 중 쓰이지 않는 것(Tab1 의 0)은 비교하지 않는다
            if name.startswith("Pow10Tab1") and i == 0:
                continue
            if a != b:
                ok = False
                print(f"{name}[{i}] mine={a[0]:016X},{a[1]:016X} delphi={b[0]:016X},{b[1]:016X}")
        print(name, "rows", len(theirs))
    for name, mine in [("OneE256Hi", e256[0]), ("OneE256Lo", e256[1]), ("OneEm256Hi", em256[0]), ("OneEm256Lo", em256[1]), ("OneEm256Offset", offset)]:
        theirs = const(name)
        if mine != theirs:
            ok = False
            print(f"{name} mine={mine:016X} delphi={theirs:016X}")
    print("일치" if ok else "불일치 있음")


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "--check":
        check(sys.argv[2])
    else:
        emit()
