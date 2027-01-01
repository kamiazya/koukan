// Hash and value noise with its fBm (WESL module `koukan_sky::noise`).
import package::shell::{DOME_NOISE_VAR};

// Pseudo-random number, at least 0 and below 1, for the cell with integer coordinates [p]. It mixes
// integers, because hashes based on sin lose precision for large arguments on some GPUs and then
// show the grid. The mixing steps and constants are those of `pcg2d` (Jarzynski and Olano, "Hash
// Functions for GPU Rendering", Journal of Computer Graphics Techniques 9(3), 2020), except for the
// first step: each coordinate is multiplied by a constant of its own, and nothing is added.
public fn dome_hash(p: vec2<f32>) -> f32 {
    var v = bitcast<vec2<u32>>(vec2<i32>(p)) * vec2(1664525u, 1013904223u);
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2(16u));
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v = v ^ (v >> vec2(16u));
    return f32(v.x & 0x00ffffffu) / 16777216.0;
}

// Value of the standard normal distribution at the quantile [u] (a logistic approximation, with [u]
// clamped to 0.01 to 0.99).
public fn slope_quantile(u: f32) -> f32 {
    let v = clamp(u, 0.01, 0.99);
    return log(v / (1.0 - v)) / 1.702;
}

// Value noise: random values at the grid points, joined smoothly (0 to 1).
public fn dome_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    // Quintic blend. With a cubic one, creases at the cell borders show as squares when the noise
    // is strongly magnified.
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = dome_hash(i);
    let b = dome_hash(i + vec2(1.0, 0.0));
    let c = dome_hash(i + vec2(0.0, 1.0));
    let d = dome_hash(i + vec2(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// fBm of value noise (5 octaves). Each octave is also rotated; with aligned grids, cloud edges
// would line up with the axes.
public fn dome_fbm(p0: vec2<f32>) -> f32 {
    var p = p0;
    var sum = 0.0;
    var amp = 0.5;
    for (var k = 0; k < 5; k++) {
        sum += amp * dome_noise(p);
        p = mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * p * 2.03 + vec2(1.7, 9.2);
        amp *= 0.5;
    }
    return sum;
}

// fBm in which octaves finer than [foot] (in units of the pattern) are replaced by their mean 0.5
// (x), and the variation lost by doing so (y, a standard deviation). The weights and rotations are
// those of dome_fbm.
public fn dome_fbm_lod(p0: vec2<f32>, foot: f32) -> vec2<f32> {
    var p = p0;
    var sum = 0.0;
    var lost = 0.0;
    var amp = 0.5;
    var size = foot;
    for (var k = 0; k < 5; k++) {
        // An octave whose cell (size 1) is covered by more than about half averages out within the
        // pixel.
        let keep = 1.0 - smoothstep(0.35, 0.7, size);
        if keep > 0.0 {
            sum += amp * mix(0.5, dome_noise(p), keep);
        } else {
            sum += amp * 0.5;
        }
        lost += amp * amp * (1.0 - keep * keep);
        p = mat2x2<f32>(0.8, 0.6, -0.6, 0.8) * p * 2.03 + vec2(1.7, 9.2);
        amp *= 0.5;
        size *= 2.03;
    }
    return vec2(sum, sqrt(lost * DOME_NOISE_VAR));
}
