//! Coronas and iridescence: water droplets in thin cloud diffract light from the moon or sun into the
//! forward direction. The smaller and more uniform the droplets, the larger the rings and the clearer their
//! colours. A corona is a bluish-white core (the aureole) around the moon or sun, followed by repeating
//! coloured rings. Iridescence is the same diffraction at cloud edges, where droplet size varies from place
//! to place (evaporation makes them smaller), and it can show colour 10 to 30° from the sun (Lynch and
//! Livingston, "Color and Light in Nature", 2nd edition, chapter 6; Laven, "Simulation of coronas";
//! atoptics.co.uk, Corona and Iridescence).
//!
//! The droplets are larger than 10 µm, so Fraunhofer diffraction by a circular aperture (Babinet's
//! principle) is enough: the brightness at angle θ is (2 J₁(x) / x)² with x = π d sin θ / λ. The ring
//! pattern depends only on d / λ, so one table over `u = θ(rad) × d / λ₀` (λ₀ = 550 nm) is enough.
//! Different droplet sizes are read by scaling u.

use super::atmosphere::{CIE_X, CIE_Y, CIE_Z, SOLAR, table_at};

/// Reference wavelength of the table (µm).
pub const LAMBDA0_UM: f32 = 0.55;
/// Upper end of the u range of the table (0 to `U_MAX`, which reaches the third red ring) and its number of
/// entries.
pub const U_MAX: f32 = 6.0;
pub const TABLE: usize = 48;
/// Wavelength step (nm, from 400 to 700). A coarse step such as 30 nm shows up as colour bands in the third
/// ring.
const STEP_NM: f32 = 5.0;
/// Sample points (offset, weight) for the spread of droplet sizes: seven points of an approximately normal
/// distribution with binomial weights. The diameter factor is `1 + spread × offset / 2`, so the standard
/// deviation of the sampled diameters is about 0.6 × `spread` of the mean.
const SPREAD_POINTS: [(f32, f32); 7] = [
    (-3.0, 1.0),
    (-2.0, 6.0),
    (-1.0, 15.0),
    (0.0, 20.0),
    (1.0, 15.0),
    (2.0, 6.0),
    (3.0, 1.0),
];

/// Bessel function of the first kind of order 1, J₁(x) (polynomials 9.4.4 and 9.4.6 of Abramowitz and
/// Stegun, error about 1e-7).
#[must_use]
pub fn bessel_j1(x: f32) -> f32 {
    let ax = x.abs();

    if ax <= 3.0 {
        let y = (x / 3.0) * (x / 3.0);
        x * (0.5
            + y * (-0.562_499_8
                + y * (0.210_935_73
                    + y * (-0.039_542_89 + y * (0.004_433_19 + y * (-0.000_317_61 + y * 0.000_011_09))))))
    } else {
        let y = 3.0 / ax;
        let f1 = 0.797_884_6
            + y * (0.000_001_56
                + y * (0.016_596_67
                    + y * (0.000_171_05 + y * (-0.002_495_11 + y * (0.001_136_53 - y * 0.000_200_33)))));
        let t1 = ax - 2.356_194_5
            + y * (0.124_996_12
                + y * (0.000_056_5 + y * (-0.006_378_79 + y * (0.000_743_48 + y * (0.000_798_24 - y * 0.000_291_66)))));
        f1 * t1.cos() / ax.sqrt() * x.signum()
    }
}

/// Diffraction brightness of a circular aperture, (2 J₁(x) / x)², which is 1 at the centre.
#[must_use]
pub fn airy(x: f32) -> f32 {
    if x.abs() < 1e-4 {
        1.0
    } else {
        let a = 2.0 * bessel_j1(x) / x;
        a * a
    }
}

/// Colour of the corona at u (`θ × d / λ₀`) in linear sRGB, with the centre as white 1. The droplet size
/// spread `spread` (0 to 0.5) blurs the rings.
#[must_use]
pub fn color(u: f32, spread: f32) -> [f32; 3] {
    // Divide by the sum of the per-size weights (d⁴) so that the centre is 1
    let total: f32 = SPREAD_POINTS
        .iter()
        .map(|&(z, w)| w * (1.0 + spread * z / 2.0).max(0.05).powi(4))
        .sum();
    let at = |nm: f32| {
        SPREAD_POINTS.iter().fold(0.0, |acc, &(z, w)| {
            let scale = (1.0 + spread * z / 2.0).max(0.05);
            // Larger droplets intercept more light (area) but their rings are tighter: the light scattered
            // per droplet grows as d², and the forward peak sharpens as d²
            let x = std::f32::consts::PI * u * scale * LAMBDA0_UM * 1000.0 / nm;
            acc + w * scale.powi(4) * airy(x)
        }) / total
    };
    spectrum_rgb(&at)
}

/// Linear sRGB of a spectrum `of` (nm to a fraction of sunlight). The colour of sunlight maps to white.
fn spectrum_rgb(of: &dyn Fn(f32) -> f32) -> [f32; 3] {
    let steps = 61;
    let xyz = |f: &dyn Fn(f32) -> f32| {
        (0..steps).fold([0.0f32; 3], |acc, k| {
            let nm = 400.0 + STEP_NM * f32::from(u16::try_from(k).unwrap_or(0));
            let w = table_at(&SOLAR, nm) * f(nm);
            [
                acc[0] + w * table_at(&CIE_X, nm),
                acc[1] + w * table_at(&CIE_Y, nm),
                acc[2] + w * table_at(&CIE_Z, nm),
            ]
        })
    };
    let srgb = |c: [f32; 3]| {
        [
            3.2406 * c[0] - 1.5372 * c[1] - 0.4986 * c[2],
            -0.9689 * c[0] + 1.8758 * c[1] + 0.0415 * c[2],
            0.0557 * c[0] - 0.2040 * c[1] + 1.0570 * c[2],
        ]
    };
    let white = srgb(xyz(&|_| 1.0));
    let c = srgb(xyz(of));
    [0, 1, 2].map(|i| (c[i] / white[i]).max(0.0))
}

/// The corona table: u from 0 to [`U_MAX`] in [`TABLE`] entries.
#[must_use]
pub fn table(spread: f32) -> [[f32; 3]; TABLE] {
    std::array::from_fn(|i| {
        let u = U_MAX * f32::from(u16::try_from(i).unwrap_or(0)) / f32::from(u16::try_from(TABLE - 1).unwrap_or(1));
        color(u, spread)
    })
}

/// Diameter (µm) and size spread of the cloud droplets that form a corona, as a fixed pseudo-random choice
/// for the day of the year `day`. Altocumulus and altostratus droplets are taken as 12 to 32 µm, which puts
/// the red ring of a typical corona 2 to 4° from the moon (10 µm would put it beyond 5°). The spread is 0.2
/// to 0.45, the range common in real clouds. More uniform droplets would give many rings and vivid
/// iridescence far from the sun. Days with a small spread show more rings.
#[must_use]
pub fn droplets(day: i32) -> (f32, f32) {
    let k = u64::try_from(day.rem_euclid(366)).unwrap_or(0);
    let a = crate::sky::math::unit_of(k.wrapping_mul(2_654_435_761) ^ 0xC0_70_4A);
    let b = crate::sky::math::unit_of(k.wrapping_mul(40_503) ^ 0x1D_E5_C3);
    (12.0 + 20.0 * a, 0.2 + 0.25 * b)
}

/// The table coordinate u at the angle `theta_deg` (degrees) from the centre of the corona, for droplets of
/// diameter `d_um` (µm). It uses the small-angle form sin θ ≈ θ.
#[must_use]
pub fn u_of(theta_deg: f32, d_um: f32) -> f32 {
    theta_deg.to_radians() * d_um / LAMBDA0_UM
}

/// The corona table for the day of the year `day`, using the droplet spread of that day. The last table is
/// cached and rebuilt only when `day` changes, because one table takes about 20,000 diffraction
/// evaluations.
#[must_use]
pub fn table_of_day(day: i32) -> [[f32; 3]; TABLE] {
    static CACHE: std::sync::Mutex<Option<(i32, [[f32; 3]; TABLE])>> = std::sync::Mutex::new(None);
    let make = || table(droplets(day).1);
    let Ok(mut held) = CACHE.lock() else {
        return make();
    };
    match *held {
        Some((d, t)) if d == day => t,
        _ => {
            let t = make();
            *held = Some((day, t));
            t
        }
    }
}
