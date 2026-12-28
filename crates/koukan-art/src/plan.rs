//! The steps of making a painting: a painting is made of stages ([`Stage`]), one over the other.
//! The [`Plan`] of a painter says which stages to paint and how much of each. This holds studio
//! practice, such as a rough first pass, or the light in the eyes of a portrait last, as a
//! mechanism that does not depend on the painter. The caller writes the table of each painter.

/// The stages of making a painting (in the order of painting).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Stage {
    /// Draft: the first picture is painted fast with less detail; when it is done, it is painted
    /// over at the detail of the display.
    Draft,
    /// Ground: on a blank canvas, a large flat brush paints everywhere the colour of the mass at
    /// that place. It spreads from where the painter puts the brush. The amount is in seconds.
    Ground,
    /// Block-in: in a large repainting, the strokes of the large colour masses (the base strokes)
    /// are painted together, across the patches. The amount is the time of one base stroke as a
    /// share of the time of a stroke painted on its own (small, because many are laid over each
    /// other).
    BlockIn,
    /// Form: goes round the patches from the one that changes most, and inside a patch paints
    /// stroke by stroke in the order of the painter's hand (every painter with a brush has this).
    Form,
    /// Details: the fine strokes, placed in one more round over the whole picture after the round
    /// of the patches. The amount is a share of the time.
    Details,
    /// Accent: fine strokes much brighter than the colour mass around them, such as the light in an
    /// eye or glitter on water, after everything else. The amount is in seconds and should be
    /// short: the time is fixed, so on a picture with few accents nothing would seem to happen at
    /// the end. Only for painting over an earlier picture: a pixel remembers two colours, the
    /// earlier stroke and the finished one, so a pixel with an accent goes from the stroke just
    /// below it to the accent. On a blank canvas, a white hole would show until the stroke below
    /// arrives; with the ground as the earlier colour, spots of ground would remain until the end.
    Accent,
}

/// A stage and its amount (what the amount measures depends on the [`Stage`]).
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Step {
    pub stage: Stage,
    pub amount: f32,
}

/// The stage `stage` with the amount `amount` (for writing a table of steps).
#[must_use]
pub const fn step(stage: Stage, amount: f32) -> Step {
    Step { stage, amount }
}

/// The steps of a painter (the stages to paint, in order). Without stages, the finished picture is
/// shown as it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plan {
    pub steps: &'static [Step],
}

impl Plan {
    /// The amount of `stage` (0 for a stage that is not in the plan).
    #[must_use]
    pub fn amount(&self, stage: Stage) -> f32 {
        self.steps.iter().find(|s| s.stage == stage).map_or(0.0, |s| s.amount)
    }

    /// Whether `stage` is painted.
    #[must_use]
    pub fn has(&self, stage: Stage) -> bool {
        self.steps.iter().any(|s| s.stage == stage)
    }

    /// The time of one base stroke in the block-in, as a share ([`Stage::BlockIn`]).
    #[must_use]
    pub fn block_in(&self) -> f32 {
        self.amount(Stage::BlockIn)
    }

    /// The share of the time for the last round of details ([`Stage::Details`]; at 0 they are
    /// placed with their patches).
    #[must_use]
    pub fn details(&self) -> f32 {
        self.amount(Stage::Details)
    }

    /// The seconds until all is placed, and the shares of the time for the ground and for the
    /// accent. The ground is only for a picture on a blank canvas (`blank`), the accent only for
    /// one painted over an earlier picture. Both are added to the seconds of the strokes `strokes`
    /// and then turned into shares (with a fixed share, the ground of a short picture would be over
    /// at once).
    #[must_use]
    pub fn frame(&self, strokes: f32, blank: bool) -> (f32, f32, f32) {
        let ground = if blank { self.amount(Stage::Ground) } else { 0.0 };
        let accent = if blank { 0.0 } else { self.amount(Stage::Accent) };
        let total = strokes + ground + accent;
        let share = |s: f32, most: f32| if s > 0.0 { (s / total.max(1.0)).min(most) } else { 0.0 };
        (total, share(ground, MAX_GROUND_SHARE), share(accent, MAX_ACCENT_SHARE))
    }
}

/// The largest share of the time for the accent.
pub const MAX_ACCENT_SHARE: f32 = 0.3;

/// The largest share of the time for the ground (leaves time for the strokes even in a short
/// repainting).
pub const MAX_GROUND_SHARE: f32 = 0.45;

#[cfg(test)]
mod tests {
    use super::{MAX_ACCENT_SHARE, MAX_GROUND_SHARE, Plan, Stage, step};

    const STEPS: [super::Step; 3] = [
        step(Stage::Ground, 4.0),
        step(Stage::Form, 0.0),
        step(Stage::Accent, 2.0),
    ];

    // The ground only on a blank canvas, the accent only over an earlier picture
    #[test]
    fn ground_and_accent_take_their_time_only_when_painted() {
        let plan = Plan { steps: &STEPS };
        let (total, ground, accent) = plan.frame(20.0, true);
        assert!((total - 24.0).abs() < 1e-4 && accent.abs() < f32::EPSILON);
        assert!((ground - 4.0 / 24.0).abs() < 1e-4);
        let (total, ground, accent) = plan.frame(20.0, false);
        assert!((total - 22.0).abs() < 1e-4 && ground.abs() < f32::EPSILON);
        assert!((accent - 2.0 / 22.0).abs() < 1e-4);
    }

    // Even a short picture keeps time for the strokes
    #[test]
    fn short_pictures_keep_time_for_the_strokes() {
        let plan = Plan { steps: &STEPS };
        assert!(plan.frame(1.0, true).1 <= MAX_GROUND_SHARE);
        assert!(plan.frame(1.0, false).2 <= MAX_ACCENT_SHARE);
    }

    // A stage that is not in the plan has the amount 0
    #[test]
    fn a_missing_stage_has_no_amount() {
        let plan = Plan { steps: &STEPS };
        assert!(!plan.has(Stage::Details) && plan.details().abs() < f32::EPSILON);
        assert!(plan.has(Stage::Ground));
    }
}
