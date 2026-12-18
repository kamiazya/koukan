//! Research measurements for `docs/research/water-floor.md`: the subnormal floor of the damped
//! water step in binary32. Written by hand. Every test is ignored; run with
//! `cargo test --release --test water_floor -- --ignored --nocapture --test-threads=1`.
//!
//! Nothing here changes the generated code: the cut-off variants below are written in this file
//! only, as alternatives to measure, and none of them is proposed as the step.

use std::hint::black_box;
use std::time::Instant;

use koukan_evident_rng::water::water_tick;
use koukan_nature::water::grid::{Cover, GridWater, N, STEP};
use koukan_nature::water::ripple::Ripples;
use koukan_util::units::Seconds;

const N2: usize = N * N;
const DAMP: f32 = 0.97;
const MIN_NORMAL: f32 = f32::MIN_POSITIVE;
/// The smallest subnormal, 2^-149.
const TINY: f32 = 1.0e-45;

/// A step function. `Generated` is `water_tick` (only for n = 128); the others are written here
/// as `t = around * 0.5 - old; r = t * keep` followed by a cut-off of r.
#[derive(Clone, Copy, Debug)]
enum V {
    Generated,
    /// The current expression, compiled in this file like the cut-offs (the baseline for them).
    Plain,
    /// `r = ±0` (the sign of r) where |r| < ε.
    Eps(f32),
    /// `r = ±0` where the rounded damping did not move the value: r == t, keep < 1, r ≠ 0.
    Damp,
    /// Flush-to-zero and denormals-are-zero emulated on every input and every result.
    Ftz,
}

fn name(v: V) -> String {
    match v {
        V::Generated => "generated water_tick".into(),
        V::Plain => "plain copy (current expression)".into(),
        V::Eps(e) => format!("flush |r| < {e:e}"),
        V::Damp => "damping-aware flush".into(),
        V::Ftz => "FTZ/DAZ emulation".into(),
    }
}

fn step_post<P: Fn(f32, f32, f32) -> f32>(n: usize, now: &[f32], before: &mut [f32], keep: &[f32], post: P) {
    for j in 1..n - 1 {
        for i in 1..n - 1 {
            let k = j * n + i;
            let around = now[k - 1] + now[k + 1] + now[k - n] + now[k + n];
            let t = around * 0.5 - before[k];
            let r = t * keep[k];
            before[k] = post(t, r, keep[k]);
        }
    }
}

fn ftz(x: f32) -> f32 {
    if x != 0.0 && x.abs() < MIN_NORMAL {
        0.0f32.copysign(x)
    } else {
        x
    }
}

fn step_ftz(n: usize, now: &[f32], before: &mut [f32], keep: &[f32]) {
    for j in 1..n - 1 {
        for i in 1..n - 1 {
            let k = j * n + i;
            let a = ftz(ftz(now[k - 1]) + ftz(now[k + 1]));
            let a = ftz(a + ftz(now[k - n]));
            let a = ftz(a + ftz(now[k + n]));
            let t = ftz(ftz(a * 0.5) - ftz(before[k]));
            before[k] = ftz(t * ftz(keep[k]));
        }
    }
}

fn run_step(v: V, n: usize, keep: &[f32], now: &[f32], before: &mut [f32]) {
    match v {
        V::Generated => {
            assert_eq!(n, N);
            water_tick(now.try_into().unwrap(), before.try_into().unwrap(), keep.try_into().unwrap())
        }
        V::Plain => step_post(n, now, before, keep, |_, r, _| r),
        V::Eps(e) => step_post(n, now, before, keep, move |_, r, _| if r.abs() < e { 0.0f32.copysign(r) } else { r }),
        V::Damp => step_post(n, now, before, keep, |t, r, d| {
            if r == t && d < 1.0 && r != 0.0 {
                0.0f32.copysign(r)
            } else {
                r
            }
        }),
        V::Ftz => step_ftz(n, now, before, keep),
    }
}

fn bits_eq(x: &[f32], y: &[f32]) -> bool {
    x.iter().zip(y).all(|(a, b)| a.to_bits() == b.to_bits())
}

/// The state after a step: `now` and `before` after the caller's swap.
#[derive(Clone)]
struct State {
    now: Vec<f32>,
    before: Vec<f32>,
}

impl PartialEq for State {
    fn eq(&self, o: &Self) -> bool {
        bits_eq(&self.now, &o.now) && bits_eq(&self.before, &o.before)
    }
}

impl State {
    fn spike(n: usize, a: f32) -> Self {
        let mut now = vec![0.0f32; n * n];
        now[(n / 2) * n + n / 2] = a;
        State { now, before: vec![0.0f32; n * n] }
    }
    fn advance(&mut self, v: V, n: usize, keep: &[f32]) {
        run_step(v, n, keep, &self.now, &mut self.before);
        std::mem::swap(&mut self.now, &mut self.before);
    }
    fn is_zero(&self) -> bool {
        self.now.iter().chain(&self.before).all(|x| *x == 0.0)
    }
    fn all_subnormal_or_zero(&self) -> bool {
        self.now.iter().chain(&self.before).all(|x| x.abs() < MIN_NORMAL)
    }
    fn scaled(&self, f: f32) -> Self {
        State { now: self.now.iter().map(|x| x * f).collect(), before: self.before.iter().map(|x| x * f).collect() }
    }
    fn max_abs(&self) -> f32 {
        self.now.iter().fold(0.0f32, |m, x| m.max(x.abs()))
    }
    fn nonzero(&self) -> usize {
        self.now.iter().filter(|x| **x != 0.0).count()
    }
    fn subnormal(&self) -> usize {
        self.now.iter().filter(|x| **x != 0.0 && x.abs() < MIN_NORMAL).count()
    }
}

/// `d` on every interior cell of an n × n grid, 0 on the border.
fn keep_uniform(n: usize, d: f32) -> Vec<f32> {
    let mut k = vec![0.0f32; n * n];
    for j in 1..n - 1 {
        for i in 1..n - 1 {
            k[j * n + i] = d;
        }
    }
    k
}

/// Brent's cycle detection on exact states: `(mu, lambda)` with the state at `mu + lambda` equal
/// to the state at `mu`, both least; `Err` with the hare's state if the hare has taken `limit`
/// steps without a repeat. Then, for the largest power of two p with 2p ≤ limit, mu >= p or
/// lambda > p (the tortoise sat at step p while the hare went from p + 1 to 2p).
fn brent<S: Clone + PartialEq>(start: &S, mut f: impl FnMut(&mut S), limit: u64) -> Result<(u64, u64), S> {
    let (mut power, mut lam) = (1u64, 1u64);
    let mut tort = start.clone();
    let mut hare = start.clone();
    f(&mut hare);
    let mut taken = 1u64;
    while tort != hare {
        if power == lam {
            tort = hare.clone();
            power *= 2;
            lam = 0;
        }
        f(&mut hare);
        lam += 1;
        taken += 1;
        if taken >= limit {
            return Err(hare);
        }
    }
    let mut tort = start.clone();
    let mut hare = start.clone();
    for _ in 0..lam {
        f(&mut hare);
    }
    let mut mu = 0u64;
    while tort != hare {
        f(&mut tort);
        f(&mut hare);
        mu += 1;
    }
    Ok((mu, lam))
}

struct Floor {
    mu: u64,
    lambda: u64,
    t_sub: Option<u64>,
    zero: bool,
    max_abs: f32,
    min_nonzero: f32,
    nz_min: usize,
    nz_max: usize,
    normals: usize,
}

/// The periodic part of the iteration of `v` from `start`, and the step at which every height is
/// first zero or subnormal. `Err` with the state after `limit` steps if no period was found.
fn floor(start: &State, v: V, n: usize, keep: &[f32], limit: u64) -> Result<Floor, State> {
    let (mu, lambda) = brent(start, |s: &mut State| s.advance(v, n, keep), limit)?;
    let mut s = start.clone();
    let mut t_sub = None;
    for t in 0..=mu {
        if t_sub.is_none() && s.all_subnormal_or_zero() {
            t_sub = Some(t);
        }
        if t < mu {
            s.advance(v, n, keep);
        }
    }
    let zero = s.is_zero();
    let (mut max_abs, mut min_nonzero, mut nz_min, mut nz_max, mut normals) = (0.0f32, f32::INFINITY, usize::MAX, 0, 0);
    for _ in 0..lambda {
        max_abs = max_abs.max(s.max_abs());
        for x in &s.now {
            if *x != 0.0 {
                min_nonzero = min_nonzero.min(x.abs());
                if x.abs() >= MIN_NORMAL {
                    normals += 1;
                }
            }
        }
        let nz = s.nonzero();
        nz_min = nz_min.min(nz);
        nz_max = nz_max.max(nz);
        s.advance(v, n, keep);
    }
    assert!(s == {
        let mut c = start.clone();
        for _ in 0..mu {
            c.advance(v, n, keep);
        }
        c
    });
    Ok(Floor { mu, lambda, t_sub, zero, max_abs, min_nonzero, nz_min, nz_max, normals })
}

/// 2^e, exactly, for -149 ≤ e ≤ 127 (`powi` divides by 2^-e for negative e, which overflows
/// below -127).
fn pow2(e: i32) -> f32 {
    assert!((-149..=127).contains(&e));
    if e >= -126 {
        f32::from_bits(((e + 127) as u32) << 23)
    } else {
        f32::from_bits(1u32 << (e + 149))
    }
}

fn units(x: f32) -> String {
    if x.is_finite() && x != 0.0 && x.abs() < MIN_NORMAL {
        format!("{x:e} ({} x 2^-149)", (x.abs() / TINY) as u32)
    } else {
        format!("{x:e}")
    }
}

fn print_floor(tag: &str, f: &Result<Floor, State>, limit: u64) {
    match f {
        Err(s) => println!(
            "| {tag} | no period within {limit} steps | state then: max |h| {}, nonzero {}, subnormal {}, zero {} |",
            units(s.max_abs()),
            s.nonzero(),
            s.subnormal(),
            s.is_zero()
        ),
        Ok(f) => println!(
            "| {tag} | mu {} | lambda {} | t_sub {:?} | zero {} | cycle max {} | cycle min nonzero {} | nonzero cells {}..{} | normal heights on cycle {} |",
            f.mu,
            f.lambda,
            f.t_sub,
            f.zero,
            units(f.max_abs),
            if f.min_nonzero.is_finite() { units(f.min_nonzero) } else { "-".into() },
            if f.nz_min == usize::MAX { 0 } else { f.nz_min },
            f.nz_max,
            f.normals
        ),
    }
}

/// H1: every x with `x * d == x` bit for bit, over all 2^32 patterns.
#[test]
#[ignore = "research: docs/research/water-floor.md, H1"]
fn h1_fixed_points_of_the_damping() {
    let physical = GridWater::physical(1.0, Ripples::new(0.225), N);
    let pk = physical.keep()[(N / 2) * N + N / 2];
    for d in [DAMP, DAMP * 0.6, pk] {
        let (mut pos, mut neg, mut normal, mut inf) = (Vec::new(), Vec::new(), 0u64, 0u64);
        for b in 0..=u32::MAX {
            let x = f32::from_bits(b);
            if x.is_nan() || x == 0.0 || (x * d).to_bits() != b {
                continue;
            }
            if x.is_infinite() {
                inf += 1;
            } else if x.abs() < MIN_NORMAL {
                if x > 0.0 { pos.push(b) } else { neg.push(b & 0x7fff_ffff) }
            } else {
                normal += 1;
            }
        }
        let contiguous = pos.iter().enumerate().all(|(i, b)| *b == i as u32 + 1);
        println!(
            "H1 d = {d:e} (bits {:08x}): positive subnormal k fixed: {} values, contiguous from 1: {contiguous}, largest k {:?}; negative set equal: {}; normal fixed: {normal}; infinities fixed: {inf}",
            d.to_bits(),
            pos.len(),
            pos.last(),
            pos == neg
        );
    }
}

/// One block: `steps` steps of `v` from a clone of `s0`; ns per step. The end state is returned
/// for its subnormal and zero counts.
fn timed(s0: &State, v: V, steps: usize, keep: &[f32]) -> (f64, State) {
    let mut s = s0.clone();
    let t = Instant::now();
    for _ in 0..steps {
        s.advance(v, N, keep);
    }
    let e = t.elapsed();
    black_box(&s);
    (e.as_nanos() as f64 / steps as f64, s)
}

const ROUNDS: usize = 9;
const BLOCK: usize = 1000;

/// Interleaved rounds: one discarded warm-up round, then `ROUNDS` rounds, the order rotated by one
/// every round. Per block: ns per step of every kept round, and the end state of the last one.
fn interleave(blocks: &[(&str, &State, V, usize)], keep: &[f32]) -> (Vec<Vec<f64>>, Vec<State>) {
    let m = blocks.len();
    let mut out = vec![Vec::new(); m];
    let mut ends: Vec<State> = blocks.iter().map(|b| b.1.clone()).collect();
    for r in 0..=ROUNDS {
        for o in 0..m {
            let b = (o + r) % m;
            let (_, s0, v, steps) = blocks[b];
            let (ns, end) = timed(s0, v, steps, keep);
            if r > 0 {
                out[b].push(ns);
                ends[b] = end;
            }
        }
    }
    (out, ends)
}

fn median_min_max(v: &[f64]) -> (f64, f64, f64) {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (s[s.len() / 2], s[0], s[s.len() - 1])
}

fn ratio(num: &[f64], den: &[f64]) -> (f64, f64, f64) {
    median_min_max(&num.iter().zip(den).map(|(a, b)| a / b).collect::<Vec<_>>())
}

fn print_blocks(blocks: &[(&str, &State, V, usize)], times: &[Vec<f64>], ends: &[State]) {
    for ((b, t), e) in blocks.iter().zip(times).zip(ends) {
        let (m, lo, hi) = median_min_max(t);
        println!(
            "| {} | {} | {} steps | median {m:.0} ns/step | min {lo:.0} | max {hi:.0} | start: nonzero {}, subnormal {} | end: nonzero {}, subnormal {} |",
            b.0,
            name(b.2),
            b.3,
            b.1.nonzero(),
            b.1.subnormal(),
            e.nonzero(),
            e.subnormal()
        );
    }
}

/// The state of spike(128, 1) under `water_tick` after `t` steps.
fn spike_after(t: usize, keep: &[f32]) -> State {
    let mut s = State::spike(N, 1.0);
    for _ in 0..t {
        s.advance(V::Generated, N, keep);
    }
    s
}

/// H2 and NC2: per-step cost of `water_tick` in the subnormal regime and its controls.
#[test]
#[ignore = "research: docs/research/water-floor.md, H2, NC2"]
fn h2_step_cost() {
    let keep = keep_uniform(N, DAMP);
    let early = State::spike(N, 1.0);
    let late = spike_after(11_000, &keep);
    let normal = late.scaled(pow2(120));
    let normal140 = late.scaled(pow2(127)).scaled(pow2(13));
    let zero = State::spike(N, 0.0);
    let blocks = [
        ("early: steps 1-1000 from spike(128, 1)", &early, V::Generated, BLOCK),
        ("late: steps 11001-12000", &late, V::Generated, BLOCK),
        ("control: late state x 2^120", &normal, V::Generated, BLOCK),
        ("control: late state x 2^140", &normal140, V::Generated, BLOCK),
        ("control: zero field", &zero, V::Generated, BLOCK),
        ("NC2: late state x 2^120, twice the steps", &normal, V::Generated, 2 * BLOCK),
    ];
    let (t, ends) = interleave(&blocks, &keep);
    print_blocks(&blocks, &t, &ends);
    // ns per step of the doubled block, times 2, is the time of the same number of calls doubled.
    let doubled: Vec<f64> = t[5].iter().map(|x| x * 2.0).collect();
    for (label, a, b) in [
        ("H2a late / early", &t[1], &t[0]),
        ("H2b late / (late x 2^120)", &t[1], &t[2]),
        ("    late / (late x 2^140)", &t[1], &t[3]),
        ("H2c zero / (late x 2^120)", &t[4], &t[2]),
        ("NC2 block time, 2000 steps / 1000 steps", &doubled, &t[2]),
    ] {
        let (m, lo, hi) = ratio(a, b);
        println!("{label}: median {m:.2}, min {lo:.2}, max {hi:.2} (per round)");
    }
}

/// The issue's table: largest |h| and nonzero interior cells of spike(128, 1) along the run.
#[test]
#[ignore = "research: docs/research/water-floor.md, reproduction"]
fn reproduce_issue_table() {
    let keep = keep_uniform(N, DAMP);
    let mut s = State::spike(N, 1.0);
    let marks = [1000usize, 3000, 5000, 5500, 6000, 6500, 8000, 10_000, 12_000];
    for t in 1..=12_000usize {
        s.advance(V::Generated, N, &keep);
        if marks.contains(&t) {
            println!("step {t}: max |h| {}, nonzero {}, subnormal {}", units(s.max_abs()), s.nonzero(), s.subnormal());
        }
    }
}

/// H3a and H3c: the floor of spike(128, 1) under `water_tick` and under FTZ emulation.
#[test]
#[ignore = "research: docs/research/water-floor.md, H3a, H3c"]
fn h3a_floor_of_the_issue_case() {
    let keep = keep_uniform(N, DAMP);
    let limit = 1_000_000;
    let start = State::spike(N, 1.0);
    let t0 = Instant::now();
    print_floor("spike(128, 1), water_tick", &floor(&start, V::Generated, N, &keep, limit), limit);
    print_floor("spike(128, 1), FTZ emulation", &floor(&start, V::Ftz, N, &keep, limit), limit);
    println!("elapsed {:?}", t0.elapsed());
}

/// H3b: the floor by grid side and amplitude, for the current expression and for FTZ emulation.
#[test]
#[ignore = "research: docs/research/water-floor.md, H3b"]
fn h3b_floor_by_side_and_amplitude() {
    let limit = 1u64 << 18;
    for n in [8usize, 16, 32, 64, 128] {
        let keep = keep_uniform(n, DAMP);
        for e in [0i32, -64, -120, -140] {
            let a = pow2(e);
            let start = State::spike(n, a);
            for v in [V::Plain, V::Ftz] {
                print_floor(&format!("n {n}, a 2^{e}, {}", name(v)), &floor(&start, v, n, &keep, limit), limit);
            }
        }
    }
}

/// H3b, the entry into the subnormal range: the first step at which every height is zero or
/// subnormal, by side and amplitude, for the current expression.
#[test]
#[ignore = "research: docs/research/water-floor.md, H3b"]
fn h3b_subnormal_entry() {
    for n in [8usize, 16, 32, 64, 128] {
        let keep = keep_uniform(n, DAMP);
        let mut line = String::new();
        for e in [0i32, -64, -120, -140] {
            let mut s = State::spike(n, pow2(e));
            let mut t = 0u64;
            while !s.all_subnormal_or_zero() && t < 100_000 {
                s.advance(V::Plain, n, &keep);
                t += 1;
            }
            line += &format!(" | a 2^{e}: t_sub {t}");
        }
        println!("n {n}{line} |");
    }
}

const CUTS: [V; 5] = [V::Plain, V::Eps(MIN_NORMAL), V::Eps(7.888_609e-31), V::Eps(1e-20), V::Damp];

/// H4a: steps until the state is all zero from spike(128, 1).
#[test]
#[ignore = "research: docs/research/water-floor.md, H4a"]
fn h4a_steps_to_zero() {
    assert_eq!(7.888_609e-31f32.to_bits(), pow2(-100).to_bits());
    let keep = keep_uniform(N, DAMP);
    let limit = 1_000_000u64;
    for v in CUTS.into_iter().chain([V::Ftz]) {
        let mut s = State::spike(N, 1.0);
        let mut t = 0u64;
        while !s.is_zero() && t < limit {
            s.advance(v, N, &keep);
            t += 1;
        }
        println!("H4a {}: {}", name(v), if s.is_zero() { format!("all zero at step {t}") } else { format!("not zero after {limit} steps") });
    }
}

/// `generated_follows_original_grid`'s harness (tests/water.rs `follow`) with the step `v`; with
/// `inject = Some(s)` one height of `v`'s state is moved by 1 ULP after step s. Returns heights
/// compared, heights whose bits differ from the original's, the largest absolute difference, the
/// largest absolute height of the original, and the first step with a difference.
fn follow_variant(mut g: GridWater, pokes: &[(f32, f32, f32)], steps: usize, every: usize, v: V, inject: Option<usize>) -> (usize, usize, f32, f32, Option<usize>) {
    let n = g.side();
    assert_eq!(n, N);
    let keep: Vec<f32> = g.keep().to_vec();
    let mut s = State { now: vec![0.0f32; N2], before: vec![0.0f32; N2] };
    let read = |g: &GridWater| -> Vec<f32> { (0..N2).map(|k| g.height(k % n, k / n)).collect() };
    let (mut bad, mut compared, mut worst, mut peak, mut first) = (0usize, 0usize, 0.0f32, 0.0f32, None);
    for t in 0..steps {
        if t % every == 0 {
            let (x, z, h) = pokes[(t / every) % pokes.len()];
            g.poke(x, z, h);
            s.now = read(&g);
        }
        g.advance(Seconds(g.step()));
        s.advance(v, N, &keep);
        if inject == Some(t) {
            let k = (N / 2) * N + N / 2;
            s.now[k] = f32::from_bits(s.now[k].to_bits() + 1);
        }
        for (a, b) in read(&g).iter().zip(&s.now) {
            peak = peak.max(a.abs());
            if a.to_bits() != b.to_bits() {
                bad += 1;
                worst = worst.max((a - b).abs());
                first = first.or(Some(t));
            }
        }
        compared += N2;
    }
    (compared, bad, worst, peak, first)
}

/// The two grids and the drops of `generated_follows_original_grid`: heights compared, changed,
/// and a per-grid summary.
fn follow_both(v: V, inject: Option<usize>) -> (usize, usize, String) {
    let mut g = GridWater::new(0.99);
    g.cover(&[Cover { x: 0.3, z: 0.2, r: 0.15 }, Cover { x: -0.4, z: -0.1, r: 0.1 }]);
    g.wall(&[[0.0, -0.5, 0.08]]);
    assert_eq!(g.step().to_bits(), STEP.to_bits());
    let border = (g.coord(N / 2), g.coord(0));
    let pokes = [(0.05, -0.02, 0.01), (0.3, 0.2, 0.02), (-0.6, 0.3, 0.005), (border.0, border.1, 0.01)];
    let (c1, b1, w1, p1, f1) = follow_variant(g, &pokes, 1200, 37, v, inject);
    let p = GridWater::physical(1.0, Ripples::new(0.225), N);
    let (c2, b2, w2, p2, f2) = follow_variant(p, &pokes, 1200, 41, v, inject);
    let summary = format!(
        "new: {b1} changed, first at step {f1:?}, largest |diff| {w1:e}, largest |h| {p1:e}; physical: {b2} changed, first at step {f2:?}, largest |diff| {w2:e}, largest |h| {p2:e}"
    );
    (c1 + c2, b1 + b2, summary)
}

/// H4b, H4c and NC3: changed heights over the 1200-step harness, and the 1200-step spike run.
#[test]
#[ignore = "research: docs/research/water-floor.md, H4b, H4c, NC3"]
fn h4b_changed_heights() {
    for at in [40, 600] {
        let (c, b, grids) = follow_both(V::Plain, Some(at));
        println!("NC3 plain copy with 1 ULP at step {at}: {c} heights compared, {b} changed ({grids})");
    }
    let keep = keep_uniform(N, DAMP);
    for v in [V::Generated].into_iter().chain(CUTS).chain([V::Ftz]) {
        let (c, b, grids) = follow_both(v, None);
        let mut base = State::spike(N, 1.0);
        let mut s = base.clone();
        let (mut sb, mut sw) = (0usize, 0.0f32);
        for _ in 0..1200 {
            base.advance(V::Generated, N, &keep);
            s.advance(v, N, &keep);
            for (a, x) in base.now.iter().zip(&s.now) {
                if a.to_bits() != x.to_bits() {
                    sb += 1;
                    sw = sw.max((a - x).abs());
                }
            }
        }
        println!(
            "| {} | harness: {c} heights, {b} changed ({grids}) | spike(128, 1), 1200 steps: {sb} changed, largest |diff| {sw:e} |",
            name(v)
        );
    }
}

/// Where the flush at 1e-20 departs from the original on the `GridWater::new` grid of the
/// harness: per 100 steps, the largest |h| of the variant, its cell and factor, and the original's
/// height there.
#[test]
#[ignore = "research: docs/research/water-floor.md, H4c diagnosis"]
fn h4c_where_the_flush_departs() {
    let mut g = GridWater::new(0.99);
    g.cover(&[Cover { x: 0.3, z: 0.2, r: 0.15 }, Cover { x: -0.4, z: -0.1, r: 0.1 }]);
    g.wall(&[[0.0, -0.5, 0.08]]);
    let border = (g.coord(N / 2), g.coord(0));
    let pokes = [(0.05, -0.02, 0.01), (0.3, 0.2, 0.02), (-0.6, 0.3, 0.005), (border.0, border.1, 0.01)];
    let keep: Vec<f32> = g.keep().to_vec();
    let read = |g: &GridWater| -> Vec<f32> { (0..N2).map(|k| g.height(k % N, k / N)).collect() };
    let mut s = State { now: vec![0.0f32; N2], before: vec![0.0f32; N2] };
    for t in 0..1200 {
        if t % 37 == 0 {
            let (x, z, h) = pokes[(t / 37) % pokes.len()];
            g.poke(x, z, h);
            s.now = read(&g);
        }
        g.advance(Seconds(g.step()));
        s.advance(V::Eps(1e-20), N, &keep);
        if t % 100 == 99 || t == 40 || t == 41 {
            let orig = read(&g);
            let (k, h) = s.now.iter().enumerate().fold((0, 0.0f32), |(bk, bh), (k, x)| if x.abs() > bh { (k, x.abs()) } else { (bk, bh) });
            let diff = orig.iter().zip(&s.now).filter(|(a, b)| a.to_bits() != b.to_bits()).count();
            println!(
                "step {t}: variant max |h| {h:e} at cell ({}, {}), keep {}, original there {:e}; cells differing {diff}",
                k % N,
                k / N,
                keep[k],
                orig[k]
            );
        }
    }
}

/// Discriminates the growth seen in `h4c_where_the_flush_departs`. The difference of two runs of
/// the harness obeys the step itself (the step is linear and the border is never written), with
/// `now` of the difference set to 0 at every drop (the harness re-reads `now` from the original
/// there, but keeps the variant's own `before`). Iterates a unit spike under the current
/// expression with the factors of each grid, with and without that zeroing every `every` steps,
/// and prints the largest |h| along the way.
#[test]
#[ignore = "research: docs/research/water-floor.md, H4c diagnosis"]
fn h4c_growth_of_a_difference() {
    let mut g = GridWater::new(0.99);
    g.cover(&[Cover { x: 0.3, z: 0.2, r: 0.15 }, Cover { x: -0.4, z: -0.1, r: 0.1 }]);
    g.wall(&[[0.0, -0.5, 0.08]]);
    let bare = GridWater::new(0.99);
    let p = GridWater::physical(1.0, Ripples::new(0.225), N);
    let grids: [(&str, Vec<f32>, usize); 4] = [
        ("new, leaves and stone", g.keep().to_vec(), 37),
        ("new, no leaves or stone", bare.keep().to_vec(), 37),
        ("physical", p.keep().to_vec(), 41),
        ("uniform 0.97", keep_uniform(N, DAMP), 37),
    ];
    for (label, keep, every) in &grids {
        for zeroing in [None, Some(*every)] {
            for cell in [(64usize, 64usize), (11, 70)] {
                let mut s = State::spike(N, 0.0);
                s.now[cell.1 * N + cell.0] = 1.0;
                let mut line = String::new();
                for t in 1..=1200usize {
                    if let Some(e) = zeroing {
                        if t % e == 0 {
                            s.now.iter_mut().for_each(|x| *x = 0.0);
                        }
                    }
                    s.advance(V::Plain, N, keep);
                    if t % 200 == 0 {
                        line += &format!(" {t}: {:.2e}", s.max_abs().max(s.before.iter().fold(0.0f32, |m, x| m.max(x.abs()))));
                    }
                }
                println!("{label}, zeroing {zeroing:?}, spike at {cell:?}:{line}");
            }
        }
    }
}

/// H4d: per-step cost of the variants on a normal field, against the plain copy.
#[test]
#[ignore = "research: docs/research/water-floor.md, H4d"]
fn h4d_variant_cost() {
    let keep = keep_uniform(N, DAMP);
    let normal = spike_after(11_000, &keep).scaled(pow2(127)).scaled(pow2(13));
    let late = spike_after(11_000, &keep);
    let mut blocks: Vec<(&str, &State, V, usize)> = [V::Generated].into_iter().chain(CUTS).chain([V::Ftz]).map(|v| ("normal: late state x 2^140", &normal, v, BLOCK)).collect();
    blocks.push(("late: steps 11001-12000", &late, V::Plain, BLOCK));
    blocks.push(("late: steps 11001-12000", &late, V::Damp, BLOCK));
    let (t, ends) = interleave(&blocks, &keep);
    print_blocks(&blocks, &t, &ends);
    for (i, b) in blocks.iter().enumerate() {
        let (m, lo, hi) = ratio(&t[i], &t[1]);
        println!("{} on {}: / plain copy on normal: median {m:.3}, min {lo:.3}, max {hi:.3}", name(b.2), b.0);
    }
}

/// NC1: the cycle detector on planted cycles, and on the grid with keep = 0.
#[test]
#[ignore = "research: docs/research/water-floor.md, NC1"]
fn nc1_cycle_detector() {
    for (mu, lam) in [(0u64, 1u64), (0, 7), (5, 1), (13, 1), (100, 37), (1000, 1024), (3, 4096), (4097, 3)] {
        let f = |x: &mut u64| *x = if *x < mu { *x + 1 } else { mu + (*x - mu + 1) % lam };
        let got = brent(&0u64, f, 1 << 20);
        println!("NC1 planted (mu {mu}, lambda {lam}): detected {got:?}");
        assert_eq!(got, Ok((mu, lam)));
    }
    // A period longer than the limit is reported as not found, not as some shorter period.
    let lam = 1u64 << 21;
    let got = brent(&0u64, |x: &mut u64| *x = (*x + 1) % lam, 1 << 20);
    println!("NC1 planted (mu 0, lambda {lam}), limit 2^20: detected {got:?}");
    assert!(got.is_err());
    let n = 16;
    let keep = vec![0.0f32; n * n];
    let f = floor(&State::spike(n, 1.0), V::Plain, n, &keep, 1000);
    print_floor("NC1 n 16, keep 0", &f, 1000);
    let f = f.ok().expect("a period");
    assert!(f.zero && f.lambda == 1);
}
