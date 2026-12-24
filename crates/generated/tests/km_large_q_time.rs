//! CPU time of the research candidates of docs/research/km-large-q.md (tests/common/km_large_q.rs):
//! a release loop over 2^24 inputs evenly spaced in bit patterns over each of the domains N and V1
//! to V4, in order and shuffled (Fisher–Yates with SplitMix64, seed 3), seven runs interleaved
//! across candidates, median reported. A measurement on the machine it runs on, not a check:
//! ignored by default, run with
//! `cargo test --release --test km_large_q_time -- --ignored --nocapture --test-threads 1`.

use std::hint::black_box;
use std::time::Instant;

#[path = "common/km_large_q.rs"]
mod km;

use km::*;

const N: usize = 1 << 24;
const RUNS: usize = 7;

fn splitmix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn inputs(lo: u32, hi: u32) -> Vec<f32> {
    let span = u64::from(hi - lo);
    (0..N as u64).map(|i| f32::from_bits(lo + (i * span / (N as u64 - 1)) as u32)).collect()
}

fn shuffled(v: &[f32]) -> Vec<f32> {
    let mut v = v.to_vec();
    let mut s = 3u64;
    for i in (1..v.len()).rev() {
        let j = (splitmix(&mut s) % (i as u64 + 1)) as usize;
        v.swap(i, j);
    }
    v
}

#[inline(always)]
fn time<F: Fn(f32) -> f32>(f: F, xs: &[f32], out: &mut [f32]) -> f64 {
    let xs = black_box(xs);
    let t = Instant::now();
    for (o, &x) in out.iter_mut().zip(xs) {
        *o = f(x);
    }
    let dt = t.elapsed().as_secs_f64();
    black_box(&out);
    dt * 1e9 / xs.len() as f64
}

macro_rules! hybrids {
    ($v:ident, $name:literal, $second:path) => {
        hybrids!(@one $v, $name, $second, 10);
        hybrids!(@one $v, $name, $second, 16);
        hybrids!(@one $v, $name, $second, 20);
        hybrids!(@one $v, $name, $second, 24);
        hybrids!(@one $v, $name, $second, 32);
        hybrids!(@one $v, $name, $second, 48);
        hybrids!(@one $v, $name, $second, 60);
    };
    (@one $v:ident, $name:literal, $second:path, $e:literal) => {
        $v.push((
            concat!($name, "@2^", $e, " if"),
            Box::new(|xs: &[f32], out: &mut [f32]| {
                time(
                    |q| {
                        if q < tau($e) {
                            refl_c(q)
                        } else {
                            $second(q)
                        }
                    },
                    xs,
                    out,
                )
            }),
        ));
        $v.push((
            concat!($name, "@2^", $e, " select"),
            Box::new(|xs: &[f32], out: &mut [f32]| {
                time(
                    |q| {
                        let a = refl_c(q);
                        let b = $second(q);
                        let m = 0u32.wrapping_sub(u32::from(q < tau($e)));
                        f32::from_bits((a.to_bits() & m) | (b.to_bits() & !m))
                    },
                    xs,
                    out,
                )
            }),
        ));
    };
}

type Timer = Box<dyn Fn(&[f32], &mut [f32]) -> f64>;

#[test]
#[ignore]
fn km_large_q_cpu_time() {
    let mut cands: Vec<(&str, Timer)> = vec![
        ("A", Box::new(|x: &[f32], o: &mut [f32]| time(refl_a, x, o))),
        ("C", Box::new(|x: &[f32], o: &mut [f32]| time(refl_c, x, o))),
        ("D", Box::new(|x: &[f32], o: &mut [f32]| time(refl_d, x, o))),
        ("F", Box::new(|x: &[f32], o: &mut [f32]| time(refl_f, x, o))),
        ("F2", Box::new(|x: &[f32], o: &mut [f32]| time(refl_f2, x, o))),
        ("P", Box::new(|x: &[f32], o: &mut [f32]| time(refl_p, x, o))),
    ];
    hybrids!(cands, "CF", refl_f);
    hybrids!(cands, "CF2", refl_f2);
    hybrids!(cands, "CD", refl_d);
    hybrids!(cands, "CP", refl_p);
    let doms = [
        ("N", 0x0d80_0000_u32, 0x4800_0000_u32),
        ("V1", 0x4800_0001, 0x5e7f_ffff),
        ("V2", 0x5e80_0000, 0x607f_ffff),
        ("V3", 0x6080_0000, 0x7dff_ffff),
        ("V4", 0x7e00_0000, 0x7f7f_ffff),
    ];
    let sets: Vec<(String, Vec<f32>)> = doms
        .iter()
        .flat_map(|&(d, lo, hi)| {
            let v = inputs(lo, hi);
            let s = shuffled(&v);
            [(format!("{d} ordered"), v), (format!("{d} shuffled"), s)]
        })
        .collect();
    let mut out = vec![0f32; N];
    let mut t = vec![vec![Vec::with_capacity(RUNS); sets.len()]; cands.len()];
    for _ in 0..RUNS {
        for (si, (_, xs)) in sets.iter().enumerate() {
            for (ci, (_, f)) in cands.iter().enumerate() {
                t[ci][si].push(f(xs, &mut out));
            }
        }
    }
    let mut text = String::from("candidate");
    for (s, _) in &sets {
        text.push('\t');
        text.push_str(s);
    }
    text.push('\n');
    for (ci, (name, _)) in cands.iter().enumerate() {
        text.push_str(name);
        for v in t[ci].iter_mut() {
            v.sort_by(f64::total_cmp);
            text.push_str(&format!("\t{:.3}", v[RUNS / 2]));
        }
        text.push('\n');
    }
    println!("median ns per input, {RUNS} runs interleaved, {N} inputs per set\n{text}");
    if let Ok(p) = std::env::var("KM_LARGE_Q_TIMING") {
        std::fs::write(p, &text).expect("cannot write the timing table");
    }
}
