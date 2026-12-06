//! 水面の小さな波(さざ波・波紋)の速さ。
//!
//! 水の表面の波は、重力と表面張力の両方で戻る(capillary-gravity wave)。分散の式 ω² = g k + (σ/ρ) k³(深い水。k = 2π/λ)から、
//! 山の進む速さ(位相速度 ω/k)と、波の群れ(輪の前の縁)の進む速さ(群速度 dω/dk)を出す。位相速度がいちばん遅いのは波長 約 1.7 cm で
//! 約 23 cm/秒(水と空気の境目のよく知られた値)。輪の前の縁は群速度で広がる。
//!
//! 器ごとの違いは、器の座標の 1 が何 m か([`Ripples::unit`])だけ。睡蓮鉢(半径 22.5 cm)も鯉の池(半径 200 cm)も同じ式で、
//! 同じ cm/秒・同じ cm の輪になる。
//! 出典: Lamb「Hydrodynamics」§267(表面張力のある波の分散)、Lighthill「Waves in Fluids」3.3。水の値は 20 ℃。
use koukan_util::units::Meters;
use std::f32::consts::TAU;

/// 重力の加速度(m/秒²)・水の表面張力(N/m)・水の密度(kg/m³)。
pub const GRAVITY: f32 = 9.81;
pub const SURFACE_TENSION: f32 = 0.0728;
pub const DENSITY: f32 = 1000.0;

/// 大きさの倍率 1 の輪の波長(m)。指で触る・魚が水面をつつく・虫が落ちる輪(さざ波の目に見える縞の間隔、2〜4 cm)。
/// 雨の輪は大きさの倍率が小さく(0.45〜0.8)、波長もそれに比べて短い(1.4〜2.4 cm)。しぶきは 0.3(約 0.9 cm)。
pub const RING_WAVELENGTH: f32 = 0.03;
/// 大きさの倍率 1 の輪が、見えなくなるまでに広がる距離(m)。輪は広がるほど低くなり(エネルギーが周に薄まる)、
/// 表面張力の波は粘りでも早く弱まるので、指先で触った輪が見えるのは 15〜20 cm ほど(前は 35 cm で、睡蓮鉢(半径 22.5 cm)を横切った)。
pub const RING_REACH: f32 = 0.17;
/// 輪のはじめの半径(m。指先・魚の口・雨粒の大きさほど)。
pub const RING_START: f32 = 0.004;

/// 波長 `wavelength`(m)の角振動数(ラジアン/秒)。
#[must_use]
pub fn omega(wavelength: f32) -> f32 {
    let k = TAU / wavelength.max(1e-4);
    (GRAVITY * k + SURFACE_TENSION / DENSITY * k * k * k).sqrt()
}

/// 波長 `wavelength`(m)の山の進む速さ(m/秒)。
#[must_use]
pub fn phase_speed(wavelength: f32) -> f32 {
    let k = TAU / wavelength.max(1e-4);
    omega(wavelength) / k
}

/// 波長 `wavelength`(m)の波の群れの進む速さ(m/秒。輪の前の縁が広がる速さ)。dω/dk = (g + 3 (σ/ρ) k²) / (2 ω)。
#[must_use]
pub fn group_speed(wavelength: f32) -> f32 {
    let k = TAU / wavelength.max(1e-4);
    (GRAVITY + 3.0 * SURFACE_TENSION / DENSITY * k * k) / (2.0 * omega(wavelength))
}

/// 器ごとの波紋の大きさ(器の座標の 1 が [`Ripples::unit`] m)。
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Ripples {
    pub unit: f32,
}

impl Ripples {
    /// 器の座標の 1 が [`unit`] m の器。
    #[must_use]
    pub const fn new(unit: f32) -> Self {
        Self { unit }
    }

    /// 大きさの倍率 `scale` の輪の波長(m)。
    #[must_use]
    pub fn wavelength(scale: f32) -> f32 {
        RING_WAVELENGTH * scale.max(0.05)
    }

    /// 大きさの倍率 `scale` の輪が広がる速さ(器の座標 / 秒)。
    #[must_use]
    pub fn grow(&self, scale: f32) -> f32 {
        group_speed(Self::wavelength(scale)) / self.unit.max(1e-4)
    }

    /// 大きさの倍率 `scale` の輪の寿命(秒。見えなくなる距離まで広がるのにかかる時間)。
    #[must_use]
    pub fn life(scale: f32) -> f32 {
        RING_REACH * scale.max(0.05) / group_speed(Self::wavelength(scale))
    }

    /// 輪のはじめの半径(器の座標)。
    #[must_use]
    pub fn start(&self, scale: f32) -> f32 {
        RING_START * scale.max(0.05) / self.unit.max(1e-4)
    }

    /// 長さ `meters` を器の座標に。
    #[must_use]
    pub fn units(&self, meters: Meters) -> f32 {
        meters.0 / self.unit.max(1e-4)
    }
}
