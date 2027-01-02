//! Clear-sky color from scattering in the atmosphere.
//!
//! The sky color is the sum of the sunlight scattered by the air along the view direction. Air molecules scatter it
//! (Rayleigh scattering, stronger toward blue), and so do aerosols (Mie scattering, mostly forward and only weakly
//! dependent on color). Ozone absorbs orange, which keeps the zenith blue when the sun is low. Sunlight is
//! attenuated before it reaches the scattering point (the red of sunset), and air in the Earth's shadow does not
//! glow (the Earth's shadow and the Belt of Venus). Multiple scattering uses Hillaire's approximation, which
//! extends the light scattered once to all orders with a geometric series.
//!
//! Three tables keep the cost low: transmittance (height × direction), multiple scattering (height × sun
//! direction), and the sky seen by the viewer (azimuth × elevation, rebuilt for each solar elevation). All are
//! computed on the CPU. A renderer can upload the sky table as a texture.
//!
//! The amount of aerosol comes from the visibility (`aerial::visibility_km`, set by haze and humidity). In humid
//! air the particles swell and the sky turns whiter and paler. Aerial perspective (`aerial`) can use the same
//! visibility, so that hazy mountains go with a pale sky.
//!
//! The computation is spectral, and the result is converted to color with the CIE 1931 color matching functions.
//! Using only three wavelengths for red, green and blue would turn the daytime zenith purplish, because 440 nm lies
//! toward violet. White is the sun outside the atmosphere (an eye adapted to see the sun as white).
//!
//! Night sky: moonlight is scattered by the same air as sunlight. Its brightness follows the phase angle
//! (Krisciunas & Schaefer 1991), and its color includes the moon's stronger reflectance toward red. Two more
//! sources are added: airglow (oxygen and sodium emission at a height of 90 km, seen through a longer path at low
//! elevations by van Rhijn's formula), and starlight and zodiacal light, which come from outside the atmosphere.
//! The air attenuates both and refills part of the loss by scattering light from the rest of the night sky, which
//! makes the sky near the horizon brighter than the zenith. The moon and the sun have different azimuths, so the
//! sky table covers the full circle.
//!
//! Sources: Hillaire 2020 "A Scalable and Production Ready Sky and Atmosphere Rendering Technique" (tables and
//! multiple-scattering approximation), Bruneton & Neyret 2008 / Bruneton 2017 "Precomputed Atmospheric Scattering"
//! (coefficients and table coordinates), Cornette & Shanks 1992 (Mie phase function).

use super::Rgb;
use koukan_util::units::{Degrees, Km};

/// Forward-scattering asymmetry (the g of Henyey–Greenstein; about 0.6 for hazy air).
pub const FORWARD_G: f32 = 0.6;
/// Converts visibility (meteorological optical range, the distance at which contrast falls to 5%) to an extinction
/// coefficient: ln(1 / 0.05) ≈ 3.0. The 2% criterion of Koschmieder 1924 would give 3.912.
pub const KOSCHMIEDER: f32 = 3.0;
/// Scale height of haze (aerosols) in m: the height at which it thins to 1/e.
pub const HAZE_HEIGHT: f32 = 1200.0;

/// Radii of the ground and of the top of the atmosphere (km). The computation uses f32 in km, like the GPU
/// implementation of Bruneton 2017; the height resolution is about 0.5 m.
pub const GROUND_RADIUS: f32 = 6_360.0;
pub const TOP_RADIUS: f32 = 6_460.0;
/// Rayleigh scattering coefficient (1/km) is this times wavelength (µm) to the power −4 (13.56 × 10⁻³ at 550 nm;
/// Bruneton 2017). The second value is the scale height (km).
const RAYLEIGH_K: f32 = 1.240_62e-3;
const RAYLEIGH_HEIGHT: f32 = 8.0;
/// Wavelength dependence of aerosol extinction (Ångström exponent α in (λ / 550 nm)^−α; the same 1.3 as
/// `aerial::AEROSOL_TINT`).
const ANGSTROM: f32 = 1.3;
/// Molecules of ozone above one square metre (300 DU, a usual amount; the real one varies with place and season).
const OZONE_COLUMN: f32 = 300.0 * 2.687e20;
/// Number density at the peak of the ozone layer (1/m³; the column over an equivalent thickness of 15 km), and the
/// center and half width of the layer (km).
const OZONE_DENSITY: f32 = OZONE_COLUMN / 15_000.0;
const OZONE_CENTER: f32 = 25.0;
const OZONE_HALF: f32 = 15.0;
/// Stratospheric aerosol (the Junge layer of fine sulfuric acid droplets): centered at 20 km with a standard
/// deviation of 4 km, an optical depth of 0.01 at 550 nm in years without volcanic eruptions, and an Ångström
/// exponent of 1.5. It does not absorb. This layer produces the purple light after sunset, 20 to 30° above the
/// horizon, where reddened light scattered forward mixes with the blue of the sky (Lee & Hernández-Andrés 2003).
pub const STRATOSPHERE_AOD: f32 = 0.01;
const STRATOSPHERE_CENTER: f32 = 20.0;
const STRATOSPHERE_SPREAD: f32 = 4.0;
const STRATOSPHERE_ANGSTROM: f32 = 1.5;

/// Single-scattering albedo of aerosols: the share of intercepted light that is scattered. The rest is absorbed.
const AEROSOL_ALBEDO: f32 = 0.9;
/// Reflectance of the ground (grassland and farmland).
const GROUND_ALBEDO: f32 = 0.2;
/// Height of the viewer (km; 10 m).
pub const EYE_HEIGHT: f32 = 0.01;
/// Angular radius of the sun (degrees).
const SUN_RADIUS: f32 = 0.27;

/// Table sizes: transmittance (direction × height), multiple scattering (sun direction × height) and sky (azimuth ×
/// elevation). The sky table spans 0 to 360° of azimuth from the sun, and its first and last columns are the same
/// direction. `HALF_WIDTH` is the half circle (0 to 180°) computed for one light source, whose sky is symmetric.
const TRANS_MU: usize = 64;
const TRANS_R: usize = 64;
const MULTI_MU: usize = 48;
const MULTI_R: usize = 32;
pub const VIEW_WIDTH: usize = 128;
pub const VIEW_HEIGHT: usize = 32;
const HALF_WIDTH: usize = VIEW_WIDTH / 2;
/// Integration steps along a path (transmittance, multiple scattering, sky).
const TRANS_STEPS: usize = 40;
const MULTI_STEPS: usize = 20;
const VIEW_STEPS: usize = 32;
/// Directions that gather multiple scattering: heights from the zenith to the nadir, and directions around over half
/// a circle. The light is the same on both sides of the sun.
const MULTI_HEIGHTS: usize = 12;
const MULTI_AROUND: usize = 3;

/// Number of spectral bands, and the center of the first band and band width (nm). The bands cover 400 to 700 nm in
/// steps of 30 nm.
const BANDS: usize = 10;
const BAND_FIRST: f32 = 415.0;
const BAND_WIDTH: f32 = 30.0;

/// One value per band.
type C3 = [f32; BANDS];

/// Above this solar elevation (degrees) the moonlit sky is not computed, because it is faint next to the twilight
/// sky. The full moon is about 1/400,000 as bright as the sun (`MOON_MAGNITUDE`).
pub const MOON_SKY_BELOW: f32 = -4.0;
/// Below this lunar elevation (degrees) the moonlit sky is not computed.
const MOON_SKY_ABOVE: f32 = -3.0;
/// Magnitude difference between the sun (−26.74) and the full moon (−12.73). A phase angle α (degrees) dims the
/// moon by a further 0.026|α| + 4 × 10⁻⁹ α⁴ magnitudes (Krisciunas & Schaefer 1991). The moon reflects more toward
/// red: its color index B−V is 0.27 redder than the sun's, which is wavelength to the power 1.1.
const MOON_MAGNITUDE: f32 = 14.01;
const MOON_REDDEN: f32 = 1.1;

/// Illuminance (lx) of the sun outside the atmosphere, which is a light intensity of 1 here. Radiance times this
/// value is luminance (cd/m²).
pub const SUN_LUX: f32 = 128_000.0;
/// Zenith brightness of a moonless night, as radiance relative to a sunlight intensity of 1 (a dark-site sky of
/// 22.0 mag/arcsec² = 1.7 × 10⁻⁴ cd/m²). Then the share of it that is airglow (the rest is starlight and zodiacal
/// light), and the height of the airglow layer (km).
const NIGHT_ZENITH: f32 = 1.7e-4 / SUN_LUX;
const AIRGLOW_SHARE: f32 = 0.5;
const AIRGLOW_HEIGHT: f32 = 90.0;
/// Airglow per band (rayleighs per 30 nm band): a continuum of 5 R/nm, slightly stronger at longer wavelengths, the
/// green oxygen line at 557.7 nm (250 R), sodium at 589 nm (50 R) and the red oxygen line at 630 nm (100 R)
/// (Leinert et al. 1998).
const AIRGLOW_CONTINUUM: f32 = 150.0;
const AIRGLOW_LINES: [(f32, f32); 3] = [(557.7, 250.0), (589.0, 50.0), (630.0, 100.0)];

/// The moon as a light source for the sky: elevation, azimuth relative to the sun, and phase angle, all in degrees.
/// A phase angle of 0 is full moon and 180 is new moon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moon {
    pub elevation: Degrees,
    pub delta_az: Degrees,
    pub phase_angle: f32,
}

/// The moon if it counts as a light source for the sky. `None` if the sun is at or above `MOON_SKY_BELOW` or the
/// moon is at or below `MOON_SKY_ABOVE`.
#[must_use]
pub fn sky_moon(sun_elevation: Degrees, moon: Option<Moon>) -> Option<Moon> {
    moon.filter(|m| sun_elevation < Degrees(MOON_SKY_BELOW) && m.elevation > Degrees(MOON_SKY_ABOVE))
}

impl Moon {
    /// Intensity of the moonlight (the sun outside the atmosphere is 1).
    #[must_use]
    pub fn brightness(&self) -> f32 {
        let a = self.phase_angle.abs().min(180.0);
        10f32.powf(-0.4 * (MOON_MAGNITUDE + 0.026 * a + 4e-9 * a.powi(4)))
    }
}

fn add(a: C3, b: C3) -> C3 {
    std::array::from_fn(|k| a[k] + b[k])
}

fn mul(a: C3, b: C3) -> C3 {
    std::array::from_fn(|k| a[k] * b[k])
}

fn scale(a: C3, s: f32) -> C3 {
    a.map(|v| v * s)
}

/// Converts a table index or count to f32. Values above 65535 saturate.
const fn real(i: usize) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "at most 65535")]
    let x = if i < 65535 { i } else { 65535 } as f32;
    x
}

/// Largest index in `0..n` that is not above `x` (0 if `x` < 0).
const fn index_below(x: f32, n: usize) -> usize {
    let (mut lo, mut hi) = (0, n.saturating_sub(1));
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if real(mid) <= x {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo
}

/// Position of `i` when 0 to 1 is divided evenly over `0..n`, ends included: `i / (n − 1)`.
fn fraction(i: usize, n: usize) -> f32 {
    real(i) / real(n.saturating_sub(1).max(1))
}

const fn band(k: usize) -> f32 {
    BAND_FIRST + BAND_WIDTH * real(k)
}

/// Reads a table sampled every 10 nm from 360 to 830 nm at wavelength `nm`, with linear interpolation. Wavelengths
/// outside the table read the end values.
const fn table_at(table: &[f32], nm: f32) -> f32 {
    let x = ((nm - 360.0) / 10.0).clamp(0.0, real(table.len() - 1));
    let i = index_below(x, table.len());
    let j = if i + 1 < table.len() { i + 1 } else { i };
    let f = x - real(i);
    table[i] * (1.0 - f) + table[j] * f
}

/// Solar spectral irradiance outside the atmosphere (W/m²/nm, 360 to 830 nm every 10 nm; from the demo of Bruneton
/// 2017, after ASTM G-173).
const SOLAR: [f32; 48] = [
    1.11776, 1.14259, 1.01249, 1.14716, 1.72765, 1.73054, 1.6887, 1.61253, 1.91198, 2.03474, 2.02042, 2.02212, 1.93377,
    1.95809, 1.91686, 1.8298, 1.8685, 1.8931, 1.85149, 1.8504, 1.8341, 1.8345, 1.8147, 1.78158, 1.7533, 1.6965,
    1.68194, 1.64654, 1.6048, 1.52143, 1.55622, 1.5113, 1.474, 1.4482, 1.41018, 1.36775, 1.34188, 1.31429, 1.28303,
    1.26758, 1.2367, 1.2082, 1.18737, 1.14683, 1.12362, 1.1058, 1.07124, 1.04992,
];

/// Ozone absorption cross section (m², 360 to 830 nm every 10 nm; from the demo of Bruneton 2017, after
/// Serdyuchenko et al. 2014). The Chappuis band absorbs orange.
const OZONE_CROSS: [f32; 48] = [
    1.18e-27, 2.182e-28, 2.818e-28, 6.636e-28, 1.527e-27, 2.763e-27, 5.52e-27, 8.451e-27, 1.582e-26, 2.316e-26,
    3.669e-26, 4.924e-26, 7.752e-26, 9.016e-26, 1.48e-25, 1.602e-25, 2.139e-25, 2.755e-25, 3.091e-25, 3.5e-25,
    4.266e-25, 4.672e-25, 4.398e-25, 4.701e-25, 5.019e-25, 4.305e-25, 3.74e-25, 3.215e-25, 2.662e-25, 2.238e-25,
    1.852e-25, 1.473e-25, 1.209e-25, 9.423e-26, 7.455e-26, 6.566e-26, 5.105e-26, 4.15e-26, 4.228e-26, 3.237e-26,
    2.451e-26, 2.801e-26, 2.534e-26, 1.624e-26, 1.465e-26, 2.078e-26, 1.383e-26, 7.105e-27,
];

/// CIE 1931 2° color matching functions x̄, ȳ and z̄ (360 to 830 nm every 10 nm). Values at 360 and 370 nm and from
/// 790 nm up are set to 0.
const CIE_X: [f32; 48] = [
    0.0, 0.0, 0.001_368, 0.004_243, 0.01431, 0.04351, 0.13438, 0.2839, 0.34828, 0.3362, 0.2908, 0.19536, 0.09564,
    0.03201, 0.0049, 0.0093, 0.06327, 0.1655, 0.2904, 0.43345, 0.5945, 0.7621, 0.9163, 1.0263, 1.0622, 1.0026, 0.85445,
    0.6424, 0.4479, 0.2835, 0.1649, 0.0874, 0.04677, 0.0227, 0.011_359, 0.00579, 0.002_899, 0.00144, 0.00069,
    0.000_332, 0.000_166, 0.000_083, 0.000_042, 0.0, 0.0, 0.0, 0.0, 0.0,
];
const CIE_Y: [f32; 48] = [
    0.0, 0.0, 0.000_039, 0.00012, 0.000_396, 0.00121, 0.004, 0.0116, 0.023, 0.038, 0.06, 0.09098, 0.13902, 0.20802,
    0.323, 0.503, 0.71, 0.862, 0.954, 0.99495, 0.995, 0.952, 0.87, 0.757, 0.631, 0.503, 0.381, 0.265, 0.175, 0.107,
    0.061, 0.032, 0.017, 0.00821, 0.004_102, 0.002_091, 0.001_047, 0.00052, 0.000_249, 0.00012, 0.00006, 0.00003,
    0.000_015, 0.0, 0.0, 0.0, 0.0, 0.0,
];
const CIE_Z: [f32; 48] = [
    0.0, 0.0, 0.00645, 0.02005, 0.06785, 0.2074, 0.6456, 1.3856, 1.74706, 1.77211, 1.6692, 1.28764, 0.81295, 0.46518,
    0.272, 0.1582, 0.07825, 0.04216, 0.0203, 0.00875, 0.0039, 0.0021, 0.00165, 0.0011, 0.0008, 0.00034, 0.00019,
    0.00005, 0.00002, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
];

/// Converts light at `N` wavelengths to color. What depends only on the wavelengths is computed at compile time.
pub(super) struct SpectrumColor<const N: usize> {
    /// Solar irradiance, x̄, ȳ and z̄ at each wavelength. They are not multiplied beforehand, because that
    /// would round differently.
    weights: [[f32; 4]; N],
    /// Color of the sun outside the atmosphere, before the division by itself.
    white: [f32; 3],
}

impl<const N: usize> SpectrumColor<N> {
    /// For the wavelengths `first + step × k` (nm).
    pub(super) const fn new(first: f32, step: f32) -> Self {
        let mut weights = [[0.0; 4]; N];
        let mut k = 0;
        while k < N {
            let nm = first + step * real(k);
            weights[k] = [
                table_at(&SOLAR, nm),
                table_at(&CIE_X, nm),
                table_at(&CIE_Y, nm),
                table_at(&CIE_Z, nm),
            ];
            k += 1;
        }
        let white = Self::sum(&weights, &[1.0; N]);
        Self { weights, white }
    }

    /// Linear sRGB of `light` (one value per wavelength, relative to a sunlight intensity of 1). The values are
    /// weighted by the solar spectrum and the color matching functions to get XYZ, converted to sRGB, and divided by
    /// the color of the sun outside the atmosphere, so that the sun is white. Negative components are clipped to 0.
    pub(super) fn linear_rgb(&self, light: &[f32; N]) -> [f32; 3] {
        let color = Self::sum(&self.weights, light);
        [0, 1, 2].map(|c| (color[c] / self.white[c]).max(0.0))
    }

    /// Linear sRGB before the division by white.
    const fn sum(weights: &[[f32; 4]; N], light: &[f32; N]) -> [f32; 3] {
        let mut xyz = [0.0; 3];
        let mut k = 0;
        while k < N {
            let [solar, x, y, z] = weights[k];
            let weight = solar * light[k];
            xyz = [xyz[0] + weight * x, xyz[1] + weight * y, xyz[2] + weight * z];
            k += 1;
        }
        [
            3.2406 * xyz[0] - 1.5372 * xyz[1] - 0.4986 * xyz[2],
            -0.9689 * xyz[0] + 1.8758 * xyz[1] + 0.0415 * xyz[2],
            0.0557 * xyz[0] - 0.2040 * xyz[1] + 1.0570 * xyz[2],
        ]
    }
}

/// Converts per-band values (relative to a sunlight intensity of 1) to linear sRGB.
fn to_rgb(spec: &C3) -> [f32; 3] {
    static COLOR: SpectrumColor<BANDS> = SpectrumColor::new(BAND_FIRST, BAND_WIDTH);
    COLOR.linear_rgb(spec)
}

/// Rayleigh scattering coefficient (1/km, per band): [`rayleigh_nm`] with λ⁴ rounded once (computed in `f64`), so it
/// differs from [`rayleigh_band`] by at most 1 ULP. Pictures of the sky depend on these bits.
fn rayleigh_scatter() -> C3 {
    std::array::from_fn(|k| {
        let l = f64::from(band(k) / 1000.0);
        #[expect(clippy::cast_possible_truncation, reason = "the one rounding of λ⁴")]
        let l4 = (l * l * l * l) as f32;
        RAYLEIGH_K / l4
    })
}

/// Scattering coefficient of air molecules at the wavelength `wavelength_nm` (nm): `K / λ⁴` (1/km, λ in µm). λ⁴ is
/// computed as two squarings, so the last bit does not depend on the optimization level (that of `powi(4)` did).
#[must_use]
pub fn rayleigh_nm(wavelength_nm: f32) -> f32 {
    let l = wavelength_nm / 1000.0;
    let l2 = l * l;
    RAYLEIGH_K / (l2 * l2)
}

/// [`rayleigh_nm`] of the band `k` (0 to 9, at the wavelengths 415 + 30 k nm).
#[must_use]
pub fn rayleigh_band(k: u32) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "the band numbers are small")]
    let k = k as f32;
    rayleigh_nm(BAND_FIRST + BAND_WIDTH * k)
}

/// [`rayleigh_nm`] and [`rayleigh_band`] in WGSL, as one module without imports.
pub const RAYLEIGH_WGSL: &str = include_str!("../../shaders/plain/rayleigh.wgsl");

/// Optical depth of the whole ozone layer for light from straight above at the wavelength `nm`.
pub(super) const fn ozone_depth(nm: f32) -> f32 {
    table_at(&OZONE_CROSS, nm) * OZONE_COLUMN
}

/// Absorption coefficient at the peak of the ozone layer (1/km, per band).
fn ozone_absorb() -> C3 {
    std::array::from_fn(|k| table_at(&OZONE_CROSS, band(k)) * OZONE_DENSITY * 1000.0)
}

/// Scattering and extinction coefficients of the air at one height (1/km).
struct Medium {
    rayleigh: C3,
    aerosol: C3,
    extinct: C3,
}

/// The air (its amount of aerosol) and the two tables computed from it. It only needs to be rebuilt when the
/// visibility or the stratospheric aerosol changes.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Atmosphere {
    /// Extinction coefficient of aerosols at the ground (1/km, per band), then the coefficients of air molecules
    /// and ozone (per band).
    aerosol: C3,
    rayleigh: C3,
    ozone: C3,
    /// Peak extinction coefficient of the stratospheric aerosol (1/km, per band).
    stratosphere: C3,
    /// Visibility (km), after clamping to the supported range. Compare against it to decide whether to rebuild.
    pub visibility_km: Km,
    transmittance: Vec<C3>,
    multiple: Vec<C3>,
}

/// The clear sky seen by the viewer, for one position of the sun and moon. Azimuth is measured from the sun (0 to
/// 360°), and elevation goes from the horizon (0°) to the zenith (90°). Values are linear RGB relative to the
/// luminance of a reference point of the sky, at elevation `REFERENCE_ELEVATION` opposite the sun. `reference` is
/// that luminance itself, as radiance for a sunlight intensity of 1. The zenith is not used as the reference
/// because a high sun close to it makes it bright, and the rest of the sky would then read as dark.
#[derive(Clone, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct SkyView {
    pub sun_elevation: Degrees,
    /// The moon that lit the sky. `None` when it does not count (see [`sky_moon`]).
    pub moon: Option<Moon>,
    pub reference: f32,
    /// `VIEW_WIDTH × VIEW_HEIGHT` values. Rows are elevations, starting at the horizon.
    pub texels: Vec<[f32; 3]>,
}

impl Atmosphere {
    /// Air with visibility `visibility_km` (km). The aerosol part is the extinction given by the visibility minus
    /// the Rayleigh part, with the same wavelength dependence as in `aerial`.
    #[must_use]
    pub fn new(visibility_km: Km) -> Self {
        Self::with(visibility_km, STRATOSPHERE_AOD)
    }

    /// Air with visibility `visibility_km` (km, clamped to 0.5 to 400) and stratospheric aerosol optical depth
    /// `stratosphere_aod` (at 550 nm).
    #[must_use]
    pub fn with(visibility_km: Km, stratosphere_aod: f32) -> Self {
        let km = visibility_km.clamp(Km(0.5), Km(400.0));
        let total = KOSCHMIEDER / km.0;
        let green = (total - rayleigh_nm(550.0)).max(0.0);
        let mut air = Self {
            aerosol: std::array::from_fn(|k| green * (band(k) / 550.0).powf(-ANGSTROM)),
            rayleigh: rayleigh_scatter(),
            ozone: ozone_absorb(),
            stratosphere: {
                let peak = stratosphere_aod.max(0.0) / (STRATOSPHERE_SPREAD * (std::f32::consts::TAU).sqrt());
                std::array::from_fn(|k| peak * (band(k) / 550.0).powf(-STRATOSPHERE_ANGSTROM))
            },
            visibility_km: km,
            transmittance: vec![],
            multiple: vec![],
        };
        air.transmittance = air.transmittance_table();
        air.multiple = air.multiple_table();
        air
    }

    fn medium(&self, height: f32) -> Medium {
        let h = height.max(0.0);
        let thin_air = (-h / RAYLEIGH_HEIGHT).exp();
        let thin_haze = (-h / (HAZE_HEIGHT / 1000.0)).exp();
        let ozone = (1.0 - (h - OZONE_CENTER).abs() / OZONE_HALF).max(0.0);
        let rayleigh = scale(self.rayleigh, thin_air);
        let haze = scale(self.aerosol, thin_haze);
        let z = (h - STRATOSPHERE_CENTER) / STRATOSPHERE_SPREAD;
        let high = scale(self.stratosphere, (-0.5 * z * z).exp());
        Medium {
            rayleigh,
            aerosol: add(scale(haze, AEROSOL_ALBEDO), high),
            extinct: add(add(add(rayleigh, haze), high), scale(self.ozone, ozone)),
        }
    }

    /// Table of the share of light that passes from radius `r` in direction `mu` (cosine from the vertical) to the
    /// top of the atmosphere. Directions that hit the ground are not represented; [`Self::sun_at`] sets their
    /// sunlight to 0.
    fn transmittance_table(&self) -> Vec<C3> {
        let mut out = Vec::with_capacity(TRANS_MU * TRANS_R);
        for j in 0..TRANS_R {
            for i in 0..TRANS_MU {
                let (r, mu) = trans_coords(fraction(i, TRANS_MU), fraction(j, TRANS_R));
                let d = to_top(r, mu);
                let mut depth = [0.0; BANDS];
                for k in 0..TRANS_STEPS {
                    // Most of these rays go up from dense air into thin air, so the steps are short at the start.
                    let (t, dt) = fine_step(k, TRANS_STEPS, d, false);
                    let h = height_along(r, mu, t);
                    depth = add(depth, scale(self.medium(h).extinct, dt));
                }
                out.push(depth.map(|v| (-v).exp()));
            }
        }
        out
    }

    /// Share of light that passes from radius `r` in direction `mu` to the top of the atmosphere.
    fn transmittance(&self, r: f32, mu: f32) -> C3 {
        let (u, v) = trans_uv(r, mu);
        bilinear(&self.transmittance, TRANS_MU, TRANS_R, u, v)
    }

    /// Sunlight that reaches radius `r` with sun direction `mu_s`. It is 0 in the Earth's shadow and changes
    /// smoothly while the solar disk crosses the horizon.
    fn sun_at(&self, r: f32, mu_s: f32) -> C3 {
        let sin_h = GROUND_RADIUS / r;
        let cos_h = -(1.0 - sin_h * sin_h).max(0.0).sqrt();
        // Angle above the horizon (degrees).
        let over = ((mu_s - cos_h) / sin_h.max(1e-6)).to_degrees();
        let lit = crate::sky::math::smoothstep(-SUN_RADIUS, SUN_RADIUS, over);
        scale(self.transmittance(r, mu_s), lit)
    }

    /// Multiple-scattering table (Hillaire 2020, section 5.5). For each height and sun direction it gathers, over
    /// all directions, the second-order light L₂ and the scattered share f, and stores the logarithm of
    /// L₂ / (1 − f), the sum of the geometric series. After sunset the light falls by powers of ten from one cell to
    /// the next, and the logarithm of it is close to a straight line.
    fn multiple_table(&self) -> Vec<C3> {
        let mut out = Vec::with_capacity(MULTI_MU * MULTI_R);
        for j in 0..MULTI_R {
            let r = GROUND_RADIUS + (TOP_RADIUS - GROUND_RADIUS) * fraction(j, MULTI_R).powi(2).max(1e-4);
            let rays: [Ray; MULTI_HEIGHTS] = std::array::from_fn(|a| {
                let edge = |a: usize| signed_square(1.0 - 2.0 * real(a) / real(MULTI_HEIGHTS));
                let (above, below) = (edge(a), edge(a + 1));
                self.ray(r, f32::midpoint(above, below), (above - below) / 2.0)
            });
            for i in 0..MULTI_MU {
                let mu_s = signed_square(-1.0 + 2.0 * fraction(i, MULTI_MU));
                out.push(self.multiple_at(r, mu_s, &rays).map(|light| light.max(1e-30).ln()));
            }
        }
        out
    }

    fn multiple_at(&self, r: f32, mu_s: f32, rays: &[Ray]) -> C3 {
        let mut light = [0.0; BANDS];
        let mut share = [0.0; BANDS];
        for ray in rays {
            let sin_t = (1.0 - ray.mu * ray.mu).sqrt();
            let mut around = [0.0; BANDS];
            for b in 0..MULTI_AROUND {
                let phi = std::f32::consts::PI * (real(b) + 0.5) / real(MULTI_AROUND);
                // The sun direction is (sin θs, 0, cos θs), and the view direction is (sin θ cos φ, sin θ sin φ,
                // cos θ).
                let nu = sin_t * phi.cos() * (1.0 - mu_s * mu_s).sqrt() + ray.mu * mu_s;
                around = add(around, self.light_along(r, ray, mu_s, nu));
            }
            light = add(light, scale(around, ray.part / real(MULTI_AROUND)));
            share = add(share, scale(ray.share, ray.part));
        }
        std::array::from_fn(|k| light[k] / (1.0 - share[k]).max(1e-3))
    }

    /// The air along a ray from the radius `r`. It is the same for every direction of the sun, so the
    /// multiple-scattering table calculates it once for all of them. `part` is the part of all directions that the
    /// ray stands for.
    fn ray(&self, r: f32, mu: f32, part: f32) -> Ray {
        let ground = hits_ground(r, mu);
        let length = if ground { to_ground(r, mu) } else { to_top(r, mu) };
        let mut through = [1.0; BANDS];
        let mut share = [0.0; BANDS];
        let steps = std::array::from_fn(|k| {
            let (t, dt) = fine_step(k, MULTI_STEPS, length, ground);
            let air = self.medium(along(r, mu, 0.0, 0.0, t).0 - GROUND_RADIUS);
            let scatter = add(air.rayleigh, air.aerosol);
            let step = air.extinct.map(|e| (-e * dt).exp());
            // Weight from integrating within one step: (1 − e^(−σt Δ)) / σt.
            let weight: C3 = std::array::from_fn(|c| (1.0 - step[c]) / air.extinct[c].max(1e-12));
            let seen = mul(through, weight);
            share = add(share, mul(seen, scatter));
            through = mul(through, step);
            RayStep { t, seen, scatter }
        });
        Ray {
            mu,
            part,
            length,
            ground,
            steps,
            through,
            share,
        }
    }

    /// Light scattered once along `ray` with an isotropic phase function (1 / 4π). `r` is the radius where it starts.
    fn light_along(&self, r: f32, ray: &Ray, mu_s: f32, nu: f32) -> C3 {
        let mut light = [0.0; BANDS];
        let iso = 1.0 / (4.0 * std::f32::consts::PI);
        for step in &ray.steps {
            let (ri, mu_si) = along(r, ray.mu, mu_s, nu, step.t);
            light = add(light, mul(step.seen, scale(mul(step.scatter, self.sun_at(ri, mu_si)), iso)));
        }
        if ray.ground {
            let (rg, mu_sg) = along(r, ray.mu, mu_s, nu, ray.length);
            let lit = self.sun_at(rg, mu_sg);
            let cos = mu_sg.max(0.0);
            light = add(
                light,
                mul(ray.through, scale(lit, cos * GROUND_ALBEDO / std::f32::consts::PI)),
            );
        }
        light
    }

    fn multiple(&self, r: f32, mu_s: f32) -> C3 {
        let u = f32::midpoint(mu_s.signum() * mu_s.abs().sqrt(), 1.0);
        let v = ((r - GROUND_RADIUS) / (TOP_RADIUS - GROUND_RADIUS)).max(0.0).sqrt();
        bilinear(&self.multiple, MULTI_MU, MULTI_R, u, v).map(f32::exp)
    }

    /// Sky radiance (1/sr, for a sunlight intensity of 1) seen from `EYE_HEIGHT` above the ground at `elevation`
    /// (degrees, clamped to 0 to 90) and azimuth `delta_az` from the sun (degrees), with the sun at `sun_elevation`
    /// (degrees).
    #[must_use]
    pub fn radiance(&self, elevation: Degrees, delta_az: Degrees, sun_elevation: Degrees) -> Rgb {
        Rgb::from_array(to_rgb(&self.spectral(elevation, delta_az, sun_elevation)))
    }

    /// [`Self::radiance`] per band.
    fn spectral(&self, elevation: Degrees, delta_az: Degrees, light_elevation: Degrees) -> C3 {
        self.spectral_through(&self.view_ray(elevation), elevation, delta_az, light_elevation)
    }

    /// [`Self::spectral`], with the air along the view from [`Self::view_ray`] for the same `elevation`.
    fn spectral_through(
        &self,
        ray: &[ViewStep],
        elevation: Degrees,
        delta_az: Degrees,
        light_elevation: Degrees,
    ) -> C3 {
        let r = GROUND_RADIUS + EYE_HEIGHT;
        let el = elevation.clamp(Degrees(0.0), Degrees(90.0)).to_radians();
        let es = light_elevation.to_radians();
        let da = delta_az.to_radians();
        let mu = el.sin();
        let mu_s = es.sin();
        let nu = el.cos() * es.cos() * da.cos() + mu * mu_s;
        self.march_view(ray, r, mu_s, nu)
    }

    /// Radiance of the sky lit by the moon `moon` (for a sunlight intensity of 1). The elevation and the azimuth
    /// from the sun are in degrees.
    #[must_use]
    pub fn moon_radiance(&self, elevation: Degrees, delta_az: Degrees, moon: &Moon) -> Rgb {
        let spec = self.spectral(elevation, delta_az - moon.delta_az, moon.elevation);
        Rgb::from_array(to_rgb(&mul(spec, moon_tint(moon))))
    }

    /// Radiance of airglow, starlight and zodiacal light (for a sunlight intensity of 1; elevation in degrees). The
    /// air attenuates it and refills part of the loss by scattering light from the rest of the night sky
    /// (attenuated share × scattered share × mean surrounding light). The result is scaled so that the zenith
    /// matches `NIGHT_ZENITH`, which is a value measured from the ground.
    #[must_use]
    pub fn night_glow(&self, elevation: Degrees) -> Rgb {
        let glow = airglow_spectrum();
        let seen = |el: Degrees, k: usize| {
            let through = self.transmittance(GROUND_RADIUS + EYE_HEIGHT, el.sin())[k];
            let (layer, space) = (AIRGLOW_SHARE * glow[k], 1.0 - AIRGLOW_SHARE);
            let filled = (AIRGLOW_MEAN * layer + space) * (1.0 - through) * AEROSOL_ALBEDO;
            (van_rhijn(el) * layer + space) * through + filled
        };
        let el = elevation.clamp(Degrees(0.0), Degrees(90.0));
        let spec: C3 = std::array::from_fn(|k| {
            NIGHT_ZENITH * (AIRGLOW_SHARE * glow[k] + 1.0 - AIRGLOW_SHARE) * seen(el, k)
                / seen(Degrees(90.0), k).max(1e-9)
        });
        Rgb::from_array(to_rgb(&spec))
    }

    /// Radiance over half the sky (0 to 180° from the light) for a light at `light_elevation` (degrees) with
    /// per-band color `tint`.
    fn half_view(&self, light_elevation: Degrees, tint: &C3) -> Vec<[f32; 3]> {
        (0..VIEW_HEIGHT)
            .flat_map(|j| {
                let el = view_elevation(fraction(j, VIEW_HEIGHT));
                let ray = self.view_ray(el);
                (0..HALF_WIDTH).map(move |i| {
                    let da = Degrees(180.0) * fraction(i, HALF_WIDTH);
                    to_rgb(&mul(self.spectral_through(&ray, el, da, light_elevation), *tint))
                })
            })
            .collect()
    }

    /// The air along the view from `EYE_HEIGHT` above the ground at `elevation`. It is the same for every azimuth and
    /// every direction of the light, so the table of the sky calculates it once for each row and light.
    fn view_ray(&self, elevation: Degrees) -> [ViewStep; VIEW_STEPS] {
        let r = GROUND_RADIUS + EYE_HEIGHT;
        let mu = elevation.clamp(Degrees(0.0), Degrees(90.0)).to_radians().sin();
        let length = to_top(r, mu);
        let mut through = [1.0; BANDS];
        let mut prev = 0.0;
        std::array::from_fn(|k| {
            // Use shorter steps near the viewer, where the air is dense.
            let next = length * fraction(k + 1, VIEW_STEPS + 1).powi(2);
            let dt = next - prev;
            let t = f32::midpoint(prev, next);
            prev = next;
            let ri = along(r, mu, 0.0, 0.0, t).0;
            let air = self.medium(ri - GROUND_RADIUS);
            let step = air.extinct.map(|e| (-e * dt).exp());
            let weight: C3 = std::array::from_fn(|c| (1.0 - step[c]) / air.extinct[c].max(1e-12));
            let seen = mul(through, weight);
            through = mul(through, step);
            ViewStep { t, ri, seen, air }
        })
    }

    /// Light of the sky along `ray`, which starts at the radius `r`.
    fn march_view(&self, ray: &[ViewStep], r: f32, mu_s: f32, nu: f32) -> C3 {
        let phase_r = 3.0 / (16.0 * std::f32::consts::PI) * (1.0 + nu * nu);
        let phase_m = mie_phase(nu);
        let mut light = [0.0; BANDS];
        for ViewStep { t, ri, seen, air } in ray {
            let mu_si = ((r * mu_s + t * nu) / ri).clamp(-1.0, 1.0);
            let sun = self.sun_at(*ri, mu_si);
            let single = mul(add(scale(air.rayleigh, phase_r), scale(air.aerosol, phase_m)), sun);
            let many = mul(add(air.rayleigh, air.aerosol), self.multiple(*ri, mu_si));
            light = add(light, mul(*seen, add(single, many)));
        }
        light
    }

    /// Table of the sky seen by the viewer, for solar elevation `sun_elevation` (degrees) and moon `moon`.
    #[must_use]
    pub fn sky_view(&self, sun_elevation: Degrees, moon: Option<Moon>) -> SkyView {
        let moon = sky_moon(sun_elevation, moon);
        let sun = self.half_view(sun_elevation, &[1.0; BANDS]);
        let lunar = moon.map(|m| (m, self.half_view(m.elevation, &moon_tint(&m))));
        let glow: Vec<[f32; 3]> = (0..VIEW_HEIGHT)
            .map(|j| self.night_glow(view_elevation(fraction(j, VIEW_HEIGHT))).to_array())
            .collect();
        let at = |j: usize, da: Degrees| {
            let mut c = half_at(&sun, j, da);
            if let Some((m, table)) = &lunar {
                c = add3(c, half_at(table, j, da - m.delta_az));
            }
            add3(c, glow.get(j).copied().unwrap_or([0.0; 3]))
        };
        let mut reference = add3(
            self.radiance(Degrees(REFERENCE_ELEVATION), Degrees(180.0), sun_elevation)
                .to_array(),
            self.night_glow(Degrees(REFERENCE_ELEVATION)).to_array(),
        );
        if let Some(m) = &moon {
            reference = add3(
                reference,
                self.moon_radiance(Degrees(REFERENCE_ELEVATION), Degrees(180.0), m)
                    .to_array(),
            );
        }
        let reference = luma(reference).max(1e-15);
        let texels = (0..VIEW_HEIGHT)
            .flat_map(|j| (0..VIEW_WIDTH).map(move |i| (j, Degrees(360.0) * fraction(i, VIEW_WIDTH))))
            .map(|(j, da)| at(j, da).map(|v| v / reference))
            .collect();
        SkyView {
            sun_elevation,
            moon,
            reference,
            texels,
        }
    }
}

impl SkyView {
    /// Sky color at `elevation` (degrees) and azimuth `delta_az` from the sun (degrees), relative to the reference
    /// luminance at `REFERENCE_ELEVATION`. Uses bilinear interpolation, like a linearly filtered texture.
    ///
    /// This is a ratio, not a brightness: 1 is the luminance of the reference point, by day and by night. Multiply by
    /// `reference` for the radiance, in the units of [`Atmosphere::radiance`], for example to compare two times of the day:
    ///
    /// ```
    /// use koukan_nature::sky::{aerial::visibility_km, atmosphere::{Atmosphere, SkyView}};
    /// use koukan_util::units::{Degrees, Share};
    ///
    /// let air = Atmosphere::new(visibility_km(Share::new(0.2), None));
    /// let (up, aside) = (Degrees(30.0), Degrees(90.0));
    /// let [day, dusk] = [40.0, -4.0].map(|sun| air.sky_view(Degrees(sun), None));
    /// let green = |view: &SkyView| view.at(up, aside).g * view.reference;
    /// // The sky at dusk is far darker, but the ratios alone do not show it
    /// assert!(green(&dusk) < 0.05 * green(&day));
    /// assert!(dusk.at(up, aside).g > 0.5 * day.at(up, aside).g);
    /// // The table follows the direct calculation, here to about 0.1%
    /// let direct = air.radiance(up, aside, Degrees(40.0)).g + air.night_glow(up).g;
    /// assert!((green(&day) / direct - 1.0).abs() < 0.02);
    /// ```
    #[must_use]
    pub fn at(&self, elevation: Degrees, delta_az: Degrees) -> Rgb {
        let (u, v) = view_uv(elevation, delta_az);
        Rgb::from_array(bilinear(&self.texels, VIEW_WIDTH, VIEW_HEIGHT, u, v))
    }

    /// Upper edge (degrees) and distinctness (0 to 1) of the glow along the horizon, averaged over 7 azimuths
    /// within ±`half_width` (degrees) of `delta_az` (degrees from the sun). Averaging keeps the result from
    /// depending on a single direction, such as one in the Earth's shadow opposite the sun.
    ///
    /// It samples 48 elevations from 0.5° to `top` (degrees). The edge is where the brightness crosses the midpoint
    /// between the peak of the glow and the top sample, or `top` if it never does. Distinctness is 0 when the peak
    /// is up to 5% brighter than the top and 1 from 30%. On a humid night it can be 0, because the low air absorbs
    /// the brightening of airglow toward the horizon. Clouds and stars are not included.
    #[must_use]
    pub fn glow(&self, delta_az: Degrees, half_width: Degrees, top: Degrees) -> (Degrees, f32) {
        const STEPS: usize = 48;
        let low = Degrees(0.5);
        let top = top.clamp(low + Degrees(1.0), Degrees(90.0));
        let el = |k: usize| low + (top - low) * fraction(k, STEPS);
        let across = |e: Degrees| {
            (0..7)
                .map(|i| self.at(e, delta_az + half_width * (fraction(i, 7) * 2.0 - 1.0)).luma())
                .sum::<f32>()
        };
        let l: Vec<f32> = (0..STEPS).map(|k| across(el(k))).collect();
        // The peak of the glow is the brightest sample in the lowest third. In hazy air it lies a few degrees up,
        // because the air dims the light right above the horizon.
        let peak = (0..STEPS / 3).max_by(|&a, &b| l[a].total_cmp(&l[b])).unwrap_or(0);
        let (horizon, high) = (l[peak], l[STEPS - 1]);
        let mid = f32::midpoint(horizon, high);
        let end = (peak + 1..STEPS)
            .find(|&k| (l[k - 1] - mid) * (l[k] - mid) <= 0.0 && (l[k - 1] - l[k]).abs() > 1e-12)
            .map_or(top, |k| {
                let t = (l[k - 1] - mid) / (l[k - 1] - l[k]);
                el(k - 1) + (el(k) - el(k - 1)) * t
            });
        let rise = (horizon - high) / high.max(1e-12);
        (end, crate::sky::math::smoothstep(0.05, 0.3, rise))
    }
}

/// Elevation (degrees) of the sky point used as the brightness reference, opposite the sun.
pub const REFERENCE_ELEVATION: f32 = 45.0;

/// Elevation (degrees) of a row of the sky table: 90° times the square of the row position `v` (0 to 1), which
/// gives finer rows near the horizon.
#[must_use]
pub fn view_elevation(v: f32) -> Degrees {
    Degrees(90.0 * v * v)
}

/// Texture coordinates in the sky table (0 to 1, where 0 and 1 are the centers of the edge texels). Shaders that
/// read the table must use the same mapping.
#[must_use]
pub fn view_uv(elevation: Degrees, delta_az: Degrees) -> (f32, f32) {
    let da = delta_az.0.rem_euclid(360.0);
    (
        (da / 360.0).clamp(0.0, 1.0),
        (elevation.clamp(Degrees(0.0), Degrees(90.0)) / 90.0).0.sqrt(),
    )
}

/// Reads row `row` of the half-circle table `table` at azimuth `delta_az` from the light (degrees; symmetric), with
/// linear interpolation.
fn half_at(table: &[[f32; 3]], row: usize, delta_az: Degrees) -> [f32; 3] {
    let turned = delta_az.0.rem_euclid(360.0);
    let mirrored = if turned > 180.0 { 360.0 - turned } else { turned };
    let column = mirrored / 180.0 * real(HALF_WIDTH - 1);
    let left = index_below(column, HALF_WIDTH);
    let part = column - real(left);
    let get = |col: usize| {
        table
            .get(row * HALF_WIDTH + col.min(HALF_WIDTH - 1))
            .copied()
            .unwrap_or([0.0; 3])
    };
    let (from, to) = (get(left), get(left + 1));
    std::array::from_fn(|c| from[c] * (1.0 - part) + to[c] * part)
}

fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|c| a[c] + b[c])
}

/// Per-band intensity of moonlight (the sun outside the atmosphere is 1): brightness times the reddening of the
/// lunar surface.
fn moon_tint(moon: &Moon) -> C3 {
    let bright = moon.brightness();
    std::array::from_fn(|k| bright * (band(k) / 550.0).powf(MOON_REDDEN))
}

/// Path length through the airglow layer at `elevation` (degrees), relative to the zenith (van Rhijn 1921).
fn van_rhijn(elevation: Degrees) -> f32 {
    let ratio = GROUND_RADIUS / (GROUND_RADIUS + AIRGLOW_HEIGHT);
    let cos = elevation.cos();
    1.0 / (1.0 - ratio * ratio * cos * cos).max(1e-6).sqrt()
}

/// Mean brightness of the surrounding airglow, with the zenith as 1. Averaging van Rhijn's formula over the solid
/// angle of the hemisphere gives 2.5; attenuation near the horizon lowers it to about 2.
const AIRGLOW_MEAN: f32 = 2.0;

/// Airglow per band, divided by the solar spectrum and scaled to a luminance of 1 at the zenith.
fn airglow_spectrum() -> C3 {
    let raw: C3 = std::array::from_fn(|k| {
        let nm = band(k);
        let lines: f32 = AIRGLOW_LINES
            .iter()
            .filter(|(at, _)| (at - nm).abs() <= BAND_WIDTH / 2.0)
            .map(|(_, r)| r)
            .sum();
        (AIRGLOW_CONTINUUM * nm / 550.0 + lines) / table_at(&SOLAR, nm)
    });
    let bright = luma(to_rgb(&raw)).max(1e-12);
    raw.map(|v| v / bright)
}

/// Luminance of a color (`Rgb::luma`).
#[must_use]
pub fn luma(c: impl Into<Rgb>) -> f32 {
    c.into().luma()
}

/// Aerosol phase function (Cornette–Shanks, with asymmetry g = `FORWARD_G`). It integrates to 1 over all
/// directions.
fn mie_phase(nu: f32) -> f32 {
    let g = FORWARD_G;
    let k = 3.0 / (8.0 * std::f32::consts::PI) * (1.0 - g * g) / (2.0 + g * g);
    k * (1.0 + nu * nu) / (1.0 + g * g - 2.0 * g * nu).max(1e-4).powf(1.5)
}

/// Height above the ground (km) after a path `t` from radius `r` in direction `mu`.
fn height_along(r: f32, mu: f32, t: f32) -> f32 {
    (t * t + 2.0 * r * mu * t + r * r).sqrt() - GROUND_RADIUS
}

/// A ray of the multiple-scattering table, without what depends on the sun.
struct Ray {
    /// Cosine of the angle from the zenith.
    mu: f32,
    /// The part of all directions that the ray stands for.
    part: f32,
    length: f32,
    ground: bool,
    steps: [RayStep; MULTI_STEPS],
    /// The share of light that passes the whole ray.
    through: C3,
    /// The share that is scattered along it.
    share: C3,
}

struct RayStep {
    /// Path to the middle of the step.
    t: f32,
    /// The path that counts: the integral of the transmittance within the step.
    seen: C3,
    scatter: C3,
}

/// The middle and the length of step `k` of `steps` along a path of `length`. The steps get shorter towards the start,
/// or towards the end if `end`.
fn fine_step(k: usize, steps: usize, length: f32, end: bool) -> (f32, f32) {
    let edge = |k: usize| {
        let x = real(k) / real(steps);
        length * if end { 1.0 - (1.0 - x) * (1.0 - x) } else { x * x }
    };
    let (from, to) = (edge(k), edge(k + 1));
    (f32::midpoint(from, to), to - from)
}

/// `x` squared, with the sign of `x`. Even steps in `x` lie closer together around 0, the horizon.
fn signed_square(x: f32) -> f32 {
    x * x.abs()
}

/// A step of a view of the sky, without what depends on the light.
struct ViewStep {
    /// Path to the middle of the step.
    t: f32,
    /// Radius there.
    ri: f32,
    /// The path that counts: the integral of the transmittance within the step.
    seen: C3,
    air: Medium,
}

/// Radius after a path `t`, and the sun direction there (formulas of Bruneton 2017).
fn along(r: f32, mu: f32, mu_s: f32, nu: f32, t: f32) -> (f32, f32) {
    let ri = (t * t + 2.0 * r * mu * t + r * r).sqrt().max(GROUND_RADIUS);
    (ri, ((r * mu_s + t * nu) / ri).clamp(-1.0, 1.0))
}

fn to_top(r: f32, mu: f32) -> f32 {
    let disc = (r * r * (mu * mu - 1.0) + TOP_RADIUS * TOP_RADIUS).max(0.0);
    (-r * mu + disc.sqrt()).max(0.0)
}

fn hits_ground(r: f32, mu: f32) -> bool {
    mu < 0.0 && r * r * (mu * mu - 1.0) + GROUND_RADIUS * GROUND_RADIUS >= 0.0
}

fn to_ground(r: f32, mu: f32) -> f32 {
    let disc = (r * r * (mu * mu - 1.0) + GROUND_RADIUS * GROUND_RADIUS).max(0.0);
    (-r * mu - disc.sqrt()).max(0.0)
}

/// Coordinates of the transmittance table (Bruneton 2017): `x_mu` is even in the distance to the top of the
/// atmosphere, and `x_r` in the distance to the horizon.
fn trans_coords(x_mu: f32, x_r: f32) -> (f32, f32) {
    let big_h = (TOP_RADIUS * TOP_RADIUS - GROUND_RADIUS * GROUND_RADIUS).sqrt();
    let rho = big_h * x_r;
    let r = (rho * rho + GROUND_RADIUS * GROUND_RADIUS).sqrt();
    let d_min = TOP_RADIUS - r;
    let d_max = rho + big_h;
    let d = d_min + x_mu * (d_max - d_min);
    let mu = if d == 0.0 {
        1.0
    } else {
        ((big_h * big_h - rho * rho - d * d) / (2.0 * r * d)).clamp(-1.0, 1.0)
    };
    (r, mu)
}

fn trans_uv(r: f32, mu: f32) -> (f32, f32) {
    let big_h = (TOP_RADIUS * TOP_RADIUS - GROUND_RADIUS * GROUND_RADIUS).sqrt();
    let r = r.clamp(GROUND_RADIUS, TOP_RADIUS);
    let rho = (r * r - GROUND_RADIUS * GROUND_RADIUS).max(0.0).sqrt();
    let d = to_top(r, mu);
    let d_min = TOP_RADIUS - r;
    let d_max = rho + big_h;
    let x_mu = if d_max > d_min {
        (d - d_min) / (d_max - d_min)
    } else {
        0.0
    };
    (x_mu.clamp(0.0, 1.0), (rho / big_h).clamp(0.0, 1.0))
}

/// Reads a table with bilinear interpolation (`u` and `v` are 0 to 1, where 0 and 1 are the centers of the edge
/// cells).
fn bilinear<const N: usize>(table: &[[f32; N]], width: usize, height: usize, u: f32, v: f32) -> [f32; N] {
    let x = u.clamp(0.0, 1.0) * real(width - 1);
    let y = v.clamp(0.0, 1.0) * real(height - 1);
    let (x0, y0) = (index_below(x, width), index_below(y, height));
    let (x1, y1) = ((x0 + 1).min(width - 1), (y0 + 1).min(height - 1));
    let (fx, fy) = (x - real(x0), y - real(y0));
    let at = |col: usize, row: usize| table.get(row * width + col).copied().unwrap_or([0.0; N]);
    let lerp =
        |from: [f32; N], to: [f32; N], t: f32| -> [f32; N] { std::array::from_fn(|k| from[k] * (1.0 - t) + to[k] * t) };
    lerp(lerp(at(x0, y0), at(x1, y0), fx), lerp(at(x0, y1), at(x1, y1), fx), fy)
}
