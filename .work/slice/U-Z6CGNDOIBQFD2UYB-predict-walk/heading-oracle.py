#!/usr/bin/env python3
"""Audit of core/src/movement.rs#heading_sin_cos against an independent high-precision oracle.

Reads the table `print_every_heading` prints (`cargo test -p mork-core --lib print_every_heading --
--ignored --nocapture`) on stdin, as `heading <yaw> <sin bits hex> <cos bits hex>`, and compares each
line with the correctly rounded binary32 of sin(pi * yaw / 32768) and cos(pi * yaw / 32768), evaluated
at 256 bits as sinpi and cospi of the exact fraction yaw / 32768 (so no angle is rounded before the
function sees it). It imports nothing of the Rust reduction or polynomials.

Units: yaw is in 65536ths of a turn, so a turn is 2 pi radians and the yaw's half-turn fraction is yaw / 32768.
Cardinals (yaw a multiple of 16384) must be exact, with a positive zero where the true value is zero.
Prints the worst ulp distance per function and exits non-zero unless every heading is within one
ulp (and every cardinal is exact).
"""
import struct
import sys
from fractions import Fraction

import mpmath

mpmath.mp.prec = 256


def binary32_nearest_even(value):
    """The binary32 nearest to an mpf, ties to even, as its bit pattern; a zero is positive."""
    if value == 0:
        return 0
    sign = 0x80000000 if value < 0 else 0
    mantissa, power = mpmath.mpf(abs(value)).man_exp
    exact = Fraction(int(mantissa)) * Fraction(2) ** int(power)
    # Scale so the integer part has 24 bits (a normal binary32 significand); the values here are far
    # from the subnormal range except an exact zero, which was handled above.
    exponent = 0
    while exact >= 2:
        exact /= 2
        exponent += 1
    while exact < 1:
        exact *= 2
        exponent -= 1
    scaled = exact * 2**23
    floor = scaled.numerator // scaled.denominator
    rest = scaled - floor
    if rest > Fraction(1, 2) or (rest == Fraction(1, 2) and floor % 2 == 1):
        floor += 1
    if floor == 2**24:
        floor //= 2
        exponent += 1
    assert -126 <= exponent <= 127, "not a normal binary32"
    return sign | ((exponent + 127) << 23) | (floor - 2**23)


def ordered(bits):
    """A bit pattern's place in the order of floats, so that neighbours differ by one."""
    return (1 << 31) - bits if bits >= 1 << 31 else bits


def main():
    rows = {}
    for line in sys.stdin:
        parts = line.split()
        if len(parts) == 4 and parts[0] == "heading":
            rows[int(parts[1])] = (int(parts[2], 16), int(parts[3], 16))
    if sorted(rows) != list(range(65536)):
        sys.exit(f"the table is not every heading: {len(rows)} rows")
    worst = {"sin": (0, None), "cos": (0, None)}
    bad = 0
    exact = 0
    for yaw, (sin_bits, cos_bits) in rows.items():
        fraction = mpmath.mpf(yaw) / 32768
        want = {"sin": binary32_nearest_even(mpmath.sinpi(fraction)), "cos": binary32_nearest_even(mpmath.cospi(fraction))}
        exact += (sin_bits, cos_bits) == (want["sin"], want["cos"])
        for name, got in (("sin", sin_bits), ("cos", cos_bits)):
            distance = abs(ordered(got) - ordered(want[name]))
            if distance > worst[name][0]:
                worst[name] = (distance, yaw)
            if yaw % 16384 == 0 and got != want[name]:
                print(f"cardinal yaw {yaw}: {name} bits {got:08x}, want {want[name]:08x}")
                bad += 1
            if distance > 1:
                print(f"yaw {yaw}: {name} bits {got:08x}, want {want[name]:08x}, {distance} ulp")
                bad += 1
    print(f"worst sin: {worst['sin'][0]} ulp at yaw {worst['sin'][1]}; worst cos: {worst['cos'][0]} ulp at yaw {worst['cos'][1]}")
    print(f"headings with both correctly rounded: {exact} of 65536")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
