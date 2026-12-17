"""Measurement of binary32 realisations of R(q) = 1 + q - sqrt(q^2 + 2q) at large and extreme q.

Definitions, domains and criteria: docs/research/km-large-q-preregistration.md (binding). Results:
docs/research/km-large-q.md.

Binary32 arithmetic is numpy float32 ufuncs (one rounding per operation, correctly rounded sqrt, no
FMA, gradual underflow). The oracle RN(R(q)) is the oracle of the earlier study (research Draft
"Numerically stable Kubelka-Munk reflectance"): a binary64 approximation of the rationalised form
rounded to binary32, decided exactly with fractions.Fraction when the approximation lies within a
relative 2^-44 of a binary32 midpoint (for m <= 1 + q, R(q) >= m iff (1 + q - m)^2 >= q^2 + 2q),
extended here to rational q.

Phases (each writes JSON into OUTDIR; run in this order):
  python3 -I measure.py OUTDIR controls        # negative controls that need no candidate sweep
  python3 -I measure.py OUTDIR check           # applicability check of the oracle (decimal)
  python3 -I measure.py OUTDIR sweep DOM...    # exhaustive sweep of T N V1 V2 V3 V4 (segment stats)
  python3 -I measure.py OUTDIR boundaries      # overflow / absorption boundaries (bisection)
  python3 -I measure.py OUTDIR special         # Z, X, E1, E2, FTZ on E2
  python3 -I measure.py OUTDIR assemble        # domain tables, range-switched candidates, tau table
  python3 -I measure.py OUTDIR check-printed   # decimal cross-check of every input printed in a table
  python3 -I measure.py OUTDIR vectors FILE PART          # binary vectors (PART dom, x or e)
  python3 -I measure.py OUTDIR unselected FILE PART       # unselected-branch infinities and NaNs
  python3 -I measure.py OUTDIR crosscheck FILE DIFFS KIND PART  # analyse the diff records of a Rust test
  python3 -I measure.py OUTDIR f-vs-f2                  # supplementary: F and F2 bitwise
  python3 -I measure.py OUTDIR gpu-a-factored FILE DIFFS PART  # supplementary: lavapipe's A
run.sh runs them in order.
"""
import json
import math
import os
import sys
import time
from decimal import Decimal, getcontext
from fractions import Fraction as Fr

import numpy as np

np.seterr(all="ignore")
f32 = np.float32
ONE, TWO, HALF = f32(1), f32(2), f32(0.5)
TOL = 2.0 ** -44
MIN_NORMAL = f32(2.0 ** -126)
FMAX = np.finfo(np.float32).max
L1E4 = np.array([0x38D1B717], dtype=np.uint32).view(np.float32)[0]
assert L1E4 == f32(1e-4)
TAU_EXP = [10, 16, 20, 24, 32, 48, 60]
TAUS = {e: f32(2.0 ** e) for e in TAU_EXP}
DOMAINS = ["T", "N", "V1", "V2", "V3", "V4"]
CHUNK = 1 << 22


# ---------------------------------------------------------------- arithmetic
class IEEE:
    """Binary32 with gradual underflow: plain numpy float32 ufuncs."""

    @staticmethod
    def inp(x):
        return x

    add, sub, mul, div, sqrt = np.add, np.subtract, np.multiply, np.divide, np.sqrt


def _flush(x):
    x = np.asarray(x, dtype=np.float32)
    return np.where(np.abs(x) < MIN_NORMAL, np.copysign(f32(0), x), x)


class FTZ:
    """Binary32 with subnormal inputs and every subnormal intermediate and result replaced by a zero
    of the same sign, after each operation (an emulation; no target is claimed to do this)."""

    inp = staticmethod(_flush)

    @staticmethod
    def add(a, b):
        return _flush(np.add(a, b))

    @staticmethod
    def sub(a, b):
        return _flush(np.subtract(a, b))

    @staticmethod
    def mul(a, b):
        return _flush(np.multiply(a, b))

    @staticmethod
    def div(a, b):
        return _flush(np.divide(a, b))

    @staticmethod
    def sqrt(a):
        return _flush(np.sqrt(a))


# ---------------------------------------------------------------- candidates
# Each candidate takes q (float32 array) and an arithmetic, and optionally fills `it` with its
# intermediates (for the boundary search). Evaluation order exactly as written in the
# pre-registration.
def c_a(q, o=IEEE, it=None):
    q = o.inp(q)
    qq, tq, p1 = o.mul(q, q), o.mul(TWO, q), o.add(ONE, q)
    rad = o.add(qq, tq)
    sq = o.sqrt(rad)
    if it is not None:
        it.update({"q*q": qq, "2*q": tq, "q*q+2*q": rad, "sqrt": sq, "1+q": p1})
    return o.sub(p1, sq)


def c_c(q, o=IEEE, it=None):
    q = o.inp(q)
    p1, q2 = o.add(ONE, q), o.add(q, TWO)
    rad = o.mul(q, q2)
    sq = o.sqrt(rad)
    den = o.add(p1, sq)
    if it is not None:
        it.update({"1+q": p1, "q+2": q2, "q*(q+2)": rad, "sqrt": sq, "den": den})
    return o.div(ONE, den)


def c_d(q, o=IEEE, it=None):
    q = o.inp(q)
    p1, q2 = o.add(ONE, q), o.add(q, TWO)
    s1, s2 = o.sqrt(q), o.sqrt(q2)
    pr = o.mul(s1, s2)
    den = o.add(p1, pr)
    if it is not None:
        it.update({"1+q": p1, "q+2": q2, "sqrt(q)": s1, "sqrt(q+2)": s2, "product": pr, "den": den})
    return o.div(ONE, den)


def c_f(q, o=IEEE, it=None):
    q = o.inp(q)
    r, u = o.div(ONE, q), o.div(TWO, q)
    p1, pu = o.add(ONE, r), o.add(ONE, u)
    sq = o.sqrt(pu)
    den = o.add(p1, sq)
    if it is not None:
        it.update({"r=1/q": r, "u=2/q": u, "1+r": p1, "1+u": pu, "sqrt": sq, "den": den})
    return o.div(r, den)


def c_f2(q, o=IEEE, it=None):
    q = o.inp(q)
    r = o.div(ONE, q)
    p1, tr = o.add(ONE, r), o.mul(TWO, r)
    pu = o.add(ONE, tr)
    sq = o.sqrt(pu)
    den = o.add(p1, sq)
    if it is not None:
        it.update({"r=1/q": r, "2*r": tr, "1+r": p1, "1+2*r": pu, "sqrt": sq, "den": den})
    return o.div(r, den)


def c_p(q, o=IEEE, it=None):
    q = o.inp(q)
    p1 = o.add(ONE, q)
    if it is not None:
        it.update({"1+q": p1})
    return o.div(HALF, p1)


def c_nc(q, o=IEEE, it=None):
    """Negative control: C with the + before sqrt replaced by -."""
    q = o.inp(q)
    den = o.sub(o.add(ONE, q), o.sqrt(o.mul(q, o.add(q, TWO))))
    return o.div(ONE, den)


BASE = {"A": c_a, "C": c_c, "D": c_d, "F": c_f, "F2": c_f2, "P": c_p, "NC": c_nc}
HYBRIDS = {"CF": "F", "CF2": "F2", "CD": "D", "CP": "P"}
# Static operation counts, written from the expressions (+ includes -; cmp/sel only for the
# range-switched forms and the guard).
OPS = {
    "A": {"add": 3, "mul": 2, "div": 0, "sqrt": 1},
    "C": {"add": 3, "mul": 1, "div": 1, "sqrt": 1},
    "D": {"add": 3, "mul": 1, "div": 1, "sqrt": 2},
    "F": {"add": 3, "mul": 0, "div": 3, "sqrt": 1},
    "F2": {"add": 3, "mul": 1, "div": 2, "sqrt": 1},
    "P": {"add": 1, "mul": 0, "div": 1, "sqrt": 0},
    "NC": {"add": 3, "mul": 1, "div": 1, "sqrt": 1},
}


def hybrid(name, q, tau, o=IEEE):
    return np.where(q < tau, c_c(q, o), BASE[HYBRIDS[name]](q, o))


def guarded(y, q):
    return np.where(q < 0, np.sqrt(q), y)


# ---------------------------------------------------------------- helpers
def bits_to_f32(lo, hi):
    return np.arange(lo, hi + 1, dtype=np.uint32).view(np.float32)


def ordv(y):
    b = y.view(np.int32).astype(np.int64)
    return np.where(b < 0, -(b & 0x7FFFFFFF), b)


def fbits(x):
    return int(np.array([x], dtype=np.float32).view(np.uint32)[0])


def from_bits(b):
    return np.array([b], dtype=np.uint32).view(np.float32)[0]


def hx(x):
    return f"0x{fbits(x):08x}"


# ---------------------------------------------------------------- oracle (reused, extended to rational q)
def cmp_r(qq, m):
    """Sign of R(qq) - m, exactly (qq >= 0 rational, m rational)."""
    t = 1 + qq - m
    if t < 0:
        return -1
    d = t * t - (qq * qq + 2 * qq)
    return (d > 0) - (d < 0)


def exact_rn(qq, qd):
    """RN(R(qq)) in binary32 for rational qq >= 0 (qd: its binary64 approximation), decided exactly."""
    y = f32(1.0 / ((1.0 + qd) + math.sqrt(qd * qd + 2.0 * qd)))
    for _ in range(8):
        up = np.nextafter(y, f32(np.inf))
        dn = np.nextafter(y, f32(0)) if y > 0 else y
        mhi = (Fr(float(y)) + Fr(float(up))) / 2
        c = cmp_r(qq, mhi)
        if c > 0:
            y = up
            continue
        if c == 0:
            return y if fbits(y) % 2 == 0 else up
        if y > 0:
            mlo = (Fr(float(y)) + Fr(float(dn))) / 2
            c = cmp_r(qq, mlo)
            if c < 0:
                y = dn
                continue
            if c == 0:
                return y if fbits(y) % 2 == 0 else dn
        return y
    raise RuntimeError(f"exact_rn did not converge at q={qd!r}")


def oracle_from(qd, exact_q):
    """(RN(R(q)) float32, binary64 approximation, number of exact resolutions, number of r not
    finite-and-positive). qd: binary64 q; exact_q(i): the exact rational q of input i."""
    r = 1.0 / ((1.0 + qd) + np.sqrt(qd * qd + 2.0 * qd))
    bad = int((~np.isfinite(r) | (r <= 0)).sum())
    y = r.astype(np.float32)
    yd = y.astype(np.float64)
    up = np.nextafter(y, f32(np.inf)).astype(np.float64)
    dn = np.nextafter(y, f32(0)).astype(np.float64)
    tol = r * TOL
    flag = (np.abs(r - (yd + up) / 2) <= tol) | (np.abs(r - (yd + dn) / 2) <= tol)
    idx = np.nonzero(flag)[0]
    for i in idx:
        y[i] = exact_rn(exact_q(i), float(qd[i]))
    return y, r, len(idx), bad


def oracle(q):
    """For binary32 q >= 0 finite."""
    qd = q.astype(np.float64)
    return oracle_from(qd, lambda i: Fr(float(q[i])))


def oracle_rat(k, sm):
    """For q = k / sm, k and sm binary32 (sm > 0), exactly."""
    qd = k.astype(np.float64) / sm.astype(np.float64)
    return oracle_from(qd, lambda i: Fr(float(k[i])) / Fr(float(sm[i])))


# ---------------------------------------------------------------- independent decimal oracle
def rn32_exact(x):
    """(binary32 nearest the rational x > 0, ties to even, subnormals on the 2^-149 grid; the
    fractional position of x on that grid, as a Fraction in [0, 1))."""
    e = x.numerator.bit_length() - x.denominator.bit_length()
    p = Fr(2) ** e
    while p > x:
        e -= 1
        p /= 2
    while p * 2 <= x:
        e += 1
        p *= 2
    ex = max(e, -126)
    scale = Fr(2) ** (23 - ex)
    m = x * scale
    n = m.numerator // m.denominator
    rem = m - n
    if rem > Fr(1, 2) or (rem == Fr(1, 2) and n % 2 == 1):
        n += 1
    v = Fr(n) / scale
    return f32(float(v)), rem, 1 / scale


def decimal_value(qnum, qden=None):
    """R(q) from the ORIGINAL form 1 + q - sqrt(q^2 + 2q) in decimal, with
    100 + 2 log10(max(q, 1)) digits (+ 10 guard digits), as a Fraction."""
    qf = float(qnum) if qden is None else float(qnum) / float(qden)
    prec = 110 + 2 * max(0, math.ceil(math.log10(max(qf, 1.0))))
    getcontext().prec = prec
    qd = Decimal(float(qnum)) if qden is None else Decimal(float(qnum)) / Decimal(float(qden))
    rd = 1 + qd - (qd * qd + 2 * qd).sqrt()
    getcontext().prec = 28
    return Fr(rd)


def decimal_rn(qnum, qden=None):
    """(RN(R(q)) from the decimal value, rounded directly to the binary32 grid; whether the exact
    comparison decided it because R(q) is at or within 10^-80 R(q) of a grid point or midpoint)."""
    rd = decimal_value(qnum, qden)
    y, rem, ulp = rn32_exact(rd)
    near = min(abs(rem), abs(rem - Fr(1, 2)), abs(1 - rem))
    # rem is in grid units: the distance to the nearest grid point or midpoint is near * ulp
    if near * ulp <= rd * Fr(1, 10 ** 80):
        qq = Fr(float(qnum)) if qden is None else Fr(float(qnum)) / Fr(float(qden))
        return exact_rn(qq, float(qq)), True
    return y, False


# ---------------------------------------------------------------- statistics
NBINS = 1024 + 40


def ulp_bin(e):
    b = e.copy()
    big = e >= 1024
    if big.any():
        b[big] = 1014 + np.floor(np.log2(e[big].astype(np.float64))).astype(np.int64)
    return b


def bin_label(b):
    return int(b) if b < 1024 else f"[2^{b - 1014}, 2^{b - 1013})"


class Seg:
    """Statistics of one candidate over one segment, in increasing q."""

    def __init__(self):
        self.n = 0
        self.hist = np.zeros(NBINS, dtype=np.int64)
        self.max_ulp = -1
        self.arg_ulp = None
        self.max_abs = 0.0
        self.max_rel = 0.0
        self.neg = self.zero = self.nan = self.inf = self.mono = 0
        self.first = self.last = None
        self.first_bad = None  # smallest q with distance > 4 or NaN
        self.first_zero = None
        self.mono_at = None  # bits of the FIRST element q_i of the first pair with y(q_i+1) > y(q_i)
        self.last_q = None

    def add(self, q, y, oo, r):
        self.n += len(q)
        isn = np.isnan(y)
        self.nan += int(isn.sum())
        self.inf += int(np.isinf(y).sum())
        self.neg += int((y < 0).sum())
        z = y == 0
        self.zero += int(z.sum())
        e = np.abs(ordv(y) - oo)
        ok = ~isn
        if ok.any():
            eo = e[ok]
            self.hist += np.bincount(ulp_bin(eo), minlength=NBINS)
            i = int(np.argmax(eo))
            if eo[i] > self.max_ulp:
                self.max_ulp, self.arg_ulp = int(eo[i]), fbits(q[ok][i])
            fin = np.isfinite(y)
            if fin.any():
                ab = np.abs(y[fin].astype(np.float64) - r[fin])
                self.max_abs = max(self.max_abs, float(ab.max()))
                self.max_rel = max(self.max_rel, float((ab / r[fin]).max()))
        if self.first_bad is None:
            bad = isn | (e > 4)
            if bad.any():
                self.first_bad = fbits(q[int(np.argmax(bad))])
        if self.first_zero is None and z.any():
            self.first_zero = fbits(q[int(np.argmax(z))])
        yy = y if self.last is None else np.concatenate([[f32(self.last)], y])
        v = yy[1:] > yy[:-1]
        nv = int(v.sum())
        if nv and self.mono_at is None:
            # v[i] compares yy[i] with yy[i + 1]; yy is shifted by one when the previous chunk's
            # last value is prepended, so the pair's first element is q[i] or q[i - 1] (or that
            # previous chunk's last q)
            i = int(np.argmax(v))
            if self.last is None:
                self.mono_at = fbits(q[i])
            else:
                self.mono_at = self.last_q if i == 0 else fbits(q[i - 1])
        self.mono += nv
        if self.first is None:
            self.first = fbits(y[0])
        self.last = float(y[-1])
        self.last_q = fbits(q[-1])

    def to_json(self):
        nz = np.nonzero(self.hist)[0]
        return {"n": self.n, "hist": {int(b): int(self.hist[b]) for b in nz}, "max_ulp": self.max_ulp,
                "arg_ulp": self.arg_ulp, "max_abs": self.max_abs, "max_rel": self.max_rel, "neg": self.neg,
                "zero": self.zero, "nan": self.nan, "inf": self.inf, "mono": self.mono, "mono_at": self.mono_at,
                "first": self.first, "last": fbits(f32(self.last)), "first_bad": self.first_bad,
                "first_zero": self.first_zero}


# ---------------------------------------------------------------- segments and domains
def segments():
    """(name, lo bits, hi bits, domain), increasing; every positive nonzero finite binary32 once."""
    out = [("sub", 0x00000001, 0x007FFFFF, "T")]
    for f in range(1, 255):
        lo, hi = f << 23, (f << 23) + 0x7FFFFF
        if f <= 26:
            dom = "T"
        elif f <= 143:
            dom = "N"
        elif f == 144:
            out.append(("e17=", lo, lo, "N"))
            out.append(("e17", lo + 1, hi, "V1"))
            continue
        elif f <= 188:
            dom = "V1"
        elif f <= 192:
            dom = "V2"
        elif f <= 251:
            dom = "V3"
        else:
            dom = "V4"
        out.append((f"e{f - 127}", lo, hi, dom))
    return out


SEGS = segments()


def domain_range(dom):
    s = [x for x in SEGS if x[3] == dom]
    return s[0][1], s[-1][2]


# ---------------------------------------------------------------- planted candidate errors
def plant_positions(dom):
    lo, hi = domain_range(dom)
    n = hi - lo + 1
    return {"tz": lo + n // 2, "away": lo + n // 3, "mono": lo + (2 * n) // 3}


# ---------------------------------------------------------------- sweep
def sweep(outdir, doms, log):
    os.makedirs(f"{outdir}/segs", exist_ok=True)
    for dom in doms:
        t0 = time.time()
        pp = plant_positions(dom)
        mono_pending = True
        res = {"domain": dom, "segments": [], "plants": {}}
        tot_res = tot_bad_r = 0
        ftz_on = dom in ("T", "V4")
        for name, lo, hi, d in SEGS:
            if d != dom:
                continue
            st = {c: Seg() for c in list(BASE) + ["ORC_tz", "ORC_away", "ORC_mono", "CF@2^20 direct"]}
            fz = {c: Seg() for c in BASE} if ftz_on else {}
            fz_diff = {c: 0 for c in BASE}
            omin = None
            for start in range(lo, hi + 1, CHUNK):
                end = min(hi, start + CHUNK - 1)
                q = bits_to_f32(start, end)
                yo, r, k, badr = oracle(q)
                tot_res += k
                tot_bad_r += badr
                oo = ordv(yo)
                m = float(yo.min())
                omin = m if omin is None else min(omin, m)
                ys = {}
                for c, f in BASE.items():
                    ys[c] = f(q)
                    st[c].add(q, ys[c], oo, r)
                # planted errors on fresh copies of the oracle array
                for key in ("tz", "away"):
                    y = yo.copy()
                    p = pp[key]
                    if start <= p <= end:
                        i = p - start
                        y[i] = np.nextafter(y[i], f32(0) if key == "tz" else f32(np.inf))
                        res["plants"][key] = {"q": hx(q[i]), "oracle": hx(yo[i]), "planted": hx(y[i])}
                    st["ORC_" + key].add(q, y, oo, r)
                y = yo.copy()
                if mono_pending and end >= pp["mono"]:
                    i0 = max(pp["mono"] - start, 1)
                    # strictly below its predecessor; in T the oracle is constant 1 (recorded), so
                    # there an input equal to its predecessor is used (a deviation).
                    cand = (yo[i0:] < yo[i0 - 1:-1]) if dom != "T" else (yo[i0:] <= yo[i0 - 1:-1])
                    if cand.any():
                        i = i0 + int(np.argmax(cand))
                        y[i] = np.nextafter(y[i - 1], f32(np.inf))
                        res["plants"]["mono"] = {"q": hx(q[i]), "pred": hx(yo[i - 1]), "oracle": hx(yo[i]),
                                                 "planted": hx(y[i]), "rule": "<" if dom != "T" else "<="}
                        mono_pending = False
                st["ORC_mono"].add(q, y, oo, r)
                st["CF@2^20 direct"].add(q, np.where(q < TAUS[20], ys["C"], ys["F"]), oo, r)
                if ftz_on:
                    for c, f in BASE.items():
                        yf = f(q, FTZ)
                        fz[c].add(q, yf, oo, r)
                        fz_diff[c] += int((yf.view(np.uint32) != ys[c].view(np.uint32)).sum())
            res["segments"].append({"name": name, "lo": lo, "hi": hi, "oracle_min": omin,
                                    "stats": {c: s.to_json() for c, s in st.items()},
                                    "ftz": {c: s.to_json() for c, s in fz.items()},
                                    "ftz_differs": fz_diff if ftz_on else {}})
        res["exact_resolutions"] = tot_res
        res["oracle_r_not_finite_positive"] = tot_bad_r
        res["seconds"] = time.time() - t0
        with open(f"{outdir}/segs/{dom}.json", "w") as fh:
            json.dump(res, fh)
        log(f"   swept {dom} in {res['seconds']:.0f}s, {tot_res} exact resolutions, r not finite/positive: {tot_bad_r}")


# ---------------------------------------------------------------- assembly
def load_segments(outdir):
    segs = []
    meta = {}
    for dom in DOMAINS:
        p = f"{outdir}/segs/{dom}.json"
        if not os.path.exists(p):
            continue
        d = json.load(open(p))
        meta[dom] = {k: d[k] for k in ("plants", "exact_resolutions", "oracle_r_not_finite_positive", "seconds")}
        for s in d["segments"]:
            s["domain"] = dom
            segs.append(s)
    segs.sort(key=lambda s: s["lo"])
    return segs, meta


def merge(segs, choose, key="stats"):
    """Merge per-segment stats into per-domain stats and the union. choose(seg) -> base name.
    Pairs between consecutive segments are counted with the chosen candidates' values; a pair whose
    two segments use different base candidates is a pair across the threshold."""
    out = {}
    for dom in DOMAINS + ["union"]:
        out[dom] = {"n": 0, "hist": np.zeros(NBINS, dtype=np.int64), "max_ulp": -1, "arg_ulp": None,
                    "max_abs": 0.0, "max_rel": 0.0, "neg": 0, "zero": 0, "nan": 0, "inf": 0, "mono": 0,
                    "mono_cross_tau": 0, "mono_at": [], "first_bad": None, "first_zero": None}
    prev = None
    for s in segs:
        if key not in s or not s[key]:
            prev = None
            continue
        c = choose(s)
        st = s[key][c]
        for dom in (s["domain"], "union"):
            o = out[dom]
            o["n"] += st["n"]
            for b, v in st["hist"].items():
                o["hist"][int(b)] += v
            if st["max_ulp"] > o["max_ulp"]:
                o["max_ulp"], o["arg_ulp"] = st["max_ulp"], st["arg_ulp"]
            o["max_abs"] = max(o["max_abs"], st["max_abs"])
            o["max_rel"] = max(o["max_rel"], st["max_rel"])
            for k in ("neg", "zero", "nan", "inf", "mono"):
                o[k] += st[k]
            if st["mono"] and len(o["mono_at"]) < 5:
                o["mono_at"].append(st["mono_at"])
            if o["first_bad"] is None and st["first_bad"] is not None:
                o["first_bad"] = st["first_bad"]
            if o["first_zero"] is None and st["first_zero"] is not None:
                o["first_zero"] = st["first_zero"]
        if prev is not None and prev["hi"] + 1 == s["lo"]:
            pc = choose(prev)
            y1 = from_bits(prev[key][pc]["last"])
            y2 = from_bits(st["first"])
            if y2 > y1:
                cross = pc != c
                doms = ["union"] + ([s["domain"]] if prev["domain"] == s["domain"] else [])
                for dom in doms:
                    out[dom]["mono_cross_tau" if cross else "mono"] += 1
                    if len(out[dom]["mono_at"]) < 5:
                        out[dom]["mono_at"].append(prev["hi"])  # the pair's first element
        prev = s
    for o in out.values():
        h = o["hist"]
        c = np.cumsum(h)
        tot = int(c[-1]) if len(c) else 0
        for p, nm in ((0.5, "p50"), (0.99, "p99"), (0.9999, "p99.99")):
            o[nm] = bin_label(int(np.searchsorted(c, p * tot))) if tot else None
        o["hist0..4,>4"] = [int(h[i]) for i in range(5)] + [int(h[5:].sum())]
        o["hist_nonzero"] = {str(bin_label(int(b))): int(h[b]) for b in np.nonzero(h)[0]}
        del o["hist"]
        o["arg_ulp_hex"] = None if o["arg_ulp"] is None else f"0x{o['arg_ulp']:08x}"
        o["first_bad_hex"] = None if o["first_bad"] is None else f"0x{o['first_bad']:08x}"
        o["first_zero_hex"] = None if o["first_zero"] is None else f"0x{o['first_zero']:08x}"
    return out


def criteria(m):
    """Validity per domain (T, N, V1-V4), K1/K1s, K2, K3, K4, K5. NaN results make K1 fail (their
    distance is undefined) besides K5."""
    v = {}
    for dom in DOMAINS:
        o = m[dom]
        if o["n"] == 0:
            v[dom] = None
            continue
        k = {
            "K1" if dom != "V4" else "K1s": o["max_ulp"] <= 4 and o["nan"] == 0,
            "K2": o["neg"] == 0,
            "K3": o["zero"] == 0,
            "K4": o["mono"] + o["mono_cross_tau"] == 0,
            "K5": o["nan"] + o["inf"] == 0,
        }
        k["valid"] = all(k.values())
        v[dom] = k
    v["K4 union"] = m["union"]["mono"] + m["union"]["mono_cross_tau"] == 0
    return v


def assemble(outdir, log):
    segs, meta = load_segments(outdir)
    have = sorted({s["domain"] for s in segs}, key=DOMAINS.index)
    res = {"domains_present": have, "sweep_meta": meta}
    # base candidates and the pseudo-candidates (planted controls, direct hybrid)
    names = list(BASE) + ["ORC_tz", "ORC_away", "ORC_mono", "CF@2^20 direct"]
    res["base"] = {}
    for c in names:
        m = merge(segs, lambda s, c=c: c)
        res["base"][c] = {"stats": m, "criteria": criteria(m)}
    # range-switched candidates for every tau
    res["hybrid"] = {}
    for h, other in HYBRIDS.items():
        for e in TAU_EXP:
            lo_tau = fbits(TAUS[e])
            m = merge(segs, lambda s, other=other, lo_tau=lo_tau: "C" if s["lo"] < lo_tau else other)
            res["hybrid"][f"{h}@2^{e}"] = {"stats": m, "criteria": criteria(m)}
    # consistency control: the assembled CF@2^20 must equal the directly evaluated one
    a, d = res["hybrid"]["CF@2^20"]["stats"], res["base"]["CF@2^20 direct"]["stats"]
    keys = ("n", "max_ulp", "neg", "zero", "nan", "inf", "hist0..4,>4", "first_bad")
    res["assembly_control"] = {dom: all(a[dom][k] == d[dom][k] for k in keys)
                               and a[dom]["mono"] + a[dom]["mono_cross_tau"] == d[dom]["mono"] + d[dom]["mono_cross_tau"]
                               for dom in DOMAINS + ["union"]}
    # selection rule
    res["selection"] = {}
    for h in HYBRIDS:
        rows = []
        for e in TAU_EXP:
            cr = res["hybrid"][f"{h}@2^{e}"]["criteria"]
            st = res["hybrid"][f"{h}@2^{e}"]["stats"]
            invalid = [dom for dom in DOMAINS if cr[dom] is not None and not cr[dom]["valid"]]
            ok = not invalid and cr["K4 union"] and all(cr[dom] is not None for dom in DOMAINS)
            rows.append({"tau": e, "qualifies": ok, "invalid_domains": invalid, "K4_union": cr["K4 union"],
                         "max_ulp_T_N_V123": max(st[dom]["max_ulp"] for dom in DOMAINS if dom != "V4"),
                         "max_ulp_V4": st["V4"]["max_ulp"]})
        q = [r for r in rows if r["qualifies"]]
        if q:
            sel = {"tau": q[0]["tau"], "failing": False}
        else:
            best = min(rows, key=lambda r: (len(r["invalid_domains"]) + (0 if r["K4_union"] else 1),
                                            r["max_ulp_T_N_V123"], r["tau"]))
            sel = {"tau": best["tau"], "failing": True}
        res["selection"][h] = {"rows": rows, "selected": sel}
    # FTZ emulation (T and V4)
    res["ftz"] = {}
    for c in BASE:
        m = merge(segs, lambda s, c=c: c, key="ftz")
        diff = {}
        for s in segs:
            if s.get("ftz_differs"):
                diff[s["domain"]] = diff.get(s["domain"], 0) + s["ftz_differs"][c]
        res["ftz"][c] = {"stats": {d: m[d] for d in ("T", "V4")}, "differs_from_gradual": diff}
    for h, other in HYBRIDS.items():
        for e in TAU_EXP:
            lo_tau = fbits(TAUS[e])
            m = merge(segs, lambda s, other=other, lo_tau=lo_tau: "C" if s["lo"] < lo_tau else other, key="ftz")
            res["ftz"][f"{h}@2^{e}"] = {"stats": {d: m[d] for d in ("T", "V4")}}
    # negative controls of the sweep
    nc = {}
    for dom in have:
        pl = meta[dom]["plants"]
        tz, aw, mo = (res["base"][k]["stats"][dom] for k in ("ORC_tz", "ORC_away", "ORC_mono"))
        nc[dom] = {
            "tz: distance 1 at the planted input": tz["max_ulp"] == 1 and tz["hist0..4,>4"][1] == 1
            and pl.get("tz") is not None and f"0x{tz['arg_ulp']:08x}" == pl["tz"]["q"],
            "away: maximum exactly 1": aw["max_ulp"] == 1,
            "mono: exactly 1 violation": mo["mono"] + mo["mono_cross_tau"] == 1 and pl.get("mono") is not None,
            "plants": pl,
        }
    res["negative_controls_sweep"] = nc
    nst = res["base"]["NC"]["stats"].get("N")
    res["NC fails K1 on N"] = None if not nst or nst["n"] == 0 else nst["max_ulp"] > 4
    # reproduction of the earlier study on fixed slices
    band = [s for s in segs if 0x3F800000 <= s["lo"] <= 0x417FFFFF]
    rep = {}
    if len(band) == 4:
        rep["[1,16) max ulp A, C, D"] = [max(s["stats"][c]["max_ulp"] for s in band) for c in "ACD"]
        rep["[1,16) expected"] = [1367, 3, 3]
    zb = [s for s in segs if 0x5F800000 <= s["lo"] <= 0x7E7FFFFF]
    if len(zb) == 62:  # the binades 2^64 .. 2^125
        rep["C zeros on [2^64, 2^126)"] = sum(s["stats"]["C"]["zero"] for s in zb)
        rep["C n on [2^64, 2^126)"] = sum(s["stats"]["C"]["n"] for s in zb)
        rep["expected"] = 520093696
    res["reproduction_from_sweep"] = rep
    log(f"   reproduction from the sweep: {rep}")
    with open(f"{outdir}/assembled.json", "w") as fh:
        json.dump(res, fh, indent=1, default=int)
    log("   assembled")
    return res


# ---------------------------------------------------------------- boundaries
def first_true(pred, lo, hi):
    """Smallest bit pattern b in [lo, hi] with pred(b), assuming pred is monotone; None if none."""
    if not pred(hi):
        return None
    while lo < hi:
        mid = (lo + hi) // 2
        if pred(mid):
            hi = mid
        else:
            lo = mid + 1
    return lo


def inter(c, b):
    it = {}
    q = np.array([b], dtype=np.uint32).view(np.float32)
    y = BASE[c](q, IEEE, it)
    it["result"] = y
    return it


def boundaries(outdir, log):
    res = {"overflow": {}, "zero": {}, "absorption": {}, "monotone_check": {}}
    lo, hi = 0x00000001, 0x7F7FFFFF
    sample = np.arange(lo, hi + 1, 256, dtype=np.uint32).view(np.float32)
    for c in BASE:
        if c == "NC":
            continue
        itall = {}
        BASE[c](sample, IEEE, itall)
        names = list(inter(c, 0x3F800000).keys())
        res["overflow"][c] = {}
        res["zero"][c] = {}
        for nm in names:
            for kind, test in (("inf", np.isinf), ("zero", lambda x: x == 0)):
                pred = lambda b, nm=nm, test=test: bool(test(inter(c, b)[nm])[0])  # noqa: E731
                if pred(lo) and not pred(hi):
                    # true for small q (r = 1/q infinite): the largest q where it still holds
                    b = first_true(lambda b: not pred(b), lo, hi)
                    (res["overflow"] if kind == "inf" else res["zero"])[c][nm + " (below)"] = {
                        "last_q": f"0x{b - 1:08x}", "q": float(from_bits(b - 1)),
                        "note": "holds for every q up to this one (bisection, monotone assumed)"}
                    continue
                b = first_true(pred, lo, hi)
                if b is None:
                    continue
                # verification: the predicate flips once, exhaustively within 2^16 ULPs, and on every
                # 256th binary32 of the positive finite range
                w = bits_to_f32(max(lo, b - 65536), min(hi, b + 65536))
                it = {}
                y = BASE[c](w, IEEE, it)
                it["result"] = y
                v = test(it[nm])
                local = bool((np.diff(v.astype(np.int8)) >= 0).all())
                arr = itall[nm] if nm != "result" else BASE[c](sample)
                vs = test(arr)
                glob = bool((np.diff(vs.astype(np.int8)) >= 0).all())
                (res["overflow"] if kind == "inf" else res["zero"])[c][nm] = {
                    "first_q": f"0x{b:08x}", "q": float(from_bits(b)), "log2_q": math.log2(float(from_bits(b))),
                    "monotone_within_2^16": local, "monotone_on_every_256th": glob}
        log(f"   boundaries {c}")
    # absorption, exhaustively on [2^20, 2^28) and [2^-30, 2^-20) in r
    qa = bits_to_f32(0x49800000, 0x4D7FFFFF)
    for nm, holds in (("1+q == q", np.add(ONE, qa) == qa), ("q+2 == q", np.add(qa, TWO) == qa)):
        first_any = fbits(qa[int(np.argmax(holds))]) if holds.any() else None
        notall = np.nonzero(~holds)[0]
        from_on = fbits(qa[notall[-1] + 1]) if len(notall) and notall[-1] + 1 < len(qa) else None
        res["absorption"][nm] = {"first_q": None if first_any is None else f"0x{first_any:08x}",
                                 "from_q_on_in_range": None if from_on is None else f"0x{from_on:08x}",
                                 "range_checked": "[2^20, 2^28) exhaustive; above, the spacing of q is >= 32"}
    qr = bits_to_f32(0x4A800000, 0x4E7FFFFF)
    r = np.divide(ONE, qr)
    for nm, holds in (("1+r == 1 (r = 1/q)", np.add(ONE, r) == ONE),
                      ("1+u == 1 (u = 2/q)", np.add(ONE, np.divide(TWO, qr)) == ONE),
                      ("1+2*r == 1", np.add(ONE, np.multiply(TWO, r)) == ONE)):
        notall = np.nonzero(~holds)[0]
        from_on = fbits(qr[notall[-1] + 1]) if len(notall) and notall[-1] + 1 < len(qr) else None
        first_any = fbits(qr[int(np.argmax(holds))]) if holds.any() else None
        res["absorption"][nm] = {"first_q": None if first_any is None else f"0x{first_any:08x}",
                                 "from_q_on_in_range": None if from_on is None else f"0x{from_on:08x}",
                                 "range_checked": "[2^22, 2^30) exhaustive; above, 1/q only decreases"}
    # r = 1/q and u = 2/q subnormal
    for nm, fn in (("r=1/q subnormal", lambda b: 0 < np.divide(ONE, from_bits(b)) < MIN_NORMAL),
                   ("u=2/q subnormal", lambda b: 0 < np.divide(TWO, from_bits(b)) < MIN_NORMAL),
                   ("2*r subnormal", lambda b: 0 < np.multiply(TWO, np.divide(ONE, from_bits(b))) < MIN_NORMAL)):
        b = first_true(lambda b: bool(fn(b)), 0x3F800000, hi)
        res["absorption"][nm] = {"first_q": f"0x{b:08x}", "q": float(from_bits(b)), "until": "max finite"}
    # where RN(R(q)) becomes subnormal (oracle)
    b = first_true(lambda b: bool(oracle(np.array([b], dtype=np.uint32).view(np.float32))[0][0] < MIN_NORMAL),
                   0x3F800000, hi)
    res["oracle_subnormal_from"] = f"0x{b:08x}"
    with open(f"{outdir}/boundaries.json", "w") as fh:
        json.dump(res, fh, indent=1)
    log("   boundaries done")
    return res


# ---------------------------------------------------------------- special inputs: Z, X, E1, E2
def all_forms(q):
    """Every candidate on q: base, guarded base, range-switched for every tau and guarded."""
    out = {}
    for c, f in BASE.items():
        out[c] = f(q)
        out[c + "s"] = guarded(out[c], q)
    for h in HYBRIDS:
        for e in TAU_EXP:
            y = hybrid(h, q, TAUS[e])
            out[f"{h}@2^{e}"] = y
            out[f"{h}@2^{e}s"] = guarded(y, q)
    return out


def zx(log):
    res = {"Z": {}, "X": {}}
    z = np.array([0x00000000, 0x80000000], dtype=np.uint32).view(np.float32)
    for c, y in all_forms(z).items():
        res["Z"][c] = {"+0": hx(y[0]), "-0": hx(y[1]), "both exactly 1": bool((y == 1).all())}
    rng = np.random.default_rng(1)
    a = rng.integers(0x80000001, 0xC0000000, size=10 ** 6, dtype=np.uint64).astype(np.uint32)
    b = rng.integers(0xC0000000, 0xC8000001, size=10 ** 6, dtype=np.uint64).astype(np.uint32)
    sets = {"+inf": np.array([0x7F800000], dtype=np.uint32), "-inf": np.array([0xFF800000], dtype=np.uint32),
            "NaN payloads": np.array([0x7FC00000, 0xFFC00000, 0x7F800001, 0x7FFFFFFF, 0xFFFFFFFF], dtype=np.uint32),
            "(-2, 0) sample": a, "[-2^17, -2] sample": b,
            "{-2^17-ulp, -max}": np.array([0xC8000001, 0xFF7FFFFF], dtype=np.uint32)}
    for nm, bits in sets.items():
        q = bits.view(np.float32)
        res["X"][nm] = {}
        for c, y in all_forms(q).items():
            yb = y.view(np.uint32)
            res["X"][nm][c] = {"n": len(q), "nan": int(np.isnan(y).sum()), "+0": int((yb == 0).sum()),
                               "neg": int((y < 0).sum()), "one": int((y == 1).sum()),
                               "other": int((~np.isnan(y) & (y != 1) & (yb != 0) & ~(y < 0)).sum()),
                               "example": hx(y[0])}
    k6 = {}
    for c in res["Z"]:
        k6[c] = (res["Z"][c]["both exactly 1"]
                 and res["X"]["+inf"][c]["+0"] == 1
                 and res["X"]["NaN payloads"][c]["nan"] == 5
                 and all(res["X"][s][c]["nan"] == res["X"][s][c]["n"]
                         for s in ("-inf", "(-2, 0) sample", "[-2^17, -2] sample", "{-2^17-ulp, -max}")))
    res["K6"] = k6
    log("   Z and X done")
    return res


def gen_e():
    """The pg_body samples, seed 2: E1 (physical) then E2 (extreme) and E2's four listed inputs."""
    rng = np.random.default_rng(2)
    n = 10 ** 6
    k1 = rng.random(n, dtype=np.float32) * f32(10)
    s1 = np.exp(rng.uniform(math.log(1e-5), math.log(10), n)).astype(np.float32)
    lmax = math.log2(float(FMAX))
    k2 = np.minimum(np.exp2(rng.uniform(-126, lmax, n)), float(FMAX)).astype(np.float32)
    s2 = np.minimum(np.exp2(rng.uniform(-149, lmax, n)), float(FMAX)).astype(np.float32)
    s2 = np.maximum(s2, f32(2.0 ** -149))
    k2 = np.maximum(k2, MIN_NORMAL)
    k2 = np.concatenate([k2, np.full(4, FMAX, dtype=np.float32)])
    s2 = np.concatenate([s2, np.array([2.0 ** -149, L1E4, 1.0, FMAX], dtype=np.float32)])
    return (k1, s1), (k2, s2)


def q_of(k, s):
    sm = np.where(s < L1E4, L1E4, s)
    return k / sm, sm


def e_stats(q, y, yo, r):
    st = Seg()
    st.add(q, y, ordv(yo), r)
    j = st.to_json()
    h = st.hist
    j["hist0..4,>4"] = [int(h[i]) for i in range(5)] + [int(h[5:].sum())]
    c = np.cumsum(h)
    for p, nm in ((0.5, "p50"), (0.99, "p99"), (0.9999, "p99.99")):
        j[nm] = bin_label(int(np.searchsorted(c, p * c[-1]))) if c[-1] else None
    for k in ("hist", "first", "last", "mono", "mono_at", "first_zero"):
        j.pop(k)
    return j


def sample_e(name, k, s, log, ftz=False):
    q, sm = q_of(k, s)
    yo_real, r_real, nres, badr = oracle_rat(k, sm)
    fin = np.isfinite(q)
    res = {"n": len(q), "exact_resolutions": nres, "oracle_r_not_finite_positive": badr,
           "q_inf": int((~fin).sum()), "q_zero": int((q == 0).sum()),
           "q_subnormal": int(((q > 0) & (q < MIN_NORMAL)).sum()),
           "q range": [float(q[fin].min()), float(q[fin].max())],
           "real q max": float((k.astype(np.float64) / sm.astype(np.float64)).max())}
    # oracle of the rounded q (reflectance step only); RN(R(+inf)) = +0
    qf = np.where(fin, q, f32(0))
    yo_q, r_q, _, _ = oracle(qf)
    yo_q = np.where(fin, yo_q, f32(0))
    r_q = np.where(fin, r_q, 0.0)
    dq = np.abs(ordv(yo_q) - ordv(yo_real))
    res["q-step loss: ulp distance RN(R(q_f32)) vs RN(R(q_real))"] = {
        "max": int(dq.max()), "n>0": int((dq > 0).sum()), "n>4": int((dq > 4).sum()),
        "at_q_inf": int(((~fin) & (dq > 4)).sum())}
    res["end_to_end"] = {}
    res["reflectance_step (finite q)"] = {}
    forms = all_forms(q)
    for c, y in forms.items():
        if c.endswith("s") or c == "NC":
            continue
        res["end_to_end"][c] = e_stats(q, y, yo_real, r_real)
        res["reflectance_step (finite q)"][c] = e_stats(q[fin], y[fin], yo_q[fin], r_q[fin])
    if ftz:
        res["ftz"] = {}
        for c, f in BASE.items():
            if c == "NC":
                continue
            yz = f(q, FTZ)
            res["ftz"][c] = {"differs_from_gradual": int((yz.view(np.uint32) != forms[c].view(np.uint32)).sum()),
                             "end_to_end": e_stats(q, yz, yo_real, r_real)}
        for h, other in HYBRIDS.items():
            for e in TAU_EXP:
                yz = np.where(q < TAUS[e], c_c(q, FTZ), BASE[other](q, FTZ))
                res["ftz"][f"{h}@2^{e}"] = {
                    "differs_from_gradual": int((yz.view(np.uint32) != forms[f"{h}@2^{e}"].view(np.uint32)).sum()),
                    "end_to_end": e_stats(q, yz, yo_real, r_real)}
    log(f"   {name} done")
    return res


def special(outdir, log):
    res = zx(log)
    (k1, s1), (k2, s2) = gen_e()
    res["E1"] = sample_e("E1", k1, s1, log)
    res["E2"] = sample_e("E2", k2, s2, log, ftz=True)
    # E2's four listed inputs
    q, sm = q_of(k2[-4:], s2[-4:])
    yo, r, _, _ = oracle_rat(k2[-4:], sm)
    rows = []
    for i in range(4):
        row = {"k": hx(k2[-4 + i]), "s": hx(s2[-4 + i]), "q": hx(q[i]),
               "real q": float(k2[-4 + i]) / float(sm[i]), "oracle(real q)": hx(yo[i])}
        for c, y in all_forms(q[i:i + 1]).items():
            if not c.endswith("s"):
                row[c] = hx(y[0])
        rows.append(row)
    res["E2 listed"] = rows
    # the known counterexample of the earlier study (not part of E1)
    k, s = np.array([9.350367546081543], dtype=np.float32), np.array([2.733606015681289e-05], dtype=np.float32)
    q, _ = q_of(k, s)
    res["pg_body counterexample"] = {"q": hx(q[0]), "A": float(c_a(q)[0]), "C": hx(c_c(q)[0]),
                                     "A == -0.0078125": bool(c_a(q)[0] == f32(-0.0078125))}
    with open(f"{outdir}/special.json", "w") as fh:
        json.dump(res, fh, indent=1, default=int)
    return res


# ---------------------------------------------------------------- negative controls without the sweep
def controls(outdir, log):
    res = {}
    k, s = np.array([9.350367546081543], dtype=np.float32), np.array([2.733606015681289e-05], dtype=np.float32)
    q, _ = q_of(k, s)
    res["A pg_body counterexample"] = {"value": float(c_a(q)[0]), "ok": bool(c_a(q)[0] == f32(-0.0078125))}
    # [1, 16): A, C, D maximum ULP distance; NC on the same band (must fail grossly)
    mx = {c: 0 for c in ("A", "C", "D", "NC")}
    for start in range(0x3F800000, 0x41800000, CHUNK):
        qq = bits_to_f32(start, start + CHUNK - 1)
        yo, _, _, _ = oracle(qq)
        oo = ordv(yo)
        for c in mx:
            y = BASE[c](qq)
            e = np.abs(ordv(y) - oo)
            e = np.where(np.isnan(y), 2 ** 40, e)
            mx[c] = max(mx[c], int(e.max()))
    res["[1,16) max ulp"] = mx
    res["[1,16) expected A, C, D"] = [1367, 3, 3]
    res["[1,16) ok"] = [mx["A"], mx["C"], mx["D"]] == [1367, 3, 3]
    z = n = 0
    for start in range(0x5F800000, 0x7E800000, CHUNK):
        qq = bits_to_f32(start, min(0x7E7FFFFF, start + CHUNK - 1))
        y = c_c(qq)
        z += int((y == 0).sum())
        n += len(qq)
    res["C zeros on [2^64, 2^126)"] = {"zeros": z, "n": n, "ok": z == 520093696 == n}
    with open(f"{outdir}/controls.json", "w") as fh:
        json.dump(res, fh, indent=1)
    log(f"   controls: {json.dumps(res)}")
    return res


# ---------------------------------------------------------------- applicability check
def decimal_batch(qs, yo, rat=None):
    bad, exact, rows = 0, 0, []
    for i in range(len(qs)):
        if rat is None:
            y, ex = decimal_rn(qs[i])
        else:
            y, ex = decimal_rn(rat[0][i], rat[1][i])
        exact += ex
        if fbits(y) != fbits(yo[i]):
            bad += 1
            if len(rows) < 10:
                rows.append({"q": hx(qs[i]), "decimal": hx(y), "oracle": hx(yo[i])})
    return {"n": len(qs), "disagree": bad, "decided_exactly": exact, "examples": rows}


def check(outdir, log, extra_q=None):
    res = {}
    rng = np.random.default_rng(5)
    # step 1: the binary64 approximation on the extremes of every domain
    ext = np.array([0x00000001, 0x007FFFFF, 0x0D800000, 0x48000000, 0x5E800000, 0x5F7FFFFF, 0x7E000000, 0x7F7FFFFF],
                   dtype=np.uint32).view(np.float32)
    qd = ext.astype(np.float64)
    r = 1.0 / ((1.0 + qd) + np.sqrt(qd * qd + 2.0 * qd))
    res["step1 r finite and positive at the domain extremes"] = bool((np.isfinite(r) & (r > 0)).all())
    res["step1 r at max"] = float(r[-1])
    for dom in DOMAINS:
        lo, hi = domain_range(dom)
        bits = rng.integers(lo, hi + 1, size=10 ** 4, dtype=np.uint64).astype(np.uint32)
        q = bits.view(np.float32)
        yo, _, _, _ = oracle(q)
        res[dom] = decimal_batch(q, yo)
        if dom == "N":
            # planted oracle error: one input given a value one ULP off; must disagree
            i = 5
            wrong = yo.copy()
            wrong[i] = np.nextafter(wrong[i], f32(np.inf))
            pl = decimal_batch(q[i:i + 1], wrong[i:i + 1])
            res["planted oracle error"] = {"q": hx(q[i]), "detected": pl["disagree"] == 1}
        log(f"   decimal {dom}: {res[dom]['disagree']} disagree")
    (_, _), (k2, s2) = gen_e()
    idx = np.random.default_rng(6).choice(len(k2), 10 ** 4, replace=False)
    k, s = k2[idx], s2[idx]
    _, sm = q_of(k, s)
    yo, _, _, _ = oracle_rat(k, sm)
    res["E2 (real q)"] = decimal_batch(k / sm, yo, rat=(k, sm))
    log(f"   decimal E2: {res['E2 (real q)']['disagree']} disagree")
    with open(f"{outdir}/check.json", "w") as fh:
        json.dump(res, fh, indent=1)
    return res


def check_printed(outdir, log):
    """Decimal cross-check on every input printed in the tables (assembled.json, boundaries.json)."""
    qs = set()
    a = json.load(open(f"{outdir}/assembled.json"))
    for grp in ("base", "hybrid"):
        for c, v in a[grp].items():
            for dom, o in v["stats"].items():
                for key in ("arg_ulp", "first_bad", "first_zero"):
                    if o.get(key) is not None:
                        qs.add(o[key])
    b = json.load(open(f"{outdir}/boundaries.json"))
    for grp in ("overflow", "zero"):
        for c, per in b[grp].items():
            for nm, v in per.items():
                x = int(v.get("first_q") or v["last_q"], 16)
                qs.update([x, x - 1])
    for nm, v in b["absorption"].items():
        for key in ("first_q", "from_q_on_in_range"):
            if v.get(key):
                qs.add(int(v[key], 16))
    qs = sorted(x for x in qs if 0 < x < 0x7F800000)
    q = np.array(qs, dtype=np.uint32).view(np.float32)
    yo, _, _, _ = oracle(q)
    res = decimal_batch(q, yo)
    with open(f"{outdir}/check-printed.json", "w") as fh:
        json.dump(res, fh, indent=1)
    log(f"   decimal printed inputs: {res}")


# ---------------------------------------------------------------- vectors for Rust and lavapipe
TAG = {"Z": 0, "T": 1, "N": 2, "V1": 3, "V2": 4, "V3": 5, "V4": 6, "X": 7}
COLS = ["A", "C", "D", "F", "F2", "P", "NC", "Cs", "Ds", "Fs", "F2s", "Ps"]


def tag_of(bits):
    t = np.full(len(bits), TAG["X"], dtype=np.uint32)
    t[(bits == 0) | (bits == 0x80000000)] = TAG["Z"]
    for dom in DOMAINS:
        lo, hi = domain_range(dom)
        t[(bits >= lo) & (bits <= hi)] = TAG[dom]
    return t


def vector_inputs(outdir):
    parts = []
    for dom in DOMAINS:
        lo, hi = domain_range(dom)
        parts.append(np.arange(lo, hi + 1, 4096, dtype=np.uint64))
    b = json.load(open(f"{outdir}/boundaries.json"))
    centres = set()
    for grp in ("overflow", "zero"):
        for per in b[grp].values():
            for v in per.values():
                centres.add(int(v.get("first_q") or v["last_q"], 16))
    for v in b["absorption"].values():
        for key in ("first_q", "from_q_on_in_range"):
            if v.get(key):
                centres.add(int(v[key], 16))
    centres.update(fbits(t) for t in TAUS.values())
    for c in sorted(centres):
        parts.append(np.arange(max(1, c - 4096), min(0x7F7FFFFF, c + 4096) + 1, dtype=np.uint64))
    dom_bits = np.unique(np.concatenate(parts)).astype(np.uint32)
    rng = np.random.default_rng(1)
    a = rng.integers(0x80000001, 0xC0000000, size=10 ** 6, dtype=np.uint64).astype(np.uint32)
    bb = rng.integers(0xC0000000, 0xC8000001, size=10 ** 6, dtype=np.uint64).astype(np.uint32)
    x = np.concatenate([np.array([0, 0x80000000, 0x7F800000, 0xFF800000, 0x7FC00000, 0xFFC00000, 0x7F800001,
                                  0x7FFFFFFF, 0xFFFFFFFF, 0xC8000001, 0xFF7FFFFF], dtype=np.uint32), a, bb])
    return dom_bits, x, sorted(centres)


def vectors(outdir, path, part, log):
    """part "dom": the domain rows (every 4096th, and +-4096 ULPs around each boundary and tau),
    Z and the special inputs of X; part "x": the two negative samples of X; part "e": the pg_body
    samples into path + ".e". Written in parts because of the disk space available."""
    if part == "e":
        (k1, s1), (k2, s2) = gen_e()
        k, s = np.concatenate([k1, k2]), np.concatenate([s1, s2])
        qe, _ = q_of(k, s)
        ecols = [k.view(np.uint32), s.view(np.uint32), qe.view(np.uint32)]
        ecols += [BASE[c](qe).view(np.uint32) for c in ("A", "C", "D", "F", "F2", "P")]
        np.stack(ecols, axis=1).astype("<u4").tofile(path + ".e")
        log(f"   pg_body vectors: {len(k)} rows")
        return
    dom_bits, x, centres = vector_inputs(outdir)
    bits = np.concatenate([dom_bits, x[:11]]) if part == "dom" else x[11:]
    q = bits.view(np.float32)
    cols = [bits, tag_of(bits)]
    for c in COLS:
        f = BASE[c.rstrip("s")]
        y = f(q) if not c.endswith("s") else guarded(f(q), q)
        cols.append(y.view(np.uint32))
    arr = np.stack(cols, axis=1).astype("<u4")
    arr.tofile(path)
    meta = {"part": part, "rows": int(arr.shape[0]), "words_per_row": int(arr.shape[1]),
            "columns": ["q", "tag"] + COLS, "tags": TAG, "domain_rows": int(len(dom_bits)), "x_rows": int(len(x)),
            "centres (+-4096 ULPs)": [f"0x{c:08x}" for c in centres],
            "per tag": {k: int((arr[:, 1] == v).sum()) for k, v in TAG.items()}}
    with open(f"{outdir}/vectors-{part}.json", "w") as fh:
        json.dump(meta, fh, indent=1)
    log(f"   vectors: {meta['rows']} rows")


# ---------------------------------------------------------------- analysis of the Rust / lavapipe diffs
def crosscheck(outdir, vpath, dpath, kind, part, log):
    """dpath: little-endian u32 records (row, column id, value, reference) written by
    tests/km_large_q.rs (kind cpu) or tests/km_large_q_gpu.rs (kind gpu)."""
    v = np.fromfile(vpath, dtype="<u4").reshape(-1, 2 + len(COLS))
    d = np.fromfile(dpath, dtype="<u4").reshape(-1, 4) if os.path.getsize(dpath) else np.zeros((0, 4), np.uint32)
    names = column_names()
    inv_tag = {t: k for k, t in TAG.items()}
    res = {"kind": kind, "part": part, "rows": int(len(v)), "value-difference records": int(len(d)),
           "per column and domain": {}}
    cp = dpath + ".counts"
    if os.path.exists(cp):
        res["counts (value, NaN payload) per column and domain"] = [ln.split("\t")[1:] for ln in
                                                                     open(cp).read().splitlines()]
    if len(d):
        a, b = d[:, 2].view(np.float32), d[:, 3].view(np.float32)
        kind_of = np.where(a == 0, np.where((b != 0) & (np.abs(b) < MIN_NORMAL), 1, 2),
                           np.where(np.isnan(a), 3, np.where(np.isnan(b), 4, 0)))
        kn = ["value", "flushed-to-zero", "zero-vs-other", "NaN-vs-number", "number-vs-NaN"]
        tags = v[d[:, 0], 1]
        for col in np.unique(d[:, 1]):
            for t in np.unique(tags[d[:, 1] == col]):
                m = (d[:, 1] == col) & (tags == t)
                idx = np.nonzero(m)[0]
                ul = np.abs(ordv(a[m]) - ordv(b[m]))
                res["per column and domain"].setdefault(names[col], {})[inv_tag[int(t)]] = {
                    "n": int(m.sum()),
                    "kinds": {kn[i]: int((kind_of[m] == i).sum()) for i in range(5) if (kind_of[m] == i).any()},
                    "max ulp between them (numbers)": int(ul[np.isfinite(a[m]) & np.isfinite(b[m])].max())
                    if (np.isfinite(a[m]) & np.isfinite(b[m])).any() else None,
                    "examples": [{"q": f"0x{int(v[d[i, 0], 0]):08x}", "got": f"0x{int(d[i, 2]):08x}",
                                  "reference": f"0x{int(d[i, 3]):08x}"} for i in idx[:5]]}
    if kind == "gpu":
        # the GPU's base columns: numpy's (equal to Rust's where the cpu crosscheck found no difference)
        # with the GPU's differing values substituted
        g = v.copy()
        for j in range(len(COLS)):
            m = d[:, 1] == j
            g[d[m, 0], 2 + j] = d[m, 2]
        res["unselected branch non-finite (GPU base values)"] = unselected_counts(g)
        res["oracle"] = {}
        for dom in ("T", "N", "V1", "V2", "V3", "V4"):
            m = g[:, 1] == TAG[dom]
            if not m.any():
                continue
            q = g[m, 0].view(np.float32)
            yo, r, _, _ = oracle(q)
            res["oracle"][dom] = {}
            for j, c in enumerate(COLS[:7]):
                st = e_stats(q, g[m, 2 + j].view(np.float32), yo, r)
                res["oracle"][dom][c] = {k: st[k] for k in ("n", "max_ulp", "arg_ulp", "zero", "nan", "inf", "neg",
                                                            "hist0..4,>4")}
    with open(f"{outdir}/crosscheck-{kind}-{part}.json", "w") as fh:
        json.dump(res, fh, indent=1, default=int)
    log(f"   crosscheck {kind} {part}: {res['value-difference records']} value-difference records")


def column_names():
    """The column ids of the Rust tests: the 12 COLS, then per range-switched candidate and tau the
    if form, the select form, and the guarded if and select forms, then the two probes (GPU only)."""
    names = list(COLS)
    for h in HYBRIDS:
        for e in TAU_EXP:
            for form in ("if", "select", "if guarded", "select guarded"):
                names.append(f"{h}@2^{e} {form}")
    names += ["probe q*2", "probe q*0.5"]
    return names


def unselected(outdir, vpath, part, log):
    """For every vector input and range-switched candidate, whether the branch NOT selected is
    infinite or NaN (IEEE values; numpy's base columns)."""
    v = np.fromfile(vpath, dtype="<u4").reshape(-1, 2 + len(COLS))
    with open(f"{outdir}/unselected-{part}.json", "w") as fh:
        json.dump(unselected_counts(v), fh, indent=1)
    log("   unselected-branch analysis done")


def unselected_counts(v):
    q = v[:, 0].view(np.float32)
    inv_tag = {t: k for k, t in TAG.items()}
    res = {}
    for h, other in HYBRIDS.items():
        c = v[:, 2 + COLS.index("C")].view(np.float32)
        x = v[:, 2 + COLS.index(other)].view(np.float32)
        for e in TAU_EXP:
            sel = q < TAUS[e]
            un = np.where(sel, x, c)
            bad = ~np.isfinite(un)
            per = {}
            for t in np.unique(v[:, 1]):
                m = v[:, 1] == t
                per[inv_tag[int(t)]] = {"inf": int((np.isinf(un) & m).sum()), "nan": int((np.isnan(un) & m).sum()),
                                        "n": int(m.sum())}
            res[f"{h}@2^{e}"] = {"total_nonfinite": int(bad.sum()), "per_domain": per}
    return res


def f_vs_f2(outdir, log):
    """Supplementary (not pre-registered): are F and F2 bitwise identical on every positive finite
    binary32?"""
    diff, first = 0, None
    for start in range(0x00000001, 0x7F800000, 1 << 24):
        q = bits_to_f32(start, min(0x7F7FFFFF, start + (1 << 24) - 1))
        m = c_f(q).view(np.uint32) != c_f2(q).view(np.uint32)
        diff += int(m.sum())
        if first is None and m.any():
            first = hx(q[np.argmax(m)])
    res = {"differ": diff, "first": first, "inputs": 0x7F7FFFFF}
    with open(f"{outdir}/f-vs-f2.json", "w") as fh:
        json.dump(res, fh)
    log(f"   F vs F2: {res}")


def gpu_a_factored(outdir, vpath, dpath, part, log):
    """Supplementary (not pre-registered): is lavapipe's A, on every vector row, equal to the
    factored form (1 + q) - sqrt(q*(q + 2)) (NaN equal to NaN)?"""
    v = np.fromfile(vpath, dtype="<u4").reshape(-1, 2 + len(COLS))
    d = np.fromfile(dpath, dtype="<u4").reshape(-1, 4)
    g = v[:, 2].copy()
    m = d[:, 1] == 0
    g[d[m, 0]] = d[m, 2]
    q = v[:, 0].view(np.float32)
    fac = ((ONE + q) - np.sqrt(q * (q + TWO))).view(np.uint32)
    same = (fac == g) | (np.isnan(fac.view(np.float32)) & np.isnan(g.view(np.float32)))
    res = {"rows": int(len(q)), "gpu A differs from numpy A": int(m.sum()),
           "gpu A equals the factored form": int(same.sum()),
           "gpu A differs from the factored form": int((~same).sum())}
    with open(f"{outdir}/gpu-a-factored-{part}.json", "w") as fh:
        json.dump(res, fh)
    log(f"   GPU A vs factored form ({part}): {res}")


def main():
    outdir = sys.argv[1]
    phase = sys.argv[2]
    os.makedirs(outdir, exist_ok=True)
    logf = open(f"{outdir}/measure-{phase}.log", "a")

    def log(msg):
        print(msg, flush=True)
        logf.write(msg + "\n")
        logf.flush()

    t0 = time.time()
    log(f"== {phase} {' '.join(sys.argv[3:])} | numpy {np.__version__}, python {sys.version.split()[0]}")
    if phase == "controls":
        controls(outdir, log)
    elif phase == "check":
        check(outdir, log)
    elif phase == "sweep":
        sweep(outdir, sys.argv[3:] or DOMAINS, log)
    elif phase == "boundaries":
        boundaries(outdir, log)
    elif phase == "special":
        special(outdir, log)
    elif phase == "assemble":
        assemble(outdir, log)
    elif phase == "check-printed":
        check_printed(outdir, log)
    elif phase == "vectors":
        vectors(outdir, sys.argv[3], sys.argv[4], log)
    elif phase == "unselected":
        unselected(outdir, sys.argv[3], sys.argv[4], log)
    elif phase == "crosscheck":
        crosscheck(outdir, sys.argv[3], sys.argv[4], sys.argv[5], sys.argv[6], log)
    elif phase == "f-vs-f2":
        f_vs_f2(outdir, log)
    elif phase == "gpu-a-factored":
        gpu_a_factored(outdir, sys.argv[3], sys.argv[4], sys.argv[5], log)
    else:
        raise SystemExit(f"unknown phase {phase}")
    log(f"   {phase} finished in {time.time() - t0:.0f}s")


if __name__ == "__main__":
    main()
