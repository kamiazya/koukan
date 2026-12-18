import KoukanEvident
import KoukanEvident.Gen.Support
import KoukanEvident.Gen.Sky
import KoukanEvident.Gen.Water
import KoukanEvident.Gen.Sumi
import KoukanEvident.Gen.Color
import KoukanEvident.Gen.Brush
import KoukanEvident.Gen.Grading
import KoukanEvident.Gen.Marks
import KoukanEvident.Gen.Print
import KoukanEvident.Gen.Pond
import KoukanEvident.Gen.Pigment
import Evidentc

/-!
Generator. Prints the Rust module, the WESL module, the claims manifest and test vectors.

* The functions on words (state update, output word, `unit_of` numerator, mix32,
  xorshift32) are printed from the Rust and WGSL ASTs of `KoukanEvident.Lower`, which come
  from `Evidentc.Ir` programs through the proven lowerings of evidentc. The seeding, SplitMix64
  and xorshift64, which return several words, are printed from the ASTs of
  `KoukanEvident.Array`: `Evidentc.Ir.ArrayProgram`s after the proven rewrite of evidentc
  (`Evidentc.Ir.ArrayProgram.rewrite`), through the proven lowerings. The per-word programs
  that they replace (`seedS0Program`, ..., in `KoukanEvident.Kernel`) are no longer printed;
  their cost is the baseline of `cost`.
* The `f32` functions (`xoshiro128pp_unit_f32`, `xoshiro128pp_signed_f32`, `unit_of_f32`)
  are printed from the Rust and WGSL ASTs of `KoukanEvident.F32`, which come from
  `Evidentc.Ir.F32Program`s through the proven lowerings of evidentc.
* The rest is fixed text below (`rustGlue`, `weslGlue`): the `Rng` type, the free
  functions that split and join 64-bit values and the four state words, and the functions
  that return one word of a function that returns several (`xoshiro128pp_seed_s0`,
  `splitmix64_mix_lo`, `xorshift64_lo`, ...), kept so that the public functions stay the same.

The sky module (`KoukanEvident.Sky`, the Rayleigh scattering coefficient) is printed from
the Rust and WGSL ASTs of `Evidentc.Ir.F32Program`s, with its own manifest and vectors.

The water module (`KoukanEvident.Water`, one step of the water surface grid) is printed from
the Rust and WGSL ASTs of an `Evidentc.Ir.F32IndexedProgram`, with its own manifest and
vectors.

The colour module (`KoukanEvident.Color`, the colour and noise helpers of the painting-style
shaders) is printed from the Rust and WGSL ASTs of `Evidentc.Ir.F32Program`s, with its own
manifest and vectors.

The brush module (`KoukanEvident.Brush`, the width shape of one brush stroke), the grading
module (`KoukanEvident.Grading`, the white balance matrices and the vignette parameters) and the
marks module (`KoukanEvident.Marks`, four stroke marks), the print module
(`KoukanEvident.PrintSteps`, the tone steps of a woodblock print), the pond module
(`KoukanEvident.EnvelopePond`, the reflection of sky and cloud on a pond) and the pigment module
(`KoukanEvident.Pigment`, Kubelka–Munk pigment mixing) are printed the same way, each with its own
manifest and vectors.

Usage: `lake exe generate <command>`, one of the names in `commands` (`rust`, `wesl`, `manifest`,
`vectors`, `cost`, and `<area>-rust`, `-wesl`, `-manifest`, `-vectors` for each area). Without a
known command it prints the names, from the same table, and exits with 2.
-/

open KoukanEvident Evidentc

/-- The functions on words that return one word. -/
def u32RustAsts : List Rust.U32FnDef :=
  [nextS0Rust, nextS1Rust, nextS2Rust, nextS3Rust, xorshift32Rust, outputRust, unitOfRust,
   mix32Rust]

def u32WgslAsts : List Wgsl.U32FnDef :=
  [nextS0Wgsl, nextS1Wgsl, nextS2Wgsl, nextS3Wgsl, xorshift32Wgsl, outputWgsl, unitOfWgsl,
   mix32Wgsl]

/-- The functions on words that return several words (`KoukanEvident.Array`): the seeding,
`mix64` and `xorshift64`, each the rewritten `ArrayProgram`. -/
def arrayRustAsts : List Rust.ArrayFnDef := [xorshift64WordsRust, seedWordsRust, mixWordsRust]

def arrayWgslAsts : List Wgsl.ArrayFnDef := [xorshift64WordsWgsl, seedWordsWgsl, mixWordsWgsl]

def irRustFns : List String :=
  [nextS0Rust.print, nextS1Rust.print, nextS2Rust.print, nextS3Rust.print,
   xorshift32Rust.print, xorshift64WordsRust.print,
   outputRust.print, seedWordsRust.print, mixWordsRust.print, unitOfRust.print, mix32Rust.print]

def irWgslFns : List String :=
  [nextS0Wgsl.print, nextS1Wgsl.print, nextS2Wgsl.print, nextS3Wgsl.print,
   xorshift32Wgsl.print, xorshift64WordsWgsl.print,
   outputWgsl.print, seedWordsWgsl.print, mixWordsWgsl.print, unitOfWgsl.print, mix32Wgsl.print]

/-- The `f32` functions, from the ASTs of `KoukanEvident.F32`. -/
def f32RustFns : List String := [F32.unitRust.print, F32.signedRust.print, F32.unitOfF32Rust.print]

def f32WgslFns : List String := [F32.unitWgsl.print, F32.signedWgsl.print, F32.unitOfF32Wgsl.print]

def hex64 (v : BitVec 64) : String := s!"0x{String.mk (Nat.toDigits 16 v.toNat)}"

def rustHeader : String :=
  "//! xoshiro128++ with SplitMix64 seeding, and the free functions `mix64`, `unit_of`,\n" ++
  "//! `mix32`, `xorshift32` and `xorshift64`. Generated from a Lean model by koukan-evident;\n" ++
  "//! do not edit. The claims about this file, with their evidence, are in manifest.json.\n" ++
  "//!\n" ++
  "//! Functions on words come first, then the `f32` functions; all are printed from Rust ASTs\n" ++
  "//! that evidentc's lowerings prove to return the model's values. The `Rng` type and the\n" ++
  "//! free functions at the end, including the one-word forms of the functions that return\n" ++
  "//! several words, are fixed text of the generator.\n"

def rustGlue : String :=
  s!"/// The SplitMix64 increment (the golden ratio times 2^64).
pub const GOLDEN: u64 = {hex64 golden};
/// The first multiplier of the SplitMix64 finalizer.
pub const MIX: u64 = {hex64 mix1};

/// A sequence of pseudo-random numbers (xoshiro128++), determined by its seed.
#[derive(Clone, Debug)]
pub struct Rng \{
    s: [u32; 4],
}

impl Rng \{
    /// The sequence of `seed`: two SplitMix64 outputs from `seed`, split into four words.
    #[must_use]
    pub fn new(seed: u64) -> Self \{
        Self \{
            s: xoshiro128pp_seed_words(seed as u32, (seed >> 32) as u32),
        }
    }

    /// The current state.
    #[must_use]
    pub fn state(&self) -> [u32; 4] \{
        self.s
    }

    /// The next 32 bits.
    pub fn next_u32(&mut self) -> u32 \{
        let [s0, s1, s2, s3] = self.s;
        self.s = [
            xoshiro128pp_next_s0(s0, s1, s3),
            xoshiro128pp_next_s1(s0, s1, s2),
            xoshiro128pp_next_s2(s0, s1, s2),
            xoshiro128pp_next_s3(s1, s3),
        ];
        xoshiro128pp_output(s0, s3)
    }

    /// In [0, 1): the top 24 bits of `next_u32` times 2^-24 (exact).
    pub fn next_f32(&mut self) -> f32 \{
        xoshiro128pp_unit_f32(self.next_u32())
    }

    /// In [-1, 1): `next_f32() * 2 - 1` (exact).
    pub fn signed(&mut self) -> f32 \{
        xoshiro128pp_signed_f32(self.next_u32())
    }
}

/// The SplitMix64 finalizer.
#[must_use]
pub fn mix64(v: u64) -> u64 \{
    let [lo, hi] = splitmix64_mix(v as u32, (v >> 32) as u32);
    u64::from(lo) | (u64::from(hi) << 32)
}

/// In [0, 1), determined by `key`: the top 16 bits of `mix64(key + GOLDEN)` times 2^-16.
#[must_use]
pub fn unit_of(key: u64) -> f32 \{
    unit_of_f32(unit_of_numerator(key as u32, (key >> 32) as u32))
}

/// One xorshift32 step (13, 17, 5): stores the new state and returns it.
pub fn xorshift32(state: &mut u32) -> u32 \{
    *state = xorshift32_step(*state);
    *state
}

/// One xorshift64 step (13, 7, 17): stores the new state and returns it.
pub fn xorshift64(state: &mut u64) -> u64 \{
    let [lo, hi] = xorshift64_step(*state as u32, (*state >> 32) as u32);
    *state = u64::from(lo) | (u64::from(hi) << 32);
    *state
}

/// State word 0 of the seed (seed_lo, seed_hi); the four words at once: `xoshiro128pp_seed_words`.
#[must_use]
pub fn xoshiro128pp_seed_s0(seed_lo: u32, seed_hi: u32) -> u32 \{
    xoshiro128pp_seed_words(seed_lo, seed_hi)[0]
}

/// State word 1 of the seed.
#[must_use]
pub fn xoshiro128pp_seed_s1(seed_lo: u32, seed_hi: u32) -> u32 \{
    xoshiro128pp_seed_words(seed_lo, seed_hi)[1]
}

/// State word 2 of the seed.
#[must_use]
pub fn xoshiro128pp_seed_s2(seed_lo: u32, seed_hi: u32) -> u32 \{
    xoshiro128pp_seed_words(seed_lo, seed_hi)[2]
}

/// State word 3 of the seed.
#[must_use]
pub fn xoshiro128pp_seed_s3(seed_lo: u32, seed_hi: u32) -> u32 \{
    xoshiro128pp_seed_words(seed_lo, seed_hi)[3]
}

/// The low word of `mix64` of (x_lo, x_hi); both words at once: `splitmix64_mix`.
#[must_use]
pub fn splitmix64_mix_lo(x_lo: u32, x_hi: u32) -> u32 \{
    splitmix64_mix(x_lo, x_hi)[0]
}

/// The high word of `mix64` of (x_lo, x_hi).
#[must_use]
pub fn splitmix64_mix_hi(x_lo: u32, x_hi: u32) -> u32 \{
    splitmix64_mix(x_lo, x_hi)[1]
}

/// The low word of one xorshift64 step; both words at once: `xorshift64_step`.
#[must_use]
pub fn xorshift64_lo(state_lo: u32, state_hi: u32) -> u32 \{
    xorshift64_step(state_lo, state_hi)[0]
}

/// The high word of one xorshift64 step.
#[must_use]
pub fn xorshift64_hi(state_lo: u32, state_hi: u32) -> u32 \{
    xorshift64_step(state_lo, state_hi)[1]
}
"

def weslHeader : String :=
  "// xoshiro128++ with SplitMix64 seeding, and the free functions on words. Generated from a\n" ++
  "// Lean model by koukan-evident; do not edit. Claims and evidence: manifest.json.\n" ++
  "// A 64-bit value is passed as two words (lo, hi). WGSL only; no WESL-only syntax.\n"

def weslGlue : String :=
  "// The state of the sequence of the seed (seed_lo, seed_hi).
fn xoshiro128pp_seed(seed_lo: u32, seed_hi: u32) -> vec4<u32> {
    let w = xoshiro128pp_seed_words(seed_lo, seed_hi);
    return vec4<u32>(w[0], w[1], w[2], w[3]);
}

// The next 32 bits; advances the state.
fn xoshiro128pp_next_u32(s: ptr<function, vec4<u32>>) -> u32 {
    let s0 = (*s).x;
    let s1 = (*s).y;
    let s2 = (*s).z;
    let s3 = (*s).w;
    *s = vec4<u32>(
        xoshiro128pp_next_s0(s0, s1, s3),
        xoshiro128pp_next_s1(s0, s1, s2),
        xoshiro128pp_next_s2(s0, s1, s2),
        xoshiro128pp_next_s3(s1, s3));
    return xoshiro128pp_output(s0, s3);
}

// In [0, 1); advances the state.
fn xoshiro128pp_next_f32(s: ptr<function, vec4<u32>>) -> f32 {
    return xoshiro128pp_unit_f32(xoshiro128pp_next_u32(s));
}

// In [-1, 1); advances the state.
fn xoshiro128pp_signed(s: ptr<function, vec4<u32>>) -> f32 {
    return xoshiro128pp_signed_f32(xoshiro128pp_next_u32(s));
}

// One word of the functions that return several (each call computes all of them).
fn xoshiro128pp_seed_s0(seed_lo: u32, seed_hi: u32) -> u32 {
    let w = xoshiro128pp_seed_words(seed_lo, seed_hi);
    return w[0];
}

fn xoshiro128pp_seed_s1(seed_lo: u32, seed_hi: u32) -> u32 {
    let w = xoshiro128pp_seed_words(seed_lo, seed_hi);
    return w[1];
}

fn xoshiro128pp_seed_s2(seed_lo: u32, seed_hi: u32) -> u32 {
    let w = xoshiro128pp_seed_words(seed_lo, seed_hi);
    return w[2];
}

fn xoshiro128pp_seed_s3(seed_lo: u32, seed_hi: u32) -> u32 {
    let w = xoshiro128pp_seed_words(seed_lo, seed_hi);
    return w[3];
}

fn splitmix64_mix_lo(x_lo: u32, x_hi: u32) -> u32 {
    let w = splitmix64_mix(x_lo, x_hi);
    return w[0];
}

fn splitmix64_mix_hi(x_lo: u32, x_hi: u32) -> u32 {
    let w = splitmix64_mix(x_lo, x_hi);
    return w[1];
}

fn xorshift64_lo(state_lo: u32, state_hi: u32) -> u32 {
    let w = xorshift64_step(state_lo, state_hi);
    return w[0];
}

fn xorshift64_hi(state_lo: u32, state_hi: u32) -> u32 {
    let w = xorshift64_step(state_lo, state_hi);
    return w[1];
}
"

def rustModule : String :=
  rustHeader ++ "\n" ++ "pub mod brush;\npub mod color;\npub mod grading;\npub mod marks;\npub mod pigment;\npub mod pond;\npub mod print;\npub mod sky;\npub mod sumi;\npub mod water;\n\n" ++
  "\n\n".intercalate (irRustFns ++ f32RustFns) ++ "\n\n" ++ rustGlue

def weslModule : String :=
  weslHeader ++ "\n" ++
  "\n\n".intercalate (irWgslFns ++ f32WgslFns) ++ "\n\n" ++ weslGlue

/-! ## Test vectors from the model -/

def vectorSeeds : List (BitVec 64) :=
  let edges : List (BitVec 64) :=
    [0, 1, 42, 0xFFFFFFFFFFFFFFFF, 0x8000000000000000, 0xFFFFFFFF, 0x100000000,
     0 - golden, 0 - (golden + golden), 0xDEADBEEFCAFEF00D]
  edges ++ (List.range 200).map fun i => mix64 (BitVec.ofNat 64 (i + 1000))

def vectorLines : List String :=
  vectorSeeds.flatMap fun seed =>
    let s := seedState seed
    let outs := outputs 16 s
    [s!"rng {seed.toNat} {s.s0.toNat} {s.s1.toNat} {s.s2.toNat} {s.s3.toNat} " ++
       " ".intercalate (outs.map (toString ·.toNat)),
     s!"mix64 {seed.toNat} {(mix64 seed).toNat}",
     s!"unit_of {seed.toNat} {unitOfNumerator seed}",
     s!"mix32 {(lo seed).toNat} {(mix32 (lo seed)).toNat}",
     s!"xorshift32 {(lo seed).toNat} {(xorshift32 (lo seed)).toNat}",
     s!"xorshift64 {seed.toNat} {(xorshift64 seed).toNat}"]

/-! ## Claims -/

-- Evidence names below must exist; the build fails if a theorem is renamed or removed.
example := @seedState_eq_raw
example := @rawSeedState_ne_zero
example := @mix64_eq_zero
example := @Evidentc.Ir.U64.Pair.eval_add
example := @Evidentc.Ir.U64.Pair.eval_mul
example := @Evidentc.Ir.U64.Pair.eval_xor
example := @Evidentc.Ir.U64.Pair.eval_shr
example := @Evidentc.Ir.U64.Pair.eval_shl
example := @Evidentc.Ir.U64.Pair.eval_hi
example := @Evidentc.Ir.U64.Pair.eval_lo
example := @Evidentc.Ir.U64.execStmts_pairDecl
example := @hi_eq
example := @hi_xor_shr
example := @lo_xor_shl
example := @mixBody_exec
example := @mixLo_tail
example := @mixHi_tail
example := @unitOf_tail
example := @xorShr_eq_zero
example := @eq_zero_of_lo_hi
example := @nextS0Program_eval
example := @nextS3Program_eval
example := @outputProgram_eval
example := @seedS0Program_eval
example := @seedS3Program_eval
example := @mixLoProgram_eval
example := @unitOfProgram_eval
example := @mix32Program_eval
example := @xorshift64HiProgram_eval
example := @nextS0Rust_eval
example := @nextS3Wgsl_eval
example := @xorshift64HiWgsl_eval
example := @Evidentc.Ir.Program.toRust_eval
example := @Evidentc.Ir.Program.toWgsl_eval
example := @arithPrograms_checked
example := @outputRust_eval
example := @seedS0Rust_eval
example := @seedS3Wgsl_eval
example := @mixHiWgsl_eval
example := @unitOfRust_eval
example := @mix32Wgsl_eval
example := @Evidentc.Ir.Program.toWgsl_noConstArith
example := @F32.f32Programs_checked
example := @F32.unitProgram_evalWith
example := @F32.signedProgram_evalWith
example := @F32.unitOfF32Program_evalWith
example := @F32.unitRust_evalF32
example := @F32.unitWgsl_evalF32
example := @F32.signedRust_evalF32
example := @F32.signedWgsl_evalF32
example := @F32.unitOfF32Rust_evalF32
example := @F32.unitOfF32Wgsl_evalF32
example := @F32.f32Wgsl_noConstArith
example := @F32.unit_exact
example := @F32.unit_value
example := @F32.signed_exact
example := @F32.signed_value
example := @F32.signed_half
example := @F32.unitOf_exact
example := @F32.unitOf_value
example := @F32.unitOfNumerator_lt
example := @F32.unitF32_rounding
example := @F32.signedF32_rounding
example := @F32.unitOfF32_rounding
example := @F32.f32Asts_rounding
example := @Evidentc.Ir.F32Program.toRust_evalF32
example := @Evidentc.Ir.F32Program.toWgsl_evalF32
example := @Evidentc.Binary32.mulWith_eq_of_exact
example := @mixBodyN_exec
example := @mixOut_eval
example := @seedWordsSource_eval
example := @mixWordsSource_eval
example := @xorshift64WordsSource_eval
example := @arraySources_checked
example := @arrayPrograms_checked
example := @seedWordsProgram_eval
example := @mixWordsProgram_eval
example := @xorshift64WordsProgram_eval
example := @seedWordsRust_eval
example := @seedWordsWgsl_eval
example := @mixWordsRust_eval
example := @mixWordsWgsl_eval
example := @xorshift64WordsRust_eval
example := @xorshift64WordsWgsl_eval
example := @arrayWgsl_noConstArith
example := @Evidentc.Ir.ArrayProgram.rewrite_eval
example := @Evidentc.Ir.ArrayProgram.rewrite_checked
example := @Evidentc.Ir.ArrayProgram.toRust_eval
example := @Evidentc.Ir.ArrayProgram.toWgsl_eval
example := @Evidentc.Ir.ArrayProgram.toWgsl_noConstArith
example := @mixHiProgram_eval
example := @nextPrograms_checked
example := @xorshift32Program_eval
example := @xorshift64LoProgram_eval
example := @xorshiftPrograms_checked
example := @mix32Rust_eval
example := @outputWgsl_eval
example := @unitOfWgsl_eval
example := @xorshift32Wgsl_eval
example := @F32.roundMag_int
example := @Evidentc.Binary32.ofU32With_eq_of_exact
example := @Evidentc.Binary32.ofDecimalWith_eq_of_exact
example := @Evidentc.Binary32.subWith_eq_of_exact

def claims : List Claim := [
  ⟨"seed_fallback_unreachable", .proven,
    "KoukanEvident.seedState_eq_raw (through rawSeedState_ne_zero, mix64_eq_zero, xorShr_eq_zero and eq_zero_of_lo_hi; omega on natural numbers, no bv_decide, no Lean.ofReduceBool)",
    "no 64-bit seed gives the all-zero state, so the fallback [1, 0, 0, 0] of the model is never taken and the programs omit it"⟩,
  ⟨"pair_arithmetic_exact", .proven,
    "Evidentc.Ir.U64 (takakazu #126): Pair.eval_add, Pair.eval_mul, Pair.eval_xor, Pair.eval_shr, Pair.eval_shl, Pair.eval_hi, Pair.eval_lo, execStmts_pairDecl (no bv_decide, no Lean.ofReduceBool); here KoukanEvident.hi_eq, hi_xor_shr, lo_xor_shl, mixBody_exec, mixBodyN_exec, mixOut_eval, mixLo_tail, mixHi_tail, unitOf_tail",
    "64-bit addition (carry by an unsigned comparison and select), multiplication by a 64-bit constant (16-bit partial products), xor and shifts by constants, written as pairs of 32-bit words with 32-bit operations by the pair expressions of Evidentc.Ir.U64, equal the 64-bit operations for every input; the seeding, mix64 and xorshift64 programs declare each 64-bit intermediate value up to the last one as two u32 variables (Evidentc.Ir.U64.Pair.decl) and write the last step in their results"⟩,
  ⟨"ir_programs_match_model", .proven,
    "KoukanEvident.nextS0Program_eval .. nextS3Program_eval, xorshift32Program_eval, outputProgram_eval, unitOfProgram_eval, mix32Program_eval; seedWordsSource_eval, mixWordsSource_eval, xorshift64WordsSource_eval (through pair_arithmetic_exact); nextPrograms_checked, xorshiftPrograms_checked, arithPrograms_checked (decide), arraySources_checked (decide +kernel). The per-word programs that the generated code no longer uses (seedS0Program_eval .. seedS3Program_eval, mixLoProgram_eval, mixHiProgram_eval, xorshift64LoProgram_eval, xorshift64HiProgram_eval) stay proven; they are the baseline of cost.json",
    "the Evidentc.Ir programs return the four words of the xoshiro128++ state update, the output word, the numerator of unit_of, mix32 and one xorshift32 step (Evidentc.Ir.Program.eval), and the four seeded state words (for every 64-bit seed), the two words of mix64 and the two words of one xorshift64 step, each from one Evidentc.Ir.ArrayProgram (Evidentc.Ir.ArrayProgram.eval), for every input; every program passes its check (Program.checked, ArrayProgram.checked)"⟩,
  ⟨"rewrite_preserves_value", .proven,
    "Evidentc.Ir.ArrayProgram.rewrite_eval, rewrite_checked (takakazu #124, sharing across the trailing body declarations since takakazu #128; no Lean.ofReduceBool); instances KoukanEvident.seedWordsProgram_eval, mixWordsProgram_eval, xorshift64WordsProgram_eval, arrayPrograms_checked",
    "the generated seeding, mix64 and xorshift64 functions come from the programs after the rewrite of evidentc (constant folding, then each subexpression that occurs more than once in the results and the declarations of the body computed once, by a declaration cse_N, also inside shared expressions; the member rewrites lists what it applied), which return the same words on every input and pass ArrayProgram.checked. Each 64-bit product by a constant then computes each of its four 16-bit partial products once (7 u32 multiplications: the four partial products, the two cross products into the upper word and the lower word)"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.Program.toRust_eval, Evidentc.Ir.Program.toWgsl_eval, Evidentc.Ir.ArrayProgram.toRust_eval, Evidentc.Ir.ArrayProgram.toWgsl_eval; instances KoukanEvident.nextS0Rust_eval .. xorshift32Wgsl_eval, outputRust_eval, outputWgsl_eval, unitOfRust_eval, unitOfWgsl_eval, mix32Rust_eval, mix32Wgsl_eval, seedWordsRust_eval, seedWordsWgsl_eval, mixWordsRust_eval, mixWordsWgsl_eval, xorshift64WordsRust_eval, xorshift64WordsWgsl_eval",
    "the Rust and WGSL ASTs of the printed programs return the model's words for every input, under Evidentc.Rust.U32FnDef.eval, Evidentc.Wgsl.U32FnDef.eval, Evidentc.Rust.ArrayFnDef.eval and Evidentc.Wgsl.ArrayFnDef.eval"⟩,
  ⟨"ir_target_semantics_faithful", .assumed, "Rust reference, WGSL specification (as recorded by evidentc); that no WGSL + or * is a const-expression is proven for these ASTs by Evidentc.Ir.Program.toWgsl_noConstArith and, for the functions that return several words, Evidentc.Ir.ArrayProgram.toWgsl_noConstArith (KoukanEvident.arrayWgsl_noConstArith)",
    "Evidentc.Rust.U32FnDef.eval and Evidentc.Wgsl.U32FnDef.eval agree with rustc and with WGSL implementations on the emitted subset (u32 ^, << and >> by constants below 32, wrapping_add, wrapping_mul, rotate_left by 1 to 31, < and if-else in Rust; +, *, < and select in WGSL; let and let mut in Rust, let and var in WGSL; assignment; returning [u32; N] in Rust and array<u32, N> in WGSL)"⟩,
  ⟨"ir_printers_faithful", .assumed, "none: the evidentc printers are not proven to print text that parses back to the same AST",
    "the printed functions on words (xoshiro128pp_next_s*, xoshiro128pp_output, xoshiro128pp_seed_words, splitmix64_mix, unit_of_numerator, mix32, xorshift32_step, xorshift64_step) and f32 functions (xoshiro128pp_unit_f32, xoshiro128pp_signed_f32, unit_of_f32) are the ASTs the proofs are about"⟩,
  ⟨"f32_ir_programs", .proven,
    "KoukanEvident.F32.unitProgram_evalWith, signedProgram_evalWith, unitOfF32Program_evalWith (rfl, for every Evidentc.Binary32Ops); f32Programs_checked (decide)",
    "the Evidentc.Ir.F32Program programs xoshiro128pp_unit_f32(u) = (u >> 8) as f32 * 2^-24, xoshiro128pp_signed_f32(u) = that * 2.0 - 1.0 and unit_of_f32(n) = n as f32 * 2^-16 return the f32 reading with one rounding per conversion, literal and operation, over every binary32 interface; 2^-24 and 2^-16 are written as exact decimal literals (the reference writes 1.0 / 16777216.0 and divides by 65536.0; the IR has no operation on two literals, and WGSL's / is not correctly rounded)"⟩,
  ⟨"f32_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.F32.unitRust_evalF32, unitWgsl_evalF32, signedRust_evalF32, signedWgsl_evalF32, unitOfF32Rust_evalF32, unitOfF32Wgsl_evalF32, f32Wgsl_noConstArith",
    "the Rust and WGSL ASTs of the three f32 programs return the f32 reading on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"f32_exact", .proven,
    "KoukanEvident.F32.unit_exact, unit_value, signed_exact, signed_value, signed_half, unitOf_exact, unitOf_value, unitOfNumerator_lt (symbolic proofs through roundMag_int, from Nat.log2 lemmas of Lean core; no rounding is evaluated, no Lean.ofReduceBool)",
    "under the IR's semantics (Evidentc.Binary32.rne), for every u: ofU32Exact (u >> 8), ofDecimalExact of 2^-24, 2.0 and 1.0, mulExact of (u >> 8) as f32 * 2^-24 and of that * 2.0; the unit result is finite, nonnegative and exactly (u >> 8) * 2^-24, in [0, 1 - 2^-24]; the signed result is finite and exactly 2 (u >> 8) 2^-24 - 1, in [-1, 1 - 2^-23]; subExact of the final - 1.0 holds for every u with u >> 8 != 2^23, and fails at u >> 8 = 2^23, where 1.0 - 1.0 is a zero sum of operands with different signs (its sign depends on the rounding direction) and the result is +0. For every n < 2^24, ofU32Exact n, ofDecimalExact of 2^-16 and mulExact of n as f32 * 2^-16, with the result exactly n * 2^-16; the numerator of unit_of is below 2^16"⟩,
  ⟨"f32_rounding_independent", .proven,
    "KoukanEvident.F32.f32Asts_rounding (through unitF32_rounding, signedF32_rounding, unitOfF32_rounding and Evidentc.Binary32.ofU32With_eq_of_exact, ofDecimalWith_eq_of_exact, mulWith_eq_of_exact, subWith_eq_of_exact)",
    "for every rounding function that keeps representable values (Evidentc.Binary32.KeepsRepresentable: every IEEE 754 rounding direction, and WGSL's rounded up or down), the Rust and WGSL ASTs of the three f32 functions return the round-to-nearest-even bits (unit_of_f32 for n < 2^24), also at u >> 8 = 2^23, because the model's zero sum does not consult the rounding function. Not covered: an IEEE 754 roundTowardNegative subtraction there (-0), an implementation that ignores or flips the sign of a zero, and operations less accurate than correct rounding (none is used: no division)"⟩,
  ⟨"f32_targets_keep_representable", .assumed,
    "Rust reference (f32 arithmetic, as-casts and literals are IEEE 754 binary32, round to nearest even); WGSL § 15.7.4 (* and - correctly rounded, that is rounded up or down; u32 to f32 conversion rounded up or down; literals through AbstractFloat)",
    "rustc computes Evidentc.Binary32.rne and the WGSL implementations compute some rounding that keeps representable values, with +0 for 1.0 - 1.0; so f32_exact and f32_rounding_independent apply to the generated code. Checked bit for bit by f32_tail_exhaustive_cpu and gpu_matches_original (lavapipe only)"⟩,
  ⟨"glue_fixed_text", .assumed, "none: fixed text of the generator (Rng, mix64, unit_of, xorshift32, xorshift64 in Rust; xoshiro128pp_seed, _next_u32, _next_f32, _signed in WESL; in both, the one-word forms xoshiro128pp_seed_s0 .. _s3, splitmix64_mix_lo, splitmix64_mix_hi, xorshift64_lo, xorshift64_hi of the functions that return several words)",
    "the glue splits a u64 into (lo, hi) words, joins words into a u64, passes the four state words to the per-word functions in the order of the model, and takes word k of the array functions; checked only by the tests below (crate/tests/original.rs calls the Rust one-word forms, the GPU test the WGSL splitmix64_mix_lo/_hi and xorshift64_lo/_hi; the WGSL xoshiro128pp_seed_s0 .. _s3 are not called by any test)"⟩,
  ⟨"rust_matches_original", .tested,
    "crate/tests/original.rs (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): the reference Rng and free functions (path dependency, feature rng) against the generated module",
    "for the seeds 0, 1, 42, u64::MAX, 2^63, 2^32 - 1, 2^32, -GOLDEN and -2 GOLDEN (3000 calls each) and 100000 further seeds from SplitMix64 (1000 calls each), cycling next_u32, next_f32, signed: equal results (f32 compared by bits) and equal state() after seeding and after every call; mix64, unit_of (by bits), mix32, xorshift32 and xorshift64 equal on 2^20 + 9 inputs each, and so do the one-word forms splitmix64_mix_lo/_hi, xorshift64_lo/_hi and xoshiro128pp_seed_s0 .. _s3 (against the words of the reference mix64, xorshift64 and Rng::new(v).state()); GOLDEN and MIX equal"⟩,
  ⟨"f32_tail_exhaustive_cpu", .tested, "crate/tests/original.rs, same toolchain",
    "xoshiro128pp_unit_f32 and xoshiro128pp_signed_f32 equal the reference expressions bit for bit on all 2^24 values of u >> 8 (the low 8 bits of u set to a fixed pattern of the value); unit_of_f32 on all 2^16 values of n"⟩,
  ⟨"model_matches_original", .tested, "crate/tests/original.rs against `lake exe generate vectors` (compiled Lean evaluation of the model)",
    s!"the model gives the reference state and first 16 outputs for {vectorSeeds.length} seeds, and the reference mix64, unit_of numerator, mix32, xorshift32 and xorshift64 on {vectorSeeds.length} inputs each"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on the WESL module",
    "the emitted Rust compiles without warnings and the emitted WESL validates as a WGSL module with this naga"⟩,
  ⟨"gpu_matches_original", .tested,
    "crate/tests/gpu.rs (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan backend) run by check.sh on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, libvulkan1 1.3.275.0-1build1, adapter llvmpipe (LLVM 20.1.2, 256 bits)",
    "on lavapipe only, every output word equals the reference: the WESL sequence (xoshiro128pp_seed, then 512 calls cycling next_u32, next_f32 and signed as bits, then the 4 state words) for the 9 edge seeds and 16384 SplitMix64 seeds (8458788 words); mix64, unit_of, mix32, xorshift32 and xorshift64 on 2^20 inputs (7340032 words); the f32 tails on all 2^24 values of u >> 8 (50331648 words)"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: each of 6 single changes to src/lib.rs (state-update shift 9 to 10, output rotation 7 to 6, a seed constant, the seed carry set to 0, one 16-bit multiplier digit, the f32 shift 8 to 7) fails crate/tests/original.rs. GPU (lavapipe): each of 3 single changes to src/rng.wesl (state-update shift, f32 shift, a multiplier of splitmix64_mix) fails crate/tests/gpu.rs with mismatches exactly in the kernels that use the changed function. Says nothing about other changes"⟩,
  ⟨"other_gpus", .unknown, "not tested",
    "the WESL on any driver or GPU other than lavapipe, and with another wgpu or naga version"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed claims []

def manifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "xoshiro128++ (output rotl(s0 + s3, 7) + s0), seeded by two SplitMix64 outputs split into four words; next_f32 = (u >> 8) * 2^-24; signed = next_f32 * 2 - 1; free functions mix64, unit_of, mix32, xorshift32, xorshift64"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 claims),
    ("rewrites", Ir.Log.manifestMember 1
      [("xoshiro128pp_seed_words", seedWordsSource.rewrite.2), ("splitmix64_mix", mixWordsSource.rewrite.2),
       ("xorshift64_step", xorshift64WordsSource.rewrite.2)]),
    ("cost", Json.str "cost.json: the static cost (Evidentc.Cost) of every emitted function on words, and of the per-word functions that the array functions replaced")]

/-! ## The static cost -/

/-- The sum of the operations of several functions (the per-word functions that one call of
an array function replaces). -/
def costTotal (cs : List Cost.FnCost) : String := Cost.countsJson (cs.flatMap (·.tally.ops))

def rustFnCosts : List Cost.FnCost :=
  u32RustAsts.map Cost.ofRustU32 ++ arrayRustAsts.map Cost.ofRustArray

def wgslFnCosts : List Cost.FnCost :=
  u32WgslAsts.map Cost.ofWgslU32 ++ arrayWgslAsts.map Cost.ofWgslArray

/-- What one call computes before (the per-word functions that the generated code used up to
the commit before this one, all called) and after (the array function), per target. -/
def costComparison (depth : Nat) : String :=
  let pair (before : List Cost.FnCost) (after : Cost.FnCost) : String :=
    Json.inlineObject [("before", costTotal before), ("after", costTotal [after])]
  Json.objectLines depth [
    ("note", Json.str "per call of the seeding (Rng::new, xoshiro128pp_seed), mix64 and xorshift64 (both words): before, the sum of the per-word functions of KoukanEvident.Kernel (seedS0Program .. seedS3Program, mixLoProgram and mixHiProgram, xorshift64LoProgram and xorshift64HiProgram, lowered by the same lowerings, no longer printed); after, the function printed from the rewritten ArrayProgram"),
    ("rust", Json.objectLines (depth + 1) [
      ("xoshiro128pp_seed_words", pair [Cost.ofRustU32 seedS0Rust, Cost.ofRustU32 seedS1Rust,
        Cost.ofRustU32 seedS2Rust, Cost.ofRustU32 seedS3Rust] (Cost.ofRustArray seedWordsRust)),
      ("splitmix64_mix", pair [Cost.ofRustU32 mixLoRust, Cost.ofRustU32 mixHiRust]
        (Cost.ofRustArray mixWordsRust)),
      ("xorshift64_step", pair [Cost.ofRustU32 xorshift64LoRust, Cost.ofRustU32 xorshift64HiRust]
        (Cost.ofRustArray xorshift64WordsRust))]),
    ("wgsl", Json.objectLines (depth + 1) [
      ("xoshiro128pp_seed_words", pair [Cost.ofWgslU32 seedS0Wgsl, Cost.ofWgslU32 seedS1Wgsl,
        Cost.ofWgslU32 seedS2Wgsl, Cost.ofWgslU32 seedS3Wgsl] (Cost.ofWgslArray seedWordsWgsl)),
      ("splitmix64_mix", pair [Cost.ofWgslU32 mixLoWgsl, Cost.ofWgslU32 mixHiWgsl]
        (Cost.ofWgslArray mixWordsWgsl)),
      ("xorshift64_step", pair [Cost.ofWgslU32 xorshift64LoWgsl, Cost.ofWgslU32 xorshift64HiWgsl]
        (Cost.ofWgslArray xorshift64WordsWgsl))])]

/-- `cost.json`: the cost of every emitted function on words, and the comparison. -/
def costJson : String :=
  Json.objectLines 0 [
    ("emitted", Cost.manifestMember 1 rustFnCosts wgslFnCosts),
    ("before_after", costComparison 1)]

/-- Every command, in the order of the usage message: the name `generate` dispatches on, and the
action that prints its output and returns the exit code. -/
def commands : List (String × IO UInt32) :=
  [("rust", do IO.print rustModule; pure 0),
   ("wesl", do IO.print weslModule; pure 0),
   ("manifest", do IO.println (manifest (← resolvedEvidentcRev)); pure 0),
   ("vectors", do
      for l in vectorLines do IO.println l
      pure 0),
   ("cost", do IO.println costJson; pure 0)] ++
  skyCommands ++
  waterCommands ++
  sumiCommands ++
  colorCommands ++
  brushCommands ++
  gradingCommands ++
  marksCommands ++
  printCommands ++
  pondCommands ++
  pigmentCommands

/-- No two commands share a name, so `List.lookup` in `main` reaches every entry. Checked by the
kernel on the names alone; no action is run. -/
example : (commands.map (·.1)).Nodup := by decide +kernel

def main (args : List String) : IO UInt32 := do
  if let [c] := args then
    if let some act := List.lookup c commands then
      return ← act
  IO.eprintln s!"usage: generate ({" | ".intercalate (commands.map (·.1))})"
  pure 2
