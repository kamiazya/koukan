//! 地表近くの風: 高さごとの平均の風速(対数則)・乱れの強さ(Eurocode)・水面が波立つ度合い。

use koukan_util::units::{Meters, MetersPerSecond, Share};

/// 地面の粗さ(m。庭の芝・草と石。開けた草地 0.03〜0.1)と、天気の知らせの風を測る高さ(m)。
pub const ROUGHNESS: Meters = Meters(0.05);
pub const REPORT_HEIGHT: Meters = Meters(10.0);
/// 突風が風下へ流れる速さ(平均の風速に対する割合)。
pub const CARRY: f32 = 0.8;
/// 水面が細かく波立ち始める・立ちそろう瞬間風速(m/秒。細かい波は 1 m/秒ほどから立ち、2 m/秒を超えると水面のあちこちに広がる。
/// 湖の突風の斑 `tsukuba::gusts` も使う)。
const RUFFLE_ONSET: f32 = 0.9;
const RUFFLE_FULL: f32 = 2.4;

/// 水面のすぐ上の瞬間風速 `speed`(m/秒)で、水面が細かく波立つ度合い。波立った所は映り込みが崩れる。
#[must_use]
pub fn ruffle(speed: MetersPerSecond) -> Share {
    Share::smoothstep(RUFFLE_ONSET, RUFFLE_FULL, speed.0)
}

/// 地上 10 m の風速 `u10` のときの、高さ `height`(m)の平均の風速。`shelter` は塀・生け垣・鉢の縁で弱まる割合(0〜1)。
#[must_use]
pub fn mean_at(u10: MetersPerSecond, height: Meters, shelter: f32) -> MetersPerSecond {
    let z = height.max(ROUGHNESS * 2.0);
    u10 * (z / ROUGHNESS).ln() / (REPORT_HEIGHT / ROUGHNESS).ln() * (1.0 - shelter.clamp(0.0, 1.0))
}

/// 乱れの強さを測る高さの下限(m。Eurocode の最低の高さ: 地面の粗さ 0.05 m の区分 II では 2 m)と、乱れの強さの上限。
pub const LOWEST: Meters = Meters(2.0);
const MOST_TURBULENT: f32 = 0.6;

/// 高さ `height`(m)の乱れの強さ(揺れの標準偏差 ÷ 平均。Eurocode の I(z) = 1 / ln(z / z0))。
#[must_use]
pub fn intensity(height: Meters) -> f32 {
    (1.0 / (height.max(LOWEST) / ROUGHNESS).ln()).min(MOST_TURBULENT)
}
