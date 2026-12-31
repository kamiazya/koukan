# A proof about the surface of water

A Lean project of its own. It says what one step of the water is, proves that the surface, left alone, can never rise above a
height that its first two states set, and calculates a few steps with exact fractions, so that the tests of the Rust
code have answers to compare with that do not come from the Rust code. **You do not need it to use, build or test koukan.**

| | Here | In Rust | Compared by (`crates/koukan-nature/tests/water_model.rs`) |
|---|---|---|---|
| One step | `IsStep`, `next` in [Water.lean](KoukanFormal/Water.lean) | `water::grid::elias_step` | `the_steps_of_the_model_hold` |
| What a drop leaves alone | `IsDrop` | `GridWater::poke` | `a_drop_leaves_the_rim_dry` |
| Energy, and what a step takes from it | `energy`, `energy_step` | nothing: only the test calculates it | `no_step_adds_energy` |

## Proved

About the definitions above, in every linearly ordered field, so for the real numbers. Each cell has a factor of its own, for
example less under a leaf and 0 at a wall.

- What a step takes from the energy, exactly (`energy_step`). It is never less than 0 if no factor is above 1.
- The energy is at least `(1 - most) / 2` times the squares of the heights, where `most` is the largest factor (`energy_lower`).
- So no height ever has a square above `2 / (1 - most)` times the energy at the start (`bounded`). The bound is far above the
  heights that occur: in the random pools of the test they reached 4% of the height that it allows.
- No drop puts water on the border, wherever it falls, if nothing is kept there (`IsDrop.dry`).

They ask that

- there is **no water on the border** of the grid, and none where the factor is 0 (`Dry`). A step does not write the border, so
  water there would stay for ever. `GridWater` keeps nothing on the border, and so a still surface and every drop fulfil this;
- nothing else changes the water, and the factors stay the same. After a drop, or after leaves have moved, the bound starts
  again from the heights at that time. Where a wall comes down on water, it does so two steps later, when that water is gone;
- every other factor is above 0, and none is above `most`. With `most` = 1, the bound is empty.

The proofs use the axioms of Lean's own logic (`propext`, `Classical.choice`, `Quot.sound`) and nothing else
([Axioms.lean](Axioms.lean) looks at every declaration). There is no dependency. `check.sh` also has `leanchecker` look at
every proof again, since a proof can be built without the check of the kernel, and shows no axiom for it.

## Tested, not proved

That the Rust does what the definitions say. The tests compare 4 steps of each of four small pools, in which `f32` rounds
nothing, follow the energy of 300 random pools for 300 steps each, and let 204 drops fall on each of three kinds of grid.

## Not covered

The rounding of `f32`, the finer scheme with eight neighbours and the viscous damping (`GridWater::physical_with`), whether
the surface comes to rest, and whether the waves look like those of water. Other tests compare the shaders with the Rust.

## Working on it

With [elan](https://github.com/leanprover/elan), `bash formal/check.sh` checks everything here in seconds. The workflow
`.github/workflows/formal.yml` runs it when something here or the file for the Rust tests changes. It is not a required check.

After a change of the model, write the file for the Rust tests again:

```sh
bash formal/generate.sh > crates/koukan-nature/tests/water-model.txt
```
