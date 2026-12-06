//! The generated sky module (src/sky.rs) against the original (koukan-nature, feature sky),
//! against the Lean model's vectors, and against the real-number formula. Written by hand.
//!
//! The original's per-band Rayleigh coefficients are a private field of
//! `koukan_nature::sky::atmosphere::Atmosphere`; they are read from its `Debug` output, which
//! prints each f32 with Rust's shortest round-trip formatting, so parsing gives the bits back.

use koukan_evident_rng::sky::{rayleigh_band, rayleigh_nm};
use koukan_nature::sky::atmosphere::Atmosphere;
use koukan_util::units::Km;

const BANDS: u32 = 10;
/// u = 2^-24, the unit roundoff of binary32 with round to nearest.
const U: f64 = 1.0 / 16_777_216.0;

/// The original's coefficients of the 10 bands.
fn original_bands() -> Vec<f32> {
    let text = format!("{:?}", Atmosphere::new(Km(20.0)));
    let start = text.find("rayleigh: [").expect("no rayleigh field in the Debug output") + "rayleigh: [".len();
    let end = start + text[start..].find(']').expect("unterminated rayleigh field");
    let v: Vec<f32> = text[start..end].split(", ").map(|s| s.parse().expect("not an f32")).collect();
    assert_eq!(v.len(), BANDS as usize, "the original has a different number of bands");
    for x in &v {
        assert_eq!(format!("{x:?}").parse::<f32>().unwrap().to_bits(), x.to_bits());
    }
    v
}

/// K / λ⁴ in f64 (λ in nm): within about 1e-15 of the real number, relative.
fn real(nm: f64) -> f64 {
    let x = nm / 1000.0;
    0.001_240_62 / (x * x * (x * x))
}

fn ulp(y: f32) -> f64 {
    f64::from(f32::from_bits(y.to_bits() + 1)) - f64::from(y)
}

/// The build profile of this test, which is also the one of the original (a dependency).
const PROFILE: &str = if cfg!(debug_assertions) { "debug" } else { "release" };

/// The original's own result depends on the build profile: with optimizations LLVM folds
/// `powi(x, 4)` of a constant `x` to one rounding of `x⁴` (computed in f64), without them it
/// squares twice in f32 as the generated code does. So the test asserts bit equality in the
/// debug profile and at most 1 ULP in the release profile, and prints both.
#[test]
fn bands_against_original() {
    let original = original_bands();
    let (mut equal, mut max_diff, mut max_g, mut max_o) = (0, 0u32, 0.0f64, 0.0f64);
    for k in 0..BANDS {
        let o = original[k as usize];
        let g = rayleigh_band(k);
        let n = rayleigh_nm(415.0 + 30.0 * k as f32);
        assert_eq!(g.to_bits(), n.to_bits(), "rayleigh_band({k}) and rayleigh_nm differ");
        let r = real(f64::from(415 + 30 * k));
        let (eg, eo) = ((f64::from(g) - r) / r / U, (f64::from(o) - r) / r / U);
        let diff = g.to_bits().abs_diff(o.to_bits());
        println!(
            "band {k}: original {:08x}, generated {:08x}, {diff} ULP apart; relative error against K / λ⁴: generated {eg:+.4} u, original {eo:+.4} u",
            o.to_bits(),
            g.to_bits()
        );
        equal += u32::from(diff == 0);
        max_diff = max_diff.max(diff);
        (max_g, max_o) = (max_g.max(eg.abs()), max_o.max(eo.abs()));
    }
    println!(
        "sky original ({PROFILE} profile): generated equals the original on {equal} of {BANDS} bands, at most {max_diff} ULP apart; max relative error generated {max_g:.4} u, original {max_o:.4} u"
    );
    if cfg!(debug_assertions) {
        assert_eq!(equal, BANDS, "in the debug profile the original squares twice like the generated code");
    }
    assert!(max_diff <= 1, "more than 1 ULP from the original");
}

/// The Lean model's bits (Binary32.rne, compiled Lean) equal the generated Rust's.
#[test]
fn model_vectors_equal_generated() {
    let text = include_str!("sky-vectors.txt");
    let mut n = 0;
    for line in text.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        assert_eq!(f[0], "band");
        let k: u32 = f[1].parse().unwrap();
        let bits: u32 = f[2].parse().unwrap();
        assert_eq!(bits, rayleigh_band(k).to_bits(), "model band {k}");
        n += 1;
    }
    assert_eq!(n, BANDS);
    println!("sky model vectors: {n} bands equal the generated Rust");
}

/// The standard-model bounds of the manifest (cpu: (1 + u)² / (1 - u)⁷ - 1; gpu: one literal
/// and three products within 2^-23, five divisions within 2.5 · 2^-23).
fn bounds() -> (f64, f64) {
    let cpu = ((1.0 + U).powi(2) / (1.0 - U).powi(7) - 1.0).max(1.0 - (1.0 - U).powi(2) / (1.0 + U).powi(7));
    let (m, d) = (2.0 * U, 5.0 * U);
    let gpu_hi = (1.0 + m) * (1.0 + d) / ((1.0 - d).powi(4) * (1.0 - m).powi(3)) - 1.0;
    let gpu_lo = 1.0 - (1.0 - m) * (1.0 - d) / ((1.0 + d).powi(4) * (1.0 + m).powi(3));
    (cpu, gpu_hi.max(gpu_lo))
}

#[test]
fn nm_error_against_real() {
    let (cpu_bound, gpu_bound) = bounds();
    // The two results are within (cpu + gpu) r of each other, and both are above
    // (1 - max) r; every f32 y > 0 has ulp(y) > y 2^-24, so the bit distance is below this.
    let tolerance_ulp = (cpu_bound + gpu_bound) / (1.0 - cpu_bound.max(gpu_bound)) / U;
    println!(
        "sky bounds: cpu {:.6} u, gpu {:.6} u, cpu-gpu {:.6} u of the real value, at most {:.4} ULP of the cpu result",
        cpu_bound / U,
        gpu_bound / U,
        (cpu_bound + gpu_bound) / U,
        tolerance_ulp
    );
    assert!(cpu_bound < 9.0001 * U && gpu_bound < 33.0001 * U && tolerance_ulp < 43.0);

    let (lo, hi) = (360.0f32.to_bits(), 830.0f32.to_bits());
    let (mut max_rel, mut max_ulp, mut at_rel, mut at_ulp, mut nearest) = (0.0f64, 0.0f64, 0.0f32, 0.0f32, 0u64);
    for b in lo..=hi {
        let nm = f32::from_bits(b);
        let y = rayleigh_nm(nm);
        let r = real(f64::from(nm));
        let e = (f64::from(y) - r).abs();
        if e / r > max_rel {
            (max_rel, at_rel) = (e / r, nm);
        }
        if e / ulp(y) > max_ulp {
            (max_ulp, at_ulp) = (e / ulp(y), nm);
        }
        if y.to_bits() == (r as f32).to_bits() {
            nearest += 1;
        }
    }
    let count = u64::from(hi - lo + 1);
    println!(
        "sky nm measured: {count} f32 in [360, 830]: max relative error {:.4} u at {at_rel} nm, max {:.4} ULP at {at_ulp} nm, {nearest} ({:.2}%) equal to the nearest f32",
        max_rel / U,
        max_ulp,
        100.0 * nearest as f64 / count as f64
    );
    assert_eq!(count, 10_190_849);
    assert!(max_rel <= 9.0001 * U, "relative error above the argued bound");
    assert!(max_rel <= NM_MAX_REL_U * U, "relative error above the measured {NM_MAX_REL_U} u");
    assert!(max_ulp <= NM_MAX_ULP, "error above the measured {NM_MAX_ULP} ULP");
}

/// The measured maxima of `nm_error_against_real` (sky-manifest.json, nm_error_measured_cpu),
/// rounded up at the fourth decimal. The generated code is f32 arithmetic only, so its results
/// are fixed under round to nearest even; the f64 reference is within about 1e-15 of the real
/// value, relative (below 1e-7 u), so it cannot move the maxima by 1e-4.
const NM_MAX_REL_U: f64 = 7.9534;
const NM_MAX_ULP: f64 = 6.9529;
