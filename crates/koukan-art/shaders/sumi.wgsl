// Sumi ink absorption (Beer–Lambert): paper * wash * exp(-v ln(SUMI_PAPER / SUMI_INK)), v the
// ink density in [0, 1]. The same formula in Rust: koukan_art::sumi.
//
// Written by hand in the original koukan-art sources; kept as the GPU code of
// koukan_art since koukan's Lean models were removed. Plain WGSL; no imports.
// Changed: the line of the original fragment shader is the function sumi_ink; the exponent is
// limited to [-87, 87], with 0 where it is not above -87.

const SUMI_PAPER = vec3(0.90, 0.87, 0.80);
const SUMI_INK = vec3(0.035, 0.037, 0.045);

fn sumi_ink(paper: vec3<f32>, wash: vec3<f32>, v: f32) -> vec3<f32> {
    let a = -v * log(SUMI_PAPER / SUMI_INK);
    return select(vec3(0.0), paper * wash * exp(clamp(a, vec3(-87.0), vec3(87.0))), a > vec3(-87.0));
}
