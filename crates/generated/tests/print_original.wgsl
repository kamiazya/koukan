// A hand copy of the tone-step function of koukan-art shaders/shin_hanga.wgsl (the original
// koukan-art sources, git blob c9d92f4cd0ba1820fdcb565fb320e35ef71c51cc), for the comparison on
// the GPU (tests/gpu.rs) and for naga (check.sh); src/print.wesl replaces it. Changed: the
// function is named print_steps; the two fields `steps` and `soft` of the parameter struct that
// the original reads (and that the library does not set) are the arguments `steps` and `soft`;
// the comment is translated from Japanese into English. The body is otherwise verbatim.

// The lightness of a print block: gathers a smooth lightness [l] (0 to 1) into steps and softens
// the borders a little
fn print_steps(l: f32, steps: f32, soft: f32) -> f32 {
    let s = l * steps;
    let f = fract(s);
    let k = smoothstep(0.5 - soft, 0.5 + soft, f);
    return (floor(s) + k) / steps;
}
