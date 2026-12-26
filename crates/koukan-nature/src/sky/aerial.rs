//! Aerial perspective: the color of distant ground is the sum of three kinds of light.
//!
//! 1. **Direct sunlight** `Light::sun`: a low sun shines through more air, which scatters the blue away and leaves
//!    the light red (Rayleigh scattering, see `clouds::sunlight`). The horizon dips as seen from a height, so a
//!    summit stays lit for a while after its foot is in shade.
//! 2. **Skylight** `Light::sky`: light from the sky itself. It is the only light on shaded surfaces, which
//!    therefore look bluish, and on the whole landscape before sunrise and after sunset.
//! 3. **Airlight** `airlight`: light scattered by the air between the viewer and the object. The farther the
//!    object, the more it blends into the sky color in that direction (transmittance `through`). Air with a
//!    visibility of V km attenuates light at a rate of `KOSCHMIEDER` / V (Koschmieder's law; V is the distance at
//!    which contrast falls to 5%, the WMO meteorological optical range, MOR). Forward scattering makes the air
//!    warmer toward the sun (`forward`). Airlight fades out at night.
//!
//! The caller supplies the sky color, from any sky model. This module only computes how light is transported: the
//! ratio of direct light to skylight, reddening, transmittance, forward scattering, and the fade at night. Values
//! are linear RGB relative to the brightness of the sky the eye is adapted to. The sum reproduces blue shaded
//! slopes under pink airlight in the evening, and all-blue slopes before sunrise.
//!
//! Sources: Preetham, Shirley, Smits 1999 "A Practical Analytic Model for Daylight" (aerial perspective),
//! Koschmieder 1924 (visibility and extinction), Kasten & Young 1989 (air mass), Henyey & Greenstein 1941
//! (forward-scattering phase function).

use koukan_util::units::{Celsius, Degrees, Km, Meters, Share};

// The forward-scattering asymmetry, the visibility constant and the haze scale height are shared with the sky-color
// model in `sky::atmosphere`. `clouds::sunlight` uses the same haze height. Shader ports must use the same values.
use crate::sky::Rgb;
pub use crate::sky::atmosphere::{FORWARD_G, HAZE_HEIGHT, KOSCHMIEDER};
use crate::sky::clouds;
use crate::sky::sky_light;

/// Direct sunlight and skylight (linear RGB, relative to a sky brightness of 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Direct sunlight on a surface facing the sun (about `DIRECT_RATIO` times the skylight when the sun is high).
    pub sun: Rgb,
    /// Skylight, independent of the surface orientation.
    pub sky: Rgb,
}

/// Artistic adjustments to the optics. [`Style::PHYSICAL`] leaves the physics unchanged. In this module only
/// [`through`] reads a `Style`, and only its `ink`; the caller applies the other fields.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// Multiplier on the optical thickness of the air (1 = physical). Smaller values keep the shape and surface
    /// color of distant mountains from dissolving into the sky.
    pub ink: Share,
    /// Share of direct light assumed to reach shaded surfaces too (0 = physical, skylight only).
    pub fill: Share,
    /// Tone compression: exponent applied to the light on a surface, with a sunlit surface at noon as 1 (1 =
    /// physical). Smaller values brighten dark surfaces.
    pub tone: Share,
    /// Share of moonlight that lights the land (1 = physical, where land under a full moon is about as bright as
    /// the sky).
    pub moon: Share,
}

impl Style {
    /// No adjustment.
    pub const PHYSICAL: Style = Style {
        ink: Share::FULL,
        fill: Share::NONE,
        tone: Share::FULL,
        moon: Share::FULL,
    };
}

/// Visibility on a dry, clear day (km), and in the densest haze (km). The haze limit is the visibility at which
/// mountains look hazy but do not vanish. Humidity can lower the visibility further.
pub const CLEAR_KM: Km = Km(100.0);
pub const HAZY_KM: Km = Km(25.0);
/// Ratio of direct sunlight (on a surface facing the sun) to skylight (on a horizontal surface) for a high sun:
/// about 900 W/m² to 100 W/m² under a clear sky.
const DIRECT_RATIO: f32 = 9.0;
/// Skylight weakens as the air path gets longer (clear-sky diffuse light goes roughly as air mass to the power
/// −1/2). The reference is a sun 60° high.
const SKY_REF_ELEVATION: f32 = 60.0;
/// Rayleigh extinction coefficients (1/km) at red 680, green 550 and blue 440 nm: the optical depths used in
/// `clouds`, divided by the 8 km scale height.
pub const RAYLEIGH_PER_KM: [f32; 3] = [0.042 / 8.0, 0.100 / 8.0, 0.246 / 8.0];
/// Wavelength dependence of aerosol extinction, (λ / 550 nm)^−1.3, with green as 1.
const AEROSOL_TINT: [f32; 3] = [0.76, 1.0, 1.34];

/// Visibility (km) for haze `haze` (0 clear to 1 densest) and relative humidity `humidity` (0 to 1; `None` means
/// 60%). It goes from `CLEAR_KM` on a dry, clear day to `HAZY_KM` on a logarithmic scale. In humid air aerosols
/// absorb water and swell, which lowers the visibility (Kasten 1969: extinction is proportional to (1 − RH)^−0.6).
/// Relative to 40% RH, extinction is 1.5 times as high at 70% and 2.9 times at 90%. RH is capped at 98%.
#[must_use]
pub fn visibility_km(haze: Share, humidity: Option<Share>) -> Km {
    let h = haze.get();
    let rh = humidity.map_or(0.6, Share::get).min(0.98);
    let swell = ((1.0 - rh) / (1.0 - DRY_RH)).powf(-0.6);
    CLEAR_KM * (HAZY_KM / CLEAR_KM).powf(h) / swell.max(1.0)
}

/// Visibility (km) after removing the share `washed` (0 to 1) of the aerosols from air with visibility `km`. The
/// Rayleigh part remains.
#[must_use]
pub fn washed_km(km: Km, washed: Share) -> Km {
    let total = KOSCHMIEDER / km.0.max(0.1);
    let aerosol = (total - RAYLEIGH_PER_KM[1]).max(0.0);
    Km(KOSCHMIEDER / (total - aerosol * washed.get()))
}

/// Relative humidity (0 to 1) from air temperature and dew point (°C), by the Magnus formula.
#[must_use]
pub fn humidity(air: Celsius, dew: Celsius) -> Share {
    let (air, dew) = (air.0, dew.0);
    let e = |t: f32| (17.625 * t / (243.04 + t)).exp();
    Share::new(e(dew) / e(air))
}

/// Relative humidity of the dry day on which the visibility is `CLEAR_KM`.
const DRY_RH: f32 = 0.4;

/// Extinction coefficient (1/m; red, green, blue) of air with visibility `visibility_km`: the Rayleigh part plus
/// the aerosol part, which is what remains of the total given by the visibility.
#[must_use]
pub fn extinction(visibility_km: Km) -> [f32; 3] {
    let total = KOSCHMIEDER / visibility_km.0.max(0.1);
    let aerosol = (total - RAYLEIGH_PER_KM[1]).max(0.0);
    [0, 1, 2].map(|k| (RAYLEIGH_PER_KM[k] + aerosol * AEROSOL_TINT[k]) / 1000.0)
}

/// Extinction coefficient (1/km) of falling rain and snow. It does not depend on color, because the particles are
/// much larger than the wavelength. Rain at R mm/h gives σ = 0.25 R^0.63 (the form of the empirical rain extinction
/// formula of Atlas 1953): a visibility of about 12 km at 1 mm/h and about 3 km at 10 mm/h. Drizzle has finer drops
/// and gets 3 times the value for the same rate. Snow has a visibility of 1.5 km (from the visibility guideline of
/// the Japan Meteorological Agency). If rain and snow fall together, the larger value applies.
#[must_use]
pub fn precipitation_per_km(weather: &crate::sky::Weather) -> f32 {
    let rain = if weather.rain {
        let more = if weather.drizzle { DRIZZLE_MORE } else { 1.0 };
        RAIN_K * rain_millimetres(weather.rainfall).max(0.1).powf(RAIN_POWER) * more
    } else {
        0.0
    };
    let snow = if weather.snowing { KOSCHMIEDER / SNOW_KM.0 } else { 0.0 };
    rain.max(snow)
}

/// Converts rain intensity (0 to 1) to a rain rate in mm/h, on the same scale as `sky::fall_speed`: about 0.27 mm/h
/// at 0.1 and 10 mm/h at 1.
#[must_use]
pub fn rain_millimetres(rainfall: Share) -> f32 {
    (11.0_f32.powf(rainfall.get()) - 1.0).max(0.0)
}

/// Coefficient of rain extinction, σ = [`RAIN_K`] R^`RAIN_POWER` (1/km). Shader ports must use the same value.
pub const RAIN_K: f32 = 0.25;
/// Exponent of the rain rate that goes with [`RAIN_K`].
pub const RAIN_POWER: f32 = 0.63;
const DRIZZLE_MORE: f32 = 3.0;
/// Visibility in falling snow (km).
pub const SNOW_KM: Km = Km(1.5);

/// Thickness (m) of haze at ground-level density that is equivalent to the air from the ground up to `height` (m).
/// The equivalent path to a cloud seen at elevation e is this divided by sin e. Using the height itself would
/// overstate the haze in front of a cloud, because haze thins out with height.
#[must_use]
pub fn haze_depth(height: f32) -> f32 {
    HAZE_HEIGHT * (1.0 - (-height.max(0.0) / HAZE_HEIGHT).exp())
}

/// Share of light (red, green, blue) that remains after `distance` (m) of air. `style.ink` scales the optical
/// thickness.
#[must_use]
pub fn through(distance: Meters, visibility_km: Km, style: Style) -> Rgb {
    Rgb::from(extinction(visibility_km).map(|b| (-b * distance.0.max(0.0) * style.ink).exp()))
}

/// Forward-scattering weight, 1 toward the sun and smaller away from it. `delta_az` is the azimuth difference
/// between the view and the sun (degrees). Use it to warm the horizon toward the sun when the sky color does not
/// vary with azimuth; a sky color that does vary already includes forward scattering.
#[must_use]
pub fn forward(delta_az: Degrees) -> Share {
    let cos = delta_az.to_radians().cos();
    let g = FORWARD_G;
    let hg = |c: f32| (1.0 - g * g) / (1.0 + g * g - 2.0 * g * c).powf(1.5);
    Share::new(hg(cos) / hg(1.0))
}

/// Henyey–Greenstein aerosol phase function (g = `FORWARD_G`) for the cosine `c` of the scattering angle, scaled so
/// that the average over all directions is 1. It is 10 toward the sun, 0.4 at a right angle and about 0.15 away
/// from the sun.
#[must_use]
pub fn phase(c: f32) -> f32 {
    let g = FORWARD_G;
    (1.0 - g * g) / (1.0 + g * g - 2.0 * g * c.clamp(-1.0, 1.0)).powf(1.5)
}

/// Share of the scattering (green) that is due to aerosols, which scatter strongly forward, in air with visibility
/// `visibility_km`. The rest is Rayleigh scattering, which is nearly isotropic.
#[must_use]
pub fn aerosol_share(visibility_km: Km) -> Share {
    let total = KOSCHMIEDER / visibility_km.0.max(0.1);
    Share::new((total - RAYLEIGH_PER_KM[1]) / total)
}

/// Share of the low air near the viewer that is in direct sunlight. It is lit when the sun's elevation `sun_el`
/// (degrees) is above the elevation `horizon_el` of the horizon or ridge in the sun's direction (degrees; 0 for
/// flat land), with a smooth transition over ±0.5°. Once the sun is behind a mountain, the near air is in the
/// mountain's shadow and its haze no longer glows.
#[must_use]
pub fn sunlit_air(sun_el: Degrees, horizon_el: Degrees) -> Share {
    Share::smoothstep(horizon_el - Degrees(0.5), horizon_el + Degrees(0.5), sun_el)
}

/// Strength of forward scattering: the aerosol share at visibility `visibility_km` times the share of near air in
/// direct sunlight.
#[must_use]
pub fn forward_strength(visibility_km: Km, sun_el: Degrees, horizon_el: Degrees) -> Share {
    aerosol_share(visibility_km) * sunlit_air(sun_el, horizon_el)
}

/// Color and strength of the airlight (linear, close to 1 by day). The light added by the near air is the sky color
/// in the view direction × this × (1 − transmittance). The sky color comes mostly from air at about
/// `SKY_PATH_HEIGHT` m. The low air near the viewer, at about `AIR_HEIGHT` m, enters the Earth's shadow earlier and
/// receives weaker, redder light. The ratio of the two gives how much darker and redder the low air is than the
/// sky. A share `AIR_SKY_PART` is scattered skylight instead of sunlight; it fades with twilight, by a factor of
/// 10^0.4 per degree of solar depression.
#[must_use]
pub fn airlight(sun_el: Degrees) -> Rgb {
    let low = clouds::sunlight(sun_el, AIR_HEIGHT);
    let high = clouds::sunlight(sun_el, SKY_PATH_HEIGHT);
    let twilight = (sky_light::sun(sun_el.min(Degrees(0.0))) / sky_light::sun(Degrees(0.0))).min(1.0);
    low.zip(high, |low, high| {
        let ratio = if high > 1e-4 { (low / high).min(1.0) } else { 0.0 };
        (1.0 - AIR_SKY_PART) * ratio + AIR_SKY_PART * twilight
    })
}

/// Height that represents the near air (m; roughly the middle of the air path to a mountain 20 km away), height of
/// the air that makes the sky color (m), and share of the airlight that is scattered skylight.
const AIR_HEIGHT: f32 = 500.0;
const SKY_PATH_HEIGHT: f32 = 6000.0;
const AIR_SKY_PART: f32 = 0.2;

/// Direct sunlight and skylight at height `height` (m) with the sun at `sun_el` (degrees). `sky` is the sky color
/// (linear; the average of the sky that lights the surface).
#[must_use]
pub fn light(sun_el: Degrees, height: f32, sky: Rgb) -> Light {
    let direct = clouds::sunlight(sun_el, height);
    // Skylight weakens with a longer air path, so direct light is larger relative to it.
    let sky_rel =
        (crate::sky::air_mass(sun_el.max(Degrees(0.0))) / crate::sky::air_mass(Degrees(SKY_REF_ELEVATION))).powf(-0.5);
    let sun = direct.map(|c| c * DIRECT_RATIO * sky.luma() / sky_rel);
    Light { sun, sky }
}

/// Direct moonlight for a moon at `moon_el` (degrees) with phase brightness `phase` (0 to 1), relative to the
/// dark-adapted sky brightness `sky`. The light is slightly bluish, and its ratio to the sky at full moon is
/// `MOON_DIM` times that of the sun. It is 0 when the moon is at or below the horizon, which leaves only skylight.
#[must_use]
pub fn moonlight(moon_el: Degrees, phase: f32, sky: Rgb) -> Rgb {
    let up = crate::sky::math::smoothstep(Degrees(0.0), Degrees(10.0), moon_el);
    let k = DIRECT_RATIO * sky.luma() * phase.clamp(0.0, 1.0) * up * MOON_DIM;
    MOON_TINT.map(|c| c * k)
}

/// Color of moonlight (bluish), and its ratio of direct light to skylight compared with the sun. About a third of
/// the sky brightness on a moonlit night is airglow and starlight, not moonlight, so direct moonlight is about 6
/// times the sky.
const MOON_TINT: Rgb = Rgb::new(0.85, 0.9, 1.0);
const MOON_DIM: f32 = 0.67;

/// Color of a surface with reflectance `albedo` (linear) and sunlit share `lit` (0 in shade to 1 facing the sun).
/// The transmittance `through` attenuates it, and the rest is filled with the sky color in the view direction
/// `behind` times the airlight `air`.
#[must_use]
pub fn land(albedo: Rgb, lit: f32, light: &Light, through: Rgb, behind: Rgb, air: Rgb) -> Rgb {
    let [albedo, sun, sky, through, behind, air] =
        [albedo, light.sun, light.sky, through, behind, air].map(Rgb::to_array);
    Rgb::from_array(
        [0, 1, 2].map(|k| albedo[k] * (sun[k] * lit + sky[k]) * through[k] + behind[k] * air[k] * (1.0 - through[k])),
    )
}
