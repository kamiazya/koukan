//! The generated water step (src/water.rs) against the original (koukan-nature, feature water,
//! `water::grid`) and against the Lean model's vectors. Written by hand.
//!
//! The original's step, `GridWater::tick`, is private. Two comparisons:
//! * `original_tick` below is a copy of its device branch (the original koukan sources,
//!   commit 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-nature/src/water/grid.rs),
//!   with the fields `self.now`, `self.before`, `self.keep`, `self.n` as parameters and no other
//!   change; it is run on arbitrary fields, including every kind of f32 bit pattern;
//! * the original type itself (`GridWater::new` and `GridWater::physical`, unmodified, through the
//!   path dependency) is run step by step with `advance(Seconds(step))` (one tick each), and its
//!   heights are compared with the generated step run on the same state.

use koukan_evident_rng::water::{water_flush, water_tick};
use koukan_nature::water::grid::{Cover, GridWater, N, STEP};
use koukan_nature::water::ripple::Ripples;
use koukan_util::units::Seconds;

const N2: usize = N * N;

/// Copy of the device branch of `GridWater::tick` (see the module comment).
fn original_tick(n: usize, now: &mut Vec<f32>, before: &mut Vec<f32>, keep: &[f32]) {
    for j in 1..n - 1 {
        for i in 1..n - 1 {
            let k = j * n + i;
            let around = now[k - 1] + now[k + 1] + now[k - n] + now[k + n];
            before[k] = (around * 0.5 - before[k]) * keep[k];
        }
    }
    std::mem::swap(now, before);
}

/// The generated step, then the caller's swap.
fn generated_tick(now: &mut Vec<f32>, before: &mut Vec<f32>, keep: &[f32]) {
    let k: &[f32; N2] = keep.try_into().expect("keep has N² cells");
    {
        let b: &mut [f32; N2] = before.as_mut_slice().try_into().expect("before has N² cells");
        let a: &[f32; N2] = now.as_slice().try_into().expect("now has N² cells");
        water_tick(a, b, k);
    }
    std::mem::swap(now, before);
}

fn xs32(mut x: u32) -> u32 {
    x ^= x << 13;
    x ^= x >> 17;
    x ^ (x << 5)
}

/// `count` successive states of xorshift32 after `seed` (as `xsWords` in KoukanEvident/Gen/Water.lean).
fn xs_words(count: usize, seed: u32) -> Vec<u32> {
    let mut x = seed;
    (0..count)
        .map(|_| {
            x = xs32(x);
            x
        })
        .collect()
}

/// `(w >> 8) · 2^-23 - 1`, in [-1, 1) (exact).
fn unit_of(w: u32) -> f32 {
    (w >> 8) as f32 * (1.0 / 8_388_608.0) - 1.0
}

/// `unit_of(w) · 2^e`, `e = v % 61 - 30` (exact).
fn scaled_of(w: u32, v: u32) -> f32 {
    unit_of(w) * f32::from_bits((127 + v % 61 - 30) << 23)
}

/// 0, DAMP = 0.97, DAMP · UNDER_PAD, or a value in [0, 1), chosen by `w % 4`.
fn factor_of(w: u32) -> f32 {
    match w % 4 {
        0 => 0.0,
        1 => 0.97,
        2 => 0.97_f32 * 0.6_f32,
        _ => (w >> 8) as f32 * (1.0 / 16_777_216.0),
    }
}

fn fnv1a(words: impl IntoIterator<Item = u32>) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for w in words {
        for b in w.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// The inputs of `waterInputs` in KoukanEvident/Gen/Water.lean.
fn vector_inputs() -> Vec<(&'static str, Vec<f32>, Vec<f32>, Vec<f32>)> {
    let zero = vec![0.0f32; N2];
    let mut spike = zero.clone();
    spike[(N / 2) * N + N / 2] = 1.0;
    let pair = |a: u32, b: u32| -> Vec<f32> {
        xs_words(N2, a).into_iter().zip(xs_words(N2, b)).map(|(w, v)| scaled_of(w, v)).collect()
    };
    vec![
        ("zero", zero.clone(), zero.clone(), vec![0.97; N2]),
        ("spike", spike, zero, vec![0.97; N2]),
        (
            "unit",
            xs_words(N2, 1).into_iter().map(unit_of).collect(),
            xs_words(N2, 2).into_iter().map(unit_of).collect(),
            xs_words(N2, 3).into_iter().map(factor_of).collect(),
        ),
        ("scaled", pair(4, 5), pair(6, 7), xs_words(N2, 8).into_iter().map(factor_of).collect()),
    ]
}

/// The lines of water-vectors.txt that start with `kind` (`water` or `flush`); every line is one
/// of the two.
fn vector_lines(kind: &str) -> Vec<&'static str> {
    let text = include_str!("water-vectors.txt");
    assert!(text.lines().all(|l| l.starts_with("water ") || l.starts_with("flush ")), "unexpected line");
    text.lines().filter(|l| l.split(' ').next() == Some(kind)).collect()
}

/// The generated function leaves the model's bits (`lake exe generate water-vectors`, the IR
/// program evaluated in binary32 with round-to-nearest-even) in `before`.
#[test]
fn generated_matches_model_vectors() {
    let expected: Vec<(String, u64)> = vector_lines("water")
        .into_iter()
        .map(|l| {
            let f: Vec<&str> = l.split(' ').collect();
            assert_eq!((f[0], f[2]), ("water", "16384"), "unexpected line {l}");
            (f[1].to_string(), u64::from_str_radix(f[3], 16).expect("hex hash"))
        })
        .collect();
    let inputs = vector_inputs();
    assert_eq!(inputs.len(), expected.len());
    for ((name, now, mut before, keep), (ename, ehash)) in inputs.into_iter().zip(expected) {
        assert_eq!(name, ename);
        let before_arr: &mut [f32; N2] = before.as_mut_slice().try_into().unwrap();
        water_tick(now.as_slice().try_into().unwrap(), before_arr, keep.as_slice().try_into().unwrap());
        let h = fnv1a(before.iter().map(|x| x.to_bits()));
        println!("water model vector {name}: generated fnv1a64 {h:016x}, model {ehash:016x}");
        assert_eq!(h, ehash, "vector {name}");
    }
}

/// The generated flush on one array of N² heights.
fn generated_flush(v: &mut [f32]) {
    let a: &mut [f32; N2] = v.try_into().expect("N² cells");
    water_flush(a);
}

/// The bit patterns of `flushSpecials` in KoukanEvident/Gen/Water.lean.
const FLUSH_SPECIALS: [u32; 20] = [
    0x0000_0000, 0x8000_0000, 0x0000_0001, 0x8000_0001, 0x007F_FFFF, 0x807F_FFFF, 0x0080_0000, 0x8080_0000,
    0x0080_0001, 0x8080_0001, 0x3F80_0000, 0xBF80_0000, 0x7F7F_FFFF, 0xFF7F_FFFF, 0x7F80_0000, 0xFF80_0000,
    0x7FC0_0000, 0xFFC0_0000, 0x7F80_0001, 0xFFC0_0005,
];

/// The inputs of `flushInputs` in KoukanEvident/Gen/Water.lean, as bit patterns.
fn flush_inputs() -> Vec<(&'static str, Vec<u32>)> {
    vec![
        ("raw", xs_words(N2, 9)),
        ("small", xs_words(N2, 10).into_iter().map(|w| w & 0x807F_FFFF).collect()),
        ("edge", (0..N2 as u32).map(|k| (if k % 2 == 0 { 0 } else { 1 << 31 }) + 0x007F_F000 + k / 2).collect()),
        ("special", (0..N2).map(|k| FLUSH_SPECIALS[k % FLUSH_SPECIALS.len()]).collect()),
    ]
}

/// The expected flush of one bit pattern (`flushValue_of_normal`, `flushValue_of_small`), written
/// on the bits: kept if the exponent field is not zero, else the zero of the sign.
fn flush_bits(x: u32) -> u32 {
    if x & 0x7F80_0000 != 0 { x } else { x & 0x8000_0000 }
}

/// The generated flush leaves the model's bits (the `flush` lines of water-vectors.txt).
#[test]
fn flush_matches_model_vectors() {
    let expected = vector_lines("flush");
    let inputs = flush_inputs();
    assert_eq!(inputs.len(), expected.len());
    for ((name, words), line) in inputs.into_iter().zip(expected) {
        let f: Vec<&str> = line.split(' ').collect();
        assert_eq!((f[1], f[2]), (name, "16384"), "unexpected line {line}");
        let ehash = u64::from_str_radix(f[3], 16).expect("hex hash");
        let mut v: Vec<f32> = words.iter().map(|w| f32::from_bits(*w)).collect();
        generated_flush(&mut v);
        let h = fnv1a(bits(&v));
        println!("water flush model vector {name}: generated fnv1a64 {h:016x}, model {ehash:016x}");
        assert_eq!(h, ehash, "flush vector {name}");
    }
}

/// The boundary of the flush, pattern by pattern: 2^-126 and its neighbours with both signs, the
/// least subnormal, the zeros, the infinities, the largest finite values, and quiet and
/// signalling NaNs with payloads (their bits are kept).
#[test]
fn flush_boundaries() {
    let cases: [(u32, u32); 20] = [
        (0x0080_0000, 0x0080_0000), // 2^-126, the least normal: kept
        (0x8080_0000, 0x8080_0000), // -2^-126: kept
        (0x0080_0001, 0x0080_0001), // above 2^-126: kept
        (0x8080_0001, 0x8080_0001),
        (0x007F_FFFF, 0x0000_0000), // the largest subnormal: +0
        (0x807F_FFFF, 0x8000_0000), // its negative: -0
        (0x0000_0001, 0x0000_0000), // the least subnormal, 2^-149: +0
        (0x8000_0001, 0x8000_0000), // -2^-149: -0
        (0x0000_0019, 0x0000_0000), // 25 · 2^-149, the floor of koukan #30: +0
        (0x0000_0000, 0x0000_0000), // +0 kept
        (0x8000_0000, 0x8000_0000), // -0 kept
        (0x7F80_0000, 0x7F80_0000), // +inf
        (0xFF80_0000, 0xFF80_0000), // -inf
        (0x7F7F_FFFF, 0x7F7F_FFFF), // f32::MAX
        (0xFF7F_FFFF, 0xFF7F_FFFF),
        (0x3F80_0000, 0x3F80_0000), // 1
        (0x7FC0_0000, 0x7FC0_0000), // quiet NaN
        (0xFFC0_0005, 0xFFC0_0005), // negative quiet NaN with a payload
        (0x7F80_0001, 0x7F80_0001), // signalling NaN
        (0xFFBF_FFFF, 0xFFBF_FFFF), // negative signalling NaN, largest payload
    ];
    let mut v = vec![0.0f32; N2];
    for (i, (x, _)) in cases.iter().enumerate() {
        v[i * 811] = f32::from_bits(*x);
    }
    generated_flush(&mut v);
    for (i, (x, want)) in cases.iter().enumerate() {
        assert_eq!(v[i * 811].to_bits(), *want, "flush of {x:08x}");
        assert_eq!(flush_bits(*x), *want, "flush_bits of {x:08x}");
    }
    assert!(v.iter().enumerate().all(|(k, h)| k % 811 == 0 || h.to_bits() == 0), "other cells changed");
    println!("water flush boundaries: {} patterns", cases.len());
}

/// Every one of the 2^32 bit patterns, in arrays of N² cells: the generated flush keeps the
/// pattern if its exponent field is not zero and gives the zero of its sign otherwise. Release
/// only (about 4.3·10^9 cells).
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn flush_every_f32() {
    let mut v = vec![0.0f32; N2];
    let mut changed = 0u64;
    for block in 0..(1u64 << 32) / N2 as u64 {
        let base = (block * N2 as u64) as u32;
        for (k, h) in v.iter_mut().enumerate() {
            *h = f32::from_bits(base + k as u32);
        }
        generated_flush(&mut v);
        for (k, h) in v.iter().enumerate() {
            let x = base + k as u32;
            assert_eq!(h.to_bits(), flush_bits(x), "flush of {x:08x}");
            changed += u64::from(h.to_bits() != x);
        }
    }
    println!("water flush every f32: 4294967296 patterns, {changed} changed (the nonzero subnormals)");
    assert_eq!(changed, 2 * ((1 << 23) - 1));
}

/// The first step at which every height of both arrays is zero, from a unit spike in the middle of
/// a bowl with `keep = 0.97` (0 on the border), with `water_flush` on both arrays after every
/// `every`-th step (`None`: never), up to `limit` steps; and the state at the end.
fn steps_to_zero(every: Option<usize>, limit: usize) -> (Option<usize>, Vec<f32>) {
    let mut keep = vec![0.0f32; N2];
    for j in 1..N - 1 {
        for i in 1..N - 1 {
            keep[j * N + i] = 0.97;
        }
    }
    let mut now = vec![0.0f32; N2];
    let mut before = vec![0.0f32; N2];
    now[(N / 2) * N + N / 2] = 1.0;
    for s in 1..=limit {
        generated_tick(&mut now, &mut before, &keep);
        if every.is_some_and(|e| s % e == 0) {
            generated_flush(&mut now);
            generated_flush(&mut before);
        }
        if now.iter().chain(&before).all(|h| *h == 0.0) {
            return (Some(s), now);
        }
    }
    (None, now)
}

/// With the flush the damped field reaches zero (one start, the spike of koukan #30); without it,
/// it does not, and stays at subnormal values.
#[test]
fn flush_reaches_zero() {
    for (every, want) in [(1, 5505), (16, 5504), (64, 5568), (256, 5632)] {
        let (got, _) = steps_to_zero(Some(every), 7000);
        println!("water flush every {every} steps: all zero from step {got:?}");
        assert_eq!(got, Some(want), "flush every {every}");
    }
    let (got, now) = steps_to_zero(None, 6000);
    let nonzero = now.iter().filter(|h| **h != 0.0).count();
    let subnormal = now.iter().filter(|h| **h != 0.0 && h.abs() < f32::MIN_POSITIVE).count();
    println!("water without flush: step 6000, {nonzero} nonzero heights in now, {subnormal} of them subnormal");
    assert_eq!(got, None);
    assert!(nonzero > 0 && subnormal == nonzero);
}

/// Fields for the comparison with the copy: per kind, `count` triples (now, before, keep).
fn fields(kind: u32, seed: u32) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let w = |s: u32| xs_words(N2, s);
    let raw = |s: u32| w(s).into_iter().map(f32::from_bits).collect::<Vec<_>>();
    let special = |s: u32| {
        const S: [f32; 12] = [
            0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN, f32::MAX, -f32::MAX,
            f32::MIN_POSITIVE, 1.0e-45, -1.0e-45, 1.0, -1.0,
        ];
        w(s).into_iter().map(|x| if x % 3 == 0 { S[(x >> 2) as usize % S.len()] } else { unit_of(x) }).collect()
    };
    match kind {
        // values in [-1, 1) and the original's factors
        0 => (w(seed).into_iter().map(unit_of).collect(), w(seed ^ 1).into_iter().map(unit_of).collect(),
              w(seed ^ 2).into_iter().map(factor_of).collect()),
        // magnitudes from 2^-30 to 2^30
        1 => (
            w(seed).into_iter().zip(w(seed ^ 3)).map(|(a, b)| scaled_of(a, b)).collect(),
            w(seed ^ 1).into_iter().zip(w(seed ^ 4)).map(|(a, b)| scaled_of(a, b)).collect(),
            w(seed ^ 2).into_iter().map(factor_of).collect(),
        ),
        // every bit pattern: NaNs, infinities, zeros, subnormals, all exponents
        2 => (raw(seed), raw(seed ^ 1), raw(seed ^ 2)),
        // special values mixed with values in [-1, 1)
        _ => (special(seed), special(seed ^ 1), special(seed ^ 2)),
    }
}

/// The number of cells whose bits differ, and how many of those are NaN in both.
fn differ(x: &[f32], y: &[f32]) -> (usize, usize) {
    let d: Vec<(f32, f32)> = x.iter().zip(y).filter(|(a, b)| a.to_bits() != b.to_bits()).map(|(a, b)| (*a, *b)).collect();
    (d.len(), d.iter().filter(|(a, b)| a.is_nan() && b.is_nan()).count())
}

fn bits(v: &[f32]) -> impl Iterator<Item = u32> + '_ {
    v.iter().map(|x| x.to_bits())
}

/// One step of the copy of the original and of the generated function, on 4 kinds × 250
/// triples of fields; then 200 steps from 4 of them. Every cell of both arrays: equal bits, except
/// that where both results are NaN their bits (payload and sign) may differ. Rust does not fix
/// the bits of a NaN result (it depends on how LLVM orders the operands of a commutative `+` or
/// `*`; see `nan_bits_depend_on_operand_order`), and the IR's binary32 model returns one NaN.
#[test]
fn generated_equals_copy_of_original() {
    let mut mismatched = 0usize;
    let mut nan_only = 0usize;
    let mut per_kind = [0usize; 4];
    let mut cells = 0usize;
    let (mut hin, mut hout) = (Vec::new(), Vec::new());
    for kind in 0..4u32 {
        for t in 0..250u32 {
            let (now, before, keep) = fields(kind, 0x5741_0000 + kind * 1000 + t * 7 + 1);
            let (mut a1, mut b1) = (now.clone(), before.clone());
            let (mut a2, mut b2) = (now.clone(), before.clone());
            original_tick(N, &mut a1, &mut b1, &keep);
            generated_tick(&mut a2, &mut b2, &keep);
            let (m, nan) = differ(&a1, &a2);
            let (m2, nan2) = differ(&b1, &b2);
            mismatched += m + m2;
            nan_only += nan + nan2;
            per_kind[kind as usize] += m + m2;
            cells += 2 * N2;
            hin.extend(bits(&now).chain(bits(&before)).chain(bits(&keep)));
            hout.extend(bits(&a2));
        }
        let (now, before, keep) = fields(kind, 0x5741_ffff - kind);
        let (mut a1, mut b1) = (now.clone(), before.clone());
        let (mut a2, mut b2) = (now, before);
        for _ in 0..200 {
            original_tick(N, &mut a1, &mut b1, &keep);
            generated_tick(&mut a2, &mut b2, &keep);
            let (m, nan) = differ(&a1, &a2);
            let (m2, nan2) = differ(&b1, &b2);
            mismatched += m + m2;
            nan_only += nan + nan2;
            per_kind[kind as usize] += m + m2;
            cells += 2 * N2;
        }
    }
    println!("water copy: mismatched per kind {per_kind:?}, of which both NaN {nan_only}");
    println!(
        "water copy: {cells} cells compared, {mismatched} mismatched, input fnv1a64 {:016x}, output fnv1a64 {:016x}",
        fnv1a(hin),
        fnv1a(hout)
    );
    assert_eq!(mismatched, nan_only, "a mismatch that is not NaN in both");
    assert_eq!(per_kind[..2], [0, 0], "a mismatch on finite inputs");
}

/// Where both factors of the last product `(around * 0.5 - before[k]) * keep[k]` are NaN, the
/// copy of the original and the generated function return the payload of different operands
/// in this build (printed; on rustc 1.97.1 x86_64 release: the original keep's, the generated
/// the other's). Asserted: both results are NaN.
#[test]
fn nan_bits_depend_on_operand_order() {
    let k = (N / 2) * N + N / 2;
    let nan = |p: u32| f32::from_bits(0x7fc0_0000 | p);
    let now = vec![1.0f32; N2];
    let mut before = vec![1.0f32; N2];
    let mut keep = vec![0.5f32; N2];
    before[k] = nan(5);
    keep[k] = nan(6);
    let (mut a1, mut b1) = (now.clone(), before.clone());
    let (mut a2, mut b2) = (now, before);
    original_tick(N, &mut a1, &mut b1, &keep);
    generated_tick(&mut a2, &mut b2, &keep);
    println!(
        "water NaN bits, before[k] = {:08x}, keep[k] = {:08x}: original {:08x}, generated {:08x}",
        nan(5).to_bits(),
        nan(6).to_bits(),
        a1[k].to_bits(),
        a2[k].to_bits()
    );
    assert!(a1[k].is_nan() && a2[k].is_nan());
}

/// Runs the original `g` and the generated step side by side for `steps` steps of
/// `advance(Seconds(g.step()))`, poking the original every `every` steps at `pokes` in turn
/// (a poke changes `now` only: `lag` is 0 for these grids); returns the number of mismatched
/// heights over all steps and cells.
fn follow(g: GridWater, pokes: &[(f32, f32, f32)], steps: usize, every: usize) -> (usize, usize) {
    follow_flushing(g, pokes, steps, every, false)
}

/// `follow`, and with `flush` also `water_flush` on both generated arrays after every step.
fn follow_flushing(mut g: GridWater, pokes: &[(f32, f32, f32)], steps: usize, every: usize, flush: bool) -> (usize, usize) {
    let n = g.side();
    assert_eq!(n, N);
    let keep: Vec<f32> = g.keep().to_vec();
    let mut now = vec![0.0f32; N2];
    let mut before = vec![0.0f32; N2];
    let read = |g: &GridWater| -> Vec<f32> { (0..N2).map(|k| g.height(k % n, k / n)).collect() };
    let mut bad = 0;
    let mut compared = 0;
    for s in 0..steps {
        if s % every == 0 {
            let (x, z, h) = pokes[(s / every) % pokes.len()];
            g.poke(x, z, h);
            now = read(&g);
        }
        g.advance(Seconds(g.step()));
        generated_tick(&mut now, &mut before, &keep);
        if flush {
            generated_flush(&mut now);
            generated_flush(&mut before);
        }
        bad += bits(&read(&g)).zip(bits(&now)).filter(|(x, y)| x != y).count();
        compared += N2;
    }
    (compared, bad)
}

/// The original type, unmodified: `GridWater::new` (1/60 s, DAMP = 0.97) with leaves and stones,
/// and `GridWater::physical` (the device's stepping, here 128 cells a side), 1200 steps each,
/// with drops near the middle, under a leaf and on the border row.
#[test]
fn generated_follows_original_grid() {
    let extent = 0.99;
    let mut g = GridWater::new(extent);
    g.cover(&[Cover { x: 0.3, z: 0.2, r: 0.15 }, Cover { x: -0.4, z: -0.1, r: 0.1 }]);
    g.wall(&[[0.0, -0.5, 0.08]]);
    assert_eq!(g.step().to_bits(), STEP.to_bits());
    let border = (g.coord(N / 2), g.coord(0));
    let pokes = [(0.05, -0.02, 0.01), (0.3, 0.2, 0.02), (-0.6, 0.3, 0.005), (border.0, border.1, 0.01)];
    let (c1, b1) = follow(g, &pokes, 1200, 37);
    let p = GridWater::physical(1.0, Ripples::new(0.225), N);
    println!("water physical: step {} s, courant {}", p.step(), p.courant());
    let (c2, b2) = follow(p, &pokes, 1200, 41);
    println!("water original grid: new {c1} heights, {b1} mismatched; physical {c2} heights, {b2} mismatched");
    assert_eq!(b1 + b2, 0);
}

/// The harness of `generated_follows_original_grid` with `water_flush` after every step: no height
/// of these runs is subnormal, so the flush changes nothing and the heights still equal the
/// original's bit for bit.
#[test]
fn generated_follows_original_grid_with_flush() {
    let mut g = GridWater::new(0.99);
    g.cover(&[Cover { x: 0.3, z: 0.2, r: 0.15 }, Cover { x: -0.4, z: -0.1, r: 0.1 }]);
    g.wall(&[[0.0, -0.5, 0.08]]);
    let border = (g.coord(N / 2), g.coord(0));
    let pokes = [(0.05, -0.02, 0.01), (0.3, 0.2, 0.02), (-0.6, 0.3, 0.005), (border.0, border.1, 0.01)];
    let (c1, b1) = follow_flushing(g, &pokes, 1200, 37, true);
    let p = GridWater::physical(1.0, Ripples::new(0.225), N);
    let (c2, b2) = follow_flushing(p, &pokes, 1200, 41, true);
    println!("water original grid with flush: new {c1} heights, {b1} mismatched; physical {c2} heights, {b2} mismatched");
    assert_eq!(b1 + b2, 0);
}

/// An observation about the original, not about the port: the border cells are never written,
/// so after a drop on the border row their two copies (in `now` and `before`) are swapped
/// forever and the border height alternates between the drop's lift and 0, feeding waves into the
/// interior every second step. A drop in the middle dies out (0.97^1200 ≈ 1.4e-16 of the start).
#[test]
fn original_border_keeps_alternating() {
    let run = |x: f32, z: f32| {
        let mut g = GridWater::new(0.99);
        g.poke(x, z, 0.01);
        let lift = g.height(N / 2, 0);
        let mut e = Vec::new();
        for s in 0..1201 {
            g.advance(Seconds(STEP));
            if s >= 1199 {
                e.push((g.height(N / 2, 0), g.energy()));
            }
        }
        (lift, e)
    };
    let g = GridWater::new(0.99);
    let (lift, border) = run(g.coord(N / 2), g.coord(0));
    let (_, middle) = run(0.0, 0.0);
    println!(
        "water border drop: lift {lift:e}; after 1200 and 1201 steps border height {:e}, {:e}, energy {:e}, {:e}; middle drop energy {:e}",
        border[0].0, border[1].0, border[0].1, border[1].1, middle[1].1
    );
    assert!(lift > 0.0);
    assert_eq!([border[0].0, border[1].0].map(f32::to_bits), [lift.to_bits(), 0]);
    assert!(border[0].1 > 1e6 * middle[1].1);
}
