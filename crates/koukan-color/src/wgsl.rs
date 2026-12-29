//! The functions for shaders, as plain WGSL to put in front of the caller's shader. Each text is one function that needs no
//! other:
//!
//! ```
//! use koukan_color::wgsl;
//!
//! let mine = "@fragment fn fs(@location(0) c: vec3<f32>) -> @location(0) vec4<f32> { return vec4(linear_to_srgb(c), 1.0); }";
//! let source = format!("{}\n{mine}", wgsl::LINEAR_TO_SRGB);
//! assert!(source.starts_with("fn linear_to_srgb("));
//! ```
//!
//! With the feature `wesl` the same functions are the WESL module `koukan_color::color`
//! (`koukan_color::koukan_color::PACKAGE`).
//!
//! They take finite numbers. WGSL lets a GPU assume that there is no NaN and no infinity, so what comes out for one is not
//! defined. `SPEC.md` has the tolerances against [`mod@crate::f64`].

/// `oklab(c: vec3<f32>) -> vec3<f32>`: linear sRGB to `OKLab`. For colours outside the gamut, a negative cone response is
/// taken as 0, unlike in [`mod@crate::f32`]: `pow` has no negative base.
pub const OKLAB: &str = include_str!("../shaders/oklab.wgsl");
/// `from_oklab(lab: vec3<f32>) -> vec3<f32>`: `OKLab` to linear sRGB. Outside the gamut a component below 0 becomes 0, and
/// one above 1 stays.
pub const FROM_OKLAB: &str = include_str!("../shaders/from_oklab.wgsl");
/// `luma(c: vec3<f32>) -> f32`: the relative luminance of a linear colour. Meant for colours within the gamut; nothing is
/// clamped.
pub const LUMA: &str = include_str!("../shaders/luma.wgsl");
/// `srgb_to_linear(v: vec3<f32>) -> vec3<f32>`: decodes sRGB, like [`crate::f32::srgb_to_linear`]. Nothing is clamped: below
/// 0 the straight part goes on, above 1 the curve.
pub const SRGB_TO_LINEAR: &str = include_str!("../shaders/srgb_to_linear.wgsl");
/// `linear_to_srgb(v: vec3<f32>) -> vec3<f32>`: encodes to sRGB, clamped to 0 to 1, like [`crate::f32::linear_to_srgb`].
pub const LINEAR_TO_SRGB: &str = include_str!("../shaders/linear_to_srgb.wgsl");
