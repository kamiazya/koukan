//! Research candidates for the Kubelka–Munk reflectance `R(q) = 1 + q - sqrt(q q + 2 q)` of
//! `pg_body` and of each channel of `pg_km` (docs/research/km-stability.md). Written by hand; NOT
//! generated, not part of the library, and not used by any generated function or default. The
//! generated functions stay the baseline (candidate A).
//!
//! Over the real numbers, for `q >= 0`, `(1 + q) - sqrt(q^2 + 2q) = 1 / ((1 + q) + sqrt(q^2 + 2q))`,
//! since the product of the two factors is `(1 + q)^2 - (q^2 + 2q) = 1` and the denominator is at
//! least 1 (lean/research/km-real, not yet built). In `f32` they differ: A cancels at large `q`.
//! Every expression below is evaluated in the order written, one rounding per operation (Rust does
//! not contract to FMA).

#![allow(dead_code)]

/// `tau` of the hybrid E: `1/64`.
pub const TAU: f32 = 0.015_625;

/// A, the current expression (as in the generated `pg_body` and `pg_km_*`).
pub fn refl_a(q: f32) -> f32 {
    (1.0 + q) - (q * q + 2.0 * q).sqrt()
}

/// B, rationalised: `1 / ((1 + q) + sqrt(q q + 2 q))`.
pub fn refl_b(q: f32) -> f32 {
    1.0 / ((1.0 + q) + (q * q + 2.0 * q).sqrt())
}

/// C, rationalised with the factored radicand: `1 / ((1 + q) + sqrt(q (q + 2)))`.
pub fn refl_c(q: f32) -> f32 {
    1.0 / ((1.0 + q) + (q * (q + 2.0)).sqrt())
}

/// D, rationalised with the root split: `1 / ((1 + q) + sqrt(q) sqrt(q + 2))`.
pub fn refl_d(q: f32) -> f32 {
    1.0 / ((1.0 + q) + q.sqrt() * (q + 2.0).sqrt())
}

/// E, the hybrid: A below `TAU`, B from `TAU` on.
pub fn refl_e(q: f32) -> f32 {
    if q < TAU {
        refl_a(q)
    } else {
        refl_b(q)
    }
}

/// The guard of the stable functions: `sqrt(q)` (NaN) for `q < 0`, otherwise `f(q)`. False for
/// `+0`, `-0` and NaN, so it changes nothing for `q >= 0`.
fn guarded(q: f32, f: fn(f32) -> f32) -> f32 {
    if q < 0.0 {
        q.sqrt()
    } else {
        f(q)
    }
}

/// B with the guard: `+inf` gives `+0`, every `q < 0` NaN, NaN NaN, `+-0` gives 1.
pub fn refl_b_stable(q: f32) -> f32 {
    guarded(q, refl_b)
}

/// C with the guard (same semantics as `refl_b_stable`).
pub fn refl_c_stable(q: f32) -> f32 {
    guarded(q, refl_c)
}

/// D with the guard (same semantics as `refl_b_stable`).
pub fn refl_d_stable(q: f32) -> f32 {
    guarded(q, refl_d)
}

/// `q = k / max(s, 1e-4)`, as the generated `pg_body` computes it.
pub fn body_ratio(k: f32, s: f32) -> f32 {
    k / (if s < 0.0001 { 0.0001 } else { s })
}

/// `pg_body` with B (guarded) in place of A.
pub fn pg_body_b(k: f32, s: f32) -> f32 {
    refl_b_stable(body_ratio(k, s))
}

/// `pg_body` with C (guarded) in place of A.
pub fn pg_body_c(k: f32, s: f32) -> f32 {
    refl_c_stable(body_ratio(k, s))
}
