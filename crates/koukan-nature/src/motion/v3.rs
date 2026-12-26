//! Arithmetic on three numbers (positions, velocities, directions).
//!
//! The type stays a plain `[f32; 3]`, so other code can read it directly; the operations are
//! methods of this trait.

/// Three numbers (in meters for a position, with y up).
pub type V3 = [f32; 3];

/// Arithmetic on [`V3`].
pub trait Vec3 {
    #[must_use]
    fn add(self, b: Self) -> Self;
    #[must_use]
    fn sub(self, b: Self) -> Self;
    #[must_use]
    fn scale(self, k: f32) -> Self;
    /// Multiplies each axis by its own factor.
    #[must_use]
    fn mul(self, k: Self) -> Self;
    #[must_use]
    fn dot(self, b: Self) -> f32;
    #[must_use]
    fn length(self) -> f32;
    /// Scales to length 1. None if the length is 1e-6 or less.
    #[must_use]
    fn normalize(self) -> Option<Self>
    where
        Self: Sized;
}

impl Vec3 for V3 {
    fn add(self, b: Self) -> Self {
        [self[0] + b[0], self[1] + b[1], self[2] + b[2]]
    }

    fn sub(self, b: Self) -> Self {
        [self[0] - b[0], self[1] - b[1], self[2] - b[2]]
    }

    fn scale(self, k: f32) -> Self {
        [self[0] * k, self[1] * k, self[2] * k]
    }

    fn mul(self, k: Self) -> Self {
        [self[0] * k[0], self[1] * k[1], self[2] * k[2]]
    }

    fn dot(self, b: Self) -> f32 {
        self[0] * b[0] + self[1] * b[1] + self[2] * b[2]
    }

    fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    fn normalize(self) -> Option<Self> {
        let l = self.length();
        (l > 1e-6).then(|| self.scale(1.0 / l))
    }
}
