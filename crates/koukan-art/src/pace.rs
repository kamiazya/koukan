//! Chooses the frame rate from the speed of what moves in the picture, for a scene to look at, where drawing no more
//! frames than the eye needs saves power.
//!
//! For each frame the renderer projects the positions of the moving things to pixels and gives them to [`Motion`],
//! which keeps the speed of the fastest (pixels per second). [`Rates::fps`] gives the smallest frame rate at which that
//! thing moves no more than a given number of pixels per frame. The caller chooses the range of the rates and that
//! number.

use koukan_util::units::Seconds;
use std::time::Instant;

use glam::{Mat4, Vec3};

/// The range of the frame rates, and how far a thing may move per frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    /// The lowest frame rate (frames per second).
    pub least: u32,
    /// The highest frame rate (frames per second).
    pub full: u32,
    /// How far a thing may move per frame (pixels, above 0). The smaller, the smoother it looks.
    pub step_px: f32,
}

impl Rates {
    /// The smallest frame rate in the range at which a thing with the speed `speed` (pixels per second) moves no more
    /// than `step_px` pixels per frame. Never below `floor`, and never above `full` (the rate if the speed is not a
    /// number).
    #[must_use]
    pub fn fps(&self, speed: f32, floor: u32) -> u32 {
        let want = (speed / self.step_px).ceil();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "clamped to 0 to the highest rate"
        )]
        let by_motion = if want.is_finite() {
            want.clamp(0.0, self.full as f32) as u32
        } else {
            self.full
        };
        by_motion.max(self.least).max(floor).min(self.full)
    }
}

/// The time constant for slowing down after a fast movement (seconds; the frame rate does not drop
/// at once when a fast thing stops for a moment).
const SETTLE: f32 = 0.6;
/// A thing that moves further than this in one frame (a fraction of the diagonal of the picture) is
/// taken as placed anew and is not measured, such as one that leaves at one edge and enters at
/// another. Measured, it would always give the highest frame rate.
const JUMP: f32 = 0.15;
/// How often the speed is logged (seconds).
const REPORT_SECONDS: f32 = 5.0;
/// A longer time than this between two frames is taken as a pause and is not measured (seconds).
const GAP: f32 = 0.5;

/// The speed of what moves in the picture.
#[derive(Clone, Debug, Default)]
pub struct Motion {
    prev: Vec<[f32; 2]>,
    now: Vec<[f32; 2]>,
    /// The diagonal of the picture in pixels (a thing that moves more than [`JUMP`] times this in
    /// one frame is taken as placed anew and is not measured).
    diagonal: f32,
    last: Option<Instant>,
    speed: f32,
    /// For the log every 5 seconds: the time of the last
    /// entry, the sum of the speeds and the number of frames since then, and the highest speed.
    logged: Option<Instant>,
    sum: f32,
    frames: u32,
    peak: f32,
    /// A fixed time between frames (a tool that draws faster than the clock would measure too high
    /// a speed).
    fixed_dt: Option<f32>,
}

impl Motion {
    /// Starts a frame. Add the positions of the moving things with [`Self::add`], and end the frame
    /// with [`Self::finish`].
    pub fn begin(&mut self, width: f32, height: f32) {
        self.now.clear();
        self.diagonal = width.hypot(height);
    }

    /// Projects the world position `p` through the camera `view_proj` to a picture of `width` ×
    /// `height` pixels and adds it (a position behind the camera is not added).
    pub fn add(&mut self, view_proj: Mat4, p: Vec3, width: f32, height: f32) {
        if let Some(px) = project(view_proj, p, width, height) {
            self.now.push(px);
        }
    }

    /// Ends the frame at the time `at`. If it has as many things as the frame before, keeps the
    /// speed of the one that moved furthest.
    pub fn finish(&mut self, at: Instant) {
        let dt = match self.fixed_dt {
            Some(dt) => dt,
            None => self.last.map_or(0.0, |l| at.duration_since(l).as_secs_f32()),
        };
        self.last = Some(at);
        if dt > 0.0 && dt < GAP && self.prev.len() == self.now.len() {
            let fastest = self
                .prev
                .iter()
                .zip(&self.now)
                .map(|(a, b)| (b[0] - a[0]).hypot(b[1] - a[1]))
                .filter(|&d| d < self.diagonal * JUMP)
                .fold(0.0f32, f32::max)
                / dt;
            // Rises at once, falls slowly
            self.speed = fastest.max(self.speed * (-dt / SETTLE).exp());
        }
        std::mem::swap(&mut self.prev, &mut self.now);
        self.report(at);
    }

    #[expect(clippy::cast_precision_loss, reason = "at most some hundreds of frames")]
    fn report(&mut self, at: Instant) {
        self.sum += self.speed;
        self.frames += 1;
        self.peak = self.peak.max(self.speed);
        let since = *self.logged.get_or_insert(at);
        if at.duration_since(since).as_secs_f32() >= REPORT_SECONDS {
            let mean = self.sum / self.frames.max(1) as f32;
            log::info!(
                "movement in the picture (5 s): mean {mean:.0} px/s, fastest {:.0} px/s",
                self.peak
            );
            self.logged = Some(at);
            self.sum = 0.0;
            self.frames = 0;
            self.peak = 0.0;
        }
    }

    /// Measures with a fixed time of `dt` between frames (for offline tools, not for a live
    /// display).
    pub const fn fixed_step(&mut self, dt: Seconds) {
        let dt = dt.0;
        self.fixed_dt = Some(dt);
    }

    /// The speed of the fastest thing (pixels per second).
    #[must_use]
    pub const fn speed(&self) -> f32 {
        self.speed
    }
}

/// Projects the world position `p` to a picture of `width` × `height` pixels (None behind the
/// camera).
#[must_use]
pub fn project(view_proj: Mat4, p: Vec3, width: f32, height: f32) -> Option<[f32; 2]> {
    let c = view_proj * p.extend(1.0);
    (c.w > f32::EPSILON).then(|| [(c.x / c.w * 0.5 + 0.5) * width, (0.5 - c.y / c.w * 0.5) * height])
}

#[cfg(test)]
mod tests {
    use super::Rates;

    const RATES: Rates = Rates {
        least: 10,
        full: 60,
        step_px: 2.0,
    };

    // 50 pixels per second at 2 pixels per frame need 25 frames
    #[test]
    fn the_rate_follows_the_speed_within_the_range() {
        assert_eq!(RATES.fps(50.0, 0), 25);
        assert_eq!(RATES.fps(0.0, 0), 10);
        assert_eq!(RATES.fps(1e6, 0), 60);
        assert_eq!(RATES.fps(f32::NAN, 0), 60);
    }

    #[test]
    fn the_floor_raises_the_rate_up_to_the_highest() {
        assert_eq!(RATES.fps(0.0, 24), 24);
        assert_eq!(RATES.fps(0.0, 99), 60);
    }
}
