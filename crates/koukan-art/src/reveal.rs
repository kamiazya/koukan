//! Decides how strokes are shown as they are added (the part without the GPU): the strokes of a new
//! picture are placed little by little over the earlier one. When to start, how many seconds to
//! take, and how to go from a rough picture to a detailed one are functions separate from the clock
//! and the GPU. The caller does the work on the GPU, such as painting the picture and ordering the
//! patches; this only returns numbers.

use koukan_util::units::Seconds;
use std::time::{Duration, Instant};

use crate::hand::Hand;
use crate::plan::{Plan, Stage};

/// The stages from a rough first picture to a detailed one, for a painter with a brush. Speed comes
/// first: a picture at the detail of the display can take long to compute, and the canvas would
/// stay blank until then. Real paintings are also blocked in first and worked
/// out later.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Draft {
    /// No picture yet: paint roughly, at a lower detail that the caller chooses.
    #[default]
    Rough,
    /// The strokes of the rough picture are placed: in the next frame, change to the detail of the
    /// display (keeping a copy of the picture on show), and paint again over it.
    Refine,
    /// Ask the scene to redraw its cached picture for the more detailed render target.
    Repaint,
    /// Placing the fine work (in at most [`POLISH_SECONDS`]).
    Polish,
    /// Done (the requested detail stays from here on).
    Done,
}

impl Draft {
    /// The stage after the strokes are placed (from the rough picture to painting in the detail,
    /// and from the fine work to the end).
    #[must_use]
    pub const fn after_placed(self) -> Self {
        match self {
            Self::Rough => Self::Refine,
            Self::Polish => Self::Done,
            other => other,
        }
    }
}

/// The most seconds for placing the fine work ([`Draft::Polish`]).
pub const POLISH_SECONDS: f32 = 10.0;

/// The most seconds for placing the strokes of the rough first picture ([`Draft::Rough`]; the
/// seconds of the ground are added).
pub const ROUGH_SECONDS: f32 = 30.0;

/// The mark, in the frame that paints the picture, that asks to tell the accent strokes apart (any
/// value above 0 does).
pub const ACCENT_HINT: f32 = 0.1;

/// The seconds for placing when the number of added strokes is unknown.
pub const REVEAL_SECONDS: f32 = 60.0;

/// The range of the seconds for placing (from the number of added strokes × the seconds of one
/// stroke of the painter).
pub const REVEAL_RANGE: (f32, f32) = (8.0, 300.0);

/// The marks before a new picture is placed. A picture on a blank canvas (`blank`) with a ground
/// stage paints the ground first (1). A picture over an earlier one with an accent stage tells its
/// accent strokes apart in the frame that paints it ([`ACCENT_HINT`]). [`timing`] decides the
/// shares.
#[must_use]
pub fn opening(blank: bool, plan: &Plan) -> (f32, f32) {
    let ground = if blank && plan.has(Stage::Ground) { 1.0 } else { 0.0 };
    let accent = if !blank && plan.has(Stage::Accent) {
        ACCENT_HINT
    } else {
        0.0
    };
    (ground, accent)
}

/// How the time of a picture is divided.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Timing {
    /// The seconds until all is placed.
    pub seconds: Seconds,
    /// The share of the time for painting the ground (0 unless the canvas is blank).
    pub ground: f32,
    /// The share of the time for the accent at the end (0 if the accent strokes were not told
    /// apart).
    pub accent: f32,
    /// The share of the time in which a large repainting paints the base strokes together.
    pub base_share: f32,
}

/// Divides the time of a picture by `total`: the number of added strokes, how many of them are not
/// base strokes, and whether it is a large repainting (None if unknown). `marks` are the marks from
/// [`opening`] (whether the ground is painted, whether the accents were told apart). The fine work
/// ([`Draft::Polish`]) and the rough first picture ([`Draft::Rough`]) are cut short.
#[must_use]
pub fn timing(hand: &Hand, plan: &Plan, draft: Draft, total: Option<(f32, f32, bool)>, marks: (f32, f32)) -> Timing {
    let (seconds, base_share) = total.map_or((REVEAL_SECONDS, 0.0), |t| hand.timing(t, plan));
    let most = match draft {
        Draft::Polish => POLISH_SECONDS,
        Draft::Rough => ROUGH_SECONDS,
        _ => REVEAL_RANGE.1,
    };
    let blank = marks.0 > 0.0;
    let (seconds, ground, accent) = plan.frame(seconds.clamp(REVEAL_RANGE.0, most), blank);
    Timing {
        seconds: Seconds(seconds),
        ground,
        // (only with the mark: if a picture without accents took time for them, nothing would
        // happen at the end)
        accent: if marks.1 > 0.0 { accent } else { 0.0 },
        base_share,
    }
}

/// The seconds until all is placed ([`REVEAL_SECONDS`] if `seconds` is 0). The seconds `fixed`, set
/// by the caller, come first.
#[must_use]
pub fn length(seconds: Seconds, fixed: Option<f32>) -> f32 {
    let seconds = seconds.0;
    let seconds = if seconds > 0.0 { seconds } else { REVEAL_SECONDS };
    fixed.unwrap_or(seconds).max(REVEAL_RANGE.0)
}

/// How much of the new picture is placed (0 to 1): the seconds since the start `elapsed` (None if
/// all is placed) divided by the seconds until all is placed, `length`. 0 before the start
/// (`waiting`: the picture is being computed, or the more detailed one is awaited). The share
/// `fixed`, set by the caller, comes first.
#[must_use]
pub fn shown(elapsed: Option<f32>, length: f32, waiting: bool, fixed: Option<f32>) -> f32 {
    if let Some(at) = fixed {
        at
    } else if waiting {
        0.0
    } else {
        elapsed.map_or(1.0, |t| (t / length).min(1.0))
    }
}

/// The seed of the arrangement of the strokes, different for each picture (by its number
/// `picture`). With the same arrangement, new strokes would seem to trace those of the earlier
/// picture.
#[must_use]
pub fn layout_seed(picture: Option<u64>) -> f32 {
    picture.and_then(|p| u16::try_from(p % 61).ok()).map_or(0.0, f32::from) * 7.0
}

/// How long to wait before painting again at the higher detail (until the caller has redrawn its
/// picture).
pub const REFINE_SETTLE: Duration = Duration::from_millis(1500);

/// The progress of showing strokes as they are added (the state without the GPU): a new picture is
/// painted, its computation is awaited, its strokes are placed, all is placed; and the stages from
/// a rough picture to a detailed one, [`Draft`]. The caller gives the time, so this can be tested
/// without a clock. The caller also does the work on the GPU (painting the picture, ordering the
/// patches) and checks when the GPU has finished.
#[derive(Debug, Default, Clone)]
pub struct Progress {
    /// When placing the new picture started (None if all is placed).
    from: Option<Instant>,
    /// Whether a new picture is painted but not yet being placed.
    next: bool,
    /// The seconds until all is placed this time ([`REVEAL_SECONDS`] if 0).
    seconds: Seconds,
    /// The share of the time in which a large repainting paints the base strokes together.
    base_share: f32,
    /// The share of the time for painting the ground (0 unless the canvas is blank).
    ground: f32,
    /// The share of the time for the accent at the end (0 for none; in the frame that paints the
    /// picture, the mark [`ACCENT_HINT`]).
    accent: f32,
    /// The stage from a rough picture to a detailed one.
    draft: Draft,
    /// When to paint again at the higher detail (until then, the copy of the rough picture is
    /// shown).
    refine_after: Option<Instant>,
}

impl Progress {
    /// The frame that paints a new picture: if its strokes go over the earlier picture (`over`),
    /// waits for the start of placing. Without an earlier picture (`had_picture` is false) it is
    /// painted on a blank canvas, and this returns true. [`opening`] decides the marks of the
    /// ground and the accent.
    pub fn begin(&mut self, over: bool, had_picture: bool, plan: &Plan) -> bool {
        self.from = None;
        self.next = over;
        self.refine_after = None;
        let blank = over && !had_picture;
        (self.ground, self.accent) = opening(blank, plan);
        blank
    }

    /// Whether a new picture is painted but not yet being placed.
    #[must_use]
    pub const fn pending(&self) -> bool {
        self.next
    }

    /// Whether the frame that paints the picture tells the accent strokes apart.
    #[must_use]
    pub fn accented(&self) -> bool {
        self.accent > 0.0
    }

    /// Starts placing at the time `now`: divides the time by the added strokes `total`
    /// ([`timing`]), keeps it and returns it. Without a single added stroke (such as when only the
    /// light changed) it takes no time and all is placed in the next frame (the seconds returned
    /// are 0), so that no frames are drawn while nothing changes.
    pub fn place(&mut self, hand: &Hand, plan: &Plan, total: Option<(f32, f32, bool)>, now: Instant) -> Timing {
        let idle = total.is_some_and(|(added, _, _)| added <= 0.0) && self.ground <= 0.0;
        let mut timing = timing(hand, plan, self.draft, total, (self.ground, self.accent));
        if idle {
            timing.seconds = Seconds::ZERO;
        }
        self.seconds = timing.seconds;
        self.ground = timing.ground;
        self.accent = timing.accent;
        self.base_share = timing.base_share;
        self.next = false;
        // (counted from the end of placing: further back than any seconds the caller sets, so the
        // next [`Self::step`] finds all placed)
        let done = Duration::from_secs_f32(REVEAL_RANGE.1 * 2.0);
        self.from = Some(if idle {
            now.checked_sub(done).unwrap_or(now)
        } else {
            now
        });
        timing
    }

    /// The seconds until all is placed this time (the seconds `fixed`, set by the caller, come
    /// first).
    #[must_use]
    pub fn length(&self, fixed: Option<f32>) -> f32 {
        length(self.seconds, fixed)
    }

    /// How much is placed at the time `now` (0 to 1), and whether this call completed it (the stage
    /// then moves on). `fixed` has the seconds and the share set by the caller.
    pub fn step(&mut self, now: Instant, fixed: (Option<f32>, Option<f32>)) -> (f32, bool) {
        let shown = shown(
            self.from.map(|t| now.saturating_duration_since(t).as_secs_f32()),
            self.length(fixed.0),
            self.next || self.refine_after.is_some(),
            fixed.1,
        );
        let placed = shown >= 1.0 && self.from.take().is_some();
        if placed {
            self.draft = self.draft.after_placed();
        }
        (shown, placed)
    }

    /// The four vectors for the shader: the share placed `shown`, 0, the seed of the arrangement
    /// and whether placing has started; two of the painter's hand; and the accent, the base
    /// strokes, the area of a large repainting and the ground (shares of the time, except the
    /// area). `picture` is the number of the painted picture, `size` the size of the render target
    /// (pixels).
    #[must_use]
    pub fn uniform(
        &self,
        (hand, plan): (&Hand, &Plan),
        shown: f32,
        picture: Option<u64>,
        size: (f32, f32),
        fixed: Option<f32>,
    ) -> [[f32; 4]; 4] {
        let force = if self.next { 0.0 } else { 1.0 };
        let (stroke, more) = hand.uniform(Seconds(self.length(fixed)), plan.details());
        let big = hand.big_fraction(size.0, size.1);
        [
            [shown, 0.0, layout_seed(picture), force],
            stroke,
            more,
            [self.accent, self.base_share, big, self.ground],
        ]
    }

    /// The picture is no longer visible at the time `now`: if the strokes of the rough picture are
    /// being placed, takes them as placed, so that the detailed picture can be computed while
    /// nobody sees it.
    pub fn hide(&mut self, now: Instant, fixed: Option<f32>) {
        if self.draft == Draft::Rough && self.from.is_some() {
            // (a length that is no time, such as infinity, leaves the start as it is)
            let started = Duration::try_from_secs_f32(self.length(fixed))
                .ok()
                .and_then(|length| now.checked_sub(length));
            self.from = started.or(self.from);
        }
    }

    /// The stage now.
    #[must_use]
    pub const fn draft(&self) -> Draft {
        self.draft
    }

    /// The detail of the render target was decided again: in the stage [`Draft::Refine`], goes on
    /// to asking the scene to redraw if the detail changed (`changed`), or to the end if not.
    pub fn resized(&mut self, changed: bool) {
        if self.draft == Draft::Refine {
            self.draft = if changed { Draft::Repaint } else { Draft::Done };
        }
    }

    /// The surface changed its shape or size, and the picture on show was copied to a new render
    /// target: a finished picture (or one in its fine work) is painted again as fine work over the
    /// copy (the scene is asked to redraw its cached picture, and it is placed within
    /// [`POLISH_SECONDS`]). The stages of the rough picture stay.
    pub fn reframed(&mut self) {
        if matches!(self.draft, Draft::Polish | Draft::Done) {
            self.draft = Draft::Repaint;
        }
    }

    /// Whether to ask the scene to redraw its cached picture in this frame (true only once; the
    /// stage goes on to the fine work).
    pub fn take_repaint(&mut self) -> bool {
        let repaint = self.draft == Draft::Repaint;
        if repaint {
            self.draft = Draft::Polish;
        }
        repaint
    }

    /// The render target was made again at the higher detail at the time `now`: waits for
    /// [`REFINE_SETTLE`] until the scene is ready.
    pub fn settle(&mut self, now: Instant) {
        self.refine_after = Some(now + REFINE_SETTLE);
    }

    /// Whether the scene is still awaited for the more detailed render target.
    #[must_use]
    pub fn settling(&self, now: Instant) -> bool {
        self.refine_after.is_some_and(|t| now < t)
    }

    /// Whether this is still the rough first picture, before the detailed one is computed.
    #[must_use]
    pub const fn drafting(&self) -> bool {
        matches!(self.draft, Draft::Rough | Draft::Refine | Draft::Repaint)
    }

    /// Whether strokes are still being placed (keep drawing until all are).
    #[must_use]
    pub const fn revealing(&self) -> bool {
        self.next || self.from.is_some() || matches!(self.draft, Draft::Refine) || self.refine_after.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Draft, POLISH_SECONDS, Progress, REFINE_SETTLE, REVEAL_RANGE, REVEAL_SECONDS, ROUGH_SECONDS, layout_seed,
        length, opening, shown, timing,
    };
    use crate::hand::Hand;
    use crate::plan::{Plan, Stage, Step, step};
    use koukan_util::units::Seconds;
    use std::time::{Duration, Instant};

    const STEPS: [Step; 4] = [
        step(Stage::Ground, 4.0),
        step(Stage::BlockIn, 0.25),
        step(Stage::Form, 0.0),
        step(Stage::Accent, 2.0),
    ];
    const HAND: Hand = Hand::DEFAULT;

    // After the rough picture comes the detail, after the fine work the end; the other stages do
    // not change
    #[test]
    fn the_draft_moves_on_only_after_strokes_are_placed() {
        assert_eq!(Draft::Rough.after_placed(), Draft::Refine);
        assert_eq!(Draft::Polish.after_placed(), Draft::Done);
        for d in [Draft::Refine, Draft::Repaint, Draft::Done] {
            assert_eq!(d.after_placed(), d);
        }
    }

    // The ground only on a blank canvas, the accent only over an earlier picture; a plan without
    // the stages has neither mark
    #[test]
    fn the_opening_marks_follow_the_plan() {
        let plan = Plan { steps: &STEPS };
        assert!(opening(true, &plan).0 > 0.0 && opening(true, &plan).1.abs() < f32::EPSILON);
        assert!(opening(false, &plan).0.abs() < f32::EPSILON && opening(false, &plan).1 > 0.0);
        let none = Plan { steps: &[] };
        assert_eq!(opening(true, &none), (0.0, 0.0));
        assert_eq!(opening(false, &none), (0.0, 0.0));
    }

    // The rough first picture and the fine work are cut short; a usual repainting is within the
    // range
    #[test]
    fn rough_and_polish_pictures_are_cut_short() {
        let plan = Plan { steps: &STEPS };
        let many = Some((2000.0, 2000.0, false));
        let rough = timing(&HAND, &plan, Draft::Rough, many, opening(true, &plan));
        assert!(rough.seconds <= Seconds(ROUGH_SECONDS + 4.0 + 1e-3), "{rough:?}");
        let polish = timing(&HAND, &plan, Draft::Polish, many, opening(false, &plan));
        assert!(polish.seconds <= Seconds(POLISH_SECONDS + 2.0 + 1e-3), "{polish:?}");
        let usual = timing(&HAND, &plan, Draft::Done, many, opening(false, &plan));
        assert!(usual.seconds <= Seconds(REVEAL_RANGE.1 + 2.0 + 1e-3) && usual.seconds >= Seconds(REVEAL_RANGE.0));
        // A fixed number of seconds if the amount is unknown (over an earlier picture, the seconds
        // of the accent are added). A picture whose accents were not told apart takes no time for
        // them
        let unknown = timing(&HAND, &plan, Draft::Done, None, (0.0, 0.0));
        assert!(
            (unknown.seconds - Seconds(REVEAL_SECONDS + 2.0)).abs() < Seconds(1e-3),
            "{unknown:?}"
        );
        assert!(unknown.accent.abs() < f32::EPSILON);
    }

    // The share placed goes from 0 to 1; it is 0 while waiting, and 1 once all is placed
    #[test]
    fn the_shown_share_runs_from_zero_to_one() {
        assert!(shown(Some(0.0), 20.0, false, None).abs() < f32::EPSILON);
        assert!((shown(Some(10.0), 20.0, false, None) - 0.5).abs() < 1e-6);
        assert!((shown(Some(99.0), 20.0, false, None) - 1.0).abs() < f32::EPSILON);
        assert!(shown(Some(10.0), 20.0, true, None).abs() < f32::EPSILON);
        assert!((shown(None, 20.0, false, None) - 1.0).abs() < f32::EPSILON);
        assert!((shown(Some(10.0), 20.0, true, Some(0.25)) - 0.25).abs() < f32::EPSILON);
    }

    // The seconds are never below the lower limit
    #[test]
    fn the_length_has_a_floor() {
        assert!((length(Seconds::ZERO, None) - REVEAL_SECONDS).abs() < f32::EPSILON);
        assert!((length(Seconds(3.0), None) - REVEAL_RANGE.0).abs() < f32::EPSILON);
        assert!((length(Seconds(40.0), Some(12.0)) - 12.0).abs() < f32::EPSILON);
    }

    // The seed of the arrangement is different for each picture
    #[test]
    fn the_layout_seed_changes_with_the_picture() {
        assert!(layout_seed(None).abs() < f32::EPSILON);
        assert!((layout_seed(Some(1)) - layout_seed(Some(2))).abs() > 1.0);
    }

    // Progress: painted → waits (0) → places (0 to 1) → all is placed and the stage moves on
    #[test]
    fn progress_waits_then_places_then_moves_the_draft_on() {
        let plan = Plan { steps: &STEPS };
        let mut p = Progress::default();
        let start = Instant::now();
        assert!(p.begin(true, false, &plan), "a blank canvas without an earlier picture");
        assert!(p.pending() && p.revealing());
        assert_eq!(p.step(start, (None, None)), (0.0, false));
        let timing = p.place(&HAND, &plan, Some((2000.0, 2000.0, false)), start);
        assert!(!p.pending() && timing.ground > 0.0);
        let half = start + Duration::from_secs_f32((timing.seconds / 2.0).0);
        let (shown, placed) = p.step(half, (None, None));
        assert!((shown - 0.5).abs() < 1e-3 && !placed);
        let end = start + Duration::from_secs_f32((timing.seconds + Seconds(1.0)).0);
        assert_eq!(p.step(end, (None, None)), (1.0, true));
        assert_eq!(p.draft(), Draft::Refine);
        // (once placed it stays 1 and does not move on again)
        assert_eq!(p.step(end, (None, None)), (1.0, false));
        // The more detailed picture: asks to redraw only once, and is 0 until the scene is ready
        p.resized(true);
        assert!(p.take_repaint() && !p.take_repaint());
        assert_eq!(p.draft(), Draft::Polish);
        p.settle(end);
        assert!(p.settling(end) && !p.settling(end + REFINE_SETTLE));
        assert_eq!(p.step(end, (None, None)).0.to_bits(), 0.0_f32.to_bits());
    }

    // A frame that does not go over the earlier picture does not wait and is shown as it is. If the
    // detail does not change, it ends without painting more
    #[test]
    fn progress_without_a_previous_picture_shows_at_once() {
        let plan = Plan { steps: &STEPS };
        let mut p = Progress::default();
        assert!(!p.begin(false, false, &plan));
        assert!(!p.pending());
        assert_eq!(p.step(Instant::now(), (None, None)), (1.0, false));
        assert_eq!(
            p.uniform((&HAND, &plan), 1.0, None, (100.0, 100.0), None)[0][3].to_bits(),
            1.0_f32.to_bits()
        );
        let mut q = Progress::default();
        q.begin(true, false, &plan);
        let t = Instant::now();
        let timing = q.place(&HAND, &plan, None, t);
        // When it is no longer visible, the rough picture counts as placed
        q.hide(t + Duration::from_secs(400), None);
        assert_eq!(q.step(t + Duration::from_secs(400), (None, None)), (1.0, true));
        assert!(timing.seconds > Seconds::ZERO);
        q.resized(false);
        assert_eq!(q.draft(), Draft::Done);
        assert!(!q.drafting() && !q.revealing());
    }

    // When the surface changes its shape, a finished picture (or one in its fine work) is painted
    // again as fine work, in a short time. The stages of the rough picture do not change
    #[test]
    fn a_new_screen_shape_polishes_the_carried_picture_instead_of_starting_over() {
        let plan = Plan { steps: &STEPS };
        for (from, then) in [
            (Draft::Done, Draft::Repaint),
            (Draft::Polish, Draft::Repaint),
            (Draft::Rough, Draft::Rough),
            (Draft::Refine, Draft::Refine),
            (Draft::Repaint, Draft::Repaint),
        ] {
            let mut p = Progress {
                draft: from,
                ..Progress::default()
            };
            p.reframed();
            assert_eq!(p.draft(), then, "{from:?}");
        }
        let mut p = Progress {
            draft: Draft::Done,
            ..Progress::default()
        };
        p.reframed();
        assert!(p.take_repaint());
        // (it goes over the copy, so the canvas is not blank, and however much is added it takes at
        // most the seconds of the fine work, plus 2 seconds of the accent stage)
        assert!(!p.begin(true, true, &plan));
        let timing = p.place(&HAND, &plan, Some((1.0e7, 1.0e7, true)), Instant::now());
        assert!(
            timing.seconds <= Seconds(POLISH_SECONDS + 2.0 + 1e-3),
            "{}",
            timing.seconds
        );
    }

    // A repainting without added strokes is placed in the next frame, without waiting. A blank
    // canvas, a picture with added strokes and one with an unknown amount take their time
    #[test]
    fn a_redraw_with_nothing_to_add_finishes_at_once() {
        let plan = Plan { steps: &STEPS };
        let now = Instant::now() + Duration::from_secs(1000);
        let mut p = Progress {
            draft: Draft::Done,
            ..Progress::default()
        };
        p.begin(true, true, &plan);
        let timing = p.place(&HAND, &plan, Some((0.0, 0.0, false)), now);
        assert!(timing.seconds.abs() < Seconds(f32::EPSILON));
        assert_eq!(p.step(now, (None, None)), (1.0, true));
        assert!(!p.revealing());
        for (total, had) in [
            (Some((50.0, 50.0, false)), true),
            (None, true),
            (Some((0.0, 0.0, false)), false),
        ] {
            let mut q = Progress {
                draft: Draft::Done,
                ..Progress::default()
            };
            q.begin(true, had, &plan);
            let timing = q.place(&HAND, &plan, total, now);
            assert!(timing.seconds >= Seconds(REVEAL_RANGE.0), "{total:?} {had}");
            assert!(q.step(now, (None, None)).0 < 1.0, "{total:?} {had}");
        }
    }
}
