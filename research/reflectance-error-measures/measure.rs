//! Measurements of docs/research/reflectance-error-measures.md: the error of four binary32 forms of
//! the Kubelka-Munk reflectance in several measures, up to the displayed code. Definitions and
//! criteria: docs/research/reflectance-error-measures-preregistration.md. A single file for `rustc`
//! (see run.sh); it includes the generated functions and the CPU reading of the original.
//!
//!     measure controls|q|gains|paths|explore|gpu-inputs|gpu THRESHOLDS DIR

#[allow(dead_code)]
#[path = "../../crates/generated/src/pigment.rs"]
mod pigment;
#[path = "../../crates/generated/tests/common/brush_reading.rs"]
mod brush_orig;
#[path = "../../crates/generated/tests/common/pigment_reading.rs"]
mod orig;

use pigment::*;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const THREADS: usize = 2;

// ---- the forms ----

fn refl_a(q: f32) -> f32 {
    pg_body(q, 1.0)
}
fn refl_c(q: f32) -> f32 {
    pg_body_stable(q, 1.0)
}
fn refl_cf(q: f32) -> f32 {
    if q < 16_777_216.0 {
        refl_c(q)
    } else {
        let r = 1.0 / q;
        let u = 2.0 / q;
        r / ((1.0 + r) + (1.0 + u).sqrt())
    }
}
fn refl_d(q: f32) -> f32 {
    1.0 / ((1.0 + q) + q.sqrt() * (q + 2.0).sqrt())
}
fn refl_o(q: f32) -> f32 {
    real(q as f64) as f32
}
/// A wrong form (control): `q + 1` in place of `q + 2`.
fn refl_w(q: f32) -> f32 {
    1.0 / ((1.0 + q) + (q * (q + 1.0)).sqrt())
}
/// Control: O with the result at `q = 50` raised by `2 / (255 * 12.92)`.
fn refl_planted(q: f32) -> f32 {
    refl_o(q) + if q == 50.0 { (2.0 / (255.0 * 12.92)) as f32 } else { 0.0 }
}
fn real(q: f64) -> f64 {
    1.0 / ((1.0 + q) + (q * (q + 2.0)).sqrt())
}

type Form = (&'static str, fn(f32) -> f32);
const FORMS: [Form; 5] = [("A", refl_a), ("C", refl_c), ("CF", refl_cf), ("D", refl_d), ("O", refl_o)];

// ---- the display ----

const TOPS: [f64; 2] = [255.0, 1023.0];
const DISPLAYS: [&str; 2] = ["srgb8", "pq10"];
const GAINS: [f64; 4] = [1.0, 4.0, 16.0, 256.0];
const WHITE: f64 = 203.0 / 10000.0;

/// The unquantised code value of a linear value.
fn value(d: usize, x: f64) -> f64 {
    if d == 0 {
        let x = x.clamp(0.0, 1.0);
        255.0 * if x <= 0.0031308 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
    } else {
        let y = (x * WHITE).clamp(0.0, 1.0).powf(2610.0 / 16384.0);
        1023.0 * ((3424.0 / 4096.0 + 2413.0 / 128.0 * y) / (1.0 + 2392.0 / 128.0 * y)).powf(2523.0 / 32.0)
    }
}

/// The code boundaries of one display and gain: `lin[n]` the linear value, `y[n]` the smallest f32
/// at or above it, `q[n]` the bits of the largest f32 `q` with `R(q)` at or above it, for code `n`.
struct Bounds {
    lin: Vec<f64>,
    y: Vec<f32>,
    q: Vec<i64>,
}

impl Bounds {
    fn code(&self, y: f32) -> usize {
        self.y.partition_point(|&b| b <= y).saturating_sub(1)
    }
    fn code_real(&self, x: f64) -> usize {
        self.lin.partition_point(|&b| b <= x).saturating_sub(1)
    }
    /// Within 1e-9 of a boundary in unquantised code values?
    fn undecided(&self, d: usize, x: f64) -> bool {
        let c = self.code_real(x);
        [c, c + 1].iter().any(|&n| {
            n >= 1 && n < self.lin.len() && (x / self.lin[n] - 1.0).abs() < 1e-6 && (value(d, x) - value(d, self.lin[n])).abs() < 1e-9
        })
    }
}

/// `[display][gain]`, from the file oracle.py wrote.
fn read_bounds(path: &str) -> Vec<Vec<Bounds>> {
    let mut b: Vec<Vec<Bounds>> = (0..2)
        .map(|_| (0..4).map(|_| Bounds { lin: vec![f64::NEG_INFINITY], y: vec![f32::NEG_INFINITY], q: vec![i64::MAX] }).collect())
        .collect();
    for line in std::fs::read_to_string(path).expect("thresholds").lines() {
        let f: Vec<&str> = line.split('\t').collect();
        let d = DISPLAYS.iter().position(|&n| n == f[0]).unwrap();
        let g = GAINS.iter().position(|&g| g == f[1].parse::<f64>().unwrap()).unwrap();
        let t = &mut b[d][g];
        assert_eq!(t.lin.len(), f[2].parse::<usize>().unwrap());
        t.lin.push(f[3].parse().unwrap());
        t.y.push(f32::from_bits(f[4].parse().unwrap()));
        t.q.push(f[5].parse().unwrap());
    }
    for d in 0..2 {
        for g in 0..4 {
            assert_eq!(b[d][g].lin.len(), TOPS[d] as usize + 1);
        }
    }
    b
}

fn lab(rgb: [f64; 3]) -> [f64; 3] {
    const M: [[f64; 3]; 3] = [
        [0.4123907992659595, 0.35758433938387796, 0.1804807884018343],
        [0.21263900587151036, 0.7151686787677559, 0.07219231536073371],
        [0.01933081871559185, 0.11919477979462599, 0.9505321522496606],
    ];
    let f = M.map(|r| {
        let t = (0..3).map(|j| r[j] * rgb[j].clamp(0.0, 1.0)).sum::<f64>() / (r[0] + r[1] + r[2]);
        if t > 216.0 / 24389.0 { t.cbrt() } else { (24389.0 / 27.0 * t + 16.0) / 116.0 }
    });
    [116.0 * f[1] - 16.0, 500.0 * (f[0] - f[1]), 200.0 * (f[1] - f[2])]
}

/// CIEDE2000 with kL = kC = kH = 1.
fn ciede2000(p: [f64; 3], q: [f64; 3]) -> f64 {
    let g = |c: f64| (c.powi(7) / (c.powi(7) + 25f64.powi(7))).sqrt();
    let cm = (p[1].hypot(p[2]) + q[1].hypot(q[2])) / 2.0;
    let k = 1.0 + 0.5 * (1.0 - g(cm));
    let polar = |v: [f64; 3]| {
        let a = v[1] * k;
        let c = a.hypot(v[2]);
        (c, if c == 0.0 { 0.0 } else { v[2].atan2(a).to_degrees().rem_euclid(360.0) })
    };
    let ((c1, h1), (c2, h2)) = (polar(p), polar(q));
    let mut dh = 0.0;
    let mut hm = h1 + h2;
    if c1 * c2 != 0.0 {
        dh = h2 - h1;
        if dh > 180.0 {
            dh -= 360.0
        } else if dh < -180.0 {
            dh += 360.0
        }
        hm = if (h1 - h2).abs() <= 180.0 {
            hm / 2.0
        } else if hm < 360.0 {
            (hm + 360.0) / 2.0
        } else {
            (hm - 360.0) / 2.0
        };
    }
    let dhh = 2.0 * (c1 * c2).sqrt() * (dh / 2.0).to_radians().sin();
    let (lm, cm) = ((p[0] + q[0]) / 2.0, (c1 + c2) / 2.0);
    let cs = |d: f64| d.to_radians().cos();
    let t = 1.0 - 0.17 * cs(hm - 30.0) + 0.24 * cs(2.0 * hm) + 0.32 * cs(3.0 * hm + 6.0) - 0.20 * cs(4.0 * hm - 63.0);
    let sl = 1.0 + 0.015 * (lm - 50.0).powi(2) / (20.0 + (lm - 50.0).powi(2)).sqrt();
    let (sc, sh) = (1.0 + 0.045 * cm, 1.0 + 0.015 * cm * t);
    let rt = -(60.0 * (-((hm - 275.0) / 25.0).powi(2)).exp()).to_radians().sin() * 2.0 * g(cm);
    let (l, c, h) = ((q[0] - p[0]) / sl, (c2 - c1) / sc, dhh / sh);
    (l * l + c * c + h * h + rt * c * h).max(0.0).sqrt()
}

// ---- statistics ----

const CRITERIA: [&str; 12] = ["U", "Rel", "Abs", "AbsD", "S1", "Shalf", "P1", "Phalf", "E1", "Pos", "NonNeg", "Mono"];
/// Maxima of unquantised differences and CIEDE2000 are searched only above this value.
const FLOOR: f64 = 1e-3;
const SRGB_SLOPE: f64 = 255.0 * 12.92;
const REL: f64 = 1.0 / 2_097_152.0;
const ABS: f64 = 1.0 / 4_194_304.0;

#[derive(Clone, Copy, Default)]
struct Max {
    v: f64,
    q: u32,
}

impl Max {
    fn put(&mut self, v: f64, q: u32) {
        if v > self.v {
            *self = Max { v, q };
        }
    }
}

#[derive(Clone, Default)]
struct Stat {
    n: u64,
    ulp: Max,
    rel: Max,
    abs: Max,
    dv: [Max; 2],
    de: Max,
    diff: [[u64; 4]; 2],
    code: [[Max; 4]; 2],
    neg: u64,
    zero: u64,
    odd: u64, // NaN or infinite
    undecided: u64,
    viol: [u64; 12],
    first: [Option<u32>; 12],
}

impl Stat {
    fn violate(&mut self, c: usize, q: u32) {
        self.viol[c] += 1;
        self.first[c].get_or_insert(q);
    }
    /// Add the statistics of a later range.
    fn merge(&mut self, o: &Stat) {
        self.n += o.n;
        for (a, b) in [(&mut self.ulp, o.ulp), (&mut self.rel, o.rel), (&mut self.abs, o.abs), (&mut self.de, o.de)] {
            a.put(b.v, b.q);
        }
        for d in 0..2 {
            self.dv[d].put(o.dv[d].v, o.dv[d].q);
            for g in 0..4 {
                self.diff[d][g] += o.diff[d][g];
                self.code[d][g].put(o.code[d][g].v, o.code[d][g].q);
            }
        }
        self.neg += o.neg;
        self.zero += o.zero;
        self.odd += o.odd;
        self.undecided += o.undecided;
        for c in 0..12 {
            self.viol[c] += o.viol[c];
            self.first[c] = self.first[c].or(o.first[c]);
        }
    }
}

fn ord(x: f32) -> i64 {
    let b = x.to_bits() as i32 as i64;
    if b < 0 { i32::MIN as i64 - b } else { b }
}

/// The largest slope of the PQ code value against `ln x`, on a grid, with a margin of 1 %; only
/// used to skip evaluations that cannot raise a maximum.
fn pq_log_slope() -> f64 {
    let mut m = 0f64;
    for i in -9000..400 {
        let x = i as f64 / 100.0;
        m = m.max((value(1, (x + 1e-4).exp()) - value(1, x.exp())) / 1e-4);
    }
    1.01 * m
}

/// Evaluates the forms on the inputs `q` (bits) from `lo` to `hi` in steps of `step`; `ys(i, f)` is
/// the result of form `f` on the input `lo + i step`.
fn sweep(b: &[Vec<Bounds>], pq_slope: f64, lo: u32, hi: u32, step: u32, nf: usize, ys: &(impl Fn(u64, usize) -> f32 + Sync)) -> Vec<Stat> {
    let mut st = vec![Stat::default(); nf];
    // The reference codes, moved down as q grows.
    let mut c = [[0usize; 4]; 2];
    for d in 0..2 {
        for g in 0..4 {
            c[d][g] = b[d][g].q.iter().rposition(|&t| t >= lo as i64).unwrap();
        }
    }
    let start = value(1, real(f32::from_bits(lo) as f64));
    let mut prev = vec![f32::INFINITY; nf];
    if step == 1 && lo > 0 {
        let q = f32::from_bits(lo - 1);
        prev = (0..nf).map(|f| if nf == FORMS.len() { FORMS[f].1(q) } else { f32::INFINITY }).collect();
    }
    let mut i = 0u64;
    let mut bits = lo;
    while bits <= hi {
        let r = real(f32::from_bits(bits) as f64);
        for d in 0..2 {
            for g in 0..4 {
                while c[d][g] > 0 && bits as i64 > b[d][g].q[c[d][g]] {
                    c[d][g] -= 1;
                }
            }
        }
        let rn = ord(r as f32);
        let tail = (r.to_bits() & 0x1FFF_FFFF) as i64 - 0x1000_0000;
        let undecided = r >= f32::MIN_POSITIVE as f64 && tail.abs() < 512;
        for (f, s) in st.iter_mut().enumerate() {
            let y = ys(i, f);
            s.n += 1;
            s.undecided += undecided as u64;
            if y > prev[f] {
                s.violate(11, bits);
            }
            prev[f] = y;
            if !y.is_finite() {
                s.odd += 1;
            }
            if y.is_nan() {
                (0..11).for_each(|c| s.violate(c, bits));
                continue;
            }
            if y < 0.0 {
                s.neg += 1;
                s.violate(10, bits);
            }
            if y <= 0.0 {
                s.zero += (y == 0.0) as u64;
                s.violate(9, bits);
            }
            let ulp = (ord(y) - rn).abs() as f64;
            let abs = (y as f64 - r).abs();
            let rel = abs / r;
            s.ulp.put(ulp, bits);
            s.abs.put(abs, bits);
            s.rel.put(rel, bits);
            for (c, bad) in [ulp > 4.0, rel > REL, abs > ABS, abs * SRGB_SLOPE > 1.0].into_iter().enumerate() {
                if bad {
                    s.violate(c, bits);
                }
            }
            let shown = (y as f64).clamp(0.0, 1.0);
            let err = (shown - r).abs();
            // Unquantised sRGB, PQ and CIEDE2000, skipped where they cannot reach the floor, the
            // running maximum or a limit.
            let need = [
                err * SRGB_SLOPE,
                if y <= 0.0 { start } else if rel < 1e-3 { 1.001 * pq_slope * rel } else { f64::INFINITY },
            ];
            for d in 0..2 {
                if need[d] > s.dv[d].v.max(FLOOR) || need[d] > 0.5 {
                    let dv = (value(d, shown) - value(d, r)).abs();
                    s.dv[d].put(dv, bits);
                    if dv > 0.5 {
                        s.violate(5 + 2 * d, bits);
                    }
                }
            }
            if err * 903.3 > s.de.v.max(FLOOR) || err * 903.3 > 1.0 {
                let de = ciede2000(lab([shown; 3]), lab([r; 3]));
                s.de.put(de, bits);
                if de > 1.0 {
                    s.violate(8, bits);
                }
            }
            for d in 0..2 {
                for g in 0..4 {
                    let (t, n) = (&b[d][g], c[d][g]);
                    if y >= t.y[n] && (n + 1 == t.y.len() || y < t.y[n + 1]) {
                        continue;
                    }
                    let k = (t.code(y) as i64 - n as i64).abs();
                    if k == 0 {
                        continue;
                    }
                    s.diff[d][g] += 1;
                    s.code[d][g].put(k as f64, bits);
                    if g == 0 && k > 1 {
                        s.violate(4 + 2 * d, bits);
                    }
                }
            }
        }
        i += 1;
        match bits.checked_add(step) {
            Some(n) => bits = n,
            None => break,
        }
    }
    st
}

/// Runs `f` on `0..n` with THREADS threads; the results in order.
fn par<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new((0..n).map(|_| None).collect::<Vec<Option<T>>>());
    std::thread::scope(|s| {
        for _ in 0..THREADS {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let r = f(i);
                out.lock().unwrap()[i] = Some(r);
            });
        }
    });
    out.into_inner().unwrap().into_iter().map(|x| x.unwrap()).collect()
}

// ---- reports ----

const MAX_BITS: u32 = 0x7F7F_FFFF;

/// The bands as inclusive bit ranges, each cut at the binades.
fn bands() -> Vec<(&'static str, u32, u32)> {
    let top = (99.0025f64 as f32).to_bits(); // the binary32 nearest to 99.0025
    let b = |x: f32| x.to_bits();
    vec![
        ("[0, 1)", 0, b(1.0) - 1),
        ("[1, 99.0025]", b(1.0), top),
        ("(99.0025, 1e5]", top + 1, b(1e5)),
        ("(1e5, 2^24)", b(1e5) + 1, b(16_777_216.0) - 1),
        ("[2^24, 2^64)", b(16_777_216.0), b(18_446_744_073_709_551_616.0) - 1),
        ("[2^64, max]", b(18_446_744_073_709_551_616.0), MAX_BITS),
    ]
}

fn at(m: Max) -> String {
    if m.v == 0.0 { "0".into() } else { format!("{:.3e} at {:?}", m.v, f32::from_bits(m.q)) }
}
fn floored(m: Max) -> String {
    if m.v == 0.0 { "<1e-3".into() } else { at(m) }
}

fn report(title: &str, names: &[&str], ranges: &[(&str, Vec<Stat>)]) -> String {
    let mut o = format!("## {title}\n\n### Errors\n\n| range | form | inputs | max ULP | max relative | max absolute | max sRGB value | max PQ value | max CIEDE2000 (grey) | negative | zero | NaN/inf | undecided ULP |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    for (r, st) in ranges {
        for (n, s) in names.iter().zip(st) {
            writeln!(o, "| {r} | {n} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |", s.n, at(s.ulp), at(s.rel), at(s.abs), floored(s.dv[0]), floored(s.dv[1]), floored(s.de), s.neg, s.zero, s.odd, s.undecided).unwrap();
        }
    }
    o.push_str("\n### Codes: inputs whose code differs from that of the real value (largest difference)\n\n| range | form |");
    for d in DISPLAYS {
        for g in GAINS {
            write!(o, " {d} x{g} |").unwrap();
        }
    }
    o.push_str("\n|---|---|---|---|---|---|---|---|---|---|\n");
    for (r, st) in ranges {
        for (n, s) in names.iter().zip(st) {
            write!(o, "| {r} | {n} |").unwrap();
            for d in 0..2 {
                for g in 0..4 {
                    write!(o, " {} ({}) |", s.diff[d][g], s.code[d][g].v).unwrap();
                }
            }
            o.push('\n');
        }
    }
    writeln!(o, "\n### Criteria: ok, or the number of violations and the first q\n\n| range | form | {} |\n|{}", CRITERIA.join(" | "), "---|".repeat(14)).unwrap();
    for (r, st) in ranges {
        for (n, s) in names.iter().zip(st) {
            write!(o, "| {r} | {n} |").unwrap();
            for c in 0..12 {
                match s.first[c] {
                    None => o.push_str(" ok |"),
                    Some(q) => write!(o, " {} from {:?} |", s.viol[c], f32::from_bits(q)).unwrap(),
                }
            }
            o.push('\n');
        }
    }
    o.push('\n');
    o
}

fn merged(parts: &[Vec<Stat>]) -> Vec<Stat> {
    let mut m = parts[0].clone();
    for p in &parts[1..] {
        m.iter_mut().zip(p).for_each(|(a, b)| a.merge(b));
    }
    m
}

/// The three ranges of the pre-registration, cumulative over the bands.
fn ranges(b: &[Vec<Stat>]) -> Vec<(&'static str, Vec<Stat>)> {
    vec![("Rkm", merged(&b[..2])), ("Rbody", merged(&b[..3])), ("Rtype", merged(b))]
}

fn q_sweep(b: &[Vec<Bounds>], dir: &str) {
    let slope = pq_log_slope();
    let bands = bands();
    // Segments: bands cut at the binades.
    let mut segs = Vec::new();
    for (k, &(_, lo, hi)) in bands.iter().enumerate() {
        let mut a = lo;
        loop {
            let e = hi.min(a | 0x007F_FFFF);
            segs.push((k, a, e));
            if e == hi {
                break;
            }
            a = e + 1;
        }
    }
    let res = par(segs.len(), |i| {
        let (_, lo, hi) = segs[i];
        sweep(b, slope, lo, hi, 1, FORMS.len(), &|i, f| FORMS[f].1(f32::from_bits(lo + i as u32)))
    });
    let names = FORMS.map(|f| f.0);
    let per: Vec<Vec<Stat>> = (0..bands.len())
        .map(|k| merged(&segs.iter().zip(&res).filter(|(s, _)| s.0 == k).map(|(_, r)| r.clone()).collect::<Vec<_>>()))
        .collect();
    let mut o = report("Every binary32 q, by range", &names, &ranges(&per));
    let list: Vec<(&str, Vec<Stat>)> = bands.iter().map(|b| b.0).zip(per).collect();
    o += &report("Every binary32 q, by band", &names, &list);
    o += "## Per binade: A and C, q from 1/4 to 2^24\n\n| binade of q | A max absolute | A sRGB value | A sRGB codes differ (max) | A CIEDE2000 | A negative | C max absolute | C sRGB codes differ (max) | O sRGB codes differ (max) |\n|---|---|---|---|---|---|---|---|---|\n";
    for e in -2i32..24 {
        let lo = ((e + 127) as u32) << 23;
        let m = merged(&segs.iter().zip(&res).filter(|(s, _)| s.1 >> 23 == lo >> 23).map(|(_, r)| r.clone()).collect::<Vec<_>>());
        let (a, c, r) = (&m[0], &m[1], &m[4]);
        writeln!(o, "| [2^{e}, 2^{}) | {} | {} | {} ({}) | {} | {} | {} | {} ({}) | {} ({}) |", e + 1, at(a.abs), floored(a.dv[0]), a.diff[0][0], a.code[0][0].v, floored(a.de), a.neg, at(c.abs), c.diff[0][0], c.code[0][0].v, r.diff[0][0], r.code[0][0].v).unwrap();
    }
    let all = merged(&res);
    writeln!(o, "\nFirst q of A with an sRGB value off by more than half a code: {:?}; with two codes: {:?}.", all[0].first[5].map(f32::from_bits), all[0].first[4].map(f32::from_bits)).unwrap();
    // C against CF, bit by bit and code by code.
    let cmp = par(255, |e| {
        let mut n = [0u64; 9];
        let mut first = [None; 9];
        for m in 0..1u32 << 23 {
            let q = f32::from_bits((e as u32) << 23 | m);
            let (x, y) = (refl_c(q), refl_cf(q));
            if x.to_bits() == y.to_bits() {
                continue;
            }
            n[0] += 1;
            first[0].get_or_insert(q);
            for d in 0..2 {
                for g in 0..4 {
                    if b[d][g].code(x) != b[d][g].code(y) {
                        n[1 + 4 * d + g] += 1;
                        first[1 + 4 * d + g].get_or_insert(q);
                    }
                }
            }
        }
        (n, first)
    });
    o += "\n## C against CF, every finite binary32 q >= 0\n\n";
    for k in 0..9 {
        let what = if k == 0 { "bits".into() } else { format!("codes {} x{}", DISPLAYS[(k - 1) / 4], GAINS[(k - 1) % 4]) };
        writeln!(o, "* {what} differ: {} (first q {:?})", cmp.iter().map(|c| c.0[k]).sum::<u64>(), cmp.iter().find_map(|c| c.1[k])).unwrap();
    }
    save(dir, "q.md", &o);
    // Inputs for oracle.py: evenly spread q and every q that gives a maximum.
    let mut qs: Vec<u32> = (0..20_000u32).map(|i| i * (MAX_BITS / 20_000)).collect();
    for s in res.iter().flatten() {
        qs.extend([s.ulp.q, s.rel.q, s.abs.q, s.dv[0].q, s.dv[1].q, s.de.q]);
        qs.extend(s.code.iter().flatten().map(|m| m.q));
    }
    qs.sort_unstable();
    qs.dedup();
    let mut l = String::new();
    for q in qs {
        let r = real(f32::from_bits(q) as f64);
        writeln!(l, "Q 0 {q} {} {} {}", r.to_bits(), code_of_q(&b[0][0], q), code_of_q(&b[1][0], q)).unwrap();
    }
    save(dir, "check-q.txt", &l);
}

fn code_of_q(b: &Bounds, q: u32) -> usize {
    b.q.iter().rposition(|&t| t >= q as i64).unwrap()
}

/// The smallest gain 2^k at which C and CF give another code. Below 2^64 both are within a few ULP
/// of R, so only q within 256 ULP of a boundary can differ; from 2^64 on C is 0 and CF decreases,
/// so q = 2^64 is the worst case.
fn gains(b: &[Vec<Bounds>], dir: &str) {
    let mut o = String::from("## C against CF under a gain 2^k\n\n| display | k | q tried that differ | largest difference in codes | at q | code of CF at q = 2^64 |\n|---|---|---|---|---|---|\n");
    let edge = 0x5F80_0000u32;
    for d in 0..2 {
        for k in 0..=66 {
            let lin: Vec<f64> = b[d][0].lin.iter().map(|x| x / 2f64.powi(k)).collect();
            let code = |y: f32| lin.partition_point(|&t| t <= y as f64) - 1;
            let mut qs = vec![edge];
            for &x in &lin[1..] {
                if x < 1.0 {
                    let c = (((1.0 - x) * (1.0 - x) / (2.0 * x)) as f32).to_bits();
                    qs.extend((c - 256..=c + 256).filter(|&q| (0x4B80_0000..=MAX_BITS).contains(&q)));
                }
            }
            qs.sort_unstable();
            qs.dedup();
            let (mut n, mut m) = (0, Max::default());
            for q in qs {
                let x = f32::from_bits(q);
                let e = code(refl_c(x)).abs_diff(code(refl_cf(x)));
                n += (e > 0) as u32;
                m.put(e as f64, q);
            }
            let at64 = code(refl_cf(f32::from_bits(edge)));
            writeln!(o, "| {} | {k} | {n} | {} | {:?} | {at64} |", DISPLAYS[d], m.v, f32::from_bits(m.q)).unwrap();
        }
    }
    save(dir, "gains.md", &o);
}

/// Added after the registration, not one of the registered forms: C with the sum in another order.
fn refl_e(q: f32) -> f32 {
    1.0 / (1.0 + (q + (q * (q + 2.0)).sqrt()))
}

/// Exploration: C and E on every binary32 `q` in [0, 2^17], with the same reference. Besides the
/// integer distance to the rounded real value, the error in units of the binary32 spacing at the real
/// value ("fractional ULP"), which another study may mean by a number such as 2.23.
fn explore(b: &[Vec<Bounds>], dir: &str) {
    let forms: [Form; 2] = [("C", refl_c), ("E", refl_e)];
    let end = 131_072f32.to_bits();
    let slope = pq_log_slope();
    let res = par((end >> 23) as usize + 1, |e| {
        let lo = (e as u32) << 23;
        let hi = end.min(lo | 0x7F_FFFF);
        let st = sweep(b, slope, lo, hi, 1, 2, &|i, f| forms[f].1(f32::from_bits(lo + i as u32)));
        let mut own = [(Max::default(), [0u64; 5], 0u64); 2];
        for bits in lo..=hi {
            let q = f32::from_bits(bits);
            let r = real(q as f64);
            let spacing = f64::from_bits((r.to_bits() >> 52) << 52) / 8_388_608.0;
            for (o, f) in own.iter_mut().zip(&forms) {
                let y = f.1(q);
                o.0.put((y as f64 - r).abs() / spacing, bits);
                o.1[(ord(y) - ord(r as f32)).unsigned_abs().min(4) as usize] += 1;
                o.2 += (bits > 0 && y > f.1(f32::from_bits(bits - 1))) as u64;
            }
        }
        (st, own)
    });
    let st = merged(&res.iter().map(|r| r.0.clone()).collect::<Vec<_>>());
    let mut o = report("Exploration after the registration: C and E, every binary32 q in [0, 2^17]", &["C", "E"], &[("[0, 2^17]", st)]);
    o += "| form | max fractional ULP | ULP distance 0 / 1 / 2 / 3 / 4+ | increases between neighbours |\n|---|---|---|---|\n";
    for f in 0..2 {
        let (mut m, mut h, mut up) = (Max::default(), [0u64; 5], 0);
        for (_, own) in &res {
            m.put(own[f].0.v, own[f].0.q);
            (0..5).for_each(|k| h[k] += own[f].1[k]);
            up += own[f].2;
        }
        writeln!(o, "| {} | {:.4} at {:?} | {} / {} / {} / {} / {} | {up} |", forms[f].0, m.v, f32::from_bits(m.q), h[0], h[1], h[2], h[3], h[4]).unwrap();
    }
    save(dir, "explore.md", &o);
}

fn save(dir: &str, name: &str, text: &str) {
    std::fs::write(format!("{dir}/{name}"), text).expect("cannot write a result");
    println!("wrote {dir}/{name}");
}

// ---- paths ----

/// The `j`-th number in [0, 1) of input `i` of a sample (SplitMix64 of a counter).
fn unit(seed: u64, i: u64, j: u64) -> f32 {
    (mix64(seed, i, j) >> 40) as f32 / (1u64 << 24) as f32
}
fn mix64(seed: u64, i: u64, j: u64) -> u64 {
    let mut z = (seed << 40).wrapping_add(i * 16 + j).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[derive(Clone, Copy, PartialEq)]
enum Path {
    M1,
    M2,
    B1,
    B2,
    X,
}
const PATHS: [(&str, Path, u64); 5] =
    [("M1", Path::M1, 256 * 256 * 1025), ("M2", Path::M2, 10_000_000), ("B1", Path::B1, 10_000_000), ("B2", Path::B2, 10_000_000), ("X", Path::X, 10_000_000)];

fn pigment_input(seed: u64, i: u64, j: u64) -> f32 {
    let u = unit(seed, i, j);
    if j % 2 == 0 { 10.0 * u } else { 10f32.powf(6.0 * u - 5.0) }
}

impl Path {
    fn channels(self) -> usize {
        if matches!(self, Path::M1 | Path::X) { 1 } else { 3 }
    }
    fn input(self, i: u64) -> Vec<f32> {
        match self {
            Path::M1 => {
                let dec = |c: u64| {
                    let v = c as f64 / 255.0;
                    (if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }) as f32
                };
                vec![dec(i / 256 % 256), 0.0, 0.0, dec(i % 256), 0.0, 0.0, (i / 65536) as f32 / 1024.0]
            }
            Path::M2 => (0..7).map(|j| if j < 6 { 4.0 * unit(1, i, j) } else { unit(1, i, j) }).collect(),
            Path::B1 => (0..6).map(|j| pigment_input(2, i, j)).collect(),
            Path::B2 => (0..13).map(|j| if j < 12 { pigment_input(3, i, j) } else { unit(3, i, j) }).collect(),
            Path::X => (0..2).map(|j| f32::from_bits(1 + (mix64(4, i, j) % MAX_BITS as u64) as u32)).collect(),
        }
    }
    /// The path with the binary32 form `f`, up to the linear value.
    fn run(self, x: &[f32], f: fn(f32) -> f32) -> [f32; 3] {
        let body = |k: f32, s: f32| f(k / brush_orig::max(s, 1e-4));
        let km = |x: &[f32]| {
            let (k, w) = orig::km_ratio([x[0], x[1], x[2]], [x[3], x[4], x[5]], x[6]);
            k.map(|k| f(k) * w)
        };
        match self {
            Path::M1 | Path::M2 => km(x),
            Path::B1 => [body(x[0], x[1]), body(x[2], x[3]), body(x[4], x[5])],
            Path::X => [body(x[0], x[1]), 0.0, 0.0],
            Path::B2 => {
                let mut m = [0.0; 7];
                (0..6).for_each(|j| m[j] = body(x[2 * j], x[2 * j + 1]));
                m[6] = x[12];
                km(&m)
            }
        }
    }
    /// The same with the generated functions, `stable` or the default ones.
    fn generated(self, x: &[f32], stable: bool) -> [f32; 3] {
        let body = |k: f32, s: f32| if stable { pg_body_stable(k, s) } else { pg_body(k, s) };
        let km = |x: &[f32]| {
            let f: [fn(f32, f32, f32, f32, f32, f32, f32) -> f32; 3] =
                if stable { [pg_km_stable_r, pg_km_stable_g, pg_km_stable_b] } else { [pg_km_r, pg_km_g, pg_km_b] };
            f.map(|f| f(x[0], x[1], x[2], x[3], x[4], x[5], x[6]))
        };
        match self {
            Path::M1 | Path::M2 => km(x),
            Path::B1 => [body(x[0], x[1]), body(x[2], x[3]), body(x[4], x[5])],
            Path::X => [body(x[0], x[1]), 0.0, 0.0],
            Path::B2 => {
                let mut m = [0.0; 7];
                (0..6).for_each(|j| m[j] = body(x[2 * j], x[2 * j + 1]));
                m[6] = x[12];
                km(&m)
            }
        }
    }
    fn real(self, x: &[f32]) -> [f64; 3] {
        let x: Vec<f64> = x.iter().map(|&v| v as f64).collect();
        let body = |j: usize| real(x[2 * j] / x[2 * j + 1].max(1e-4));
        let km = |a: [f64; 3], b: [f64; 3], t: f64| orig::pg_km_real(a, b, t);
        match self {
            Path::M1 | Path::M2 => km([x[0], x[1], x[2]], [x[3], x[4], x[5]], x[6]),
            Path::B1 => [body(0), body(1), body(2)],
            Path::X => [body(0), 0.0, 0.0],
            Path::B2 => km([body(0), body(1), body(2)], [body(3), body(4), body(5)], x[12]),
        }
    }
}

#[derive(Clone, Default)]
struct PathStat {
    n: u64,
    abs: (f64, u64),
    dv: [(f64, u64); 2],
    over_half: [u64; 2],
    hist: [[u64; 3]; 2],
    code: [(u64, u64); 2],
    de: (f64, u64),
    de_over: u64,
    absd: u64,
    neg: u64,
    nan: u64,
    undecided: u64,
}

fn put<T: PartialOrd>(m: &mut (T, u64), v: T, i: u64) {
    if v > m.0 {
        *m = (v, i);
    }
}

impl PathStat {
    fn add(&mut self, b: &[Vec<Bounds>], i: u64, ch: usize, y: &[f32], r: &[f64], vr: &[[f64; 2]; 3], cr: &[[usize; 2]; 3], und: bool) {
        self.undecided += und as u64;
        for j in 0..ch {
            self.n += 1;
            self.neg += (y[j] < 0.0) as u64;
            if y[j].is_nan() {
                self.nan += 1;
                continue;
            }
            let e = (y[j] as f64 - r[j]).abs();
            put(&mut self.abs, e, i);
            self.absd += (e * SRGB_SLOPE > 1.0) as u64;
            for d in 0..2 {
                let dv = (value(d, y[j] as f64) - vr[j][d]).abs();
                put(&mut self.dv[d], dv, i);
                self.over_half[d] += (dv > 0.5) as u64;
                let k = b[d][0].code(y[j]).abs_diff(cr[j][d]) as u64;
                self.hist[d][k.min(2) as usize] += 1;
                put(&mut self.code[d], k, i);
            }
        }
        let c = |j: usize| if ch == 1 { 0 } else { j };
        if (0..ch).all(|j| !y[j].is_nan()) {
            let de = ciede2000(lab([0, 1, 2].map(|j| y[c(j)] as f64)), lab([0, 1, 2].map(|j| r[c(j)])));
            put(&mut self.de, de, i);
            self.de_over += (de > 1.0) as u64;
        }
    }
    fn merge(&mut self, o: &PathStat) {
        self.n += o.n;
        put(&mut self.abs, o.abs.0, o.abs.1);
        put(&mut self.de, o.de.0, o.de.1);
        self.de_over += o.de_over;
        self.absd += o.absd;
        self.neg += o.neg;
        self.nan += o.nan;
        self.undecided += o.undecided;
        for d in 0..2 {
            put(&mut self.dv[d], o.dv[d].0, o.dv[d].1);
            put(&mut self.code[d], o.code[d].0, o.code[d].1);
            self.over_half[d] += o.over_half[d];
            (0..3).for_each(|k| self.hist[d][k] += o.hist[d][k]);
        }
    }
}

const PATH_HEAD: &str = "| path | form | results | max absolute | > 3.035e-4 | max sRGB value | > 0.5 | sRGB codes off by 0 / 1 / 2+ (max) | max PQ value | > 0.5 | PQ codes off by 0 / 1 / 2+ (max) | max CIEDE2000 | > 1 | negative | NaN | undecided inputs |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n";

fn path_line(o: &mut String, path: &str, form: &str, s: &PathStat) {
    let h = |d: usize| format!("{} / {} / {} ({})", s.hist[d][0], s.hist[d][1], s.hist[d][2], s.code[d].0);
    writeln!(o, "| {path} | {form} | {} | {:.3e} | {} | {:.4} | {} | {} | {:.4} | {} | {} | {:.4} | {} | {} | {} | {} |", s.n, s.abs.0, s.absd, s.dv[0].0, s.over_half[0], h(0), s.dv[1].0, s.over_half[1], h(1), s.de.0, s.de_over, s.neg, s.nan, s.undecided).unwrap();
}

/// The reference of one input: values, unquantised codes, codes, undecided.
fn reference(b: &[Vec<Bounds>], p: Path, x: &[f32]) -> ([f64; 3], [[f64; 2]; 3], [[usize; 2]; 3], bool) {
    let r = p.real(x);
    let ch = p.channels();
    let und = (0..ch).any(|j| (0..2).any(|d| b[d][0].undecided(d, r[j])));
    (r, r.map(|r| [value(0, r), value(1, r)]), r.map(|r| [b[0][0].code_real(r), b[1][0].code_real(r)]), und)
}

fn paths(b: &[Vec<Bounds>], dir: &str) {
    let mut o = format!("## Paths from the inputs to the display (gain 1)\n\n{PATH_HEAD}");
    let mut notes = String::new();
    let mut check = String::new();
    for (name, p, n) in PATHS {
        let ch = p.channels();
        let chunk = 1u64 << 18;
        let res = par(n.div_ceil(chunk) as usize, |c| {
            let mut st = vec![PathStat::default(); 5];
            let (mut wrong, mut cf) = ([0u64; 2], [0u64; 2]);
            for i in c as u64 * chunk..((c as u64 + 1) * chunk).min(n) {
                let x = p.input(i);
                let (r, vr, cr, und) = reference(b, p, &x);
                let ys = [p.run(&x, refl_a), p.run(&x, refl_c), p.run(&x, refl_cf), p.run(&x, refl_d), r.map(|v| v as f32)];
                for (s, y) in st.iter_mut().zip(&ys) {
                    s.add(b, i, ch, y, &r, &vr, &cr, und);
                }
                for (k, stable) in [false, true].into_iter().enumerate() {
                    let g = p.generated(&x, stable);
                    wrong[k] += (0..ch).any(|j| g[j].to_bits() != ys[k][j].to_bits() && !(g[j].is_nan() && ys[k][j].is_nan())) as u64;
                }
                for j in 0..ch {
                    cf[0] += (ys[1][j].to_bits() != ys[2][j].to_bits()) as u64;
                    cf[1] += (0..2).any(|d| b[d][0].code(ys[1][j]) != b[d][0].code(ys[2][j])) as u64;
                }
            }
            (st, wrong, cf)
        });
        let mut st = vec![PathStat::default(); 5];
        let (mut wrong, mut cf) = ([0; 2], [0; 2]);
        for (s, w, c) in &res {
            st.iter_mut().zip(s).for_each(|(a, b)| a.merge(b));
            (0..2).for_each(|k| wrong[k] += w[k]);
            (0..2).for_each(|k| cf[k] += c[k]);
        }
        assert_eq!(wrong, [0, 0], "{name}: the path written here differs from the generated functions (default, stable)");
        let mut idx: Vec<u64> = (0..12_000).map(|i| i * (n / 12_000)).collect();
        for (k, s) in st.iter().enumerate() {
            path_line(&mut o, name, FORMS[k].0, s);
            idx.extend([s.abs.1, s.dv[0].1, s.dv[1].1, s.code[0].1, s.code[1].1, s.de.1]);
        }
        let worst = p.input(st[0].dv[0].1);
        writeln!(notes, "* {name}: inputs where the path written here differs in a bit from the generated functions: default {}, stable {}. C and CF: {} results differ in bits, {} in a code. A's largest sRGB error at input {:?}: A {:?}, C {:?}, real {:?}.", wrong[0], wrong[1], cf[0], cf[1], worst, &p.run(&worst, refl_a)[..ch], &p.run(&worst, refl_c)[..ch], &p.real(&worst)[..ch]).unwrap();
        idx.sort_unstable();
        idx.dedup();
        for i in idx {
            let x = p.input(i);
            let (r, _, cr, und) = reference(b, p, &x);
            let bits: Vec<String> = x.iter().map(|v| v.to_bits().to_string()).collect();
            for j in 0..ch {
                if !und {
                    writeln!(check, "{name} {j} {} {} {} {}", bits.join(","), r[j].to_bits(), cr[j][0], cr[j][1]).unwrap();
                }
            }
        }
        println!("path {name} done");
    }
    save(dir, "paths.md", &(o + "\n" + &notes));
    save(dir, "check-paths.txt", &check);
}

// ---- controls ----

fn controls(b: &[Vec<Bounds>], dir: &str) {
    let mut o = String::from("## Controls\n\n");
    let mut all = true;
    let mut say = |name: &str, ok: bool, what: String| {
        all &= ok;
        writeln!(o, "* {}: {name}: {what}", if ok { "pass" } else { "FAIL" }).unwrap();
    };
    let y = pg_body(9.350367546081543, 2.733606015681289e-05);
    say("known failure of A", y.to_bits() == (-0.0078125f32).to_bits(), format!("{y:?}"));

    let slope = pq_log_slope();
    let top = bands()[1].2;
    let run = |b: &[Vec<Bounds>], f: fn(f32) -> f32| {
        let r = par(top as usize / (1 << 23) + 1, |e| {
            let lo = (e as u32) << 23;
            sweep(b, slope, lo, top.min(lo | 0x7F_FFFF), 1, 1, &|i, _| f(f32::from_bits(lo + i as u32)))
        });
        merged(&r).remove(0)
    };
    let w = run(b, refl_w);
    say("the wrong form W violates S1 and E1 in Rkm", w.viol[4] > 0 && w.viol[8] > 0, format!("S1 {} inputs, largest {} codes; E1 {} inputs, largest {:.2}", w.viol[4], w.code[0][0].v, w.viol[8], w.de.v));
    let (p, clean) = (run(b, refl_planted), run(b, refl_o));
    say("one planted value is found, none without it", p.viol[5] == 1 && p.first[5] == Some(50f32.to_bits()) && clean.viol[5] == 0, format!("planted {} (first q {:?}), unchanged {}", p.viol[5], p.first[5].map(f32::from_bits), clean.viol[5]));
    // The table shifted by one code: the boundary of code n takes the q of code n + 1.
    let mut bad = read_bounds(&std::env::args().nth(2).unwrap());
    for t in bad.iter_mut().flatten() {
        t.q.remove(1);
        t.q.push(-1);
    }
    let s = run(&bad, refl_o);
    say("a shifted reference table gives differences for O nearly everywhere", s.diff[0][0] > s.n / 10 * 9, format!("{} of {} inputs, against {} with the right table", s.diff[0][0], s.n, clean.diff[0][0]));

    // Published CIEDE2000 test pairs (Sharma, Wu, Dalal 2005).
    let pairs = [
        ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
        ([50.0, 3.1571, -77.2803], [50.0, 0.0, -82.7485], 2.8615),
        ([50.0, -1.3802, -84.2814], [50.0, 0.0, -82.7485], 1.0),
        ([50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492),
        ([60.2574, -34.0099, 36.2677], [60.4626, -34.1751, 39.4387], 1.2644),
        ([22.7233, 20.0904, -46.694], [23.0331, 14.973, -42.5619], 2.0373),
        ([2.0776, 0.0795, -1.135], [0.9033, -0.0636, -0.5514], 0.9082),
    ];
    let worst = pairs.iter().map(|&(p, q, e): &([f64; 3], [f64; 3], f64)| (ciede2000(p, q) - e).abs()).fold(0.0, f64::max);
    say("CIEDE2000 on 7 published pairs", worst <= 1e-4, format!("largest difference {worst:.1e}"));

    // The encodings against the boundaries computed by oracle.py: value(L_n) = n - 1/2.
    let worst = (0..2).flat_map(|d| b[d][0].lin[1..].iter().enumerate().map(move |(n, &x)| (value(d, x) - (n as f64 + 0.5)).abs()));
    let worst = worst.fold(0.0, f64::max);
    say("encodings agree with the decimal boundaries", worst < 1e-3, format!("largest difference {worst:.1e} codes"));
    save(dir, "controls.md", &o);
    assert!(all, "a control failed:\n{o}");
}

// ---- lavapipe ----

/// The steps of the two `q` samples. Every 512th bit pattern (pre-registered) has nine zero bits at
/// the end, which makes the arithmetic of A more exact than on other inputs; the prime step was added
/// after the first run showed that.
const GPU_STEPS: [(u32, &str); 2] = [(512, "q"), (509, "q-prime")];
const GPU_N: u64 = 1 << 20;

fn gpu_words(name: &str) -> (Path, u64) {
    let p = PATHS.iter().find(|p| p.0 == name).unwrap();
    (p.1, GPU_N)
}

fn gpu_inputs(dir: &str) {
    let write = |name: &str, w: Vec<u32>| std::fs::write(format!("{dir}/{name}"), w.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    for (step, file) in GPU_STEPS {
        write(&format!("{file}.in"), (0..=MAX_BITS / step).map(|i| i * step).collect());
    }
    for (name, file) in [("M2", "km.in"), ("B1", "body.in")] {
        let (p, n) = gpu_words(name);
        write(file, (0..n).flat_map(|i| p.input(i)).map(f32::to_bits).collect());
    }
}

/// Reads the results of crates/generated/tests/reflectance_measures_gpu.rs.
fn gpu(b: &[Vec<Bounds>], dir: &str) {
    let read = |name: &str| -> Vec<f32> {
        std::fs::read(format!("{dir}/{name}")).unwrap_or_else(|e| panic!("{name}: {e}")).chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()
    };
    let names = ["A", "C", "CF", "D"];
    let slope = pq_log_slope();
    let mut o = String::new();
    for (step, file) in GPU_STEPS {
        let y = read(&format!("{file}.out"));
        let n = (MAX_BITS / step + 1) as usize;
        assert_eq!(y.len(), 4 * n);
        let per = |ys: &(dyn Fn(usize, usize) -> f32 + Sync)| -> Vec<Vec<Stat>> {
            bands()
                .iter()
                .map(|&(_, lo, hi)| {
                    let lo = lo.div_ceil(step) * step;
                    sweep(b, slope, lo, hi, step, 4, &|i, f| ys((lo / step) as usize + i as usize, f))
                })
                .collect()
        };
        let q = |i: usize| f32::from_bits(i as u32 * step);
        let cpu = |i: usize, f: usize| FORMS[f].1(q(i));
        o += &report(&format!("Lavapipe, every {step}th binary32 q"), &names, &ranges(&per(&|i, f| y[4 * i + f])));
        o += &report(&format!("CPU, every {step}th binary32 q"), &names, &ranges(&per(&cpu)));
        for f in 0..4 {
            let d: Vec<usize> = (0..n).filter(|&i| y[4 * i + f].to_bits() != cpu(i, f).to_bits()).collect();
            let flushed = d.iter().filter(|&&i| y[4 * i + f] == 0.0 && cpu(i, f).is_subnormal()).count();
            writeln!(o, "* {}: {} of {n} results differ in bits from the CPU; in {flushed} of them the CPU has a subnormal and lavapipe 0", names[f], d.len()).unwrap();
        }
        let fact = (0..n).filter(|&i| y[4 * i].to_bits() != ((1.0 + q(i)) - (q(i) * (q(i) + 2.0)).sqrt()).to_bits()).count();
        writeln!(o, "* A: {fact} of {n} results differ in bits from (1 + q) - sqrt(q (q + 2)) on the CPU\n").unwrap();
    }
    o += PATH_HEAD;
    for (name, file) in [("M2", "km.out"), ("B1", "body.out")] {
        let (p, m) = gpu_words(name);
        let y = read(file);
        assert_eq!(y.len(), 9 * m as usize);
        for (f, form) in ["A", "C", "CF"].into_iter().enumerate() {
            let (mut g, mut c, mut bits) = (PathStat::default(), PathStat::default(), 0);
            for i in 0..m {
                let x = p.input(i);
                let (r, vr, cr, und) = reference(b, p, &x);
                let at = 9 * i as usize + 3 * f;
                let z = p.run(&x, FORMS[f].1);
                g.add(b, i, 3, &y[at..at + 3], &r, &vr, &cr, und);
                c.add(b, i, 3, &z, &r, &vr, &cr, und);
                bits += (0..3).filter(|&j| z[j].to_bits() != y[at + j].to_bits()).count();
            }
            path_line(&mut o, name, &format!("{form} lavapipe ({bits} results differ in bits)"), &g);
            path_line(&mut o, name, &format!("{form} CPU"), &c);
        }
    }
    save(dir, "gpu.md", &o);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    assert!(a.len() == 4, "usage: measure controls|q|gains|paths|explore|gpu-inputs|gpu THRESHOLDS DIR");
    let b = read_bounds(&a[2]);
    let t = std::time::Instant::now();
    match a[1].as_str() {
        "controls" => controls(&b, &a[3]),
        "q" => q_sweep(&b, &a[3]),
        "gains" => gains(&b, &a[3]),
        "paths" => paths(&b, &a[3]),
        "explore" => explore(&b, &a[3]),
        "gpu-inputs" => gpu_inputs(&a[3]),
        "gpu" => gpu(&b, &a[3]),
        p => panic!("unknown phase {p}"),
    }
    println!("{} finished in {:.0} s", a[1], t.elapsed().as_secs_f64());
}
