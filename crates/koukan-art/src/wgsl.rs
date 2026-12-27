//! The WGSL of each module, as text to put in front of the caller's shader.
//!
//! Each [`Shader`] is plain WGSL: functions and constants, no entry points, no bindings, no
//! `import`. Some use the functions of others ([`Shader::needs`]); [`compose`] puts the shaders
//! asked for and the ones they need in order, each once:
//!
//! ```
//! use koukan_art::wgsl::{Shader, compose};
//!
//! let source = compose(&[Shader::Marks, Shader::Pond]);
//! // color, brush, marks, pond: color once, before both that use it
//! assert_eq!(source.matches("fn value_noise(").count(), 1);
//! let mine = format!("{source}\n@fragment fn fs_main() -> @location(0) vec4<f32> {{ return vec4(0.0); }}");
//! # drop(mine);
//! ```

/// One WGSL module of this crate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shader {
    /// `oklab`, `from_oklab`, `luma`, `hash21`, `value_noise` ([`crate::color`]).
    Color,
    /// `cv_stroke_lift`, `cv_stroke_width` ([`crate::brush`]).
    Brush,
    /// `cv_stroke_bend`, `cv_stroke_split`, `cv_stroke_paint`, `cv_stroke_outline` ([`crate::marks`]).
    Marks,
    /// `print_steps` ([`crate::print`]).
    Print,
    /// `envelope_pond` ([`crate::pond`]).
    Pond,
    /// `struct Pigment`, `pg_ks`, `pg_km`, `pg_body` and their `_stable` forms ([`crate::pigment`]).
    Pigment,
    /// `SUMI_PAPER`, `SUMI_INK`, `sumi_ink` ([`crate::sumi`]).
    Sumi,
}

impl Shader {
    /// Every shader, each after the ones it needs.
    pub const ALL: [Self; 7] = [
        Self::Color,
        Self::Brush,
        Self::Marks,
        Self::Print,
        Self::Pond,
        Self::Pigment,
        Self::Sumi,
    ];

    /// The WGSL text of this module alone.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Color => include_str!(concat!(env!("OUT_DIR"), "/color.wgsl")),
            Self::Brush => include_str!(concat!(env!("OUT_DIR"), "/brush.wgsl")),
            Self::Marks => include_str!(concat!(env!("OUT_DIR"), "/marks.wgsl")),
            Self::Print => include_str!("../shaders/print.wgsl"),
            Self::Pond => include_str!("../shaders/pond.wgsl"),
            Self::Pigment => include_str!(concat!(env!("OUT_DIR"), "/pigment_mix.wgsl")),
            Self::Sumi => include_str!("../shaders/sumi.wgsl"),
        }
    }

    /// The modules whose functions this one calls (they must come before it).
    #[must_use]
    pub const fn needs(self) -> &'static [Self] {
        match self {
            Self::Marks => &[Self::Color, Self::Brush],
            Self::Pond => &[Self::Color],
            Self::Color | Self::Brush | Self::Print | Self::Pigment | Self::Sumi => &[],
        }
    }
}

/// The text of `shaders` and of the modules they need, each once, every module after the ones it
/// needs (in the order of [`Shader::ALL`]).
#[must_use]
pub fn compose(shaders: &[Shader]) -> String {
    let wanted = |s: Shader| shaders.iter().any(|&w| w == s || w.needs().contains(&s));
    Shader::ALL
        .into_iter()
        .filter(|&s| wanted(s))
        .map(Shader::text)
        .collect::<Vec<_>>()
        .join("\n")
}
