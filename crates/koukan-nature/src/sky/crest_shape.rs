//! Arrangement of the puffs of a cumulus above a mountain ([`Crest`]). In photographs of summer afternoons
//! (San Jacinto, the Alps) such a cloud is not one round mass but several towers of different heights side
//! by side, each a cauliflower-like stack of smaller puffs. This module stacks [`TOWERS`] towers of
//! [`LEVELS`] puffs from the bottom up. Each tower repeats its life cycle
//! ([`crate::sky::clouds::CREST_LIFE_MINUTES`]) with its own phase.
//!
//! The arrangement is the same for every pixel, so compute it once per frame and pass the puffs to the
//! renderer instead of rebuilding them per pixel.

use crate::sky::clouds::{CREST_LIFE_MINUTES, Crest};
use crate::sky::math::unit_of;
use crate::sky::math::{count, smoothstep};
use koukan_util::units::Share;

/// Seed offset for the random numbers that place the puffs.
pub const SHAPE_SEED: u64 = 0xc4e_5a9e;

/// Number of towers, puffs per tower, and puffs in total.
pub const TOWERS: usize = 5;
pub const LEVELS: usize = 4;
pub const PUFFS: usize = TOWERS * LEVELS;

/// One puff (km): horizontal offset from the summit as seen by the viewer (right is positive), height above
/// ground (the same datum as the heights in [`Crest`]), distance behind the summit (farther is positive)
/// and radius, plus how far it has dissolved (0 to 1).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Puff {
    pub across: f32,
    pub height: f32,
    pub away: f32,
    pub radius: f32,
    pub fade: f32,
}

/// Extent of one tower (km): left and right ends relative to the summit, top, and the extra width to
/// include for shading by other towers. A renderer can use it to skip the puffs of towers that a pixel
/// cannot touch.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct Span {
    pub from: f32,
    pub to: f32,
    pub top: f32,
    pub shade: f32,
}

/// All puffs, the extent of each tower, and a bounding box of the whole cloud (km): half width around the
/// summit, bottom and top. A renderer can skip the puffs outside the box.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct CrestShape {
    pub puffs: [Puff; PUFFS],
    pub towers: [Span; TOWERS],
    pub reach: f32,
    pub low: f32,
    pub high: f32,
}

/// Margin on the tower extent. It covers the ragged edge and the change in apparent size of puffs in front
/// of or behind the summit (±0.6 km in depth at 12 km is ±5%).
const SPAN_MARGIN: f32 = 1.1;

/// Share of the full depth at the start of growth, the size of the group (km: base, and factor on the
/// depth), and the width over which towers are spread (factor on the group size).
const GROW_FROM: f32 = 0.35;
const RADIUS: (f32, f32) = (0.4, 0.45);
const SPREAD: f32 = 0.90;
/// Raggedness of the puff edges. A renderer that draws ragged edges should use the same value, so that the
/// extents and the top of the cloud match.
const RAGGED: f32 = 0.30;
/// Size of the top puff relative to the bottom one (chosen per tower within this range), vertical spacing
/// (relative to the sum of the two radii, below 1 so that puffs overlap), and the bulge of the middle
/// levels.
const TOP_SIZE: (f32, f32) = (0.7, 1.0);
const STACK: f32 = 0.45;
const BULGE: f32 = 0.2;
/// Phase at which the top finishes rising, phase at which it starts to dissolve, the share of the full
/// height at which a bubble starts to rise, and how much a fully dissolved top puff shrinks. The top rises
/// 1 km in about 10 minutes (1.5 m/s). Observed cumulus towers rise at 2 to 13 m/s; the slow end suits the
/// tops of towering cumulus seen from far away.
const RISE_END: f32 = 0.55;
const FADE_FROM: f32 = 0.65;
const BUBBLE: f32 = 0.35;
const FADE_SHRINK: f32 = 0.45;
/// Delay of the higher puffs (minutes, per unit of level height from 0 to 1).
const LAG: f32 = 2.0;
/// Upper limit on a puff's size relative to the puff below, how far it may shift sideways from the puff
/// below (relative to that puff's radius), and the downwind lean of a rising top (relative to the tower
/// width).
const NARROW: f32 = 1.0;
const SHIFT: f32 = 0.45;
const LEAN: f32 = 0.25;

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

// Fixed pseudo-random number (0 to 1) for the day `day`, the purpose `what` and the index `i`
fn hash(day: u64, what: u64, i: usize) -> f32 {
    let i = u64::try_from(i).unwrap_or(0);
    unit_of(SHAPE_SEED ^ (day << 24) ^ (what << 12) ^ i)
}

/// Life-cycle state of the tower `tower`: the height of its top, and how far the top has dissolved. After
/// rising, the top mixes with the dry air around it, fades and shrinks, and sinks into the puffs below
/// before the next bubble rises. Both values return to 0 at the end of a cycle, so the repetition has no
/// jump.
#[must_use]
pub fn life(day: u64, tower: usize, minutes: f32) -> (Share, Share) {
    let phase = (minutes / CREST_LIFE_MINUTES + hash(day, 1, tower)).rem_euclid(1.0);
    let sink = smoothstep(FADE_FROM, 1.0, phase);
    (
        Share::new(smoothstep(0.0, RISE_END, phase) * (1.0 - sink)),
        Share::new(sink * (1.0 - smoothstep(0.9, 1.0, phase))),
    )
}

/// The current arrangement of puffs of `crest`. If the growth is 0 or not finite, there are no puffs.
#[must_use]
pub fn shape(crest: &Crest) -> CrestShape {
    if crest.amount <= 0.0 || !crest.amount.is_finite() {
        return CrestShape::default();
    }
    let km = |m: f32| m.max(0.0) / 1000.0;
    let (base, depth) = (
        km(crest.base),
        km(crest.depth) * mix(GROW_FROM, 1.0, crest.amount.min(1.0)),
    );
    let r = RADIUS.0 + RADIUS.1 * depth;
    let day = u64::from(crest.day);
    let minutes = crest.clock.hours() * 60.0;
    // Position of the tallest tower (changes from day to day)
    let hero_at = (hash(day, 2, 0) - 0.5) * 0.8;
    let mut puffs = [Puff::default(); PUFFS];
    for (index, column) in puffs.as_chunks_mut::<LEVELS>().0.iter_mut().enumerate() {
        stack_tower(
            column,
            &Tower {
                day,
                index,
                minutes,
                r,
                depth,
                base,
                hero_at,
            },
        );
    }
    let towers: [Span; TOWERS] = std::array::from_fn(|t| span(&puffs[t * LEVELS..(t + 1) * LEVELS], r));
    CrestShape {
        puffs,
        towers,
        reach: towers
            .iter()
            .map(|t| t.from.abs().max(t.to.abs()) + t.shade)
            .fold(0.0, f32::max),
        low: base - 0.15,
        high: towers.iter().map(|t| t.top).fold(base, f32::max),
    }
}

// Inputs for stacking one tower
struct Tower {
    day: u64,
    index: usize,
    minutes: f32,
    r: f32,
    depth: f32,
    base: f32,
    hero_at: f32,
}

// Stacks the levels of the tower `t` from the bottom up. The spacing is limited so that each puff overlaps
// the one below; separated puffs would look like floating balls
fn stack_tower(column: &mut [Puff], t: &Tower) {
    let (day, r) = (t.day, t.r);
    let pick = |what: u64| hash(day, what, t.index);
    let (tx, ty, tz) = (pick(3), pick(4), pick(5));
    // Tower placement: −1 to 1 in equal slots with random shifts. Towers near the middle are thicker
    let slot = (count(t.index) + 0.5) / count(TOWERS) * 2.0 - 1.0 + (tx - 0.5) * 0.4;
    let middle = 1.0 - slot.abs();
    // Towers near the tallest position grow higher, and neighbours keep heights of their own so that the
    // middle tower does not stand alone
    let hero = 1.0 - smoothstep(0.0, 0.65, (slot - t.hero_at).abs());
    let tall = t.depth * (0.12 + 0.38 * ty + 0.70 * hero).clamp(0.0, 1.0);
    let rt = r * mix(0.22, 0.32, middle) * mix(0.80, 1.15, tz);
    let mut y = t.base;
    let mut rp = rt;
    let mut last_across = 0.0;
    for (level, puff) in column.iter_mut().enumerate() {
        let k = |what: u64| hash(day, what, t.index * LEVELS + level);
        let (kx, ky, kz) = (k(6), k(7), k(8));
        let up = count(level) / count(LEVELS - 1);
        // Higher bubbles rise later, so new tops keep welling up instead of the whole tower stretching and
        // shrinking
        let (grow, fade) = life(day, t.index, t.minutes - LAG * up);
        let below = rp;
        // Sizes bulge a little at the middle levels, so that towers are not all "large ball, then small
        // ball"
        rp = rt
            * (mix(1.0, mix(TOP_SIZE.0, TOP_SIZE.1, tx), up) + BULGE * (std::f32::consts::PI * up).sin())
            * mix(0.85, 1.15, kz)
            * (1.0 - FADE_SHRINK * fade * up);
        if level > 0 {
            rp = rp.min(below * NARROW);
        }
        // A rising top leans slightly downwind
        let side = (kx - 0.5) * rt * mix(0.6, 1.3, up) + up * up * rt * 0.2 + LEAN * rt * up * grow;
        // Keep the top of the highest puff, with part of its ragged edge, at about the cloud depth. The
        // centre of the lowest puff varies by tower, so the circles cut by the cloud base differ in width
        let cap = rp * (1.0 + 0.5 * RAGGED);
        let foot = t.base + rp * mix(0.30, 0.75, tz);
        let want = mix(
            foot,
            t.base + (tall * mix(BUBBLE, 1.0, grow.get()) - cap).max(rp * 0.35),
            up,
        );
        y = if level > 0 {
            want.min(y + STACK * (below + rp))
        } else {
            want
        };
        // A puff is never wider than the one below and stays near its centre. Otherwise a round ball would
        // sit on a thin neck; towering cumulus narrows upwards while new tops well up within the width of
        // the tower below
        let across = slot * r * SPREAD + side;
        let across = if level > 0 {
            across.clamp(last_across - below * SHIFT, last_across + below * SHIFT)
        } else {
            across
        };
        last_across = across;
        *puff = Puff {
            across,
            height: y,
            away: (ty - 0.5) * r * 0.9 + (ky - 0.5) * rt * 0.5,
            radius: rp,
            fade: fade * up,
        };
    }
}

// Extent of the tower `column`. The extra width for shading by other towers is 0.6 times the group size `r`
fn span(column: &[Puff], r: f32) -> Span {
    let outer = |p: &Puff| p.radius * (1.0 + RAGGED) * SPAN_MARGIN + p.across.abs() * (SPAN_MARGIN - 1.0);
    Span {
        from: column.iter().map(|p| p.across - outer(p)).fold(f32::MAX, f32::min),
        to: column.iter().map(|p| p.across + outer(p)).fold(f32::MIN, f32::max),
        top: column
            .iter()
            .map(|p| (p.height + p.radius * (1.0 + RAGGED)) * SPAN_MARGIN)
            .fold(0.0, f32::max),
        shade: r * 0.6,
    }
}
