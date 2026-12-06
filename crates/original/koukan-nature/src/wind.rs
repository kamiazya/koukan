//! 地表近くの風の物理: 高さごとの平均の風速(対数則)・乱れの強さ(Eurocode)・水面が波立つ度合い [`profile`]、種から決まる瞬間風速の場
//! [`Gusts`]、くり返しの動きのための周期 `looping`。景色は知らない。

pub mod aloft;
pub mod gusts;
pub mod looping;
pub mod profile;

pub use gusts::{Gusts, Instant};
pub use profile::{CARRY, LOWEST, REPORT_HEIGHT, ROUGHNESS, intensity, mean_at, ruffle};
