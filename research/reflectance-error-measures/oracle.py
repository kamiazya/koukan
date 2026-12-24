"""Reference values in decimal arithmetic for docs/research/reflectance-error-measures.md.

    python3 -I oracle.py thresholds FILE   write the code boundaries
    python3 -I oracle.py check FILE        recompute the references measure.rs wrote to FILE

Definitions: docs/research/reflectance-error-measures-preregistration.md. Standard library only.
"""

import struct
import sys
from decimal import Decimal as D, getcontext
from fractions import Fraction

GAINS = (1, 4, 16, 256)
# SMPTE ST 2084 constants; reflectance 1 is shown at 203 cd/m2 (assumption).
M1, M2 = D(2610) / 16384, D(2523) / 32
C1, C2, C3 = D(3424) / 4096, D(2413) / 128, D(2392) / 128
WHITE = D(203) / 10000


def srgb_decode(v):
    return v / D("12.92") if v <= D("0.04045") else ((v + D("0.055")) / D("1.055")) ** D("2.4")


def pq_decode(v):
    p = v ** (1 / M2)
    return (max(p - C1, D(0)) / (C2 - C3 * p)) ** (1 / M1) / WHITE


def f32(bits):
    return struct.unpack("<f", struct.pack("<I", bits))[0]


def f64(bits):
    return struct.unpack("<d", struct.pack("<Q", bits))[0]


def floor_bits(x):
    """Bits of the largest binary32 <= x, for x >= 0 (bisection, so no intermediate rounding)."""
    x = Fraction(x)
    lo, hi = 0, 0x7F7FFFFF
    if Fraction(f32(hi)) <= x:
        return hi
    while hi - lo > 1:
        mid = (lo + hi) // 2
        if Fraction(f32(mid)) <= x:
            lo = mid
        else:
            hi = mid
    return lo


def ceil_bits(x):
    b = floor_bits(x)
    return b if Fraction(f32(b)) == Fraction(x) else b + 1


def thresholds(path):
    """One line per boundary: quantiser, gain, code n, L as decimal, bits of the smallest binary32
    >= L, bits of the largest binary32 q with R(q) >= L (-1 if L > 1, which no R reaches)."""
    getcontext().prec = 80
    with open(path, "w") as out:
        for name, top, decode in (("srgb8", 255, srgb_decode), ("pq10", 1023, pq_decode)):
            for g in GAINS:
                for n in range(1, top + 1):
                    x = decode((D(n) - D("0.5")) / top) / g
                    q = floor_bits((1 - x) ** 2 / (2 * x)) if x <= 1 else -1
                    out.write(f"{name}\t{g}\t{n}\t{x:.25e}\t{ceil_bits(x)}\t{q}\n")


def refl(q):
    """The original cancelling expression, with enough digits left after the cancellation."""
    getcontext().prec = 60 + 2 * max(0, q.adjusted() + 1)
    r = 1 + q - (q * q + 2 * q).sqrt()
    getcontext().prec = 60
    return +r


def ks(r):
    c = min(max(r, D("0.005")), D("0.995"))
    return (1 - c) * (1 - c) / (2 * c)


def body(k, s):
    getcontext().prec = 60
    return refl(k / max(s, D("0.0001")))


def km(a, b, t, j):
    w = max([D(1)] + a + b)
    return refl(ks(a[j] / w) * (1 - t) + ks(b[j] / w) * t) * w


def reference(path, j, x):
    if path == "Q":
        return refl(x[0])
    if path in ("M1", "M2"):
        return km(x[0:3], x[3:6], x[6], j)
    if path in ("B1", "X"):
        return body(x[2 * j], x[2 * j + 1])
    if path == "B2":
        a = [body(x[2 * i], x[2 * i + 1]) for i in range(3)]
        b = [body(x[2 * i + 6], x[2 * i + 7]) for i in range(3)]
        return km(a, b, x[12], j)
    raise SystemExit(f"unknown path {path}")


def check(path):
    """Each line: path, channel, inputs (binary32 bits), reference (binary64 bits), sRGB and PQ code."""
    getcontext().prec = 60
    bounds = [
        [decode((D(n) - D("0.5")) / top) for n in range(1, top + 1)]
        for top, decode in ((255, srgb_decode), (1023, pq_decode))
    ]
    counts, bad, worst = {}, 0, D(0)
    for line in open(path):
        name, j, inputs, ref, *codes = line.split()
        x = [D(f32(int(b))) for b in inputs.split(",")]
        r = reference(name, int(j), x)
        err = abs(D(f64(int(ref))) - r) / r
        worst = max(worst, err)
        mine = []
        for b in bounds:
            lo, hi = 0, len(b)  # the number of boundaries <= r
            while lo < hi:
                mid = (lo + hi) // 2
                lo, hi = (mid + 1, hi) if b[mid] <= r else (lo, mid)
            mine.append(lo)
        counts[name] = counts.get(name, 0) + 1
        if err > D("1e-12") or mine != [int(c) for c in codes]:
            bad += 1
            if bad <= 5:
                print(f"disagreement: {line.strip()} decimal {r:.17e} codes {mine}")
    print(f"checked {counts}; largest relative difference {worst:.3e}; disagreements {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    if sys.argv[1] == "thresholds":
        thresholds(sys.argv[2])
    elif sys.argv[1] == "check":
        sys.exit(check(sys.argv[2]))
    else:
        raise SystemExit(__doc__)
