//! The full `pg_body` path `(k, s)` for the candidates A, C and CF at τ = 2^24
//! (research/km-large-q/full-path-prereg.md, results in research/km-large-q/full-path-results.md).
//! Written by hand; research code, not used by any generated function or default.
//!
//! `q = k / (s < 1e-4 ? 1e-4 : s)` in f32, then the reflectance of `q` (tests/common/km_large_q.rs),
//! against `RN(R(k / s'))` over the reals: a binary64 approximation decided exactly (integer
//! arithmetic) near a binary32 midpoint. The sweeps are ignored by default and run with
//! `KM_FULL_PATH_OUT=FILE cargo test --release --test km_full_path -- --ignored --nocapture
//! --test-threads 1`; `KM_FULL_PATH_SETS` (comma separated) restricts the sets,
//! `KM_FULL_PATH_SAMPLE=FILE` writes the inputs for the independent decimal check
//! (research/km-large-q/full_path.py), `KM_FULL_PATH_E=FILE` names the E1/E2 vectors of
//! `measure.py vectors FILE e` for the compatibility count.

use koukan_evident_rng::pigment::pg_body;
use std::cmp::Ordering;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering as AO};
use std::sync::Mutex;

#[path = "common/km_large_q.rs"]
mod km;

use km::*;

const L_BITS: u32 = 0x38d1_b717;
const TOL: f64 = 1.0 / (1u64 << 44) as f64;
const THREADS: usize = 3;
const CHUNK: u64 = 1 << 20;
const SAMPLE_MASK: u64 = (1 << 18) - 1;
const TAU24: f32 = 16_777_216.0;

fn s_eff(s: f32) -> f32 {
    if s < 1e-4 {
        1e-4
    } else {
        s
    }
}

// ---------------------------------------------------------------- exact comparison

/// Non-negative integers, little-endian 64-bit limbs, no leading zero limb.
type Big = Vec<u64>;

fn trim(mut a: Big) -> Big {
    while a.last() == Some(&0) {
        a.pop();
    }
    a
}

fn big(x: u64) -> Big {
    trim(vec![x])
}

fn big_mul(a: &Big, b: &Big) -> Big {
    let mut r = vec![0u64; a.len() + b.len() + 1];
    for (i, &x) in a.iter().enumerate() {
        let mut carry = 0u128;
        for (j, &y) in b.iter().enumerate() {
            let t = u128::from(r[i + j]) + u128::from(x) * u128::from(y) + carry;
            r[i + j] = t as u64;
            carry = t >> 64;
        }
        r[i + b.len()] = carry as u64;
    }
    trim(r)
}

fn big_shl(a: &Big, n: u32) -> Big {
    let w = (n / 64) as usize;
    let b = n % 64;
    let mut r = vec![0u64; a.len() + w + 1];
    for (i, &x) in a.iter().enumerate() {
        r[i + w] |= x << b;
        if b > 0 {
            r[i + w + 1] |= x >> (64 - b);
        }
    }
    trim(r)
}

/// `a - b` for `a >= b`.
fn big_sub(a: &Big, b: &Big) -> Big {
    let mut r = a.clone();
    let mut borrow = 0u64;
    for i in 0..r.len() {
        let y = b.get(i).copied().unwrap_or(0);
        let (t, o1) = r[i].overflowing_sub(y);
        let (t, o2) = t.overflowing_sub(borrow);
        r[i] = t;
        borrow = u64::from(o1 || o2);
    }
    assert_eq!(borrow, 0, "big_sub underflow");
    trim(r)
}

fn big_cmp(a: &Big, b: &Big) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

/// `x = m 2^e` with integer `m` (finite x >= 0).
fn f32_parts(x: f32) -> (u64, i32) {
    let b = x.to_bits();
    let e = ((b >> 23) & 0xff) as i32;
    let f = u64::from(b & 0x7f_ffff);
    if e == 0 {
        (f, -149)
    } else {
        (f | 1 << 23, e - 150)
    }
}

fn f64_parts(x: f64) -> (u64, i32) {
    let b = x.to_bits();
    let e = ((b >> 52) & 0x7ff) as i32;
    let f = b & ((1 << 52) - 1);
    if e == 0 {
        (f, -1074)
    } else {
        (f | 1 << 52, e - 1075)
    }
}

/// The sign of `R(k / sp) - m`, exactly, for finite `k > 0`, finite `sp > 0` and `m > 0`:
/// for `m <= 1`, `R(q) >= m` iff `(1 - m)^2 sp >= 2 k m`; for `m >= 1`, `R(q) < 1 <= m`.
fn cmp_exact(k: f32, sp: f32, m: f64) -> Ordering {
    if m >= 1.0 {
        return Ordering::Less;
    }
    let (mm, em) = f64_parts(m);
    assert!(em < 0);
    let d = big_sub(&big_shl(&big(1), (-em) as u32), &big(mm));
    let (ms, es) = f32_parts(sp);
    let (mk, ek) = f32_parts(k);
    let lhs = big_mul(&big_mul(&d, &d), &big(ms));
    let le = 2 * em + es;
    let rhs = big_mul(&big(mk), &big(mm));
    let re = ek + em + 1;
    let c = le.min(re);
    big_cmp(&big_shl(&lhs, (le - c) as u32), &big_shl(&rhs, (re - c) as u32))
}

// ---------------------------------------------------------------- reference

fn approx(q: f64) -> f64 {
    1.0 / ((1.0 + q) + (q * (q + 2.0)).sqrt())
}

fn even(a: f32, b: f32) -> f32 {
    if a.to_bits() % 2 == 0 {
        a
    } else {
        b
    }
}

/// `(RN(R(k / sp)), decided exactly)` for `k >= 0` (or -0) and `sp > 0`, not both infinite.
fn reference(k: f32, sp: f32) -> (f32, bool) {
    if k == 0.0 || sp == f32::INFINITY {
        return (1.0, false);
    }
    if k == f32::INFINITY {
        return (0.0, false);
    }
    let r = approx(f64::from(k) / f64::from(sp));
    let y = r as f32;
    let tol = r * TOL;
    let up = y.next_up();
    let dn = y.next_down();
    let mh = (f64::from(y) + f64::from(up)) * 0.5;
    let ml = (f64::from(y) + f64::from(dn)) * 0.5;
    if (r - mh).abs() <= tol {
        let v = match cmp_exact(k, sp, mh) {
            Ordering::Greater => up,
            Ordering::Less => y,
            Ordering::Equal => even(y, up),
        };
        return (v, true);
    }
    if (r - ml).abs() <= tol {
        let v = match cmp_exact(k, sp, ml) {
            Ordering::Greater => y,
            Ordering::Less => dn,
            Ordering::Equal => even(dn, y),
        };
        return (v, true);
    }
    (y, false)
}

fn ordv(x: f32) -> i64 {
    let b = x.to_bits();
    if b & 0x8000_0000 != 0 {
        -i64::from(b & 0x7fff_ffff)
    } else {
        i64::from(b)
    }
}

fn dist(a: f32, b: f32) -> u64 {
    (ordv(a) - ordv(b)).unsigned_abs()
}

/// Histogram bin: 0..=8 exactly, then 9 + floor(log2 d) - 3.
fn bin(d: u64) -> usize {
    if d <= 8 {
        d as usize
    } else {
        9 + (63 - d.leading_zeros() as usize) - 3
    }
}

const NB: usize = 41;

fn bin_label(b: usize) -> String {
    if b <= 8 {
        b.to_string()
    } else {
        format!("[2^{},2^{})", b - 6, b - 5)
    }
}

// ---------------------------------------------------------------- candidates

const NCAND: usize = 7;
const NAMES: [&str; NCAND] = ["A", "C", "CF if", "CF select", "ref", "ref+1ulp (control)", "ref swapped (control)"];

fn cf_if(q: f32) -> f32 {
    hybrid_if(q, TAU24, refl_f)
}

fn cf_select(q: f32) -> f32 {
    hybrid_select(q, TAU24, refl_f)
}

// ---------------------------------------------------------------- statistics

#[derive(Clone)]
struct Cand {
    hist_e: [u64; NB],
    max_e: u64,
    at_e: (u32, u32),
    max_e_fin: u64,
    at_e_fin: (u32, u32),
    hist_r: [u64; NB],
    max_r: u64,
    at_r: (u32, u32),
    nan: u64,
    neg: u64,
    zero_fin: u64,
    mono: u64,
    mono_at: Option<(u32, u32)>,
}

impl Cand {
    fn new() -> Self {
        Cand {
            hist_e: [0; NB],
            max_e: 0,
            at_e: (0, 0),
            max_e_fin: 0,
            at_e_fin: (0, 0),
            hist_r: [0; NB],
            max_r: 0,
            at_r: (0, 0),
            nan: 0,
            neg: 0,
            zero_fin: 0,
            mono: 0,
            mono_at: None,
        }
    }

    fn merge(&mut self, o: &Cand) {
        for i in 0..NB {
            self.hist_e[i] += o.hist_e[i];
            self.hist_r[i] += o.hist_r[i];
        }
        if o.max_e > self.max_e {
            self.max_e = o.max_e;
            self.at_e = o.at_e;
        }
        if o.max_e_fin > self.max_e_fin {
            self.max_e_fin = o.max_e_fin;
            self.at_e_fin = o.at_e_fin;
        }
        if o.max_r > self.max_r {
            self.max_r = o.max_r;
            self.at_r = o.at_r;
        }
        self.nan += o.nan;
        self.neg += o.neg;
        self.zero_fin += o.zero_fin;
        self.mono += o.mono;
        if self.mono_at.is_none() {
            self.mono_at = o.mono_at;
        }
    }
}

#[derive(Clone)]
struct Glob {
    n: u64,
    excluded: u64,
    q_zero: u64,
    q_sub: u64,
    q_inf: u64,
    q_ge24: u64,
    q_ge64: u64,
    exact: u64,
    hist_q: [u64; NB],
    max_q: u64,
    at_q: (u32, u32),
    max_q_sub: u64,
    prop_n: u64,
    max_ratio: f64,
    max_ratio_kappa: f64,
    at_ratio_kappa: (u32, u32),
    max_rel_q: f64,
    prop_viol: u64,
    prop_viol_at: Option<(u32, u32)>,
    inf_threshold_mismatch: u64,
    inf_c_nonzero: u64,
    inf_cf_nonzero: u64,
    inf_a_not_nan: u64,
    inf_max_r: f64,
    pg_body_mismatch: u64,
    cf_if_ne_select: u64,
    arm_f_nan_pred: u64,
    arm_f_nan_unpred: u64,
    arm_c_nan: u64,
    win_mono: [u64; NCAND],
}

impl Glob {
    fn new() -> Self {
        Glob {
            n: 0,
            excluded: 0,
            q_zero: 0,
            q_sub: 0,
            q_inf: 0,
            q_ge24: 0,
            q_ge64: 0,
            exact: 0,
            hist_q: [0; NB],
            max_q: 0,
            at_q: (0, 0),
            max_q_sub: 0,
            prop_n: 0,
            max_ratio: 0.0,
            max_ratio_kappa: 0.0,
            at_ratio_kappa: (0, 0),
            max_rel_q: 0.0,
            prop_viol: 0,
            prop_viol_at: None,
            inf_threshold_mismatch: 0,
            inf_c_nonzero: 0,
            inf_cf_nonzero: 0,
            inf_a_not_nan: 0,
            inf_max_r: 0.0,
            pg_body_mismatch: 0,
            cf_if_ne_select: 0,
            arm_f_nan_pred: 0,
            arm_f_nan_unpred: 0,
            arm_c_nan: 0,
            win_mono: [0; NCAND],
        }
    }

    fn merge(&mut self, o: &Glob) {
        self.n += o.n;
        self.excluded += o.excluded;
        self.q_zero += o.q_zero;
        self.q_sub += o.q_sub;
        self.q_inf += o.q_inf;
        self.q_ge24 += o.q_ge24;
        self.q_ge64 += o.q_ge64;
        self.exact += o.exact;
        for i in 0..NB {
            self.hist_q[i] += o.hist_q[i];
        }
        if o.max_q > self.max_q {
            self.max_q = o.max_q;
            self.at_q = o.at_q;
        }
        self.max_q_sub = self.max_q_sub.max(o.max_q_sub);
        self.prop_n += o.prop_n;
        self.max_ratio = self.max_ratio.max(o.max_ratio);
        if o.max_ratio_kappa > self.max_ratio_kappa {
            self.max_ratio_kappa = o.max_ratio_kappa;
            self.at_ratio_kappa = o.at_ratio_kappa;
        }
        self.max_rel_q = self.max_rel_q.max(o.max_rel_q);
        self.prop_viol += o.prop_viol;
        if self.prop_viol_at.is_none() {
            self.prop_viol_at = o.prop_viol_at;
        }
        self.inf_threshold_mismatch += o.inf_threshold_mismatch;
        self.inf_c_nonzero += o.inf_c_nonzero;
        self.inf_cf_nonzero += o.inf_cf_nonzero;
        self.inf_a_not_nan += o.inf_a_not_nan;
        self.inf_max_r = self.inf_max_r.max(o.inf_max_r);
        self.pg_body_mismatch += o.pg_body_mismatch;
        self.cf_if_ne_select += o.cf_if_ne_select;
        self.arm_f_nan_pred += o.arm_f_nan_pred;
        self.arm_f_nan_unpred += o.arm_f_nan_unpred;
        self.arm_c_nan += o.arm_c_nan;
        for i in 0..NCAND {
            self.win_mono[i] += o.win_mono[i];
        }
    }
}

/// Monotone direction of a walk: as the index grows, the result must not increase (`Dec`) or
/// not decrease (`Inc`).
#[derive(Clone, Copy, PartialEq)]
enum Dir {
    Dec,
    Inc,
    None,
}

fn violates(dir: Dir, prev: f32, next: f32) -> bool {
    match dir {
        Dir::Dec => next > prev,
        Dir::Inc => next < prev,
        Dir::None => false,
    }
}

struct ChunkOut {
    g: Glob,
    c: Vec<Cand>,
    first: [Option<(f32, (u32, u32))>; NCAND],
    last: [Option<f32>; NCAND],
    sample: Vec<(u8, u32, u32, u32)>,
}

/// Planted controls (on one walk only): the reference moved one ULP toward zero at `one`, and
/// the reference of `swap` and `swap + 1` exchanged.
#[derive(Clone, Copy)]
struct Plant {
    one: u64,
    swap: u64,
}

/// A deterministic 64-bit hash (SplitMix64 finaliser) of a seed and an index.
fn hash(seed: u64, i: u64) -> u64 {
    let mut z = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ i.wrapping_mul(0xd1b5_4a32_d192_ed03);
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Evaluates one input and adds it to the chunk's statistics; returns the results per candidate
/// (None if the input is excluded).
#[allow(clippy::too_many_arguments)]
fn eval_one(
    set: u8,
    k: f32,
    s: f32,
    idx: u64,
    plant: Option<Plant>,
    swap_vals: Option<(f32, f32)>,
    g: &mut Glob,
    c: &mut [Cand],
    sample: &mut Vec<(u8, u32, u32, u32)>,
) -> Option<[f32; NCAND]> {
    let sp = s_eff(s);
    let q = k / sp;
    if q.is_nan() {
        g.excluded += 1;
        return None;
    }
    g.n += 1;
    let at = (k.to_bits(), s.to_bits());
    let (e, ex) = reference(k, sp);
    if ex {
        g.exact += 1;
        if sample.len() < 4096 {
            sample.push((b'X', k.to_bits(), s.to_bits(), e.to_bits()));
        }
    }
    if hash(21 + u64::from(set), idx) & SAMPLE_MASK == 0 {
        sample.push((b'S', k.to_bits(), s.to_bits(), e.to_bits()));
    }
    // the reflectance-step reference and the q step
    let fin = q.is_finite();
    let real_inf = k == f32::INFINITY;
    let qa = f64::from(q);
    let (kd, sd) = (f64::from(k), f64::from(sp));
    let err = if fin && !real_inf && sp.is_finite() { qa * sd - kd } else { 0.0 };
    let eq = if !fin {
        0.0
    } else if err == 0.0 {
        e
    } else {
        reference(q, 1.0).0
    };
    if q == 0.0 {
        g.q_zero += 1;
    } else if q < f32::MIN_POSITIVE {
        g.q_sub += 1;
    }
    if !fin {
        g.q_inf += 1;
    }
    if q >= TAU24 {
        g.q_ge24 += 1;
    }
    if q >= 18_446_744_073_709_551_616.0 {
        g.q_ge64 += 1;
    }
    let dq = dist(eq, e);
    if fin && q >= f32::MIN_POSITIVE {
        g.hist_q[bin(dq)] += 1;
        if dq > g.max_q {
            g.max_q = dq;
            g.at_q = at;
        }
        if err != 0.0 {
            // propagation: rho_q = (q_f32 - q_real) / q_real = err / k exactly up to one rounding
            let b = kd / sd;
            let rho_q = err / kd;
            let sa = (qa * (qa + 2.0)).sqrt();
            let sb = (b * (b + 2.0)).sqrt();
            let da = 1.0 + qa + sa;
            let rho_r = (-err / sd) * (1.0 + (qa + b + 2.0) / (sa + sb)) / da;
            let m = qa.max(b);
            let kappa = (m / (m + 2.0)).sqrt();
            let ratio = rho_r.abs() / rho_q.abs();
            g.prop_n += 1;
            g.max_ratio = g.max_ratio.max(ratio);
            if ratio / kappa > g.max_ratio_kappa {
                g.max_ratio_kappa = ratio / kappa;
                g.at_ratio_kappa = at;
            }
            g.max_rel_q = g.max_rel_q.max(rho_q.abs());
            if rho_r.abs() > kappa * rho_q.abs() * (1.0 + 1.0 / (1u64 << 20) as f64) {
                g.prop_viol += 1;
                if g.prop_viol_at.is_none() {
                    g.prop_viol_at = Some(at);
                }
            }
        }
    } else if fin {
        g.max_q_sub = g.max_q_sub.max(dq);
    }
    // candidates
    let a = refl_a(q);
    if pg_body(k, s).to_bits() != a.to_bits() && !(a.is_nan() && pg_body(k, s).is_nan()) {
        g.pg_body_mismatch += 1;
    }
    let cc = refl_c(q);
    let ci = cf_if(q);
    let cs = cf_select(q);
    if ci.to_bits() != cs.to_bits() {
        g.cf_if_ne_select += 1;
    }
    // arms of the select form
    let arm_f = refl_f(q);
    if arm_f.is_nan() {
        if q.to_bits() & 0x7fff_ffff <= 0x0020_0000 {
            g.arm_f_nan_pred += 1;
        } else {
            g.arm_f_nan_unpred += 1;
        }
    }
    if cc.is_nan() {
        g.arm_c_nan += 1;
    }
    if !fin {
        // overflow: q = +inf
        if cc.to_bits() != 0 {
            g.inf_c_nonzero += 1;
        }
        if ci.to_bits() != 0 || cs.to_bits() != 0 {
            g.inf_cf_nonzero += 1;
        }
        if !a.is_nan() {
            g.inf_a_not_nan += 1;
        }
        if !real_inf {
            g.inf_max_r = g.inf_max_r.max(approx(kd / sd));
        }
    }
    if !real_inf && sp.is_finite() {
        // q_f32 = +inf iff k >= (2^128 - 2^103) s' (the overflow threshold of RN)
        let thr = 340_282_356_779_733_661_637_539_395_458_142_568_448.0f64 * sd;
        if (kd >= thr) != !fin {
            g.inf_threshold_mismatch += 1;
        }
    }
    let mut r1 = e;
    if let Some(p) = plant {
        if idx == p.one {
            r1 = e.next_down();
        }
    }
    let mut r2 = e;
    if let (Some(p), Some((v0, v1))) = (plant, swap_vals) {
        if idx == p.swap {
            r2 = v1;
        } else if idx == p.swap + 1 {
            r2 = v0;
        }
    }
    let ys = [a, cc, ci, cs, e, r1, r2];
    for (j, &y) in ys.iter().enumerate() {
        let st = &mut c[j];
        if y.is_nan() {
            st.nan += 1;
            continue;
        }
        if y < 0.0 {
            st.neg += 1;
        }
        if y == 0.0 && fin {
            st.zero_fin += 1;
        }
        let de = dist(y, e);
        st.hist_e[bin(de)] += 1;
        if de > st.max_e {
            st.max_e = de;
            st.at_e = at;
        }
        if fin && de > st.max_e_fin {
            st.max_e_fin = de;
            st.at_e_fin = at;
        }
        let dr = dist(y, eq);
        st.hist_r[bin(dr)] += 1;
        if dr > st.max_r {
            st.max_r = dr;
            st.at_r = at;
        }
    }
    Some(ys)
}

// ---------------------------------------------------------------- walks and sets

/// A piece of a walk: `count` values `start + i stride` of the ordered binary32 index
/// (negative: the negative value of that magnitude); `start == i64::MIN` is `-0`.
#[derive(Clone, Copy)]
struct Piece {
    start: i64,
    stride: i64,
    count: u64,
}

fn o_to_f32(o: i64) -> f32 {
    if o == i64::MIN {
        -0.0
    } else if o < 0 {
        f32::from_bits(0x8000_0000 | (-o) as u32)
    } else {
        f32::from_bits(o as u32)
    }
}

fn piece_at(pieces: &[Piece], mut i: u64) -> f32 {
    for p in pieces {
        if i < p.count {
            return o_to_f32(if p.start == i64::MIN { i64::MIN } else { p.start + p.stride * i as i64 });
        }
        i -= p.count;
    }
    unreachable!()
}

fn total(pieces: &[Piece]) -> u64 {
    pieces.iter().map(|p| p.count).sum()
}

const INF_O: i64 = 0x7f80_0000;

/// Every k from -0, +0 to +inf.
fn k_walk() -> Vec<Piece> {
    vec![Piece { start: i64::MIN, stride: 0, count: 1 }, Piece { start: 0, stride: 1, count: INF_O as u64 + 1 }]
}

/// Every non-NaN s from -inf to +inf, every 64th bit pattern below L - 2^16 (plus -0, +0 and the
/// smallest subnormal).
fn s_walk() -> Vec<Piece> {
    let cut = i64::from(L_BITS) - 65536;
    let n_neg = (INF_O / 64) as u64; // -inf, -inf + 64, ..., -64
    let n_pos = ((cut - 1) / 64) as u64; // 64, 128, ... < cut
    vec![
        Piece { start: -INF_O, stride: 64, count: n_neg },
        Piece { start: i64::MIN, stride: 0, count: 1 },
        Piece { start: 0, stride: 1, count: 2 },
        Piece { start: 64, stride: 64, count: n_pos },
        Piece { start: cut, stride: 1, count: (INF_O - cut + 1) as u64 },
    ]
}

fn grid_axes() -> (Vec<f32>, Vec<f32>) {
    let ks: Vec<f32> = (0..=0x4120_0000u32 / 0x8000).map(|j| f32::from_bits(j * 0x8000)).collect();
    let lo = 1e-5f32.to_bits();
    let hi = 10f32.to_bits();
    let mut ss: Vec<u32> = (lo..=hi).step_by(4096).collect();
    ss.push(hi);
    ss.extend(L_BITS - 2048..=L_BITS + 2048);
    ss.sort_unstable();
    ss.dedup();
    (ks, ss.into_iter().map(f32::from_bits).collect())
}

fn unit24(h: u64) -> f32 {
    (h >> 40) as f32 / (1u64 << 24) as f32
}

fn r1_at(i: u64) -> (f32, f32) {
    let k = unit24(hash(11, 2 * i)) * 10.0;
    let u = (hash(11, 2 * i + 1) >> 11) as f64 / (1u64 << 53) as f64;
    let s = ((1e-5f64).ln() + u * ((10f64).ln() - (1e-5f64).ln())).exp() as f32;
    (k, s)
}

fn r2_at(i: u64) -> (f32, f32) {
    let k = f32::from_bits((hash(12, 2 * i) % (INF_O as u64 + 1)) as u32);
    let x = hash(12, 2 * i + 1) % (2 * (INF_O as u64 + 1));
    let s = if x <= INF_O as u64 { f32::from_bits(x as u32) } else { f32::from_bits(0x8000_0000 | (x - INF_O as u64 - 1) as u32) };
    (k, s)
}

enum Gen {
    Lk(f32),
    Ls(f32),
    Grid(Vec<f32>, Vec<f32>),
    R1(u64),
    R2(u64),
}

struct SetDef {
    name: String,
    id: u8,
    gen: Gen,
    plant: Option<Plant>,
}

impl SetDef {
    fn len(&self, kw: &[Piece], sw: &[Piece]) -> u64 {
        match &self.gen {
            Gen::Lk(_) => total(kw),
            Gen::Ls(_) => total(sw),
            Gen::Grid(k, s) => (k.len() * s.len()) as u64,
            Gen::R1(n) | Gen::R2(n) => *n,
        }
    }

    fn at(&self, i: u64, kw: &[Piece], sw: &[Piece]) -> (f32, f32) {
        match &self.gen {
            Gen::Lk(s) => (piece_at(kw, i), *s),
            Gen::Ls(k) => (*k, piece_at(sw, i)),
            Gen::Grid(k, s) => (k[(i / s.len() as u64) as usize], s[(i % s.len() as u64) as usize]),
            Gen::R1(_) => r1_at(i),
            Gen::R2(_) => r2_at(i),
        }
    }

    fn dir(&self) -> Dir {
        match self.gen {
            Gen::Lk(_) => Dir::Dec,
            Gen::Ls(_) => Dir::Inc,
            _ => Dir::None,
        }
    }
}

struct SetResult {
    g: Glob,
    c: Vec<Cand>,
    sample: Vec<(u8, u32, u32, u32)>,
}

fn run_set(def: &SetDef, kw: &[Piece], sw: &[Piece]) -> SetResult {
    let n = def.len(kw, sw);
    let nchunks = n.div_ceil(CHUNK) as usize;
    let dir = def.dir();
    let swap_vals = def.plant.map(|p| {
        let (k0, s0) = def.at(p.swap, kw, sw);
        let (k1, s1) = def.at(p.swap + 1, kw, sw);
        (reference(k0, s_eff(s0)).0, reference(k1, s_eff(s1)).0)
    });
    let win = (TAU24.to_bits() - (1 << 20), TAU24.to_bits() + (1 << 20));
    let in_win = |k: f32, s: f32| dir == Dir::Dec && s == 1.0 && k.to_bits() >= win.0 && k.to_bits() < win.1;
    let next = AtomicUsize::new(0);
    let outs: Mutex<Vec<Option<ChunkOut>>> = Mutex::new((0..nchunks).map(|_| None).collect());
    std::thread::scope(|sc| {
        for _ in 0..THREADS {
            sc.spawn(|| loop {
                let ci = next.fetch_add(1, AO::Relaxed);
                if ci >= nchunks {
                    break;
                }
                let lo = ci as u64 * CHUNK;
                let hi = (lo + CHUNK).min(n);
                let mut g = Glob::new();
                let mut c = vec![Cand::new(); NCAND];
                let mut first: [Option<(f32, (u32, u32))>; NCAND] = [None; NCAND];
                let mut last: [Option<f32>; NCAND] = [None; NCAND];
                let mut sample = Vec::new();
                for i in lo..hi {
                    let (k, s) = def.at(i, kw, sw);
                    let Some(ys) = eval_one(def.id, k, s, i, def.plant, swap_vals, &mut g, &mut c, &mut sample) else {
                        continue;
                    };
                    for j in 0..NCAND {
                        let y = ys[j];
                        if y.is_nan() {
                            continue;
                        }
                        if let Some(p) = last[j] {
                            if violates(dir, p, y) {
                                c[j].mono += 1;
                                if c[j].mono_at.is_none() {
                                    c[j].mono_at = Some((k.to_bits(), s.to_bits()));
                                }
                                if in_win(k, s) {
                                    g.win_mono[j] += 1;
                                }
                            }
                        }
                        if first[j].is_none() {
                            first[j] = Some((y, (k.to_bits(), s.to_bits())));
                        }
                        last[j] = Some(y);
                    }
                }
                outs.lock().unwrap()[ci] = Some(ChunkOut { g, c, first, last, sample });
            });
        }
    });
    let mut g = Glob::new();
    let mut c = vec![Cand::new(); NCAND];
    let mut sample = Vec::new();
    let mut prev: [Option<f32>; NCAND] = [None; NCAND];
    for o in outs.into_inner().unwrap().into_iter().map(|o| o.expect("chunk missing")) {
        for j in 0..NCAND {
            if let (Some(p), Some((y, at))) = (prev[j], o.first[j]) {
                if violates(dir, p, y) {
                    c[j].mono += 1;
                    if c[j].mono_at.is_none() {
                        c[j].mono_at = Some(at);
                    }
                    if in_win(f32::from_bits(at.0), f32::from_bits(at.1)) {
                        g.win_mono[j] += 1;
                    }
                }
            }
            if o.last[j].is_some() {
                prev[j] = o.last[j];
            }
            c[j].merge(&o.c[j]);
        }
        g.merge(&o.g);
        sample.extend(o.sample);
    }
    SetResult { g, c, sample }
}

// ---------------------------------------------------------------- report

fn hx(x: u32) -> String {
    format!("0x{x:08x}")
}

fn at_str(a: (u32, u32)) -> String {
    format!("k={} ({:e}), s={} ({:e})", hx(a.0), f32::from_bits(a.0), hx(a.1), f32::from_bits(a.1))
}

fn hist_str(h: &[u64; NB]) -> String {
    let mut v: Vec<String> = (0..5).map(|i| h[i].to_string()).collect();
    v.push(h[5..].iter().sum::<u64>().to_string());
    v.join(",")
}

fn hist_full(h: &[u64; NB]) -> String {
    (0..NB).filter(|&i| h[i] > 0).map(|i| format!("{}:{}", bin_label(i), h[i])).collect::<Vec<_>>().join(" ")
}

fn report(def: &SetDef, r: &SetResult, out: &mut String) {
    let g = &r.g;
    let _ = writeln!(out, "## SET {}", def.name);
    let _ = writeln!(
        out,
        "inputs {} (excluded NaN q: {}); q=0 {}, q subnormal {}, q=+inf {}, q>=2^24 {}, q>=2^64 {}; exactly decided {}",
        g.n, g.excluded, g.q_zero, g.q_sub, g.q_inf, g.q_ge24, g.q_ge64, g.exact
    );
    let _ = writeln!(
        out,
        "q step (normal finite q): max {} at {}; hist {}; subnormal/zero q: max {}",
        g.max_q,
        at_str(g.at_q),
        hist_full(&g.hist_q),
        g.max_q_sub
    );
    let _ = writeln!(
        out,
        "propagation: {} inputs; max |rho_q| {:.6e} (2^-24 = {:.6e}); max |rho_R|/|rho_q| {:.9}; max ratio/kappa {:.9} at {}; bound violations {}{}",
        g.prop_n,
        g.max_rel_q,
        (2f64).powi(-24),
        g.max_ratio,
        g.max_ratio_kappa,
        at_str(g.at_ratio_kappa),
        g.prop_viol,
        g.prop_viol_at.map(|a| format!(" first at {}", at_str(a))).unwrap_or_default()
    );
    let _ = writeln!(
        out,
        "overflow: threshold mismatches {}; at q=+inf: C nonzero {}, CF nonzero {}, A not NaN {}; max R(q_real) there {:e}",
        g.inf_threshold_mismatch, g.inf_c_nonzero, g.inf_cf_nonzero, g.inf_a_not_nan, g.inf_max_r
    );
    let _ = writeln!(
        out,
        "pg_body != A: {}; CF if != CF select: {}; select arms: F NaN predicted {}, F NaN unpredicted {}, C NaN {}",
        g.pg_body_mismatch, g.cf_if_ne_select, g.arm_f_nan_pred, g.arm_f_nan_unpred, g.arm_c_nan
    );
    let ncand = if def.plant.is_some() { NCAND } else { 5 };
    let _ = writeln!(out, "| cand | e2e max (finite q) | e2e max (all) | e2e hist 0..4,>4 | step max | step hist 0..4,>4 | NaN | neg | zero (finite q) | mono |");
    let _ = writeln!(out, "|---|---|---|---|---|---|---|---|---|---|");
    for j in 0..ncand {
        let c = &r.c[j];
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            NAMES[j],
            c.max_e_fin,
            c.max_e,
            hist_str(&c.hist_e),
            c.max_r,
            hist_str(&c.hist_r),
            c.nan,
            c.neg,
            c.zero_fin,
            c.mono
        );
    }
    for j in 0..ncand {
        let c = &r.c[j];
        let _ = writeln!(
            out,
            "{}: e2e max finite-q at {}; e2e max at {}; step max at {}; first mono {}; e2e hist {}",
            NAMES[j],
            at_str(c.at_e_fin),
            at_str(c.at_e),
            at_str(c.at_r),
            c.mono_at.map(at_str).unwrap_or_else(|| "-".into()),
            hist_full(&c.hist_e)
        );
    }
    if def.dir() == Dir::Dec && matches!(def.gen, Gen::Lk(s) if s == 1.0) {
        let _ = writeln!(out, "switch window (k within 2^20 ULPs of 2^24, s=1): mono violations per candidate {:?}", &g.win_mono[..5]);
    }
}

fn sets() -> Vec<SetDef> {
    let mut v = Vec::new();
    let lk: [(&str, f32); 12] = [
        ("1e-5 (any s < L)", 1e-5),
        ("L", f32::from_bits(L_BITS)),
        ("nextup(L)", f32::from_bits(L_BITS + 1)),
        ("1e-3", 1e-3),
        ("0.1", 0.1),
        ("1 (q alone)", 1.0),
        ("3", 3.0),
        ("10", 10.0),
        ("2^20", 1_048_576.0),
        ("2^64", 18_446_744_073_709_551_616.0),
        ("max", f32::MAX),
        ("+inf", f32::INFINITY),
    ];
    for (i, (nm, s)) in lk.iter().enumerate() {
        v.push(SetDef { name: format!("Lk s={nm}"), id: i as u8, gen: Gen::Lk(*s), plant: None });
    }
    let ls: [(&str, f32); 12] = [
        ("+0", 0.0),
        ("2^-149", f32::from_bits(1)),
        ("1e-30", 1e-30),
        ("1e-3", 1e-3),
        ("0.5", 0.5),
        ("1", 1.0),
        ("9.350367546081543", 9.350_367_546_081_543),
        ("10", 10.0),
        ("1e20", 1e20),
        ("3.4e34", 3.4e34),
        ("max", f32::MAX),
        ("+inf", f32::INFINITY),
    ];
    for (i, (nm, k)) in ls.iter().enumerate() {
        v.push(SetDef { name: format!("Ls k={nm}"), id: 20 + i as u8, gen: Gen::Ls(*k), plant: None });
    }
    let (gk, gs) = grid_axes();
    v.push(SetDef { name: "G".into(), id: 40, gen: Gen::Grid(gk, gs), plant: None });
    v.push(SetDef { name: "R1".into(), id: 41, gen: Gen::R1(1_000_000_000), plant: None });
    v.push(SetDef { name: "R2".into(), id: 42, gen: Gen::R2(1_000_000_000), plant: None });
    v
}

/// The planted positions on Lk s=3: `one` at k = 1 (index 1 + bits), `swap` the first index from
/// k = 2 whose reference strictly exceeds the next one's.
fn plant_for_s3(kw: &[Piece]) -> Plant {
    let s = 3.0f32;
    let one = 1 + u64::from(1f32.to_bits());
    let mut i = 1 + u64::from(2f32.to_bits());
    loop {
        let a = reference(piece_at(kw, i), s).0;
        let b = reference(piece_at(kw, i + 1), s).0;
        if a > b {
            return Plant { one, swap: i };
        }
        i += 1;
    }
}

#[test]
#[ignore]
fn full_path_sweeps() {
    let filter: Option<Vec<String>> = std::env::var("KM_FULL_PATH_SETS").ok().map(|s| s.split(',').map(str::to_string).collect());
    let kw = k_walk();
    let sw = s_walk();
    let mut defs = sets();
    let plant = plant_for_s3(&kw);
    for d in defs.iter_mut() {
        if d.name == "Lk s=3" {
            d.plant = Some(plant);
        }
    }
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# km_full_path sweeps; s-walk {} values, k-walk {} values; planted on Lk s=3: one at index {} (k={}), swap at index {} (k={})",
        total(&sw),
        total(&kw),
        plant.one,
        hx(piece_at(&kw, plant.one).to_bits()),
        plant.swap,
        hx(piece_at(&kw, plant.swap).to_bits())
    );
    let mut samples = Vec::new();
    for d in &defs {
        if let Some(f) = &filter {
            if !f.iter().any(|x| d.name == *x || d.name.starts_with(&format!("{x} "))) {
                continue;
            }
        }
        let t = std::time::Instant::now();
        let r = run_set(d, &kw, &sw);
        let mut text = String::new();
        report(d, &r, &mut text);
        let _ = writeln!(text, "time {:.1} s", t.elapsed().as_secs_f64());
        print!("{text}");
        out.push_str(&text);
        samples.extend(r.sample.iter().map(|&(t, k, s, e)| (d.id, t, k, s, e)));
        for c in r.c.iter().take(4) {
            for a in [c.at_e, c.at_e_fin, c.at_r] {
                let (k, s) = (f32::from_bits(a.0), f32::from_bits(a.1));
                if !(k / s_eff(s)).is_nan() {
                    samples.push((d.id, b'P', a.0, a.1, reference(k, s_eff(s)).0.to_bits()));
                }
            }
        }
    }
    if let Ok(p) = std::env::var("KM_FULL_PATH_OUT") {
        std::fs::write(p, &out).expect("cannot write the report");
    }
    if let Ok(p) = std::env::var("KM_FULL_PATH_SAMPLE") {
        let mut t = String::new();
        for (id, kind, k, s, e) in samples {
            let _ = writeln!(t, "{id} {} {k:08x} {s:08x} {e:08x}", kind as char);
        }
        std::fs::write(p, t).expect("cannot write the sample");
    }
}

/// Every non-NaN s below the floor gives s' = L, and no s at or above it is changed.
#[test]
#[ignore]
fn floor_classes() {
    let l = f32::from_bits(L_BITS);
    let mut below = 0u64;
    let mut wrong = 0u64;
    for b in 0..=u32::MAX {
        let s = f32::from_bits(b);
        if s.is_nan() {
            continue;
        }
        let sp = s_eff(s);
        if s < l {
            below += 1;
            wrong += u64::from(sp.to_bits() != L_BITS);
        } else {
            wrong += u64::from(sp.to_bits() != s.to_bits());
        }
    }
    println!("non-NaN s below L: {below}; s' differing from the rule: {wrong}");
    assert_eq!(wrong, 0);
}

/// The exact comparison on inputs with a known answer (R(1/4) = 1/2), and the reference on them.
#[test]
fn exact_comparison_known_values() {
    let (k, s) = (1.0f32, 4.0f32);
    assert_eq!(cmp_exact(k, s, 0.5), Ordering::Equal);
    assert_eq!(cmp_exact(k, s, f64::from(0.5f32.next_up())), Ordering::Less);
    assert_eq!(cmp_exact(k, s, f64::from(0.5f32.next_down())), Ordering::Greater);
    assert_eq!(cmp_exact(k, s, 1.0), Ordering::Less);
    // R(1/4) = 1/2 lies on the grid, not near a midpoint: no exact decision is needed
    assert_eq!(reference(k, s), (0.5, false));
    // the midpoints next to 1/2 compare as R's position requires
    assert_eq!(cmp_exact(k, s, (0.5 + f64::from(0.5f32.next_up())) / 2.0), Ordering::Less);
    assert_eq!(cmp_exact(k, s, (0.5 + f64::from(0.5f32.next_down())) / 2.0), Ordering::Greater);
    // a tiny q, R just below 1, and a huge q, R subnormal
    let (y, _) = reference(f32::from_bits(1), f32::MAX);
    assert_eq!(y, 1.0);
    let (y, _) = reference(f32::MAX, 1e-4);
    assert!(y > 0.0 && y < f32::MIN_POSITIVE);
}

/// The edge inputs, NaN and negative inputs included: q and every form, printed.
#[test]
#[ignore]
fn edge_table() {
    let ks = [f32::NAN, f32::NEG_INFINITY, -1.0, -0.0, 0.0, f32::from_bits(1), 1.0, f32::MAX, f32::INFINITY];
    let ss = [f32::NAN, f32::NEG_INFINITY, -1.0, -0.0, 0.0, f32::from_bits(1), 5e-5, 1e-4, 1.0, f32::MAX, f32::INFINITY];
    println!("| k | s | q | A | C | CF if | CF select | arm C | arm F |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for k in ks {
        for s in ss {
            let q = k / s_eff(s);
            println!(
                "| {k:e} | {s:e} | {q:e} | {:e} | {:e} | {:e} | {:e} | {:e} | {:e} |",
                pg_body(k, s),
                refl_c(q),
                cf_if(q),
                cf_select(q),
                refl_c(q),
                refl_f(q)
            );
        }
    }
}

/// Compatibility with A on the earlier study's pg_body samples E1 and E2.
#[test]
#[ignore]
fn compatibility_e() {
    let path = std::env::var("KM_FULL_PATH_E").expect("KM_FULL_PATH_E names the .e vectors");
    let bytes = std::fs::read(path).expect("cannot read the vectors");
    let w: Vec<u32> = bytes.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
    let rows: Vec<&[u32]> = w.chunks_exact(9).collect();
    assert_eq!(rows.len(), 2_000_004);
    for (name, part) in [("E1", &rows[..1_000_000]), ("E2", &rows[1_000_000..])] {
        let mut text = format!("## {name}: {} pairs\n", part.len());
        let mut numpy_mismatch = 0u64;
        let forms: [(&str, fn(f32) -> f32); 2] = [("C", refl_c), ("CF", cf_if)];
        let mut c_vs_cf = 0u64;
        for (fname, f) in forms {
            let mut changed = 0u64;
            let mut hist = [0u64; NB];
            let mut max_abs = 0f64;
            let mut max_ulp = 0u64;
            let (mut closer, mut same, mut farther) = (0u64, 0u64, 0u64);
            let mut farther_where_a_bad = 0u64;
            let mut a_nan_changed = 0u64;
            for r in part {
                let (k, s) = (f32::from_bits(r[0]), f32::from_bits(r[1]));
                let q = k / s_eff(s);
                if q.to_bits() != r[2] || (refl_a(q).to_bits() != r[3] && !(refl_a(q).is_nan() && f32::from_bits(r[3]).is_nan())) {
                    numpy_mismatch += 1;
                }
                let a = pg_body(k, s);
                let y = f(q);
                if fname == "CF" && y.to_bits() != refl_c(q).to_bits() {
                    c_vs_cf += 1;
                }
                if a.to_bits() == y.to_bits() {
                    continue;
                }
                changed += 1;
                if a.is_nan() {
                    a_nan_changed += 1;
                    continue;
                }
                let d = dist(a, y);
                hist[bin(d)] += 1;
                max_ulp = max_ulp.max(d);
                max_abs = max_abs.max((f64::from(a) - f64::from(y)).abs());
                let e = reference(k, s_eff(s)).0;
                let (da, dy) = (dist(a, e), dist(y, e));
                match dy.cmp(&da) {
                    Ordering::Less => closer += 1,
                    Ordering::Equal => same += 1,
                    Ordering::Greater => {
                        farther += 1;
                        if da > 4 {
                            farther_where_a_bad += 1;
                        }
                    }
                }
            }
            let _ = writeln!(
                text,
                "{fname} vs A: changed {changed}; A NaN there {a_nan_changed}; |y - A| max {max_ulp} ULP, max abs {max_abs:e}; hist 0..4,>4 {}; full {}; candidate closer to E {closer}, equally far {same}, farther {farther} (of which A's distance > 4: {farther_where_a_bad})",
                hist_str(&hist),
                hist_full(&hist)
            );
        }
        let _ = writeln!(text, "CF != C: {c_vs_cf}; rows where Rust q or A differ from numpy: {numpy_mismatch}");
        print!("{text}");
    }
}
