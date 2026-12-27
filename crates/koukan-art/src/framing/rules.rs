//! The rules of composition. Each gives a candidate ([`Shot`]) from 0 to 1 points.
//! Small rules are combined with weights by [`Rules`].
//! [`Parts`] keeps the name and the points of each rule, to see in a log which rules mattered.

use super::{Layout, Shot};

/// The largest number of rules that can be recorded.
const MAX_PARTS: usize = 12;

/// The points by the name of the rule, in the order first written; the same name is written over.
/// It does not allocate.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parts {
    names: [&'static str; MAX_PARTS],
    values: [f32; MAX_PARTS],
    len: usize,
}

impl Default for Parts {
    fn default() -> Self {
        Self {
            names: [""; MAX_PARTS],
            values: [0.0; MAX_PARTS],
            len: 0,
        }
    }
}

impl Parts {
    /// Sets the points of `name` to `value` (a rule that no longer fits is not recorded).
    pub fn set(&mut self, name: &'static str, value: f32) {
        if let Some(i) = self.names[..self.len].iter().position(|n| *n == name) {
            self.values[i] = value;
        } else if self.len < MAX_PARTS {
            self.names[self.len] = name;
            self.values[self.len] = value;
            self.len += 1;
        }
    }

    /// The points of `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<f32> {
        self.iter().find(|(n, _)| *n == name).map(|(_, v)| v)
    }

    /// The names and points in the order written.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, f32)> + '_ {
        self.names[..self.len]
            .iter()
            .copied()
            .zip(self.values[..self.len].iter().copied())
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

/// One rule of composition.
pub trait Rule<L: Layout>: Send + Sync {
    fn score(&self, shot: &Shot<L>, parts: &mut Parts) -> f32;
}

/// A rule with a name (its points are recorded in [`Parts`] as they are).
pub trait NamedRule<L: Layout>: Send + Sync {
    const NAME: &'static str;

    fn rate(&self, shot: &Shot<L>) -> f32;
}

impl<L: Layout, T: NamedRule<L>> Rule<L> for T {
    fn score(&self, shot: &Shot<L>, parts: &mut Parts) -> f32 {
        let v = self.rate(shot);
        parts.set(T::NAME, v);
        v
    }
}

/// Rules added with weights (divided by the sum of the weights, so the total is also from 0 to 1).
pub struct Rules<L: Layout> {
    weighted: Vec<(Box<dyn Rule<L>>, f32)>,
}

impl<L: Layout> Rules<L> {
    /// From rules and their weights. `None` if there are none, or if a weight is not positive.
    #[must_use]
    pub fn new(weighted: Vec<(Box<dyn Rule<L>>, f32)>) -> Option<Self> {
        let ok = !weighted.is_empty() && weighted.iter().all(|(_, w)| *w > 0.0);
        ok.then_some(Self { weighted })
    }
}

impl<L: Layout> Rules<L> {
    /// Adds `rule` with the weight `weight` (a weight that is not positive is not added).
    #[must_use]
    pub fn with(mut self, rule: impl Rule<L> + 'static, weight: f32) -> Self {
        if weight > 0.0 {
            self.weighted.push((Box::new(rule), weight));
        }
        self
    }
}

impl<L: Layout> Rules<L> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the weighted points are added in f64, then divided by the sum of the weights in f32"
    )]
    /// The points of `shot` (0 to 1, divided by the sum of the weights). The points of each rule
    /// are recorded in `parts`.
    #[must_use]
    pub fn score(&self, shot: &Shot<L>, parts: &mut Parts) -> f32 {
        let sum: f64 = self
            .weighted
            .iter()
            .map(|(rule, w)| f64::from(rule.score(shot, parts) * w))
            .sum();
        let weights: f64 = self.weighted.iter().map(|(_, w)| f64::from(*w)).sum();
        sum as f32 / weights as f32
    }
}

/// Shows the whole subject: at all four edges, the points rise until the gap between the subject
/// and the edge of the picture reaches `MARGIN` (in diameters of the subject); 0 if it is cut off.
/// The composition of a still life shown with its surroundings.
pub struct WholeInFrame;

const MARGIN: f32 = 0.06;

impl<L: Layout> NamedRule<L> for WholeInFrame {
    const NAME: &'static str = "whole";

    fn rate(&self, shot: &Shot<L>) -> f32 {
        shot.gaps.iter().fold(1.0, |acc, &g| acc * smooth(g / MARGIN))
    }
}

/// A resting object sits low: most points when the gap below the subject is near 0.3 of its
/// diameter (spread 0.25). A still life of an object on a table or a sill leaves little room below
/// it and shows more of the scene above.
pub struct Resting;

const REST_GAP: f32 = 0.3;
const REST_SPREAD: f32 = 0.25;

impl<L: Layout> NamedRule<L> for Resting {
    const NAME: &'static str = "resting";

    fn rate(&self, shot: &Shot<L>) -> f32 {
        let d = (shot.gaps[3] - REST_GAP) / REST_SPREAD;
        (-d * d / 2.0).exp()
    }
}

/// A large subject: moves the share of the picture that the subject covers towards the two larger
/// peaks of the sizes common in professional photographs (0.56 and 0.82 with the spreads 0.2 and
/// 0.16, from Liu, Chen, Wolf and Cohen-Or 2010, "Optimizing Photo Composition").
pub struct LargeSubject;

const MEDIUM: f32 = 0.56;
const MEDIUM_SPREAD: f32 = 0.2;
const LARGE: f32 = 0.82;
const LARGE_SPREAD: f32 = 0.16;

impl<L: Layout> NamedRule<L> for LargeSubject {
    const NAME: &'static str = "size";

    fn rate(&self, shot: &Shot<L>) -> f32 {
        let a = shot.area;
        (-(a - MEDIUM) * (a - MEDIUM) / (2.0 * MEDIUM_SPREAD))
            .exp()
            .max((-(a - LARGE) * (a - LARGE) / (2.0 * LARGE_SPREAD)).exp())
    }
}

/// Thirds and golden ratio: the distance from the centroid of the visible subject to the nearest
/// crossing of the lines at the thirds (1/3, 2/3) and the golden ratio (0.382, 0.618). It is a
/// Manhattan distance, across in widths and down in heights of the picture; the spread 0.17 is from
/// Liu et al. 2010. This avoids the stiffness of a centred subject.
pub struct PowerPoints;

const LINES: [f32; 4] = [1.0 / 3.0, 0.382, 0.618, 2.0 / 3.0];
const THIRDS_SPREAD: f32 = 0.17;

impl<L: Layout> NamedRule<L> for PowerPoints {
    const NAME: &'static str = "thirds";

    fn rate(&self, shot: &Shot<L>) -> f32 {
        let mut d = f32::MAX;
        for px in LINES {
            for py in LINES {
                d = d.min((shot.cx - px).abs() + (shot.cy - py).abs());
            }
        }
        (-d * d / (2.0 * THIRDS_SPREAD)).exp()
    }
}

/// No tangents: at each of the four edges, lowers the points when the subject only touches the edge
/// of the picture, or is cut in half by it.
pub struct NoTangents;

const TOUCH: f32 = 0.03;
const TOUCH_PENALTY: f32 = 0.8;
const HALVED: f32 = 0.08;
const HALVED_PENALTY: f32 = 0.75;
const HALF: f32 = 0.5;

impl NoTangents {
    /// The points for the gap `gap` between the edge of the subject and the edge of the picture (in
    /// diameters of the subject, negative where it is cut off). Lower for a touch (around 0) and
    /// for a cut in half (around -0.5).
    #[must_use]
    pub fn edge(gap: f32) -> f32 {
        let touch = (-(gap / TOUCH) * (gap / TOUCH)).exp();
        let halved = (-((gap + HALF) / HALVED) * ((gap + HALF) / HALVED)).exp();
        (1.0 - TOUCH_PENALTY * touch) * (1.0 - HALVED_PENALTY * halved)
    }
}

impl<L: Layout> NamedRule<L> for NoTangents {
    const NAME: &'static str = "edges";

    fn rate(&self, shot: &Shot<L>) -> f32 {
        shot.gaps.iter().fold(1.0, |acc, &g| acc * Self::edge(g))
    }
}

/// Keeps the shape: does not cut the subject at two opposite edges (left and right, or top and
/// bottom), because its round shape is then lost (the "amputation" that photographers avoid). Falls
/// to 0.2 when both sides are cut by `DEEP` or more. A cut at one side only is fine.
pub struct KeepsShape;

const DEEP: f32 = 0.08;
const SHAPE_PENALTY: f32 = 0.8;

impl<L: Layout> NamedRule<L> for KeepsShape {
    const NAME: &'static str = "shape";

    fn rate(&self, shot: &Shot<L>) -> f32 {
        let g = shot.gaps;
        let across = (-g[0]).min(-g[1]).max(0.0);
        let down = (-g[2]).min(-g[3]).max(0.0);
        let cut = (across.max(down) / DEEP).min(1.0);
        1.0 - SHAPE_PENALTY * cut
    }
}

/// The focus is visible: 0 when half of the focus ([`super::Subject::is_focus`]) is visible, 1 at
/// 0.85, so that the subject is not so large that the focus leaves the picture, and is not hidden
/// by what is drawn over it.
pub struct FocusInView;

const SEEN_LOW: f32 = 0.5;
const SEEN_HIGH: f32 = 0.85;

impl<L: Layout> NamedRule<L> for FocusInView {
    const NAME: &'static str = "focus";

    fn rate(&self, shot: &Shot<L>) -> f32 {
        let t = ((shot.seen - SEEN_LOW) / (SEEN_HIGH - SEEN_LOW)).clamp(0.0, 1.0);
        // Smoothly from 0 to 1 (3t² - 2t³)
        t * t * (1.0 + 2.0 * (1.0 - t))
    }
}

/// Drawing cost: more points for a subject that covers less of the picture. When each pixel of the
/// subject is expensive (water, glass, refraction), add this with a weight that grows with the
/// cost; the balance with the other rules then chooses a slightly smaller subject.
pub struct RenderCost;

impl<L: Layout> NamedRule<L> for RenderCost {
    const NAME: &'static str = "cost";

    fn rate(&self, shot: &Shot<L>) -> f32 {
        1.0 - shot.area.clamp(0.0, 1.0)
    }
}

/// Smoothly 0 → 1 (3t² − 2t³, with `t` clamped to 0 to 1).
fn smooth(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
