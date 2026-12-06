//! 空気の散乱で決まる晴れた空の色。
//!
//! 空の色は、見る向きの空気が日の光を散らした光の足し算。散らすのは空気の分子(レイリー散乱。青ほど強い)とエアロゾル(ミー散乱。
//! 色によらず前へ強い)、オゾンは橙を吸う(日の低い空の天頂が青く残るのはこれ)。日の光は散らす所に届くまでに弱まり(夕日の赤)、
//! 地球の影に入った空気は光らない(地球の影とビーナスの帯)。何度も散らされた光は Hillaire の近似(1 度散った光の和を、散らす割合の
//! 等比級数で何度もへ広げる)。前の Preetham の式は昼の写真に合わせた近似で、日没の前後の紅・日没のあとの空が出なかった。
//!
//! 計算は 3 つの表で軽くする: 空気を抜ける割合(高さ × 向き)、何度も散った光(高さ × 日の向き)、見る人から見た空(方角 × 高さ。
//! 日の高さごとに作り直す)。どれも CPU で作り、描き手は空の表を絵にして読む。
//!
//! エアロゾルの量は見通し(`aerial::visibility_km`。霞と湿度で決まる)から: 湿った日は粒が水を吸って太り、空が白く淡くなる。
//! 山の空気遠近(`aerial`)と同じ見通しなので、山がかすむ日は空も白い。
//!
//! 色は波長ごとに計算して、人の目の感じ方(CIE 1931 の等色関数)で色に直す(赤・緑・青の 3 つの波長だけだと、青の 440 nm が紫寄りで
//! 昼の天頂が藤色に転んだ)。白は大気の外の太陽(太陽が白く見える目の慣れ)。
//! 夜の空: 月の光も日の光と同じ空気で散らし(明るさは満ち欠けの角で Krisciunas & Schaefer 1991、色は月の面の照り返しが赤いほど強い分)、
//! そこへ夜光(高さ 90 km の酸素とナトリウムが光る。斜めに見るほど層を長く見る van Rhijn の式)と、星の光・黄道光(空の外から来る光)
//! を足す。どちらも空気を抜けるときに弱まり、弱まった分は空気がまわりの夜空の光を散らして埋める(地平の近くが天頂より明るい)。
//! 月は太陽と別の方角なので、表は方角を一周ぶん持つ。
//!
//! 出典: Hillaire 2020 "A Scalable and Production Ready Sky and Atmosphere Rendering Technique"(表と何度も散る光の近似)、
//! Bruneton & Neyret 2008 / Bruneton 2017 "Precomputed Atmospheric Scattering"(係数・表の座標)、Cornette & Shanks 1992(ミー散乱の位相関数)。

use super::Rgb;
use koukan_util::units::{Degrees, Km};

/// 前方散乱の偏り(Henyey–Greenstein の g。かすんだ空気は 0.6 ほど)。
pub const FORWARD_G: f32 = 0.6;
/// 見通し(気象光学距離。明暗が 5% に落ちる距離)から消散係数へ: ln(1 / 0.05) ≈ 3.0(Koschmieder 1924 の 2% なら 3.912)。
pub const KOSCHMIEDER: f32 = 3.0;
/// かすみ(エアロゾル)が高さとともに薄まる高さ(m。e 分の 1 になる高さ)。
pub const HAZE_HEIGHT: f32 = 1200.0;

/// 地面と大気の上の端の半径(km。計算は km の f32 で。Bruneton 2017 の GPU の計算と同じで、高さの細かさは 0.5 m ほど)。
pub const GROUND_RADIUS: f32 = 6_360.0;
pub const TOP_RADIUS: f32 = 6_460.0;
/// 空気の分子の散乱係数(1/km)は 波長(µm)の −4 乗 × これ(550 nm で 13.56 × 10⁻³。Bruneton 2017)と、薄まる高さ(km)。
const RAYLEIGH_K: f32 = 1.240_62e-3;
const RAYLEIGH_HEIGHT: f32 = 8.0;
/// エアロゾルの消散の波長の偏り(Ångström の指数。(λ / 550 nm)^−α。`aerial::AEROSOL_TINT` と同じ 1.3)。
const ANGSTROM: f32 = 1.3;
/// オゾンの層のいちばん濃い所の分子の数(1/m³。300 DU を 15 km の厚みに)と、層の真ん中と半分の幅(km)。
const OZONE_DENSITY: f32 = 300.0 * 2.687e20 / 15_000.0;
const OZONE_CENTER: f32 = 25.0;
const OZONE_HALF: f32 = 15.0;
/// 成層圏のエアロゾル(Junge 層。硫酸の小さな粒): 高さ 20 km を真ん中に ±4 km(標準偏差)、火山の噴火のない年の光学的厚さ 0.01
/// (550 nm)、波長の偏り(Ångström の指数)1.5。光を吸わない。日没後の空の「紫の光」(地平の上 20〜30° の、赤くなった光を前へ散らした
/// 桃色と空の青の混ざり)はこの層から(Lee & Hernández-Andrés 2003)。
pub const STRATOSPHERE_AOD: f32 = 0.01;
const STRATOSPHERE_CENTER: f32 = 20.0;
const STRATOSPHERE_SPREAD: f32 = 4.0;
const STRATOSPHERE_ANGSTROM: f32 = 1.5;

/// エアロゾルが当たった光を散らす割合(残りは吸う)。
const AEROSOL_ALBEDO: f32 = 0.9;
/// 地面の照り返し(草地と田畑)。
const GROUND_ALBEDO: f32 = 0.2;
/// 見る人の高さ(km。10 m)。
pub const EYE_HEIGHT: f32 = 0.01;
/// 太陽の半径(度)。
const SUN_RADIUS: f32 = 0.27;

/// 表の大きさ: 空気を抜ける割合(向き × 高さ)・何度も散った光(日の向き × 高さ)・空(方角 × 高さ。方角は太陽から一周 0〜360° で、
/// 端の 2 列は同じ向き)と、1 つの光の空を作る半周(0〜180°。左右は同じ)。
const TRANS_MU: usize = 64;
const TRANS_R: usize = 32;
const MULTI_MU: usize = 32;
const MULTI_R: usize = 16;
pub const VIEW_WIDTH: usize = 128;
pub const VIEW_HEIGHT: usize = 32;
const HALF_WIDTH: usize = VIEW_WIDTH / 2;
/// 道のりを刻む数(空気を抜ける割合・何度も散った光・空)と、何度も散った光を集める向きの数(一辺)。
const TRANS_STEPS: usize = 40;
const MULTI_STEPS: usize = 20;
const MULTI_DIRS: usize = 8;
const VIEW_STEPS: usize = 32;

/// 波長の帯の数と、帯の真ん中の波長(nm。400〜700 を 30 nm ずつ)。
const BANDS: usize = 10;
const BAND_FIRST: f32 = 415.0;
const BAND_WIDTH: f32 = 30.0;

/// 帯ごとの値。
type C3 = [f32; BANDS];

/// 日がこれより高い(度)と、月の照らす空は日の照らす空の千分の 1 より暗いので数えない(満月の空は昼の空の 250 万分の 1、
/// 日の高さ −4° の空は昼の百分の 1 ほど)。
pub const MOON_SKY_BELOW: f32 = -4.0;
/// 月が地平のこれより下(度)なら、月の照らす空は数えない。
const MOON_SKY_ABOVE: f32 = -3.0;
/// 満月の明るさの等級の差(太陽 −26.74 等と満月 −12.73 等)と、満ち欠けの角 α(度)で暗くなる分(Krisciunas & Schaefer 1991:
/// 0.026|α| + 4 × 10⁻⁹ α⁴)。月の面の照り返しは赤いほど強い(色指数 B−V が太陽より 0.27 赤い = 波長の 1.1 乗)。
const MOON_MAGNITUDE: f32 = 14.01;
const MOON_REDDEN: f32 = 1.1;

/// 太陽の光の強さ 1 の照度(lx。大気の外の太陽)。放射輝度 × これが輝度(cd/m²)。
pub const SUN_LUX: f32 = 128_000.0;
/// 月のない夜の天頂の明るさ(太陽の光の強さを 1 とした放射輝度。暗い所の夜空 22.0 等/平方秒 = 1.7 × 10⁻⁴ cd/m²)と、そのうち夜光の
/// 割合(残りは星の光と黄道光)。夜光の層の高さ(km)。
const NIGHT_ZENITH: f32 = 1.7e-4 / SUN_LUX;
const AIRGLOW_SHARE: f32 = 0.5;
const AIRGLOW_HEIGHT: f32 = 90.0;
/// 夜光の帯ごとの光(レイリー。30 nm の帯ごと): 連続光 5 R/nm(長い波長ほど少し強い)、酸素の緑の線 557.7 nm 250 R・
/// ナトリウム 589 nm 50 R・酸素の赤の線 630 nm 100 R(Leinert ほか 1998)。
const AIRGLOW_CONTINUUM: f32 = 150.0;
const AIRGLOW_LINES: [(f32, f32); 3] = [(557.7, 250.0), (589.0, 50.0), (630.0, 100.0)];

/// 空を照らす月(高さと太陽からの方角の差は度、満ち欠けの角は度。0 が満月、180 が新月)。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moon {
    pub elevation: Degrees,
    pub delta_az: Degrees,
    pub phase_angle: f32,
}

/// 空を照らす月として数える月(日が `MOON_SKY_BELOW` より高い・月が `MOON_SKY_ABOVE` より低いときは `None`)。
#[must_use]
pub fn sky_moon(sun_elevation: Degrees, moon: Option<Moon>) -> Option<Moon> {
    moon.filter(|m| sun_elevation < Degrees(MOON_SKY_BELOW) && m.elevation > Degrees(MOON_SKY_ABOVE))
}

impl Moon {
    /// 月の光の強さ(大気の外の太陽を 1)。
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

/// 表の番号・数を小数に(どれも 65535 より小さい)。
fn real(i: usize) -> f32 {
    f32::from(u16::try_from(i).unwrap_or(u16::MAX))
}

/// `0..n` の中で `x` 以下のいちばん大きな番号(`x` < 0 なら 0)。
fn index_below(x: f32, n: usize) -> usize {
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

/// 0〜1 を `0..n` の端から端まで等分した位置 `i`(`i / (n − 1)`)。
fn fraction(i: usize, n: usize) -> f32 {
    real(i) / real(n.saturating_sub(1).max(1))
}

fn band(k: usize) -> f32 {
    BAND_FIRST + BAND_WIDTH * real(k)
}

/// 360〜830 nm を 10 nm ごとに並べた表を波長 `nm` で線形に読む。
pub(crate) fn table_at(table: &[f32], nm: f32) -> f32 {
    let x = ((nm - 360.0) / 10.0).clamp(0.0, real(table.len() - 1));
    let i = index_below(x, table.len());
    let j = (i + 1).min(table.len() - 1);
    let f = x - real(i);
    table.get(i).copied().unwrap_or(0.0) * (1.0 - f) + table.get(j).copied().unwrap_or(0.0) * f
}

/// 大気の外の太陽の分光放射照度(W/m²/nm、360〜830 nm を 10 nm ごと。Bruneton 2017 の demo、ASTM G-173 から)。
pub(crate) const SOLAR: [f32; 48] = [
    1.11776, 1.14259, 1.01249, 1.14716, 1.72765, 1.73054, 1.6887, 1.61253, 1.91198, 2.03474, 2.02042, 2.02212, 1.93377,
    1.95809, 1.91686, 1.8298, 1.8685, 1.8931, 1.85149, 1.8504, 1.8341, 1.8345, 1.8147, 1.78158, 1.7533, 1.6965,
    1.68194, 1.64654, 1.6048, 1.52143, 1.55622, 1.5113, 1.474, 1.4482, 1.41018, 1.36775, 1.34188, 1.31429, 1.28303,
    1.26758, 1.2367, 1.2082, 1.18737, 1.14683, 1.12362, 1.1058, 1.07124, 1.04992,
];

/// オゾンの吸収断面積(m²、360〜830 nm を 10 nm ごと。Bruneton 2017 の demo、Serdyuchenko ほか 2014 から。Chappuis 帯で橙を吸う)。
const OZONE_CROSS: [f32; 48] = [
    1.18e-27, 2.182e-28, 2.818e-28, 6.636e-28, 1.527e-27, 2.763e-27, 5.52e-27, 8.451e-27, 1.582e-26, 2.316e-26,
    3.669e-26, 4.924e-26, 7.752e-26, 9.016e-26, 1.48e-25, 1.602e-25, 2.139e-25, 2.755e-25, 3.091e-25, 3.5e-25,
    4.266e-25, 4.672e-25, 4.398e-25, 4.701e-25, 5.019e-25, 4.305e-25, 3.74e-25, 3.215e-25, 2.662e-25, 2.238e-25,
    1.852e-25, 1.473e-25, 1.209e-25, 9.423e-26, 7.455e-26, 6.566e-26, 5.105e-26, 4.15e-26, 4.228e-26, 3.237e-26,
    2.451e-26, 2.801e-26, 2.534e-26, 1.624e-26, 1.465e-26, 2.078e-26, 1.383e-26, 7.105e-27,
];

/// CIE 1931 の 2° の等色関数 x̄・ȳ・z̄(360〜830 nm を 10 nm ごと。360・370 と 790 より長い所は 0 とした)。
pub(crate) const CIE_X: [f32; 48] = [
    0.0, 0.0, 0.001_368, 0.004_243, 0.01431, 0.04351, 0.13438, 0.2839, 0.34828, 0.3362, 0.2908, 0.19536, 0.09564,
    0.03201, 0.0049, 0.0093, 0.06327, 0.1655, 0.2904, 0.43345, 0.5945, 0.7621, 0.9163, 1.0263, 1.0622, 1.0026, 0.85445,
    0.6424, 0.4479, 0.2835, 0.1649, 0.0874, 0.04677, 0.0227, 0.011_359, 0.00579, 0.002_899, 0.00144, 0.00069,
    0.000_332, 0.000_166, 0.000_083, 0.000_042, 0.0, 0.0, 0.0, 0.0, 0.0,
];
pub(crate) const CIE_Y: [f32; 48] = [
    0.0, 0.0, 0.000_039, 0.00012, 0.000_396, 0.00121, 0.004, 0.0116, 0.023, 0.038, 0.06, 0.09098, 0.13902, 0.20802,
    0.323, 0.503, 0.71, 0.862, 0.954, 0.99495, 0.995, 0.952, 0.87, 0.757, 0.631, 0.503, 0.381, 0.265, 0.175, 0.107,
    0.061, 0.032, 0.017, 0.00821, 0.004_102, 0.002_091, 0.001_047, 0.00052, 0.000_249, 0.00012, 0.00006, 0.00003,
    0.000_015, 0.0, 0.0, 0.0, 0.0, 0.0,
];
pub(crate) const CIE_Z: [f32; 48] = [
    0.0, 0.0, 0.00645, 0.02005, 0.06785, 0.2074, 0.6456, 1.3856, 1.74706, 1.77211, 1.6692, 1.28764, 0.81295, 0.46518,
    0.272, 0.1582, 0.07825, 0.04216, 0.0203, 0.00875, 0.0039, 0.0021, 0.00165, 0.0011, 0.0008, 0.00034, 0.00019,
    0.00005, 0.00002, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
];

/// 帯ごとの値(太陽の光の強さを 1 とした割合)を linear sRGB へ: 太陽の分光 × 等色関数で XYZ にし、sRGB に直して、大気の外の太陽の色で
/// 割る(太陽が白)。
fn to_rgb(spec: &C3) -> [f32; 3] {
    let xyz = |of: &dyn Fn(usize) -> f32| {
        (0..BANDS).fold([0.0f32; 3], |acc, k| {
            let nm = band(k);
            let weight = table_at(&SOLAR, nm) * of(k);
            [
                acc[0] + weight * table_at(&CIE_X, nm),
                acc[1] + weight * table_at(&CIE_Y, nm),
                acc[2] + weight * table_at(&CIE_Z, nm),
            ]
        })
    };
    let srgb = |xyz: [f32; 3]| {
        [
            3.2406 * xyz[0] - 1.5372 * xyz[1] - 0.4986 * xyz[2],
            -0.9689 * xyz[0] + 1.8758 * xyz[1] + 0.0415 * xyz[2],
            0.0557 * xyz[0] - 0.2040 * xyz[1] + 1.0570 * xyz[2],
        ]
    };
    let white = srgb(xyz(&|_| 1.0));
    let color = srgb(xyz(&|k| spec.get(k).copied().unwrap_or(0.0)));
    [0, 1, 2].map(|c| (color[c] / white[c]).max(0.0))
}

/// 空気の分子の散乱係数(1/km、帯ごと)。
fn rayleigh_scatter() -> C3 {
    std::array::from_fn(|k| RAYLEIGH_K / (band(k) / 1000.0).powi(4))
}

/// オゾンのいちばん濃い所の吸収係数(1/km、帯ごと)。
fn ozone_absorb() -> C3 {
    std::array::from_fn(|k| table_at(&OZONE_CROSS, band(k)) * OZONE_DENSITY * 1000.0)
}

/// 高さ `height`(km)の空気の散らし方と弱め方(1/km)。
struct Medium {
    rayleigh: C3,
    aerosol: C3,
    extinct: C3,
}

/// 空気(エアロゾルの量)と、それから作った 2 つの表。見通しが変わったときだけ作り直す。
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Atmosphere {
    /// 地上のエアロゾルの消散係数(1/km、帯ごと)と、空気の分子・オゾンの係数(帯ごと)。
    aerosol: C3,
    rayleigh: C3,
    ozone: C3,
    /// 成層圏のエアロゾルのいちばん濃い所の消散係数(1/km、帯ごと)。
    stratosphere: C3,
    /// 見通し(km。作り直すかの比べに)。
    pub visibility_km: Km,
    transmittance: Vec<C3>,
    multiple: Vec<C3>,
}

/// 見る人から見た晴れた空(日と月の高さ 1 つぶん)。方角は太陽からの差 0〜360°、高さは地平線 0° 〜 天頂 90°。
/// 値は基準の空(太陽と反対の方角の高さ `REFERENCE_ELEVATION`)の明るさを 1 とした linear の RGB。基準の明るさそのものは `reference`
/// (日の光の強さを 1 とした放射輝度)。天頂を基準にすると、夏の昼は太陽が天頂のそば(76°)で天頂が白く明るく、空の残りが暗く数えられた。
#[derive(Clone, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct SkyView {
    pub sun_elevation: Degrees,
    /// 空を照らした月(日が `MOON_SKY_BELOW` より高い・月が沈んでいるときは数えないので `None`)。
    pub moon: Option<Moon>,
    pub reference: f32,
    /// `VIEW_WIDTH × VIEW_HEIGHT`、行は高さ(下が地平線)。
    pub texels: Vec<[f32; 3]>,
}

impl Atmosphere {
    /// 見通し `visibility_km`(km)の空気。エアロゾルは見通しの消散から空気の分子の分を引いた残り(波長の偏りは `aerial` と同じ)。
    #[must_use]
    pub fn new(visibility_km: Km) -> Self {
        Self::with(visibility_km, STRATOSPHERE_AOD)
    }

    /// 見通し `visibility_km`(km)と成層圏のエアロゾルの光学的厚さ `stratosphere_aod`(550 nm)の空気。
    #[must_use]
    pub fn with(visibility_km: Km, stratosphere_aod: f32) -> Self {
        let km = visibility_km.clamp(Km(0.5), Km(400.0));
        let total = KOSCHMIEDER / km.0;
        let green = (total - RAYLEIGH_K / 0.55f32.powi(4)).max(0.0);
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

    /// 半径 `r` から向き `mu`(真上との cos)へ大気の上の端まで抜ける光の割合(地面に当たる向きは表の外。呼ぶ側が 0 にする)。
    fn transmittance_table(&self) -> Vec<C3> {
        let mut out = Vec::with_capacity(TRANS_MU * TRANS_R);
        for j in 0..TRANS_R {
            for i in 0..TRANS_MU {
                let (r, mu) = trans_coords(fraction(i, TRANS_MU), fraction(j, TRANS_R));
                let d = to_top(r, mu);
                let dt = d / real(TRANS_STEPS);
                let mut depth = [0.0; BANDS];
                for k in 0..TRANS_STEPS {
                    let t = (real(k) + 0.5) * dt;
                    let h = height_along(r, mu, t);
                    depth = add(depth, scale(self.medium(h).extinct, dt));
                }
                out.push(depth.map(|v| (-v).exp()));
            }
        }
        out
    }

    /// 半径 `r` から向き `mu` へ大気の上の端まで抜ける光の割合。
    fn transmittance(&self, r: f32, mu: f32) -> C3 {
        let (u, v) = trans_uv(r, mu);
        bilinear(&self.transmittance, TRANS_MU, TRANS_R, u, v)
    }

    /// 半径 `r`・日の向き `mu_s` の所に届く日の光(地球の影に入ると 0。太陽の丸が地平線をまたぐ間はなめらかに)。
    fn sun_at(&self, r: f32, mu_s: f32) -> C3 {
        let sin_h = GROUND_RADIUS / r;
        let cos_h = -(1.0 - sin_h * sin_h).max(0.0).sqrt();
        // 地平線との角の差(度)
        let over = ((mu_s - cos_h) / sin_h.max(1e-6)).to_degrees();
        let lit = crate::sky::math::smoothstep(-SUN_RADIUS, SUN_RADIUS, over);
        scale(self.transmittance(r, mu_s), lit)
    }

    /// 何度も散った光の表(Hillaire 2020 の 5.5 節): 高さと日の向きごとに、まわりの全ての向きから 1 度散って届く光 L₂ と、
    /// 散らす割合 f を集め、L₂ / (1 − f)(等比級数の和)。
    fn multiple_table(&self) -> Vec<C3> {
        let mut out = Vec::with_capacity(MULTI_MU * MULTI_R);
        for j in 0..MULTI_R {
            for i in 0..MULTI_MU {
                let mu_s = -1.0 + 2.0 * fraction(i, MULTI_MU);
                let r = GROUND_RADIUS + (TOP_RADIUS - GROUND_RADIUS) * fraction(j, MULTI_R).max(1e-4);
                out.push(self.multiple_at(r, mu_s));
            }
        }
        out
    }

    fn multiple_at(&self, r: f32, mu_s: f32) -> C3 {
        let mut light = [0.0; BANDS];
        let mut share = [0.0; BANDS];
        for a in 0..MULTI_DIRS {
            for b in 0..MULTI_DIRS {
                // 球を一様に覆う向き(高さの cos を等分、方角を等分)
                let mu = 1.0 - 2.0 * (real(a) + 0.5) / real(MULTI_DIRS);
                let phi = std::f32::consts::TAU * (real(b) + 0.5) / real(MULTI_DIRS);
                let sin_t = (1.0 - mu * mu).sqrt();
                // 日の向きは (sin θs, 0, cos θs)、見る向きは (sin θ cos φ, sin θ sin φ, cos θ)
                let nu = sin_t * phi.cos() * (1.0 - mu_s * mu_s).sqrt() + mu * mu_s;
                let (l, f) = self.march_iso(r, mu, mu_s, nu);
                light = add(light, l);
                share = add(share, f);
            }
        }
        let inv = 1.0 / real(MULTI_DIRS * MULTI_DIRS);
        let (l2, f) = (scale(light, inv), scale(share, inv));
        std::array::from_fn(|k| l2[k] / (1.0 - f[k]).max(1e-3))
    }

    /// 向きの等しい散り方(1 / 4π)で 1 度散って届く光と、散らす割合(何度も散った光の表のため)。
    fn march_iso(&self, r: f32, mu: f32, mu_s: f32, nu: f32) -> (C3, C3) {
        let ground = hits_ground(r, mu);
        let length = if ground { to_ground(r, mu) } else { to_top(r, mu) };
        let dt = length / real(MULTI_STEPS);
        let mut through = [1.0; BANDS];
        let mut light = [0.0; BANDS];
        let mut share = [0.0; BANDS];
        let iso = 1.0 / (4.0 * std::f32::consts::PI);
        for k in 0..MULTI_STEPS {
            let t = (real(k) + 0.5) * dt;
            let (ri, mu_si) = along(r, mu, mu_s, nu, t);
            let air = self.medium(ri - GROUND_RADIUS);
            let scatter = add(air.rayleigh, air.aerosol);
            let sun = self.sun_at(ri, mu_si);
            let step = air.extinct.map(|e| (-e * dt).exp());
            // 1 区間の中を積分した重み((1 − e^−σt Δ) / σt)
            let weight: C3 = std::array::from_fn(|c| (1.0 - step[c]) / air.extinct[c].max(1e-12));
            light = add(light, mul(mul(through, weight), scale(mul(scatter, sun), iso)));
            share = add(share, mul(mul(through, weight), scatter));
            through = mul(through, step);
        }
        if ground {
            let (rg, mu_sg) = along(r, mu, mu_s, nu, length);
            let lit = self.sun_at(rg, mu_sg);
            let cos = mu_sg.max(0.0);
            light = add(
                light,
                mul(through, scale(lit, cos * GROUND_ALBEDO / std::f32::consts::PI)),
            );
        }
        (light, share)
    }

    fn multiple(&self, r: f32, mu_s: f32) -> C3 {
        let u = f32::midpoint(mu_s, 1.0);
        let v = (r - GROUND_RADIUS) / (TOP_RADIUS - GROUND_RADIUS);
        bilinear(&self.multiple, MULTI_MU, MULTI_R, u, v)
    }

    /// 地面から `EYE_HEIGHT` の見る人が、高さ `elevation`(度、0〜90)・太陽からの方角の差 `delta_az`(度)に見る空の放射輝度
    /// (日の光の強さを 1 とする。1/sr)。太陽の高さは `sun_elevation`(度)。
    #[must_use]
    pub fn radiance(&self, elevation: Degrees, delta_az: Degrees, sun_elevation: Degrees) -> Rgb {
        Rgb::from_array(to_rgb(&self.spectral(elevation, delta_az, sun_elevation)))
    }

    /// [`Self::radiance`] の帯ごとの値。
    fn spectral(&self, elevation: Degrees, delta_az: Degrees, light_elevation: Degrees) -> C3 {
        let r = GROUND_RADIUS + EYE_HEIGHT;
        let el = elevation.clamp(Degrees(0.0), Degrees(90.0)).to_radians();
        let es = light_elevation.to_radians();
        let da = delta_az.to_radians();
        let mu = el.sin();
        let mu_s = es.sin();
        let nu = el.cos() * es.cos() * da.cos() + mu * mu_s;
        self.march_view(r, mu, mu_s, nu)
    }

    /// 月 `moon` が照らす空の放射輝度(太陽の光の強さを 1。高さ・太陽からの方角の差は度)。
    #[must_use]
    pub fn moon_radiance(&self, elevation: Degrees, delta_az: Degrees, moon: &Moon) -> Rgb {
        let spec = self.spectral(elevation, delta_az - moon.delta_az, moon.elevation);
        Rgb::from_array(to_rgb(&mul(spec, moon_tint(moon))))
    }

    /// 夜光と星の光・黄道光の放射輝度(太陽の光の強さを 1。高さは度)。空気を抜けて弱まった分は、空気がまわりの夜空の光を
    /// 散らして埋める(弱まった割合 × 散らす割合 × まわりの光の平均)。天頂の明るさを地上で測った `NIGHT_ZENITH` に合わせる。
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

    /// 光の高さ `light_elevation`(度)・色 `tint`(帯ごと)の空の半周(0〜180°)の放射輝度。
    fn half_view(&self, light_elevation: Degrees, tint: &C3) -> Vec<[f32; 3]> {
        (0..VIEW_HEIGHT)
            .flat_map(|j| {
                let el = view_elevation(fraction(j, VIEW_HEIGHT));
                (0..HALF_WIDTH).map(move |i| (el, Degrees(180.0) * fraction(i, HALF_WIDTH)))
            })
            .map(|(el, da)| to_rgb(&mul(self.spectral(el, da, light_elevation), *tint)))
            .collect()
    }

    fn march_view(&self, r: f32, mu: f32, mu_s: f32, nu: f32) -> C3 {
        let length = to_top(r, mu);
        let phase_r = 3.0 / (16.0 * std::f32::consts::PI) * (1.0 + nu * nu);
        let phase_m = mie_phase(nu);
        let mut through = [1.0; BANDS];
        let mut light = [0.0; BANDS];
        let mut prev = 0.0;
        for k in 0..VIEW_STEPS {
            // 見る人の近く(濃い空気)を細かく刻む
            let next = length * fraction(k + 1, VIEW_STEPS + 1).powi(2);
            let dt = next - prev;
            let (ri, mu_si) = along(r, mu, mu_s, nu, f32::midpoint(prev, next));
            prev = next;
            let air = self.medium(ri - GROUND_RADIUS);
            let sun = self.sun_at(ri, mu_si);
            let single = mul(add(scale(air.rayleigh, phase_r), scale(air.aerosol, phase_m)), sun);
            let many = mul(add(air.rayleigh, air.aerosol), self.multiple(ri, mu_si));
            let source = add(single, many);
            let step = air.extinct.map(|e| (-e * dt).exp());
            let weight: C3 = std::array::from_fn(|c| (1.0 - step[c]) / air.extinct[c].max(1e-12));
            light = add(light, mul(mul(through, weight), source));
            through = mul(through, step);
        }
        light
    }

    /// 日の高さ `sun_elevation`(度)と月 `moon` の、見る人から見た空の表。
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
    /// 高さ `elevation`(度)・太陽からの方角の差 `delta_az`(度)の空(基準の空 `REFERENCE_ELEVATION` の明るさを 1)。描き手の絵の読み方と同じ線形の補間。
    #[must_use]
    pub fn at(&self, elevation: Degrees, delta_az: Degrees) -> Rgb {
        let (u, v) = view_uv(elevation, delta_az);
        Rgb::from_array(bilinear(&self.texels, VIEW_WIDTH, VIEW_HEIGHT, u, v))
    }

    /// 太陽からの方角の差 `delta_az`(度)を真ん中に左右 ±`half_width`(度)の 7 つの向きの明るさを平均して見た、地平の明るみの終わりの
    /// 高さ(度)とはっきりさ(0〜1。画面の真ん中の 1 つの向きだと、夕方に太陽と反対を向く景色では地球の影で明るみがなかった)。地平(0.5°)から
    /// `top`(度)まで 48 点の明るさの並びで、上の端と明るみの山の明るさの真ん中を越える高さ。はっきりさは明るみの山が上の端より 5% 明るくて 0・
    /// 30% で 1(夏の湿った夜は van Rhijn の大気光の明るみが地平の近くの空気で消えて 0。月夜・夕方は地平へなだらかに明るい)。
    /// 雲・星は入らない(晴れた空の表)。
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
        // (明るみの山は下の 3 分の 1 のいちばん明るい所: 霞んだ空気では地平のすぐ上が空気で弱まり、山は数度上にある)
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

/// 明るさの基準にする空の高さ(度。太陽と反対の方角)。
pub const REFERENCE_ELEVATION: f32 = 45.0;

/// 空の表の行の高さ(度): 行の位置 v(0〜1)の 2 乗(地平線の近くを細かく)。
#[must_use]
pub fn view_elevation(v: f32) -> Degrees {
    Degrees(90.0 * v * v)
}

/// 空の表の読む位置(0〜1、端の升の真ん中が 0 と 1)。シェーダの読み方も同じ。
#[must_use]
pub fn view_uv(elevation: Degrees, delta_az: Degrees) -> (f32, f32) {
    let da = delta_az.0.rem_euclid(360.0);
    (
        (da / 360.0).clamp(0.0, 1.0),
        (elevation.clamp(Degrees(0.0), Degrees(90.0)) / 90.0).0.sqrt(),
    )
}

/// 半周の表 `table` の行 `j` を、方角の差 `delta_az`(度。左右は同じ)で線形に読む。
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

/// 月の光の帯ごとの強さ(大気の外の太陽を 1。明るさ × 照り返しの赤み)。
fn moon_tint(moon: &Moon) -> C3 {
    let bright = moon.brightness();
    std::array::from_fn(|k| bright * (band(k) / 550.0).powf(MOON_REDDEN))
}

/// 夜光の層を高さ `elevation`(度)に見たときの、天頂に対する層の長さ(van Rhijn 1921)。
fn van_rhijn(elevation: Degrees) -> f32 {
    let ratio = GROUND_RADIUS / (GROUND_RADIUS + AIRGLOW_HEIGHT);
    let cos = elevation.cos();
    1.0 / (1.0 - ratio * ratio * cos * cos).max(1e-6).sqrt()
}

/// まわりの夜光の平均(天頂を 1。斜めほど明るい van Rhijn の式を半球の立体角で平均すると 2.5、地平の近くは空気で弱まるので 2)。
const AIRGLOW_MEAN: f32 = 2.0;

/// 夜光の帯ごとの光(太陽の分光で割った、目の感じ方で天頂の明るさが 1 の割合)。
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

/// 光の明るさ(`Rgb::luma`)。
#[must_use]
pub fn luma(c: impl Into<Rgb>) -> f32 {
    c.into().luma()
}

/// エアロゾルの位相関数(Cornette–Shanks、偏り g は `FORWARD_G`。全ての向きで積分すると 1)。
fn mie_phase(nu: f32) -> f32 {
    let g = FORWARD_G;
    let k = 3.0 / (8.0 * std::f32::consts::PI) * (1.0 - g * g) / (2.0 + g * g);
    k * (1.0 + nu * nu) / (1.0 + g * g - 2.0 * g * nu).max(1e-4).powf(1.5)
}

/// 半径 `r`・向き `mu` から道のり `t` 進んだ所の地面からの高さ(km)。
fn height_along(r: f32, mu: f32, t: f32) -> f32 {
    (t * t + 2.0 * r * mu * t + r * r).sqrt() - GROUND_RADIUS
}

/// 道のり `t` 進んだ所の半径と、そこでの日の向き(Bruneton 2017 の式)。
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

/// 空気を抜ける割合の表の座標(Bruneton 2017): `x_mu` は上の端までの道のりを、`x_r` は地平線までの道のりを等分。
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

/// 表を線形に読む(`u`・`v` は 0〜1、端の升の真ん中が 0 と 1)。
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
