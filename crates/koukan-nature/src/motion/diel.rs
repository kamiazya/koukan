//! Life by day and night. [`activity`] gives how active a species is, from its active hours
//! ([`Rhythm`]) and the present light (how much it is day, and how much it is dawn or dusk). Many
//! fish of the open water and of coral reefs swim by day and rest near cover or near the bottom at
//! night; others, such as cardinalfishes, hover near cover by day and spread out to swim in the
//! dark. Callers can use the activity to change the speed, the time between changes of target, and
//! the swimming depth.

/// The hours in which a species is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rhythm {
    /// By day.
    Diurnal,
    /// By night (rests near cover by day).
    Nocturnal,
    /// At dawn and dusk.
    Crepuscular,
    /// At all hours (as jellyfish).
    Always,
}

/// The present light: `day` is 0 at night and 1 by day, and `dusk` is how much it is dawn or dusk
/// (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    pub day: f32,
    pub dusk: f32,
}

impl Light {
    /// Midday, the default.
    pub const NOON: Self = Self { day: 1.0, dusk: 0.0 };
}

impl Default for Light {
    fn default() -> Self {
        Self::NOON
    }
}

/// Activity at rest (a resting fish still moves its fins and turns a little).
pub const RESTING: f32 = 0.25;
/// How awake a crepuscular species is outside dawn and dusk (0 to 1, before [`RESTING`] is
/// applied).
const CREPUSCULAR_BASE: f32 = 0.45;

/// Activity of a species with the hours `rhythm` in the light `light` ([`RESTING`] to 1; values of
/// the light outside 0 to 1 are clamped). A diurnal species goes from [`RESTING`] at night to 1 by
/// day, a nocturnal one the other way round, a crepuscular one reaches 1 when `dusk` is 1, and one
/// that is always active stays at 1.
#[must_use]
pub fn activity(rhythm: Rhythm, light: Light) -> f32 {
    let day = light.day.clamp(0.0, 1.0);
    let awake = match rhythm {
        Rhythm::Diurnal => day,
        Rhythm::Nocturnal => 1.0 - day,
        Rhythm::Crepuscular => CREPUSCULAR_BASE + (1.0 - CREPUSCULAR_BASE) * light.dusk.clamp(0.0, 1.0),
        Rhythm::Always => 1.0,
    };
    RESTING + (1.0 - RESTING) * awake
}

/// How much a body rests at the given [`activity`] (0 is awake, 1 is fully at rest). Useful for
/// moving it toward the bottom.
#[must_use]
pub fn rest(activity: f32) -> f32 {
    ((1.0 - activity) / (1.0 - RESTING)).clamp(0.0, 1.0)
}
