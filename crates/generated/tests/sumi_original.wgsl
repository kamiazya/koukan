// The line of the original that src/sumi.wesl replaces, copied by hand for the comparison on
// the GPU (tests/gpu.rs) and for naga (check.sh): the constants and the expression are verbatim
// from koukan-art shaders/sumi.wgsl (the original koukan sources,
// commit 7f08981e83693d7d9cef3687ff104f9676429bce, fs_sumi); only the function around them is new.

const SUMI_PAPER = vec3(0.90, 0.87, 0.80);
const SUMI_INK = vec3(0.035, 0.037, 0.045);

fn original_ink(paper: vec3<f32>, wash: vec3<f32>, v: f32) -> vec3<f32> {
    let color = paper * wash * exp(-v * log(SUMI_PAPER / SUMI_INK));
    return color;
}
