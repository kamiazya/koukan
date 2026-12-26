//! Pond reflection: still water seen from above, painted with the sky and the clouds it
//! reflects, as a blend in `OKLab` toward a sky colour. WGSL: [`crate::wgsl::Shader::Pond`] (it
//! uses `Color`).
//!
//! Only the arithmetic: whether a pixel is water, and the position `p` scaled to a reference
//! size, are the caller's.

use crate::builtin::{clamp, max, mix, smoothstep};
use crate::color::{from_oklab, oklab, value_noise};

/// The reflected colour of the colour `c` at the position `p`: `pond = (weight, cloud size)`,
/// `night` (0 to 1) weakens the reflection.
///
/// The cloud size `pond[1]` divides `p`, so where `0 <= pond[1] < 0.001` (`-0` included) or it is a
/// NaN, 0.001 is used instead (the formula gives a NaN at 0). Every other value is used as given;
/// no value of a negative size is promised.
#[must_use]
pub fn envelope_pond(c: [f32; 3], p: [f32; 2], pond: [f32; 2], night: f32) -> [f32; 3] {
    let size = if 0.001 < pond[1] || pond[1] < 0.0 {
        pond[1]
    } else {
        0.001
    };
    let lab = oklab(c.map(|x| max(x, 0.0)));
    // The reflection of a cloud is long sideways: a cloud above the water looks flattened
    // vertically, the more so the nearer it is
    let cloud = smoothstep(
        0.45,
        0.75,
        value_noise([p[0] / size + 911.0, p[1] / (0.45 * size) + 911.0]),
    );
    let water = [clamp(lab[0] + 0.12, 0.35, 0.7), 0.012, -0.07];
    let sky = [0.86, 0.025, 0.012];
    let w = pond[0] * (1.0 - 0.6 * night);
    from_oklab([0, 1, 2].map(|j| mix(lab[j], mix(water[j], sky[j], cloud), w))).map(|x| max(x, 0.0))
}
