//! Interface for random numbers (the parts of minds read a generator through it).

use koukan_util::rng::Rng;

/// Random numbers from 0 up to but not including 1, and from −1 up to but not including 1.
pub trait Draw {
    fn next_f32(&mut self) -> f32;
    fn signed(&mut self) -> f32;
}

impl Draw for Rng {
    fn next_f32(&mut self) -> f32 {
        Rng::next_f32(self)
    }

    fn signed(&mut self) -> f32 {
        Rng::signed(self)
    }
}
