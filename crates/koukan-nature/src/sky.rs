//! Sky physics: sun and moon position, calendar, air mass, ground illuminance, moon colour, clear-sky
//! colour (atmospheric scattering), coronas and iridescence, antitwilight, twilight light colour, night-sky
//! background, white balance and sRGB conversion, plus effects that take the weather ([`Weather`]): light
//! through cloud, wet ground, heat shimmer, mirages and temperature records.
//!
//! Everything is a function from inputs to outputs. The library holds no scene state; a few functions keep
//! the last computed table in a cache that does not affect the result.
//!
//! Some formulas are evaluated in `f64` and converted back to `f32`. Changing the order of evaluation can
//! change the last digits of a result.
//!
//! ```
//! use koukan_nature::sky::{Place, air_mass, sky_light, sun};
//! use koukan_util::units::Degrees;
//!
//! let tokyo = Place { latitude: 35.68, longitude: 139.77 };
//! let noon = koukan_util::units::EpochMillis(1_782_000_000_000);
//! let elevation = sun::elevation(tokyo, noon).to_f32();
//! let lux = sky_light::sun(elevation);
//! assert!(air_mass(Degrees(90.0)) < 1.01 && lux >= 0.0);
//! ```

use koukan_util::units::{Celsius, Degrees, EpochMillis, MetersPerSecond, Share};
pub mod aerial;
pub mod almanac;
pub mod atmosphere;
pub mod cloud_shadow;
pub mod clouds;
pub mod corona;
pub mod crest_shape;
pub mod day_moon;
pub mod diary;
pub mod fog;
pub mod illuminant;
pub mod lenticular;
pub mod mirage;
pub mod moon_shape;
pub mod night_sky;
pub mod normals;
pub mod rainbow;
pub mod rays;
pub mod report;
pub mod shimmer;
pub mod situation;
pub mod snowpack;
pub mod stars;
pub mod temperature;
pub mod twilight;
pub mod veil;
pub mod virga;
pub mod wet_ground;
pub mod window;

pub use atmosphere::{RAYLEIGH_WGSL, rayleigh_band, rayleigh_nm};

pub(crate) use crate::math;

use std::f64::consts::PI;

/// Weather at ground level: the input of the functions that depend on weather. The caller builds it from a
/// weather report or from its own data.
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent flags (rain, snow, cloud layers reported)"
)]
pub struct Weather {
    /// Solar elevation (negative below the horizon).
    pub sun_elevation: Degrees,
    /// Cloud cover.
    pub cloud: Share,
    /// Density of fog or haze.
    pub haze: Share,
    /// Whether it is raining.
    pub rain: bool,
    /// Whether the rain is drizzle (fine drops that fall slowly).
    pub drizzle: bool,
    /// Rain intensity ([`aerial::rain_millimetres`] converts it to an hourly amount).
    pub rainfall: Share,
    /// Whether it is snowing.
    pub snowing: bool,
    /// Whether cloud cover was reported per height layer. If not, cloud in foggy weather is taken to be the
    /// fog itself.
    pub layers_reported: bool,
    /// Air temperature at the ground (°C), or `None` if unknown.
    pub air_temp: Option<Celsius>,
    /// Wind speed at the ground (m/s).
    pub wind: MetersPerSecond,
}

/// Converts one sRGB component to linear with the sRGB transfer curve. The input is clamped to 0 to 1.
#[must_use]
pub fn srgb_to_linear(c: f32) -> f32 {
    kasane::f32::srgb_to_linear(c.clamp(0.0, 1.0))
}

/// A linear RGB colour, nominally 0 to 1. Use [`Rgb::from_srgb`] to convert a colour written in sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Rgb {
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    /// Converts sRGB components to a linear colour.
    #[must_use]
    pub fn from_srgb(r: f32, g: f32, b: f32) -> Self {
        Self::new(srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b))
    }

    /// The factor that turns the sRGB colour `from` into the sRGB colour `to` when multiplied with a linear
    /// colour. A ratio taken directly from sRGB values would be too small, because the multiplication
    /// happens in linear space. Components of `from` are floored at 1e-4 (linear) to avoid division by
    /// zero.
    #[must_use]
    pub fn recolor(from: Srgb, to: Srgb) -> Self {
        let ratio = |a: f32, b: f32| srgb_to_linear(b) / srgb_to_linear(a).max(1e-4);
        Self::new(ratio(from.r, to.r), ratio(from.g, to.g), ratio(from.b, to.b))
    }

    /// Linear interpolation towards `other` by `t`.
    #[must_use]
    pub fn mix(self, other: Self, t: f32) -> Self {
        Self::new(
            self.r + (other.r - self.r) * t,
            self.g + (other.g - self.g) * t,
            self.b + (other.b - self.b) * t,
        )
    }

    /// Luminance (Rec. 709 weights).
    #[must_use]
    pub fn luma(self) -> f32 {
        let Self { r, g, b } = self;
        kasane::f32::LinearRgb { r, g, b }.luminance().0
    }

    /// The colour with its brightness multiplied by `k`.
    #[must_use]
    pub fn scale(self, k: f32) -> Self {
        Self::new(self.r * k, self.g * k, self.b * k)
    }

    /// Component-wise product with `other` (for example light colour × surface colour).
    #[must_use]
    pub fn times(self, other: Self) -> Self {
        Self::new(self.r * other.r, self.g * other.g, self.b * other.b)
    }

    /// The components as `[red, green, blue]`.
    #[must_use]
    pub const fn to_array(self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }

    /// Builds a colour from `[red, green, blue]`.
    #[must_use]
    pub const fn from_array([r, g, b]: [f32; 3]) -> Self {
        Self::new(r, g, b)
    }

    /// Applies `f` to each component.
    #[must_use]
    pub fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Self::new(f(self.r), f(self.g), f(self.b))
    }

    /// The components followed by `w`, for example to fill a GPU `vec4`.
    #[must_use]
    pub const fn extend(self, w: f32) -> [f32; 4] {
        [self.r, self.g, self.b, w]
    }

    /// A grey with every component equal to `v`.
    #[must_use]
    pub const fn splat(v: f32) -> Self {
        Self::new(v, v, v)
    }

    /// Interpolates towards `other` by `s` as `self × (1 − s) + other × s`, the same formula as
    /// `Vec3::lerp` in glam. It rounds differently from `mix`.
    #[must_use]
    pub fn lerp(self, other: Self, s: f32) -> Self {
        self * (1.0 - s) + other * s
    }

    /// Component-wise maximum.
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        let pick = |a: f32, b: f32| if a > b { a } else { b };
        Self::new(pick(self.r, other.r), pick(self.g, other.g), pick(self.b, other.b))
    }

    /// Component-wise minimum.
    #[must_use]
    pub fn min(self, other: Self) -> Self {
        let pick = |a: f32, b: f32| if a < b { a } else { b };
        Self::new(pick(self.r, other.r), pick(self.g, other.g), pick(self.b, other.b))
    }

    /// The largest component.
    #[must_use]
    pub fn max_element(self) -> f32 {
        self.r.max(self.g).max(self.b)
    }

    /// Black.
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0);
    /// White (every component is 1).
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0);

    /// Combines each component with the same component of `other` through `f`.
    #[must_use]
    pub fn zip(self, other: Self, f: impl Fn(f32, f32) -> f32) -> Self {
        Self::new(f(self.r, other.r), f(self.g, other.g), f(self.b, other.b))
    }
}

/// A colour given as sRGB values (0 to 1), such as one measured from an image. Convert it with
/// [`Srgb::to_linear`] to a linear [`Rgb`] before lighting calculations: multiplying or mixing sRGB values
/// directly gives wrong dark tones. The separate type prevents mixing it up with linear colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Srgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl Srgb {
    #[must_use]
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    /// Builds a colour from `[red, green, blue]`.
    #[must_use]
    pub const fn from_array([r, g, b]: [f32; 3]) -> Self {
        Self::new(r, g, b)
    }

    /// The components as `[red, green, blue]`.
    #[must_use]
    pub const fn to_array(self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }

    /// Converts to a linear colour with the sRGB curve (same as [`Rgb::from_srgb`]).
    #[must_use]
    pub fn to_linear(self) -> Rgb {
        Rgb::from_srgb(self.r, self.g, self.b)
    }

    /// Applies `f` to each component, staying in sRGB.
    #[must_use]
    pub fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Self::new(f(self.r), f(self.g), f(self.b))
    }

    /// Combines each component with the same component of `other` through `f`, staying in sRGB.
    #[must_use]
    pub fn zip(self, other: Self, f: impl Fn(f32, f32) -> f32) -> Self {
        Self::new(f(self.r, other.r), f(self.g, other.g), f(self.b, other.b))
    }
}

impl From<[f32; 3]> for Srgb {
    fn from(c: [f32; 3]) -> Self {
        Self::from_array(c)
    }
}

impl From<Srgb> for [f32; 3] {
    fn from(c: Srgb) -> Self {
        c.to_array()
    }
}

/// Component by index: 0 is red, 1 is green, and any other index is blue.
impl std::ops::Index<usize> for Srgb {
    type Output = f32;
    fn index(&self, k: usize) -> &f32 {
        match k {
            0 => &self.r,
            1 => &self.g,
            _ => &self.b,
        }
    }
}

/// Component-wise sum (adds light).
impl std::ops::Add for Rgb {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.r + o.r, self.g + o.g, self.b + o.b)
    }
}

/// Component-wise difference.
impl std::ops::Sub for Rgb {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.r - o.r, self.g - o.g, self.b - o.b)
    }
}

/// Multiplies the brightness by `k` (same as `scale`).
impl std::ops::Mul<f32> for Rgb {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        Self::new(self.r * k, self.g * k, self.b * k)
    }
}

/// Scalar × colour: multiplies each component from the left.
impl std::ops::Mul<Rgb> for f32 {
    type Output = Rgb;
    fn mul(self, c: Rgb) -> Rgb {
        Rgb::new(self * c.r, self * c.g, self * c.b)
    }
}

/// Component-wise product (same as `times`).
impl std::ops::Mul for Rgb {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self::new(self.r * o.r, self.g * o.g, self.b * o.b)
    }
}

/// Divides each component by `k`.
impl std::ops::Div<f32> for Rgb {
    type Output = Self;
    fn div(self, k: f32) -> Self {
        Self::new(self.r / k, self.g / k, self.b / k)
    }
}

impl std::ops::AddAssign for Rgb {
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}

impl std::ops::MulAssign<f32> for Rgb {
    fn mul_assign(&mut self, k: f32) {
        *self = *self * k;
    }
}

/// Component by index: 0 is red, 1 is green, and any other index is blue.
impl std::ops::Index<usize> for Rgb {
    type Output = f32;
    fn index(&self, k: usize) -> &f32 {
        match k {
            0 => &self.r,
            1 => &self.g,
            _ => &self.b,
        }
    }
}

impl From<[f32; 3]> for Rgb {
    fn from(c: [f32; 3]) -> Self {
        Self::from_array(c)
    }
}

impl From<Rgb> for [f32; 3] {
    fn from(c: Rgb) -> Self {
        c.to_array()
    }
}

/// A place on Earth (latitude and longitude in degrees, north and east positive).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub latitude: f64,
    pub longitude: f64,
}

impl Place {
    /// The place, or `None` unless the latitude is from -90 to 90 and the longitude from -180 to 180. The fields are
    /// not checked: with a NaN in them the sun never crosses the horizon, as on a day near the poles.
    ///
    /// ```
    /// use koukan_nature::sky::Place;
    ///
    /// assert_eq!(Place::new(51.48, 0.0), Some(Place { latitude: 51.48, longitude: 0.0 }));
    /// assert!(Place::new(-90.0, 180.0).is_some());
    /// assert!(Place::new(90.1, 0.0).is_none() && Place::new(0.0, -180.1).is_none());
    /// assert!(Place::new(f64::NAN, 0.0).is_none() && Place::new(0.0, f64::NAN).is_none());
    /// ```
    #[must_use]
    pub fn new(latitude: f64, longitude: f64) -> Option<Self> {
        ((-90.0..=90.0).contains(&latitude) && (-180.0..=180.0).contains(&longitude))
            .then_some(Self { latitude, longitude })
    }
}

const MILLIS_PER_DAY: f64 = 86_400_000.0;
const UNIX_EPOCH_JULIAN: f64 = 2_440_587.5;
const J2000: f64 = 2_451_545.0;

fn rad(d: f64) -> f64 {
    d * PI / 180.0
}

fn deg(r: f64) -> f64 {
    r * 180.0 / PI
}

// Days since noon on 1 January 2000
#[expect(clippy::cast_precision_loss, reason = "epoch milliseconds are far below 2^53")]
fn days(epoch_millis: EpochMillis) -> f64 {
    let epoch_millis = epoch_millis.0;
    epoch_millis as f64 / MILLIS_PER_DAY + UNIX_EPOCH_JULIAN - J2000
}

/// Local sidereal time at `place` and `epoch_millis` (radians, 0 to 2π): the right ascension that is
/// crossing the meridian. Used to rotate the star field and to place the moon.
///
/// About 0.55 degrees less than the sidereal time of the date in 2026 to 2030. This offsets a part of the
/// precession since 2000. For stars with the coordinates of a J2000 catalogue, the largest difference from the program
/// `PyEphem` was 0.25 degrees at 20,000 random places and times in these years (the tests allow 0.33 at 32 others).
/// With the exact time it was 0.44.
#[must_use]
pub fn sidereal(place: Place, epoch_millis: EpochMillis) -> f64 {
    rad(280.16 + 360.985_623_5 * days(epoch_millis) + place.longitude).rem_euclid(2.0 * PI)
}

/// Converts an astronomical azimuth (radians from south, west positive) to a bearing clockwise from north.
#[must_use]
pub fn bearing_of(from_south: koukan_util::units::Radians64) -> koukan_util::units::Bearing {
    use koukan_util::units::{Bearing, Degrees};
    Bearing::new(from_south.to_degrees().to_f32() + Degrees(180.0))
}

/// Elevation (radians) of a body at `declination` and `hour_angle`, seen from `latitude` (all in radians). Straight
/// above or below, rounding can take the sine out of the range that has an arcsine.
fn elevation(latitude: f64, declination: f64, hour_angle: f64) -> f64 {
    (latitude.sin() * declination.sin() + latitude.cos() * declination.cos() * hour_angle.cos())
        .clamp(-1.0, 1.0)
        .asin()
}

/// Position of the sun (the short formula of the Astronomical Almanac), without refraction. The largest difference from
/// the program `PyEphem` was 0.012 degrees at 20,000 random places and times in 2026 to 2030 (the tests allow 0.02 at
/// 32 others).
///
/// [How this is known, and how to check it](https://github.com/kamiazya/koukan/blob/main/docs/how-to-guides/check-the-sun.md)
pub mod sun {
    use super::{Place, days, deg, rad};
    use koukan_util::units::{Bearing, Degrees64, EpochMillis, Radians64};
    use std::f64::consts::PI;

    /// Solar elevation seen from `place` at `epoch_millis` (0 at the horizon, negative below it).
    #[must_use]
    pub fn elevation(place: Place, epoch_millis: EpochMillis) -> Degrees64 {
        let (declination, hour_angle) = position(place, epoch_millis);
        Degrees64(deg(super::elevation(rad(place.latitude), declination, hour_angle)))
    }

    /// Solar bearing seen from `place` at `epoch_millis` (clockwise from north).
    #[must_use]
    pub fn bearing(place: Place, epoch_millis: EpochMillis) -> Bearing {
        super::bearing_of(azimuth(place, epoch_millis))
    }

    /// Astronomical azimuth of the sun seen from `place` at `epoch_millis` (radians from south, west
    /// positive), from the same formula as `elevation` and with the same convention as `moon::azimuth`.
    /// Most callers want [`bearing`], which is clockwise from north.
    #[must_use]
    pub fn azimuth(place: Place, epoch_millis: EpochMillis) -> Radians64 {
        let (declination, hour_angle) = position(place, epoch_millis);
        let lat = rad(place.latitude);
        Radians64(
            hour_angle
                .sin()
                .atan2(hour_angle.cos() * lat.sin() - declination.tan() * lat.cos()),
        )
    }

    /// Whether the sun has not yet crossed the meridian (the morning side).
    #[must_use]
    pub fn is_morning(place: Place, epoch_millis: EpochMillis) -> bool {
        position(place, epoch_millis).1 < 0.0
    }

    // Declination and hour angle (radians; the hour angle is −π to π, negative before the meridian
    // crossing)
    fn position(place: Place, epoch_millis: EpochMillis) -> (f64, f64) {
        let n = days(epoch_millis);
        let mean_longitude = (280.460 + 0.985_647_4 * n).rem_euclid(360.0);
        let anomaly = rad((357.528 + 0.985_600_3 * n).rem_euclid(360.0));
        let longitude = rad(mean_longitude + 1.915 * anomaly.sin() + 0.020 * (2.0 * anomaly).sin());
        let obliquity = rad(23.439 - 0.000_000_4 * n);
        let right_ascension = (obliquity.cos() * longitude.sin()).atan2(longitude.cos());
        let declination = (obliquity.sin() * longitude.sin()).asin();
        let sidereal_degrees = (18.697_374_558 + 24.065_709_824_419_08 * n).rem_euclid(24.0) * 15.0;
        let hour_angle = (rad(sidereal_degrees + place.longitude) - right_ascension + PI).rem_euclid(2.0 * PI) - PI;
        (declination, hour_angle)
    }
}

/// Moon phase (from the angle between the sun and the moon) and position in the sky.
///
/// The formula of the position keeps only the largest terms. It is typically about 1 degree off. The largest difference
/// from the program `PyEphem` was 3.1 degrees at 20,000 random places and times in 2026 to 2030 (the tests allow 3.5
/// at 32 others).
pub mod moon {
    use super::{Place, days, deg, rad};
    use koukan_util::units::{Bearing, Degrees64, EpochMillis, Radians64};
    use std::f64::consts::PI;

    /// Lunar elevation seen from `place` at `epoch_millis` ([how exact](self)). Parallax for an observer on the
    /// ground is subtracted.
    #[must_use]
    pub fn elevation(place: Place, epoch_millis: EpochMillis) -> Degrees64 {
        Degrees64(position(place, epoch_millis).1)
    }

    /// Lunar bearing seen from `place` at `epoch_millis` (clockwise from north).
    #[must_use]
    pub fn bearing(place: Place, epoch_millis: EpochMillis) -> Bearing {
        super::bearing_of(azimuth(place, epoch_millis))
    }

    /// Astronomical azimuth of the moon seen from `place` at `epoch_millis` (radians from south, west
    /// positive), from the same formula as `elevation`. Most callers want [`bearing`], which is clockwise
    /// from north.
    #[must_use]
    pub fn azimuth(place: Place, epoch_millis: EpochMillis) -> Radians64 {
        Radians64(position(place, epoch_millis).0)
    }

    // Azimuth (radians from south, west positive) and elevation (degrees)
    fn position(place: Place, epoch_millis: EpochMillis) -> (f64, f64) {
        let d = days(epoch_millis);
        let mean_longitude = rad(218.316 + 13.176_396 * d);
        let anomaly = rad(134.963 + 13.064_993 * d);
        let node = rad(93.272 + 13.229_350 * d);
        let longitude = mean_longitude + rad(6.289 * anomaly.sin());
        let latitude = rad(5.128 * node.sin());
        let e = rad(23.4397);
        let right_ascension = (longitude.sin() * e.cos() - latitude.tan() * e.sin()).atan2(longitude.cos());
        let declination = (latitude.sin() * e.cos() + latitude.cos() * e.sin() * longitude.sin()).asin();
        let hour_angle = super::sidereal(place, epoch_millis) - right_ascension;
        let lat = rad(place.latitude);
        let h = super::elevation(lat, declination, hour_angle);
        let azimuth = hour_angle
            .sin()
            .atan2(hour_angle.cos() * lat.sin() - declination.tan() * lat.cos());
        (azimuth, deg(h) - 0.95 * h.cos())
    }

    /// Illuminated fraction (0 at new moon, 1 at full moon).
    #[must_use]
    pub fn illumination(epoch_millis: EpochMillis) -> f64 {
        (1.0 - (2.0 * PI * age(epoch_millis)).cos()) / 2.0
    }

    /// Phase as a fraction of the lunar cycle (0 at new moon, 0.5 at full moon). Six large corrections,
    /// such as the eccentricity of the orbits, are added to the mean elongation of the moon from the sun
    /// (Meeus, "Astronomical Algorithms", 2nd edition, chapter 48, equation 48.4). The times of full and
    /// new moon are within 45 minutes for 2026 to 2030.
    #[must_use]
    pub fn age(epoch_millis: EpochMillis) -> f64 {
        let d = days(epoch_millis);
        let elongation = 297.850_19 + 12.190_749_114 * d;
        let sun_anomaly = rad(357.529_11 + 0.985_600_28 * d);
        let moon_anomaly = rad(134.963_40 + 13.064_992_95 * d);
        let mean = rad(elongation);
        let degrees = elongation + 6.289 * moon_anomaly.sin() - 2.100 * sun_anomaly.sin()
            + 1.274 * (2.0 * mean - moon_anomaly).sin()
            + 0.658 * (2.0 * mean).sin()
            + 0.214 * (2.0 * moon_anomaly).sin()
            + 0.110 * mean.sin();
        (degrees / 360.0).rem_euclid(1.0)
    }
}

/// Relative air mass: 1 at the zenith and about 38 at the horizon (Kasten and Young 1989). Elevations are
/// clamped to −0.5° to 90°, so anything lower gives the value at −0.5°.
#[must_use]
#[expect(clippy::cast_possible_truncation, reason = "computed in f64 and returned as f32")]
pub fn air_mass(elevation: Degrees) -> f32 {
    let h = elevation.clamp(Degrees(-0.5), Degrees(90.0));
    let r = f64::from(h.0).to_radians();
    (1.0 / (r.sin() + 0.505_72 * (f64::from(h.0) + 6.079_95).powf(-1.6364))) as f32
}

/// Illuminance on level ground (lux).
pub mod sky_light {
    use koukan_util::units::Degrees;

    use super::air_mass;

    /// Starlight and airglow on a clear moonless night.
    pub const STARLIGHT: f32 = 0.002;

    /// Total illuminance for the given solar elevation, moon phase fraction and lunar elevation.
    #[must_use]
    pub fn lux(sun_elevation: Degrees, moon_age: f32, moon_elevation: Degrees) -> f32 {
        sun(sun_elevation) + moon(moon_age, moon_elevation) + STARLIGHT
    }

    /// Illuminance from the sun, including twilight. Below the horizon it falls by about 0.4 decades per
    /// degree, down to −24°. It is constant above 30°.
    #[must_use]
    pub fn sun(elevation: Degrees) -> f32 {
        let e = elevation.max(Degrees(-24.0));
        let log = if e < Degrees(0.0) {
            2.6 + 0.4 * e.0
        } else {
            2.6 + 2.4 * (e / Degrees(30.0)).min(1.0)
        };
        10.0_f32.powf(log)
    }

    /// Illuminance from the moon: a magnitude formula for the phase, times the slant of the light and the
    /// loss in thicker air. Zero when the moon is at or below the horizon.
    #[must_use]
    pub fn moon(age: f32, elevation: Degrees) -> f32 {
        if elevation <= Degrees(0.0) {
            return 0.0;
        }
        let alpha = (age - 0.5).abs() * 360.0;
        let phase = 10.0_f32.powf(-0.4 * (0.026 * alpha + 4e-9 * alpha.powf(4.0)));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "degrees are converted to radians in f64 before taking the sine"
        )]
        let slant = f64::from(elevation.0).to_radians().sin() as f32;
        0.32 * phase * slant * 10.0_f32.powf(-0.4 * 0.15 * air_mass(elevation))
    }
}

/// Colour and brightness of the moon by elevation (thicker air scatters away more of the blue light).
pub mod moon_color {
    use koukan_util::units::Degrees;

    use super::{Rgb, air_mass};

    const K_RED: f32 = 0.09;
    const K_GREEN: f32 = 0.15;
    const K_BLUE: f32 = 0.25;

    /// Colour factor of the moon at `elevation`, scaled so that red, the strongest component, is 1.
    #[must_use]
    pub fn tint(elevation: Degrees) -> Rgb {
        let extra = thicker(elevation);
        let red = through(K_RED, extra);
        Rgb::new(1.0, through(K_GREEN, extra) / red, through(K_BLUE, extra) / red)
    }

    /// Brightness factor of the moon at `elevation` (1 at the zenith). The exponent 0.35 stands for the
    /// eye's adaptation to the dark.
    #[must_use]
    pub fn dimming(elevation: Degrees) -> f32 {
        (through(K_GREEN, thicker(elevation))).powf(0.35)
    }

    fn thicker(elevation: Degrees) -> f32 {
        (air_mass(elevation) - 1.0).max(0.0)
    }

    fn through(k: f32, extra: f32) -> f32 {
        10.0_f32.powf(-0.4 * k * extra)
    }
}

/// White balance in the CIECAT16 colour space. It can be applied to a colour or undone.
///
/// Derived from `whiteBalance` in Google Filament (`filament/src/details/ColorGrading.cpp`; Copyright (C) The
/// Android Open Source Project), licensed under the Apache License 2.0. Rewritten in Rust with `f64`, and changed:
/// it works from linear sRGB and back, has no tint, and can be undone or solved for the temperature. See
/// `THIRD_PARTY_NOTICES.md` at the root of the repository.
pub mod white_balance {
    use super::Rgb;

    const D65_X: f64 = 0.31271;
    const D65_Y: f64 = 0.32902;
    const COOL_STEP: f64 = 0.0214;
    const WARM_STEP: f64 = 0.066;
    const RGB_TO_XYZ: [f64; 9] = [
        0.412_456_4,
        0.357_576_1,
        0.180_437_5,
        0.212_672_9,
        0.715_152_2,
        0.072_175_0,
        0.019_333_9,
        0.119_192_0,
        0.950_304_1,
    ];
    const XYZ_TO_LMS: [f64; 9] = [
        0.401_288, 0.650_173, -0.051_461, -0.250_268, 1.204_414, 0.045_854, -0.002_079, 0.048_952, 0.953_127,
    ];

    /// Applies the white balance `temperature` (−1 to 1, negative is bluer) to `c`.
    ///
    /// A `temperature` outside −1 to 1 is not clamped, here and in [`undo`]. Keep it inside: far outside, the colour is
    /// meaningless. A channel of a saturated colour can become negative even inside.
    #[must_use]
    pub fn apply(c: Rgb, temperature: f32) -> Rgb {
        transform(c, gains(temperature), true)
    }

    /// The colour that becomes `c` when the white balance `temperature` is applied.
    #[must_use]
    pub fn undo(c: Rgb, temperature: f32) -> Rgb {
        transform(c, gains(temperature), false)
    }

    /// The temperature (clamped to −1 to 1) that turns light of colour `c` (linear sRGB) into white:
    /// positive for bluish light, negative for reddish light. Black gives 1.
    ///
    /// It gives white only for the colours of daylight between the two ends: with [`apply`], the channels then
    /// differ by less than 0.1%, as they do for white (1, 1, 1). Only the chromaticity x is used, because the
    /// adjustment moves along the daylight locus, so a green or a purple tint stays. Light beyond an end keeps
    /// the rest of its tint, such as the red of a low sun.
    #[must_use]
    pub fn temperature_of(c: Rgb) -> f32 {
        // The weights in the sum of X, Y and Z are the column sums of RGB_TO_XYZ
        let x = 0.412_456_4 * c.r + 0.357_576_1 * c.g + 0.180_437_5 * c.b;
        let sum = 0.644_463_2 * c.r + 1.191_920_3 * c.g + 1.202_916_6 * c.b;
        let x = x / sum.max(1e-9);
        // x of white (1, 1, 1), which is D65. It uses the same weights so that white gives exactly 0
        let d65 = 0.950_47_f32 / 3.039_300_1;
        let k = (d65 - x) / if x > d65 { 0.0214 } else { 0.066 };
        k.clamp(-1.0, 1.0)
    }

    fn gains(temperature: f32) -> [f64; 3] {
        let k = f64::from(temperature);
        let x = D65_X - k * if k < 0.0 { COOL_STEP } else { WARM_STEP };
        let y = 2.87 * x - 3.0 * x * x - 0.275;
        let white = mul(&XYZ_TO_LMS, [x / y, 1.0, (1.0 - x - y) / y]);
        let d65 = mul(&XYZ_TO_LMS, [D65_X / D65_Y, 1.0, (1.0 - D65_X - D65_Y) / D65_Y]);
        [d65[0] / white[0], d65[1] / white[1], d65[2] / white[2]]
    }

    #[expect(clippy::cast_possible_truncation, reason = "computed in f64 and returned as f32")]
    fn transform(c: Rgb, gains: [f64; 3], forward: bool) -> Rgb {
        let l = mul(
            &XYZ_TO_LMS,
            mul(&RGB_TO_XYZ, [f64::from(c.r), f64::from(c.g), f64::from(c.b)]),
        );
        let adapted: [f64; 3] = std::array::from_fn(|i| if forward { l[i] * gains[i] } else { l[i] / gains[i] });
        let out = mul(&inverse(&RGB_TO_XYZ), mul(&inverse(&XYZ_TO_LMS), adapted));
        Rgb::new(out[0] as f32, out[1] as f32, out[2] as f32)
    }

    fn mul(m: &[f64; 9], v: [f64; 3]) -> [f64; 3] {
        std::array::from_fn(|r| m[r * 3] * v[0] + m[r * 3 + 1] * v[1] + m[r * 3 + 2] * v[2])
    }

    // Inverse of a 3x3 matrix (cofactors found by cyclic shifts of the rows and columns)
    fn inverse(m: &[f64; 9]) -> [f64; 9] {
        let at = |r: usize, c: usize| m[(r % 3) * 3 + c % 3];
        let cofactor = |r: usize, c: usize| at(r + 1, c + 1) * at(r + 2, c + 2) - at(r + 1, c + 2) * at(r + 2, c + 1);
        let det: f64 = (0..3).map(|c| at(0, c) * cofactor(0, c)).sum();
        std::array::from_fn(|i| cofactor(i % 3, i / 3) / det)
    }
}
