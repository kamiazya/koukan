//! 景色を描くための自然。分野ごとに feature を1 つ持ち、既定では何も入らない。景色(器・魚・水草・アプリの画面)は知らない。
//!
//! | 分野 | feature | 中身 |
//! |---|---|---|
//! | [`sky`] | `sky` | 太陽と月・暦・空の光・空の色(散乱)・雲・霧・虹・光環・星・天気を受け取る式 |
//! | [`water`] | `water` | 水面の高さの升目・波紋・渦・風の波とさざ波・水の中の光(風の式を使う) |
//! | [`wind`] | `wind` | 高さごとの風速(対数則)・乱れの強さ・瞬間風速の場 |
//! | [`motion`] | `motion` | 泳ぐ体・頭と部品・群れ(boids)・時計・向きの変え方(弧を描いて曲がる)。`watch` で決まりを毎歩見張る |
//! | [`season`] | `season` | 落葉樹の紅葉の進み・春の暖かさの積算(芽吹き・花・蛍)。空の平年の気温と積雪の式を使う |
//! | [`plant`] | `plant` | 植物の形: 生育の型(株立ちの草など)と育ち具合から、茎・葉・穂の骨組みを育てる |
//!
//! ほかに `wesl`(選んだ分野のシェーダの部品を WESL のパッケージで)・`gpu`(水面の升目を wgpu で進める)。
//! 分野どうしは `water` → `wind` と `season` → `sky` だけを使う(空は水も風も知らない)。

/// README の Rust の例をテストとして動かす(説明と API がずれないように)。
#[cfg(all(doctest, feature = "sky", feature = "water", feature = "season"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

/// 分野をまたぐ小さな数の道具(なめらかな曲線・数の変換・角度の折り返し)。
#[cfg(any(feature = "sky", feature = "water"))]
mod math;
#[cfg(feature = "motion")]
pub mod motion;
#[cfg(feature = "plant")]
pub mod plant;
#[cfg(feature = "season")]
pub mod season;
#[cfg(feature = "sky")]
pub mod sky;
#[cfg(feature = "water")]
pub mod water;
#[cfg(feature = "wind")]
pub mod wind;

// 分野ごとのシェーダの部品の WESL のパッケージ(feature `wesl` とその分野を選んだときだけ。build.rs が作る)。使う側の build.rs が
// `koukan_nature::koukan_sky::PACKAGE` をリゾルバに足し、`import koukan_sky::clear::dome_clear;` のように読む。
#[cfg(all(feature = "wesl", feature = "sky"))]
wesl_core::wesl_pkg!(pub koukan_sky);
#[cfg(all(feature = "wesl", feature = "water"))]
wesl_core::wesl_pkg!(pub koukan_water);
