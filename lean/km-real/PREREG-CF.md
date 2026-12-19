# Pre-registration: a rounding-model bound for the F arm of C/F (koukan #43, part 1)

Committed on its own before any proof is written, so that git shows the predictions came first.

## Subject

The F arm of the range-switched reflectance, as implemented in
`crates/generated/tests/common/km_large_q.rs` (`refl_f`):

```
r = 1 / q        v = 2 / q        w = 1 + v
s = √w           d = 1 + r        e = d + s        y = r / e
```

Seven rounded operations; the literals `1` and `2` are exact. For `q > 0` the exact value
`(1/q) / ((1 + 1/q) + √(1 + 2/q))` equals `reflC q`.

## Model

The same per-operation model as `KmRoundoff.lean`: each computed result is the exact operation on
the computed operands times `1 + δᵢ`, `|δᵢ| ≤ u`, as a hypothesis over `ℝ`. Nothing here is about
the bits of `f32`; where the model holds for binary32 (normal results only, no overflow of
`2 / q`) is stated, not proven, as in `KmRoundoff.lean`.

## Claims to prove (level: rounding model)

- **P1.** For every `q > 0` and `0 ≤ u ≤ 1/100`: `|y − reflC q| ≤ ρ(u) · reflC q` for an explicit
  polynomial `ρ`.
- **P2.** The same with `u = 2^-24`, with `ρ(2^-24)` bounded by a stated decimal multiple of `u`.

## Predictions

- **Q1.** The linear coefficient of `ρ` is at most `9/2` for all `q > 0`. Reason (sketch, not a
  proof): `y` takes `δ1` (from `r`), `δ6` and `δ7` directly; `e = d + s` with `√(1 + 2/q) ≤ 1 + 1/q`
  weights `d` (relative error at most `u` from `δ5`, plus at most `u` from `δ1`) at least as much
  as `s` (`δ3/2 + δ4`, plus `δ2/2` through `v`), so the sum carries at most about `3/2 u`.
  Total `1 + 1 + 1 + 3/2 = 9/2`.
- **Q2.** On `q ≥ 2^24` the coefficient can be taken smaller than on all `q > 0` (`r` and `v` are
  tiny, so `δ1` and `δ2` barely reach `d` and `s`); a bound of `4` or less there.
- **Q3.** `ρ(2^-24) ≤ 4.6 u` from P2.

## Refutation conditions

- Q1 is refuted if the smallest coefficient the proof can establish for all `q > 0` exceeds `9/2`,
  or if a choice of `δᵢ` with `|δᵢ| ≤ u` is exhibited (numerically, exact rationals) with error
  above `9/2 u · reflC q` beyond second order.
- Q2 is refuted likewise for `4` on `q ≥ 2^24`.
- Either outcome is recorded, not edited away.

## Controls

- A numeric check with exact rationals: random and extreme `δᵢ ∈ {−u, 0, u}` choices over a grid
  of `q` (including `q = 2^-20`, `1`, `2^24`, `2^100`), confirming that the proven bound is not
  violated, and reporting how close the worst choice comes (tightness).
- A mutation: drop one `δᵢ` factor from the hypotheses; the proof of the stated constant must then
  either still hold (record why) or the numeric control must show a smaller worst case.

## Out of scope

The bit model, the C arm, the switch at `2^24` (ordering of the two arms), NaN of the unselected
arm, and how `q` itself is computed. These are parts 2 and 3 of koukan #43.
