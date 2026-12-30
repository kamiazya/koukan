//! Looping motion. When a period is set, rates are rounded to a whole number of cycles per period, so motion
//! returns to its start after one period, for example for looping videos. Without a period nothing changes. The
//! period is stored per thread (`thread_local`).
//!
//! The return is exact only without rounding. In `f32` it is slightly off; for a video that repeats without any
//! difference, play the frames of one period again. [`Gusts::unit`](super::gusts::Gusts::unit), which has a standard
//! deviation of 1, differed one period later by up to about 1e-4 for a period of 60 s, and 1e-3 for 600 s. These are
//! the largest differences measured, rounded up, in random winds of 0.5 to 20 m/s at random times in the first period.
//! Longer periods, later times and a faster pace can make them larger.

use std::cell::Cell;

thread_local! {
    static PERIOD: Cell<f32> = const { Cell::new(0.0) };
}

/// Sets the loop period in seconds, which must be finite. `None`, zero or a negative value turns looping off.
pub fn set_period(seconds: Option<f32>) {
    PERIOD.with(|p| p.set(seconds.filter(|s| *s > 0.0).unwrap_or(0.0)));
}

/// Loop period (s), or `None` when looping is off.
#[must_use]
pub fn period() -> Option<f32> {
    let p = PERIOD.with(Cell::get);
    (p > 0.0).then_some(p)
}

/// Rounds `rate` (advance per second, where one cycle is `cycle`) to a whole number of cycles per loop period.
/// Rates below half a cycle per period become 0. Returns `rate` unchanged when looping is off or `cycle` is not
/// positive.
#[must_use]
pub fn rate(rate: f32, cycle: f32) -> f32 {
    match period() {
        Some(t) if cycle > 0.0 => (rate * t / cycle).round() * cycle / t,
        _ => rate,
    }
}
