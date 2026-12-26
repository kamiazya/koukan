//! Grows plant shapes. A growth form (a tufted grass [`Tuft`] or a branching tree [`Branching`])
//! and its present condition ([`Stage`] or [`Leafing`]) determine a skeleton of stems, leaves and
//! blooms ([`Plant`], a bundle of polylines with width). The same seed gives the same shape.
//!
//! The caller supplies the numbers of a species (height, number of stems, leaf length), decides the
//! stage from the calendar, and draws the skeleton. Coordinates are in meters, with y up, x
//! sideways, z toward the viewer, and the origin at the base of the plant.

use koukan_util::rng::Rng;
use koukan_util::units::{Meters, Share};

/// A part of a plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// A stem, trunk or branch (stiff; carries leaves and blooms).
    Stem,
    /// A leaf (flat; catches light).
    Leaf,
    /// A bloom: a flower, or the seed head of a grass.
    Bloom,
}

/// One polyline with width, from the base to the tip.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Strand {
    pub part: Part,
    /// Points (m).
    pub points: Vec<[f32; 3]>,
    /// Width at each point (m; the breadth of a leaf, the thickness of a stem or seed head).
    pub widths: Vec<f32>,
    /// A mark for condition or color (0 to 1). In a [`Tuft`], the green fraction of a leaf or stem
    /// and how far a seed head has opened. In a [`Branching`] tree, how far a leaf has colored (0
    /// is green), and 1 for an open flower or 0 for one that has lost its petals.
    pub tone: f32,
    /// Direction the surface faces (a unit vector: the upper side of a leaf, the front of an open
    /// flower). All zeros means it is not given (stems, and the leaves and seed heads of a
    /// [`Tuft`]).
    pub facing: [f32; 3],
}

/// Strength with which a crown of randomly oriented leaves blocks light (extinction coefficient per
/// unit of leaf area index; 0.5 for a spherical leaf angle distribution, Monsi & Saeki 1953).
pub const EXTINCTION: f32 = 0.5;

/// The skeleton of one plant.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plant {
    pub strands: Vec<Strand>,
}

impl Plant {
    /// Removes leaves and flowers that get too little light (self-thinning of the crown). Going
    /// down layer by layer, each leaf or flower gets the skylight that comes through what was kept
    /// in the layers above. The light is followed in 15 directions over the sky and weakened by
    /// exp(−[`EXTINCTION`] × leaf area index along the way). Those that get less than `need` are
    /// removed. Lower layers are darker, so leaves deep in the crown go first, and leaves at the
    /// outer edge and the gaps between leaves remain. Areas are counted in cubes of side `cell`,
    /// about the size of one leaf. The grid has at most 257 cells per axis and a ray covers at most
    /// 63 cells; what lies beyond is not resolved.
    pub fn thin(&mut self, need: Share, cell: Meters) {
        let Some((lo, hi)) = self.bounds() else {
            return;
        };
        let size = cell.0.max(1e-3);
        let dims = [0, 1, 2].map(|a| cells_in(hi[a] - lo[a], size) + 1);
        let at = |p: [f32; 3]| [0, 1, 2].map(|a| cell_index(p[a] - lo[a], size, dims[a]));
        // Cell and area (m²) of each leaf and flower.
        let mut items: Vec<(usize, [usize; 3], f32)> = Vec::new();
        for (n, strand) in self.strands.iter().enumerate() {
            let area = match strand.part {
                Part::Stem => continue,
                Part::Leaf => strand
                    .points
                    .windows(2)
                    .zip(strand.widths.windows(2))
                    .map(|(p, w)| distance(p[0], p[1]) * 0.5 * (w[0] + w[1]))
                    .sum(),
                Part::Bloom => {
                    let r = 0.5 * strand.widths.first().copied().unwrap_or(0.0);
                    std::f32::consts::PI * r * r
                }
            };
            let mid = strand.points.get(strand.points.len() / 2).copied().unwrap_or(lo);
            items.push((n, at(mid), area));
        }
        // From the top layer down: the light on a layer depends only on the leaves and flowers kept
        // in the layers above.
        let (nx, ny, nz) = (dims[0], dims[1], dims[2]);
        let mut layers = vec![0.0f32; nx * ny * nz];
        let mut keep = vec![true; self.strands.len()];
        items.sort_by(|a, b| b.1[1].cmp(&a.1[1]));
        let unit = size * size;
        let mut k = 0;
        while k < items.len() {
            let y = items[k].1[1];
            let end = k + items[k..].iter().take_while(|i| i.1[1] == y).count();
            for &(n, [x, _, z], _) in &items[k..end] {
                // Skylight: follow cells in several directions of the sky, and weaken the light by
                // the area density of leaves and flowers (m²/m³) × the distance (counting only the
                // layers above).
                let mut light = 0.0;
                for &(dir, weight) in &SKY {
                    let mut depth = 0.0;
                    for step in 1..64 {
                        let t = step_f(step);
                        let Some(cell_at) = walk([x, y, z], dir, t, dims) else {
                            break;
                        };
                        if cell_at[1] > y {
                            depth += layers[(cell_at[1] * nx + cell_at[0]) * nz + cell_at[2]] / (unit * size) * size;
                        }
                    }
                    light += weight * (-EXTINCTION * depth).exp();
                }
                let index = -light.max(1e-6).ln() / EXTINCTION;
                if (-EXTINCTION * index).exp() < need.get() {
                    keep[n] = false;
                }
            }
            for &(n, [x, _, z], area) in &items[k..end] {
                if keep[n] {
                    layers[(y * nx + x) * nz + z] += area;
                }
            }
            k = end;
        }
        let mut n = 0;
        self.strands.retain(|_| {
            n += 1;
            keep[n - 1]
        });
    }

    /// The box that contains the points of the skeleton (minimum and maximum, m). `None` if it is
    /// empty.
    #[must_use]
    pub fn bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        let mut pts = self.strands.iter().flat_map(|s| s.points.iter());
        let first = *pts.next()?;
        Some(pts.fold((first, first), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])],
                [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])],
            )
        }))
    }
}

/// Present condition of a tuft (each value from 0 to 1).
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct Stage {
    /// Growth of this year's stems (0 is a bud, 1 is full height).
    pub shoot: f32,
    /// Emergence of the seed heads (0 is none, 1 is complete).
    pub heading: f32,
    /// Opening of the seed heads (0 is closed and young, 1 is open and white with seed hairs).
    pub open: f32,
    /// Green fraction of the leaves (1 is green, 0 is dead and straw-colored).
    pub green: f32,
    /// Fraction of last year's dead stems and seed heads still standing (as from winter to spring).
    pub old: f32,
}

/// Growth form of a tufted grass: many stems and narrow leaves rise from one base, as in silver
/// grass, reeds or irises.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuft {
    /// Range of the number of stems.
    pub culms: (u32, u32),
    /// Radius of the base from which the stems rise.
    pub clump: Meters,
    /// Range of stem height.
    pub height: (Meters, Meters),
    /// Outward lean of the stems (degrees from vertical; larger for the outer stems).
    pub lean: f32,
    /// Number of leaves per stem.
    pub leaves: u32,
    /// Length and width of a leaf.
    pub leaf: (Meters, Meters),
    /// How strongly leaves droop from base to tip (0 is straight; at 1 the tip points below the
    /// horizontal).
    pub droop: f32,
    /// Length of a seed head and its number of branches.
    pub bloom: (Meters, u32),
    /// Spread of the branches when the seed head is open (degrees from its axis).
    pub spread: f32,
}

/// Number of segments in the polyline of a stem or leaf (a seed head's branch has half as many).
const STEPS: usize = 12;

impl Tuft {
    /// Grows one tuft at the stage `stage` from the seed `seed`.
    #[must_use]
    pub fn grow(&self, stage: Stage, seed: u64) -> Plant {
        let mut rng = Rng::new(seed);
        let mut plant = Plant::default();
        let n = self.culms.0 + rng.next_int(self.culms.1.saturating_sub(self.culms.0) + 1);
        // This year's stems, and last year's dead stems that still stand.
        let share = f32_of(n) * stage.old.clamp(0.0, 1.0);
        let old = u32::try_from((0..n).take_while(|&k| f32_of(k) + 0.5 < share).count()).unwrap_or(0);
        for k in 0..n + old {
            let dead = k >= n;
            let grown = if dead { 1.0 } else { stage.shoot.clamp(0.0, 1.0) };
            if grown <= 0.0 {
                continue;
            }
            self.culm(&mut plant, &mut rng, stage, grown, dead);
        }
        plant
    }

    /// One stem with its leaves and seed head.
    fn culm(&self, plant: &mut Plant, rng: &mut Rng, stage: Stage, grown: f32, dead: bool) {
        let around = rng.next_f32() * std::f32::consts::TAU;
        let r = self.clump.0 * rng.next_f32().sqrt();
        let base = [r * around.cos(), 0.0, r * around.sin()];
        let out = r / self.clump.0.max(1e-3);
        // Outer stems lean outward more. Stems bend slightly more toward the top.
        let tilt = (self.lean * (0.3 + 0.7 * out) * (0.7 + 0.6 * rng.next_f32())).to_radians();
        let height = (self.height.0.0 + (self.height.1.0 - self.height.0.0) * rng.next_f32()) * grown;
        let dir = [around.cos(), around.sin()];
        let mut points = Vec::with_capacity(STEPS + 1);
        let mut widths = Vec::with_capacity(STEPS + 1);
        for i in 0..=STEPS {
            let t = step_f(i) / step_f(STEPS);
            let bend = tilt * (0.5 + t);
            let lateral = height * t * bend.sin();
            points.push([
                base[0] + dir[0] * lateral,
                height * t * bend.cos(),
                base[2] + dir[1] * lateral,
            ]);
            widths.push(0.008 * (1.0 - 0.6 * t));
        }
        let green = if dead { 0.0 } else { stage.green };
        // Leaves: rise from nodes on the lower half of the stem, alternate sides, spread outward
        // and droop.
        for j in 0..self.leaves {
            let at = (0.05 + 0.5 * f32_of(j) / f32_of(self.leaves.max(1))) * step_f(STEPS);
            let node = points[(0..=STEPS).take_while(|&i| step_f(i) <= at).last().unwrap_or(0)];
            let side = if j % 2 == 0 { 1.0 } else { -1.0 };
            let turn = around + side * (0.6 + 0.8 * rng.next_f32());
            let length = self.leaf.0.0 * grown * (0.7 + 0.5 * rng.next_f32());
            plant.strands.push(self.leaf(node, turn, length, green, rng));
        }
        if let Some(top) = points.last().copied() {
            plant.strands.push(Strand {
                part: Part::Stem,
                points,
                widths,
                tone: green,
                facing: [0.0; 3],
            });
            let heading = if dead { 1.0 } else { stage.heading };
            let open = if dead { 1.0 } else { stage.open };
            if heading > 0.0 {
                let tip = Tip {
                    top,
                    tilt,
                    around,
                    heading,
                    open,
                    dead,
                };
                self.bloom(plant, rng, tip);
            }
        }
    }

    /// One leaf from the node `node` in the direction `turn` (length `length`, green fraction
    /// `green`).
    fn leaf(&self, node: [f32; 3], turn: f32, length: f32, green: f32, rng: &mut Rng) -> Strand {
        let droop = self.droop * (0.7 + 0.6 * rng.next_f32());
        let mut points = Vec::with_capacity(STEPS + 1);
        let mut widths = Vec::with_capacity(STEPS + 1);
        let (mut p, mut angle) = (node, 1.2_f32);
        let step = length / step_f(STEPS);
        for i in 0..=STEPS {
            let t = step_f(i) / step_f(STEPS);
            points.push(p);
            // Narrow at the base, full width in the middle, pointed at the tip.
            widths.push(self.leaf.1.0 * (4.0 * t * (1.0 - t)).sqrt().max(0.15) * (1.0 - 0.7 * t * t));
            // Starts upward and droops more toward the tip (an arc).
            angle -= droop * 2.2 / step_f(STEPS);
            let horizontal = step * angle.cos();
            p = [
                p[0] + horizontal * turn.cos(),
                p[1] + step * angle.sin(),
                p[2] + horizontal * turn.sin(),
            ];
        }
        Strand {
            part: Part::Leaf,
            points,
            widths,
            tone: green,
            facing: [0.0; 3],
        }
    }

    /// The seed head `tip` at the top of a stem.
    fn bloom(&self, plant: &mut Plant, rng: &mut Rng, tip: Tip) {
        let Tip {
            top,
            tilt,
            around,
            heading,
            open,
            dead,
        } = tip;
        let (length, branches) = self.bloom;
        let length = length.0 * heading;
        // Axis of the seed head: follows the lean of the stem and nods slightly.
        let nod = tilt + 0.25 * open;
        for b in 0..branches {
            let from = f32_of(b) / f32_of(branches.max(1));
            let root = [
                top[0] + around.cos() * length * 0.3 * from * nod.sin(),
                top[1] + length * 0.3 * from,
                top[2] + around.sin() * length * 0.3 * from * nod.sin(),
            ];
            // Branches leave the axis near its base, stand farther from it as the head opens, and
            // droop at the tips under their weight. The head streams to the side the stem leans to,
            // so the branches point roughly that way.
            let spread = (self.spread * (0.25 + 0.75 * open) * (0.4 + 0.6 * rng.next_f32())).to_radians();
            let turn = around + rng.signed() * 0.9;
            let reach = length * (1.0 - 0.4 * from) * (0.8 + 0.3 * rng.next_f32());
            let mut points = Vec::with_capacity(STEPS / 2 + 1);
            let mut widths = Vec::with_capacity(STEPS / 2 + 1);
            for i in 0..=STEPS / 2 {
                let t = step_f(i) / step_f(STEPS / 2);
                let a = nod + spread * t.sqrt();
                let side = reach * t * a.sin();
                points.push([
                    root[0] + side * turn.cos(),
                    root[1] + reach * t * a.cos() - 0.35 * reach * open * t * t,
                    root[2] + side * turn.sin(),
                ]);
                // An open seed head is fuller, with its seed hairs.
                widths.push(0.003 + 0.02 * open * (1.0 - 0.3 * t));
            }
            plant.strands.push(Strand {
                part: Part::Bloom,
                points,
                widths,
                tone: if dead { 1.0 } else { open },
                facing: [0.0; 3],
            });
        }
    }
}

/// Present condition of a tree's leaves and flowers (each value from 0 to 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leafing {
    /// Amount of leaves (0 is bare branches, 1 is full foliage).
    pub leaves: f32,
    /// Amount of flowers (0 is none, 1 is full bloom).
    pub blooms: f32,
    /// Coloring of the leaves (0 is green, 1 is fully colored). Written to the [`Strand::tone`] of
    /// each leaf.
    pub turn: f32,
    /// Fraction of the flowers that have dropped their petals; the small calyx and stamens remain
    /// (as on a cherry tree coming into leaf).
    pub shed: f32,
    /// Opening of the leaves (0 is just after budburst, 1 is full size). New leaves start at about
    /// 0.3 of full size.
    pub unfold: f32,
}

/// Growth form of a branching tree: a trunk, several orders of branches, and leaves or flowers on
/// the outer twigs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Branching {
    /// Range of trunk length (from the base to the first fork).
    pub trunk: (Meters, Meters),
    /// Radius of the trunk at the base.
    pub girth: Meters,
    /// Highest order of the branches (the trunk is order 0).
    pub orders: u32,
    /// Range of the number of child branches per branch.
    pub children: (u32, u32),
    /// Angle at which a child branch opens from its parent (degrees).
    pub angle: f32,
    /// Length of a child branch ÷ length of its parent.
    pub ratio: f32,
    /// How strongly branches droop under their weight (0 is straight; more toward the tip).
    pub droop: f32,
    /// How strongly branch tips turn upward, toward the light.
    pub rise: f32,
    /// Zigzag of the branches (degrees by which the direction may change at each segment; marked in
    /// Japanese apricot).
    pub zigzag: f32,
    /// Distance between the nodes that carry leaves and flowers (the internode length of a young
    /// twig), and the range of the number of leaves per node (a bunch at the end of a short shoot,
    /// an opposite pair, and so on).
    pub node: (Meters, (u32, u32)),
    /// Length and width of a leaf.
    pub leaf: (Meters, Meters),
    /// Diameter of a flower, and the number of flowers in a cluster (1 sets them singly along the
    /// branch).
    pub blossom: (Meters, u32),
    /// Number of lobes of a leaf (1 is a narrow, unlobed leaf; 5 or so is a palmate leaf).
    pub lobes: u32,
    /// How horizontally branches spread (0 to 1; reduces the vertical direction of child branches).
    /// High for the tiered branches of a maple, low for the upright branches of an apricot.
    pub level: f32,
    /// Light that leaves and flowers need, as a fraction of that under an open sky. The more
    /// shade-tolerant the tree, the smaller the value, and the deeper in the crown leaves remain.
    pub light_need: Share,
}

impl Branching {
    /// Grows one tree in the condition `leafing` from the seed `seed`.
    #[must_use]
    pub fn grow(&self, leafing: Leafing, seed: u64) -> Plant {
        let mut rng = Rng::new(seed);
        let mut plant = Plant::default();
        let length = self.trunk.0.0 + (self.trunk.1.0 - self.trunk.0.0) * rng.next_f32();
        // The trunk leans slightly.
        let lean = 0.08 * rng.signed();
        let dir = norm3([lean.sin(), lean.cos(), 0.05 * rng.signed()]);
        self.limb(
            &mut plant,
            &mut rng,
            Limb {
                from: [0.0; 3],
                dir,
                length,
                radius: self.girth.0,
                order: 0,
            },
            leafing,
        );
        plant.thin(self.light_need, self.leaf.0);
        plant
    }

    /// Grows one overhanging bough of length `length` in the condition `leafing` from the seed
    /// `seed`: only a bough and its twigs, without the rest of the tree. It extends sideways from
    /// its base (the origin) toward +x, droops under its weight, divides into thin branches, and
    /// bears leaves and flowers near the tips.
    #[must_use]
    pub fn bough(&self, length: Meters, leafing: Leafing, seed: u64) -> Plant {
        let mut rng = Rng::new(seed);
        let mut plant = Plant::default();
        let dir = norm3([1.0, -0.1, 0.1 * rng.signed()]);
        let radius = self.girth.0 * 0.15;
        let steps = 8;
        let mut points = Vec::with_capacity(steps + 1);
        let mut widths = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let t = step_f(i) / step_f(steps);
            // An arc that droops more toward the tip.
            points.push([
                dir[0] * length.0 * t,
                dir[1] * length.0 * t - 0.02 * length.0 * t * t,
                dir[2] * length.0 * t,
            ]);
            widths.push(2.0 * radius * (1.0 - 0.75 * t));
        }
        plant.strands.push(Strand {
            part: Part::Stem,
            points: points.clone(),
            widths,
            tone: 0.0,
            facing: [0.0; 3],
        });
        // Side branches: from the base of the bough to its tip, spread to both sides and downward a
        // little.
        let n = 10 + rng.next_int(5);
        for c in 0..n {
            let at = (f32_of(c) + 0.3 + 0.4 * rng.next_f32()) / f32_of(n);
            let k = (0..=steps)
                .take_while(|&i| step_f(i) / step_f(steps) <= at)
                .last()
                .unwrap_or(0);
            let side = norm3([
                0.7 + 0.35 * rng.signed(),
                -0.15 - 0.15 * rng.next_f32(),
                0.9 * rng.signed(),
            ]);
            let limb = Limb {
                from: points[k],
                dir: side,
                length: length.0 * self.ratio * (0.35 + 0.3 * rng.next_f32()),
                radius: radius * 0.4,
                order: 2,
            };
            self.limb(&mut plant, &mut rng, limb, leafing);
        }
        plant.thin(self.light_need, self.leaf.0);
        plant
    }

    /// One branch `limb`, with its child branches, leaves and flowers.
    fn limb(&self, plant: &mut Plant, rng: &mut Rng, limb: Limb, leafing: Leafing) {
        let steps = 6;
        let mut points = Vec::with_capacity(steps + 1);
        let mut widths = Vec::with_capacity(steps + 1);
        let (mut p, mut d) = (limb.from, limb.dir);
        let step = limb.length / step_f(steps);
        let tip_r = limb.radius * (0.8 * self.ratio).max(0.25);
        for i in 0..=steps {
            let t = step_f(i) / step_f(steps);
            points.push(p);
            widths.push(2.0 * (limb.radius + (tip_r - limb.radius) * t));
            // The direction bends down with weight (more for thick parent branches) and up toward
            // the light, and kinks at each segment.
            let zig = self.zigzag.to_radians() * rng.signed() * if limb.order > 0 { 1.0 } else { 0.3 };
            d = norm3([
                d[0] + zig * d[1],
                d[1] - self.droop * 0.15 * t / f32_of(limb.order.max(1)) + self.rise * 0.1 * (1.0 - d[1]),
                d[2] + zig * 0.5,
            ]);
            p = [p[0] + d[0] * step, p[1] + d[1] * step, p[2] + d[2] * step];
        }
        let tip = *points.last().unwrap_or(&limb.from);
        plant.strands.push(Strand {
            part: Part::Stem,
            points: points.clone(),
            widths,
            tone: 0.0,
            facing: [0.0; 3],
        });
        // Leaves and flowers grow on the thinnest branches and on the two orders before them, so
        // the outer edge of the crown is dense.
        if limb.order + 2 >= self.orders {
            self.clusters(plant, rng, &points, leafing);
        }
        if limb.order >= self.orders {
            return;
        }
        let n = self.children.0 + rng.next_int(self.children.1.saturating_sub(self.children.0) + 1);
        for c in 0..n {
            // Child branches leave the outer half of the parent.
            let at = 0.45 + 0.55 * (f32_of(c) + rng.next_f32()) / f32_of(n.max(1));
            let k = (0..=steps)
                .take_while(|&i| step_f(i) / step_f(steps) <= at)
                .last()
                .unwrap_or(0);
            let from = points.get(k).copied().unwrap_or(tip);
            let around = rng.next_f32() * std::f32::consts::TAU;
            let open = self.angle.to_radians() * (0.7 + 0.6 * rng.next_f32());
            // Reduce the vertical direction of the child by how horizontally the tree spreads.
            // Branches seldom point down, because buds on the lower side are shaded by the parent
            // and do not grow.
            let spread = open_from(limb.dir, open, around);
            let up = if spread[1] < 0.0 {
                spread[1] * (1.0 - self.level) * 0.4
            } else {
                spread[1] * (1.0 - 0.5 * self.level)
            };
            let child = Limb {
                from,
                dir: norm3([spread[0], up, spread[2]]),
                length: limb.length * self.ratio * (0.75 + 0.5 * rng.next_f32()),
                radius: tip_r * (0.6 + 0.3 * rng.next_f32()),
                order: limb.order + 1,
            };
            self.limb(plant, rng, child, leafing);
        }
    }

    /// Leaves and flowers at the nodes of a thin branch `points`. Nodes follow one another at the
    /// internode distance beyond the first quarter of the branch, and each is turned by the golden
    /// angle from the last (alternate leaves). A node bears one bunch of leaves or one cluster of
    /// flowers, or nothing, at random according to the amounts of leaves and flowers.
    fn clusters(&self, plant: &mut Plant, rng: &mut Rng, points: &[[f32; 3]], leafing: Leafing) {
        let (internode, (few, many)) = self.node;
        let gap = internode.0.max(1e-3);
        let total: f32 = points.windows(2).map(|p| distance(p[0], p[1])).sum();
        let mut around = rng.next_f32() * std::f32::consts::TAU;
        let mut reach = 0.25 * total + gap * rng.next_f32();
        while reach < total {
            let Some(p) = along(points, reach) else {
                break;
            };
            reach += gap * (0.8 + 0.4 * rng.next_f32());
            around += GOLDEN_ANGLE;
            // They sit at the end of a short shoot of 6 to 12 mm.
            let spur = 0.006 + 0.006 * rng.next_f32();
            let at = [
                p[0] + spur * around.cos(),
                p[1] + 0.5 * spur,
                p[2] + spur * around.sin(),
            ];
            // Flowers and leaves appear in proportion to their amounts, so they are sparse when the
            // amounts are small.
            let bloom = rng.next_f32() < leafing.blooms / (leafing.blooms + leafing.leaves).max(1e-3);
            let amount = if bloom { leafing.blooms } else { leafing.leaves };
            if rng.next_f32() >= amount {
                continue;
            }
            if bloom {
                self.flowers(plant, rng, at, leafing.shed);
            } else {
                let count = few + rng.next_int(many.saturating_sub(few) + 1);
                self.leaves(plant, rng, at, around, count, leafing);
            }
        }
    }

    /// `count` leaves at the node `at`, spread evenly around the node starting from the direction
    /// `around`, nearly horizontal with the tips drooping a little. A narrow leaf has a stalk and a
    /// blade that is round at the base and pointed at the tip. The lobes of a palmate leaf fan out
    /// in the plane of the leaf from the end of a long stalk. Leaf surfaces are nearly horizontal,
    /// each tilted slightly.
    fn leaves(&self, plant: &mut Plant, rng: &mut Rng, at: [f32; 3], around: f32, count: u32, leafing: Leafing) {
        let grown = 0.3 + 0.7 * leafing.unfold.clamp(0.0, 1.0);
        let (length, width) = (self.leaf.0.0 * grown, self.leaf.1.0 * grown);
        let turn = leafing.turn;
        for j in 0..count {
            let angle = around + f32_of(j) * std::f32::consts::TAU / f32_of(count.max(1)) + 0.35 * rng.signed();
            let dir = norm3([angle.cos(), -0.05 - 0.35 * rng.next_f32(), angle.sin()]);
            let l = length * (0.7 + 0.5 * rng.next_f32());
            // Surface of the leaf: the horizontal direction perpendicular to the leaf's direction,
            // tilted slightly for each leaf.
            let flat = norm3(cross(dir, [0.0, 1.0, 0.0]));
            let face = norm3(cross(flat, dir));
            let roll = 0.5 * rng.signed();
            let side = norm3(add(scale(flat, roll.cos()), scale(face, roll.sin())));
            let mut facing = norm3(cross(side, dir));
            if facing[1] < 0.0 {
                facing = scale(facing, -1.0);
            }
            if self.lobes <= 1 {
                let curl = 0.12 * l * rng.signed();
                let stalk = 0.12 * l;
                let mut points = vec![at];
                let mut widths = vec![0.05 * width];
                for i in 0..=BLADE {
                    let t = step_f(i) / step_f(BLADE);
                    let reach = stalk + (l - stalk) * t;
                    // Droops toward the tip and curls slightly sideways.
                    points.push(add(
                        add(at, scale(dir, reach)),
                        add(scale(side, curl * t * t), [0.0, -0.1 * l * t * t, 0.0]),
                    ));
                    widths.push(if i == BLADE {
                        0.0
                    } else {
                        (width * blade(t)).max(0.05 * width)
                    });
                }
                plant.strands.push(Strand {
                    part: Part::Leaf,
                    points,
                    widths,
                    tone: turn,
                    facing,
                });
            } else {
                // A palmate leaf, as of a maple: thin pointed lobes fan out in the plane of the
                // leaf from the end of the stalk (the middle lobe is the longest, and lobes nearer
                // the base are shorter).
                let center = add(at, add(scale(dir, l * 0.4), [0.0, -0.03 * l, 0.0]));
                let spread = 1.65;
                for k in 0..self.lobes {
                    let fan = (f32_of(k) / f32_of(self.lobes - 1) - 0.5) * 2.0 * spread;
                    let (sn, cs) = fan.sin_cos();
                    let lobe = norm3(add(scale(dir, cs), scale(side, sn)));
                    let reach = l * 0.6 * (1.0 - 0.5 * (fan.abs() / spread).powf(1.5));
                    let mut points = Vec::with_capacity(LOBE + 1);
                    let mut widths = Vec::with_capacity(LOBE + 1);
                    for i in 0..=LOBE {
                        let t = step_f(i) / step_f(LOBE);
                        points.push(add(
                            add(center, scale(lobe, reach * t)),
                            [0.0, -0.08 * reach * t * t, 0.0],
                        ));
                        // Wide enough at the base to overlap the next lobe, widest a little before
                        // the middle, and long and pointed at the tip.
                        widths.push(width * 0.42 * (0.55 + 0.45 * blade(0.3 + 0.7 * t)) * (1.0 - t).powf(0.6));
                    }
                    plant.strands.push(Strand {
                        part: Part::Leaf,
                        points,
                        widths,
                        tone: turn,
                        facing,
                    });
                }
                // The leaf stalk.
                plant.strands.push(Strand {
                    part: Part::Stem,
                    points: vec![at, center],
                    widths: vec![0.03 * width, 0.03 * width],
                    tone: 0.0,
                    facing: [0.0; 3],
                });
            }
        }
    }

    /// The flowers of a cluster based at `at`: an open flower at the end of a stalk (a short stem).
    /// The fraction `shed` of them have lost their petals and keep only the calyx. Flowers face out
    /// of the cluster and slightly downward.
    fn flowers(&self, plant: &mut Plant, rng: &mut Rng, at: [f32; 3], shed: f32) {
        let (size, per) = (self.blossom.0.0, self.blossom.1);
        for _ in 0..per.max(1) {
            let dir = norm3([rng.signed(), 0.3 * rng.signed() - 0.2, rng.signed()]);
            let stalk = size * (0.6 + 1.2 * rng.next_f32()) * if per > 1 { 1.0 } else { 0.2 };
            let head = add(at, scale(dir, stalk));
            if stalk > size * 0.3 {
                plant.strands.push(Strand {
                    part: Part::Stem,
                    points: vec![at, head],
                    widths: vec![0.03 * size, 0.025 * size],
                    tone: 0.0,
                    facing: [0.0; 3],
                });
            }
            // A flower without petals keeps its calyx (about 0.3 of the flower's diameter) and
            // stamens (tone 0).
            let spent = rng.next_f32() < shed;
            let d = size * (0.85 + 0.3 * rng.next_f32()) * if spent { 0.3 } else { 1.0 };
            let facing = norm3(add(dir, [0.3 * rng.signed(), -0.2, 0.3 * rng.signed()]));
            plant.strands.push(Strand {
                part: Part::Bloom,
                points: vec![head, add(head, scale(facing, 0.1 * d))],
                widths: vec![d, d],
                tone: if spent { 0.0 } else { 1.0 },
                facing,
            });
        }
    }
}

/// Number of segments in the blade of a narrow leaf and in one lobe of a palmate leaf.
const BLADE: usize = 8;
const LOBE: usize = 5;

/// Relative width of a blade from base (`t` = 0) to tip (1), with a maximum of 1: round at the
/// base, widest at about 0.4, pointed at the tip.
fn blade(t: f32) -> f32 {
    (std::f32::consts::PI * t.clamp(0.0, 1.0).powf(0.8))
        .sin()
        .max(0.0)
        .powf(0.8)
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// Starting point, direction, length, base radius and order of a branch.
#[derive(Clone, Copy)]
struct Limb {
    from: [f32; 3],
    dir: [f32; 3],
    length: f32,
    radius: f32,
    order: u32,
}

/// The direction at the angle `open` from `dir`, turned by `around` about it.
fn open_from(dir: [f32; 3], open: f32, around: f32) -> [f32; 3] {
    // Two directions perpendicular to dir.
    let helper = if dir[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = norm3(cross(dir, helper));
    let v = cross(dir, u);
    let (s, c) = open.sin_cos();
    let (sa, ca) = around.sin_cos();
    norm3([
        dir[0] * c + (u[0] * ca + v[0] * sa) * s,
        dir[1] * c + (u[1] * ca + v[1] * sa) * s,
        dir[2] * c + (u[2] * ca + v[2] * sa) * s,
    ])
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// Base of a seed head (the top of the stem), with the direction of the stem and the stage of
/// growth.
#[derive(Clone, Copy)]
struct Tip {
    top: [f32; 3],
    tilt: f32,
    around: f32,
    heading: f32,
    open: f32,
    dead: bool,
}

fn step_f(i: usize) -> f32 {
    f32::from(u16::try_from(i).unwrap_or(u16::MAX))
}

/// Directions (unit vectors) in which skylight is sampled, and their weights (brightness of an
/// overcast sky, (1 + 2 sin elevation) / 3, × the cosine for a horizontal leaf; the sum is 1): the
/// zenith, 6 azimuths at an elevation of 60° and 8 azimuths at 30°.
const SKY: [([f32; 3], f32); 15] = {
    const H60: f32 = 0.866_025_4;
    const C60: f32 = 0.5;
    const H30: f32 = 0.5;
    const C30: f32 = 0.866_025_4;
    const W0: f32 = 0.16;
    const W60: f32 = 0.5 / 6.0;
    const W30: f32 = 0.34 / 8.0;
    const S45: f32 = std::f32::consts::FRAC_1_SQRT_2;
    [
        ([0.0, 1.0, 0.0], W0),
        ([C60, H60, 0.0], W60),
        ([0.5 * C60, H60, H60 * C60], W60),
        ([-0.5 * C60, H60, H60 * C60], W60),
        ([-C60, H60, 0.0], W60),
        ([-0.5 * C60, H60, -H60 * C60], W60),
        ([0.5 * C60, H60, -H60 * C60], W60),
        ([C30, H30, 0.0], W30),
        ([S45 * C30, H30, S45 * C30], W30),
        ([0.0, H30, C30], W30),
        ([-S45 * C30, H30, S45 * C30], W30),
        ([-C30, H30, 0.0], W30),
        ([-S45 * C30, H30, -S45 * C30], W30),
        ([0.0, H30, -C30], W30),
        ([S45 * C30, H30, -S45 * C30], W30),
    ]
};

/// The cell reached by going `t` cells in the direction `dir` from the center of the cell `from`
/// (`None` outside the grid `dims`).
fn walk(from: [usize; 3], dir: [f32; 3], t: f32, dims: [usize; 3]) -> Option<[usize; 3]> {
    let mut out = [0; 3];
    for a in 0..3 {
        let v = step_f(from[a]) + 0.5 + dir[a] * t;
        if v < 0.0 || v >= step_f(dims[a]) {
            return None;
        }
        out[a] = cell_index(v, 1.0, dims[a]);
    }
    Some(out)
}

/// Angle between successive nodes (the golden angle, 137.5°, of alternate leaves).
const GOLDEN_ANGLE: f32 = 2.399_963;

/// The point at the distance `reach` along the polyline `points` (the last point if it is shorter).
fn along(points: &[[f32; 3]], reach: f32) -> Option<[f32; 3]> {
    let mut left = reach;
    for p in points.windows(2) {
        let len = distance(p[0], p[1]);
        if left <= len {
            let t = if len > 0.0 { left / len } else { 0.0 };
            return Some([
                p[0][0] + (p[1][0] - p[0][0]) * t,
                p[0][1] + (p[1][1] - p[0][1]) * t,
                p[0][2] + (p[1][2] - p[0][2]) * t,
            ]);
        }
        left -= len;
    }
    points.last().copied()
}

/// How many cells of side `size` fit in the length `span` (at most 256).
fn cells_in(span: f32, size: f32) -> usize {
    (0..256).take_while(|&i| step_f(i + 1) * size <= span).count()
}

/// Index of the cell at the distance `v` from the start (clamped to 0 to `n` − 1).
fn cell_index(v: f32, size: f32, n: usize) -> usize {
    (0..n.saturating_sub(1))
        .take_while(|&i| step_f(i + 1) * size <= v)
        .count()
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn f32_of(n: u32) -> f32 {
    f32::from(u16::try_from(n).unwrap_or(u16::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRASS: Tuft = Tuft {
        culms: (8, 14),
        clump: Meters(0.2),
        height: (Meters(1.2), Meters(1.8)),
        lean: 18.0,
        leaves: 5,
        leaf: (Meters(0.6), Meters(0.015)),
        droop: 0.8,
        bloom: (Meters(0.25), 10),
        spread: 35.0,
    };

    const FULL: Stage = Stage {
        shoot: 1.0,
        heading: 1.0,
        open: 1.0,
        green: 1.0,
        old: 0.0,
    };

    #[test]
    fn the_same_seed_grows_the_same_plant() {
        assert_eq!(GRASS.grow(FULL, 7), GRASS.grow(FULL, 7));
        assert_ne!(GRASS.grow(FULL, 7), GRASS.grow(FULL, 8));
    }

    #[test]
    fn a_grown_tuft_stands_within_its_height() {
        let (lo, hi) = GRASS.grow(FULL, 3).bounds().expect("a tuft");
        assert!(lo[1] >= -0.5 && hi[1] > 1.0 && hi[1] < 1.8 + 0.3, "{lo:?} {hi:?}");
    }

    // Seed heads exist only once they emerge: a tuft has none before heading and some after. A tuft
    // at the bud stage is empty.
    #[test]
    fn blooms_come_with_heading() {
        let blooms = |stage| {
            GRASS
                .grow(stage, 1)
                .strands
                .iter()
                .filter(|s| s.part == Part::Bloom)
                .count()
        };
        assert_eq!(blooms(Stage { heading: 0.0, ..FULL }), 0);
        assert!(blooms(FULL) > 0);
        assert_eq!(GRASS.grow(Stage { shoot: 0.0, ..FULL }, 1).strands, vec![]);
    }

    // Open seed heads spread wider than closed ones.
    #[test]
    fn open_blooms_spread_wider() {
        let width = |open| {
            let p = GRASS.grow(Stage { open, ..FULL }, 5);
            let xs: Vec<f32> = p
                .strands
                .iter()
                .filter(|s| s.part == Part::Bloom)
                .flat_map(|s| s.points.iter().map(|q| q[0]))
                .collect();
            xs.iter().copied().fold(f32::MIN, f32::max) - xs.iter().copied().fold(f32::MAX, f32::min)
        };
        assert!(width(1.0) > width(0.0), "{} {}", width(1.0), width(0.0));
    }

    const TREE: Branching = Branching {
        trunk: (Meters(2.0), Meters(2.5)),
        girth: Meters(0.2),
        orders: 3,
        children: (2, 4),
        angle: 40.0,
        ratio: 0.65,
        droop: 0.3,
        rise: 0.2,
        zigzag: 8.0,
        node: (Meters(0.03), (3, 5)),
        leaf: (Meters(0.1), Meters(0.045)),
        blossom: (Meters(0.03), 4),
        lobes: 1,
        level: 0.4,
        light_need: Share::exactly(0.2),
    };

    // A flower that has dropped its petals is a small calyx, and newly opened leaves are small.
    #[test]
    fn petals_fall_and_young_leaves_are_small() {
        let spring = Leafing {
            leaves: 1.0,
            blooms: 1.0,
            turn: 0.0,
            shed: 1.0,
            unfold: 0.0,
        };
        let plant = TREE.grow(spring, 3);
        let blooms: Vec<_> = plant.strands.iter().filter(|s| s.part == Part::Bloom).collect();
        assert!(
            !blooms.is_empty()
                && blooms
                    .iter()
                    .all(|s| s.tone < 0.5 && s.widths[0] < 0.5 * TREE.blossom.0.0)
        );
        let longest = plant
            .strands
            .iter()
            .filter(|s| s.part == Part::Leaf)
            .map(|s| distance(s.points[0], *s.points.last().expect("a point")))
            .fold(0.0, f32::max);
        assert!(longest > 0.0 && longest < 0.6 * TREE.leaf.0.0, "{longest}");
    }

    // Leaves in deep shade are removed: the more light a tree needs, the fewer leaves it has, and
    // with no need none are removed.
    #[test]
    fn shade_thins_the_crown() {
        let full = Leafing {
            leaves: 1.0,
            blooms: 0.0,
            turn: 0.0,
            shed: 0.0,
            unfold: 1.0,
        };
        let leaves = |need: f32| {
            Branching {
                light_need: Share::exactly(need),
                ..TREE
            }
            .grow(full, 5)
            .strands
            .iter()
            .filter(|s| s.part == Part::Leaf)
            .count()
        };
        let (none, tolerant, sunny) = (leaves(0.0), leaves(0.3), leaves(0.6));
        assert!(
            none >= tolerant && tolerant >= sunny && none > sunny && sunny > 0,
            "{none} {tolerant} {sunny}"
        );
    }

    // An overhanging bough extends from its base toward +x and bears leaves.
    #[test]
    fn a_bough_reaches_inward() {
        let leafy = Leafing {
            leaves: 1.0,
            blooms: 0.0,
            turn: 0.0,
            shed: 0.0,
            unfold: 1.0,
        };
        let (lo, hi) = TREE.bough(Meters(1.5), leafy, 4).bounds().expect("a bough");
        assert!(hi[0] > 1.0 && lo[0] > -0.5, "{lo:?} {hi:?}");
        assert!(
            TREE.bough(Meters(1.5), leafy, 4)
                .strands
                .iter()
                .any(|s| s.part == Part::Leaf)
        );
    }

    // A bare tree has only branches; it has flowers when in bloom and leaves when in leaf.
    #[test]
    fn a_tree_wears_its_season() {
        let count = |leafing, part| TREE.grow(leafing, 2).strands.iter().filter(|s| s.part == part).count();
        let bare = Leafing {
            leaves: 0.0,
            blooms: 0.0,
            turn: 0.0,
            shed: 0.0,
            unfold: 1.0,
        };
        assert_eq!(count(bare, Part::Leaf) + count(bare, Part::Bloom), 0);
        assert!(count(bare, Part::Stem) > 10);
        assert!(count(Leafing { blooms: 1.0, ..bare }, Part::Bloom) > 10);
        assert!(count(Leafing { leaves: 1.0, ..bare }, Part::Leaf) > 10);
        assert_eq!(TREE.grow(bare, 9), TREE.grow(bare, 9));
    }
}
