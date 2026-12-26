//! Water physics: a height grid for the water surface (superposed waves), ripple speeds and shapes, vortices,
//! slow currents, wind waves and wind ripples, and the attenuation of light under water.

pub mod current;
pub mod drift;
pub mod flow;
pub mod glitter;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod grid;
pub mod optics;
pub mod paws;
pub mod pearl;
pub mod ripple;
pub mod surface;
pub mod vortex;
pub mod wind_ripples;
pub mod wind_sea;
