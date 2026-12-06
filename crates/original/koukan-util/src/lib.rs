//! 分野によらない小さな道具箱。道具ごとに feature を 1 つ持ち、既定では何も入らない。
//! 空・水・絵などの意味を持つ型はここに置かない(それぞれの部品に置く)。
//!
//! | 道具 | feature | 中身 |
//! |---|---|---|
//! | [`rng`] | `rng` | 種から決まる乱数(`xoshiro128++`)と番号を散らす混ぜ方 |
//! | [`density`] | `density` | PBT の入力の分布の確かめ(`density_check!`) |
//! | [`digest`] | `digest` | 状態の要約(FNV-1a)と、`Debug` の文字からの要約 |
//! | [`units`] | `units` | 単位の型(度・ラジアン・方角) |

/// README の Rust の例をテストとして動かす(説明と API がずれないように)。
#[cfg(all(doctest, feature = "rng"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

#[cfg(feature = "density")]
pub mod density;
#[cfg(feature = "digest")]
pub mod digest;
#[cfg(feature = "rng")]
pub mod rng;
#[cfg(feature = "units")]
pub mod units;
