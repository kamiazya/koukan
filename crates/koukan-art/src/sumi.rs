//! Sumi ink absorption (Beer–Lambert): the colour of paper under an ink of density `v`. WGSL:
//! [`crate::wgsl::Shader::Sumi`].

use crate::builtin::min;

/// The colour of bare paper and of the densest ink (linear RGB).
pub const SUMI_PAPER: [f32; 3] = [0.90, 0.87, 0.80];
pub const SUMI_INK: [f32; 3] = [0.035, 0.037, 0.045];

/// `paper * wash * exp(-v ln(SUMI_PAPER / SUMI_INK))` per channel: at `v = 0` the paper, at
/// `v = 1` the paper darkened to the ink's share of it.
///
/// `v` is meant to be in [0, 1]. Far outside it the exponent is limited, so that finite colours give no infinity from
/// `exp` and no NaN: above 87 it is taken as 87, and where it is not above -87 (a NaN `v` included) the result is `0`.
#[must_use]
pub fn sumi_ink(paper: [f32; 3], wash: [f32; 3], v: f32) -> [f32; 3] {
    [0, 1, 2].map(|c| {
        let a = -v * (SUMI_PAPER[c] / SUMI_INK[c]).ln();
        if a > -87.0 {
            paper[c] * wash[c] * min(a, 87.0).exp()
        } else {
            0.0
        }
    })
}
