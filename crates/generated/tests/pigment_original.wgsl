// A hand copy of three functions of koukan-art shaders/pigment.wgsl (the original koukan-art
// sources, commit 7f08981e83693d7d9cef3687ff104f9676429bce, git blob
// 9b0534832b7e92f18e8a851b2ee6b4fd1e00fb33), pg_body, pg_ks and pg_km, with the struct Pigment that
// pg_body reads, for the comparison on the GPU (tests/gpu.rs) and for naga (check.sh);
// src/pigment.wesl replaces the three functions. The struct and the function bodies are verbatim.
// Changed: the WESL visibility keyword `public` before the struct and each `fn` is removed and the
// two imports of the file (oklab, luma and a pigment table, which these three functions do not
// use) are left out, so that the file is a plain WGSL module; the comments are translated from
// Japanese into English, and the comment of the struct is shortened where it names other files of
// the original. The rest of the file (pg_blend, pg_film, pg_lay and the others) is not copied.

// Pigment: per colour band (linear rgb), the amount it absorbs [k] and the amount it scatters [s]
// (the two Kubelka–Munk constants, per layer of thickness 1). Pigments that scatter much (lead
// white, cadmium) hide what is below even when thin; those that scatter little (madder lake,
// viridian, Prussian blue) let it show through. A thick oil colour is `pg_body`, a thin layer of
// watercolour, glaze or print `pg_film`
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
// one-constant Kubelka–Munk formula; for mixing colours of the scene whose pigments are not known)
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
