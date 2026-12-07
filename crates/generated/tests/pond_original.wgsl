// A hand copy of the reflection branch of the pond function of koukan-art
// shaders/impression.wgsl (the original koukan-art sources, commit
// 7f08981e83693d7d9cef3687ff104f9676429bce, git blob ec1883573f2cfb8efbf79edce6a994f7e19b2e7b), for
// the comparison on the GPU (tests/gpu.rs) and for naga (check.sh); src/pond.wesl replaces it. It
// needs tests/color_original.wgsl before it (oklab, from_oklab, value_noise). Changed:
// * the function is named envelope_pond and returns only the reflected colour: the original's
//   first lines, which read the source texture (textureDimensions, bundle_at, kind_of, sb_base,
//   sb_under) and return `c` unchanged where the pixel is not under water or the top centre of the
//   frame is sky, are left out; the caller makes that decision;
// * the reference-scaled position `p`, computed in the original from `uv` and the texture size,
//   is the argument `p`;
// * `vec2(cv_envelope_hand().pond_x, cv_envelope_hand().pond_y)`, two fields of a parameter struct
//   that the library does not set, is the argument `pond`, and `imp_night()` (a uniform) is the
//   argument `night`;
// * the comment is translated from Japanese into English.
// The remaining lines are otherwise verbatim.

fn envelope_pond(c: vec3<f32>, p: vec2<f32>, pond: vec2<f32>, night: f32) -> vec3<f32> {
    let lab = oklab(max(c, vec3(0.0)));
    // (the reflection of a cloud is long sideways: a cloud above the water surface looks
    // flattened vertically, the more so the nearer it is)
    let cloud = smoothstep(0.45, 0.75, value_noise(p / vec2(pond.y, 0.45 * pond.y) + 911.0));
    let water = vec3(clamp(lab.x + 0.12, 0.35, 0.7), 0.012, -0.07);
    let sky = vec3(0.86, 0.025, 0.012);
    let refl = mix(water, sky, cloud);
    return max(from_oklab(mix(lab, refl, pond.x * (1.0 - 0.6 * night))), vec3(0.0));
}
