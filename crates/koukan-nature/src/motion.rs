//! Animal motion: a swimming body [`body`], minds and steering [`mind`], parts of minds and the
//! interfaces they read [`parts`], rules applied in a fixed order [`rule`], clocks [`clock`],
//! activity by day and night [`diel`], random draws [`draw`], a small 3D vector type [`v3`],
//! schools [`school`] (boids), turning [`swim`], and the rule that bodies turn along arcs
//! [`turning`]. The caller supplies what differs between species, such as body length and speed.

pub mod body;
pub mod clock;
pub mod diel;
pub mod draw;
pub mod mind;
pub mod parts;
pub mod rule;
pub mod school;
pub mod swim;
pub mod turning;
pub mod v3;
