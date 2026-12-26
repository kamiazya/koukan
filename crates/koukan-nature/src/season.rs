//! Seasons: autumn coloring of deciduous trees [`foliage`] and accumulated spring warmth [`spring`]
//! (budburst, flowers, fireflies). Both are computed from normal temperatures
//! ([`crate::sky::normals`]) and the daily temperature swing ([`crate::sky::snowpack`]).

pub mod foliage;
pub mod spring;
