//! Parts for time: dividing a time step, counting down seconds, easing, and the phase of a tail
//! beat.

use super::draw::Draw;
use koukan_util::units::Seconds;

/// How a time step is divided.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stepping {
    /// Drops what exceeds the limit (steps longer than the limit run slow).
    Truncate { max: Seconds },
    /// Divides a long step into equal steps no longer than `max` (up to rounding). Repeated
    /// subtraction would instead leave a small remainder step, and the motion would depend on how
    /// the time was divided. Steps longer than [`cap`](Self::Subdivide::cap), such as after a
    /// pause, are cut to `cap`.
    Subdivide { max: Seconds, cap: Seconds },
}

/// Longest single step in seconds; longer frames are divided equally. The motion formulas are
/// tested for steps up to 0.1 s.
pub const FRAME_LIMIT: Seconds = Seconds(0.1);
/// Most time one frame may advance, in seconds, so that motion does not jump after a pause. 0.25 s
/// covers two frames at 8 frames per second, so motion keeps real speed at that rate even when a
/// single frame is dropped.
pub const PAUSE_LIMIT: Seconds = Seconds(0.25);
/// The usual division: cuts a frame to [`PAUSE_LIMIT`] and divides it equally if it is longer than
/// [`FRAME_LIMIT`]. Dropping the excess instead would run motion at 80% speed at 8 frames per
/// second.
pub const FRAME: Stepping = Stepping::Subdivide {
    max: FRAME_LIMIT,
    cap: PAUSE_LIMIT,
};

impl Stepping {
    /// The seconds to advance for `dt`: up to `max` when truncating, up to `cap` when subdividing.
    /// None if `dt` is zero, negative or not finite.
    #[must_use]
    pub fn clip(self, dt: Seconds) -> Option<Seconds> {
        (dt > Seconds::ZERO && dt.is_finite()).then(|| match self {
            Self::Truncate { max } => dt.min(max),
            Self::Subdivide { cap, .. } => dt.min(cap),
        })
    }

    /// The seconds to advance for `dt` seconds since the previous frame, or 0 if there is nothing
    /// to advance.
    #[must_use]
    pub fn frame(self, dt: Seconds) -> Seconds {
        self.clip(dt).unwrap_or(Seconds::ZERO)
    }

    /// Divides `dt` seconds and calls `step` for each part. Does not call it if `dt` is zero,
    /// negative or not finite.
    pub fn run(self, dt: Seconds, mut step: impl FnMut(Seconds)) {
        if !(dt > Seconds::ZERO && dt.is_finite()) {
            return;
        }
        match self {
            Self::Truncate { max } => step(dt.min(max)),
            Self::Subdivide { max, cap } => {
                let total = dt.min(cap);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a small number, from 1 to about cap/max"
                )]
                let n = (total / max).ceil().max(1.0) as u32;
                #[expect(clippy::cast_precision_loss, reason = "the count is small enough for f32")]
                let each = total / n as f32;
                for _ in 0..n {
                    step(each);
                }
            }
        }
    }
}

/// Counts down seconds and starts again on reaching zero; the caller decides how long the next
/// count is.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Timer {
    pub left: Seconds,
}

impl Timer {
    #[must_use]
    pub const fn new(left: Seconds) -> Self {
        Self { left }
    }

    /// Counts `dt` seconds. On reaching zero, restarts with `again` and returns true (once per
    /// call; any overshoot is dropped).
    pub fn tick(&mut self, dt: Seconds, again: impl FnOnce() -> Seconds) -> bool {
        self.left -= dt;
        let rang = self.left <= Seconds::ZERO;
        if rang {
            self.left = again();
        }
        rang
    }
}

/// `min` + a random number × `spread`, a common way to choose the next count.
pub fn spread(rng: &mut impl Draw, min: f32, spread: f32) -> f32 {
    min + rng.next_f32() * spread
}

/// Moves `x` toward `to` by the fraction `rate` × `dt`, at most all the way (`rate` is per second
/// and not negative).
pub fn ease(x: &mut f32, to: f32, rate: f32, dt: Seconds) {
    let dt = dt.0;
    *x += (to - *x) * (rate * dt).min(1.0);
}

/// Moves `x` toward `to` by the fraction `dt` / `seconds`, at most all the way. With short steps
/// this approaches `to` exponentially with the time constant `seconds`. The division is kept as
/// written, so the last digits differ from `ease(x, to, 1.0 / seconds, dt)`.
pub fn ease_over(x: &mut f32, to: f32, seconds: Seconds, dt: Seconds) {
    let seconds = seconds.0;
    let dt = dt.0;
    *x += (to - *x) * (dt / seconds).min(1.0);
}

/// Reference frame rate for easing given as a fraction per frame, and the difference from one
/// reference frame, in frames, that still counts as equal (a 1/30 s step computed from timestamps
/// is off by rounding).
pub const EASE_FPS: f32 = 30.0;
const SAME_FRAME: f32 = 1e-3;

/// The fraction to move in `dt` seconds so that easing by `k` per frame at [`EASE_FPS`] looks the
/// same at any frame rate: 1 − (1 − k)^(dt × 30). Using `k` for every frame would be three times
/// slower at 10 frames per second than at 30. A step of 1/30 s, to within `SAME_FRAME`, returns `k`
/// itself.
#[must_use]
pub fn per_frame(k: f32, dt: Seconds) -> f32 {
    let dt = dt.0;
    let frames = (dt * EASE_FPS).max(0.0);
    if (frames - 1.0).abs() <= SAME_FRAME {
        k
    } else {
        1.0 - (1.0 - k).powf(frames)
    }
}

/// Moves `x` toward `to` by the fraction `k` per frame at 30 frames per second (see [`per_frame`]).
pub fn ease_per_frame(x: &mut f32, to: f32, k: f32, dt: Seconds) {
    *x += (to - *x) * per_frame(k, dt);
}

/// Advances the phase of a tail beat (0 to 1, wrapping) for a body of length `length` moving at
/// `speed`, with `per_length` beats per body length travelled. The length must be positive.
#[must_use]
pub fn beat(phase: f32, speed: f32, length: f32, per_length: f32, dt: Seconds) -> f32 {
    let dt = dt.0;
    (phase + speed / length * per_length * dt).fract()
}
