//! Unit types. Mixing up degrees, radians and bearings is a compile error.
//!
//! The values are `f32` (`f64` only in `Degrees64` and `Radians64`, for astronomical and
//! calendar formulas). The operators compute in the same order as the same expression on plain
//! numbers, so the bits of the result do not change (`a * k` and `k * a` are separate operators).
//!
//! - Values of one unit add, subtract and negate; multiply and divide by numbers; and divide by
//!   each other, giving a plain number
//! - The trigonometric functions are methods of the angle types (`Degrees::sin` computes
//!   `to_radians().sin()`)
//! - [`Bearing`] is in degrees clockwise from north; a finite angle is wrapped to at least 0 and
//!   below 360
//! - Lengths [`Meters`], [`Km`], [`Cm`]; speed [`MetersPerSecond`] (speed × time = length);
//!   temperature [`Celsius`]
//! - Instants [`EpochMillis`] (milliseconds, UTC) and durations [`Millis`]: the difference of two
//!   instants is a duration, and an instant plus a duration is an instant
//! - [`Share`], a fraction from 0 to 1 (clamped when it is made), with products, the remainder
//!   and the value between two others
//!
//! ```
//! use koukan_util::units::{Bearing, Degrees, Radians};
//!
//! let a = Degrees(30.0);
//! assert_eq!((a + a).0, 60.0);
//! assert_eq!(a.sin(), 30.0_f32.to_radians().sin());
//! assert_eq!(Radians::from(a).0, 30.0_f32.to_radians());
//! assert_eq!(Bearing::new(Degrees(-90.0)).degrees().0, 270.0);
//! ```

use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

/// Defines the unit type `$name` holding a `$f`, and its operators.
macro_rules! unit {
    ($(#[$meta:meta])* $name:ident($f:ty), $suffix:literal) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
        #[repr(transparent)]
        pub struct $name(pub $f);

        impl $name {
            /// Zero.
            pub const ZERO: Self = Self(0.0);

            /// The absolute value.
            #[must_use]
            pub fn abs(self) -> Self {
                Self(self.0.abs())
            }

            /// The smaller of the two.
            #[must_use]
            pub fn min(self, other: Self) -> Self {
                Self(self.0.min(other.0))
            }

            /// The larger of the two.
            #[must_use]
            pub fn max(self, other: Self) -> Self {
                Self(self.0.max(other.0))
            }

            /// Restricts the value to `low` to `high`.
            #[must_use]
            pub fn clamp(self, low: Self, high: Self) -> Self {
                Self(self.0.clamp(low.0, high.0))
            }

            /// Whether the value is finite (neither NaN nor infinite).
            #[must_use]
            pub fn is_finite(self) -> bool {
                self.0.is_finite()
            }
        }

        /// Formats the number with the given width and precision, followed by the unit.
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Display::fmt(&self.0, f)?;
                f.write_str($suffix)
            }
        }

        impl Add for $name {
            type Output = Self;
            fn add(self, rhs: Self) -> Self {
                Self(self.0 + rhs.0)
            }
        }

        impl Sub for $name {
            type Output = Self;
            fn sub(self, rhs: Self) -> Self {
                Self(self.0 - rhs.0)
            }
        }

        impl Neg for $name {
            type Output = Self;
            fn neg(self) -> Self {
                Self(-self.0)
            }
        }

        impl Mul<$f> for $name {
            type Output = Self;
            fn mul(self, rhs: $f) -> Self {
                Self(self.0 * rhs)
            }
        }

        impl Mul<$name> for $f {
            type Output = $name;
            fn mul(self, rhs: $name) -> $name {
                $name(self * rhs.0)
            }
        }

        impl Div<$f> for $name {
            type Output = Self;
            fn div(self, rhs: $f) -> Self {
                Self(self.0 / rhs)
            }
        }

        /// Dividing by a value of the same unit gives a plain number.
        impl Div for $name {
            type Output = $f;
            fn div(self, rhs: Self) -> $f {
                self.0 / rhs.0
            }
        }

        impl AddAssign for $name {
            fn add_assign(&mut self, rhs: Self) {
                self.0 += rhs.0;
            }
        }

        impl SubAssign for $name {
            fn sub_assign(&mut self, rhs: Self) {
                self.0 -= rhs.0;
            }
        }

        impl MulAssign<$f> for $name {
            fn mul_assign(&mut self, rhs: $f) {
                self.0 *= rhs;
            }
        }

        impl DivAssign<$f> for $name {
            fn div_assign(&mut self, rhs: $f) {
                self.0 /= rhs;
            }
        }
    };
}

/// Adds conversions and trigonometric functions to the pair `$deg`, `$rad` (holding `$f`).
macro_rules! angle {
    ($deg:ident, $rad:ident, $f:ty) => {
        impl From<$deg> for $rad {
            fn from(d: $deg) -> Self {
                Self(d.0.to_radians())
            }
        }

        impl From<$rad> for $deg {
            fn from(r: $rad) -> Self {
                Self(r.0.to_degrees())
            }
        }

        impl $deg {
            /// In radians (the same as `From`).
            #[must_use]
            pub fn to_radians(self) -> $rad {
                self.into()
            }

            /// The sine.
            #[must_use]
            pub fn sin(self) -> $f {
                self.0.to_radians().sin()
            }

            /// The cosine.
            #[must_use]
            pub fn cos(self) -> $f {
                self.0.to_radians().cos()
            }

            /// The tangent.
            #[must_use]
            pub fn tan(self) -> $f {
                self.0.to_radians().tan()
            }
        }

        impl $rad {
            /// In degrees (the same as `From`).
            #[must_use]
            pub fn to_degrees(self) -> $deg {
                self.into()
            }

            /// The sine.
            #[must_use]
            pub fn sin(self) -> $f {
                self.0.sin()
            }

            /// The cosine.
            #[must_use]
            pub fn cos(self) -> $f {
                self.0.cos()
            }

            /// The tangent.
            #[must_use]
            pub fn tan(self) -> $f {
                self.0.tan()
            }

            /// The sine and the cosine.
            #[must_use]
            pub fn sin_cos(self) -> ($f, $f) {
                self.0.sin_cos()
            }

            /// The angle whose sine is `v`.
            #[must_use]
            pub fn asin(v: $f) -> Self {
                Self(v.asin())
            }

            /// The angle whose cosine is `v`.
            #[must_use]
            pub fn acos(v: $f) -> Self {
                Self(v.acos())
            }

            /// The direction of the point (`x`, `y`) (the same as `y.atan2(x)`).
            #[must_use]
            pub fn atan2(y: $f, x: $f) -> Self {
                Self(y.atan2(x))
            }
        }
    };
}

unit! {
    /// Elapsed time in seconds.
    Seconds(f32), " s"
}
unit! {
    /// An angle in degrees.
    Degrees(f32), "°"
}
unit! {
    /// An angle in radians.
    Radians(f32), " rad"
}
unit! {
    /// An angle in degrees (`f64`, for astronomical and calendar formulas).
    Degrees64(f64), "°"
}
unit! {
    /// An angle in radians (`f64`, for astronomical and calendar formulas).
    Radians64(f64), " rad"
}
unit! {
    /// A length in metres.
    Meters(f32), " m"
}
unit! {
    /// A length in kilometres.
    Km(f32), " km"
}
unit! {
    /// A length in centimetres.
    Cm(f32), " cm"
}
unit! {
    /// A speed in metres per second.
    MetersPerSecond(f32), " m/s"
}
unit! {
    /// A temperature in degrees Celsius.
    Celsius(f32), " °C"
}
angle!(Degrees, Radians, f32);
angle!(Degrees64, Radians64, f64);

impl Degrees64 {
    /// As `f32` degrees.
    #[must_use]
    #[expect(clippy::cast_possible_truncation, reason = "an f32 is precise enough for an angle")]
    pub fn to_f32(self) -> Degrees {
        Degrees(self.0 as f32)
    }
}

impl Radians64 {
    /// As `f32` radians.
    #[must_use]
    #[expect(clippy::cast_possible_truncation, reason = "an f32 is precise enough for an angle")]
    pub fn to_f32(self) -> Radians {
        Radians(self.0 as f32)
    }
}

impl From<Meters> for Cm {
    fn from(m: Meters) -> Self {
        Self(m.0 * 100.0)
    }
}

/// Speed × time is a length.
impl Mul<Seconds> for MetersPerSecond {
    type Output = Meters;
    fn mul(self, rhs: Seconds) -> Meters {
        Meters(self.0 * rhs.0)
    }
}

/// Time × speed is a length.
impl Mul<MetersPerSecond> for Seconds {
    type Output = Meters;
    fn mul(self, rhs: MetersPerSecond) -> Meters {
        Meters(self.0 * rhs.0)
    }
}

/// Length ÷ time is a speed.
impl Div<Seconds> for Meters {
    type Output = MetersPerSecond;
    fn div(self, rhs: Seconds) -> MetersPerSecond {
        MetersPerSecond(self.0 / rhs.0)
    }
}

/// Length ÷ speed is a time.
impl Div<MetersPerSecond> for Meters {
    type Output = Seconds;
    fn div(self, rhs: MetersPerSecond) -> Seconds {
        Seconds(self.0 / rhs.0)
    }
}

impl Celsius {
    /// The absolute temperature in kelvins, as a plain number.
    #[must_use]
    pub fn kelvin(self) -> f32 {
        self.0 + 273.15
    }
}

/// An instant: milliseconds since the Unix epoch (1970-01-01 00:00 UTC).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct EpochMillis(pub i64);

/// A duration in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Millis(pub i64);

impl Millis {
    /// Zero.
    pub const ZERO: Self = Self(0);
    /// One second.
    pub const SECOND: Self = Self(1000);
    /// One minute.
    pub const MINUTE: Self = Self(60_000);
    /// One hour.
    pub const HOUR: Self = Self(3_600_000);
    /// One day.
    pub const DAY: Self = Self(86_400_000);
}

impl Sub for EpochMillis {
    type Output = Millis;
    fn sub(self, rhs: Self) -> Millis {
        Millis(self.0 - rhs.0)
    }
}

impl Add<Millis> for EpochMillis {
    type Output = Self;
    fn add(self, rhs: Millis) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl Sub<Millis> for EpochMillis {
    type Output = Self;
    fn sub(self, rhs: Millis) -> Self {
        Self(self.0 - rhs.0)
    }
}

impl AddAssign<Millis> for EpochMillis {
    fn add_assign(&mut self, rhs: Millis) {
        self.0 += rhs.0;
    }
}

impl Add for Millis {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0 + rhs.0)
    }
}

impl Sub for Millis {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0)
    }
}

impl Mul<i64> for Millis {
    type Output = Self;
    fn mul(self, rhs: i64) -> Self {
        Self(self.0 * rhs)
    }
}

/// How many times one duration fits in another (integer division, rounding toward zero).
impl Div for Millis {
    type Output = i64;
    fn div(self, rhs: Self) -> i64 {
        self.0 / rhs.0
    }
}

/// The remainder of dividing one duration by another.
impl std::ops::Rem for Millis {
    type Output = Self;
    fn rem(self, rhs: Self) -> Self {
        Self(self.0 % rhs.0)
    }
}

impl Div<i64> for Millis {
    type Output = Self;
    fn div(self, rhs: i64) -> Self {
        Self(self.0 / rhs)
    }
}

impl Neg for Millis {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0)
    }
}

impl Mul<Millis> for i64 {
    type Output = Millis;
    fn mul(self, rhs: Millis) -> Millis {
        Millis(self * rhs.0)
    }
}

impl std::fmt::Display for EpochMillis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)?;
        f.write_str(" ms (UTC)")
    }
}

impl std::fmt::Display for Millis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)?;
        f.write_str(" ms")
    }
}

/// A time of day: minutes since midnight (0 to 1439). Not a duration ([`Millis`], [`Seconds`]).
///
/// ```
/// use koukan_util::units::ClockTime;
///
/// let t = ClockTime::hm(17, 30);
/// assert_eq!((t.hour(), t.minute(), t.minutes()), (17, 30, 1050));
/// assert_eq!(t.hours(), 17.5);
/// assert_eq!(ClockTime::new(1440 + 5), ClockTime::hm(0, 5));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockTime(u16);

impl ClockTime {
    /// The minutes in a day.
    pub const DAY_MINUTES: u32 = 1440;
    /// Midnight.
    pub const MIDNIGHT: Self = Self(0);
    /// Noon.
    pub const NOON: Self = Self(720);

    /// The time `minutes` after midnight, wrapping at the end of the day.
    #[must_use]
    pub const fn new(minutes: u32) -> Self {
        // (below 1440, so it fits in a u16)
        Self((minutes % Self::DAY_MINUTES) as u16)
    }

    /// The time `hour`:`minute`, wrapping at the end of the day.
    #[must_use]
    pub const fn hm(hour: u32, minute: u32) -> Self {
        Self::new(hour * 60 + minute)
    }

    /// The time `millis` milliseconds after midnight, rounded down to the minute; negative values
    /// count back into the previous day.
    #[must_use]
    pub fn of_day_millis(millis: i64) -> Self {
        Self::new(u32::try_from(millis.rem_euclid(86_400_000) / 60_000).unwrap_or(0))
    }

    /// Minutes since midnight (0 to 1439).
    #[must_use]
    pub const fn minutes(self) -> u32 {
        self.0 as u32
    }

    /// The hour (0 to 23).
    #[must_use]
    pub const fn hour(self) -> u32 {
        self.minutes() / 60
    }

    /// The minute (0 to 59).
    #[must_use]
    pub const fn minute(self) -> u32 {
        self.minutes() % 60
    }

    /// The time in hours with a fraction (at least 0, below 24).
    #[must_use]
    pub fn hours(self) -> f32 {
        f32::from(self.0) / 60.0
    }
}

impl std::fmt::Display for ClockTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.hour(), self.minute())
    }
}

/// A bearing: degrees clockwise from north (north 0, east 90, south 180, west 270). At
/// least 0 and below 360, except that an infinite or NaN angle gives a NaN bearing.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Bearing(Degrees);

impl Bearing {
    /// North.
    pub const NORTH: Self = Self(Degrees(0.0));
    /// East.
    pub const EAST: Self = Self(Degrees(90.0));
    /// South.
    pub const SOUTH: Self = Self(Degrees(180.0));
    /// West.
    pub const WEST: Self = Self(Degrees(270.0));

    /// The bearing `d` degrees clockwise from north, wrapped to a full turn.
    /// NaN if `d` is infinite or NaN.
    #[must_use]
    pub fn new(d: Degrees) -> Self {
        let r = d.0.rem_euclid(360.0);
        // (wrapping a tiny negative value rounds to 360, so it becomes 0)
        Self(Degrees(if r >= 360.0 { 0.0 } else { r }))
    }

    /// The bearing `d`, which must be at least 0 and below 360. For constants, where a value out of
    /// range is a compile error.
    ///
    /// ```
    /// use koukan_util::units::{Bearing, Degrees};
    ///
    /// const SOUTHWEST: Bearing = Bearing::exactly(Degrees(225.0));
    /// assert_eq!(SOUTHWEST, Bearing::new(Degrees(-135.0)));
    /// ```
    ///
    /// # Panics
    ///
    /// If `d` is not at least 0 and below 360 (in a constant, a compile error).
    #[must_use]
    pub const fn exactly(d: Degrees) -> Self {
        assert!(d.0 >= 0.0 && d.0 < 360.0, "a bearing must be at least 0 and below 360");
        Self(d)
    }

    /// Degrees clockwise from north (at least 0, below 360).
    #[must_use]
    pub const fn degrees(self) -> Degrees {
        self.0
    }

    /// The opposite bearing (such as where a wind blows to, from where it comes from).
    #[must_use]
    pub fn opposite(self) -> Self {
        Self::new(self.0 + Degrees(180.0))
    }

    /// The shortest turn from `self` to `to`, positive clockwise (above -180, at most 180).
    #[must_use]
    pub fn turn_to(self, to: Self) -> Degrees {
        let d = (to.0.0 - self.0.0).rem_euclid(360.0);
        Degrees(if d > 180.0 { d - 360.0 } else { d })
    }
}

impl std::fmt::Display for Bearing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

impl Add<Degrees> for Bearing {
    type Output = Self;
    fn add(self, rhs: Degrees) -> Self {
        Self::new(self.0 + rhs)
    }
}

impl Sub<Degrees> for Bearing {
    type Output = Self;
    fn sub(self, rhs: Degrees) -> Self {
        Self::new(self.0 - rhs)
    }
}

/// A fraction from 0 to 1 (an amount, a strength, an opacity, ...). Within 0 and 1, except that
/// [`Share::smoothstep`] can give NaN.
///
/// [`Share::new`] clamps to 0 to 1. There is no addition or subtraction, because the result could
/// leave the range (use [`Share::get`], compute with numbers, and return with [`Share::new`]).
/// Products of shares, the remainder ([`Share::rest`]), the value between two others
/// ([`Share::mix`]) and the product with a unit type or a number keep the type.
///
/// ```
/// use koukan_util::units::{Meters, Share};
///
/// let cloud = Share::new(0.6);
/// let thick = Share::new(0.5);
/// assert_eq!((cloud * thick).get(), 0.3);
/// assert_eq!(cloud.rest().get(), 1.0 - 0.6);
/// assert_eq!(Share::new(1.2), Share::FULL);
/// assert_eq!(Meters(10.0) * thick, Meters(5.0));
/// assert_eq!(thick.mix(2.0, 4.0), 3.0);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
#[repr(transparent)]
pub struct Share(f32);

impl Share {
    /// Nothing (0).
    pub const NONE: Self = Self(0.0);
    /// Everything (1).
    pub const FULL: Self = Self(1.0);

    /// The share `x`: 0 below 0, 1 above 1, and 0 for a NaN.
    #[must_use]
    pub fn new(x: f32) -> Self {
        Self(if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) })
    }

    /// The share `x`, which must be within 0 and 1. For constants, where a value out of range is a
    /// compile error.
    ///
    /// ```
    /// use koukan_util::units::Share;
    ///
    /// const HALF: Share = Share::exactly(0.5);
    /// assert_eq!(HALF, Share::new(0.5));
    /// ```
    ///
    /// # Panics
    ///
    /// If `x` is not within 0 and 1 (in a constant, a compile error).
    #[must_use]
    pub const fn exactly(x: f32) -> Self {
        assert!(x >= 0.0 && x <= 1.0, "a share must be within 0 and 1");
        Self(x)
    }

    /// Goes smoothly from 0 to 1 as `x` goes from `from` to `to` (the `smoothstep` of GLSL and
    /// WGSL).
    /// Takes unit types or `f32`; the three arguments have the same unit.
    ///
    /// NaN if `(x - from) / (to - from)` is NaN: for example, if an argument is NaN or if all
    /// three are equal.
    #[must_use]
    pub fn smoothstep<T>(from: T, to: T, x: T) -> Self
    where
        T: Copy + Sub<Output = T> + Div<Output = f32>,
    {
        let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
        // (rounding never takes this out of 0 to 1; checked for every f32 `t` in that range)
        Self(t * t * (3.0 - 2.0 * t))
    }

    /// The number (within 0 and 1).
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// The remainder (1 - share).
    #[must_use]
    pub fn rest(self) -> Self {
        Self(1.0 - self.0)
    }

    /// The value this share of the way from `from` to `to` (`from * (1 - share) + to * share`).
    #[must_use]
    pub fn mix<T>(self, from: T, to: T) -> T
    where
        T: Mul<f32, Output = T> + Add<Output = T>,
    {
        from * (1.0 - self.0) + to * self.0
    }

    /// The smaller of the two.
    #[must_use]
    pub fn min(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }

    /// The larger of the two.
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        Self(self.0.max(other.0))
    }
}

impl std::fmt::Display for Share {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, f)
    }
}

/// The product of two shares is a share.
impl Mul for Share {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        Self(self.0 * rhs.0)
    }
}

impl MulAssign for Share {
    fn mul_assign(&mut self, rhs: Self) {
        self.0 *= rhs.0;
    }
}

impl Mul<f32> for Share {
    type Output = f32;
    fn mul(self, rhs: f32) -> f32 {
        self.0 * rhs
    }
}

impl Mul<Share> for f32 {
    type Output = f32;
    fn mul(self, rhs: Share) -> f32 {
        self * rhs.0
    }
}

impl From<Share> for f32 {
    fn from(s: Share) -> f32 {
        s.0
    }
}

/// Multiplies the unit type `$name` (holding an `f32`) by a share.
macro_rules! scaled {
    ($($name:ident),*) => {$(
        impl Mul<Share> for $name {
            type Output = Self;
            fn mul(self, rhs: Share) -> Self {
                Self(self.0 * rhs.0)
            }
        }

        impl Mul<$name> for Share {
            type Output = $name;
            fn mul(self, rhs: $name) -> $name {
                $name(self.0 * rhs.0)
            }
        }
    )*};
}
scaled!(Seconds, Degrees, Radians, Meters, Km, Cm, MetersPerSecond, Celsius);

#[cfg(test)]
#[expect(
    clippy::float_cmp,
    clippy::manual_range_contains,
    reason = "exact values are the point of these tests"
)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn finite() -> impl Strategy<Value = f32> {
        -1.0e4_f32..1.0e4
    }

    proptest! {
        /// Shares made from these inputs are within 0 and 1, and stay there.
        #[test]
        fn shares_stay_between_zero_and_one(a in -2.0f32..3.0, b in -2.0f32..3.0, x in finite(), y in finite()) {
            let inside = |s: Share| (0.0..=1.0).contains(&s.get());
            let (p, q) = (Share::new(a), Share::new(b));
            prop_assert!(inside(p) && inside(q));
            prop_assert!(inside(p * q) && inside(p.rest()) && inside(p.min(q)) && inside(p.max(q)));
            prop_assert!(inside(Share::smoothstep(x, y, a)));
            prop_assert!(inside(Share::new(f32::NAN)));
        }

        /// Operations on shares give the bits of the same expression on plain numbers.
        #[test]
        fn share_operators_keep_the_bits(a in 0.0f32..=1.0, b in 0.0f32..=1.0, k in finite(), x in finite(), y in finite()) {
            let (p, q) = (Share::new(a), Share::new(b));
            prop_assert_eq!(p.get().to_bits(), a.to_bits());
            prop_assert_eq!((p * q).get().to_bits(), (a * b).to_bits());
            prop_assert_eq!(p.rest().get().to_bits(), (1.0 - a).to_bits());
            prop_assert_eq!((p * k).to_bits(), (a * k).to_bits());
            prop_assert_eq!((k * p).to_bits(), (k * a).to_bits());
            prop_assert_eq!((Meters(k) * p).0.to_bits(), (k * a).to_bits());
            prop_assert_eq!(p.mix(x, y).to_bits(), (x * (1.0 - a) + y * a).to_bits());
            let t = ((k - x) / (y - x)).clamp(0.0, 1.0);
            prop_assert_eq!(Share::smoothstep(x, y, k).get().to_bits(), (t * t * (3.0 - 2.0 * t)).to_bits());
        }
    }

    proptest! {
        /// The operators give the bits of the same expression on plain numbers.
        #[test]
        fn operators_keep_the_bits(a in finite(), b in finite(), k in finite()) {
            prop_assert_eq!((Degrees(a) + Degrees(b)).0.to_bits(), (a + b).to_bits());
            prop_assert_eq!((Degrees(a) - Degrees(b)).0.to_bits(), (a - b).to_bits());
            prop_assert_eq!((Degrees(a) * k).0.to_bits(), (a * k).to_bits());
            prop_assert_eq!((k * Degrees(a)).0.to_bits(), (k * a).to_bits());
            prop_assert_eq!((-Radians(a)).0.to_bits(), (-a).to_bits());
            prop_assert_eq!(Degrees(a).sin().to_bits(), a.to_radians().sin().to_bits());
            prop_assert_eq!(Degrees(a).cos().to_bits(), a.to_radians().cos().to_bits());
            prop_assert_eq!(Radians::from(Degrees(a)).0.to_bits(), a.to_radians().to_bits());
        }

        /// The bearing of a finite angle is at least 0 and below 360, and a full turn does not change it.
        #[test]
        fn a_bearing_stays_within_a_turn(a in finite()) {
            let b = Bearing::new(Degrees(a)).degrees().0;
            prop_assert!((0.0..360.0).contains(&b), "{a} → {b}");
            let c = Bearing::new(Degrees(a + 360.0)).degrees().0;
            prop_assert!((b - c).abs() < 1e-2 || (b - c).abs() > 359.98, "{b} {c}");
        }

        /// A turn is above -180 and at most 180, and lands on the target.
        #[test]
        fn a_turn_lands_on_the_target(a in 0.0_f32..360.0, b in 0.0_f32..360.0) {
            let (from, to) = (Bearing::new(Degrees(a)), Bearing::new(Degrees(b)));
            let turn = from.turn_to(to);
            prop_assert!(turn.0 > -180.0 && turn.0 <= 180.0);
            let landed = (from + turn).degrees().0;
            let gap = (landed - b).abs();
            prop_assert!(gap < 1e-3 || gap > 359.99, "{a} + {turn:?} = {landed}, not {b}");
        }
    }

    #[test]
    fn instants_and_durations() {
        let t = EpochMillis(1_000);
        assert_eq!(t + Millis::SECOND, EpochMillis(2_000));
        assert_eq!(EpochMillis(5_000) - t, Millis(4_000));
        assert_eq!(3 * Millis::MINUTE, Millis(180_000));
    }

    /// The documented cases that leave the range.
    #[test]
    fn inputs_that_give_nan() {
        let inf = f32::INFINITY;
        assert!(Share::smoothstep::<f32>(1.0, 1.0, 1.0).get().is_nan());
        assert!(Share::smoothstep::<f32>(0.0, 1.0, f32::NAN).get().is_nan());
        assert!(Share::smoothstep::<f32>(0.0, inf, inf).get().is_nan());
        assert!(Bearing::new(Degrees(f32::NAN)).degrees().0.is_nan());
        assert!(Bearing::new(Degrees(inf)).degrees().0.is_nan());
    }

    #[test]
    fn opposite_bearings() {
        assert_eq!(Bearing::NORTH.opposite(), Bearing::SOUTH);
        assert_eq!(Bearing::WEST.opposite(), Bearing::EAST);
        assert_eq!(Bearing::new(Degrees(-0.0)).degrees().0, 0.0);
    }
}
