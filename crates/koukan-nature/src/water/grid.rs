//! Height grid of a water surface. The surface is an `n` × `n` grid of heights, advanced with a finite-difference
//! wave equation: each cell is pulled toward the mean of its neighbours and moves on by the difference from its
//! previous height (the form in Hugo Elias, "2D Water"). Drops, touches and swimming bodies only poke the grid.
//! Waves then superpose (crests reinforce, crest and trough cancel), reflect at the rim, and weaken under covers
//! such as floating leaves. Renderers read the slopes ([`GridWater::slopes`]), for example for refraction and
//! caustics. The cost per step does not depend on the number of waves.
//!
//! Coordinates are x and z on the surface, with the origin at the centre. The grid is the square from `-extent`
//! to `extent`. Cells outside the circle of radius `extent`, and the outermost row and column on each side, are the
//! rim, where the height stays 0.

use koukan_util::units::Seconds;
/// Default number of cells per side, and the maximum for a grid that is also rendered. At 128 cells, a surface 45
/// cm across has cells of about 3.5 mm. At 512, the slopes take 2 MB as two `f32` per cell.
pub const N: usize = 128;
pub const MAX_N: usize = 512;
/// Maximum number of cells per side for offline reference runs.
pub const MAX_REFERENCE_N: usize = 2048;
/// Square of the Courant number in Elias's scheme (new height = twice the mean of the 4 neighbours − previous
/// height).
const ELIAS: f32 = 0.5;
/// [`N`] as `f32`; the two must be equal.
pub const N_F32: f32 = 128.0;
/// `STEP` is the default time step (s). `MAX_OWED` limits how much time (s) one call to [`GridWater::advance`]
/// can catch up on, so that a long pause is not simulated in full. The limit is the larger of `MAX_OWED` and 4
/// steps, plus one step so that the remainder of the previous call is kept. At 0.25 s, waves keep their real
/// speed down to 4 updates per second.
pub const STEP: f32 = 1.0 / 60.0;
pub const MAX_OWED: f32 = 0.25;
const OWED_SLACK: f32 = 1e-6;
/// Heights below this on the whole surface count as still. It is far above the smallest normal `f32` (1.2e-38), so
/// that calmer parts of the surface seldom get there first.
const STILL: f32 = 1e-30;
/// Factor applied per step, for viscosity and for removing waves too fine for the grid. It scales the squared
/// amplitude, so 0.97^60 ≈ 16% of the wave energy remains after 60 steps (1 s), and rings from raindrops fade in
/// about a second.
pub const DAMP: f32 = 0.97;
/// For grids that run at physical wave speed: the damping factor over one second (equal to 0.97^60; like [`DAMP`]
/// it applies to the squared amplitude), the number of cells a wave crosses per step in this scheme (1/√2), and
/// the shortest wave the grid can represent (4 cells).
pub const KEEP_PER_SECOND: f32 = 0.161;
const CELLS_PER_STEP: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// Upper and lower limits of the Courant number (cells a wave crosses per step). In two dimensions the
/// 4-neighbour scheme is unstable above 1/√2; Elias's scheme runs exactly at the limit. Smaller values cover the
/// same time in finer steps.
pub const COURANT_MAX: f32 = CELLS_PER_STEP;
pub const COURANT_MIN: f32 = 0.05;

/// Settings of the time stepping: the Courant number, the form of damping, the smallest width of a poke (m; 0
/// means [`SPREAD`] cells), the impulse time of a poke (s; 0 means the step this grid would have at the maximum
/// Courant number), and the stencil. A fixed physical poke width gives the same bump at every grid resolution.
///
/// The scheme treats the difference from the previous height as velocity, so a poke ("0 before, a bump now")
/// launches the water at bump height ÷ step. The step is proportional to the cell size, so without a fixed
/// impulse time a finer grid would launch harder and results would not converge with resolution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stepping {
    pub courant: f32,
    pub damping: Damping,
    pub poke_width: f32,
    pub impulse: f32,
    pub stencil: Stencil,
}

impl Stepping {
    /// Standard real-time settings, as used by [`GridWater::physical`].
    pub const DEVICE: Self = Self {
        courant: COURANT_MAX,
        damping: Damping::Elias,
        poke_width: 0.0,
        impulse: 0.0,
        stencil: Stencil::Cross,
    };
}

/// Which neighbours a cell reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stencil {
    /// The 4 edge neighbours (Elias's form). Wave speed depends on direction: finer waves travel faster along the
    /// diagonals, so rings only 4 to 8 cells long look like rounded squares.
    Cross,
    /// A 9-point form that adds the 4 diagonal neighbours at 1/4 of the edge weight (Laplacian ≈ (4 × edges +
    /// corners − 20 × centre) / 6). The directional error of the wave speed is of fourth order, so rings stay
    /// round. Its Courant limit is √(3/4), so the limit 1/√2 is safe.
    Square,
}

/// Form of the damping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damping {
    /// Elias's form: multiplies the whole new height by the factor kept per step. This also scales the previous
    /// height, which adds an artificial restoring force (like a mass term of 2γ/Δt in the wave equation). With
    /// finer steps, long waves lag more and the centre keeps oscillating.
    Elias,
    /// Resistance proportional to velocity (a finite difference of `h_tt + 2γ h_t = c² ∇² h`). As in Elias's
    /// form, the amplitude of a wave that swings falls by the square root of [`KEEP_PER_SECOND`] each second. A wave
    /// longer than about 7 times the distance waves travel in a second (1.2 m at 0.18 m/s) does not swing here. It
    /// sinks back more slowly: in a pool of 1 m radius, once the shorter waves are gone, about 68% (64 cells per
    /// side) to 79% (128) of the energy is left after each second, not 16%.
    Viscous,
}
const SHORTEST_CELLS: f32 = 4.0;
/// Extra factor per step under a cover, which holds the surface down so that waves hardly pass.
pub const UNDER_PAD: f32 = 0.6;
/// Width of a poke in cells (standard deviation of the Gaussian).
pub const SPREAD: f32 = 0.8;

/// Height grid of a water surface.
#[derive(Clone, Debug)]
pub struct GridWater {
    extent: f32,
    /// Cells per side, seconds per step, and factor kept per step.
    n: usize,
    step: f32,
    damp: f32,
    /// Square of the Courant number (1/2 in Elias's scheme), and the share of a poke also added to the previous
    /// height (1 − step ÷ impulse time; 0 with the standard settings). Adding it makes the launch speed equal to
    /// bump height ÷ impulse time (`impulse` in [`Stepping`]), whatever the step.
    courant2: f32,
    lag: f32,
    damping: Damping,
    stencil: Stencil,
    /// Smallest width of a poke (standard deviation, in surface coordinates). 0 means [`SPREAD`] cells.
    wide: f32,
    now: Vec<f32>,
    before: Vec<f32>,
    /// Factor kept per step for each cell: 0 on the rim, small under covers.
    keep: Vec<f32>,
    /// Centre coordinates of the columns, also used for the rows (x and z).
    coords: Vec<f32>,
    /// Time not yet simulated (s).
    owed: f32,
    /// Steps on the CPU, wrapping to 0 every 256: then [`Self::rest`] runs.
    since_rest: u8,
    /// Work queued for a GPU, or `None` when the CPU advances the grid ([`Self::defer`]).
    plan: Option<GridPlan>,
}

/// Work queued for advancing the grid on a GPU. The `gpu` module (feature `gpu`) replays it with the same
/// equations, run by run: first the pokes, then the steps. In this mode only the GPU holds the heights.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct GridPlan {
    /// Pokes: x and z (surface coordinates), height, and width (standard deviation of the Gaussian; it reaches 3
    /// widths).
    pub pokes: Vec<[f32; 4]>,
    /// Runs: (number of pokes up to this point, number of steps that follow). Each run's pokes start where the
    /// previous run's ended.
    pub runs: Vec<(u32, u32)>,
    /// Whether the per-cell factors ([`GridWater::keep`]) must be sent again, because the grid is new or covers
    /// moved.
    pub keep_changed: bool,
    /// Whether to reset the heights to still water, because more work was queued than the limits allow.
    pub restart: bool,
}

/// Limits on the runs and pokes in one plan, shared with the `gpu` module. Beyond them, the queued work is
/// dropped and the surface restarts from still water.
pub const PLAN_RUNS: usize = 64;
pub const PLAN_POKES: usize = 256;

impl GridPlan {
    // Drops the queued work and marks the surface to restart from still water.
    fn overflow(&mut self) {
        self.pokes.clear();
        self.runs.clear();
        self.restart = true;
    }
}

/// Coefficients of one step, shared by the CPU and the shader `water.wgsl`: new height = (`c2` × neighbour sum +
/// `centre` × height − `back` × previous height) × `scale`, then × the cell's kept factor × `local`. With the
/// 9-point stencil (`square`) the neighbour sum is (4 × edges + corners) / 6. `lag` is the share of a poke also
/// added to the previous height.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Kernel {
    pub c2: f32,
    pub centre: f32,
    pub back: f32,
    pub scale: f32,
    pub local: f32,
    pub square: bool,
    pub lag: f32,
}

impl GridWater {
    /// A still surface of radius `extent`, with the default [`N`] cells per side and [`STEP`] seconds per step.
    #[must_use]
    pub fn new(extent: f32) -> Self {
        Self::sized(extent, N, STEP, DAMP)
    }

    /// A grid whose waves spread at physical speed. One surface unit is `ripples.unit` metres, the radius is
    /// `extent`, and there are `n` cells per side (clamped to 8 to [`MAX_N`]). The step is chosen so that waves,
    /// which cross 1/√2 cells per step here, move at the group speed of the longer of 4 cells and
    /// [`crate::water::ripple::RING_WAVELENGTH`]. Surfaces of any size therefore share the same speed in m/s,
    /// unless the step reaches its limits (1e-4 to 0.1 s).
    #[must_use]
    pub fn physical(extent: f32, ripples: crate::water::ripple::Ripples, n: usize) -> Self {
        Self::physical_with(extent, ripples, n.clamp(8, MAX_N), Stepping::DEVICE)
    }

    /// [`Self::physical`] with explicit [`Stepping`]. `n` is clamped to 8 to [`MAX_REFERENCE_N`] and the Courant
    /// number to [`COURANT_MIN`] to [`COURANT_MAX`]. With [`Stepping::DEVICE`] and `n` up to [`MAX_N`] the grid
    /// is bit-for-bit the same as [`Self::physical`].
    #[must_use]
    pub fn physical_with(extent: f32, ripples: crate::water::ripple::Ripples, n: usize, stepping: Stepping) -> Self {
        let n = n.clamp(8, MAX_REFERENCE_N);
        let courant = stepping.courant.clamp(COURANT_MIN, COURANT_MAX);
        let cell_m = 2.0 * extent * ripples.unit / f32::from(u16::try_from(n).unwrap_or(u16::MAX));
        let wavelength = (SHORTEST_CELLS * cell_m).max(crate::water::ripple::RING_WAVELENGTH);
        let speed = crate::water::ripple::group_speed(wavelength);
        let step = (cell_m * courant / speed.max(1e-4)).clamp(1e-4, 0.1);
        let mut g = Self::sized(extent, n, step, KEEP_PER_SECOND.powf(step));
        // At the limit, keep Elias's value: the square of 1/√2 is not exactly 1/2 in f32.
        if courant < COURANT_MAX {
            g.courant2 = courant * courant;
        }
        // Impulse time; if not set, the step this grid would have at the maximum Courant number.
        let impulse = if stepping.impulse > 0.0 {
            stepping.impulse
        } else if courant < COURANT_MAX {
            step * COURANT_MAX / courant
        } else {
            step
        };
        if step < impulse {
            g.lag = (1.0 - step / impulse).clamp(0.0, 1.0);
        }
        g.damping = stepping.damping;
        g.stencil = stepping.stencil;
        g.wide = (stepping.poke_width / ripples.unit.max(1e-6)).max(0.0);
        g
    }

    fn sized(extent: f32, n: usize, step: f32, damp: f32) -> Self {
        let mut g = Self {
            extent,
            n,
            step,
            damp,
            courant2: ELIAS,
            lag: 0.0,
            damping: Damping::Elias,
            stencil: Stencil::Cross,
            wide: 0.0,
            now: vec![0.0; n * n],
            before: vec![0.0; n * n],
            keep: vec![0.0; n * n],
            coords: Vec::with_capacity(n),
            owed: 0.0,
            since_rest: 0,
            plan: None,
        };
        let c = g.cell();
        let mut at = -extent + c / 2.0;
        for _ in 0..n {
            g.coords.push(at);
            at += c;
        }
        g.cover(&[]);
        g
    }

    /// Cells per side.
    #[must_use]
    pub const fn side(&self) -> usize {
        self.n
    }

    /// Seconds per step.
    #[must_use]
    pub const fn step(&self) -> f32 {
        self.step
    }

    /// Radius of the surface.
    #[must_use]
    pub const fn extent(&self) -> f32 {
        self.extent
    }

    /// Size of a cell (surface coordinates).
    #[must_use]
    pub fn cell(&self) -> f32 {
        2.0 * self.extent / f32::from(u16::try_from(self.n).unwrap_or(u16::MAX))
    }

    /// Centre (x, z) of cell (i, j).
    fn center(&self, i: usize, j: usize) -> (f32, f32) {
        (self.coords[i], self.coords[j])
    }

    /// Sets the cells under `covers` to damp waves. Call it again whenever the covers move; it also clears any
    /// walls.
    pub fn cover(&mut self, covers: &[Cover]) {
        let r2 = self.extent * self.extent;
        for j in 0..self.n {
            for i in 0..self.n {
                let (x, z) = self.center(i, j);
                // A step does not write the outermost cells, so water there would stay for ever
                let border = i.min(j) == 0 || i.max(j) + 1 == self.n;
                let inside = x * x + z * z < r2 && !border;
                let under = covers.iter().any(|c| (x - c.x).hypot(z - c.z) < c.r);
                self.keep[j * self.n + i] = match (inside, under) {
                    (false, _) => 0.0,
                    (true, true) => self.damp * UNDER_PAD,
                    (true, false) => self.damp,
                };
            }
        }
        if let Some(plan) = &mut self.plan {
            plan.keep_changed = true;
        }
    }

    /// Turns the cells inside `walls` (discs given as centre x, z and radius) into rim, for example for rocks
    /// that break the surface: waves reflect instead of passing. Call it again after moving them; [`Self::cover`]
    /// clears them.
    pub fn wall(&mut self, walls: &[[f32; 3]]) {
        // For each disc, visit only the cells around it. The cell centres are in ascending order.
        let coords = &self.coords;
        let span =
            |mid: f32, r: f32| coords.partition_point(|&v| v < mid - r)..coords.partition_point(|&v| v <= mid + r);
        for &[cx, cz, r] in walls {
            for j in span(cz, r) {
                for i in span(cx, r) {
                    let (x, z) = self.center(i, j);
                    if (x - cx).hypot(z - cz) < r {
                        self.keep[j * self.n + i] = 0.0;
                    }
                }
            }
        }
        if let Some(plan) = &mut self.plan {
            plan.keep_changed = true;
        }
    }

    /// Shortest wave the grid can represent (surface coordinates): normally 4 cells. If pokes have a minimum
    /// width, it is instead the strongest wavelength such a bump raises (2π × width, since a Gaussian bump's
    /// waves peak at wavenumber 1/width). Feed shorter waves in weakly.
    #[must_use]
    pub fn shortest(&self) -> f32 {
        let c = self.cell();
        if self.wide > SPREAD * c {
            std::f32::consts::TAU * self.wide
        } else {
            SHORTEST_CELLS * c
        }
    }

    /// Raises the surface around (x, z) by a Gaussian bump of the given `height`. The rim is not moved. If a
    /// minimum width applies ([`Stepping`]), the bump is made higher by the same ratio as it is wider, which
    /// keeps its slope. Does nothing if an argument, or the height after that, is not finite: one such cell would
    /// spread over the whole surface and never settle.
    pub fn poke(&mut self, x: f32, z: f32, height: f32) {
        let c = self.cell();
        let own = SPREAD * c;
        let (spread, reach, height) = if self.wide > own {
            (self.wide, 3.0 * self.wide, height * self.wide / own)
        } else {
            (own, SPREAD * 3.0 * c, height)
        };
        if !(x.is_finite() && z.is_finite() && height.is_finite()) {
            return;
        }
        if let Some(plan) = &mut self.plan {
            if plan.pokes.len() >= PLAN_POKES {
                plan.overflow();
            }
            plan.pokes.push([x, z, height, spread]);
            return;
        }
        for j in 0..self.n {
            let dz = self.coords[j] - z;
            if dz.abs() > reach {
                continue;
            }
            for i in 0..self.n {
                let dx = self.coords[i] - x;
                let k = j * self.n + i;
                if dx.abs() > reach || self.keep[k] <= 0.0 {
                    continue;
                }
                let lift = height * (-(dx * dx + dz * dz) / (2.0 * spread * spread)).exp();
                self.now[k] += lift;
                if self.lag.to_bits() != 0 {
                    self.before[k] += lift * self.lag;
                }
            }
        }
    }

    /// Range of cells within `reach` of (x, z), as (first column, column end, first row, row end) with exclusive
    /// ends. `None` if it misses the grid or an argument is not finite.
    #[must_use]
    pub fn span(&self, x: f32, z: f32, reach: f32) -> Option<(usize, usize, usize, usize)> {
        if !(reach.is_finite() && x.is_finite() && z.is_finite()) {
            return None;
        }
        // The cell centres are in ascending order, so binary search finds the ends of the range.
        let range = |v: f32| {
            (
                self.coords.partition_point(|&c| c < v - reach),
                self.coords.partition_point(|&c| c <= v + reach),
            )
        };
        let ((i0, i1), (j0, j1)) = (range(x), range(z));
        (i0 < i1 && j0 < j1).then_some((i0, i1, j0, j1))
    }

    /// Centre coordinate of column or row `i` (for x and z alike); 0 if out of range.
    #[must_use]
    pub fn coord(&self, i: usize) -> f32 {
        self.coords.get(i).copied().unwrap_or(0.0)
    }

    /// Advances by `dt` in fixed steps, so waves spread at the same speed at any frame rate as long as `dt` stays
    /// below the catch-up limit ([`MAX_OWED`]). Does nothing if `dt` is not finite or not positive.
    ///
    /// Once every height is below 1e-30, all become 0 (checked every 256 steps), so that a surface left alone comes to
    /// rest. This is tested, not proved: on three surfaces with the settings of [`Self::new`], each at rest within 6000
    /// steps (100 s) after its last drop. A GPU ([`Self::defer`]) does not do this.
    pub fn advance(&mut self, dt: Seconds) {
        let dt = dt.0;
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.owed = (self.owed + dt).min(MAX_OWED.max(self.step * 4.0) + self.step);
        // Step slightly early, so that rounding in the remainder does not delay a step.
        let mut ticks = 0_u32;
        while self.owed >= self.step - OWED_SLACK {
            self.owed -= self.step;
            ticks += 1;
            if self.plan.is_none() {
                self.tick();
                self.since_rest = self.since_rest.wrapping_add(1);
                if self.since_rest == 0 {
                    self.rest();
                }
            }
        }
        if let Some(plan) = &mut self.plan
            && ticks > 0
        {
            if plan.runs.len() >= PLAN_RUNS {
                plan.overflow();
            }
            plan.runs
                .push((u32::try_from(plan.pokes.len()).unwrap_or(u32::MAX), ticks));
        }
    }

    /// Selects whether a GPU advances the grid. When on, pokes and step counts are only queued for
    /// [`Self::take_plan`], and the heights here stay 0. Switching either way restarts from still water.
    pub fn defer(&mut self, on: bool) {
        if on == self.plan.is_some() {
            return;
        }
        self.now.fill(0.0);
        self.before.fill(0.0);
        self.since_rest = 0;
        self.plan = on.then(|| GridPlan {
            keep_changed: true,
            ..GridPlan::default()
        });
    }

    /// Requests that the next plan send the per-cell factors again, for example after recreating the GPU buffers.
    /// The queued work is kept.
    pub fn resend_keep(&mut self) {
        if let Some(plan) = &mut self.plan {
            plan.keep_changed = true;
        }
    }

    /// Whether a GPU advances the grid.
    #[must_use]
    pub const fn deferred(&self) -> bool {
        self.plan.is_some()
    }

    /// Takes the queued work. Pokes after the last run become a run with no steps. Empty if the CPU advances the
    /// grid.
    pub fn take_plan(&mut self) -> GridPlan {
        let Some(plan) = &mut self.plan else {
            return GridPlan::default();
        };
        let poked = u32::try_from(plan.pokes.len()).unwrap_or(u32::MAX);
        if plan.runs.last().map_or(0, |r| r.0) < poked {
            plan.runs.push((poked, 0));
        }
        std::mem::take(plan)
    }

    /// Factor kept per step for each cell: 0 on the rim, small under covers.
    #[must_use]
    pub fn keep(&self) -> &[f32] {
        &self.keep
    }

    /// Coefficients of one step, the same as the CPU uses.
    #[must_use]
    pub fn kernel(&self) -> Kernel {
        let square = self.stencil == Stencil::Square;
        let c2 = self.courant2;
        let centre = if square { 2.0 - 20.0 / 6.0 * c2 } else { 2.0 - 4.0 * c2 };
        let (back, scale, local) = self.damping_terms();
        Kernel {
            c2,
            centre,
            back,
            scale,
            local,
            square,
            lag: self.lag,
        }
    }

    // Damping coefficients: (factor on the previous height, factor on the whole, factor on the per-cell value).
    fn damping_terms(&self) -> (f32, f32, f32) {
        match self.damping {
            Damping::Elias => (1.0, 1.0, 1.0),
            Damping::Viscous => {
                let g = -0.5 * self.damp.max(f32::MIN_POSITIVE).ln();
                (1.0 - g, 1.0 / (1.0 + g), 1.0 / self.damp.max(f32::MIN_POSITIVE))
            }
        }
    }

    // One step in Elias's form: new height = twice the mean of the 4 neighbours − previous height. The rim stays
    // 0.
    fn tick(&mut self) {
        if self.courant2.to_bits() != ELIAS.to_bits()
            || self.damping == Damping::Viscous
            || self.stencil == Stencil::Square
        {
            self.tick_fine();
            return;
        }
        elias_step(self.n, &self.now, &mut self.before, &self.keep);
        std::mem::swap(&mut self.now, &mut self.before);
    }

    // Makes the surface still once every height is below `STILL`. The damping alone never does: near the smallest
    // `f32`, multiplying by the factor rounds back to the same value, and processors can take many times longer on
    // such numbers. While any wave is left, nothing changes: rounding single small heights to 0 would change the
    // front of a wave.
    fn rest(&mut self) {
        if self.now.iter().chain(&self.before).all(|h| h.abs() < STILL) {
            self.now.fill(0.0);
            self.before.fill(0.0);
        }
    }

    // One step in the general form of the scheme: new height = C² × (neighbour sum − 4 × height) + 2 × height −
    // previous height. With 4 neighbours and C² = 1/2 this is Elias's form. The 9-point form uses (4 × edges +
    // corners) / 6 as the sum and 20/6 as the centre weight. Elias damping multiplies the whole by the kept
    // factor; viscous damping uses g = γΔt in (… − (1 − g) × previous height) / (1 + g), and then applies each
    // cell's factor relative to open water (0.6 under covers, 0 outside the rim).
    fn tick_fine(&mut self) {
        let n = self.n;
        let Kernel {
            c2,
            centre,
            back,
            scale,
            local,
            square,
            ..
        } = self.kernel();
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let k = j * self.n + i;
                let edges = self.now[k - 1] + self.now[k + 1] + self.now[k - n] + self.now[k + n];
                let around = if square {
                    let corners = self.now[k - n - 1] + self.now[k - n + 1] + self.now[k + n - 1] + self.now[k + n + 1];
                    (4.0 * edges + corners) / 6.0
                } else {
                    edges
                };
                let next = (around * c2 + self.now[k] * centre - back * self.before[k]) * scale;
                self.before[k] = next * self.keep[k] * local;
            }
        }
        std::mem::swap(&mut self.now, &mut self.before);
    }

    /// Courant number: cells a wave crosses per step.
    #[must_use]
    pub fn courant(&self) -> f32 {
        self.courant2.sqrt()
    }

    /// Height of cell (i, j). Both indices must be below [`Self::side`].
    #[must_use]
    pub fn height(&self, i: usize, j: usize) -> f32 {
        self.now.get(j * self.n + i).copied().unwrap_or(0.0)
    }

    /// Height at (x, z), taken from the nearest cell.
    #[must_use]
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let near = |v: f32| {
            (0..self.n)
                .min_by(|&a, &b| (self.coords[a] - v).abs().total_cmp(&(self.coords[b] - v).abs()))
                .unwrap_or(0)
        };
        self.height(near(x), near(z))
    }

    /// Writes the slope of every cell (derivatives of height along x and z, from neighbour differences) to `out`
    /// as interleaved x, z pairs, 2 × side × side values. The outermost cells are 0.
    pub fn slopes(&self, out: &mut Vec<f32>) {
        let n = self.n;
        out.clear();
        out.resize(2 * n * n, 0.0);
        let twice = 2.0 * self.cell();
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let k = j * n + i;
                out[2 * k] = (self.now[k + 1] - self.now[k - 1]) / twice;
                out[2 * k + 1] = (self.now[k + n] - self.now[k - n]) / twice;
            }
        }
    }

    /// Sum of squared heights: a measure of wave activity that shows whether the surface is settling.
    #[must_use]
    pub fn energy(&self) -> f32 {
        self.now.iter().map(|h| h * h).sum()
    }
}

/// A round object floating on the surface that damps waves, such as a leaf: centre and radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cover {
    pub x: f32,
    pub z: f32,
    pub r: f32,
}

/// One step of the Elias form (C² = 1/2, the four neighbors, and the damping factor on the whole new height) on a grid
/// of `n` cells a side, stored row by row: `before[k] = ((sum of the neighbors in now) * 0.5 - before[k]) * keep[k]`.
/// Border cells are not written. The caller swaps `now` and `before` for the next step. [`TICK_WGSL`] is the same step
/// in WGSL for 128 cells a side.
///
/// # Panics
/// If `now`, `before` or `keep` is shorter than `n * n`.
pub fn elias_step(n: usize, now: &[f32], before: &mut [f32], keep: &[f32]) {
    for j in 1..n.saturating_sub(1) {
        for i in 1..n - 1 {
            let k = j * n + i;
            let around = now[k - 1] + now[k + 1] + now[k - n] + now[k + n];
            before[k] = (around * 0.5 - before[k]) * keep[k];
        }
    }
}

/// [`elias_step`] for 128 cells a side in WGSL (`water_tick`), as one module without imports. One call steps the whole
/// grid: it is a reference, not a parallel kernel (the feature `gpu` has one).
pub const TICK_WGSL: &str = include_str!("../../shaders/plain/water_tick.wgsl");
