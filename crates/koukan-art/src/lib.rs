//! Shared parts of painterly rendering. The GPU code is WGSL ([`wgsl`]); each module of this table has the
//! same formulas in Rust `f32`, for the CPU, for tests and for values computed once per frame.
//!
//! | Module | Contents | WGSL ([`wgsl::Shader`]) |
//! |---|---|---|
//! | [`color`] | `OKLab` both ways, Rec. 709 luma, `hash21`, `value_noise` | `Color` |
//! | [`brush`] | Where a brush stroke lifts off, its width along the stroke | `Brush` |
//! | [`marks`] | The bend of a stroke, its split bristle tips, its paint height, its outline | `Marks` (uses `Brush`, `Color`) |
//! | [`mod@print`] | Tone steps (posterization with soft borders) | `Print` |
//! | [`pond`] | A still-water reflection of the sky, with value-noise clouds | `Pond` (uses `Color`) |
//! | [`pigment`] | Kubelka–Munk mixing of two colours, reflectance of a thick layer | `Pigment` |
//! | [`sumi`] | Sumi ink absorption (Beer–Lambert) | `Sumi` |
//! | `grading` (feature `grading`) | White balance and vignette for the whole picture | none (CPU only) |
//!
//! These modules plan a picture before it is drawn. They are Rust only and use no GPU. All but `framing` need the
//! feature `painting`:
//!
//! | Module | Contents |
//! |---|---|
//! | `framing` (feature `framing`) | Rules of composition, the search for the best one, crops that hold the subject |
//! | `detail` | The size at which to draw a still picture, from the eye and the memory of the device |
//! | `pace` | The frame rate, from the speed of what moves in the picture |
//! | `plan` | The stages of making a painting |
//! | `hand` | The hand of a painter: speed, movement of the brush, order of the strokes |
//! | `reveal` | When and how fast strokes are shown as they are added |
//!
//! The feature `wesl` provides shader modules (under `shaders/wesl`) as the WESL package
//! `koukan_art::koukan_art::PACKAGE`. Beside the modules above it has `pigment` and `pigment_table` (layers of paint
//! and a table of pigments), `light` (the light on raised paint), `wet` (edges on wet and dry paper) and `dabs`
//! (planes divided by the marks of the brush).
//!
//! The Rust functions write the WGSL built-ins by the WGSL specification's own definitions
//! (`mix(a, b, t) = a (1 - t) + b t`, `max(a, b) = a < b ? b : a`, `smoothstep` by its formula,
//! `fract(x) = x - floor(x)`, `dot` left to right). A GPU may compute a built-in otherwise, and
//! WGSL lets it assume no NaN or infinity, so the GPU agrees with the CPU only within the
//! tolerances that `koukan-gpu-check` measures, not bit for bit.

#![expect(clippy::many_single_char_names, reason = "the one-letter names of the WGSL formulas")]

pub mod brush;
pub mod color;
#[cfg(feature = "painting")]
pub mod detail;
#[cfg(feature = "framing")]
pub mod framing;
#[cfg(feature = "grading")]
pub mod grading;
#[cfg(feature = "painting")]
pub mod hand;
pub mod marks;
#[cfg(feature = "painting")]
pub mod pace;
pub mod pigment;
#[cfg(feature = "painting")]
pub mod plan;
pub mod pond;
pub mod print;
#[cfg(feature = "painting")]
pub mod reveal;
pub mod sumi;
pub mod wgsl;

/// The WESL package: one module for each file under `shaders/wesl`.
#[cfg(feature = "wesl")]
macro_rules! wesl_package {
    ($($module:ident: $file:expr,)+) => {
        pub mod koukan_art {
            use wesl_core::{StaticPackage, StaticPackageModule};

            pub static PACKAGE: StaticPackage = StaticPackage {
                crate_name: env!("CARGO_PKG_NAME"),
                root: &MODULE,
                dependencies: &[],
            };

            pub static MODULE: StaticPackageModule = StaticPackageModule {
                name: "koukan_art",
                source: "",
                submodules: &[$(&$module::MODULE),+],
            };

            $(pub mod $module {
                use wesl_core::StaticPackageModule;

                pub static MODULE: StaticPackageModule = StaticPackageModule {
                    name: stringify!($module),
                    source: include_str!($file),
                    submodules: &[],
                };
            })+
        }
    };
}

// The build.rs of the caller adds `koukan_art::koukan_art::PACKAGE` to its resolver (WESL names it by the crate, then the
// package). `color` comes from build.rs, which puts the functions of `kasane` into it.
#[cfg(feature = "wesl")]
wesl_package! {
    brush: "../shaders/wesl/brush.wgsl",
    color: concat!(env!("OUT_DIR"), "/wesl/color.wgsl"),
    dabs: "../shaders/wesl/dabs.wgsl",
    light: "../shaders/wesl/light.wgsl",
    marks: "../shaders/wesl/marks.wgsl",
    pigment: "../shaders/wesl/pigment.wgsl",
    pigment_mix: "../shaders/wesl/pigment_mix.wgsl",
    pigment_table: "../shaders/wesl/pigment_table.wgsl",
    wet: "../shaders/wesl/wet.wgsl",
}

/// The WGSL built-ins by their definitions in the WGSL specification.
mod builtin {
    /// `mix(e1, e2, e3) = e1 (1 - e3) + e2 e3` (WGSL § 17.5.42).
    pub fn mix(a: f32, b: f32, t: f32) -> f32 {
        a * (1.0 - t) + b * t
    }

    /// `max(e1, e2) = e1 < e2 ? e2 : e1` (also for a NaN, unlike `f32::max`).
    pub fn max(a: f32, b: f32) -> f32 {
        if a < b { b } else { a }
    }

    /// `min(e1, e2) = e2 < e1 ? e2 : e1`.
    pub fn min(a: f32, b: f32) -> f32 {
        if b < a { b } else { a }
    }

    /// `clamp(e, low, high) = min(max(e, low), high)` (one of the two readings WGSL allows).
    pub fn clamp(e: f32, low: f32, high: f32) -> f32 {
        min(max(e, low), high)
    }

    /// `smoothstep(low, high, x) = t t (3 - 2 t)`, `t = clamp((x - low) / (high - low), 0, 1)`.
    pub fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
        let t = clamp((x - low) / (high - low), 0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// `fract(e) = e - floor(e)` (WGSL § 17.5.28; `f32::fract` is `e - trunc(e)`).
    pub fn fract(x: f32) -> f32 {
        x - x.floor()
    }

    /// `step(edge, x) = edge <= x ? 1 : 0`.
    pub fn step(edge: f32, x: f32) -> f32 {
        if edge <= x { 1.0 } else { 0.0 }
    }

    /// `dot(x, y) = (x0 y0 + x1 y1) + x2 y2`, left to right, without fusion.
    pub fn dot(x: [f32; 3], y: [f32; 3]) -> f32 {
        (x[0] * y[0] + x[1] * y[1]) + x[2] * y[2]
    }

    /// `length(e) = sqrt(e.x e.x + e.y e.y)` of a `vec2`.
    pub fn length(e: [f32; 2]) -> f32 {
        (e[0] * e[0] + e[1] * e[1]).sqrt()
    }
}
