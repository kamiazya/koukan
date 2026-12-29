//! Benchmarks of the CPU parts an application runs per frame or at start-up: the water height
//! field, the sky's light over a day, the color of the clear sky, and the star map.
//!
//! Run locally with `cargo bench -p koukan-nature --features sky,water --bench nature` (wall
//! time, divan), or with `cargo codspeed build -p koukan-nature --features sky,water --bench
//! nature && cargo codspeed run`.
//!
//! Inputs are made outside the timed call and are the same on every run. Every timed call
//! returns what it computed (a buffer, or a sum over it), so the optimizer cannot drop the work,
//! and its inputs pass through `black_box`, so it cannot be folded at compile time.

use divan::{Bencher, black_box};
use koukan_nature::sky::atmosphere::Atmosphere;
use koukan_nature::sky::{Place, aerial, stars, sun};
use koukan_nature::water::grid::{GridWater, elias_step};
use koukan_util::units::{Degrees, EpochMillis, Km, Seconds};

#[cfg(not(codspeed))]
#[global_allocator]
static ALLOC: divan::AllocProfiler = divan::AllocProfiler::system();

fn main() {
    divan::main();
}

/// One second of the default water grid at 60 frames per second, with a few pokes.
#[divan::bench]
fn water_one_second(bencher: Bencher) {
    bencher
        .with_inputs(|| {
            let mut w = GridWater::new(1.0);
            for (x, z) in [(0.1, 0.2), (-0.3, 0.1), (0.25, -0.35)] {
                w.poke(x, z, 0.02);
            }
            w
        })
        .bench_local_values(|mut w| {
            for _ in 0..60 {
                w.advance(black_box(Seconds(1.0 / 60.0)));
            }
            w.energy()
        });
}

/// One step of the wave equation on grids of `n` cells a side (128 is the GPU kernel's size).
#[divan::bench(args = [128, 256])]
fn water_elias_step(bencher: Bencher, n: usize) {
    let now: Vec<f32> = (0..n * n).map(|k| (f32::from(u8::try_from(k * 37 % 101).unwrap_or(0)) - 50.0) * 1e-3).collect();
    let keep = vec![0.995_f32; n * n];
    bencher
        .with_inputs(|| vec![0.0_f32; n * n])
        .bench_local_refs(|before| {
            elias_step(n, black_box(&now), before, &keep);
            black_box(before);
        });
}

/// The sun's elevation and the light of the air at every minute of a day in Tsukuba.
#[divan::bench]
fn sky_light_over_a_day(bencher: Bencher) {
    let place = Place { latitude: 36.08, longitude: 140.08 };
    let start = 1_782_000_000_000_i64; // a day in 2026, UTC
    bencher.bench_local(|| {
        let mut sum = 0.0_f32;
        for minute in 0..1440_i64 {
            let t = EpochMillis(black_box(start) + minute * 60_000);
            #[expect(clippy::cast_possible_truncation, reason = "elevations fit an f32")]
            let el = Degrees(sun::elevation(place, t).0 as f32);
            let air = aerial::airlight(el);
            sum += air.luma();
        }
        sum
    });
}

/// The table of the clear sky for one position of the sun, without the moon. An application rebuilds it as the sun moves.
#[divan::bench]
fn sky_view(bencher: Bencher) {
    let air = Atmosphere::new(Km(30.0));
    bencher.bench_local(|| air.sky_view(black_box(Degrees(20.0)), None));
}

/// The star map texture an application builds once at start-up.
#[divan::bench(args = [(1024, 512), (2048, 1024)])]
fn star_map(bencher: Bencher, size: (usize, usize)) {
    bencher.bench_local(|| stars::star_map(black_box(size.0), black_box(size.1)));
}
