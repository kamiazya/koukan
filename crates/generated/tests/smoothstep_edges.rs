//! Research, not a check of a claim: candidate realisations of a smoothstep whose rounded edges
//! may coincide, measured against the generated code (docs/research/smoothstep-edges.md). Written
//! by hand. Nothing here changes src/; every candidate is a copy of the generated expression with
//! one change. Ignored by default: `candidates` (about three minutes on 3 threads) measures the
//! results, `candidate_speed` the time per call; run with
//! `cargo test --release --test smoothstep_edges -- --ignored --nocapture --test-threads=1`.
//! The GPU half is `print_edges_on_gpu` in tests/gpu.rs.
//!
//! Candidates, for `print_steps` (`smoothstep(0.5 - soft, 0.5 + soft, f)`) and for the tail of
//! `cv_stroke_outline` (`1 - smoothstep(-soft, 0.0, sd)`):
//! * `cur`: the generated code;
//! * `a1`, `a2`: `soft` clamped below, `if soft < m { m } else { soft }`, before the edges; for print
//!   `m` is the f32 after 2^-26 (`a1`, the smallest `m` that works under round to nearest) or 2^-25
//!   (`a2`, where `0.5 - m` is exact); for the outline `m` is the f32 after 0 (`a1`) or the smallest
//!   normal 2^-126 (`a2`);
//! * `b`: guarded, `d = hi - lo; if d <= 0 { step(lo, x) } else { the generated clamp of (x - lo) / d }`,
//!   with `step(lo, x) = x < lo ? 0 : 1`;
//! * `c`: the generated expression with the clamp's comparisons reordered so that a NaN quotient
//!   gives 0: `if q > 0 { if q < 1 { q } else { 1 } } else { 0 }`.

use koukan_evident_rng::marks::cv_stroke_outline;
use koukan_evident_rng::print::print_steps;
use std::thread;

const THREADS: u64 = 3;
const NAMES: [&str; 5] = ["cur", "a1", "a2", "b", "c"];
const STEPS: [f32; 5] = [3.0, 4.0, 5.0, 6.0, 8.0];
/// 2^-20, the top of the exhaustive range of `soft`.
const SOFT_TOP: u32 = 0x3580_0000;

fn par<T: Send>(n: u64, f: impl Fn(u64, u64) -> T + Sync) -> Vec<T> {
    thread::scope(|s| {
        let f = &f;
        let hs: Vec<_> = (0..THREADS).map(|t| s.spawn(move || f(n * t / THREADS, n * (t + 1) / THREADS))).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    })
}

/// The generated clamp to [0, 1] (`clamp` by its WGSL definition with `<`): a NaN passes through.
fn clamp_cur(q: f32) -> f32 {
    if 1.0 < q {
        1.0
    } else if q < 0.0 {
        0.0
    } else {
        q
    }
}

/// Candidate `c`'s clamp: a NaN gives 0.
fn clamp_c(q: f32) -> f32 {
    if q > 0.0 {
        if q < 1.0 {
            q
        } else {
            1.0
        }
    } else {
        0.0
    }
}

fn cubic(u: f32) -> f32 {
    (u * u) * (3.0 - 2.0 * u)
}

/// The smoothstep of candidate `k` (index into NAMES) on edges `lo`, `hi` already rounded, for
/// the candidates that differ in the smoothstep itself (`cur`, `b`, `c`).
fn smooth(k: usize, lo: f32, hi: f32, x: f32) -> f32 {
    let d = hi - lo;
    let u = match k {
        3 => {
            if d <= 0.0 {
                if x < lo {
                    0.0
                } else {
                    1.0
                }
            } else {
                clamp_cur((x - lo) / d)
            }
        }
        4 => clamp_c((x - lo) / d),
        _ => clamp_cur((x - lo) / d),
    };
    cubic(u)
}

fn clamp_below(soft: f32, m: f32) -> f32 {
    if soft < m {
        m
    } else {
        soft
    }
}

/// `print_steps` by candidate `k`, written as the generated code (src/print.rs) is.
fn print_k(k: usize, l: f32, steps: f32, soft: f32) -> f32 {
    let soft = match k {
        1 => clamp_below(soft, f32::from_bits(0x3280_0001)),
        2 => clamp_below(soft, f32::from_bits(0x3300_0000)),
        _ => soft,
    };
    let s = l * steps;
    let fl = s.floor();
    let f = s - fl;
    let k = smooth(k, 0.5 - soft, 0.5 + soft, f);
    (fl + k) / steps
}

/// The tail of `cv_stroke_outline` by candidate `k`: `1 - smoothstep(-soft, 0, sd)`, with the
/// generated edges `(sd + soft) / (0 + soft)`.
fn outline_k(k: usize, sd: f32, soft: f32) -> f32 {
    let soft = match k {
        1 => clamp_below(soft, f32::from_bits(1)),
        2 => clamp_below(soft, f32::MIN_POSITIVE),
        _ => soft,
    };
    // The generated code computes (sd + soft) / (0 + soft), i.e. x - lo and hi - lo with lo = -soft
    // and hi = 0 rewritten (marks-manifest.json negated_operands_rewritten).
    let d = 0.0 + soft;
    let u = match k {
        3 => {
            if d <= 0.0 {
                if sd < -soft {
                    0.0
                } else {
                    1.0
                }
            } else {
                clamp_cur((sd + soft) / d)
            }
        }
        4 => clamp_c((sd + soft) / d),
        _ => clamp_cur((sd + soft) / d),
    };
    1.0 - cubic(u)
}

/// A total order on the f32 values with -0 = +0, for ULP distances between finite values.
fn ord(x: f32) -> i64 {
    let b = i64::from(x.to_bits() & 0x7FFF_FFFF);
    if x.is_sign_negative() {
        -b
    } else {
        b
    }
}

/// Per candidate: NaN results; results that differ in bits from `cur` where `cur` is not NaN, and
/// their largest ULP distance; and the results where `cur` is NaN, as (smallest, largest).
#[derive(Clone, Copy)]
struct Tally {
    nan: u64,
    differ: u64,
    max_ulp: i64,
    at_nan_min: f32,
    at_nan_max: f32,
}

impl Tally {
    fn new() -> Self {
        Tally { nan: 0, differ: 0, max_ulp: 0, at_nan_min: f32::INFINITY, at_nan_max: f32::NEG_INFINITY }
    }

    fn add(&mut self, cur: f32, v: f32) {
        self.nan += u64::from(v.is_nan());
        if cur.is_nan() {
            self.at_nan_min = self.at_nan_min.min(v);
            self.at_nan_max = self.at_nan_max.max(v);
        } else if v.to_bits() != cur.to_bits() {
            self.differ += 1;
            self.max_ulp = self.max_ulp.max(if v.is_nan() { i64::MAX } else { (ord(v) - ord(cur)).abs() });
        }
    }

    fn merge(mut self, o: Tally) -> Tally {
        self.nan += o.nan;
        self.differ += o.differ;
        self.max_ulp = self.max_ulp.max(o.max_ulp);
        self.at_nan_min = self.at_nan_min.min(o.at_nan_min);
        self.at_nan_max = self.at_nan_max.max(o.at_nan_max);
        self
    }
}

fn report(what: &str, n: u64, t: &[Tally; 5]) {
    for (k, name) in NAMES.iter().enumerate() {
        let at_nan = if t[0].nan > 0 && k > 0 { format!(", where cur is NaN: [{:?}, {:?}]", t[k].at_nan_min, t[k].at_nan_max) } else { String::new() };
        println!("edges {what}: {name}: {n} inputs, {} NaN, {} differ from cur where cur is not NaN (max {} ULP){at_nan}", t[k].nan, t[k].differ, t[k].max_ulp);
    }
}

/// Runs `f(k, i)` for every candidate `k` on the inputs `0..n` and tallies them against `cur`.
fn tally(n: u64, f: impl Fn(usize, u64) -> f32 + Sync) -> [Tally; 5] {
    par(n, |lo, hi| {
        let mut t = [Tally::new(); 5];
        for i in lo..hi {
            let cur = f(0, i);
            for (k, tk) in t.iter_mut().enumerate() {
                tk.add(cur, f(k, i));
            }
        }
        t
    })
    .into_iter()
    .reduce(|a, b| std::array::from_fn(|k| a[k].merge(b[k])))
    .unwrap()
}

/// Decreases of `l -> print_k(k, l, steps, soft)` over every f32 `l` in [0, 1] in increasing
/// order, comparing each result with the last one that is not NaN; and the NaN results.
fn monotone(k: usize, steps: f32, soft: f32) -> (u64, u64) {
    let n = 0x3F80_0001u64;
    let parts = par(n, |lo, hi| {
        let (mut first, mut last, mut dec, mut nan) = (None, None::<f32>, 0u64, 0u64);
        for b in lo..hi {
            let v = print_k(k, f32::from_bits(b as u32), steps, soft);
            if v.is_nan() {
                nan += 1;
                continue;
            }
            if let Some(p) = last {
                dec += u64::from(v < p);
            }
            first.get_or_insert(v);
            last = Some(v);
        }
        (first, last, dec, nan)
    });
    let (mut prev, mut dec, mut nan) = (None::<f32>, 0u64, 0u64);
    for (first, last, d, n) in parts {
        if let (Some(p), Some(f)) = (prev, first) {
            dec += u64::from(f < p);
        }
        dec += d;
        nan += n;
        prev = last.or(prev);
    }
    (dec, nan)
}

/// The median over `REPS` runs of the time per call of `f` on `inputs`, in ns; each run sums the
/// result bits so that no call can be dropped.
fn time_ns(inputs: &[[f32; 3]], f: impl Fn(f32, f32, f32) -> f32) -> f64 {
    const REPS: usize = 21;
    let mut ts: Vec<f64> = (0..REPS)
        .map(|_| {
            let t = std::time::Instant::now();
            let mut acc = 0u32;
            for p in std::hint::black_box(inputs) {
                acc = acc.wrapping_add(f(p[0], p[1], p[2]).to_bits());
            }
            std::hint::black_box(acc);
            t.elapsed().as_secs_f64() * 1e9 / inputs.len() as f64
        })
        .collect();
    ts.sort_by(f64::total_cmp);
    ts[REPS / 2]
}

/// Prediction C1 of docs/research/smoothstep-edges.md: the time per call of each print candidate
/// on 2^22 random inputs in the tested ranges (l in [0, 1), steps in STEPS, soft in [0, 0.5)), one
/// thread, median of 21 runs; the generated function itself as `generated`. Run alone
/// (`--exact --test-threads=1`): a measurement, nothing is asserted.
#[test]
#[ignore]
fn candidate_speed() {
    let mut s = 0x5EED_0F_5EEDu64;
    let mut unit = || {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        (s.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f32 / (1u64 << 24) as f32
    };
    let inputs: Vec<[f32; 3]> = (0..1 << 22).map(|_| [unit(), STEPS[(unit() * 5.0) as usize], 0.5 * unit()]).collect();
    for round in 0..2 {
        let g = time_ns(&inputs, print_steps);
        let t = [
            time_ns(&inputs, |l, n, w| print_k(0, l, n, w)),
            time_ns(&inputs, |l, n, w| print_k(1, l, n, w)),
            time_ns(&inputs, |l, n, w| print_k(2, l, n, w)),
            time_ns(&inputs, |l, n, w| print_k(3, l, n, w)),
            time_ns(&inputs, |l, n, w| print_k(4, l, n, w)),
        ];
        let r: Vec<String> = NAMES.iter().zip(&t).map(|(name, v)| format!("{name} {v:.3} ns ({:.3} of cur)", v / t[0])).collect();
        println!("edges speed, round {round}, {} inputs: generated {g:.3} ns; {}", inputs.len(), r.join(", "));
    }
}

#[test]
#[ignore]
fn candidates() {
    // The candidates' `cur` is the generated code: checked on the boundary points of the study.
    for &w in &[0u32, 1, 0x0080_0000, 0x3280_0000, 0x3280_0001, 0x3300_0000, 0x3C00_0000] {
        let soft = f32::from_bits(w);
        for &(l, n) in &[(0.125f32, 4.0f32), (0.3, 5.0), (0.2, 3.0)] {
            let (g, c) = (print_steps(l, n, soft), print_k(0, l, n, soft));
            assert!(g.to_bits() == c.to_bits() || (g.is_nan() && c.is_nan()), "print cur at ({l}, {n}, {w:08x})");
        }
        for &u in &[2.0f32, 1.999, 2.001, 0.0, 3.0] {
            let qx = u.abs() - 2.0;
            let sd = if qx > 0.0 { (qx * qx).sqrt() } else { qx };
            let (g, c) = (cv_stroke_outline(u, 0.0, 1.0, 2.0, soft, 0.0, 0.0, 0.3), outline_k(0, sd, soft));
            assert!(g.to_bits() == c.to_bits() || (g.is_nan() && c.is_nan()), "outline cur at ({u}, {w:08x})");
        }
    }

    // Exhaustive over soft in [0, 2^-20] at points where fract(l * steps) = 1/2, at the f32 on
    // each side of l = 1/8, and at two generic points.
    let pts: [(f32, f32); 9] = [
        (0.125, 4.0),
        (0.375, 4.0),
        (0.3, 5.0),
        (0.0625, 8.0),
        (0.25, 6.0),
        (f32::from_bits(0.125f32.to_bits() - 1), 4.0),
        (f32::from_bits(0.125f32.to_bits() + 1), 4.0),
        (0.2, 3.0),
        (0.6, 5.0),
    ];
    let n = (u64::from(SOFT_TOP) + 1) * pts.len() as u64;
    let t = tally(n, |k, i| {
        let (l, s) = pts[(i % pts.len() as u64) as usize];
        print_k(k, l, s, f32::from_bits((i / pts.len() as u64) as u32))
    });
    report("print, soft in [0, 2^-20] x 9 points", n, &t);

    // Grid over the normal range: soft every 4096th bit pattern in [2^-20, 0.5), steps in STEPS,
    // l every f32 in [0, 1] whose low 20 bits are 0.
    let softs: Vec<u32> = (SOFT_TOP..0x3F00_0000).step_by(4096).collect();
    let ls: Vec<u32> = (0..=0x3F80_0000u32).step_by(1 << 20).collect();
    let n = (softs.len() * STEPS.len() * ls.len()) as u64;
    let t = tally(n, |k, i| {
        let (j, i) = ((i % ls.len() as u64) as usize, i / ls.len() as u64);
        let (m, i) = ((i % 5) as usize, i / 5);
        print_k(k, f32::from_bits(ls[j]), STEPS[m], f32::from_bits(softs[i as usize]))
    });
    report(&format!("print, grid ({} soft in [2^-20, 0.5) x 5 steps x {} l)", softs.len(), ls.len()), n, &t);

    // Monotonicity in l, over every f32 l in [0, 1].
    for &(s, w) in &[(4.0f32, 0x3280_0000u32), (4.0, 0x3000_0000), (4.0, 0x3280_0001), (4.0, 0), (5.0, 0x3E00_0000)] {
        let r: Vec<String> = (0..5).map(|k| {
            let (d, nan) = monotone(k, s, f32::from_bits(w));
            format!("{} {d} decreases, {nan} NaN", NAMES[k])
        }).collect();
        println!("edges print monotone in l at steps {s}, soft {w:08x}: {}", r.join("; "));
    }

    // Outside the tested range: negative and NaN soft.
    for &w in &[0x8000_0000u32, 0xB280_0000, 0xBE00_0000, 0x7FC0_0000] {
        for &(l, s) in &[(0.125f32, 4.0f32), (0.1, 4.0), (0.2, 4.0)] {
            let r: Vec<String> = (0..5).map(|k| format!("{} {:?}", NAMES[k], print_k(k, l, s, f32::from_bits(w)))).collect();
            println!("edges print at ({l}, {s}, soft {w:08x}): {}", r.join(", "));
        }
    }

    // The outline's tail: exhaustive over soft in [0, 2^-20] at seven sd.
    let sds = [0.0f32, -0.0, 1e-3, -1e-3, f32::from_bits(1), -f32::from_bits(1), -1.0];
    let n = (u64::from(SOFT_TOP) + 1) * sds.len() as u64;
    let t = tally(n, |k, i| outline_k(k, sds[(i % sds.len() as u64) as usize], f32::from_bits((i / sds.len() as u64) as u32)));
    report("outline, soft in [0, 2^-20] x 7 sd", n, &t);
    // Grid over the normal range: soft every 4096th bit pattern in [2^-20, 1], sd in [-2, 2] by 1/512.
    let softs: Vec<u32> = (SOFT_TOP..=0x3F80_0000).step_by(4096).collect();
    let n = softs.len() as u64 * 2049;
    let t = tally(n, |k, i| outline_k(k, -2.0 + (i % 2049) as f32 / 512.0, f32::from_bits(softs[(i / 2049) as usize])));
    report(&format!("outline, grid ({} soft in [2^-20, 1] x 2049 sd)", softs.len()), n, &t);
    for &w in &[0x8000_0000u32, 0xBE00_0000, 0x7FC0_0000] {
        for &sd in &[0.0f32, -0.5, 0.5] {
            let r: Vec<String> = (0..5).map(|k| format!("{} {:?}", NAMES[k], outline_k(k, sd, f32::from_bits(w)))).collect();
            println!("edges outline at (sd {sd}, soft {w:08x}): {}", r.join(", "));
        }
    }
}
