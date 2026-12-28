//! The hand of a painter: the numbers that set the speed of painting, the movement of the brush,
//! the weights for the order inside a patch and the fine work at the end, when strokes are added
//! one by one. The caller writes the values of each painter.

use crate::plan::Plan;
use koukan_util::units::Seconds;

/// The hand of a painter, for showing strokes as they are added: the speed of painting, the
/// movement of the brush, the weights for the order inside a patch, and the fine work at the end.
/// The shader reads them for the order inside a patch and for the time at which each stroke
/// arrives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hand {
    /// The area that one stroke covers (pixels of a picture 1200 px high; the number of added
    /// strokes = the area they cover ÷ this).
    pub stroke_area: f32,
    /// The time between strokes, as a multiple of the seconds of drawing one (the next stroke
    /// starts when the one before is nearly done).
    pub spacing: f32,
    /// The seconds to draw one stroke from its start to its end; the seconds for the paint to
    /// settle where the brush has arrived (short, because the paint is opaque as soon as the tip
    /// passes); and the seconds until the wet gloss of new paint is gone.
    pub travel: f32,
    pub settle: f32,
    pub wet: f32,
    /// The weights for the order inside a patch: how strictly to keep the steps from broad strokes
    /// to flowing strokes to fine strokes (0 to 1); colours close to the colour mass first;
    /// brightness (positive from dark to light, negative the other way); and randomness. What
    /// remains is the weight for keeping strokes of the same paint together.
    pub stage: f32,
    pub mass: f32,
    pub value: f32,
    pub random: f32,
}

/// The strokes that a new picture adds to the one on show. The caller counts them, weighted by how
/// visibly they change the picture, so they need not be whole numbers.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Added {
    /// How many strokes are added.
    pub strokes: f32,
    /// How many of them are not base strokes. They are placed one by one, also in a large
    /// repainting.
    pub single: f32,
    /// Whether it is a large repainting, which paints the base strokes together
    /// ([`Hand::big_fraction`]).
    pub large: bool,
}

impl Hand {
    /// A plain hand with no preference of its own: broad strokes before fine ones, one stroke after
    /// another. The caller writes the values of a painter.
    pub const DEFAULT: Self = Self {
        stroke_area: 200.0,
        spacing: 1.0,
        travel: 0.5,
        settle: 0.1,
        wet: 1.0,
        stage: 1.0,
        mass: 0.0,
        value: 0.0,
        random: 0.0,
    };

    /// The seconds until all is placed, and the share of the time in which the base strokes are
    /// painted together, from the `added` strokes. They are placed one by one, each taking the
    /// seconds of a stroke × the spacing. A large repainting (more than `SINGLE_LIMIT` seconds one
    /// by one) first paints the base strokes together ([`Plan::block_in`]), then the others one by
    /// one. The share of the base strokes follows from both amounts; with a fixed share of 0.3, a
    /// repainting with few and pale single strokes would seem to stand still for the other 0.7.
    #[must_use]
    pub fn timing(&self, added: Added, plan: &Plan) -> (Seconds, f32) {
        let Added { strokes, single, large } = added;
        let each = self.travel * self.spacing;
        if !large {
            return (Seconds(strokes.max(0.0) * each), 0.0);
        }
        let alone = single.max(0.0) * each;
        let base = (strokes - single).max(0.0) * each * plan.block_in();
        let rest = (1.0 - plan.details()).max(0.1);
        // (no time without base strokes: a pointillist places every dot on its own, and the lower
        // limit of 0.1 would leave a gap after the ground in which nothing happens)
        let share = if base > 0.0 {
            (base / (alone + base).max(1e-3)).clamp(BASE_SHARE.0, BASE_SHARE.1)
        } else {
            0.0
        };
        (Seconds((alone + base) / rest), share * rest)
    }

    /// The area that one stroke covers (pixels of a picture `height` high).
    fn stroke_px(&self, height: f32) -> f32 {
        (self.stroke_area * (height / 1200.0).powi(2)).max(1.0)
    }

    /// The area that `added` strokes cover, as a share of the picture of `width` × `height` (up to
    /// 1; overlaps are not subtracted).
    #[must_use]
    pub fn covered(&self, added: f32, width: f32, height: f32) -> f32 {
        (added.max(0.0) * self.stroke_px(height) / (width * height).max(1.0)).min(1.0)
    }

    /// The share of the picture of `width` × `height` that must change for a large repainting: the
    /// share at which the strokes, placed one by one, take more than `SINGLE_LIMIT` seconds. The
    /// GPU decides this before the painting starts, and then paints the base strokes together.
    #[must_use]
    pub fn big_fraction(&self, width: f32, height: f32) -> f32 {
        let strokes = SINGLE_LIMIT / (self.travel * self.spacing).max(1e-3);
        strokes * self.stroke_px(height) / (width * height).max(1.0)
    }

    /// The two vec4 for the shader: the weights for the order (steps, colour mass, brightness,
    /// randomness); and the share of the fine work at the end `details` with the shares for drawing
    /// a stroke, for the paint to settle and for the wet gloss (divided by the seconds until all is
    /// placed, `seconds`).
    #[must_use]
    pub fn uniform(&self, seconds: Seconds, details: f32) -> ([f32; 4], [f32; 4]) {
        let seconds = seconds.0;
        let s = seconds.max(1.0);
        (
            [self.stage, self.mass, self.value, self.random],
            [details, self.travel / s, self.settle / s, self.wet / s],
        )
    }
}

/// The seconds up to which strokes are placed one by one (a longer, large repainting paints the
/// base strokes together).
const SINGLE_LIMIT: f32 = 240.0;

/// The range of the share of the time in which a large repainting paints the base strokes together
/// ([`Hand::timing`]).
const BASE_SHARE: (f32, f32) = (0.1, 0.9);
