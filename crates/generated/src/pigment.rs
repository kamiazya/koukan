//! Kubelka–Munk pigment mixing, from koukan-art's painting-style shaders (`pigment.wgsl`):
//! `pg_ks` and `pg_body` per channel, `pg_km_r`, `_g`, `_b` the channels of `pg_km`. Generated from a
//! Lean model by koukan-evident through the shared IR of evidentc; do not edit. Claims:
//! pigment-manifest.json.
//! `pg_km_stable_r`, `_g`, `_b` and `pg_body_stable`: the same with the reflectance written
//! `q < 0 ? sqrt(q) : 1 / ((1 + q) + sqrt(q (q + 2)))`, without the cancellation at large `q`.
//! Accuracy (tested, not proven): on every 64th `f32` `q` in [0, 2^17], at most 4 ULP from an `f64`
//! oracle of the real reflectance (measured maximum 2 ULP). Above about `q = 1.84e19`, `q (q + 2)`
//! overflows and the result is `+0` instead of about `1 / (2 q)`. The functions above them are
//! unchanged and stay the default.

#[must_use]
pub fn pg_ks(r: f32) -> f32 {
    let c: f32 = if (0.995) < (r) { 0.995 } else { if (r) < (0.005) { 0.005 } else { r } };
    let u: f32 = (1.) - (c);
    let ks: f32 = ((u) * (u)) / ((2.) * (c));
    ks
}

#[must_use]
pub fn pg_km_r(a_r: f32, a_g: f32, a_b: f32, b_r: f32, b_g: f32, b_b: f32, t: f32) -> f32 {
    let m1: f32 = if (a_r) < (a_g) { a_g } else { a_r };
    let m2: f32 = if (a_b) < (b_r) { b_r } else { a_b };
    let m3: f32 = if (m1) < (m2) { m2 } else { m1 };
    let m4: f32 = if (b_g) < (b_b) { b_b } else { b_g };
    let m5: f32 = if (m3) < (m4) { m4 } else { m3 };
    let w: f32 = if (1.) < (m5) { m5 } else { 1. };
    let a_x: f32 = (a_r) / (w);
    let a_c: f32 = if (0.995) < (a_x) { 0.995 } else { if (a_x) < (0.005) { 0.005 } else { a_x } };
    let a_u: f32 = (1.) - (a_c);
    let a_ks: f32 = ((a_u) * (a_u)) / ((2.) * (a_c));
    let b_y: f32 = (b_r) / (w);
    let b_c: f32 = if (0.995) < (b_y) { 0.995 } else { if (b_y) < (0.005) { 0.005 } else { b_y } };
    let b_u: f32 = (1.) - (b_c);
    let b_ks: f32 = ((b_u) * (b_u)) / ((2.) * (b_c));
    let k: f32 = ((a_ks) * ((1.) - (t))) + ((b_ks) * (t));
    (((1.) + (k)) - ((((k) * (k)) + ((2.) * (k))).sqrt())) * (w)
}

#[must_use]
pub fn pg_km_g(a_r: f32, a_g: f32, a_b: f32, b_r: f32, b_g: f32, b_b: f32, t: f32) -> f32 {
    let m1: f32 = if (a_r) < (a_g) { a_g } else { a_r };
    let m2: f32 = if (a_b) < (b_r) { b_r } else { a_b };
    let m3: f32 = if (m1) < (m2) { m2 } else { m1 };
    let m4: f32 = if (b_g) < (b_b) { b_b } else { b_g };
    let m5: f32 = if (m3) < (m4) { m4 } else { m3 };
    let w: f32 = if (1.) < (m5) { m5 } else { 1. };
    let a_x: f32 = (a_g) / (w);
    let a_c: f32 = if (0.995) < (a_x) { 0.995 } else { if (a_x) < (0.005) { 0.005 } else { a_x } };
    let a_u: f32 = (1.) - (a_c);
    let a_ks: f32 = ((a_u) * (a_u)) / ((2.) * (a_c));
    let b_y: f32 = (b_g) / (w);
    let b_c: f32 = if (0.995) < (b_y) { 0.995 } else { if (b_y) < (0.005) { 0.005 } else { b_y } };
    let b_u: f32 = (1.) - (b_c);
    let b_ks: f32 = ((b_u) * (b_u)) / ((2.) * (b_c));
    let k: f32 = ((a_ks) * ((1.) - (t))) + ((b_ks) * (t));
    (((1.) + (k)) - ((((k) * (k)) + ((2.) * (k))).sqrt())) * (w)
}

#[must_use]
pub fn pg_km_b(a_r: f32, a_g: f32, a_b: f32, b_r: f32, b_g: f32, b_b: f32, t: f32) -> f32 {
    let m1: f32 = if (a_r) < (a_g) { a_g } else { a_r };
    let m2: f32 = if (a_b) < (b_r) { b_r } else { a_b };
    let m3: f32 = if (m1) < (m2) { m2 } else { m1 };
    let m4: f32 = if (b_g) < (b_b) { b_b } else { b_g };
    let m5: f32 = if (m3) < (m4) { m4 } else { m3 };
    let w: f32 = if (1.) < (m5) { m5 } else { 1. };
    let a_x: f32 = (a_b) / (w);
    let a_c: f32 = if (0.995) < (a_x) { 0.995 } else { if (a_x) < (0.005) { 0.005 } else { a_x } };
    let a_u: f32 = (1.) - (a_c);
    let a_ks: f32 = ((a_u) * (a_u)) / ((2.) * (a_c));
    let b_y: f32 = (b_b) / (w);
    let b_c: f32 = if (0.995) < (b_y) { 0.995 } else { if (b_y) < (0.005) { 0.005 } else { b_y } };
    let b_u: f32 = (1.) - (b_c);
    let b_ks: f32 = ((b_u) * (b_u)) / ((2.) * (b_c));
    let k: f32 = ((a_ks) * ((1.) - (t))) + ((b_ks) * (t));
    (((1.) + (k)) - ((((k) * (k)) + ((2.) * (k))).sqrt())) * (w)
}

#[must_use]
pub fn pg_body(k: f32, s: f32) -> f32 {
    let q: f32 = (k) / (if (s) < (0.0001) { 0.0001 } else { s });
    ((1.) + (q)) - ((((q) * (q)) + ((2.) * (q))).sqrt())
}

#[must_use]
pub fn pg_km_stable_r(a_r: f32, a_g: f32, a_b: f32, b_r: f32, b_g: f32, b_b: f32, t: f32) -> f32 {
    let m1: f32 = if (a_r) < (a_g) { a_g } else { a_r };
    let m2: f32 = if (a_b) < (b_r) { b_r } else { a_b };
    let m3: f32 = if (m1) < (m2) { m2 } else { m1 };
    let m4: f32 = if (b_g) < (b_b) { b_b } else { b_g };
    let m5: f32 = if (m3) < (m4) { m4 } else { m3 };
    let w: f32 = if (1.) < (m5) { m5 } else { 1. };
    let a_x: f32 = (a_r) / (w);
    let a_c: f32 = if (0.995) < (a_x) { 0.995 } else { if (a_x) < (0.005) { 0.005 } else { a_x } };
    let a_u: f32 = (1.) - (a_c);
    let a_ks: f32 = ((a_u) * (a_u)) / ((2.) * (a_c));
    let b_y: f32 = (b_r) / (w);
    let b_c: f32 = if (0.995) < (b_y) { 0.995 } else { if (b_y) < (0.005) { 0.005 } else { b_y } };
    let b_u: f32 = (1.) - (b_c);
    let b_ks: f32 = ((b_u) * (b_u)) / ((2.) * (b_c));
    let k: f32 = ((a_ks) * ((1.) - (t))) + ((b_ks) * (t));
    (if (k) < (0.) { k.sqrt() } else { (1.) / (((1.) + (k)) + (((k) * ((k) + (2.))).sqrt())) }) * (w)
}

#[must_use]
pub fn pg_km_stable_g(a_r: f32, a_g: f32, a_b: f32, b_r: f32, b_g: f32, b_b: f32, t: f32) -> f32 {
    let m1: f32 = if (a_r) < (a_g) { a_g } else { a_r };
    let m2: f32 = if (a_b) < (b_r) { b_r } else { a_b };
    let m3: f32 = if (m1) < (m2) { m2 } else { m1 };
    let m4: f32 = if (b_g) < (b_b) { b_b } else { b_g };
    let m5: f32 = if (m3) < (m4) { m4 } else { m3 };
    let w: f32 = if (1.) < (m5) { m5 } else { 1. };
    let a_x: f32 = (a_g) / (w);
    let a_c: f32 = if (0.995) < (a_x) { 0.995 } else { if (a_x) < (0.005) { 0.005 } else { a_x } };
    let a_u: f32 = (1.) - (a_c);
    let a_ks: f32 = ((a_u) * (a_u)) / ((2.) * (a_c));
    let b_y: f32 = (b_g) / (w);
    let b_c: f32 = if (0.995) < (b_y) { 0.995 } else { if (b_y) < (0.005) { 0.005 } else { b_y } };
    let b_u: f32 = (1.) - (b_c);
    let b_ks: f32 = ((b_u) * (b_u)) / ((2.) * (b_c));
    let k: f32 = ((a_ks) * ((1.) - (t))) + ((b_ks) * (t));
    (if (k) < (0.) { k.sqrt() } else { (1.) / (((1.) + (k)) + (((k) * ((k) + (2.))).sqrt())) }) * (w)
}

#[must_use]
pub fn pg_km_stable_b(a_r: f32, a_g: f32, a_b: f32, b_r: f32, b_g: f32, b_b: f32, t: f32) -> f32 {
    let m1: f32 = if (a_r) < (a_g) { a_g } else { a_r };
    let m2: f32 = if (a_b) < (b_r) { b_r } else { a_b };
    let m3: f32 = if (m1) < (m2) { m2 } else { m1 };
    let m4: f32 = if (b_g) < (b_b) { b_b } else { b_g };
    let m5: f32 = if (m3) < (m4) { m4 } else { m3 };
    let w: f32 = if (1.) < (m5) { m5 } else { 1. };
    let a_x: f32 = (a_b) / (w);
    let a_c: f32 = if (0.995) < (a_x) { 0.995 } else { if (a_x) < (0.005) { 0.005 } else { a_x } };
    let a_u: f32 = (1.) - (a_c);
    let a_ks: f32 = ((a_u) * (a_u)) / ((2.) * (a_c));
    let b_y: f32 = (b_b) / (w);
    let b_c: f32 = if (0.995) < (b_y) { 0.995 } else { if (b_y) < (0.005) { 0.005 } else { b_y } };
    let b_u: f32 = (1.) - (b_c);
    let b_ks: f32 = ((b_u) * (b_u)) / ((2.) * (b_c));
    let k: f32 = ((a_ks) * ((1.) - (t))) + ((b_ks) * (t));
    (if (k) < (0.) { k.sqrt() } else { (1.) / (((1.) + (k)) + (((k) * ((k) + (2.))).sqrt())) }) * (w)
}

#[must_use]
pub fn pg_body_stable(k: f32, s: f32) -> f32 {
    let q: f32 = (k) / (if (s) < (0.0001) { 0.0001 } else { s });
    if (q) < (0.) { q.sqrt() } else { (1.) / (((1.) + (q)) + (((q) * ((q) + (2.))).sqrt())) }
}
