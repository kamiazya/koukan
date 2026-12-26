//! Surface flow of a pond, as felt by floating petals and leaves: the current from inlet to outlet ([`Current`])
//! plus the surface drift caused by wind ([`Flow::blow`]), diverted by rocks that break the surface and with
//! eddies behind them.
//!
//! - **Around rocks**: each rock is a disc at the water level. The flow at the rock is bent by the potential flow
//!   around a cylinder (Milne-Thomson's circle theorem, which adds the doublet term R²/r² (U − 2 (U·r̂) r̂)
//!   outside the disc). The flow stops at the front and back and speeds up at the sides. Terms of several rocks
//!   are summed, an approximation for rocks that are far apart.
//! - **Eddies behind rocks**: when the Reynolds number U D / ν (rock width D, flow speed U) exceeds [`SHED_RE`],
//!   eddies are shed from alternate sides (a Kármán vortex street; Strouhal number 0.2 = frequency × D / U; it
//!   starts at Re ≈ 47 for a cylinder). Each is a Lamb–Oseen vortex (`water::vortex`), carried more slowly than
//!   the flow ([`CARRY`]) and weakening with age. Because wind changes the direction and speed of the flow,
//!   eddies are state that moves with the local flow.
//! - **Orders of magnitude**: a calm current of about 0.3 mm/s sheds roughly one eddy an hour behind a rock 50 cm
//!   wide, too weak to see. In a 3 m/s wind the surface moves at 2 to 4 cm/s, and an eddy every 30 to 60 s turns
//!   floating objects.
//! - Lengths are in pond coordinates (one metre is `meter` in [`Flow::new`]), speeds in coordinate units per
//!   second.

use super::current::Current;
use super::vortex::{lamb_oseen, strength_for};
use koukan_util::units::Seconds;

/// Maximum number of rocks and of eddies.
pub const MAX_ROCKS: usize = 8;
pub const MAX_EDDIES: usize = 24;
/// Reynolds number at which vortex shedding starts (vortex street behind a cylinder; Re ≈ 47 in Williamson 1996),
/// and the kinematic viscosity of water (m²/s, 20 °C).
pub const SHED_RE: f32 = 47.0;
pub const WATER_NU: f32 = 1.0e-6;
/// Strouhal number; offset of the eddies from the centre line and their core radius, both as fractions of the
/// rock width; and peak swirl speed as a fraction of the flow speed. Based on rocks 0.3 and 0.4 m wide in a
/// stream, with cores of 0.07 and 0.09 m and swirl fractions of 0.4 to 0.46.
pub const STROUHAL: f32 = 0.2;
pub const SPREAD: f32 = 0.3;
pub const CORE: f32 = 0.23;
pub const SPIN: f32 = 0.43;
/// `CARRY` is the speed of an eddy relative to the local flow. `LIFE` and `GROW` are the times until an eddy
/// disappears and until it reaches full strength, in units of rock width ÷ flow speed. `LONGEST` caps the
/// lifetime (s), so that eddies in calm water do not linger for hours (estimate).
pub const CARRY: f32 = 0.8;
pub const LIFE: f32 = 6.0;
pub const GROW: f32 = 0.6;
pub const LONGEST: f32 = 600.0;

/// A rock breaking the surface (centre and radius in pond coordinates), progress to its next eddy (0 to 1), and
/// the side of that eddy.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rock {
    at: [f32; 2],
    radius: f32,
    phase: f32,
    left: bool,
}

/// One eddy shed by a rock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Eddy {
    at: [f32; 2],
    /// Circulation at full strength (positive counter-clockwise seen from above), core radius, age (s), lifetime
    /// (s), and time to full strength (s).
    strength: f32,
    core: f32,
    age: f32,
    life: f32,
    grow: f32,
}

/// Surface flow of a pond.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flow {
    current: Current,
    /// Surface drift caused by wind (coordinate units / s), taken as uniform.
    drift: [f32; 2],
    meter: f32,
    rocks: [Rock; MAX_ROCKS],
    rock_count: usize,
    eddies: [Eddy; MAX_EDDIES],
    eddy_count: usize,
}

impl Flow {
    /// A pond with the given `current` and no rocks. One metre is `meter` coordinate units.
    #[must_use]
    pub fn new(current: Current, meter: f32) -> Self {
        Self {
            current,
            drift: [0.0; 2],
            meter,
            rocks: [Rock::default(); MAX_ROCKS],
            rock_count: 0,
            eddies: [Eddy::default(); MAX_EDDIES],
            eddy_count: 0,
        }
    }

    /// Sets the rocks that break the surface (x, z and radius in m). Only the first [`MAX_ROCKS`] are used. If
    /// they are unchanged, eddies and shedding progress are kept; otherwise both are reset.
    pub fn set_rocks(&mut self, rocks: &[[f32; 3]]) {
        let next: Vec<[f32; 3]> = rocks
            .iter()
            .take(MAX_ROCKS)
            .map(|r| r.map(|v| v * self.meter))
            .collect();
        let same = next.len() == self.rock_count
            && next
                .iter()
                .zip(&self.rocks)
                .all(|(next, rock)| next.map(f32::to_bits) == [rock.at[0], rock.at[1], rock.radius].map(f32::to_bits));
        if same {
            return;
        }
        self.rocks = [Rock::default(); MAX_ROCKS];
        for (slot, [x, z, r]) in self.rocks.iter_mut().zip(&next) {
            *slot = Rock {
                at: [*x, *z],
                radius: *r,
                ..Rock::default()
            };
        }
        self.rock_count = next.len();
        self.eddy_count = 0;
    }

    /// Sets the surface drift caused by wind (x and z, coordinate units / s).
    pub const fn blow(&mut self, drift: [f32; 2]) {
        self.drift = drift;
    }

    /// Flow at (`x`, `z`) without rocks and eddies: current plus wind drift.
    fn free(&self, x: f32, z: f32) -> [f32; 2] {
        let [cx, cz] = self.current.at(x, z);
        [cx + self.drift[0], cz + self.drift[1]]
    }

    /// Flow at (`x`, `z`) without eddies, diverted by rocks; 0 inside a rock.
    fn steady(&self, x: f32, z: f32) -> [f32; 2] {
        let [mut ux, mut uz] = self.free(x, z);
        for rock in &self.rocks[..self.rock_count] {
            let (dx, dz) = (x - rock.at[0], z - rock.at[1]);
            let r2 = dx * dx + dz * dz;
            let big2 = rock.radius * rock.radius;
            if r2 <= big2 {
                return [0.0, 0.0];
            }
            // Bend the flow at the rock by the potential flow around a cylinder.
            let [fx, fz] = self.free(rock.at[0], rock.at[1]);
            let r = r2.sqrt();
            let (nx, nz) = (dx / r, dz / r);
            let along = fx * nx + fz * nz;
            let k = big2 / r2;
            ux += k * (fx - 2.0 * along * nx);
            uz += k * (fz - 2.0 * along * nz);
        }
        [ux, uz]
    }

    /// Surface flow at (`x`, `z`) (coordinate units / s); 0 inside a rock.
    #[must_use]
    pub fn at(&self, x: f32, z: f32) -> [f32; 2] {
        if self.inside_rock(x, z) {
            return [0.0, 0.0];
        }
        let [mut ux, mut uz] = self.steady(x, z);
        for e in &self.eddies[..self.eddy_count] {
            let ([ex, ez], _) = lamb_oseen(e.now(), e.core, (x - e.at[0], z - e.at[1]));
            ux += ex;
            uz += ez;
        }
        [ux, uz]
    }

    fn inside_rock(&self, x: f32, z: f32) -> bool {
        self.rocks[..self.rock_count]
            .iter()
            .any(|r| (x - r.at[0]).hypot(z - r.at[1]) <= r.radius)
    }

    /// Number of eddies currently on the surface.
    #[must_use]
    pub const fn eddies(&self) -> usize {
        self.eddy_count
    }

    /// Advances by `dt`: carries eddies with the local flow, drops the expired ones, and sheds new ones, at most
    /// one per rock and call. Does nothing if `dt` is not finite or not positive.
    pub fn step(&mut self, dt: Seconds) {
        if !dt.0.is_finite() || dt.0 <= 0.0 {
            return;
        }
        for k in 0..self.eddy_count {
            let e = self.eddies[k];
            let [ux, uz] = self.steady(e.at[0], e.at[1]);
            let moved = &mut self.eddies[k];
            moved.at[0] += CARRY * ux * dt.0;
            moved.at[1] += CARRY * uz * dt.0;
            moved.age += dt.0;
        }
        let mut kept = 0;
        for k in 0..self.eddy_count {
            let e = self.eddies[k];
            if e.age < e.life && !self.inside_rock(e.at[0], e.at[1]) {
                self.eddies[kept] = e;
                kept += 1;
            }
        }
        self.eddy_count = kept;
        for k in 0..self.rock_count {
            if let Some(e) = self.shed(k, dt) {
                self.add(e);
            }
        }
    }

    // The eddy shed behind rock `k` during `dt`, if any.
    fn shed(&mut self, k: usize, dt: Seconds) -> Option<Eddy> {
        let dt = dt.0;
        let rock = self.rocks[k];
        let [fx, fz] = self.free(rock.at[0], rock.at[1]);
        let speed = fx.hypot(fz);
        let width = 2.0 * rock.radius;
        let reynolds = speed * width / (self.meter * self.meter).max(f32::EPSILON) / WATER_NU;
        if reynolds < SHED_RE || width <= 0.0 {
            return None;
        }
        // Two eddies per period, one from each side.
        let slot = &mut self.rocks[k];
        slot.phase += dt * 2.0 * STROUHAL * speed / width;
        if slot.phase < 1.0 {
            return None;
        }
        slot.phase = slot.phase.fract();
        slot.left = !slot.left;
        let (ax, az) = (fx / speed, fz / speed);
        let side = if slot.left { 1.0 } else { -1.0 };
        // Behind the rock, offset to one side. The flow is faster on the outside, so an eddy on the + side (the
        // flow direction turned 90° from +x toward +z) turns counter-clockwise seen from above.
        let at = [
            rock.at[0] + ax * rock.radius - az * side * SPREAD * width,
            rock.at[1] + az * rock.radius + ax * side * SPREAD * width,
        ];
        let time = width / speed;
        Some(Eddy {
            at,
            strength: side * strength_for(CORE * width, SPIN, speed),
            core: CORE * width,
            age: 0.0,
            life: (LIFE * time).min(LONGEST),
            grow: GROW * time,
        })
    }

    fn add(&mut self, e: Eddy) {
        if self.eddy_count == MAX_EDDIES {
            // Drop the oldest eddy.
            self.eddies.copy_within(1.., 0);
            self.eddy_count -= 1;
        }
        self.eddies[self.eddy_count] = e;
        self.eddy_count += 1;
    }
}

impl Eddy {
    // Current circulation: grows after birth, then fades until the end of life.
    fn now(&self) -> f32 {
        self.strength * crate::math::smoothstep(0.0, self.grow, self.age) * (1.0 - self.age / self.life).max(0.0)
    }
}
