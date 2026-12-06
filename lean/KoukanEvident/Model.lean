/-!
# The reference model: xoshiro128++ with SplitMix64 seeding

This is the meaning that the generated code must have. It follows the reference Rust
implementation statement by statement, on `BitVec`:

* `State`: four 32-bit words `s0 s1 s2 s3`;
* `output s`: the word that `next_u32` returns, `rotl(s0 + s3, 7) + s0`, computed from the
  state before the step;
* `step s`: the xoshiro128++ state update (`t = s1 << 9`, then the xor chain, then
  `s3 = rotl(s3, 11)`);
* `mix64`: the SplitMix64 finalizer on 64 bits, `golden` its increment;
* `seedState seed`: two SplitMix64 outputs `a = mix64(seed + golden)` and
  `b = mix64(seed + 2 golden)`, split into low and high words `[lo a, hi a, lo b, hi b]`,
  with the fallback `[1, 0, 0, 0]` if all four words are zero;
* `unitNumerator u`: `next_f32` returns `(u >> 8) / 2^24`; the model records the numerator
  `(u >> 8)` as a natural number below `2^24`. Binary32 values are not modelled. `signed`
  returns `2 (u >> 8) / 2^24 - 1` for the same numerator;
* the free functions: `unitOfNumerator key` (`unit_of key` is it divided by `2^16`),
  `mix32`, `xorshift32`, `xorshift64`.

`seedState_eq_raw` proves that the fallback is never taken: no seed gives the zero state.
-/

namespace KoukanEvident

structure State where
  s0 : BitVec 32
  s1 : BitVec 32
  s2 : BitVec 32
  s3 : BitVec 32
  deriving DecidableEq, Repr

/-- The word that `next_u32` returns, from the state before the step. -/
def output (s : State) : BitVec 32 := (s.s0 + s.s3).rotateLeft 7 + s.s0

/-- The xoshiro128++ state update, in the order of the reference implementation. -/
def step (s : State) : State :=
  let t := s.s1 <<< 9
  let s2 := s.s2 ^^^ s.s0
  let s3 := s.s3 ^^^ s.s1
  let s1 := s.s1 ^^^ s2
  let s0 := s.s0 ^^^ s3
  let s2 := s2 ^^^ t
  let s3 := s3.rotateLeft 11
  ⟨s0, s1, s2, s3⟩

/-- `n` calls of `next_u32` from `s`: the outputs, in order. -/
def outputs : Nat → State → List (BitVec 32)
  | 0, _ => []
  | n + 1, s => output s :: outputs n (step s)

/-- The SplitMix64 increment (the golden ratio times `2^64`). -/
def golden : BitVec 64 := 0x9E3779B97F4A7C15
/-- The first multiplier of the SplitMix64 finalizer. -/
def mix1 : BitVec 64 := 0xBF58476D1CE4E5B9
/-- The second multiplier of the SplitMix64 finalizer. -/
def mix2 : BitVec 64 := 0x94D049BB133111EB

/-- The SplitMix64 finalizer. -/
def mix64 (v : BitVec 64) : BitVec 64 :=
  let z := (v ^^^ (v >>> 30)) * mix1
  let z := (z ^^^ (z >>> 27)) * mix2
  z ^^^ (z >>> 31)

/-- The low 32 bits (`z as u32`). -/
def lo (z : BitVec 64) : BitVec 32 := z.setWidth 32

/-- The high 32 bits (`(z >> 32) as u32`). -/
def hi (z : BitVec 64) : BitVec 32 := (z >>> 32).setWidth 32

/-- The state from a seed, before the zero fallback. -/
def rawSeedState (seed : BitVec 64) : State :=
  let a := mix64 (seed + golden)
  let b := mix64 (seed + golden + golden)
  ⟨lo a, hi a, lo b, hi b⟩

/-- The state from a seed, as in the reference implementation (with the zero fallback). -/
def seedState (seed : BitVec 64) : State :=
  let s := rawSeedState seed
  if s = ⟨0, 0, 0, 0⟩ then ⟨1, 0, 0, 0⟩ else s

/-- `next_f32` returns `unitNumerator u / 2^24` for the output word `u`. -/
def unitNumerator (u : BitVec 32) : Nat := (u >>> 8).toNat

/-- `unit_of key` returns `unitOfNumerator key / 2^16`. -/
def unitOfNumerator (key : BitVec 64) : Nat := (mix64 (key + golden) >>> 48).toNat

/-- The splitmix32 finalizer (`mix32`). -/
def mix32 (x : BitVec 32) : BitVec 32 :=
  let z := x + 0x9e3779b9
  let z := (z ^^^ (z >>> 16)) * 0x85ebca6b
  let z := (z ^^^ (z >>> 13)) * 0xc2b2ae35
  z ^^^ (z >>> 16)

/-- One xorshift32 step (13, 17, 5); `xorshift32` stores and returns it. -/
def xorshift32 (x : BitVec 32) : BitVec 32 :=
  let x := x ^^^ (x <<< 13)
  let x := x ^^^ (x >>> 17)
  x ^^^ (x <<< 5)

/-- One xorshift64 step (13, 7, 17); `xorshift64` stores and returns it. -/
def xorshift64 (x : BitVec 64) : BitVec 64 :=
  let x := x ^^^ (x <<< 13)
  let x := x ^^^ (x >>> 7)
  x ^^^ (x <<< 17)

theorem unitNumerator_lt (u : BitVec 32) : unitNumerator u < 2 ^ 24 := by
  unfold unitNumerator
  rw [BitVec.toNat_ushiftRight, Nat.shiftRight_eq_div_pow]
  have := u.isLt
  omega

/-! ## The zero fallback is never taken -/

/-- An xor-shift `x ^ (x >> k)` with `k > 0` is `0` only at `0`: it would make `x = x >> k`,
and `x >> k < x` for every `x > 0`. -/
theorem xorShr_eq_zero (x : BitVec 64) {k : Nat} (hk : 0 < k) (h : x ^^^ (x >>> k) = 0) :
    x = 0 := by
  have hx : x = x >>> k := by
    have := congrArg (x ^^^ ·) h
    simp only [← BitVec.xor_assoc, BitVec.xor_self, BitVec.zero_xor, BitVec.xor_zero] at this
    exact (BitVec.xor_zero (x := x)).symm.trans this.symm
  apply BitVec.eq_of_toNat_eq
  have h2 := congrArg BitVec.toNat hx
  rw [BitVec.toNat_ushiftRight, Nat.shiftRight_eq_div_pow] at h2
  have hp : 2 ^ 1 ≤ 2 ^ k := Nat.pow_le_pow_right (by decide : 2 > 0) hk
  have hd : x.toNat / 2 ^ k ≤ x.toNat / 2 := Nat.div_le_div_left (a := x.toNat) hp (by decide : 0 < 2)
  show x.toNat = 0
  omega

theorem xorShr30_eq_zero (x : BitVec 64) (h : x ^^^ (x >>> 30) = 0) : x = 0 :=
  xorShr_eq_zero x (by decide) h

theorem xorShr27_eq_zero (x : BitVec 64) (h : x ^^^ (x >>> 27) = 0) : x = 0 :=
  xorShr_eq_zero x (by decide) h

theorem xorShr31_eq_zero (x : BitVec 64) (h : x ^^^ (x >>> 31) = 0) : x = 0 :=
  xorShr_eq_zero x (by decide) h

/-- The inverses of the multipliers modulo `2^64`. -/
def mix1Inv : BitVec 64 := 0x96de1b173f119089
def mix2Inv : BitVec 64 := 0x319642b2d24d8ec3

theorem mul_eq_zero_of_inv (x m mInv : BitVec 64) (hm : m * mInv = 1) (h : x * m = 0) :
    x = 0 := by
  have : x = x * m * mInv := by
    rw [BitVec.mul_assoc, hm]
    exact (BitVec.mul_one x).symm
  rw [this, h]
  exact BitVec.zero_mul

theorem mix64_eq_zero (v : BitVec 64) (h : mix64 v = 0) : v = 0 := by
  unfold mix64 at h
  have h3 := xorShr31_eq_zero _ h
  have h2 := mul_eq_zero_of_inv _ mix2 mix2Inv (by decide) h3
  have h1 := xorShr27_eq_zero _ h2
  have h0 := mul_eq_zero_of_inv _ mix1 mix1Inv (by decide) h1
  exact xorShr30_eq_zero _ h0

theorem eq_zero_of_lo_hi (z : BitVec 64) (hl : lo z = 0) (hh : hi z = 0) : z = 0 := by
  have h1 := congrArg BitVec.toNat hl
  have h2 := congrArg BitVec.toNat hh
  simp only [lo, hi, BitVec.toNat_setWidth, BitVec.toNat_ushiftRight, Nat.shiftRight_eq_div_pow,
    BitVec.toNat_ofNat, Nat.zero_mod] at h1 h2
  apply BitVec.eq_of_toNat_eq
  show z.toNat = 0
  have h0 : (0 : BitVec 32).toNat = 0 := rfl
  have := z.isLt
  omega

/-- No seed gives the zero state, so the fallback of `seedState` is never taken. -/
theorem rawSeedState_ne_zero (seed : BitVec 64) : rawSeedState seed ≠ ⟨0, 0, 0, 0⟩ := by
  intro h
  simp only [rawSeedState, State.mk.injEq] at h
  obtain ⟨h0, h1, h2, h3⟩ := h
  have ha := mix64_eq_zero _ (eq_zero_of_lo_hi _ h0 h1)
  have hb := mix64_eq_zero _ (eq_zero_of_lo_hi _ h2 h3)
  rw [ha] at hb
  exact absurd ((BitVec.zero_add golden).symm.trans hb) (by decide)

theorem seedState_eq_raw (seed : BitVec 64) : seedState seed = rawSeedState seed := by
  simp only [seedState, if_neg (rawSeedState_ne_zero seed)]

end KoukanEvident
