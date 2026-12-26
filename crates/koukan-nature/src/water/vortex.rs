//! Flow of a single vortex on the water surface (Lamb–Oseen: near-solid rotation inside the core, falling off as
//! 1/r outside).

use std::f32::consts::{PI, TAU};

/// Radius of peak swirl speed of a Lamb–Oseen vortex, in core radii, and the speed there relative to circulation
/// / (2π × core radius).
pub const LAMB_PEAK: f32 = 1.12;
pub const LAMB_PEAK_SHARE: f32 = 0.638;

/// Flow and vorticity (1/s) of a vortex at the offset (`dx`, `dz`) from its centre. `strength` is the
/// circulation, positive counter-clockwise seen from above (from x toward −z), and `core` the core radius, which
/// must not be 0.
#[must_use]
pub fn lamb_oseen(strength: f32, core: f32, (dx, dz): (f32, f32)) -> ([f32; 2], f32) {
    let r2 = dx * dx + dz * dz;
    let c2 = core * core;
    let swirl = strength / (TAU * r2.max(1e-6)) * (1.0 - (-r2 / c2).exp());
    ([swirl * dz, -swirl * dx], strength / (PI * c2) * (-r2 / c2).exp())
}

/// Circulation of a vortex with core radius `core` whose peak swirl speed is `spin` times the flow speed `speed`.
#[must_use]
pub fn strength_for(core: f32, spin: f32, speed: f32) -> f32 {
    TAU * core * LAMB_PEAK * spin * speed / LAMB_PEAK_SHARE
}
