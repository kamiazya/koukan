// Pigment mixing (Kubelka–Munk) on reflectances in linear RGB: pg_ks (K / S of a reflectance),
// pg_km (two colours mixed as pigments), pg_body (the reflectance of a thick layer). The _stable
// functions write the reflectance 1 + q - sqrt(q q + 2 q) as 1 / ((1 + q) + sqrt(q (q + 2))),
// without the cancellation at large q. The same formulas in Rust: koukan_art::pigment.
//
// Written by hand in the original koukan-art sources; kept as the GPU code of
// koukan_art since koukan's Lean models were removed. Plain WGSL; no imports.
// Changed: the _stable functions and pg_refl_stable are new.

struct Pigment {
    k: vec3<f32>,
    s: vec3<f32>,
    // how easily the grains of a watercolour settle (0 to 1; they gather in the hollows of the
    // paper and look grainy)
    grain: f32,
}

// A colour painted so thick that what is below does not show (reflectance, linear rgb)
fn pg_body(p: Pigment) -> vec3<f32> {
    let q = p.k / max(p.s, vec3(1e-4));
    return 1.0 + q - sqrt(q * q + 2.0 * q);
}

// The ratio absorption / scattering per colour band of a painted colour (reflectance) [r] (the
// one-constant Kubelka–Munk formula; for mixing colours whose pigments are not known)
fn pg_ks(r: vec3<f32>) -> vec3<f32> {
    let c = clamp(r, vec3(0.005), vec3(0.995));
    return (1.0 - c) * (1.0 - c) / (2.0 * c);
}

// The paints [a] and [b] (linear rgb) mixed with [b] in the proportion [t] (the absorption and the
// scattering are mixed: unlike an average of light, blue and yellow give a dark green, and a
// colour mixed into white gives a pale colour). A colour brighter than 1 (a lit colour) is divided
// by its brightest band before mixing and multiplied back after
fn pg_km(a: vec3<f32>, b: vec3<f32>, t: f32) -> vec3<f32> {
    let w = max(1.0, max(max(max(a.r, a.g), max(a.b, b.r)), max(b.g, b.b)));
    let k = mix(pg_ks(a / w), pg_ks(b / w), t);
    return (1.0 + k - sqrt(k * k + 2.0 * k)) * w;
}

fn pg_refl_stable(q: vec3<f32>) -> vec3<f32> {
    return select(1.0 / ((1.0 + q) + sqrt(q * (q + 2.0))), sqrt(q), q < vec3(0.0));
}

fn pg_body_stable(p: Pigment) -> vec3<f32> {
    return pg_refl_stable(p.k / max(p.s, vec3(1e-4)));
}

fn pg_km_stable(a: vec3<f32>, b: vec3<f32>, t: f32) -> vec3<f32> {
    let w = max(1.0, max(max(max(a.r, a.g), max(a.b, b.r)), max(b.g, b.b)));
    return pg_refl_stable(mix(pg_ks(a / w), pg_ks(b / w), t)) * w;
}
