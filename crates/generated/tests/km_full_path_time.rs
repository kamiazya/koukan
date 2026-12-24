//! CPU time of the full `pg_body` path `(k, s)` for A (the generated `pg_body`), C and CF at
//! τ = 2^24 (`if` and select forms), research/km-large-q/full-path-prereg.md, H8. A measurement on
//! the machine it runs on, not a check: ignored by default, run with
//! `cargo test --release --test km_full_path_time -- --ignored --nocapture --test-threads 1`.
//! Four sets of 2^22 pairs (R1's distribution, R2's, pairs with q >= 2^24, R1 sorted by q), 11 runs
//! interleaved across forms, the whole measurement repeated twice; median, minimum and maximum ns
//! per pair.

use koukan_evident_rng::pigment::pg_body;
use std::hint::black_box;
use std::time::Instant;

#[path = "common/km_large_q.rs"]
mod km;

use km::*;

const N: usize = 1 << 22;
const RUNS: usize = 11;
const TAU24: f32 = 16_777_216.0;

fn hash(seed: u64, i: u64) -> u64 {
    let mut z = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ i.wrapping_mul(0xd1b5_4a32_d192_ed03);
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn unit(h: u64) -> f64 {
    (h >> 11) as f64 / (1u64 << 53) as f64
}

fn s_eff(s: f32) -> f32 {
    if s < 1e-4 {
        1e-4
    } else {
        s
    }
}

fn r1(seed: u64) -> Vec<(f32, f32)> {
    (0..N as u64)
        .map(|i| {
            let k = (unit(hash(seed, 2 * i)) * 10.0) as f32;
            let s = ((1e-5f64).ln() + unit(hash(seed, 2 * i + 1)) * ((10f64).ln() - (1e-5f64).ln())).exp() as f32;
            (k, s)
        })
        .collect()
}

fn r2(seed: u64) -> Vec<(f32, f32)> {
    (0..N as u64)
        .map(|i| {
            let k = f32::from_bits((hash(seed, 2 * i) % 0x7f80_0001) as u32);
            let x = hash(seed, 2 * i + 1) % (2 * 0x7f80_0001);
            let s = if x <= 0x7f80_0000 { f32::from_bits(x as u32) } else { f32::from_bits(0x8000_0000 | (x - 0x7f80_0001) as u32) };
            (k, s)
        })
        .collect()
}

/// q = k / s' in [2^24, 2^64): s log-uniform in [1e-4, 10], k = s 2^(24 + 40 u).
fn large(seed: u64) -> Vec<(f32, f32)> {
    (0..N as u64)
        .map(|i| {
            let s = ((1e-4f64).ln() + unit(hash(seed, 2 * i + 1)) * ((10f64).ln() - (1e-4f64).ln())).exp();
            let k = s * (2f64).powf(24.5 + 39.0 * unit(hash(seed, 2 * i)));
            (k as f32, s as f32)
        })
        .collect()
}

#[inline(always)]
fn time<F: Fn(f32, f32) -> f32>(f: F, xs: &[(f32, f32)], out: &mut [f32]) -> f64 {
    let xs = black_box(xs);
    let t = Instant::now();
    for (o, &(k, s)) in out.iter_mut().zip(xs) {
        *o = f(k, s);
    }
    let dt = t.elapsed().as_secs_f64();
    black_box(&out);
    dt * 1e9 / xs.len() as f64
}

type Timer = Box<dyn Fn(&[(f32, f32)], &mut [f32]) -> f64>;

#[test]
#[ignore]
fn full_path_cpu_time() {
    let forms: Vec<(&str, Timer)> = vec![
        ("A (pg_body)", Box::new(|x: &[(f32, f32)], o: &mut [f32]| time(pg_body, x, o))),
        ("C", Box::new(|x: &[(f32, f32)], o: &mut [f32]| time(|k, s| refl_c(k / s_eff(s)), x, o))),
        ("CF if", Box::new(|x: &[(f32, f32)], o: &mut [f32]| time(|k, s| hybrid_if(k / s_eff(s), TAU24, refl_f), x, o))),
        ("CF select", Box::new(|x: &[(f32, f32)], o: &mut [f32]| time(|k, s| hybrid_select(k / s_eff(s), TAU24, refl_f), x, o))),
    ];
    let a = r1(31);
    let mut sorted = a.clone();
    sorted.sort_by(|x, y| (x.0 / s_eff(x.1)).total_cmp(&(y.0 / s_eff(y.1))));
    let sets: Vec<(&str, Vec<(f32, f32)>)> = vec![("R1", a), ("R2", r2(32)), ("q>=2^24", large(33)), ("R1 sorted by q", sorted)];
    let big = sets[2].1.iter().filter(|&&(k, s)| k / s_eff(s) >= TAU24).count();
    println!("q>=2^24 set: {big} of {N} pairs have q >= 2^24");
    let mut out = vec![0f32; N];
    let mut text = String::from("rep\tform");
    for (s, _) in &sets {
        text.push_str(&format!("\t{s} median\t{s} min\t{s} max"));
    }
    text.push('\n');
    for rep in 0..2 {
        let mut t = vec![vec![Vec::with_capacity(RUNS); sets.len()]; forms.len()];
        for _ in 0..RUNS {
            for (si, (_, xs)) in sets.iter().enumerate() {
                for (fi, (_, f)) in forms.iter().enumerate() {
                    t[fi][si].push(f(xs, &mut out));
                }
            }
        }
        for (fi, (name, _)) in forms.iter().enumerate() {
            text.push_str(&format!("{rep}\t{name}"));
            for v in t[fi].iter_mut() {
                v.sort_by(f64::total_cmp);
                text.push_str(&format!("\t{:.3}\t{:.3}\t{:.3}", v[RUNS / 2], v[0], v[RUNS - 1]));
            }
            text.push('\n');
        }
    }
    println!("ns per pair, {RUNS} runs interleaved, {N} pairs per set, measurement repeated twice\n{text}");
    if let Ok(p) = std::env::var("KM_FULL_PATH_TIMING") {
        std::fs::write(p, &text).expect("cannot write the timing table");
    }
}
