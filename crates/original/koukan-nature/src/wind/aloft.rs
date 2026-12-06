//! 雲の高さの風(地上の風から境界層の回りと偏西風で推す)。

/// 地上 10 m の風から雲の高さの風へ: 境界層の摩擦がなくなる分だけ速く、北半球では右へ回る(エクマンの螺旋。陸の上で 30° ほど、
/// 速さ 1.8 倍ほど)。
pub const ALOFT_VEER: f32 = 30.0;
pub const ALOFT_GAIN: f32 = 1.8;
/// 境界層の上の、南北の気温差でつく西風(温度風)の 1 km あたりの増え方(m/秒): 日本の上空は冬に偏西風(ジェット気流)が強く、夏は北へ
/// 退いて弱い(館野の高層の平年値で、冬の 300 hPa(9 km)が 60 m/秒ほど・夏は 15〜20 m/秒ほど)。境界層の上 [`ALOFT_BASE`] m から増える。
pub const SHEAR_WINTER: f32 = 6.0;
pub const SHEAR_SUMMER: f32 = 1.8;
pub const ALOFT_BASE: f32 = 1000.0;
/// 偏西風がいちばん強い年の中の日(1 月の終わり)。
const SHEAR_PEAK_DAY: f32 = 30.0;

/// 高さ `height` m の雲を流す風(東・北の成分、m/秒): 地上の風の吹いてくる方角 `from` と速さ `speed` (m/秒)、
/// 年の中の日 `day_of_year` から。天気の知らせは地上の風しか出さないので、上の風は境界層の回りと偏西風で推す: 低い雲は地上の風を右へ
/// 回して速く、高い雲ほど西風に寄る(冬のすじ雲は地上の風の向きによらず東へ速く流れる)。
#[must_use]
pub fn aloft(
    from: koukan_util::units::Bearing,
    speed: koukan_util::units::MetersPerSecond,
    height: f32,
    day_of_year: i32,
) -> [f32; 2] {
    let speed = speed.0;
    let toward = (from.degrees().0 + 180.0 + ALOFT_VEER).to_radians();
    let geo = speed.max(0.0) * ALOFT_GAIN;
    let day = f32::from(u16::try_from(day_of_year.rem_euclid(366)).unwrap_or(0));
    let season = ((day - SHEAR_PEAK_DAY) / 365.0 * std::f32::consts::TAU).cos();
    let shear = SHEAR_SUMMER + (SHEAR_WINTER - SHEAR_SUMMER) * (season + 1.0) / 2.0;
    let west = shear * (height - ALOFT_BASE).max(0.0) / 1000.0;
    [geo * toward.sin() + west, geo * toward.cos()]
}
