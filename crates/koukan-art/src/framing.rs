//! Chooses a composition: where the subject goes in the picture and how large it is. Rules of
//! photographic composition ([`rules`]) give points from 0 to 1, which are added with weights
//! ([`rules::Rules`]); an exhaustive search finds the composition with the most points. Text and
//! buttons drawn over the picture, which hide the subject, are given by a [`Layout`].
//!
//! Coordinates are fractions of the picture (0 at the top left, 1 at the bottom right). The subject
//! is seen as a disc, whose radius is a fraction of the picture width. Each [`Subject`] says which
//! part of its disc is the focus, the part that must not be hidden. [`crop`] finds a crop that
//! holds the rectangle of a subject.
//!
//! Keep the order of the operations: a difference in the last digit can change which candidate has
//! the most points.
//!
//! ```
//! use koukan_art::framing::rules::{LargeSubject, NoTangents, PowerPoints, Rules};
//! use koukan_art::framing::{Bare, Composition, Disc};
//!
//! let rules = Rules::new(vec![
//!     (Box::new(LargeSubject), 1.2),
//!     (Box::new(PowerPoints), 1.0),
//!     (Box::new(NoTangents), 1.0),
//! ])
//! .expect("the weights are positive");
//! let (framing, score) = Composition::new(Disc, rules).best(Bare { aspect: 9.0 / 16.0 });
//! assert!(score.total > 0.0 && framing.radius > 0.0);
//! ```

pub mod crop;
pub mod rules;

use rules::{Parts, Rules};
use std::f64::consts::PI;
use std::sync::LazyLock;

/// The picture to compose for: its aspect ratio (width / height), and what is drawn over it and
/// hides the subject.
pub trait Layout: Copy {
    /// The aspect ratio (width / height).
    fn aspect(&self) -> f32;

    /// How much the point (`x`, `y`), in fractions of the picture, is hidden by what is drawn over
    /// it (0 not hidden, 1 hidden).
    fn hidden(&self, x: f32, y: f32) -> f32;
}

/// A picture with nothing drawn over it (an aspect ratio only).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bare {
    pub aspect: f32,
}

impl Layout for Bare {
    fn aspect(&self) -> f32 {
        self.aspect
    }

    fn hidden(&self, _x: f32, _y: f32) -> f32 {
        0.0
    }
}

/// A candidate composition: the centre of the subject (`x`, `y`, fractions of the picture) and its
/// outer radius (`radius`, a fraction of the picture width).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

/// The points: the weighted sum `total`, the points of each rule `parts`, the share of the picture
/// that the subject covers `area`, and the visible share of the focus `seen`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Score {
    pub total: f32,
    pub parts: Parts,
    pub area: f32,
    pub seen: f32,
}

/// The range of the search (the centre may lie outside the picture; the radius is a fraction of the
/// shorter side of the picture).
pub const MIN_RADIUS: f32 = 0.25;
pub const MAX_RADIUS: f32 = 1.2;
const MIN_X: f32 = -0.3;
const MAX_X: f32 = 1.3;
const MIN_Y: f32 = 0.05;
const MAX_Y: f32 = 0.95;
const COARSE_STEP: f32 = 0.05;
const REFINE: usize = 4;
const HALF: f32 = 0.5;

/// Chooses the composition of a [`Subject`] by a set of [`Rules`].
pub struct Composition<S: Subject, L: Layout> {
    subject: S,
    rules: Rules<L>,
    /// The largest radius, a fraction of the shorter side of the picture ([`MAX_RADIUS`] by
    /// default).
    max_radius: f32,
}

impl<S: Subject, L: Layout> Composition<S, L> {
    /// Measures with the rules [`rules`].
    #[must_use]
    pub const fn new(subject: S, rules: Rules<L>) -> Self {
        Self {
            subject,
            rules,
            max_radius: MAX_RADIUS,
        }
    }

    /// Sets the largest radius to `max` (a still life shown with its surroundings must not be too
    /// large). At most 10, because the search tries every size up to it.
    #[must_use]
    pub const fn with_max_radius(mut self, max: f32) -> Self {
        self.max_radius = max.min(10.0);
        self
    }

    /// The points of the composition `f` (all 0 if no part of the subject is in the picture).
    #[must_use]
    pub fn score(&self, layout: L, f: Framing) -> Score {
        let shot = Shot::of(&self.subject, layout, f);
        let mut parts = Parts::default();
        // A subject outside the picture gets no points (its area is exactly 0)
        if shot.area == 0.0 {
            return Score {
                total: 0.0,
                parts,
                area: 0.0,
                seen: 0.0,
            };
        }
        let total = self.rules.score(&shot, &mut parts);
        Score {
            total,
            parts,
            area: shot.area,
            seen: shot.seen,
        }
    }

    /// The composition with the most points, by comparing every candidate (a coarse search, then a
    /// finer one around the best).
    #[must_use]
    pub fn best(&self, layout: L) -> (Framing, Score) {
        let mut top = Framing {
            x: HALF,
            y: HALF,
            radius: HALF,
        };
        let mut top_score = self.score(layout, top);
        // The radius range follows the shorter side of the picture, so that in a wide picture even
        // the smallest candidate fits from top to bottom
        let short = (1.0 / layout.aspect()).min(1.0);
        let mut x = MIN_X;
        while x <= MAX_X {
            let mut y = MIN_Y;
            while y <= MAX_Y {
                let mut size = MIN_RADIUS;
                while size <= self.max_radius {
                    let candidate = Framing {
                        x,
                        y,
                        radius: size * short,
                    };
                    let score = self.score(layout, candidate);
                    if score.total > top_score.total {
                        top = candidate;
                        top_score = score;
                    }
                    size += COARSE_STEP;
                }
                y += COARSE_STEP;
            }
            x += COARSE_STEP;
        }
        let mut step = COARSE_STEP / 2.0;
        for _ in 0..REFINE {
            let around = top;
            for dx in -1..=1_i8 {
                for dy in -1..=1_i8 {
                    for dr in -1..=1_i8 {
                        let radius = (around.radius + f32::from(dr) * step * short)
                            .max(MIN_RADIUS * short)
                            .min(self.max_radius * short);
                        let candidate = Framing {
                            x: around.x + f32::from(dx) * step,
                            y: around.y + f32::from(dy) * step,
                            radius,
                        };
                        let score = self.score(layout, candidate);
                        if score.total > top_score.total {
                            top = candidate;
                            top_score = score;
                        }
                    }
                }
            }
            step /= 2.0;
        }
        (top, top_score)
    }
}

/// The shape to show. It is seen as a disc of radius 1 and says which part of the disc is the
/// focus, the part that must not be hidden (for a vessel, its contents). The origin is the centre
/// of the disc, +x is right and +y is down.
pub trait Subject {
    /// How far the shape reaches above the centre, in radii of the disc (more than 1 for a
    /// shape that rises above a circle).
    fn above(&self) -> f32 {
        1.0
    }

    /// Whether the point (`x`, `y`) in the disc is in the focus.
    fn is_focus(&self, x: f32, y: f32) -> bool;
}

/// A subject whose whole disc is the focus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc;

impl Subject for Disc {
    fn is_focus(&self, x: f32, y: f32) -> bool {
        x * x + y * y <= 1.0
    }
}

/// One candidate composition, measured in the picture; every rule reads this. `area` is the share
/// of the picture that the subject covers, `cx` and `cy` the centroid of its visible part, `seen`
/// the share of the focus that is visible (in the picture and not hidden), and `gaps` the distance
/// from the edge of the subject to the left, right, top and bottom edge of the picture, in
/// diameters of the subject (negative where it is cut off).
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Shot<L: Layout> {
    pub layout: L,
    pub area: f32,
    pub cx: f32,
    pub cy: f32,
    pub seen: f32,
    pub gaps: [f32; 4],
}

/// The number of sample points in the disc (twice as many with their mirror images).
const SAMPLE_COUNT: usize = 256;

/// The sample points of the disc, one for each equal share of the area, arranged like sunflower
/// seeds. With their left-right mirror images, so that the composition of a mirrored picture is
/// exactly the mirror image.
static SAMPLES: LazyLock<[[f32; 2]; SAMPLE_COUNT * 2]> = LazyLock::new(|| {
    #[expect(clippy::cast_possible_truncation, reason = "computed in f64, then stored as f32")]
    let golden = (PI * (3.0 - 5.0_f64.sqrt())) as f32;
    let mut out = [[0.0; 2]; SAMPLE_COUNT * 2];
    for (k, pair) in (0_u16..).zip(out.as_chunks_mut::<2>().0) {
        let kf = f32::from(k);
        let r = ((kf + HALF) / f32::from(256_u16)).sqrt();
        let a = kf * golden;
        let p = [r * a.cos(), r * a.sin()];
        *pair = [p, [-p[0], p[1]]];
    }
    out
});

impl<L: Layout> Shot<L> {
    /// Measures `subject` shown by the composition `f` in the picture `layout`.
    #[must_use]
    #[expect(clippy::cast_precision_loss, reason = "at most 512")]
    pub fn of(subject: &impl Subject, layout: L, f: Framing) -> Self {
        let tall = f.radius * layout.aspect();
        let mut visible = 0_u32;
        let (mut cx, mut cy) = (0.0_f32, 0.0_f32);
        let mut focus_all = 0_u32;
        let mut focus_seen = 0.0_f32;
        for &[sx, sy] in SAMPLES.iter() {
            let px = f.x + sx * f.radius;
            let py = f.y + sy * tall;
            let inside = (0.0..=1.0).contains(&px) && (0.0..=1.0).contains(&py);
            if inside {
                visible += 1;
                cx += px;
                cy += py;
            }
            if subject.is_focus(sx, sy) {
                focus_all += 1;
                if inside {
                    focus_seen += 1.0 - layout.hidden(px, py);
                }
            }
        }
        let count = SAMPLES.len() as f32;
        #[expect(clippy::cast_possible_truncation, reason = "π of f64 as f32")]
        let pi = PI as f32;
        let area = (pi * f.radius * tall * visible as f32 / count).min(1.0);
        let gaps = [
            (f.x - f.radius) / (2.0 * f.radius),
            (1.0 - f.x - f.radius) / (2.0 * f.radius),
            (f.y - tall * subject.above()) / (2.0 * tall),
            (1.0 - f.y - tall) / (2.0 * tall),
        ];
        let mean = |sum: f32| if visible == 0 { 0.0 } else { sum / visible as f32 };
        Self {
            layout,
            area,
            cx: mean(cx),
            cy: mean(cy),
            seen: if focus_all == 0 {
                0.0
            } else {
                focus_seen / focus_all as f32
            },
            gaps,
        }
    }
}
