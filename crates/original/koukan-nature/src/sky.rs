//! 空の物理: 太陽と月の位置・暦・空気の層の厚さ・地上の明るさ・月の色・晴れた空の色(空気の散乱)・光環と彩雲・反薄明・薄明の光の色・
//! 夜空の地の色・色温度の調整と sRGB、天気([`Weather`])を受け取る雲を抜ける光・濡れた地面・陽炎・蜃気楼と気温の記録(`sky`
//! から切り出したライブラリ)。どれも入力 → 出力の関数で、状態を持たない。景色(場所ごとの作風・天気の持ち方)は知らない。
//!
//! 一部の式は `f64` で計算して `f32` に戻す(固めた見本と f32 の誤差の範囲でそろえるため)。
//! 計算の順を変えると答えの最後の桁が変わる。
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
pub mod atmosphere;

pub(crate) use crate::math;

use std::f64::consts::PI;

/// 地上の天気(天気を受け取る式の入力。呼ぶ側が天気の知らせや自分の持ち方から作る)。
#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(clippy::struct_excessive_bools, reason = "別々の印(雨・雪・高さごとの雲の知らせ)")]
pub struct Weather {
    /// 太陽の高さ(地平線の下は負)。
    pub sun_elevation: Degrees,
    /// 雲の量。
    pub cloud: Share,
    /// 霧・かすみの濃さ。
    pub haze: Share,
    /// 雨が降っているか。
    pub rain: bool,
    /// 霧雨か(雨のうち、細かい粒がゆっくり落ちる)。
    pub drizzle: bool,
    /// 雨の強さ([`aerial::rain_millimetres`] で 1 時間あたりの量に戻す)。
    pub rainfall: Share,
    /// 雪が降っているか。
    pub snowing: bool,
    /// 高さごとの雲の量の知らせがあるか(なければ、霧の天気の雲は霧そのものとみなす)。
    pub layers_reported: bool,
    /// 地上の気温(℃。分からなければ None)。
    pub air_temp: Option<Celsius>,
    /// 地上の風の速さ(m/秒)。
    pub wind: MetersPerSecond,
}

/// sRGB の値(0〜1。画面・絵の具の値)を linear に(sRGB の曲線。色の空間の直し方はここ 1 つ)。
#[must_use]
pub fn srgb_to_linear(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// 色(linear の RGB、0〜1)。景色の色はどれも linear で持つ(sRGB で書いた色は [`Rgb::from_srgb`] で直す)。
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

    /// sRGB の値で書いた色を linear に。
    #[must_use]
    pub fn from_srgb(r: f32, g: f32, b: f32) -> Self {
        Self::new(srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b))
    }

    /// sRGB の色 `from` を sRGB の色 `to` に変える、linear の色に掛ける倍率(材質の色の倍率は linear の色に掛かるので、sRGB
    /// の感覚で比を作ると足りない。緑の葉を藁色にするのに赤を 2.3 倍にして、緑のままだった)。
    #[must_use]
    pub fn recolor(from: Srgb, to: Srgb) -> Self {
        let ratio = |a: f32, b: f32| srgb_to_linear(b) / srgb_to_linear(a).max(1e-4);
        Self::new(ratio(from.r, to.r), ratio(from.g, to.g), ratio(from.b, to.b))
    }

    /// `other` へ `t` だけ寄せた色。
    #[must_use]
    pub fn mix(self, other: Self, t: f32) -> Self {
        Self::new(
            self.r + (other.r - self.r) * t,
            self.g + (other.g - self.g) * t,
            self.b + (other.b - self.b) * t,
        )
    }

    /// 輝度(Rec.709 の重み)。
    #[must_use]
    pub fn luma(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    /// 明るさを `k` 倍にした色。
    #[must_use]
    pub fn scale(self, k: f32) -> Self {
        Self::new(self.r * k, self.g * k, self.b * k)
    }

    /// 色ごとに `other` を掛けた色(光の色 × 色の倍)。
    #[must_use]
    pub fn times(self, other: Self) -> Self {
        Self::new(self.r * other.r, self.g * other.g, self.b * other.b)
    }

    /// 赤・緑・青の並び(GPU に渡す形・色ごとの表)。
    #[must_use]
    pub const fn to_array(self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }

    /// 赤・緑・青の並びから。
    #[must_use]
    pub const fn from_array([r, g, b]: [f32; 3]) -> Self {
        Self::new(r, g, b)
    }

    /// 色ごとに `f` を通した色。
    #[must_use]
    pub fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Self::new(f(self.r), f(self.g), f(self.b))
    }

    /// 4 つ目に `w` を足した並び(GPU の vec4 に詰める形)。
    #[must_use]
    pub const fn extend(self, w: f32) -> [f32; 4] {
        [self.r, self.g, self.b, w]
    }

    /// どの色も `v` の色(灰色)。
    #[must_use]
    pub const fn splat(v: f32) -> Self {
        Self::new(v, v, v)
    }

    /// `other` へ `s` だけ寄せた色を `self × (1 − s) + other × s` で(glam の `Vec3::lerp` と同じ式。`mix` とは丸めが違う)。
    #[must_use]
    pub fn lerp(self, other: Self, s: f32) -> Self {
        self * (1.0 - s) + other * s
    }

    /// 色ごとに大きいほう。
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        let pick = |a: f32, b: f32| if a > b { a } else { b };
        Self::new(pick(self.r, other.r), pick(self.g, other.g), pick(self.b, other.b))
    }

    /// 色ごとに小さいほう。
    #[must_use]
    pub fn min(self, other: Self) -> Self {
        let pick = |a: f32, b: f32| if a < b { a } else { b };
        Self::new(pick(self.r, other.r), pick(self.g, other.g), pick(self.b, other.b))
    }

    /// いちばん大きい色の値。
    #[must_use]
    pub fn max_element(self) -> f32 {
        self.r.max(self.g).max(self.b)
    }

    /// 黒。
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0);
    /// 白(どの色も 1)。
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0);

    /// 色ごとに `other` の同じ色と `f` で組んだ色。
    #[must_use]
    pub fn zip(self, other: Self, f: impl Fn(f32, f32) -> f32) -> Self {
        Self::new(f(self.r, other.r), f(self.g, other.g), f(self.b, other.b))
    }
}

/// sRGB の値で書いた色(0〜1。画面・絵の具・資料・絵から測った色)。景色の計算には [`Srgb::to_linear`] で linear の [`Rgb`] に
/// してから使う(sRGB の値のまま掛け算・混ぜると、暗い所が濃く出すぎる)。linear の色と取り違えないよう型を分けてある。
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

    /// 赤・緑・青の並びから。
    #[must_use]
    pub const fn from_array([r, g, b]: [f32; 3]) -> Self {
        Self::new(r, g, b)
    }

    /// 赤・緑・青の並び。
    #[must_use]
    pub const fn to_array(self) -> [f32; 3] {
        [self.r, self.g, self.b]
    }

    /// linear の色に(sRGB の曲線。[`Rgb::from_srgb`] と同じ)。
    #[must_use]
    pub fn to_linear(self) -> Rgb {
        Rgb::from_srgb(self.r, self.g, self.b)
    }

    /// 色ごとに `f` を通した色(sRGB のまま)。
    #[must_use]
    pub fn map(self, f: impl Fn(f32) -> f32) -> Self {
        Self::new(f(self.r), f(self.g), f(self.b))
    }

    /// 色ごとに `other` の同じ色と `f` で組んだ色(sRGB のまま)。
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

/// 番号で読む(0 赤・1 緑・2 青)。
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

/// 色ごとに足す(光を重ねる)。
impl std::ops::Add for Rgb {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.r + o.r, self.g + o.g, self.b + o.b)
    }
}

/// 色ごとに引く。
impl std::ops::Sub for Rgb {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.r - o.r, self.g - o.g, self.b - o.b)
    }
}

/// 明るさを `k` 倍(`scale` と同じ)。
impl std::ops::Mul<f32> for Rgb {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        Self::new(self.r * k, self.g * k, self.b * k)
    }
}

/// 数 × 色(色ごとに `k` を前から掛ける)。
impl std::ops::Mul<Rgb> for f32 {
    type Output = Rgb;
    fn mul(self, c: Rgb) -> Rgb {
        Rgb::new(self * c.r, self * c.g, self * c.b)
    }
}

/// 色ごとに掛ける(`times` と同じ)。
impl std::ops::Mul for Rgb {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self::new(self.r * o.r, self.g * o.g, self.b * o.b)
    }
}

/// 色ごとに `k` で割る。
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

/// 番号で読む(0 赤・1 緑・2 青。色ごとの表と同じ並び)。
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

/// 地上の場所(緯度・経度、度)。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub latitude: f64,
    pub longitude: f64,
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

// 2000 年 1 月 1 日正午からの日数
#[expect(clippy::cast_precision_loss, reason = "エポックミリ秒は 2^53 より十分小さい")]
fn days(epoch_millis: EpochMillis) -> f64 {
    let epoch_millis = epoch_millis.0;
    epoch_millis as f64 / MILLIS_PER_DAY + UNIX_EPOCH_JULIAN - J2000
}

/// `place` の `epoch_millis` の恒星時(ラジアン、0〜2π。真南を通る赤経。星空を回すのと月の位置に使う)。
#[must_use]
pub fn sidereal(place: Place, epoch_millis: EpochMillis) -> f64 {
    rad(280.16 + 360.985_623_5 * days(epoch_millis) + place.longitude).rem_euclid(2.0 * PI)
}

/// 天文学の方角(南からのラジアン、西が正)を、北から時計回りの方角に直す(方角の測り方の行き来はここだけ)。
#[must_use]
pub fn bearing_of(from_south: koukan_util::units::Radians64) -> koukan_util::units::Bearing {
    use koukan_util::units::{Bearing, Degrees};
    Bearing::new(from_south.to_degrees().to_f32() + Degrees(180.0))
}

/// 太陽の位置(NOAA の簡単な式。誤差は 1 度ほど)。
pub mod sun {
    use super::{Place, days, deg, rad};
    use koukan_util::units::{Bearing, Degrees64, EpochMillis, Radians64};
    use std::f64::consts::PI;

    /// `place` から見た、`epoch_millis` の太陽の高さ(地平線が 0、下はマイナス)。
    #[must_use]
    pub fn elevation(place: Place, epoch_millis: EpochMillis) -> Degrees64 {
        let (declination, hour_angle) = position(place, epoch_millis);
        let lat = rad(place.latitude);
        Degrees64(deg((lat.sin() * declination.sin()
            + lat.cos() * declination.cos() * hour_angle.cos())
        .asin()))
    }

    /// `place` から見た、`epoch_millis` の太陽の方角(北から時計回り)。
    #[must_use]
    pub fn bearing(place: Place, epoch_millis: EpochMillis) -> Bearing {
        super::bearing_of(azimuth(place, epoch_millis))
    }

    /// `place` から見た、`epoch_millis` の太陽の天文学の方角(南からのラジアン、西が正。`elevation` と同じ式から。月の
    /// `moon::azimuth` と同じ測り方)。ふだんは北から時計回りの [`bearing`] を使う。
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

    /// 太陽が南中する前(朝の側)か。
    #[must_use]
    pub fn is_morning(place: Place, epoch_millis: EpochMillis) -> bool {
        position(place, epoch_millis).1 < 0.0
    }

    // 赤緯と時角(ラジアン。時角は -π〜π で、マイナスが南中の前)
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

/// 月の満ち欠け(平均の朔望月から)と、空の高さ。
pub mod moon {
    use super::{MILLIS_PER_DAY, Place, UNIX_EPOCH_JULIAN, days, deg, rad};
    use koukan_util::units::{Bearing, Degrees64, EpochMillis, Radians64};
    use std::f64::consts::PI;

    /// `place` から見た、`epoch_millis` の月の高さ。いちばん大きな項だけの式で誤差は 1〜2 度。地上から見るずれを引く。
    #[must_use]
    pub fn elevation(place: Place, epoch_millis: EpochMillis) -> Degrees64 {
        Degrees64(position(place, epoch_millis).1)
    }

    /// `place` から見た、`epoch_millis` の月の方角(北から時計回り)。
    #[must_use]
    pub fn bearing(place: Place, epoch_millis: EpochMillis) -> Bearing {
        super::bearing_of(azimuth(place, epoch_millis))
    }

    /// `place` から見た、`epoch_millis` の月の天文学の方角(南からのラジアン、西が正。`elevation` と同じ式から)。
    /// ふだんは北から時計回りの [`bearing`] を使う。
    #[must_use]
    pub fn azimuth(place: Place, epoch_millis: EpochMillis) -> Radians64 {
        Radians64(position(place, epoch_millis).0)
    }

    // 方角(南からのラジアン、西が正)と高さ(度)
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
        let h = (lat.sin() * declination.sin() + lat.cos() * declination.cos() * hour_angle.cos()).asin();
        let azimuth = hour_angle
            .sin()
            .atan2(hour_angle.cos() * lat.sin() - declination.tan() * lat.cos());
        (azimuth, deg(h) - 0.95 * h.cos())
    }

    /// 明るい部分の割合(0 が新月、1 が満月)。
    #[must_use]
    pub fn illumination(epoch_millis: EpochMillis) -> f64 {
        (1.0 - (2.0 * PI * age(epoch_millis)).cos()) / 2.0
    }

    /// 月齢の割合(0 が新月、0.5 が満月)。
    #[must_use]
    #[expect(clippy::cast_precision_loss, reason = "エポックミリ秒は 2^53 より十分小さい")]
    pub fn age(epoch_millis: EpochMillis) -> f64 {
        // 2000-01-06 18:14 UTC の新月から
        let days = epoch_millis.0 as f64 / MILLIS_PER_DAY + UNIX_EPOCH_JULIAN - 2_451_550.26;
        (days / 29.530_588_853).rem_euclid(1.0)
    }
}

/// 空気の層の厚さ(エアマス。真上で 1、地平線で約 38。Kasten と Young 1989)。地平線より少し下までは地平線と同じに扱う。
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    reason = "f64 で計算して f32 に戻す(固めた見本とそろえる)"
)]
pub fn air_mass(elevation: Degrees) -> f32 {
    let h = elevation.clamp(Degrees(-0.5), Degrees(90.0));
    let r = f64::from(h.0).to_radians();
    (1.0 / (r.sin() + 0.505_72 * (f64::from(h.0) + 6.079_95).powf(-1.6364))) as f32
}

/// 地上の明るさ(水平な地面の照度、lux)。
pub mod sky_light {
    use koukan_util::units::Degrees;

    use super::air_mass;

    /// 星明かりと夜空の光(月のない晴れた夜)。
    pub const STARLIGHT: f32 = 0.002;

    /// 太陽の高さ・月齢の割合・月の高さ(度)の照度。
    #[must_use]
    pub fn lux(sun_elevation: Degrees, moon_age: f32, moon_elevation: Degrees) -> f32 {
        sun(sun_elevation) + moon(moon_age, moon_elevation) + STARLIGHT
    }

    /// 太陽(薄明)の照度。地平線の下は 1 度沈むごとに約 0.4 桁暗くなる。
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

    /// 月の照度(満ち欠けは等級の式、高さで斜めに当たる分と厚い空気で減る分)。沈んでいれば 0。
    #[must_use]
    pub fn moon(age: f32, elevation: Degrees) -> f32 {
        if elevation <= Degrees(0.0) {
            return 0.0;
        }
        let alpha = (age - 0.5).abs() * 360.0;
        let phase = 10.0_f32.powf(-0.4 * (0.026 * alpha + 4e-9 * alpha.powf(4.0)));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "度を f64 でラジアンにして sin をとる(固めた見本とそろえる)"
        )]
        let slant = f64::from(elevation.0).to_radians().sin() as f32;
        0.32 * phase * slant * 10.0_f32.powf(-0.4 * 0.15 * air_mass(elevation))
    }
}

/// 空の高さで変わる月の色と明るさ(厚い空気で青い光ほど散らされる)。
pub mod moon_color {
    use koukan_util::units::Degrees;

    use super::{Rgb, air_mass};

    const K_RED: f32 = 0.09;
    const K_GREEN: f32 = 0.15;
    const K_BLUE: f32 = 0.25;

    /// 高さ `elevation`(度)の月の色の倍率(いちばん強い赤を 1 にそろえる)。
    #[must_use]
    pub fn tint(elevation: Degrees) -> Rgb {
        let extra = thicker(elevation);
        let red = through(K_RED, extra);
        Rgb::new(1.0, through(K_GREEN, extra) / red, through(K_BLUE, extra) / red)
    }

    /// 高さ `elevation` の月の明るさの倍率(真上で 1。目は暗さに慣れるので 0.35 乗)。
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

/// 色温度の調整(Filament の whiteBalance と同じ考えの計算を、色の側で行う・打ち消す。CIECAT16)。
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

    /// `c` に温度 `temperature`(-1〜1。マイナスが青い側)の調整を掛けた色。
    #[must_use]
    pub fn apply(c: Rgb, temperature: f32) -> Rgb {
        transform(c, gains(temperature), true)
    }

    /// 温度 `temperature` の調整を掛けると `c` になる色。
    #[must_use]
    pub fn undo(c: Rgb, temperature: f32) -> Rgb {
        transform(c, gains(temperature), false)
    }

    /// 光の色 `c`(linear sRGB)を白に合わせる温度(-1〜1 に収める。`apply` の逆: 青い光なら +、赤い光なら −)。
    /// 色度 x だけで決める(温度の調整は昼の光の曲線の上だけを動くので)。x と y の和の重みは `RGB_TO_XYZ` の行の和。
    #[must_use]
    pub fn temperature_of(c: Rgb) -> f32 {
        let x = 0.412_456_4 * c.r + 0.357_576_1 * c.g + 0.180_437_5 * c.b;
        let sum = 0.644_463_2 * c.r + 1.191_920_3 * c.g + 1.202_916_6 * c.b;
        let x = x / sum.max(1e-9);
        // 白(1, 1, 1)の x(D65。同じ重みで数えて、白をちょうど 0 にする)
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

    #[expect(
        clippy::cast_possible_truncation,
        reason = "f64 で計算して f32 に戻す(固めた見本とそろえる)"
    )]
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

    // 3x3 の逆行列(余因子を、行と列を 1 つずつずらして求める)
    fn inverse(m: &[f64; 9]) -> [f64; 9] {
        let at = |r: usize, c: usize| m[(r % 3) * 3 + c % 3];
        let cofactor = |r: usize, c: usize| at(r + 1, c + 1) * at(r + 2, c + 2) - at(r + 1, c + 2) * at(r + 2, c + 1);
        let det: f64 = (0..3).map(|c| at(0, c) * cofactor(0, c)).sum();
        std::array::from_fn(|i| cofactor(i % 3, i / 3) / det)
    }
}
