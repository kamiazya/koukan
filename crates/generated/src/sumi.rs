//! The ink of koukan-art's sumi (ink wash) medium: `paper * wash * exp(-v * K)` per channel of
//! linear RGB, `K = ln(SUMI_PAPER / SUMI_INK)` (Beer–Lambert; `sumi_ink_r`, `_g`, `_b`). `exp`
//! is evidentc's f32 program `Evidentc.Ir.Exp.program`, with its argument clamped to [-87, 87]
//! (+0 where `-87 < -v * K` is false, NaN `v` included). Generated from a Lean model by
//! koukan-evident through the shared IR of evidentc; do not edit. Claims: sumi-manifest.json.

#[must_use]
pub fn sumi_ink_r(paper: f32, wash: f32, v: f32) -> f32 {
    let a: f32 = (-v) * (3.2470467);
    let x: f32 = if (-87.) < (a) { if (a) < (87.) { a } else { 87. } } else { -87. };
    let t: f32 = ((x) * (1.4426950408889634)) + (127.5);
    let k: f32 = (t.trunc()) - (127.0);
    let r: f32 = ((x) - ((k) * (0.693145751953125))) - ((k) * (0.0000014286068203094172));
    let p: f32 = (1.0) + ((r) * ((1.0) + ((r) * ((0.5) + ((r) * ((0.16666666666666666) + ((r) * ((0.041666666666666664) + ((r) * ((0.008333333333333333) + ((r) * ((0.001388888888888889) + ((r) * (0.0001984126984126984))))))))))))));
    if (-87.) < (a) { ((paper) * (wash)) * ((p) * (f32::from_bits((t as u32) << 23u32))) } else { 0. }
}

#[must_use]
pub fn sumi_ink_g(paper: f32, wash: f32, v: f32) -> f32 {
    let a: f32 = (-v) * (3.1575754);
    let x: f32 = if (-87.) < (a) { if (a) < (87.) { a } else { 87. } } else { -87. };
    let t: f32 = ((x) * (1.4426950408889634)) + (127.5);
    let k: f32 = (t.trunc()) - (127.0);
    let r: f32 = ((x) - ((k) * (0.693145751953125))) - ((k) * (0.0000014286068203094172));
    let p: f32 = (1.0) + ((r) * ((1.0) + ((r) * ((0.5) + ((r) * ((0.16666666666666666) + ((r) * ((0.041666666666666664) + ((r) * ((0.008333333333333333) + ((r) * ((0.001388888888888889) + ((r) * (0.0001984126984126984))))))))))))));
    if (-87.) < (a) { ((paper) * (wash)) * ((p) * (f32::from_bits((t as u32) << 23u32))) } else { 0. }
}

#[must_use]
pub fn sumi_ink_b(paper: f32, wash: f32, v: f32) -> f32 {
    let a: f32 = (-v) * (2.8779492);
    let x: f32 = if (-87.) < (a) { if (a) < (87.) { a } else { 87. } } else { -87. };
    let t: f32 = ((x) * (1.4426950408889634)) + (127.5);
    let k: f32 = (t.trunc()) - (127.0);
    let r: f32 = ((x) - ((k) * (0.693145751953125))) - ((k) * (0.0000014286068203094172));
    let p: f32 = (1.0) + ((r) * ((1.0) + ((r) * ((0.5) + ((r) * ((0.16666666666666666) + ((r) * ((0.041666666666666664) + ((r) * ((0.008333333333333333) + ((r) * ((0.001388888888888889) + ((r) * (0.0001984126984126984))))))))))))));
    if (-87.) < (a) { ((paper) * (wash)) * ((p) * (f32::from_bits((t as u32) << 23u32))) } else { 0. }
}
