// Tone steps (posterization): a lightness gathered into `steps` flat tones with soft borders.
// The same formula in Rust: koukan_art::print. Use a soft of 1e-7 or more: with less,
// both edges can round to 0.5, and WGSL leaves smoothstep indeterminate for an empty edge.
//
// Written by hand in the original koukan-art sources; kept as the GPU code of
// koukan_art since koukan's Lean models were removed. Plain WGSL; no imports.
// Changed: steps and soft, fields of a parameter struct in the original, are arguments.

fn print_steps(l: f32, steps: f32, soft: f32) -> f32 {
    let s = l * steps;
    let k = smoothstep(0.5 - soft, 0.5 + soft, fract(s));
    return (floor(s) + k) / steps;
}
