//! Pigment mixing (Kubelka–Munk) on reflectances in linear RGB: the ratio of absorption to
//! scattering of a reflectance, the mixture of two colours, the reflectance of a thick layer.
//! WGSL: [`crate::wgsl::Shader::Pigment`].
//!
//! The reflectance of a thick layer with ratio `q = K / S` is `R(q) = 1 + q - sqrt(q q + 2 q)`.
//! That form cancels at large `q` (`pg_body` at `k = 9.350_367_5`, `s = 2.733_606e-5` is `-0.0078125`
//! where the real value is about `5.347e-6`). The `_stable` functions write the same real number
//! as `1 / ((1 + q) + sqrt(q (q + 2)))` (`sqrt(q)` for `q < 0`, a NaN): positive, at most 1, never
//! increasing, within 4 ULP of the real value on every 64th `f32` `q` in [0, 2^17]. Above about
//! `q = 1.84e19`, `q (q + 2)` overflows and they give `+0` instead of about `1 / (2 q)`.

use crate::builtin::{clamp, max, mix};

/// `K / S` of the reflectance `r` per channel (`r` clamped to [0.005, 0.995]).
#[must_use]
pub fn pg_ks(r: [f32; 3]) -> [f32; 3] {
    r.map(|r| {
        let c = clamp(r, 0.005, 0.995);
        (1.0 - c) * (1.0 - c) / (2.0 * c)
    })
}

/// The mixed ratio of `a` and `b` (weight `t` on `b`) and the scale `w`: colours brighter than 1
/// are scaled into [0, 1] by their largest channel.
fn mixed(a: [f32; 3], b: [f32; 3], t: f32) -> ([f32; 3], f32) {
    let w = max(1.0, max(max(max(a[0], a[1]), max(a[2], b[0])), max(b[1], b[2])));
    let ka = pg_ks(a.map(|x| x / w));
    let kb = pg_ks(b.map(|x| x / w));
    ([0, 1, 2].map(|j| mix(ka[j], kb[j], t)), w)
}

fn refl(q: f32) -> f32 {
    1.0 + q - (q * q + 2.0 * q).sqrt()
}

fn refl_stable(q: f32) -> f32 {
    if q < 0.0 {
        q.sqrt()
    } else {
        1.0 / ((1.0 + q) + (q * (q + 2.0)).sqrt())
    }
}

/// The colour of `a` and `b` mixed as pigments, weight `t` on `b`.
#[must_use]
pub fn pg_km(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let (k, w) = mixed(a, b, t);
    k.map(|k| refl(k) * w)
}

/// [`pg_km`] without the cancellation at large ratios.
#[must_use]
pub fn pg_km_stable(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let (k, w) = mixed(a, b, t);
    k.map(|k| refl_stable(k) * w)
}

/// The reflectance of a thick layer of a pigment with absorption `k` and scattering `s` per
/// channel (`s` at least 1e-4).
#[must_use]
pub fn pg_body(k: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|j| refl(k[j] / max(s[j], 1e-4)))
}

/// [`pg_body`] without the cancellation at large ratios.
#[must_use]
pub fn pg_body_stable(k: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|j| refl_stable(k[j] / max(s[j], 1e-4)))
}
