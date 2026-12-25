//! 瞬間風速の場: 平均の風速のまわりの乱れ(Eurocode のスペクトル)を、種から決まる波の重ね合わせで作る。

use crate::wind::looping;
use crate::wind::profile::{CARRY, LOWEST, ROUGHNESS, intensity, mean_at};
use koukan_util::units::{Meters, MetersPerSecond, Seconds};

/// 瞬間風速を作る部品。
///
/// - 天気の知らせの風速は、地上 10 m の **10 分間の平均**(気象機関の決まり。Open-Meteo の `wind_speed_10m` も平均の値)。その場の風は
///   平均のまわりで大きく揺れ、地面の近くほど乱れが強い: 乱れの強さ(揺れの標準偏差 ÷ 平均)I(z) = 1 / ln(z / z0)
///   (Eurocode EN 1991-1-4 の 4.4。2 m より下は 2 m と同じ 0.27、10 m で 0.19)。
/// - 揺れの周期の分け方は、同じ Eurocode の付録 B のスペクトル f·S(f)/σ² = 6.8 fL/U / (1 + 10.2 fL/U)^(5/3)(L は乱れの大きさ
///   L(z) = 300 (z/200)^α、α = 0.67 + 0.05 ln z0)。地面の近くのそよ風では 1〜2 分のうねりが主で、強まったり、ほとんどやんだりする
///   (前の作りは周期 12 秒まで・乱れ 0.35 で、いつも同じほど吹いて川のようだった)。
/// - 揺れは周期を対数で並べた波の重ね合わせ(スペクトルの重みで大きさを決め、位相と周期の少しのずれは種から決める。同じ種・同じ時刻なら同じ風)。
///   向きの揺れは横の揺れ(縦の 0.75 倍)から。突風は風とともに風下へ流れるので、風下の物ほど遅れて揺れる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gusts {
    seed: u64,
}

/// その場・その時の風: 風速(m/秒)と、平均の風の向きからのずれ(ラジアン。左回りが正)。
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Instant {
    pub speed: MetersPerSecond,
    pub turn: f32,
}

/// 重ねる波の数・いちばん長い周期と短い周期(秒)。
const WAVES: u16 = 24;
const LONGEST: f32 = 600.0;
const SHORTEST: f32 = 0.7;
/// 乱れの強さを測る高さの下限(m。Eurocode の最低の高さ: 地面の粗さ 0.05 m の区分 II では 2 m。これより低い所はその値を使う。
/// 0.3 m では地面すれすれで 0.56 になり、低い所の物が揺れすぎる)・乱れの強さの上限・乱れの大きさを測る高さの下限(m)。
const SCALE_LOWEST: Meters = LOWEST;
/// 横の揺れの、縦の揺れに対する割合(地面の近くの風の測り。σv ≈ 0.75 σu)。
const CROSS: f32 = 0.75;
/// スペクトルの式の数(Eurocode の付録 B)と、乱れの大きさの基準(m)・その高さ(m)。
const SPECTRUM_A: f32 = 6.8;
const SPECTRUM_B: f32 = 10.2;
const SCALE_REF: f32 = 300.0;
const SCALE_HEIGHT: Meters = Meters(200.0);
/// 周期の大きさの決め方に使う風の下限(m/秒。無風でも、そよぐ時間の流れは決める)。
const SLOWEST: f32 = 0.5;

impl Gusts {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { seed }
    }

    /// 高さ `height`(m)の、その高さの平均の風速 `mean`(m/秒。[`mean_at`])の所の、`seconds` 秒の風。`downwind` は風下へ向かう
    /// 位置(m)で、突風はそこへ遅れて届く。
    #[must_use]
    pub fn at(self, mean: MetersPerSecond, height: Meters, seconds: Seconds, downwind: Meters) -> Instant {
        let seconds = seconds.0;
        let mean = mean.0;
        if mean <= 0.0 {
            return Instant {
                speed: MetersPerSecond::ZERO,
                turn: 0.0,
            };
        }
        let t = seconds - downwind.0 / (mean * CARRY).max(SLOWEST);
        let i = intensity(height);
        let along = self.unit(MetersPerSecond(mean), height, Seconds(t), 0);
        let across = self.unit(MetersPerSecond(mean), height, Seconds(t), 1);
        let u = (mean * (1.0 + i * along)).max(0.0);
        let v = mean * i * CROSS * across;
        Instant {
            speed: MetersPerSecond(u.hypot(v)),
            turn: v.atan2(u.max(f32::EPSILON)),
        }
    }

    /// 天気の知らせの風 `u10`(m/秒)のときの、高さ `height`(m)・守られる割合 `shelter` の所の、`seconds` 秒のその場の風速
    /// (m/秒。`downwind` は風下へ向かう位置 m)。
    #[must_use]
    pub fn speed(
        self,
        u10: MetersPerSecond,
        height: Meters,
        shelter: f32,
        seconds: Seconds,
        downwind: Meters,
    ) -> MetersPerSecond {
        self.at(mean_at(u10, height, shelter), height, seconds, downwind).speed
    }

    /// 平均 0・標準偏差 1 の揺れ(縦 `part` 0・横 1)。平均の風速 `mean` と高さ `height` で周期の分け方が決まる。0〜1 の強さを
    ///
    #[must_use]
    pub fn unit(self, mean: MetersPerSecond, height: Meters, seconds: Seconds, part: u64) -> f32 {
        self.unit_paced(mean, height, seconds, part, 1.0)
    }

    /// [`Self::unit`] を `pace` 倍の速さで(場所ごとの強弱の速さ。一回りモードでも周期でちょうど戻るように、丸める前に掛ける)。
    #[must_use]
    pub fn unit_paced(self, mean: MetersPerSecond, height: Meters, seconds: Seconds, part: u64, pace: f32) -> f32 {
        let seconds = seconds.0;
        let mean = mean.0;
        let scale = turbulence_scale(height) / mean.max(SLOWEST);
        let step = (LONGEST / SHORTEST).ln() / f32::from(WAVES - 1);
        let (mut out, mut weight) = (0.0_f32, 0.0_f32);
        for k in 0..WAVES {
            let key = self.seed
                ^ part.wrapping_mul(koukan_util::rng::GOLDEN)
                ^ u64::from(k).wrapping_mul(koukan_util::rng::MIX);
            let jitter = (koukan_util::rng::unit_of(key) - 0.5) * step;
            let f = ((1.0 / LONGEST).ln() + step * f32::from(k) + jitter).exp();
            let fl = f * scale;
            // 重み: f·S(f)/σ² × Δ(ln f)(周期を対数で等しく並べたので、Δ(ln f) はどれも同じ)
            let w = SPECTRUM_A * fl / (1.0 + SPECTRUM_B * fl).powf(5.0 / 3.0);
            let omega = looping::rate(std::f32::consts::TAU * f * pace, std::f32::consts::TAU);
            let phase = std::f32::consts::TAU * koukan_util::rng::unit_of(key ^ 0x94d0_49bb_1331_11eb);
            out += w.sqrt() * (omega * seconds + phase).sin();
            weight += w;
        }
        // 標準偏差が 1 になるように(波 1 つの分散は大きさ² ÷ 2)
        out * (2.0 / weight.max(f32::EPSILON)).sqrt()
    }
}

// 高さ `height` の乱れの大きさ(m。Eurocode の L(z))
fn turbulence_scale(height: Meters) -> f32 {
    let alpha = 0.67 + 0.05 * ROUGHNESS.0.ln();
    SCALE_REF * (height.max(SCALE_LOWEST) / SCALE_HEIGHT).powf(alpha)
}
