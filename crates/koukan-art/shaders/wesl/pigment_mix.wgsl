// The pigment and the mixing of pigments (Kubelka–Munk) on reflectances in linear rgb. The _stable functions write the
// reflectance 1 + q - sqrt(q q + 2 q) as 1 / ((1 + q) + sqrt(q (q + 2))), without the cancellation at large q. The same
// formulas in Rust: koukan_art::pigment

// A pigment: how much it absorbs, [k], and scatters, [s], in each of three colour bands (linear rgb), per layer of
// thickness 1 (the two constants of Kubelka–Munk). The table is `PG_*` in pigment_table.wgsl. A pigment that scatters
// much (lead white, cadmiums) hides what is below even when thin; one that scatters little (madder lake, viridian,
// Prussian blue) is transparent. `pg_body` is the colour of thick oil paint, `pg_film` a thin layer of watercolour,
// glaze or print
public struct Pigment {
    k: vec3<f32>,
    s: vec3<f32>,
    // How easily the grains settle in watercolour (0 to 1; they gather in the hollows of the paper and look rough)
    grain: f32,
}

// The colour of a layer so thick that nothing shows through (reflectance in linear rgb)
public fn pg_body(p: Pigment) -> vec3<f32> {
    let q = p.k / max(p.s, vec3(1e-4));
    return 1.0 + q - sqrt(q * q + 2.0 * q);
}

// Absorption ÷ scattering in each colour band for the drawn colour (reflectance) [r] (the one-constant formula of
// Kubelka–Munk, for mixing colours of the scene whose pigments are unknown)
public fn pg_ks(r: vec3<f32>) -> vec3<f32> {
    let c = clamp(r, vec3(0.005), vec3(0.995));
    return (1.0 - c) * (1.0 - c) / (2.0 * c);
}

// The colour of the paints [a] and [b] (linear rgb) mixed with the share [t] of [b] (mixes absorption and scattering;
// unlike an average of light, blue and yellow make a dark green, and white with a colour a pale colour). Colours
// above 1 (lit colours) are divided by their brightest band before mixing and scaled back after it
public fn pg_km(a: vec3<f32>, b: vec3<f32>, t: f32) -> vec3<f32> {
    let w = max(1.0, max(max(max(a.r, a.g), max(a.b, b.r)), max(b.g, b.b)));
    let k = mix(pg_ks(a / w), pg_ks(b / w), t);
    return (1.0 + k - sqrt(k * k + 2.0 * k)) * w;
}

public fn pg_refl_stable(q: vec3<f32>) -> vec3<f32> {
    return select(1.0 / ((1.0 + q) + sqrt(q * (q + 2.0))), sqrt(q), q < vec3(0.0));
}

public fn pg_body_stable(p: Pigment) -> vec3<f32> {
    return pg_refl_stable(p.k / max(p.s, vec3(1e-4)));
}

public fn pg_km_stable(a: vec3<f32>, b: vec3<f32>, t: f32) -> vec3<f32> {
    let w = max(1.0, max(max(max(a.r, a.g), max(a.b, b.r)), max(b.g, b.b)));
    return pg_refl_stable(mix(pg_ks(a / w), pg_ks(b / w), t)) * w;
}
