//! A CPU reading of the original pigment mixing (tests/pigment_original.wgsl) in Rust `f32`, shared
//! by tests/pigment.rs and tests/gpu.rs. Written by hand. The expressions are the original's, per
//! component of the `vec3` (WGSL's vector `+`, `-`, `*`, `/`, `max`, `clamp`, `sqrt` and `mix` with a
//! scalar `t` act per component), with the built-ins of tests/common/brush_reading.rs, which the
//! including file declares as the module `brush_orig`:
//! * `max(e1, e2)` is `e2` if `e1 < e2`, otherwise `e1`, for two variables as for a literal;
//! * `clamp(e, low, high)` is `min(max(e, low), high)`;
//! * `mix(e1, e2, e3)` is `e1 * (1 - e3) + e2 * e3`;
//! * `sqrt` is Rust's `f32::sqrt`.
//!
//! `pg_body_with` and `pg_km_with` take the sum `q * q + 2.0 * q` under the square root as a
//! parameter: `sum` (as written) or `factored`, `q * (q + 2.0)`, a rewrite that IEEE 754 does not
//! allow and that tests/gpu.rs compares with lavapipe.

#![allow(dead_code)]

use super::brush_orig::{clamp, max, mix, sqrt};

/// `q * q + 2.0 * q`, as the original writes it.
pub fn sum(q: f32) -> f32 {
    q * q + 2.0 * q
}

/// `q * (q + 2.0)`: the same real number, rounded twice in another order.
pub fn factored(q: f32) -> f32 {
    q * (q + 2.0)
}

/// `pg_body(Pigment(k, s, _))`, with `inner` in place of `q * q + 2.0 * q`.
pub fn pg_body_with(k: [f32; 3], s: [f32; 3], inner: fn(f32) -> f32) -> [f32; 3] {
    [0, 1, 2].map(|j| {
        let q = k[j] / max(s[j], 1e-4);
        1.0 + q - sqrt(inner(q))
    })
}

/// `pg_body(Pigment(k, s, _))`.
pub fn pg_body(k: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    pg_body_with(k, s, sum)
}

pub fn pg_ks(r: [f32; 3]) -> [f32; 3] {
    r.map(|r| {
        let c = clamp(r, 0.005, 0.995);
        (1.0 - c) * (1.0 - c) / (2.0 * c)
    })
}

/// The mixed ratio `k` of each channel of `pg_km(a, b, t)` and the scale `w`.
pub fn km_ratio(a: [f32; 3], b: [f32; 3], t: f32) -> ([f32; 3], f32) {
    let w = max(1.0, max(max(max(a[0], a[1]), max(a[2], b[0])), max(b[1], b[2])));
    let ka = pg_ks(a.map(|x| x / w));
    let kb = pg_ks(b.map(|x| x / w));
    ([0, 1, 2].map(|j| mix(ka[j], kb[j], t)), w)
}

/// `pg_km(a, b, t)`, with `inner` in place of `k * k + 2.0 * k`.
pub fn pg_km_with(a: [f32; 3], b: [f32; 3], t: f32, inner: fn(f32) -> f32) -> [f32; 3] {
    let (k, w) = km_ratio(a, b, t);
    k.map(|k| (1.0 + k - sqrt(inner(k))) * w)
}

pub fn pg_km(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    pg_km_with(a, b, t, sum)
}

/// `1 + k - sqrt(k k + 2 k)` over the real numbers, as `1 / (1 + k + sqrt(k k + 2 k))` (the same
/// value, since `(1 + k)² - (k k + 2 k) = 1`, without the cancellation), in `f64`.
pub fn refl_real(k: f64) -> f64 {
    1.0 / (1.0 + k + (k * k + 2.0 * k).sqrt())
}

/// `pg_ks` of one channel over the real numbers (`f64`, the literals as decimals).
pub fn ks_real(r: f64) -> f64 {
    let c = r.clamp(0.005, 0.995);
    (1.0 - c) * (1.0 - c) / (2.0 * c)
}

/// `pg_km` over the real numbers (`f64`, the literals as decimals, `refl_real`).
pub fn pg_km_real(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    let w = a.iter().chain(b.iter()).fold(1.0f64, |m, &x| m.max(x));
    [0, 1, 2].map(|j| refl_real(ks_real(a[j] / w) * (1.0 - t) + ks_real(b[j] / w) * t) * w)
}

/// `pg_body` of one channel over the real numbers.
pub fn body_real(k: f64, s: f64) -> f64 {
    refl_real(k / s.max(1e-4))
}
