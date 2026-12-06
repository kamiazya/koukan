//! くり返しの動き(一回りモード): 周期を決めると、揺れの速さを「周期の間にちょうど整数回まわる」ように丸め、動きが周期で
//! ちょうど元に戻る(くり返しの動画・パラパラ漫画を作るため)。ふだんは何もしない。周期は糸ごと(`thread_local`)。

use std::cell::Cell;

thread_local! {
    static PERIOD: Cell<f32> = const { Cell::new(0.0) };
}

/// 一回りモードにする(`seconds` 秒の周期。None でふだんに戻す)。
pub fn set_period(seconds: Option<f32>) {
    PERIOD.with(|p| p.set(seconds.filter(|s| *s > 0.0).unwrap_or(0.0)));
}

/// 一回りモードの周期(ふだんは None)。
#[must_use]
pub fn period() -> Option<f32> {
    let p = PERIOD.with(Cell::get);
    (p > 0.0).then_some(p)
}

/// 速さ `rate`(1 秒に進む量。1 回りは `cycle`)を、一回りモードでは周期の間にちょうど整数回まわるように丸める。
#[must_use]
pub fn rate(rate: f32, cycle: f32) -> f32 {
    match period() {
        Some(t) if cycle > 0.0 => (rate * t / cycle).round() * cycle / t,
        _ => rate,
    }
}
