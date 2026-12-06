//! Speed of the generated kernels against the originals on the CPU. Written by hand.
//!
//! Each row times a batch of calls of the generated code and of the original on the same
//! inputs, `REPS` times, alternating the two, and prints the median time per call and the
//! ratio generated / original as a Markdown table. A measurement on one machine, not a claim:
//! the numbers move with the CPU, the load and the compiler. Run with `cargo bench --bench speed`
//! (the bench profile, optimized).
//!
//! The originals: `koukan_util::rng` and `koukan_nature::water::grid::GridWater` from
//! ../original, and for sumi the CPU reading of the original WGSL line (the same expression in
//! Rust `f32`, as in tests/sumi.rs). The sky row has no original to time: the original computes
//! its Rayleigh coefficients inside the private constructor of `Atmosphere`.

use koukan_evident_rng as generated;
use koukan_nature::water::grid::{GridWater, N};
use koukan_util::rng as original;
use koukan_util::units::Seconds;
use std::hint::black_box;
use std::time::{Duration, Instant};

const REPS: usize = 31;
const N2: usize = N * N;

/// SplitMix64 from `seed`, only to spread the inputs (independent of both implementations).
fn spread(seed: u64, count: usize) -> Vec<u64> {
    let mut s = seed;
    (0..count)
        .map(|_| {
            s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        })
        .collect()
}

fn median(mut v: Vec<Duration>) -> Duration {
    v.sort();
    v[v.len() / 2]
}

/// Times `generated` and `original` (each one batch of `calls` calls) `REPS` times, alternating,
/// after one warm-up run each; prints one table row.
fn row(name: &str, original_name: &str, calls: usize, mut generated: impl FnMut(), mut original: impl FnMut()) {
    generated();
    original();
    let mut g = Vec::with_capacity(REPS);
    let mut o = Vec::with_capacity(REPS);
    for _ in 0..REPS {
        let t = Instant::now();
        generated();
        g.push(t.elapsed());
        let t = Instant::now();
        original();
        o.push(t.elapsed());
    }
    let per = |d: Duration| d.as_secs_f64() * 1e9 / calls as f64;
    let (g, o) = (per(median(g)), per(median(o)));
    println!("| {name} | {original_name} | {g:.3} | {o:.3} | {:.3} |", g / o);
}

fn main() {
    const K: usize = 1 << 16;
    let seeds = spread(0x7370_6565_64, K);
    let words: Vec<u32> = seeds.iter().map(|&s| s as u32).collect();
    let units: Vec<f32> = seeds.iter().map(|&s| (s >> 40) as f32 * (1.0 / 16_777_216.0)).collect();

    println!("CPU speed, median of {REPS} runs (ns per call; ratio < 1 means the generated code is faster)");
    println!();
    println!("| kernel | original | generated ns | original ns | generated / original |");
    println!("|---|---|---:|---:|---:|");

    row("rng seed (`Rng::new`)", "`koukan_util::rng::Rng::new`", K,
        || { for &s in &seeds { black_box(generated::Rng::new(black_box(s)).state()); } },
        || { for &s in &seeds { black_box(original::Rng::new(black_box(s)).state()); } });
    let calls = 1 << 20;
    row("rng `next_u32`", "`Rng::next_u32`", calls,
        || { let mut r = generated::Rng::new(black_box(42)); for _ in 0..calls { black_box(r.next_u32()); } },
        || { let mut r = original::Rng::new(black_box(42)); for _ in 0..calls { black_box(r.next_u32()); } });
    row("rng `next_f32`", "`Rng::next_f32`", calls,
        || { let mut r = generated::Rng::new(black_box(42)); for _ in 0..calls { black_box(r.next_f32()); } },
        || { let mut r = original::Rng::new(black_box(42)); for _ in 0..calls { black_box(r.next_f32()); } });
    row("rng `signed`", "`Rng::signed`", calls,
        || { let mut r = generated::Rng::new(black_box(42)); for _ in 0..calls { black_box(r.signed()); } },
        || { let mut r = original::Rng::new(black_box(42)); for _ in 0..calls { black_box(r.signed()); } });
    row("`mix64`", "`rng::mix64`", K,
        || { for &s in &seeds { black_box(generated::mix64(black_box(s))); } },
        || { for &s in &seeds { black_box(original::mix64(black_box(s))); } });
    row("`unit_of`", "`rng::unit_of`", K,
        || { for &s in &seeds { black_box(generated::unit_of(black_box(s))); } },
        || { for &s in &seeds { black_box(original::unit_of(black_box(s))); } });
    row("`mix32`", "`rng::mix32`", K,
        || { for &w in &words { black_box(generated::mix32(black_box(w))); } },
        || { for &w in &words { black_box(original::mix32(black_box(w))); } });
    row("`xorshift32`", "`rng::xorshift32`", calls,
        || { let mut x = black_box(1u32); for _ in 0..calls { black_box(generated::xorshift32(&mut x)); } },
        || { let mut x = black_box(1u32); for _ in 0..calls { black_box(original::xorshift32(&mut x)); } });
    row("`xorshift64`", "`rng::xorshift64`", calls,
        || { let mut x = black_box(1u64); for _ in 0..calls { black_box(generated::xorshift64(&mut x)); } },
        || { let mut x = black_box(1u64); for _ in 0..calls { black_box(original::xorshift64(&mut x)); } });

    // Sky: the generated code only (see the module comment).
    let mut t = Vec::with_capacity(REPS);
    for _ in 0..REPS {
        let s = Instant::now();
        for _ in 0..K / 10 {
            for k in 0..10 {
                black_box(generated::sky::rayleigh_band(black_box(k)));
            }
        }
        t.push(s.elapsed());
    }
    let ns = median(t).as_secs_f64() * 1e9 / (K / 10 * 10) as f64;
    println!("| sky `rayleigh_band` | none callable (private, inside `Atmosphere::new`) | {ns:.3} | — | — |");

    // Water: 200 steps from a drop in the middle of `GridWater::new(0.99)`, per step.
    const STEPS: usize = 200;
    let mut start = GridWater::new(0.99);
    start.poke(0.05, -0.02, 0.01);
    let keep: Vec<f32> = start.keep().to_vec();
    let poked: Vec<f32> = (0..N2).map(|k| start.height(k % N, k / N)).collect();
    row("water step (128 × 128)", "`GridWater::advance` (one tick)", STEPS,
        || {
            let mut now = poked.clone();
            let mut before = vec![0.0f32; N2];
            let k: &[f32; N2] = keep.as_slice().try_into().unwrap();
            for _ in 0..STEPS {
                {
                    let a: &[f32; N2] = now.as_slice().try_into().unwrap();
                    let b: &mut [f32; N2] = before.as_mut_slice().try_into().unwrap();
                    generated::water::water_tick(black_box(a), b, k);
                }
                std::mem::swap(&mut now, &mut before);
            }
            black_box(&now);
        },
        || {
            let mut g = start.clone();
            for _ in 0..STEPS {
                g.advance(Seconds(g.step()));
            }
            black_box(g.height(N / 2, N / 2));
        });

    // Sumi: the three channels of one pixel per call.
    let k = [(0.90f32 / 0.035f32).ln(), (0.87f32 / 0.037f32).ln(), (0.80f32 / 0.045f32).ln()];
    let triples: Vec<[f32; 3]> = units.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
    row("sumi ink (r, g, b)", "CPU reading of the `fs_sumi` line", triples.len(),
        || {
            for &[p, w, v] in &triples {
                let (p, w, v) = black_box((p, w, v));
                black_box([
                    generated::sumi::sumi_ink_r(p, w, v),
                    generated::sumi::sumi_ink_g(p, w, v),
                    generated::sumi::sumi_ink_b(p, w, v),
                ]);
            }
        },
        || {
            for &[p, w, v] in &triples {
                let (p, w, v) = black_box((p, w, v));
                black_box(k.map(|k| p * w * (-v * k).exp()));
            }
        });
}
