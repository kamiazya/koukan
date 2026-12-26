//! Attenuation of light in water: shared physics, plus the contents of a given water. Light that travels down,
//! hits an object and comes back up to the eye is attenuated by the diffuse attenuation coefficient Kd(λ) (1/m)
//! at each wavelength. Kd is the sum of pure water and phytoplankton (Kd = Kw + χ Chl^e, Morel and Maritorena;
//! Chl is the chlorophyll a concentration) and of dissolved organic matter (CDOM, the brown pigment of decaying
//! leaves). The latter absorbs `a_g(440) exp(−0.014 (λ − 440))` (slope from Bricaud et al. 1981), divided by the
//! mean cosine of downwelling light, 0.85. Waters differ only in their contents (`chl` and `cdom` of [`Water`]).
//!
//! Sources: Morel, Maritorena, "Bio-optical properties of oceanic waters: A reappraisal", JGR 106(C4) 7163–7180
//! (2001), table 2 (Kw from the pure-water absorption of Pope and Fry 1997). Colours use the transmission every
//! 10 nm with weights that convert it to linear sRGB through the CIE 1931 colour matching functions × D65 (the
//! last three numbers of each row of [`TABLE`], normalised so that white, 1 at every wavelength, gives 1;
//! computed with Python's colour-science). Typical inland waters: chlorophyll a of 1 to 3 mg/m³ (oligotrophic)
//! and 10 to 100 mg/m³ (eutrophic); CDOM `a_g(440)` of 0.1 to 0.5 /m in clear lakes and 2 to 10 /m in brown bogs
//! (Kirk, "Light and Photosynthesis in Aquatic Ecosystems", 3rd ed., chapter 3).

/// Rows of wavelength (nm), Kw of pure water (1/m), e, χ, and the linear sRGB weights (red, green, blue).
pub const TABLE: [(f32, f32, f32, f32, [f32; 3]); 31] = [
    (400.0, 0.01042, 0.64358, 0.11748, [0.00094, -0.00081, 0.00569]),
    (410.0, 0.00812, 0.65175, 0.12259, [0.00310, -0.00271, 0.01921]),
    (420.0, 0.00758, 0.65917, 0.12269, [0.00952, -0.00847, 0.06106]),
    (430.0, 0.00770, 0.66583, 0.11779, [0.01738, -0.01605, 0.12152]),
    (440.0, 0.00885, 0.67175, 0.10963, [0.02211, -0.02199, 0.18513]),
    (450.0, 0.01148, 0.67692, 0.10165, [0.01638, -0.02002, 0.20909]),
    (460.0, 0.01188, 0.68134, 0.09393, [0.00200, -0.01113, 0.19759]),
    (470.0, 0.01251, 0.68501, 0.08649, [-0.01622, 0.00378, 0.14744]),
    (480.0, 0.01444, 0.68794, 0.07932, [-0.03400, 0.02212, 0.09195]),
    (490.0, 0.01660, 0.68955, 0.07242, [-0.04626, 0.03894, 0.04655]),
    (500.0, 0.02188, 0.68880, 0.06579, [-0.06395, 0.06332, 0.02301]),
    (510.0, 0.03385, 0.68567, 0.05943, [-0.08409, 0.09592, 0.00666]),
    (520.0, 0.04214, 0.68015, 0.05341, [-0.09202, 0.12621, -0.00582]),
    (530.0, 0.04454, 0.67224, 0.04829, [-0.08275, 0.14849, -0.01247]),
    (540.0, 0.04846, 0.66195, 0.04419, [-0.05306, 0.14896, -0.01555]),
    (550.0, 0.05746, 0.64927, 0.04111, [-0.01275, 0.14233, -0.01673]),
    (560.0, 0.06280, 0.64000, 0.03900, [0.03749, 0.12203, -0.01572]),
    (570.0, 0.07034, 0.62300, 0.03600, [0.09189, 0.09541, -0.01366]),
    (580.0, 0.09038, 0.61000, 0.03300, [0.14827, 0.06740, -0.01133]),
    (590.0, 0.13584, 0.61800, 0.03250, [0.18192, 0.03569, -0.00808]),
    (600.0, 0.22310, 0.62600, 0.03400, [0.21113, 0.01315, -0.00587]),
    (610.0, 0.26506, 0.63400, 0.03600, [0.21050, -0.00236, -0.00394]),
    (620.0, 0.27612, 0.64200, 0.03850, [0.18169, -0.00939, -0.00249]),
    (630.0, 0.29218, 0.65300, 0.04200, [0.13234, -0.00987, -0.00144]),
    (640.0, 0.31134, 0.66300, 0.04400, [0.09392, -0.00837, -0.00085]),
    (650.0, 0.34052, 0.67200, 0.04500, [0.05728, -0.00560, -0.00046]),
    (660.0, 0.41048, 0.68200, 0.04750, [0.03354, -0.00344, -0.00025]),
    (670.0, 0.43946, 0.69500, 0.05150, [0.01827, -0.00192, -0.00013]),
    (680.0, 0.46543, 0.69300, 0.05050, [0.00932, -0.00099, -0.00006]),
    (690.0, 0.51640, 0.64000, 0.03900, [0.00403, -0.00043, -0.00003]),
    (700.0, 0.62438, 0.60000, 0.03000, [0.00207, -0.00022, -0.00001]),
];

/// Spectral slope of CDOM absorption (1/nm), and the mean cosine of downwelling light (Kd ≈ a / 0.85).
const CDOM_SLOPE: f32 = 0.014;
const MU_D: f32 = 0.85;

/// Contents of water: chlorophyll a concentration `chl` (mg/m³), and absorption of dissolved organic matter at
/// 440 nm `cdom` (1/m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    pub chl: f32,
    pub cdom: f32,
}

impl Water {
    #[must_use]
    pub const fn new(chl: f32, cdom: f32) -> Self {
        Self { chl, cdom }
    }

    /// Contents moved toward `other` by the fraction `t` (clamped to 0 to 1).
    #[must_use]
    pub fn mix(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self::new(
            self.chl + (other.chl - self.chl) * t,
            self.cdom + (other.cdom - self.cdom) * t,
        )
    }

    /// Kd (1/m) at the wavelength of one table row.
    fn kd(self, (nm, kw, e, chi, _): (f32, f32, f32, f32, [f32; 3])) -> f32 {
        kw + chi * self.chl.max(0.0).powf(e) + self.cdom.max(0.0) * (-CDOM_SLOPE * (nm - 440.0)).exp() / MU_D
    }

    /// Colour of white light after `path` metres of water (linear sRGB, white = 1, negative values clipped to 0).
    #[must_use]
    pub fn seen(self, path: f32) -> [f32; 3] {
        weigh(|row| (-self.kd(row) * path.max(0.0)).exp())
    }

    /// Attenuation coefficients (1/m) per colour channel that match [`Self::seen`] at the distance `path` (m), so
    /// that a shader only needs `exp(−k × distance)` per channel. A sum over wavelengths is not a single
    /// exponential, so choose `path` near the typical distance.
    #[must_use]
    pub fn channels(self, path: f32) -> [f32; 3] {
        let path = path.max(1e-3);
        self.seen(path).map(|t| -t.max(1e-6).ln() / path)
    }

    /// Fraction of light R∞ returned by water too deep to see the bottom (linear sRGB, relative to a white bottom
    /// in white light): `0.33 bb / (a + bb)` (Gordon et al. 1975; Morel and Prieur 1977). The backscattering
    /// coefficient bb is that of pure water (half of Morel 1974, `b(500)` = 0.00288 /m, λ^−4.32) plus
    /// phytoplankton (Morel and Maritorena 2001, equations 14 to 16: `b_p(550)` = 0.416 Chl^0.766, backscattered
    /// fraction 0.002 + 0.01 (0.5 − 0.25 log10 Chl)). The absorption a comes from inverting `Kd ≈ (a + bb) / μd`.
    #[must_use]
    pub fn reflectance(self) -> [f32; 3] {
        weigh(|row| {
            let back = self.back(row.0);
            let absorb = (MU_D * self.kd(row) - back).max(1e-4);
            0.33 * back / (absorb + back)
        })
    }

    /// Scattering coefficient b (1/m) for green light (550 nm): pure water (Morel 1974, `b(500)` = 0.00288 /m,
    /// λ^−4.32) plus phytoplankton (Morel and Maritorena 2001, equation 14: `b_p(550)` = 0.416 Chl^0.766).
    /// Chlorophyll of 1.5, 0.3 and 0.08 mg/m³ gives about 0.57, 0.17 and 0.06.
    #[must_use]
    pub fn scatter(self) -> f32 {
        0.00288 * (550.0_f32 / 500.0).powf(-4.32) + 0.416 * self.chl.max(0.0).powf(0.766)
    }

    /// Fraction of the caustic pattern on the bottom that survives `path` metres of water: the unscattered share,
    /// exp(−b × path). Only sunlight that arrives unscattered forms the pattern. Light scattered even once by
    /// phytoplankton spreads by a few degrees, which blurs it by a few centimetres at a depth of 60 cm and fills
    /// in a mesh of that size (estimate). Over 60 cm, about 5% remains at 25 mg/m³ of chlorophyll and 37% at 6
    /// mg/m³.
    #[must_use]
    pub fn unscattered(self, path: f32) -> f32 {
        (-self.scatter() * path.max(0.0)).exp()
    }

    /// Backscattering coefficient bb (1/m) at `nm`.
    fn back(self, nm: f32) -> f32 {
        let water = 0.5 * 0.00288 * (nm / 500.0).powf(-4.32);
        let chl = self.chl.max(1e-3);
        let log = chl.log10();
        let slope = if chl < 2.0 { 0.5 * (log - 0.3) } else { 0.0 };
        water + 0.416 * chl.powf(0.766) * (0.002 + 0.01 * (0.5 - 0.25 * log)) * (nm / 550.0).powf(slope)
    }
}

/// Sums a per-wavelength value `f` with the linear sRGB weights, clipping negative results to 0.
fn weigh(f: impl Fn((f32, f32, f32, f32, [f32; 3])) -> f32) -> [f32; 3] {
    let mut rgb = [0.0_f32; 3];
    for row in TABLE {
        let v = f(row);
        for (c, w) in rgb.iter_mut().zip(row.4) {
            *c += w * v;
        }
    }
    rgb.map(|c| c.max(0.0))
}

/// Water whose contents change with the season: summer (more phytoplankton) and midwinter (cold and clear).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pond {
    pub summer: Water,
    pub winter: Water,
}

impl Pond {
    /// Contents at winter clearness `clarity` (0 in summer, 1 in midwinter).
    #[must_use]
    pub fn at(self, clarity: f32) -> Water {
        self.summer.mix(self.winter, clarity)
    }
}
