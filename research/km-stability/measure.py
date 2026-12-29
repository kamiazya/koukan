"""Measurement of binary32 realisations of the Kubelka-Munk reflectance R(q) = 1 + q - sqrt(q^2 + 2q).

Definitions, domains and criteria: docs/research/km-stability-preregistration.md. Results:
docs/research/km-stability.md.

Binary32 arithmetic is numpy float32 (one rounding per ufunc, correctly rounded sqrt, no FMA).
The oracle RN(R(q)) is a binary64 approximation of the rationalised form, rounded to binary32;
inputs whose approximation lies within a relative 2^-44 of a binary32 midpoint are decided
exactly with fractions.Fraction: for m <= 1 + q, R(q) >= m iff (1 + q - m)^2 >= q^2 + 2q.

Usage:
  python3 -I measure.py OUTDIR                 # every measurement (single thread, minutes)
  python3 -I measure.py OUTDIR --vectors FILE  # also write the Rust cross-check vectors
  python3 -I measure.py OUTDIR --gpu FILE      # analyse a lavapipe dump (tests/km_stable_gpu.rs)
"""
import json
import math
import sys
import time
from decimal import Decimal, getcontext
from fractions import Fraction as Fr

import numpy as np

np.seterr(all="ignore")
f32 = np.float32
ONE, TWO, TAU = f32(1), f32(2), f32(1 / 64)
TOL = 2.0 ** -44


# ---------------------------------------------------------------- candidates (binary32)
def cand_a(q):
    return (ONE + q) - np.sqrt(q * q + TWO * q)


def cand_b(q):
    return ONE / ((ONE + q) + np.sqrt(q * q + TWO * q))


def cand_c(q):
    return ONE / ((ONE + q) + np.sqrt(q * (q + TWO)))


def cand_d(q):
    return ONE / ((ONE + q) + np.sqrt(q) * np.sqrt(q + TWO))


def cand_e(q):
    return np.where(q < TAU, cand_a(q), cand_b(q))


def neg_control(q):
    # B with the + of the denominator flipped: must fail C1.
    return ONE / ((ONE + q) - np.sqrt(q * q + TWO * q))


CANDS = {"A": cand_a, "B": cand_b, "C": cand_c, "D": cand_d, "E": cand_e, "NC": neg_control}


def guarded(f):
    """The stable function: sqrt(q) (NaN) for q < 0, otherwise f(q)."""
    return lambda q: np.where(q < 0, np.sqrt(q), f(q))


STABLE = {"Bs": guarded(cand_b), "Cs": guarded(cand_c), "Ds": guarded(cand_d)}


# ---------------------------------------------------------------- helpers
def bits_to_f32(lo, hi):
    """Every binary32 with bit pattern in [lo, hi] (both nonnegative-sign patterns), increasing."""
    return np.arange(lo, hi + 1, dtype=np.uint32).view(np.float32)


def ordv(y):
    b = y.view(np.int32).astype(np.int64)
    return np.where(b < 0, -(b & 0x7FFFFFFF), b)


def fbits(x):
    return int(np.array([x], dtype=np.float32).view(np.uint32)[0])


def from_bits(b):
    return np.array([b], dtype=np.uint32).view(np.float32)[0]


def cmp_r(qq, ww, m):
    """Sign of R(qq) * ww - m, exactly (qq >= 0, ww > 0 rationals, m rational)."""
    m = m / ww
    t = 1 + qq - m
    if t < 0:
        return -1
    d = t * t - (qq * qq + 2 * qq)
    return (d > 0) - (d < 0)


def exact_rn(qf, wf=1.0):
    """RN(R(q) * w) in binary32 for binary32 q >= 0 finite and w > 0, decided exactly."""
    qq, ww = Fr(float(qf)), Fr(float(wf))
    qd = float(qf)
    y = f32((1.0 / ((1.0 + qd) + math.sqrt(qd * qd + 2.0 * qd))) * float(wf))
    for _ in range(8):
        up = np.nextafter(y, f32(np.inf))
        dn = np.nextafter(y, f32(0)) if y > 0 else y
        mhi = (Fr(float(y)) + Fr(float(up))) / 2
        c = cmp_r(qq, ww, mhi)
        if c > 0:
            y = up
            continue
        if c == 0:
            return y if fbits(y) % 2 == 0 else up
        if y > 0:
            mlo = (Fr(float(y)) + Fr(float(dn))) / 2
            c = cmp_r(qq, ww, mlo)
            if c < 0:
                y = dn
                continue
            if c == 0:
                return y if fbits(y) % 2 == 0 else dn
        return y
    raise RuntimeError(f"exact_rn did not converge at q={qd!r}")


def oracle(q, w=None):
    """(RN(R(q) * w) as float32, the binary64 approximation, number of exact resolutions)."""
    qd = q.astype(np.float64)
    r = 1.0 / ((1.0 + qd) + np.sqrt(qd * qd + 2.0 * qd))
    if w is not None:
        r = r * w.astype(np.float64)
    y = r.astype(np.float32)
    yd = y.astype(np.float64)
    up = np.nextafter(y, f32(np.inf)).astype(np.float64)
    dn = np.nextafter(y, f32(0)).astype(np.float64)
    tol = r * TOL
    flag = (np.abs(r - (yd + up) / 2) <= tol) | (np.abs(r - (yd + dn) / 2) <= tol)
    idx = np.nonzero(flag)[0]
    for i in idx:
        y[i] = exact_rn(q[i], 1.0 if w is None else w[i])
    return y, r, len(idx)


def srgb(x):
    """IEC 61966-2-1 encoding of x in [0, 1] (binary64)."""
    return np.where(x <= 0.0031308, 12.92 * x, 1.055 * np.power(np.maximum(x, 0.0031308), 1 / 2.4) - 0.055)


def colour(y):
    """(sRGB before clamping with the odd extension, sRGB after clamping, the 8-bit code)."""
    yd = y.astype(np.float64)
    ok = np.isfinite(yd)
    a = np.where(ok, np.abs(yd), 0.0)
    un = np.sign(yd) * srgb(np.minimum(a, 1.0))
    big = a > 1
    un = np.where(big, np.sign(yd) * (1.055 * np.power(np.where(big, a, 1.0), 1 / 2.4) - 0.055), un)
    cl = np.where(yd < 0, 0.0, np.where(yd > 1, srgb(np.ones(1))[0], un))
    code = np.floor(255.0 * cl + 0.5)
    return un, cl, code


def real_colour(r):
    """The colour of the real value r > 0 (binary64), as `colour` computes it for a result."""
    return colour(r)


# ---------------------------------------------------------------- statistics
NBINS = 1024 + 40


def ulp_bin(e):
    lg = np.floor(np.log2(np.maximum(e, 1))).astype(np.int64)
    return np.where(e < 1024, e, 1024 + lg - 10)


def bin_label(b):
    return str(b) if b < 1024 else f"[2^{b - 1024 + 10}, 2^{b - 1024 + 11})"


class Stat:
    def __init__(self):
        self.n = 0
        self.hist = np.zeros(NBINS, dtype=np.int64)
        self.max_ulp = 0
        self.arg_ulp = None
        self.max_abs = 0.0
        self.max_rel = 0.0
        self.neg = self.zero = self.nan = self.inf = 0
        self.mono = 0
        self.diff_a = 0
        self.s_un = self.s_cl = 0.0
        self.code_bad = self.code_max = self.code_vs_a = 0
        self.sub = 0

    def add(self, q, y, yo, r, ya=None, codes=None, code_a=None):
        self.n += len(q)
        fin = np.isfinite(y)
        self.nan += int(np.isnan(y).sum())
        self.inf += int(np.isinf(y).sum())
        self.neg += int((y < 0).sum())
        self.zero += int((y == 0).sum())
        e = np.abs(ordv(y) - ordv(yo))
        e = np.where(fin, e, -1)
        good = e >= 0
        if good.any():
            self.hist += np.bincount(ulp_bin(e[good]), minlength=NBINS)
            i = int(np.argmax(e))
            if e[i] > self.max_ulp:
                self.max_ulp, self.arg_ulp = int(e[i]), float(q[i])
            ab = np.abs(y[good].astype(np.float64) - r[good])
            self.max_abs = max(self.max_abs, float(ab.max()))
            self.max_rel = max(self.max_rel, float((ab / r[good]).max()))
        if ya is not None:
            self.diff_a += int((y.view(np.uint32) != ya.view(np.uint32)).sum())
        if codes is not None:
            un, cl, code = colour(y)
            oun, ocl, ocode = codes
            m = fin
            if m.any():
                self.s_un = max(self.s_un, float(np.abs(un - oun)[m].max()))
                self.s_cl = max(self.s_cl, float(np.abs(cl - ocl)[m].max()))
                dc = np.abs(code - ocode)
                self.code_bad += int((dc[m] > 0).sum())
                self.code_max = max(self.code_max, int(dc[m].max()))
            if code_a is not None:
                self.code_vs_a += int((code != code_a).sum())

    def pct(self, p):
        if self.hist.sum() == 0:
            return None
        c = np.cumsum(self.hist)
        b = int(np.searchsorted(c, p * c[-1]))
        return bin_label(b)

    def row(self):
        return {
            "n": self.n, "max_ulp": self.max_ulp, "at_q": self.arg_ulp, "p50": self.pct(0.5),
            "p99": self.pct(0.99), "max_abs": self.max_abs, "max_rel": self.max_rel, "neg": self.neg,
            "zero": self.zero, "nan": self.nan, "inf": self.inf, "mono": self.mono, "diff_vs_A": self.diff_a,
            "srgb_unclamped": self.s_un, "srgb_clamped": self.s_cl, "code_vs_oracle": self.code_bad,
            "code_max": self.code_max, "code_vs_A": self.code_vs_a,
        }


def fmt_table(title, stats, keys):
    lines = [f"\n== {title} =="]
    for band, per in stats.items():
        lines.append(f"-- {band}")
        for c, s in per.items():
            r = s.row()
            lines.append(f"  {c:3s} " + "  ".join(f"{k}={r[k]!r}" if not isinstance(r[k], float) else f"{k}={r[k]:.4g}" for k in keys))
    return "\n".join(lines)


# ---------------------------------------------------------------- domains
N_BANDS = [
    ("[0, 2^-20)", 0x00000000, 0x357FFFFF),
    ("[2^-20, 1/64)", 0x35800000, 0x3C7FFFFF),
    ("[1/64, 1)", 0x3C800000, 0x3F7FFFFF),
    ("[1, 16)", 0x3F800000, 0x417FFFFF),
    ("[16, 128)", 0x41800000, 0x42FFFFFF),
    ("[128, 2^17]", 0x43000000, 0x48000000),
]
V_BANDS = [
    ("(2^17, 2^64)", 0x48000001, 0x5F7FFFFF),
    ("[2^64, 2^126)", 0x5F800000, 0x7E7FFFFF),
    ("[2^126, max]", 0x7E800000, 0x7F7FFFFF),
]
CHUNK = 1 << 22
KEYS_N = ["n", "max_ulp", "at_q", "p50", "p99", "max_abs", "max_rel", "neg", "zero", "nan", "inf", "mono", "diff_vs_A",
          "srgb_unclamped", "srgb_clamped", "code_vs_oracle", "code_max", "code_vs_A"]
KEYS_V = ["n", "max_ulp", "at_q", "neg", "zero", "nan", "inf", "mono", "diff_vs_A"]


def sweep(bands, with_colour, log):
    stats = {b[0]: {c: Stat() for c in CANDS} for b in bands}
    prev = {c: None for c in CANDS}
    resolved = 0
    subnormal = {}
    for name, lo, hi in bands:
        t0 = time.time()
        sub = 0
        for start in range(lo, hi + 1, CHUNK):
            q = bits_to_f32(start, min(hi, start + CHUNK - 1))
            yo, r, k = oracle(q)
            resolved += k
            sub += int((yo < f32(2.0 ** -126)).sum())
            codes = real_colour(r) if with_colour else None
            ya = cand_a(q)
            code_a = colour(ya)[2] if with_colour else None
            for c, f in CANDS.items():
                y = ya if c == "A" else f(q)
                s = stats[name][c]
                s.add(q, y, yo, r, ya, codes, code_a)
                yy = y if prev[c] is None else np.concatenate([[prev[c]], y])
                s.mono += int((yy[1:] > yy[:-1]).sum())
                prev[c] = y[-1]
        subnormal[name] = sub
        log(f"   swept {name} ({hi - lo + 1} values) in {time.time() - t0:.0f}s")
    return stats, resolved, subnormal


def special_rows():
    xs = [0.0, -0.0, np.inf, -np.inf, np.nan, -1e-45, -1e-7, -1.0, -2.0, -3.0, -1e20, 1e-45, 2.0 ** 17,
          2.0 ** 64, 1.8446743e19, 2.0 ** 125, 2.0 ** 126, 2.0 ** 127, 3.4028235e38]
    q = np.array(xs, dtype=np.float32)
    rows = []
    for i, x in enumerate(q):
        row = {"q": float(x)}
        for c, f in {**CANDS, **STABLE}.items():
            row[c] = float(f(q[i:i + 1])[0])
        if np.isfinite(x) and x >= 0:
            row["oracle"] = float(exact_rn(x))
        rows.append(row)
    return rows


def x_region(rng, log):
    """Out of the physical domain: q < 0 (samples and specials), NaN, -0."""
    a = rng.integers(0x80000001, 0xC0000000, size=1 << 20, dtype=np.uint64).astype(np.uint32)  # (-2, 0)
    b = rng.integers(0xC0000000, 0xC8000001, size=1 << 20, dtype=np.uint64).astype(np.uint32)  # [-2^17, -2]
    nans = np.array([0x7FC00000, 0xFFC00000, 0x7F800001, 0x7FFFFFFF, 0xFFFFFFFF], dtype=np.uint32)
    sets = {"(-2, 0) sample": a, "[-2^17, -2] sample": b,
            "{-2, -2^17, -max, -inf}": np.array([0xC0000000, 0xC8000000, 0xFF7FFFFF, 0xFF800000], dtype=np.uint32),
            "NaN payloads": nans, "-0": np.array([0x80000000], dtype=np.uint32)}
    out = {}
    for name, bits in sets.items():
        q = bits.view(np.float32)
        out[name] = {}
        for c, f in {**CANDS, **STABLE}.items():
            y = f(q)
            out[name][c] = {"nan": int(np.isnan(y).sum()), "neg": int((y < 0).sum()),
                            "one": int((y == 1).sum()), "other": int((~np.isnan(y) & ~(y < 0) & ~(y == 1)).sum()),
                            "n": len(q)}
    log("   swept X")
    return out


def decimal_check(rng, log):
    """Independent cross-check against the ORIGINAL form in decimal, and a planted wrong value."""
    bits = np.concatenate([rng.integers(0, 0x48000001, size=10000, dtype=np.uint64),
                           rng.integers(0x3F800000, 0x48000001, size=10000, dtype=np.uint64)]).astype(np.uint32)
    q = bits.view(np.float32)
    yo, _, _ = oracle(q)
    bad = undecided = 0

    def agrees(qf, y):
        qd = Decimal(float(qf))
        getcontext().prec = 100 + 2 * max(0, qd.adjusted())
        rd = Fr(1 + qd - (qd * qd + 2 * qd).sqrt())
        getcontext().prec = 28
        up, dn = np.nextafter(y, f32(np.inf)), np.nextafter(y, f32(0))
        mhi, mlo = (Fr(float(y)) + Fr(float(up))) / 2, (Fr(float(y)) + Fr(float(dn))) / 2
        eps = rd * Fr(1, 10 ** 80)
        if abs(rd - mhi) <= eps or abs(rd - mlo) <= eps:
            return None
        return mlo < rd < mhi

    for i in range(len(q)):
        a = agrees(q[i], yo[i])
        if a is None:
            undecided += 1
        elif not a:
            bad += 1
    planted = agrees(q[5], np.nextafter(yo[5], f32(np.inf)))
    log(f"   decimal cross-check: {len(q)} inputs, {bad} disagree, {undecided} undecided; planted wrong value detected: {planted is False}")
    return {"n": len(q), "disagree": bad, "undecided": undecided, "planted_detected": planted is False}


def maxf(a, b):
    return np.where(a < b, b, a)


L005, L995, L1E4 = f32(0.005), f32(0.995), f32(1e-4)


def ks32(r):
    c = np.where(L995 < r, L995, np.where(r < L005, L005, r))
    u = ONE - c
    return (u * u) / (TWO * c)


def e2e(rng, log):
    res = {}
    # pg_body
    n = 10 ** 6
    k = rng.random(n, dtype=np.float32) * f32(10)
    s = np.exp(rng.uniform(math.log(1e-5), math.log(10), n)).astype(np.float32)
    k = np.concatenate([k, np.array([9.350367546081543], dtype=np.float32)])
    s = np.concatenate([s, np.array([2.733606015681289e-05], dtype=np.float32)])
    q = k / np.where(s < L1E4, L1E4, s)
    yo, r, _ = oracle(q)
    codes = real_colour(r)
    ya = cand_a(q)
    code_a = colour(ya)[2]
    st = {}
    for c, f in CANDS.items():
        st[c] = Stat()
        st[c].add(q, f(q), yo, r, ya, codes, code_a)
    res["pg_body"] = {c: s.row() for c, s in st.items()}
    res["pg_body_counterexample"] = {"q": float(q[-1]), "A": float(ya[-1]), "B": float(cand_b(q[-1:])[0]),
                                     "C": float(cand_c(q[-1:])[0]), "oracle": float(yo[-1]), "real": float(r[-1])}
    log("   e2e pg_body done")
    # pg_km channel r
    n = 10 ** 5
    a = rng.random((3, n), dtype=np.float32) * f32(4)
    b = rng.random((3, n), dtype=np.float32) * f32(4)
    t = rng.random(n, dtype=np.float32)
    a[:, : n // 2] /= f32(4)
    b[:, : n // 2] /= f32(4)
    w = maxf(ONE, maxf(maxf(maxf(a[0], a[1]), maxf(a[2], b[0])), maxf(b[1], b[2])))
    kk = ks32(a[0] / w) * (ONE - t) + ks32(b[0] / w) * t
    yo, r, _ = oracle(kk, w)
    codes = real_colour(r)
    ya = cand_a(kk) * w
    code_a = colour(ya)[2]
    st = {}
    for c, f in CANDS.items():
        st[c] = Stat()
        st[c].add(kk, f(kk) * w, yo, r, ya, codes, code_a)
    res["pg_km_r"] = {c: s.row() for c, s in st.items()}
    log("   e2e pg_km done")
    return res


def criteria(nstats):
    out = {}
    s_bands = ["[0, 2^-20)", "[2^-20, 1/64)"]
    a_small = max(nstats[b]["A"].max_ulp for b in s_bands)
    for c in CANDS:
        per = [nstats[b][c] for b in nstats]
        mx = max(s.max_ulp for s in per)
        small = max(nstats[b][c].max_ulp for b in s_bands)
        out[c] = {
            "C1 max ulp <= 4 on N": (mx, mx <= 4),
            "C2 no negative on N": (sum(s.neg for s in per), sum(s.neg for s in per) == 0),
            "C3 no zero on N": (sum(s.zero for s in per), sum(s.zero for s in per) == 0),
            "C4 monotone on N": (sum(s.mono for s in per), sum(s.mono for s in per) == 0),
            "C5 S max ulp <= A's + 1": ((small, a_small), small <= a_small + 1),
            "C6 no NaN/inf on N": (sum(s.nan + s.inf for s in per), sum(s.nan + s.inf for s in per) == 0),
        }
        out[c]["all"] = all(v[1] for v in out[c].values())
    return out


def write_vectors(path):
    rng = np.random.default_rng(1717)
    bits = list(rng.integers(0, 0x48000001, size=1500, dtype=np.uint64)) + \
        list(rng.integers(0x3F800000, 0x7F800000, size=500, dtype=np.uint64))
    q = np.array(bits, dtype=np.uint32).view(np.float32)
    lines = ["# q, then the bits of A, B, C, D, E, Bs, Cs, Ds (research/km-stability/measure.py --vectors)"]
    for i in range(len(q)):
        qi = q[i:i + 1]
        vals = [cand_a(qi), cand_b(qi), cand_c(qi), cand_d(qi), cand_e(qi), STABLE["Bs"](qi), STABLE["Cs"](qi), STABLE["Ds"](qi)]
        lines.append(" ".join(f"{fbits(v[0]):08x}" for v in [qi] + vals))
    with open(path, "w") as fh:
        fh.write("\n".join(lines) + "\n")


def gpu_analyse(path, log):
    """A dump of tests/km_stable_gpu.rs: per input five little-endian words q, GPU B, GPU C, CPU B, CPU C."""
    v = np.fromfile(path, dtype="<u4").reshape(-1, 5)
    q = v[:, 0].view(np.float32)
    out = {}
    # The grid of N comes first; the last 11 inputs are the exceptional values.
    fin = np.zeros(len(q), dtype=bool)
    fin[:-11] = True
    assert bool((q[fin] >= 0).all() and (q[fin] <= f32(2.0 ** 17)).all() and (np.diff(q[fin]) > 0).all())
    yo, r, _ = oracle(q[fin])
    for j, name in ((1, "gpu B"), (2, "gpu C")):
        g, cpu = v[:, j].view(np.float32), v[:, j + 2].view(np.float32)
        s = Stat()
        s.add(q[fin], g[fin], yo, r)
        mono = int((g[fin][1:] > g[fin][:-1]).sum())
        out[name] = {"n_N": int(fin.sum()), "max_ulp": s.max_ulp, "at_q": s.arg_ulp, "p99": s.pct(0.99),
                     "neg": s.neg, "zero": s.zero, "nan": s.nan, "mono_adjacent_samples": mono,
                     "differs_from_cpu_N": int((v[fin, j] != v[fin, j + 2]).sum()),
                     "differs_from_cpu_all": int((v[:, j] != v[:, j + 2]).sum()), "n_all": len(q)}
    out["exceptional (q, gpu B, gpu C, cpu B, cpu C)"] = [
        [float(x) for x in row.view(np.float32)] for row in v[-11:]]
    log(f"   gpu: {json.dumps(out)}")
    return out


def main():
    outdir = sys.argv[1]
    t0 = time.time()
    logf = open(f"{outdir}/measure.log", "w")

    def log(msg):
        print(msg, flush=True)
        logf.write(msg + "\n")
        logf.flush()

    if "--vectors" in sys.argv:
        write_vectors(sys.argv[sys.argv.index("--vectors") + 1])
        log("vectors written")
        return
    if "--gpu" in sys.argv:
        res = gpu_analyse(sys.argv[sys.argv.index("--gpu") + 1], log)
        with open(f"{outdir}/gpu.json", "w") as fh:
            json.dump(res, fh, indent=1)
        return
    log(f"numpy {np.__version__}, python {sys.version.split()[0]}")
    rng = np.random.default_rng(17)
    res = {"specials": special_rows()}
    res["decimal_check"] = decimal_check(rng, log)
    res["X"] = x_region(rng, log)
    res["e2e"] = e2e(rng, log)
    nstats, nres, nsub = sweep(N_BANDS, True, log)
    log(fmt_table("N", nstats, KEYS_N))
    vstats, vres, vsub = sweep(V_BANDS, False, log)
    log(fmt_table("V", vstats, KEYS_V))
    res["N"] = {b: {c: s.row() for c, s in per.items()} for b, per in nstats.items()}
    res["V"] = {b: {c: s.row() for c, s in per.items()} for b, per in vstats.items()}
    res["V_subnormal_oracle"] = vsub
    res["N_subnormal_oracle"] = nsub
    res["exact_resolutions"] = {"N": nres, "V": vres}
    res["criteria"] = criteria(nstats)
    log("\n== criteria ==")
    for c, v in res["criteria"].items():
        log(f"  {c}: {v}")
    res["seconds"] = time.time() - t0
    with open(f"{outdir}/results.json", "w") as fh:
        json.dump(res, fh, indent=1, default=str)
    log(f"done in {res['seconds']:.0f}s")


if __name__ == "__main__":
    main()
