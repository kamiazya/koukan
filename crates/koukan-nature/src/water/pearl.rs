//! Oxygen bubbles on the leaves of water plants (photosynthesis; known as pearling).
//!
//! In sunlight a small bubble forms on a leaf and grows. Its volume increases linearly with time, so its diameter
//! follows the cube root. When buoyancy exceeds adhesion it detaches and rises. The sunlight needed, the time to
//! detach and the size at detachment differ from bubble to bubble, so stronger sun means more leaves with
//! bubbles. No state is kept: the same key, sunlight and time give the same bubble.
//!
//! In still water a detached bubble rises straight up with [`still_rise`]. Bubbles of 2 to 4 mm wobble slowly on
//! the way in contaminated water (like the path of a rigid sphere; Clift, Grace and Weber 1978). In a stream, use
//! [`super::drift`].

use super::drift::rise_speed;
use koukan_util::rng::Rng;
use koukan_util::units::Seconds;

/// Ranges from which each bubble draws its values: the sunlight needed to form (0 to 1), the time until it
/// detaches (s), and its diameter at detachment (mm; oxygen bubbles on leaves detach at about 1 to 3 mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pearling {
    pub sun: (f32, f32),
    pub every: (f32, f32),
    pub mm: (f32, f32),
}

impl Pearling {
    /// State of the bubble with random key `key` under sunlight `sun` at time `seconds`, or `None` if the sun is
    /// too weak.
    #[must_use]
    pub fn at(&self, key: u64, sun: f32, seconds: Seconds) -> Option<Pearl> {
        let seconds = seconds.0;
        let mut r = Rng::new(key);
        let need = self.sun.0 + (self.sun.1 - self.sun.0) * r.next_f32();
        if sun < need {
            return None;
        }
        let every = self.every.0 + (self.every.1 - self.every.0) * r.next_f32();
        let largest = self.mm.0 + (self.mm.1 - self.mm.0) * r.next_f32();
        let phase = every * r.next_f32();
        let round = ((seconds + phase) / every).floor();
        let since = seconds + phase - round * every;
        Some(Pearl {
            key,
            growing: largest * (since / every).cbrt(),
            largest,
            round,
            left: round * every - phase,
        })
    }
}

/// State of a bubble at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Pearl {
    /// Random key of the bubble. [`Self::seed`] gives the seed for the path of the detached one.
    pub key: u64,
    /// Diameter of the bubble growing on the leaf (mm).
    pub growing: f32,
    /// Diameter at detachment (mm).
    pub largest: f32,
    /// Number of the current cycle, and the time at which the previous cycle's bubble detached (s).
    pub round: f32,
    pub left: f32,
}

impl Pearl {
    /// Seed for the path of the bubble that detached at the end of the previous cycle; differs from cycle to
    /// cycle.
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.key ^ u64::from(self.round.to_bits())
    }
}

/// Offset (m) from the point of detachment of a bubble of diameter `mm`, `since` seconds after it detached in
/// still water: it rises along y and wobbles slightly sideways. `seed` selects the path.
#[must_use]
pub fn still_rise(mm: f32, since: f32, seed: u64) -> [f32; 3] {
    let mut r = Rng::new(seed);
    let turn = std::f32::consts::TAU * r.next_f32();
    let pace = WOBBLE_HZ.0 + (WOBBLE_HZ.1 - WOBBLE_HZ.0) * r.next_f32();
    // The wobble starts small and reaches its full width once the bubble is up to speed.
    let reach = WOBBLE * mm * 0.001 * (since / WOBBLE_GROW).min(1.0);
    let a = turn + std::f32::consts::TAU * pace * since;
    [reach * a.cos(), rise_speed(mm) * since, reach * a.sin()]
}

/// Amplitude of the sideways wobble (in diameters), range of its frequency (Hz), and the time it takes to develop
/// (s).
const WOBBLE: f32 = 0.8;
const WOBBLE_HZ: (f32, f32) = (2.0, 3.0);
const WOBBLE_GROW: f32 = 0.15;
