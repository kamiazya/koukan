// Pond reflection: still water seen from above, painted with the sky and the clouds it reflects,
// as a blend in OKLab toward a sky colour. The same formula in Rust: koukan_art::pond. Whether a
// pixel is water, and its position p scaled to a reference size, are the caller's.
//
// Written by hand in the original koukan-art sources; kept as the GPU code of
// koukan_art since koukan's Lean models were removed. Plain WGSL; needs color.wgsl before it
// (koukan_art::wgsl::compose). Changed: the texture reads of the original stay with the caller;
// p, pond (weight, cloud size) and night are arguments; a cloud size in [0, 0.001) or a NaN is
// taken as 0.001 (the original gives a NaN at 0).

fn envelope_pond(c: vec3<f32>, p: vec2<f32>, pond: vec2<f32>, night: f32) -> vec3<f32> {
    let size = select(select(0.001, pond.y, pond.y < 0.0), pond.y, 0.001 < pond.y);
    let lab = oklab(max(c, vec3(0.0)));
    // (the reflection of a cloud is long sideways: a cloud above the water surface looks
    // flattened vertically, the more so the nearer it is)
    let cloud = smoothstep(0.45, 0.75, value_noise(p / vec2(size, 0.45 * size) + 911.0));
    let water = vec3(clamp(lab.x + 0.12, 0.35, 0.7), 0.012, -0.07);
    let sky = vec3(0.86, 0.025, 0.012);
    let refl = mix(water, sky, cloud);
    return max(from_oklab(mix(lab, refl, pond.x * (1.0 - 0.6 * night))), vec3(0.0));
}
