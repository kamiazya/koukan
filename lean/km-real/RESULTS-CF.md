# Results: a rounding-model bound for the F arm of C/F, against `PREREG-CF.md`

`PREREG-CF.md` (commit `d5a2b94`) was committed before this work and is unchanged.

## Status of the proof

`KmRoundoffF.lean` states and proves the theorems below. **It has not been built locally**: mathlib
is not available in the environment this was written in, so whether it compiles is decided by the
`km-real` CI job (`bash check.sh km-real`). Until that job passes, every "proven" below means
"written as a proof, not yet checked by Lean". Its theorems are added to `Axioms.lean`, so
`check.sh` fails if any of them does not elaborate or depends on an axiom other than `propext`,
`Classical.choice` and `Quot.sound`.

**Update:** the `km-real` CI job passed on 457c9c7, so the proofs elaborate and their axioms are
within that set. "Proven" below therefore means checked by Lean.

Level: the per-operation rounding model of `KmRoundoff.lean` (each result is the exact operation on
the computed operands times `1 + δi`, `|δi| ≤ u`, a hypothesis over `ℝ`). Nothing is about the bits
of `f32`.

| claim | theorem | statement |
|---|---|---|
| P1 | `reflF_roundoff` | `q > 0`, `0 ≤ u ≤ 1/100`: `\|y - reflC q\| ≤ (9/2 u + 14 u²) · reflC q` |
| P2 | `reflF_roundoff32`, `rhoF32_le`, `reflF_roundoff32_dec` | `u = 2^-24`: `9/2 u + 14 u² ≤ 4.500001 u`, so `\|y - reflC q\| ≤ 4.500001 u · reflC q` |
| — | `reflF_roundoff32_rel` | the same as `y = reflC q · (1 + δ)`, `\|δ\| ≤ 9/2 u + 14 u²` |
| — | `reflC_eq_F` | `q > 0`: `reflC q = (1/q) / ((1 + 1/q) + √(1 + 2/q))` |

So `ρ(u) = 9/2 u + 14 u²`.

How the constant arises (`sum_boundsF`): the rounding `δ1` of `r` is carried by the numerator and
by `d = 1 + r`; dividing the denominator by `1 + δ1` leaves first-order errors `2 u` on the `1`
of `d`, `u` on `r` and `3 u` on `s`, and `√(1 + 2/q) ≤ 1 + 1/q` bounds their weighted sum by
`5/2 u`. With `δ6` and `δ7` that is `9/2`. A proof that does not use the shared `δ1` cannot reach
`9/2` for all `q`: the error of `d` then tends to `2 u` with weight `1` as `q → 0`, and the
coefficient to `5`.

## Numeric control (exact rationals)

Script: `fractions.Fraction` for every rational operation, `decimal` at 400 digits for the two
square roots (`√w` in the model and `√(q (q + 2))` in `reflC q`), so the square roots carry a
relative error near `10^-400`, far below `u`. For each `q`, all `3^7 = 2187` choices
`δi ∈ {-u, 0, u}`, `u = 2^-24`, run with `python3 -I`. The prereg's "random" choices were not
run; only the extreme ones were.

`L(q)` is the first-order coefficient derived by linearising the sequence (a heuristic, not a
theorem): with `r = 1/q`, `s = √(1 + 2 r)`, `k = 3/2 + r / (1 + 2 r)`,
`L = 3 + (1 + s k) / (1 + r + s)`. It tends to `3` as `q → 0` and to `17/4` as `q → ∞`.

| `q` | worst `\|y - reflC q\| / (u · reflC q)` | `L(q)` | worst `δ1..δ7` signs |
|---|---|---|---|
| `2^-20` | 3.002759575 | 3.002759 | `+-----+` |
| `2^-4` | 3.545277362 | 3.545277 | `+-----+` |
| `1` | 4.118802660 | 4.118802 | `+-----+` |
| `2^10` | 4.250000009 | 4.249999 | `+-----+` |
| `2^24` | 4.250000544 | 4.250000 | `+-----+` |
| `2^40` | 4.250000544 | 4.250000 | `+-----+` |
| `2^100` | 4.250000544 | 4.250000 | `+-----+` |

Maximum over the grid: `4.250000544 u`, below the proven `4.500001 u` at every grid point; the
proven constant is about `0.25 u` above the worst case found. The excess of the worst case over
`L(q) u` is about `9 u²`, i.e. second order.

A second check at the largest `u` the theorem allows, `u = 1/100`, over the same `3^7` choices and
`q ∈ {2^-20, 1/16, 1, 2^10, 2^40}`: worst relative error `/ ρ(1/100) = 0.936`, so the bound with
its `14 u²` term also holds there on the grid. The intermediate bound `sum_boundsF` was checked
there too, at extreme `δ1, δ5, s` and `S ∈ {0, (1 + p)/2, 1 + p, √(1 + 2 p)}`: no violation.
These are finite checks, not a proof.

## Predictions

- **Q1 (linear coefficient at most `9/2` for all `q > 0`): held.** Proven coefficient `9/2`; the
  numeric worst case is `4.2500005 u`. The prereg's sketch of the reason was wrong in its
  mechanism: it counted `δ1` fully in the numerator and again in `d`, and it put about `3/2 u`
  on the sum `d + s`. In fact `δ1` partly cancels between numerator and denominator, and the
  sum's coefficient is not bounded by `3/2` without that cancellation (see above).
- **Q2 (coefficient at most `4` on `q ≥ 2^24`): refuted.** At `q = 2^24`, `2^40` and `2^100` the
  choice `δ1 = δ7 = u`, `δ2 = … = δ6 = -u` gives an error of `4.2500005 u · reflC q`, above
  `4 u · reflC q` by `0.25 u`, which is first order, not second. The linearisation gives `17/4`
  as `q → ∞`: `δ1`, `δ6`, `δ7` contribute `1` each, `δ5` contributes `1/2` (weight of `d`), and
  `δ3/2 + δ4` contribute `3/4` (weight `1/2` of `s`); the prereg's reason (`δ1` and `δ2` barely
  reach `d` and `s`) is true but leaves `17/4`, not `4`. No sharper constant for `q ≥ 2^24` is
  proven in Lean; `17/4 + O(u)` there is a numeric observation only.
- **Q3 (`ρ(2^-24) ≤ 4.6 u`): held**, with `ρ(2^-24) ≤ 4.500001 u` (`rhoF32_le`).

## Mutation

Numeric: holding one `δi` at `0` and re-running the grid, the maximum over the grid becomes

| dropped | `δ1` | `δ2` | `δ3` | `δ4` | `δ5` | `δ6` | `δ7` |
|---|---|---|---|---|---|---|---|
| max `/ u` | 3.2500004 | 4.2500005 | 4.0000005 | 3.7500004 | 3.7500004 | 3.2500003 | 3.2500004 |

Every drop except `δ2` lowers the worst case. Dropping `δ2` lowers it only for small `q` (for
example `3.96` instead of `4.12` at `q = 1`); at large `q` its weight `r / (1 + 2 r)` vanishes, so
the grid maximum is unchanged.

Lean: `(1 + δ4)` was removed from the hypothesis `hs` of `reflF_roundoff`
(`hs : s = Real.sqrt w`) and the file restored afterwards (`cmp` against a copy: identical). The
effect was **not observed**, because nothing can be built locally. Expected, from reading the
proof: `reflF_roundoff` no longer elaborates, since it passes `hs` to `roundoffF_core`, which
requires `s = Real.sqrt w * (1 + δ4)`. The statement would stay true under the weaker model (the
numeric worst case drops to `3.75 u`), but the proof as written does not adapt to it.

## Deviations from the prereg

- The subject file `crates/generated/tests/common/km_large_q.rs` (`refl_f`) is not on this
  branch; the seven operations were taken from the prereg's own listing of them. An independent
  review compared that listing with `refl_f` on the `research/km-large-q` branch (e014d2a) and
  found the same seven operations in the same order.
- The proof was not built locally; CI built it (see the status above).
- The numeric control enumerates the extreme choices only; no random choices were drawn.
- The `q` grid adds `2^-4`, `2^10` and `2^40` to the prereg's examples.
- `ρ` has a second-order coefficient of `14`; the prereg did not fix one.
- Where the model holds for binary32 is stated, not proven, in the module doc (normal results
  only: `2 / q` overflows below about `q = 2^-127`, `y` is subnormal above about `q = 2^125`).
