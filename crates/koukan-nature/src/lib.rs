//! Natural phenomena for drawing outdoor scenes. Each field has one feature, and no feature is on
//! by default. The crate computes the phenomena only; it does not draw a scene.
//!
//! | Field | Feature | Contents |
//! |---|---|---|
//! | [`sky`] | `sky` | sun and moon, calendar, skylight, sky color (scattering), clouds, fog, rainbows, coronas, stars, formulas that take weather |
//! | [`water`] | `water` | height field of a water surface, ripples, vortices, wind waves and wavelets, light in water (uses the wind formulas) |
//! | [`wind`] | `wind` | wind speed by height (log law), turbulence intensity, a field of gusts |
//! | [`motion`] | `motion` | a swimming body, minds and their parts, schools (boids), clocks, turning along arcs; `watch` checks the turning rule at every step |
//! | [`season`] | `season` | autumn coloring of deciduous trees, accumulated spring warmth (budburst, flowers, fireflies); uses the normal temperatures and snow formulas of the sky |
//! | [`plant`] | `plant` | plant shapes: a skeleton of stems, leaves and blooms grown from a growth form and a growth stage |
//!
//! There are also `wesl` (the shader parts of the chosen fields as WESL packages) and `gpu` (steps
//! the water height field with wgpu). The only dependencies between fields are `water` on `wind`
//! and `season` on `sky`.

/// Runs the Rust examples of the README and of a guide as tests, so that the text and the API stay in step.
#[cfg(all(doctest, feature = "sky", feature = "water", feature = "season"))]
#[doc = include_str!("../README.md")]
#[doc = include_str!("../../../docs/how-to-guides/check-the-sun.md")]
struct ReadmeDoctests;

/// Small numeric helpers shared by the fields (smooth curves, number conversions, angle wrapping).
#[cfg(any(feature = "sky", feature = "water"))]
mod math;
#[cfg(feature = "motion")]
pub mod motion;
#[cfg(feature = "plant")]
pub mod plant;
#[cfg(feature = "season")]
pub mod season;
#[cfg(feature = "sky")]
pub mod sky;
#[cfg(feature = "water")]
pub mod water;
#[cfg(feature = "wind")]
pub mod wind;

/// A WESL package: one module for each named file of a folder.
#[cfg(all(feature = "wesl", any(feature = "sky", feature = "water")))]
macro_rules! wesl_package {
    ($package:ident, $folder:expr,$($module:ident)+) => {
        pub mod $package {
            use wesl_core::{StaticPackage, StaticPackageModule};

            pub static PACKAGE: StaticPackage = StaticPackage {
                crate_name: env!("CARGO_PKG_NAME"),
                root: &MODULE,
                dependencies: &[],
            };

            pub static MODULE: StaticPackageModule = StaticPackageModule {
                name: stringify!($package),
                source: "",
                submodules: &[$(&$module::MODULE),+],
            };

            $(pub mod $module {
                use wesl_core::StaticPackageModule;

                pub static MODULE: StaticPackageModule = StaticPackageModule {
                    name: stringify!($module),
                    source: include_str!(concat!($folder, "/", stringify!($module), ".wgsl")),
                    submodules: &[],
                };
            })+
        }
    };
}

// WESL packages with the shader parts of each field (with the feature `wesl` and the field's own
// feature). A user's build.rs adds `koukan_nature::koukan_sky::PACKAGE` to its resolver, and its
// shaders read it with `import koukan_sky::clear::dome_clear;`.
#[cfg(all(feature = "wesl", feature = "sky"))]
wesl_package!(
    koukan_sky,
    concat!(env!("OUT_DIR"), "/sky"), // from shaders/sky, by build.rs
    adapt altocumulus cirrus clear cloud_light corona cumulus low_cloud moon_disc moon_sky noise ozone rain rainbow
    reflection shell stars twilight veil
);
#[cfg(all(feature = "wesl", feature = "water"))]
wesl_package!(koukan_water, "../shaders/water", caustic_waves);
