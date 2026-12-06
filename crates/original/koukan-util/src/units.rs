//! 単位の型。度とラジアン・方角を取り違えると、コンパイルで止まる。
//!
//! 中身は `f32`(天体と暦の式の中だけ `f64` の `Degrees64`・`Radians64`)。型の演算子は中の数の計算と同じ順に計算するので、
//! 数のまま書いた式と答えのビットが変わらない(`a * k` と `k * a` は別の演算子にしてある)。
//!
//! - 同じ単位どうしの足し引き・符号の反転、数との掛け割り、同じ単位どうしの割り算(単位のない数になる)
//! - 角度の三角関数は角度の型のメソッド(`Degrees::sin` は `to_radians().sin()` と同じ計算)
//! - 方角 [`Bearing`] は北から時計回りの度(0 以上 360 未満に折り返す)
//! - 長さ [`Meters`]・[`Km`]・[`Cm`]、速さ [`MetersPerSecond`](速さ × 時間 = 長さ)、温度 [`Celsius`]
//! - 時刻 [`EpochMillis`](UTC のミリ秒)と時間の長さ [`Millis`]。時刻どうしの差は長さ、時刻に長さを足すと時刻
//! - 0〜1 の割合 [`Share`](作るときに 0〜1 へ丸める。割合どうしの掛け算・残り・2 つの値の間)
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

/// 中身の数 `$f` を持つ単位の型 `$name` と、その演算子を作る。
macro_rules! unit {
    ($(#[$meta:meta])* $name:ident($f:ty), $suffix:literal) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
        #[repr(transparent)]
        pub struct $name(pub $f);

        impl $name {
            /// 0。
            pub const ZERO: Self = Self(0.0);

            /// 絶対値。
            #[must_use]
            pub fn abs(self) -> Self {
                Self(self.0.abs())
            }

            /// 小さいほう。
            #[must_use]
            pub fn min(self, other: Self) -> Self {
                Self(self.0.min(other.0))
            }

            /// 大きいほう。
            #[must_use]
            pub fn max(self, other: Self) -> Self {
                Self(self.0.max(other.0))
            }

            /// `low` 以上 `high` 以下に収める。
            #[must_use]
            pub fn clamp(self, low: Self, high: Self) -> Self {
                Self(self.0.clamp(low.0, high.0))
            }

            /// 有限の数か(NaN・無限でない)。
            #[must_use]
            pub fn is_finite(self) -> bool {
                self.0.is_finite()
            }
        }

        /// 中の数の書き方(幅・桁)のまま、後ろに単位を付ける。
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

        /// 同じ単位どうしの割り算は、単位のない数。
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

/// 度の角度とラジアンの角度の組 `$deg`・`$rad`(中身 `$f`)に、行き来と三角関数を足す。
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
            /// ラジアンに(`From` と同じ)。
            #[must_use]
            pub fn to_radians(self) -> $rad {
                self.into()
            }

            /// 正弦。
            #[must_use]
            pub fn sin(self) -> $f {
                self.0.to_radians().sin()
            }

            /// 余弦。
            #[must_use]
            pub fn cos(self) -> $f {
                self.0.to_radians().cos()
            }

            /// 正接。
            #[must_use]
            pub fn tan(self) -> $f {
                self.0.to_radians().tan()
            }
        }

        impl $rad {
            /// 度に(`From` と同じ)。
            #[must_use]
            pub fn to_degrees(self) -> $deg {
                self.into()
            }

            /// 正弦。
            #[must_use]
            pub fn sin(self) -> $f {
                self.0.sin()
            }

            /// 余弦。
            #[must_use]
            pub fn cos(self) -> $f {
                self.0.cos()
            }

            /// 正接。
            #[must_use]
            pub fn tan(self) -> $f {
                self.0.tan()
            }

            /// 正弦と余弦。
            #[must_use]
            pub fn sin_cos(self) -> ($f, $f) {
                self.0.sin_cos()
            }

            /// 正弦が `v` の角度。
            #[must_use]
            pub fn asin(v: $f) -> Self {
                Self(v.asin())
            }

            /// 余弦が `v` の角度。
            #[must_use]
            pub fn acos(v: $f) -> Self {
                Self(v.acos())
            }

            /// 点 (`x`, `y`) の向き(`y.atan2(x)` と同じ)。
            #[must_use]
            pub fn atan2(y: $f, x: $f) -> Self {
                Self(y.atan2(x))
            }
        }
    };
}

unit! {
    /// 経った時間の秒。
    Seconds(f32), " s"
}
unit! {
    /// 度の角度。
    Degrees(f32), "°"
}
unit! {
    /// ラジアンの角度。
    Radians(f32), " rad"
}
unit! {
    /// 度の角度(`f64`。天体と暦の式の中だけ)。
    Degrees64(f64), "°"
}
unit! {
    /// ラジアンの角度(`f64`。天体と暦の式の中だけ)。
    Radians64(f64), " rad"
}
unit! {
    /// 長さ(m)。
    Meters(f32), " m"
}
unit! {
    /// 長さ(km)。見通しの距離など。
    Km(f32), " km"
}
unit! {
    /// 長さ(cm)。小さな生き物の大きさなど。
    Cm(f32), " cm"
}
unit! {
    /// 速さ(m/秒)。風の速さなど。
    MetersPerSecond(f32), " m/s"
}
unit! {
    /// 温度(℃)。気温・露点・水温。
    Celsius(f32), " °C"
}
angle!(Degrees, Radians, f32);
angle!(Degrees64, Radians64, f64);

impl Degrees64 {
    /// `f32` の度に(言葉の型の境目で)。
    #[must_use]
    #[expect(clippy::cast_possible_truncation, reason = "角度は f32 で足りる")]
    pub fn to_f32(self) -> Degrees {
        Degrees(self.0 as f32)
    }
}

impl Radians64 {
    /// `f32` のラジアンに(言葉の型の境目で)。
    #[must_use]
    #[expect(clippy::cast_possible_truncation, reason = "角度は f32 で足りる")]
    pub fn to_f32(self) -> Radians {
        Radians(self.0 as f32)
    }
}

impl From<Meters> for Cm {
    fn from(m: Meters) -> Self {
        Self(m.0 * 100.0)
    }
}

/// 速さ × 時間は長さ。
impl Mul<Seconds> for MetersPerSecond {
    type Output = Meters;
    fn mul(self, rhs: Seconds) -> Meters {
        Meters(self.0 * rhs.0)
    }
}

/// 時間 × 速さは長さ。
impl Mul<MetersPerSecond> for Seconds {
    type Output = Meters;
    fn mul(self, rhs: MetersPerSecond) -> Meters {
        Meters(self.0 * rhs.0)
    }
}

/// 長さ ÷ 時間は速さ。
impl Div<Seconds> for Meters {
    type Output = MetersPerSecond;
    fn div(self, rhs: Seconds) -> MetersPerSecond {
        MetersPerSecond(self.0 / rhs.0)
    }
}

/// 長さ ÷ 速さは時間。
impl Div<MetersPerSecond> for Meters {
    type Output = Seconds;
    fn div(self, rhs: MetersPerSecond) -> Seconds {
        Seconds(self.0 / rhs.0)
    }
}

impl Celsius {
    /// 絶対温度(K)の数。気体の式に入れるとき。
    #[must_use]
    pub fn kelvin(self) -> f32 {
        self.0 + 273.15
    }
}

/// 時刻: UNIX エポック(1970-01-01 00:00 UTC)からのミリ秒。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct EpochMillis(pub i64);

/// 時間の長さ: ミリ秒。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Millis(pub i64);

impl Millis {
    /// 0。
    pub const ZERO: Self = Self(0);
    /// 1 秒。
    pub const SECOND: Self = Self(1000);
    /// 1 分。
    pub const MINUTE: Self = Self(60_000);
    /// 1 時間。
    pub const HOUR: Self = Self(3_600_000);
    /// 1 日。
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

/// 長さどうしの割り算は、いくつ入るかの数(整数の割り算。端は捨てる)。
impl Div for Millis {
    type Output = i64;
    fn div(self, rhs: Self) -> i64 {
        self.0 / rhs.0
    }
}

/// 長さを長さで割った余り。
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

/// その日の時計の時刻: 0 時からの分(0 以上 1440 未満)。時間の長さ([`Millis`]・[`Seconds`])とは別の型。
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
    /// 1 日の分。
    pub const DAY_MINUTES: u32 = 1440;
    /// 0 時。
    pub const MIDNIGHT: Self = Self(0);
    /// 12 時。
    pub const NOON: Self = Self(720);

    /// 0 時からの分 `minutes` の時刻(1 日を越えた分は折り返す)。
    #[must_use]
    pub const fn new(minutes: u32) -> Self {
        // (1440 未満なので u16 に収まる)
        Self((minutes % Self::DAY_MINUTES) as u16)
    }

    /// `hour` 時 `minute` 分(1 日を越えた分は折り返す)。
    #[must_use]
    pub const fn hm(hour: u32, minute: u32) -> Self {
        Self::new(hour * 60 + minute)
    }

    /// その日の 0 時からのミリ秒 `millis` の時刻(分の端数は切り捨て。負の数は前の日から数える)。
    #[must_use]
    pub fn of_day_millis(millis: i64) -> Self {
        Self::new(u32::try_from(millis.rem_euclid(86_400_000) / 60_000).unwrap_or(0))
    }

    /// 0 時からの分(0〜1439)。
    #[must_use]
    pub const fn minutes(self) -> u32 {
        self.0 as u32
    }

    /// 時(0〜23)。
    #[must_use]
    pub const fn hour(self) -> u32 {
        self.minutes() / 60
    }

    /// 分(0〜59)。
    #[must_use]
    pub const fn minute(self) -> u32 {
        self.minutes() % 60
    }

    /// 時の小数(0 以上 24 未満。0 時からの分 ÷ 60)。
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

/// 方角: 北から時計回りの度(北 0・東 90・南 180・西 270)。いつも 0 以上 360 未満。
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Bearing(Degrees);

impl Bearing {
    /// 北。
    pub const NORTH: Self = Self(Degrees(0.0));
    /// 東。
    pub const EAST: Self = Self(Degrees(90.0));
    /// 南。
    pub const SOUTH: Self = Self(Degrees(180.0));
    /// 西。
    pub const WEST: Self = Self(Degrees(270.0));

    /// 北から時計回りの度 `d` の方角(0〜360 に折り返す)。
    #[must_use]
    pub fn new(d: Degrees) -> Self {
        let r = d.0.rem_euclid(360.0);
        // (−0.000001 の折り返しは 360 に丸まるので 0 に)
        Self(Degrees(if r >= 360.0 { 0.0 } else { r }))
    }

    /// 北から時計回りの度 `d`(0 以上 360 未満で書く)の方角。定数を書くため(範囲の外は組み立てで止まる)。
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
    /// `d` が 0 以上 360 未満でないとき(定数なら組み立てで止まる)。
    #[must_use]
    pub const fn exactly(d: Degrees) -> Self {
        assert!(d.0 >= 0.0 && d.0 < 360.0, "方角は 0 以上 360 未満で書く");
        Self(d)
    }

    /// 北から時計回りの度(0 以上 360 未満)。
    #[must_use]
    pub const fn degrees(self) -> Degrees {
        self.0
    }

    /// 反対の方角(風の「吹いてくる方角」と「吹いていく方角」など)。
    #[must_use]
    pub fn opposite(self) -> Self {
        Self::new(self.0 + Degrees(180.0))
    }

    /// `self` から `to` へ、時計回りを正にいちばん近い向きで回る角度(−180 より大きく 180 以下)。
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

/// 0〜1 の割合(雲の量・霞・透け具合・強さなど)。いつも 0 以上 1 以下。
///
/// 作るときに 0〜1 へ丸める([`Share::new`])。足し引きは 1 を超えうるので持たせない(要るときは [`Share::get`] で数にして計算し、
/// [`Share::new`] で戻す)。割合どうしの掛け算・残り([`Share::rest`])・2 つの値の間([`Share::mix`])・単位の型や数に掛けるのは
/// 型のまま。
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
    /// 0(ない)。
    pub const NONE: Self = Self(0.0);
    /// 1(すべて)。
    pub const FULL: Self = Self(1.0);

    /// 割合 `x`。0 より小さければ 0、1 より大きければ 1、NaN は 0 にする。
    #[must_use]
    pub fn new(x: f32) -> Self {
        Self(if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) })
    }

    /// 割合 `x`(0 以上 1 以下で書く)。定数を書くため(範囲の外は組み立てで止まる)。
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
    /// `x` が 0 以上 1 以下でないとき(定数なら組み立てで止まる)。
    #[must_use]
    pub const fn exactly(x: f32) -> Self {
        assert!(x >= 0.0 && x <= 1.0, "割合は 0 以上 1 以下で書く");
        Self(x)
    }

    /// `x` が `from` から `to` へ進むにつれて、なめらかに 0 → 1(GLSL・WGSL の `smoothstep` と同じ)。
    /// 単位の型(度など)でも、`f32` でも使える(3 つは同じ単位)。
    #[must_use]
    pub fn smoothstep<T>(from: T, to: T, x: T) -> Self
    where
        T: Copy + Sub<Output = T> + Div<Output = f32>,
    {
        let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
        // (0〜1 のどの f32 でも、丸めで 1 を超えず負にもならない。すべての値で確かめた)
        Self(t * t * (3.0 - 2.0 * t))
    }

    /// 中の数(0 以上 1 以下)。
    #[must_use]
    pub const fn get(self) -> f32 {
        self.0
    }

    /// 残り(1 − 割合)。
    #[must_use]
    pub fn rest(self) -> Self {
        Self(1.0 - self.0)
    }

    /// `from` から `to` へ、割合だけ進んだ値(`from × (1 − 割合) + to × 割合`)。
    #[must_use]
    pub fn mix<T>(self, from: T, to: T) -> T
    where
        T: Mul<f32, Output = T> + Add<Output = T>,
    {
        from * (1.0 - self.0) + to * self.0
    }

    /// 小さいほう。
    #[must_use]
    pub fn min(self, other: Self) -> Self {
        Self(self.0.min(other.0))
    }

    /// 大きいほう。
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

/// 割合どうしの掛け算(重なり)は割合。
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

/// 単位の型 `$name`(中身 `f32`)に割合を掛ける。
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
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn finite() -> impl Strategy<Value = f32> {
        -1.0e4_f32..1.0e4
    }

    // 密度: 一様な範囲から引くだけで、分けて数える入力の種類がない
    // 密度: 一様な範囲から引くだけで、分けて数える入力の種類がない
    proptest! {
        /// 割合はどう作っても 0 以上 1 以下で、計算しても外に出ない。
        #[test]
        fn shares_stay_between_zero_and_one(a in -2.0f32..3.0, b in -2.0f32..3.0, x in finite(), y in finite()) {
            let inside = |s: Share| (0.0..=1.0).contains(&s.get());
            let (p, q) = (Share::new(a), Share::new(b));
            prop_assert!(inside(p) && inside(q));
            prop_assert!(inside(p * q) && inside(p.rest()) && inside(p.min(q)) && inside(p.max(q)));
            prop_assert!(inside(Share::smoothstep(x, y, a)));
            prop_assert!(inside(Share::new(f32::NAN)));
        }

        /// 割合の計算は、数のまま書いた式と同じビット(範囲の中なら作っても変わらない)。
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
        /// 型の演算子は、数のまま書いた式と同じビット。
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

        /// 方角はいつも 0 以上 360 未満で、360 度ずらしても同じ向き。
        #[test]
        fn a_bearing_stays_within_a_turn(a in finite()) {
            let b = Bearing::new(Degrees(a)).degrees().0;
            prop_assert!((0.0..360.0).contains(&b), "{a} → {b}");
            let c = Bearing::new(Degrees(a + 360.0)).degrees().0;
            prop_assert!((b - c).abs() < 1e-2 || (b - c).abs() > 359.98, "{b} {c}");
        }

        /// 回る角度は −180 より大きく 180 以下で、回った先が行き先。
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

    #[test]
    fn opposite_bearings() {
        assert_eq!(Bearing::NORTH.opposite(), Bearing::SOUTH);
        assert_eq!(Bearing::WEST.opposite(), Bearing::EAST);
        assert_eq!(Bearing::new(Degrees(-0.0)).degrees().0, 0.0);
    }
}
