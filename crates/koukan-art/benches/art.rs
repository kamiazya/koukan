//! Benchmarks of the per-pixel parts of a painter, evaluated over a tile the way a CPU
//! reference or a fallback draws it: pigment mixing (`Kubelka–Munk`, plain and stable), ink wash,
//! colour conversion, brush strokes and printmaking steps.
//!
//! Run locally with `cargo bench -p koukan-art --bench art` (wall time, divan), or with
//! `cargo codspeed build -p koukan-art --bench art && cargo codspeed run`.
//!
//! Each benchmark visits every pixel of a `SIDE × SIDE` tile with inputs that vary from pixel to
//! pixel (so nothing folds at compile time) and returns a sum over the results (so nothing is
//! dropped). The tile is 256 cells a side: 65,536 evaluations per call.

use divan::{Bencher, black_box};
use koukan_art::brush::cv_stroke_width;
use koukan_art::color::{from_oklab, oklab, value_noise};
use koukan_art::marks::{cv_stroke_outline, cv_stroke_paint};
use koukan_art::pigment::{pg_km, pg_km_stable};
use koukan_art::print::print_steps;
use koukan_art::sumi::sumi_ink;

fn main() {
    divan::main();
}

const SIDE: usize = 256;

/// Visits the tile and sums `f(u, v)` with `u` and `v` from 0 to 1.
fn tile(f: impl Fn(f32, f32) -> f32) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "SIDE is 256")]
    let step = black_box(1.0 / SIDE as f32);
    let mut sum = 0.0;
    for j in 0..SIDE {
        for i in 0..SIDE {
            #[expect(clippy::cast_precision_loss, reason = "indices below 2^24")]
            let (u, v) = (i as f32 * step, j as f32 * step);
            sum += f(u, v);
        }
    }
    sum
}

const ULTRAMARINE: [f32; 3] = [0.08, 0.12, 0.55];
const SIENNA: [f32; 3] = [0.55, 0.28, 0.12];

#[divan::bench]
fn pigment_mix(bencher: Bencher) {
    bencher.bench_local(|| tile(|u, v| pg_km(ULTRAMARINE, SIENNA, u * v)[0]));
}

#[divan::bench]
fn pigment_mix_stable(bencher: Bencher) {
    bencher.bench_local(|| tile(|u, v| pg_km_stable(ULTRAMARINE, SIENNA, u * v)[0]));
}

#[divan::bench]
fn sumi_wash(bencher: Bencher) {
    let paper = [0.94, 0.91, 0.84];
    let wash = [0.12, 0.12, 0.14];
    bencher.bench_local(|| tile(|u, v| sumi_ink(paper, wash, value_noise([u * 9.0, v * 9.0]))[1]));
}

#[divan::bench]
fn oklab_round_trip(bencher: Bencher) {
    bencher.bench_local(|| tile(|u, v| from_oklab(oklab([u, v, 1.0 - u]))[2]));
}

#[divan::bench]
fn brush_stroke(bencher: Bencher) {
    bencher.bench_local(|| {
        tile(|u, v| {
            let w = cv_stroke_width(u, 1.2, 0.8, 0.5);
            let a = cv_stroke_outline(u - 0.5, v - 0.5, w * 0.1, 0.4, 0.02, 0.5, 0.2, 0.37);
            cv_stroke_paint(a, u, 1.2, v, u, 0.8, 0.31, 0.71)
        })
    });
}

#[divan::bench]
fn print_tones(bencher: Bencher) {
    bencher.bench_local(|| tile(|u, v| print_steps(u * v, 5.0, 0.1)));
}
