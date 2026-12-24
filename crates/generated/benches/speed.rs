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
//! Rust `f32`, as in tests/sumi.rs), and for the colour helpers the CPU reading of the original
//! WGSL in tests/common/color_reading.rs, for the brush stroke the CPU reading of the original WGSL
//! in tests/common/brush_reading.rs (`pow` as Rust's `powf`, its exponent 2 hidden by `black_box`, so
//! that the libm is called; an ordinary build computes `w * w`), for the stroke marks the CPU reading of
//! the original WGSL in tests/common/marks_reading.rs (Rust's `powf`, `exp` and `sin`; the generated
//! `cv_stroke_paint` is its parts composed with Rust's `powf` and `sin`), and for the colour grading the copy
//! of the original Rust (crates/original/koukan-art/src/grading.rs) on the glam stand-in
//! tests/common/glam_shim.rs. The sky row has no original to time: the original
//! computes its Rayleigh coefficients inside the private constructor of `Atmosphere`.

use koukan_evident_rng as generated;
use koukan_nature::water::grid::{GridWater, N};
use koukan_util::rng as original;
use koukan_util::units::Seconds;
use std::hint::black_box;
use std::time::{Duration, Instant};

#[path = "../tests/common/color_reading.rs"]
mod color_original;

#[path = "../tests/common/brush_reading.rs"]
mod brush_original;

// tests/common/marks_reading.rs names the two readings it builds on by these names.
use brush_original as brush_orig;
use color_original as color_orig;

#[path = "../tests/common/marks_reading.rs"]
mod marks_original;

// The copy of the original colour grading says `use glam::{Mat3, Vec3, Vec4}`; this crate stands
// in for glam, as in tests/grading.rs.
extern crate self as glam;

#[path = "../tests/common/glam_shim.rs"]
mod glam_shim;
pub use glam_shim::{Mat3, Vec3, Vec4};

#[path = "../../original/koukan-art/src/grading.rs"]
#[allow(dead_code)]
mod grading_original;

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

    // Colour helpers: one colour (three channels) or one point per call.
    use generated::color as c;
    let points: Vec<[f32; 2]> = triples.iter().map(|t| [t[0] * 1024.0 - 512.0, t[1] * 1024.0 - 512.0]).collect();
    let labs: Vec<[f32; 3]> = triples.iter().map(|t| [t[0], t[1] * 0.52 - 0.24, t[2] * 0.52 - 0.32]).collect();
    row("colour `oklab` (L, a, b)", "CPU reading of `oklab`", triples.len(),
        || { for &[r, g, b] in &triples { let (r, g, b) = black_box((r, g, b)); black_box([c::oklab_l(r, g, b), c::oklab_a(r, g, b), c::oklab_b(r, g, b)]); } },
        || { for &t in &triples { black_box(color_original::oklab(black_box(t))); } });
    row("colour `oklab_cbrt` (three per call)", "`pow(max(x, 0.0), 1.0 / 3.0)` (Rust `powf`), three per call", triples.len(),
        || { for &[r, g, b] in &triples { let (r, g, b) = black_box((r, g, b)); black_box([c::oklab_cbrt(r), c::oklab_cbrt(g), c::oklab_cbrt(b)]); } },
        || { for &t in &triples { black_box(black_box(t).map(color_original::pow_third)); } });
    // The original's `oklab` with its cube root line replaced by the generated cube root: three
    // cube roots per colour instead of the nine of the three generated functions (GAPS.md 31).
    row("colour `oklab` of the original with `oklab_cbrt`", "CPU reading of `oklab`", triples.len(),
        || { for &t in &triples { black_box(color_original::oklab_with(black_box(t), c::oklab_cbrt)); } },
        || { for &t in &triples { black_box(color_original::oklab(black_box(t))); } });
    row("colour `from_oklab` (r, g, b)", "CPU reading of `from_oklab`", labs.len(),
        || { for &[l, a, b] in &labs { let (l, a, b) = black_box((l, a, b)); black_box([c::from_oklab_r(l, a, b), c::from_oklab_g(l, a, b), c::from_oklab_b(l, a, b)]); } },
        || { for &t in &labs { black_box(color_original::from_oklab(black_box(t))); } });
    row("colour `luma`", "CPU reading of `luma`", triples.len(),
        || { for &[r, g, b] in &triples { let (r, g, b) = black_box((r, g, b)); black_box(c::luma(r, g, b)); } },
        || { for &t in &triples { black_box(color_original::luma(black_box(t))); } });
    row("colour `hash21`", "CPU reading of `hash21`", points.len(),
        || { for &[x, y] in &points { let (x, y) = black_box((x, y)); black_box(c::hash21(x, y)); } },
        || { for &p in &points { black_box(color_original::hash21(black_box(p))); } });
    row("colour `value_noise`", "CPU reading of `value_noise`", points.len(),
        || { for &[x, y] in &points { let (x, y) = black_box((x, y)); black_box(c::value_noise(x, y)); } },
        || { for &p in &points { black_box(color_original::value_noise(black_box(p))); } });

    // Brush stroke: one (t, speed, wide, half_len) per call, both functions.
    let strokes: Vec<[f32; 4]> = seeds
        .iter()
        .map(|&x| {
            let u = |k: u32| ((x >> (16 * k)) & 0xFFFF) as f32 / 65536.0;
            [3.0 * u(0) - 1.5, u(1), 4.0 * u(2), 4.0 * u(3)]
        })
        .collect();
    use generated::brush as b;
    row("brush stroke (`cv_stroke_lift`, `cv_stroke_width`)", "CPU reading of the original WGSL", strokes.len(),
        || { for &[t, s, w, h] in &strokes { let (t, s, w, h) = black_box((t, s, w, h)); black_box([b::cv_stroke_lift(s), b::cv_stroke_width(t, s, w, h)]); } },
        || { for &[t, s, w, h] in &strokes { let (t, s, w, h) = black_box((t, s, w, h)); black_box([brush_original::cv_stroke_lift(s), brush_original::cv_stroke_width(t, s, w, h)]); } });

    // Colour grading: one temperature per call, the 9 entries of `white_balance`; one vignette
    // per call, its three computed parameters.
    use generated::grading as gr;
    let temps: Vec<f32> = seeds.iter().map(|&x| (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0).collect();
    row("grading `white_balance` (9 entries)", "`grading::white_balance` (glam stand-in)", temps.len(),
        || { for &t in &temps { let t = black_box(t); black_box([
            gr::white_balance_00(t), gr::white_balance_01(t), gr::white_balance_02(t),
            gr::white_balance_10(t), gr::white_balance_11(t), gr::white_balance_12(t),
            gr::white_balance_20(t), gr::white_balance_21(t), gr::white_balance_22(t)]); } },
        || { for &t in &temps { black_box(grading_original::white_balance(black_box(t))); } });
    let vignettes: Vec<([f32; 3], u32, u32)> = seeds
        .iter()
        .map(|&x| {
            let u = |k: u32| ((x >> (16 * k)) & 0xFFFF) as f32 / 65536.0 * 2.0 - 0.5;
            ([u(0), u(1), u(2)], ((x >> 48) & 0x3FFF) as u32, ((x >> 34) & 0x3FFF) as u32)
        })
        .collect();
    row("grading vignette (mid point, radius, aspect)", "`grading::vignette_parameters` (glam stand-in)", vignettes.len(),
        || { for &([m, r, f], w, h) in &vignettes { let (m, r, f, w, h) = black_box((m, r, f, w, h)); black_box([gr::vignette_mid_point(m, r, f), gr::vignette_radius(r, f), gr::vignette_aspect(r, w, h)]); } },
        || { for &([m, r, f], w, h) in &vignettes { let v = grading_original::Vignette { mid_point: m, roundness: r, feather: f }; black_box(grading_original::vignette_parameters(black_box(v), black_box(w), black_box(h))); } });

    // Stroke marks: eight arguments per call, every one random (bend and split read the first
    // four and six).
    use generated::marks as m;
    let marks: Vec<[f32; 8]> = seeds
        .iter()
        .map(|&x| {
            let u = |k: u32| (((x.rotate_left(8 * k)) >> 40) as f32) / (1u64 << 24) as f32;
            [2.0 * u(0) - 0.5, 3.0 * u(1) - 1.5, 2.0 * u(2) - 0.5, 16.0 * u(3) - 8.0, 16.0 * u(4) - 8.0, 8.0 * u(5), u(6), 4.0 * u(7) - 2.0]
        })
        .collect();
    row("stroke mark `cv_stroke_bend`", "CPU reading of the original WGSL", marks.len(),
        || { for p in &marks { let p = black_box(*p); black_box(m::cv_stroke_bend(p[0], p[1], p[2], p[3])); } },
        || { for p in &marks { let p = black_box(*p); black_box(marks_original::cv_stroke_bend(p[0], p[1], p[2], p[3])); } });
    row("stroke mark `cv_stroke_split`", "CPU reading of the original WGSL", marks.len(),
        || { for p in &marks { let p = black_box(*p); black_box(m::cv_stroke_split(p[0], p[1], p[2], p[3], p[4], p[5])); } },
        || { for p in &marks { let p = black_box(*p); black_box(marks_original::cv_stroke_split(p[0], p[1], p[2], p[3], p[4], p[5])); } });
    row("stroke mark `cv_stroke_outline`", "CPU reading of the original WGSL", marks.len(),
        || { for p in &marks { let p = black_box(*p); black_box(m::cv_stroke_outline(p[0], p[1], p[2], p[3], p[4], p[5], p[7], p[6])); } },
        || { for p in &marks { let p = black_box(*p); black_box(marks_original::cv_stroke_outline(p[0], p[1], p[2], p[3], p[4], p[5], p[7], p[6])); } });
    row("stroke mark `cv_stroke_paint` (generated parts with Rust's `powf` and `sin`)", "CPU reading of the original WGSL", marks.len(),
        || { for p in &marks { let [a, t, speed, v, u, wide, h2, h3] = black_box(*p);
            let along = m::cv_stroke_paint_along(t);
            let rise = along.powf(m::cv_stroke_paint_exponent(speed));
            let wave = m::cv_stroke_paint_phase(v, wide, h2).sin();
            black_box(m::cv_stroke_paint_compose(a, along, speed, u, wide, h3, rise, wave, m::cv_stroke_paint_start_heap(along), m::cv_stroke_paint_end_heap(along, speed))); } },
        || { for p in &marks { let [a, t, speed, v, u, wide, h2, h3] = black_box(*p); black_box(marks_original::cv_stroke_paint(a, t, speed, v, u, wide, h2, h3)); } });
}
