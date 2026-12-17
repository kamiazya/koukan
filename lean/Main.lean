import KoukanEvident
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

Usage: `lake exe generate (rust | wesl | manifest | vectors | cost | sky-rust | sky-wesl |
sky-manifest | sky-vectors | water-rust | water-wesl | water-manifest | water-vectors |
sumi-rust | sumi-wesl | sumi-manifest | sumi-vectors | color-rust | color-wesl | color-manifest |
color-vectors | brush-rust | brush-wesl | brush-manifest | brush-vectors | grading-rust |
grading-wesl | grading-manifest | grading-vectors | marks-rust | marks-wesl | marks-manifest |
marks-vectors | print-rust | print-wesl | print-manifest | print-vectors | pond-rust | pond-wesl |
pond-manifest | pond-vectors | pigment-rust | pigment-wesl | pigment-manifest | pigment-vectors)`.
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

/-! ## The sky module -/

section SkyGen
open KoukanEvident.Sky

def skyRustModule : String :=
  "//! The Rayleigh scattering coefficient of air, `K / λ⁴` (1/km, λ in µm, K = 0.00124062),\n" ++
  "//! per band of koukan-nature's clear-sky model (`rayleigh_band`, λ = (415 + 30 k) / 1000)\n" ++
  "//! and per wavelength in nm (`rayleigh_nm`). Generated from a Lean model by koukan-evident\n" ++
  "//! through the shared IR of evidentc; do not edit. Claims: sky-manifest.json.\n\n" ++
  "#[must_use]\n" ++ bandRust.print ++ "\n\n#[must_use]\n" ++ nmRust.print ++ "\n"

def skyWeslModule : String :=
  "// The Rayleigh scattering coefficient of air, K / λ⁴ (1/km, λ in µm, K = 0.00124062), per\n" ++
  "// band (rayleigh_band, λ = (415 + 30 k) / 1000) and per wavelength in nm (rayleigh_nm).\n" ++
  "// Generated from a Lean model by koukan-evident through the shared IR of evidentc; do not\n" ++
  "// edit. Claims: sky-manifest.json. WGSL only; no WESL-only syntax.\n\n" ++
  bandWgsl.print ++ "\n\n" ++ nmWgsl.print ++ "\n"

/-- `band k bits`: the model's binary32 bits (round to nearest even) of each band. -/
def skyVectorLines : List String :=
  (List.range 10).map fun k => s!"band {k} {(bandBits k).toNat}"

example := @skyPrograms_checked
example := @bandProgram_eval
example := @nmProgram_eval
example := @bandRust_evalF32
example := @bandWgsl_evalF32
example := @nmRust_evalF32
example := @nmWgsl_evalF32
example := @skyWgsl_noConstArith
example := @band_error_bound
example := @band_error_bound_tight
example := @Evidentc.Ir.F32Program.toRust_evalF32
example := @Evidentc.Ir.F32Program.toWgsl_evalF32

def skyClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Sky.bandProgram_eval, nmProgram_eval (and _evalWith for every Evidentc.Binary32Ops); skyPrograms_checked (decide)",
    "the Evidentc.Ir.F32Program programs rayleigh_band(k: u32) and rayleigh_nm(wavelength_nm: f32) return the model's f32 reading K / ((λ / 1000)²)² (λ = 415 + 30 k for the band) with one rounding per literal and per operation, on every input; under the IR's semantics that is IEEE 754 binary32 with round to nearest, ties to even (Evidentc.Binary32.rne)"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Sky.bandRust_evalF32, bandWgsl_evalF32, nmRust_evalF32, nmWgsl_evalF32, skyWgsl_noConstArith",
    "the Rust and WGSL ASTs return the f32 reading on every input for every binary32 interface (so in particular for every rounding, as long as each operation is a function of its operands), and no WGSL +, * or / is a const-expression"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes; so the proven statements about Binary32.rne apply to the generated Rust"⟩,
  ⟨"wgsl_f32_is_rne", .unknown, "WGSL § 15.7.4: + and * may round up or down, / is accurate to 2.5 ULP, literals go through AbstractFloat",
    "the WGSL code computes the binary32 round-to-nearest-even reading. Not guaranteed by the specification; see cpu_gpu_tolerance"⟩,
  ⟨"ir_printers_faithful", .assumed, "none: the evidentc printers are not proven to print text that parses back to the same AST",
    "the printed rayleigh_band and rayleigh_nm are the ASTs the proofs are about"⟩,
  ⟨"band_error_bound", .proven,
    "KoukanEvident.Sky.band_error_bound (native_decide: trusts the Lean compiler, Lean.ofReduceBool); band_error_bound_tight",
    "for k = 0 .. 9 (every band of the original), the binary32 round-to-nearest-even result is finite, positive and within 4 · 2^-24 (2.4e-7) of the real number K / λ⁴ (λ = (415 + 30 k) / 1000 µm), relative; 3 · 2^-24 does not hold for k = 8. Stated by cross-multiplication in Nat (every quantity is rational); applies to the generated Rust under rust_f32_is_rne"⟩,
  ⟨"nm_error_bound_cpu", .assumed,
    "argument, not proven: the standard model of floating point arithmetic (each correctly rounded operation and literal is x (1 + δ), |δ| ≤ u = 2^-24, when no intermediate is subnormal or overflows; true for 1 ≤ λ ≤ 10^6 nm): one literal and one division in the numerator, four divisions and three multiplications in the denominator give |result / (K / λ⁴) - 1| ≤ (1 + u)² / (1 - u)⁷ - 1 < 9.0001 u (5.4e-7). Needs a theorem relating Evidentc.Binary32.rne to ℝ (takakazu #73)",
    "for every f32 wavelength_nm in [1, 10^6], the generated rayleigh_nm in Rust is within 9.0001 · 2^-24 of K / λ⁴, relative"⟩,
  ⟨"nm_error_measured_cpu", .tested,
    "crate/tests/sky.rs (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): every f32 in [360, 830] against K / λ⁴ in f64 (the f64 reference itself is within 1e-15 relative)",
    "over all 10190849 f32 in [360, 830] nm, the generated rayleigh_nm is within 7.9534 · 2^-24 of K / λ⁴, relative, and within 6.9529 ULP of it: the measured maxima (7.9533 and 6.9528) rounded up at the fourth decimal, a margin the f64 reference (1e-15) cannot use up. Where the maxima occur and how many results are the f32 nearest to K / λ⁴ are printed, not asserted (README)"⟩,
  ⟨"rust_matches_original_debug", .tested,
    "crate/tests/sky.rs in the debug profile (cargo test, rustc 1.97.1, x86_64-unknown-linux-gnu): koukan-nature (path dependency, feature sky) Atmosphere::new(..) Debug output, field rayleigh (the private coefficients, printed with Rust's shortest round-trip formatting and parsed back)",
    "built without optimizations, the original's coefficient of every band k = 0 .. 9 (its whole input range) equals rayleigh_band(k) and rayleigh_nm(415 + 30 k) bit for bit: the original's powi(4) squares twice in f32, as the model does. The original has no per-wavelength function, so rayleigh_nm is not compared with it at other wavelengths"⟩,
  ⟨"rust_matches_original_release", .tested,
    "crate/tests/sky.rs in the release profile (cargo test --release, same toolchain), same reading of the original",
    "built with optimizations, the original's coefficient of every band k = 0 .. 9 is within 1 ULP of rayleigh_band(k). Which bands differ, and the errors of both against K / λ⁴, are printed, not asserted (README): LLVM may fold powi(x, 4) of the constant x to one rounding of x⁴ computed in f64, which the IR cannot express (no pow, no f64), and whether it does is a choice of the optimizer, so an assert of the pattern would fail on a correct compiler that folds differently. The generated code's bits are the model's in both profiles (model_matches_generated runs in both)"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/sky.rs against `lake exe generate sky-vectors` (compiled Lean evaluation of the f32 reading under Binary32.rne)",
    "the model's bits of the 10 bands equal the generated Rust's, in the release and debug profiles, which tests rust_f32_is_rne on these inputs"⟩,
  ⟨"cpu_gpu_tolerance", .assumed,
    "argument, not proven: the WGSL accuracies (§ 15.7.4: + and * rounded up or down, |δ| ≤ 2^-23; / within 2.5 ULP, |δ| ≤ 2.5 · 2^-23; a literal through AbstractFloat to one of the two nearest f32) in the same standard-model bound give a GPU relative error below (1 + 2^-23)(1 + 2.5 · 2^-23) / ((1 - 2.5 · 2^-23)⁴ (1 - 2^-23)³) - 1 < 33.0001 · 2^-24; with nm_error_bound_cpu the two results differ by less than 42.0001 · 2^-24 of the real value, and since every positive f32 y has ulp(y) > y · 2^-24, by at most 42 ULP (bit distance). Also assumes no reassociation that changes the operation count, no fusion (none applies: the only + adds exact integers), and normal intermediates. Needs takakazu #73 and a model of the WGSL accuracies",
    "for every f32 wavelength_nm in [1, 10^6] and every band k = 0 .. 9, the WGSL result on any conforming implementation is within 42 ULP (bit distance) of the generated Rust result"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs sky_on_gpu_within_tolerance (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); check.sh, the GPU sky negative control",
    "on lavapipe only, the WESL rayleigh_nm is within 42 ULP (bit distance, the tolerance of cpu_gpu_tolerance) of the generated Rust on all 10190849 f32 in [360, 830] nm, and so is rayleigh_band on k = 0 .. 9; the GPU sky negative control of check.sh, whose rayleigh_band is unchanged, also requires rayleigh_band at 0 ULP. The largest distance of rayleigh_nm is printed, not asserted (README): WGSL does not fix the rounding, so the specification justifies no tolerance below 42 ULP, and a smaller one would fail on a conforming driver"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/sky.wesl",
    "the emitted Rust compiles without warnings and the emitted WESL validates as a WGSL module with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: changing K from 0.00124062 to 0.00124063 in rayleigh_band of src/sky.rs fails exactly bands_against_original and model_vectors_equal_generated of crate/tests/sky.rs; changing one 1000. to 999. in rayleigh_nm fails exactly bands_against_original and nm_error_against_real (check.sh compares the names of the failing tests). GPU (lavapipe): changing one 1000. to 999. in rayleigh_nm of src/sky.wesl fails crate/tests/gpu.rs (beyond 42 ULP). Says nothing about other changes"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"exact_reading_is_formula", .unknown, "not stated: koukan-evident has no real-number library (no mathlib); takakazu's derive-rayleigh proves it for the same expression over ℝ",
    "read with exact real arithmetic in place of binary32, the ASTs return K / λ⁴. Only the band values are compared with K / λ⁴ (band_error_bound)"⟩
]

def skyManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "Rayleigh scattering coefficient of air K / λ⁴ (1/km, λ in µm, K = 0.00124062), from koukan-nature sky::atmosphere (rayleigh_scatter): per band λ = (415 + 30 k) / 1000, k = 0 .. 9, and per wavelength in nm; evaluated as K / ((λ_nm / 1000)²)²"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 skyClaims)]

end SkyGen

/-! ## The water surface grid -/

section WaterGen
open KoukanEvident.Water

def waterRustFn : Rust.FIndexedFnDef :=
  match (program side).toRust? fnName with
  | .ok f => f
  | .error _ => ⟨fnName, [], 0, []⟩

def waterWgslFn : Wgsl.FIndexedFnDef :=
  match (program side).toWgsl? fnName with
  | .ok f => f
  | .error _ => ⟨fnName, [], 0, []⟩

/-- Both lowerings succeed for the generated side (`side_checked`); `main` refuses to print
otherwise. -/
def waterLowered : Bool :=
  match (program side).toRust? fnName, (program side).toWgsl? fnName with
  | .ok _, .ok _ => true
  | _, _ => false

def waterRustModule : String :=
  s!"//! One step of koukan-nature's water surface grid (`water::grid::GridWater::tick`: Hugo\n" ++
  s!"//! Elias's 2-D water, C² = 1/2, the cross stencil, the damping factor on the whole new height)\n" ++
  s!"//! on {side} x {side} f32 cells stored row by row. Generated from a Lean model by koukan-evident\n" ++
  "//! through the shared IR of evidentc; do not edit. Claims: water-manifest.json.\n//!\n" ++
  "//! For every interior cell k, with around = ((now[k-1] + now[k+1]) + now[k-n]) + now[k+n]:\n" ++
  "//! before[k] = (around * 0.5 - before[k]) * keep[k], each f32 operation rounded once. The border\n" ++
  "//! cells of `before` are not written. The caller swaps `now` and `before` to take the next step,\n" ++
  "//! as the original does.\n" ++
  "//! Lean theorem KoukanEvident.Water.stepRust_next: the Rust AST of this function leaves\n" ++
  "//! KoukanEvident.Water.next in `before`, over every binary32 arithmetic; no index panics.\n\n" ++
  waterRustFn.print ++ "\n"

def waterWeslModule : String :=
  s!"// One step of koukan-nature's water surface grid (GridWater::tick: Hugo Elias's 2-D water,\n" ++
  s!"// C² = 1/2, the cross stencil, the damping factor on the whole new height) on {side} x {side} f32\n" ++
  "// cells stored row by row. Generated from a Lean model by koukan-evident through the shared IR\n" ++
  "// of evidentc; do not edit. Claims: water-manifest.json. WGSL only; no WESL-only syntax.\n//\n" ++
  "// water_tick replaces the previous heights behind `before` by the next ones, from `now` and the\n" ++
  "// per-cell factors `keep`; the border cells are not written. The three pointers must point to\n" ++
  "// different variables. Lean theorem KoukanEvident.Water.stepWgsl_next.\n\n" ++
  waterWgslFn.print ++ "\n"

/-- xorshift32, the generator of the vector inputs (also in crate/tests/water.rs). -/
def xs32 (x : BitVec 32) : BitVec 32 :=
  let x := x ^^^ (x <<< 13)
  let x := x ^^^ (x >>> 17)
  x ^^^ (x <<< 5)

/-- `count` successive states of xorshift32 after `seed`. -/
def xsWords (count : Nat) (seed : BitVec 32) : List (BitVec 32) := Id.run do
  let mut x := seed
  let mut out : Array (BitVec 32) := Array.mkEmpty count
  for _ in [0:count] do
    x := xs32 x
    out := out.push x
  return out.toList

open Binary32 in
/-- `(w >> 8) · 2^-23 - 1`, in `[-1, 1)`: exact in binary32. -/
def unitOf (w : BitVec 32) : BitVec 32 :=
  rne.sub (rne.mul (rne.ofU32 (w >>> 8)) (rne.ofDecimal 11920928955078125 23)) (rne.ofDecimal 1 0)

open Binary32 in
/-- `unitOf w` times `2^e` with `e = w % 61 - 30` read from a second word `v`. -/
def scaledOf (w v : BitVec 32) : BitVec 32 :=
  rne.mul (unitOf w) (BitVec.ofNat 32 ((127 + v.toNat % 61 - 30) * 2 ^ 23))

open Binary32 in
/-- A per-cell factor: `0`, `0.97` (koukan-nature's `DAMP`), `0.97 · 0.6` (under a leaf,
`DAMP * UNDER_PAD` in f32) or `(w >> 8) · 2^-24` in `[0, 1)`, chosen by `w % 4`. -/
def factorOf (w : BitVec 32) : BitVec 32 :=
  match w.toNat % 4 with
  | 0 => 0
  | 1 => rne.ofDecimal 97 2
  | 2 => rne.mul (rne.ofDecimal 97 2) (rne.ofDecimal 6 1)
  | _ => rne.mul (rne.ofU32 (w >>> 8)) (rne.ofDecimal 59604644775390625 24)

/-- The FNV-1a 64 hash of the little-endian bytes of the words. -/
def fnv1a (ws : List (BitVec 32)) : UInt64 := Id.run do
  let mut h : UInt64 := 0xcbf29ce484222325
  for w in ws do
    for b in [0:4] do
      h := (h ^^^ ((w.toNat >>> (8 * b)) % 256).toUInt64) * 0x100000001b3
  return h

def hex16 (h : UInt64) : String :=
  let s := String.mk (Nat.toDigits 16 h.toNat)
  String.mk (List.replicate (16 - s.length) '0') ++ s

/-- The vector inputs `(name, now, before, keep)`; crate/tests/water.rs builds the same. -/
def waterInputs : List (String × List (BitVec 32) × List (BitVec 32) × List (BitVec 32)) :=
  let N := side * side
  let damp := Binary32.rne.ofDecimal 97 2
  let zero := List.replicate N (0 : BitVec 32)
  let spike := (List.range N).map fun k => if k = (side / 2) * side + side / 2 then 0x3F800000 else 0
  [("zero", zero, zero, List.replicate N damp),
   ("spike", spike, zero, List.replicate N damp),
   ("unit", (xsWords N 1).map unitOf, (xsWords N 2).map unitOf, (xsWords N 3).map factorOf),
   ("scaled", ((xsWords N 4).zip (xsWords N 5)).map fun (w, v) => scaledOf w v,
     ((xsWords N 6).zip (xsWords N 7)).map fun (w, v) => scaledOf w v, (xsWords N 8).map factorOf)]

example := @KoukanEvident.Water.program_runWith
example := @KoukanEvident.Water.side_checked
example := @KoukanEvident.Water.stepRust_next
example := @KoukanEvident.Water.stepWgsl_next
example := @Evidentc.Ir.F32IndexedProgram.toWgsl?_noConstArith
example := @Evidentc.Ir.F32IndexedProgram.runWith_eq_run

def waterClaims : List Claim := [
  ⟨"indices_in_range", .proven,
    "Evidentc.Ir.F32IndexedProgram.runWith_eq_run, Evidentc.Ir.Expr.bound_sound, Evidentc.Ir.F32IndexedProgram.toRust?_runWith, toWgsl?_runWith; KoukanEvident.Water.side_checked (decide)",
    "every index of water_tick is below 16384: the checked lowering computes the interval [129, 16255) of the cell k = (j + 1) * 128 + (i + 1) from the loop counts, so k - 1 and k - 128 (written as wrapping sums) and k + 1 and k + 128 are in range; the Rust function never panics on an index and the WGSL function makes no out-of-bounds access"⟩,
  ⟨"program_matches_original_step", .proven, "KoukanEvident.Water.program_runWith",
    "for every side 3 ≤ n ≤ 2048 (koukan-nature's MAX_REFERENCE_N), every binary32 interface and all arrays now, before, keep of n² values, the IR program leaves now and keep unchanged and KoukanEvident.Water.next in before: at every interior cell k, (((((now[k-1] + now[k+1]) + now[k-n]) + now[k+n]) * 0.5) - before[k]) * keep[k], the expression of GridWater::tick operation for operation and in its order, each operation over that interface; at every border cell the old value of before (the original does not write the border either). The swap of now and before is the caller's, as in the original"⟩,
  ⟨"rust_ast_denotes_model", .proven, "KoukanEvident.Water.stepRust_next (Evidentc.Ir.F32IndexedProgram.toRust?_runWith)",
    "the Rust AST of water_tick, over every binary32 interface, leaves now and keep unchanged and KoukanEvident.Water.next in before, on all arrays of 16384 values; no index panics"⟩,
  ⟨"wgsl_ast_denotes_model", .proven, "KoukanEvident.Water.stepWgsl_next (Evidentc.Ir.F32IndexedProgram.toWgsl?_runWith, toWgsl?_noConstArith)",
    "the WGSL AST of water_tick does the same over every binary32 interface and for every outcome of an out-of-bounds access, and none of its +, -, * is a const-expression"⟩,
  ⟨"rust_semantics_faithful", .assumed, "Rust reference (indexing, assignment, as-casts, for loops over ranges, u32 wrapping_add and wrapping_mul, f32 arithmetic and literals)",
    "Evidentc.Rust.FIndexedFnDef.run agrees with rustc on the emitted subset; f32 +, -, * are IEEE 754 binary32 with round to nearest even and are not fused. Rust does not fix the bits of a NaN result (see nan_bits)"⟩,
  ⟨"wgsl_semantics_faithful", .assumed, "WGSL specification (§ 8.8, § 6.5.7, § 9.4.4, § 15.7.4)",
    "Evidentc.Wgsl.FIndexedFnDef.run agrees with WGSL on the emitted subset over some binary32 interface; WGSL's +, -, * are rounded up or down, subnormals may be flushed, NaN and infinities are not guaranteed, so WGSL does not fix the bits a GPU computes"⟩,
  ⟨"printers_faithful", .assumed, "none: the evidentc printers are not proven to print text that parses back to the same AST",
    "the printed water_tick (src/water.rs, src/water.wesl) is the AST the proofs are about; check.sh only compiles and validates it"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/water.rs generated_matches_model_vectors, against `lake exe generate water-vectors` (the IR program evaluated by compiled Lean in binary32 with round to nearest even)",
    "the generated Rust leaves the model's bits in before (FNV-1a 64 of all 16384 cells) on the 4 inputs zero, spike, unit (values in [-1, 1)) and scaled (2^-30 to 2^30), with the original's factors 0, 0.97, 0.97 · 0.6 and values in [0, 1)"⟩,
  ⟨"generated_follows_original", .tested,
    "crate/tests/water.rs generated_follows_original_grid (cargo test --release and debug, rustc 1.97.1, x86_64-unknown-linux-gnu): koukan-nature GridWater (original koukan sources 7f08981e, path dependency, feature water, unmodified) stepped by advance(Seconds(step)), one tick each",
    "the heights of the original equal the generated step's bit for bit at every cell after every step: GridWater::new(0.99) with two leaves and a stone, and GridWater::physical(1.0, Ripples::new(0.225), 128), 1200 steps each with drops every 37 and 41 steps (near the middle, under a leaf, on the border row): 2 × 19660800 heights, 0 mismatched"⟩,
  ⟨"generated_matches_original_copy", .tested,
    "crate/tests/water.rs generated_equals_copy_of_original: a copy of the device branch of the private GridWater::tick, same toolchain, release and debug",
    "on 1000 triples of fields (values in [-1, 1); 2^-30 to 2^30; every f32 bit pattern; special values mixed in) and 4 runs of 200 steps (58982400 cells): every result that is not NaN in both is bit for bit equal, and so is every result on the finite inputs (the first two kinds). Where both results are NaN their bits may differ (nan_bits); how many differ is printed, not asserted (README)"⟩,
  ⟨"nan_bits", .tested, "crate/tests/water.rs nan_bits_depend_on_operand_order",
    "when before[k] and keep[k] are both NaN, the copy of the original and the generated function both return a NaN. Which operand's payload each returns is printed, not asserted (README): the IR model returns one NaN, Rust does not fix the bits of a NaN result, LLVM may swap the operands of a commutative + or *, and x86 returns the first NaN operand, so an assert of the payload would fail on a correct compiler that orders the operands differently. Results that are not NaN in both do not differ (generated_matches_original_copy)"⟩,
  ⟨"cpu_gpu_agreement", .tested,
    "crate/tests/gpu.rs water_on_gpu_equals_cpu (wgpu 30.0.2, Vulkan) on Mesa lavapipe 25.2.8 (llvmpipe, LLVM 20.1.2)",
    "on lavapipe only, the WESL water_tick equals the generated Rust bit for bit on 10 triples of finite fields (zero, spike, 4 of values in [-1, 1), 4 scaled by 2^-30 to 2^30), 163840 cells; the WESL copies three 16384-value arrays into function-scope variables per invocation, which takes minutes on lavapipe"⟩,
  ⟨"stability_exact_uniform", .proven,
    "WaterEnergy.energy_step, energy_lower, energy_nonneg, energy_decay, energy_decay_sqrt (package energy/, mathlib v4.36.0, over ℝ)",
    "for the exact real-number step a = d (S b / 2 - c) on a finite set of updated cells, every other cell held at 0, with the same factor d at every updated cell: the energy E_d(a, b) = Σ a² - (d/2) Σ a (S b) + d Σ b² satisfies E_d(a, b) = d E_d(b, c) for every d, and for d = q², 0 ≤ q ≤ 1, (1 - q) Σ a² + q²(1 - q) Σ b² ≤ E_d(a, b); so for 0 ≤ d < 1, Σ u_(k+1)² ≤ d^k E_d(u_1, u_0) / (1 - √d): the field decays geometrically. The scheme is the leapfrog scheme at C² = 1/2 with the factor on the whole new height (Elias), not wave-grid's velocity damping; no condition on C² beyond C² = 1/2 is needed. Says nothing about the f32 step (f32_error), cells with different factors (stability_varying_keep) or nonzero cells that are not updated (border_values)"⟩,
  ⟨"stability_original_parameters", .assumed,
    "reading of grid.rs: courant2 = ELIAS = 0.5 (an exact f32 constant, kept by physical_with when courant = COURANT_MAX, because (1/√2)² is not 1/2 in f32); keep = DAMP = 0.97 (new) or KEEP_PER_SECOND^step (physical, step in [1e-4, 0.1]) inside the bowl",
    "the original's device step has C² = 1/2 exactly: it is not inside the strict condition C² < 1/2 of takakazu's wave-grid, whose theorems are about another damping anyway. It satisfies the condition of stability_exact_uniform (0 ≤ d < 1) for a bowl without leaves and stones and with zero border cells, whatever the time step in seconds (the step changes d, not C²). With leaves or stones the factors differ between cells (stability_varying_keep); after a drop on the border row the border cells are not zero (border_values)"⟩,
  ⟨"stability_varying_keep", .unknown,
    "none: not proven. A numerical probe (numpy, 3000 random grids of 2 × 2 to 6 × 6 cells with factors in [0, d], d ∈ {0.5, 0.97, 0.999}) found the spectral radius of the step at most √(max d) (largest 0.99950 for d = 0.999), which suggests but does not prove stability",
    "stability of the step when the factor differs between cells (the original's 0.97 · 0.6 under leaves, 0 under stones and outside the bowl)"⟩,
  ⟨"border_values", .tested,
    "crate/tests/water.rs original_border_keeps_alternating (the original GridWater, unmodified)",
    "an observation about the original, which the port reproduces: the border cells are never written, so a drop on the border row (poke at the cell (64, 0), inside the bowl) leaves a border height that alternates between the positive lift of the drop and 0 (asserted after 1200 and 1201 steps: the lift, then 0, bit for bit) and keeps feeding waves into the interior: the energy after 1200 steps is more than 10^6 times that of the same drop in the middle after 1201 steps. The heights and energies are printed (README). The stability theorems assume zero cells outside the updated set and do not cover this"⟩,
  ⟨"f32_error", .unknown, "none",
    "no bound is proven on the difference between the f32 step and the exact real-number step"⟩,
  ⟨"not_ported", .unknown, "none",
    "GridWater::tick_fine (other Courant numbers, the viscous damping, the 9-point stencil, used by the current device tiers through koukan-nature's GPU shader water.wgsl) is not ported; nor poke, advance, slopes. water_tick is generated for 128 cells a side only (program_matches_original_step holds for every side up to 2048)"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩
]

def waterManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "one step of koukan-nature water::grid::GridWater::tick (device branch: Hugo Elias's 2-D water, C^2 = 1/2, cross stencil, damping factor on the whole new height) on 128 x 128 f32 cells; border cells not written; the caller swaps now and before"),
    ("original", Json.str "original koukan sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-nature/src/water/grid.rs"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 waterClaims)]

end WaterGen

/-! ## The ink of the sumi medium -/

section SumiGen
open KoukanEvident.Sumi

def sumiRustModule : String :=
  "//! The ink of koukan-art's sumi (ink wash) medium: `paper * wash * exp(-v * K)` per channel of\n" ++
  "//! linear RGB, `K = ln(SUMI_PAPER / SUMI_INK)` (Beer–Lambert; `sumi_ink_r`, `_g`, `_b`). `exp`\n" ++
  "//! is evidentc's f32 program `Evidentc.Ir.Exp.program`. Generated from a Lean model by\n" ++
  "//! koukan-evident through the shared IR of evidentc; do not edit. Claims: sumi-manifest.json.\n\n" ++
  "\n\n".intercalate (channels.map fun c => "#[must_use]\n" ++ (rust c).print) ++ "\n"

def sumiWeslModule : String :=
  "// The ink of koukan-art's sumi (ink wash) medium: paper * wash * exp(-v * K) per channel of\n" ++
  "// linear RGB, K = ln(SUMI_PAPER / SUMI_INK) (Beer–Lambert; sumi_ink_r, _g, _b). exp is\n" ++
  "// evidentc's f32 program Evidentc.Ir.Exp.program. Generated from a Lean model by koukan-evident\n" ++
  "// through the shared IR of evidentc; do not edit. Claims: sumi-manifest.json. WGSL only; no\n" ++
  "// WESL-only syntax.\n\n" ++
  "\n\n".intercalate (channels.map fun c => (wgsl c).print) ++ "\n"

def hex32 (b : BitVec 32) : String :=
  let s := String.mk (Nat.toDigits 16 b.toNat)
  "".pushn '0' (8 - s.length) ++ s

/-- `sumi c paper wash v result`: the model's bits (`Binary32.rne`) for each channel, on 513
values of `v` spread over the bit patterns of `[0, 1]` (`i · 0x3F800000 / 512`), with the
original's paper constant of the channel and `wash` = 1 and 0.3. -/
def sumiVectorLines : List String :=
  channels.flatMap fun c =>
    let paper := Binary32.rne.ofDecimal c.paperM c.constE
    let k := Binary32.rne.ofDecimal c.kM c.kE
    [Binary32.rne.ofDecimal 1 0, Binary32.rne.ofDecimal 3 1].flatMap fun wash =>
      (List.range 513).map fun i =>
        let v : BitVec 32 := BitVec.ofNat 32 (i * 0x3F800000 / 512)
        let r := match ink Binary32.rne k paper wash v with
          | some b => hex32 b
          | none => "none"
        s!"sumi {c.suffix} {hex32 paper} {hex32 wash} {hex32 v} {r}"

example := @k_bits
example := @programs_checked
example := @program_eval
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @transmit_zero
example := @transmit_one
example := @transmit_not_monotone
example := @Evidentc.Ir.Exp.program_evalWith

def sumiClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Sumi.program_evalWith (every Evidentc.Binary32Ops), program_eval; programs_checked (decide)",
    "the Evidentc.Ir.F32Program programs sumi_ink_r, sumi_ink_g, sumi_ink_b (paper, wash, v: f32) return (paper * wash) * exp_ir((-v) * K_c), where exp_ir is evidentc's f32 program Evidentc.Ir.Exp.program (Evidentc.Ir.Exp.value) and every literal and operation is rounded once; none where exp_ir has none"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Sumi.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs return the f32 reading on every input for every binary32 interface, and no WGSL +, -, * or trunc is a const-expression"⟩,
  ⟨"k_literal", .proven,
    "KoukanEvident.Sumi.k_bits (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "the decimal literals 3.2470467, 3.1575754 and 2.8779492 round (to nearest even) to the f32 bits 0x404fcf9d, 0x404a15b7 and 0x40383052"⟩,
  ⟨"k_is_rust_ln", .tested,
    "crate/tests/sumi.rs k_is_rust_ln_of_the_quotient (rustc 1.97.1, x86_64-unknown-linux-gnu, glibc libm)",
    "those bits are Rust's f32 ln of the f32 quotients 0.90 / 0.035, 0.87 / 0.037 and 0.80 / 0.045 on this platform. The original computes log(SUMI_PAPER / SUMI_INK) in the shader, where WGSL allows 3 ULP, so its constant is implementation-dependent"⟩,
  ⟨"transmit_zero", .proven, "KoukanEvident.Sumi.transmit_zero (native_decide)",
    "under Binary32.rne, the transmittance of every channel at v = +0 and v = -0 is exactly 1.0 (no ink leaves the paper)"⟩,
  ⟨"transmit_one", .proven, "KoukanEvident.Sumi.transmit_one (native_decide); the values from KoukanEvident.Sumi.inkError",
    "under Binary32.rne, at v = 1 (the darkest ink) the transmittance of every channel is finite, positive and within 2^-24 of INK_c / PAPER_c (decimal constants of the original), relative: +0.607, -0.797 and -0.444 times 2^-24 for r, g, b. So paper * T(1) is the ink colour up to the roundings of paper and of the product"⟩,
  ⟨"transmit_not_monotone", .refuted,
    "counterexample: KoukanEvident.Sumi.transmit_not_monotone (native_decide); counts from crate/tests/sumi.rs (rustc 1.97.1, every f32 v in [0, 1])",
    "the transmittance is non-increasing in v. False: for red, v = 0x3c1d3df4 and the next f32 0x3c1d3df5 give 0x3f782534 and 0x3f782535. Over every f32 v in [0, 1], 667 (r), 787 (g) and 1124 (b) neighbours increase, each by 1 ULP (asserted); the CPU reference of the original (Rust f32::exp) had none in the recorded run (printed, not asserted: it depends on the platform's expf). Callers must not rely on monotonicity at the ULP level"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic and decimal literals are IEEE 754 binary32, round to nearest even; negation, trunc, as u32 and from_bits as in the IR)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"wgsl_f32_is_rne", .unknown, "WGSL § 15.7.4: + and * may round up or down; literals go through AbstractFloat",
    "the WGSL code computes the binary32 round-to-nearest-even reading. Not guaranteed by the specification"⟩,
  ⟨"ir_printers_faithful", .assumed, "none: the evidentc printers are not proven to print text that parses back to the same AST",
    "the printed sumi_ink_r, _g, _b are the ASTs the proofs are about"⟩,
  ⟨"error_bound_real", .assumed,
    "argument, not proven here: Binary32Real.exp_f32_error (takakazu experiments/binary32-real, mathlib; |exp_ir(x) - e^x| ≤ 6 u e^x for |x| ≤ 87) and the standard model for (-v) * K (exact negation, one rounding) with the measured |K_c - ln(PAPER_c / INK_c)| (0.121, 1.172, 0.0012 u in absolute terms, K in f32 and the logarithm of the decimals in f64): |T - e^(-v ln(PAPER/INK))| ≤ (e^(v (K u + |K - ln(P/I)|)) (1 + 6u) - 1) e^(-v ln(P/I)), below 9.37 u (r), 10.33 u (g), 8.88 u (b) relative for v in [0, 1]. Needs composition of error bounds (takakazu #86) and a real-number reading in this project (GAPS.md 18)",
    "for every f32 v in [0, 1], the generated transmittance in Rust is within 10.33 · 2^-24 of the real Beer–Lambert value exp(-v ln(PAPER_c / INK_c)), relative"⟩,
  ⟨"error_measured_cpu", .tested,
    "crate/tests/sumi.rs transmittance_every_v_in_unit_interval (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): every f32 v in [0, 1] (1065353217 values) per channel, paper = wash = 1, against exp(-v ln(PAPER/INK)) in f64",
    "the generated transmittance is within 3.3644 u (r), 4.4392 u (g), 3.3352 u (b) of the real value, relative: the measured maxima (3.3643, 4.4391, 3.3351) rounded up at the fourth decimal, a margin the f64 reference (1e-15) cannot use up. Every generated transmittance is in (0, 1]. The errors of the original's CPU reference and how often each result is the nearest f32 are printed, not asserted (README)"⟩,
  ⟨"rust_matches_original_cpu", .tested,
    "crate/tests/sumi.rs (same toolchain): transmittance over every f32 v in [0, 1]; the whole line on 10^7 random (paper, wash, v) in [0, 1]^3 per channel (xorshift64*); CPU reference of the original: paper * wash * (-v * (P / I).ln()).exp() in Rust f32",
    "the transmittance of the generated code and of the original are at most 1 ULP apart on every v; the whole line on the random inputs at most 2 ULP. How many results differ is printed, not asserted (README): the original's reference calls the platform's expf and logf, so the count is a property of the libm"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/sumi.rs against `lake exe generate sumi-vectors` (compiled Lean evaluation under Binary32.rne): 3 channels × 2 wash values × 513 v spread over the bit patterns of [0, 1]",
    "the model's bits equal the generated Rust's on these 3078 inputs, which tests rust_f32_is_rne there"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs sumi_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: every 256th f32 bit pattern v in [0, 1] and 1.0 with paper = wash = 1 (4161537), and 2^20 random (paper, wash, v) in [0, 1]^3",
    "on lavapipe only, the WESL sumi_ink_r, _g, _b equal the generated Rust bit for bit on all 15630339 results"⟩,
  ⟨"original_gpu_measured", .refuted,
    "an observation, printed and not asserted: crate/tests/gpu.rs sumi_on_gpu, same run, the original line (crate/tests/sumi_original.wgsl, a verbatim copy in a function) on lavapipe against its CPU reference (Rust f32 exp and ln); the numbers of the recorded run are in README",
    "the original line returns the bits of its CPU reference on lavapipe. False in the recorded run: most of the 15630339 results differ. Not asserted, because WGSL leaves exp and log to the implementation within a few ULP: a conforming driver whose exp and log happen to round like the CPU's would fail an assert of a difference, and one with other roundings an assert of the recorded counts or distances. So the original's bits depend on the GPU's exp and log, while the generated code's GPU bits are asserted equal to its Rust on lavapipe (cpu_gpu_measured)"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/sumi.wesl and on crate/tests/sumi_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original line validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: changing K of sumi_ink_r from 3.2470467 to 3.2470472, or (-v) to (v) in sumi_ink_b, fails crate/tests/sumi.rs. GPU (lavapipe): changing K of sumi_ink_g from 3.1575754 to 3.1575760 in src/sumi.wesl makes sumi_on_gpu report mismatches. Says nothing about other changes"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"rest_of_sumi", .unknown, "not ported: needs f32 comparisons, vectors, textures and more (README, GAPS.md 24 to 28)",
    "anything about the rest of fs_sumi (the ink density v, the wash, the paper fibre, the seal)"⟩
]

def sumiManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "the ink of koukan-art's sumi medium (fs_sumi): color = paper * wash * exp(-v * log(SUMI_PAPER / SUMI_INK)) per channel of linear RGB (Beer–Lambert), SUMI_PAPER = (0.90, 0.87, 0.80), SUMI_INK = (0.035, 0.037, 0.045); exp is evidentc's f32 program Evidentc.Ir.Exp.program and the constant log is a literal"),
    ("original", Json.str "original koukan sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-art/shaders/sumi.wgsl (line 470)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 sumiClaims)]

end SumiGen

/-! ## The colour and noise helpers of the painting-style shaders -/

section ColorGen
open KoukanEvident.Color

def colorRustModule : String :=
  "//! The colour and noise helpers of koukan-art's painting-style shaders (`color.wgsl`): OKLab\n" ++
  "//! (`oklab_l`, `_a`, `_b`; `from_oklab_r`, `_g`, `_b`, one function per component), `luma`,\n" ++
  "//! `hash21` and `value_noise`, and the cube root that `oklab` inlines (`oklab_cbrt`, for its\n" ++
  "//! tests). Generated from a Lean model by koukan-evident through the shared IR of evidentc; do\n" ++
  "//! not edit. Claims: color-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def colorWeslModule : String :=
  "// The colour and noise helpers of koukan-art's painting-style shaders (color.wgsl): OKLab\n" ++
  "// (oklab_l, _a, _b; from_oklab_r, _g, _b, one function per component), luma, hash21 and\n" ++
  "// value_noise, and the cube root that oklab inlines (oklab_cbrt, for its tests). Generated from\n" ++
  "// a Lean model by koukan-evident through the shared IR of evidentc; do not edit. Claims:\n" ++
  "// color-manifest.json. WGSL only; no WESL-only syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- `k / 2^s` as `f32` bits (exact for the small values used here), negated if `neg`. -/
def colorArg (k s : Nat) (neg : Bool := false) : BitVec 32 :=
  let b := Binary32.rne.div (Binary32.rne.ofDecimal k 0) (Binary32.rne.ofDecimal (2 ^ s) 0)
  if neg then b ^^^ 0x80000000 else b

/-- `i / 2^s - c` for `i` from `0`, as `f32` bits. -/
def colorGrid (n s c : Nat) : List (BitVec 32) :=
  (List.range n).map fun i =>
    if i ≥ c * 2 ^ s then colorArg (i - c * 2 ^ s) s else colorArg (c * 2 ^ s - i) s true

/-- Positive `f32` bit patterns for the cube root: every 2^23-th pattern up to +∞ (exclusive),
patterns of an LCG, and the edges `±0`, `-1`, `+∞`, the smallest subnormal and the largest
finite value. -/
def cbrtArgs : List (BitVec 32) :=
  let step := (List.range 255).map fun i => BitVec.ofNat 32 (i * 2 ^ 23 + 12345)
  let lcg := (List.range 600).map fun i => BitVec.ofNat 32 ((i * 1103515245 + 12345) * 2654435761 % 0x7F800000)
  [0, 0x80000000, 0xBF800000, 0x7F800000, 1, 0x7F7FFFFF] ++ step ++ lcg

/-- `color <function> <arguments> <result>` in hex bits: the model's results under
`Binary32.rne` on grids of each function (see `crate/tests/color.rs`). -/
def colorVectorLines : List String :=
  let unit := colorGrid 9 3 0
  let lab := colorGrid 9 4 0
  let ab := colorGrid 9 4 0 |>.map (fun b => Binary32.rne.sub b (Binary32.rne.ofDecimal 25 2))
  let p := colorGrid 33 1 8
  let line (n : String) (args : List (BitVec 32)) (r : BitVec 32) : String :=
    s!"color {n} {" ".intercalate (args.map hex32)} {hex32 r}"
  let rgb := unit.flatMap fun r => unit.flatMap fun g => unit.map fun b => (r, g, b)
  let labs := lab.flatMap fun l => ab.flatMap fun a => ab.map fun b => (l, a, b)
  let pts := p.flatMap fun x => p.map fun y => (x, y)
  rgb.flatMap (fun (r, g, b) =>
    [line "oklab_l" [r, g, b] (oklabL Binary32.rne r g b),
     line "oklab_a" [r, g, b] (oklabA Binary32.rne r g b),
     line "oklab_b" [r, g, b] (oklabB Binary32.rne r g b),
     line "luma" [r, g, b] (lumaR Binary32.rne r g b)]) ++
  labs.flatMap (fun (l, a, b) =>
    [line "from_oklab_r" [l, a, b] (fromOklabR Binary32.rne l a b),
     line "from_oklab_g" [l, a, b] (fromOklabG Binary32.rne l a b),
     line "from_oklab_b" [l, a, b] (fromOklabB Binary32.rne l a b)]) ++
  pts.flatMap (fun (x, y) =>
    [line "hash21" [x, y] (hashR Binary32.rne x y),
     line "value_noise" [x, y] (noiseR Binary32.rne x y)]) ++
  cbrtArgs.map (fun x => line "oklab_cbrt" [x] (cbrtR Binary32.rne x))

example := @programs_checked
example := @oklabLProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @fromOklab_not_negative
example := @cbrt_of_not_pos
example := @cbrt_powers_of_eight
example := @cbrt_cubes
example := @stage_literals
example := @luma_white
example := @oklab_white
example := @black
example := @noise_at_lattice

def colorClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Color.oklabLProgram_evalWith, oklabAProgram_evalWith, oklabBProgram_evalWith, fromOklabRProgram_evalWith, fromOklabGProgram_evalWith, fromOklabBProgram_evalWith, lumaProgram_evalWith, hashProgram_evalWith, noiseProgram_evalWith, cbrtProgram_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the ten Evidentc.Ir.F32Program programs return the f32 readings oklabL, oklabA, oklabB, fromOklabR, fromOklabG, fromOklabB, lumaR, hashR, noiseR and cbrtR of KoukanEvident.Color on every input, with one rounding per literal and operation: dot left to right, max(x, 0) as (x < 0) ? 0 : x, floor as the IR's floor, fract(x) = x - floor(x), mix(a, b, t) = a * (1 - t) + b * t, and the cube root cbrtR in place of pow(x, 1/3)"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Color.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the ten functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or trunc of them is a const-expression"⟩,
  ⟨"negative_literals_rewritten", .assumed,
    "argument, not proven: round to nearest even is symmetric, so x * (-k) = -(x * k), a + (-p) = a - p and (-p) + (-q) = -(p + q) in value",
    "the original's dot products with negative coefficients (oklab rows 1 to 3, from_oklab rows 1 to 3) equal the generated subtractions under Binary32.rne except, possibly, in the sign of a zero result. Tested: from_oklab bit for bit on the Lab grid below, and oklab bit for bit once the original reading's cube root line is replaced by the generated cube root (oklab_rewrite_cpu)"⟩,
  ⟨"from_oklab_not_negative", .proven, "KoukanEvident.Color.fromOklab_not_negative (through maxZero_not_lt, rne_zero_not_lt; no Lean.ofReduceBool)",
    "under Binary32.rne, no component of from_oklab is below 0 on any input (a component may be -0 or a NaN)"⟩,
  ⟨"cbrt_nonpositive", .proven, "KoukanEvident.Color.cbrt_of_not_pos (every Evidentc.Binary32Ops)",
    "the cube root is +0 wherever 0 < x is false: x <= 0 and NaN. The original computes pow(max(x, 0), 1/3), whose value on NaN is implementation-defined"⟩,
  ⟨"cbrt_exact_points", .proven,
    "KoukanEvident.Color.cbrt_powers_of_eight, cbrt_cubes, stage_literals (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "under Binary32.rne, the cube root of 2^(3k) is exactly 2^k for every f32 power of eight (3k from -147 to 126, subnormals included), and the cube root of n^3 is exactly n for every integer 0 <= n < 256; the literals of the scaling stages are the f32 powers of two they stand for"⟩,
  ⟨"white_and_black", .proven, "KoukanEvident.Color.luma_white, oklab_white, black (native_decide)",
    "under Binary32.rne: luma(1, 1, 1) = 1.0; oklab(1, 1, 1) = (1.0, +0, 2^-24); from_oklab(1.0, +0, 2^-24) = (1.0, 1.0 + 2^-23, 1.0 - 7 * 2^-24); oklab, from_oklab and luma of (0, 0, 0) are +0"⟩,
  ⟨"noise_at_lattice", .proven, "KoukanEvident.Color.noise_at_lattice (native_decide)",
    "under Binary32.rne, value_noise(i, j) = hash21(i, j) for every integer i, j in [-16, 16] (1089 points)"⟩,
  ⟨"cbrt_error_measured", .tested,
    "crate/tests/color.rs cbrt_every_f32 (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): every f32 bit pattern; on the 2139095039 finite x > 0 against f64::cbrt",
    "the generated cube root is within 0.951 ULP of the real cube root on every finite x > 0 (an approximation, not exact); every x <= 0 and NaN gives +0; cbrt(+inf) is NaN, while the original's reading gives +inf. The measured maximum, the share of nearest results and the comparison with the original's powf are measurements in README.md, not claims"⟩,
  ⟨"oklab_measured_cpu", .tested,
    "crate/tests/color.rs oklab_on_srgb_grid (same toolchain): the sRGB grid k / 255 per channel (16777216 colours) against the CPU reading of the original (crate/tests/common/color_reading.rs: dot left to right, pow as Rust powf) and against the real-number OKLab in f64",
    "every component of the generated oklab is within 3.9e-7 of the original reading and within 4.8e-7 of the real numbers, and from_oklab(oklab(c)) is within 3.0e-6 of c. The per-component maxima, and that the original reading is slightly closer to the real numbers on this grid, are measurements in README.md, not claims"⟩,
  ⟨"oklab_rewrite_cpu", .tested,
    "crate/tests/color.rs oklab_rewrite_on_srgb_grid (same toolchain): the sRGB grid k / 255 against oklab_with(c, oklab_cbrt) of crate/tests/common/color_reading.rs",
    "the generated oklab equals the original's CPU reading with its cube root line replaced by the generated cube root, bit for bit, on every colour and component (asserted): writing the negative coefficients as subtractions changes no bit there"⟩,
  ⟨"from_oklab_measured_cpu", .tested,
    "crate/tests/color.rs from_oklab_on_lab_grid: L in [0, 1], a in [-0.24, 0.28], b in [-0.32, 0.20], 256 values each (16777216 points)",
    "generated equals the original reading bit for bit on every point and component (so no zero of a different sign), and every component is within 2.8e-6 of the real numbers"⟩,
  ⟨"luma_measured_cpu", .tested, "crate/tests/color.rs luma_on_srgb_grid: the sRGB grid",
    "generated equals the original reading bit for bit on all 16777216 colours, and is within 9.8e-8 of the real number"⟩,
  ⟨"noise_measured_cpu", .tested,
    "crate/tests/color.rs hash_and_noise_on_grid (the points (i / 8, j / 8), i, j in -4096 .. 4095: 67108864 points) and noise_every_x (value_noise(x, 0.5) for every f32 bit pattern x)",
    "hash21 and value_noise equal the original reading (fract as x - floor(x), mix by its WGSL definition) bit for bit on every grid point, and every result is in [0, 1]; value_noise(x, 0.5) equals it on every x, NaN where the original is NaN"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/color.rs model_vectors_equal_generated against `lake exe generate color-vectors` (compiled Lean evaluation under Binary32.rne): 8142 inputs over the ten functions",
    "the model's bits equal the generated Rust's on these inputs (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic and decimal literals are IEEE 754 binary32, round to nearest even; floor, trunc and < as in the IR)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"wgsl_evaluates_as_written", .refuted,
    "crate/tests/gpu.rs color_on_gpu on Mesa lavapipe (below), with wgsl_evalF32, rust_evalF32 and rust_f32_is_rne",
    "lavapipe evaluates the generated WGSL as written, with round to nearest even. False: from_oklab on the GPU differs from the generated Rust on 34 to 40% of the Lab points, while the two ASTs have one value under Binary32.rne. The WGSL theorems above describe the AST, not what this driver computes. The cause in GAPS.md 33 (products with a literal reassociated as (r * (r * k)) * r) is an observation from an experiment that is not in this repository"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs color_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: the sRGB grid k / 127 (2097152 colours), the Lab box at 128 values per axis (2097152), the points (i / 8, j / 8) for i, j in -1024 .. 1023 (4194304), every 256th f32 bit pattern below +inf with -0, -1, +inf, NaN (8355844)",
    "generated WESL against generated Rust on lavapipe: hash21, value_noise and luma bit for bit; oklab within 2.4e-7 and from_oklab within 9.6e-7 per component; the cube root within 1 ULP with the same sign. The counts of differing results, and the original on lavapipe, are measurements in README.md, not claims"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/color.wesl and on crate/tests/color_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: changing 2.4285922050 to 2.4285932050 in oklab_a fails oklab_on_srgb_grid; floor to trunc in the first fract of hash21 fails hash_and_noise_on_grid; the scale 4 to 3 of the last but one down stage of oklab_cbrt fails cbrt_every_f32; regrouping (l a + m b) - s c as l a + (m b - s c) in oklab_l fails oklab_rewrite_on_srgb_grid (and passes oklab_on_srgb_grid). GPU (lavapipe): 33.33 to 33.34 in hash21 makes color_on_gpu report mismatches in hash21 and none in value_noise; 0.7936177850 to 0.7936187850 in oklab_l makes it fail on oklab_l alone; returning 0 - c in oklab_cbrt (a sign flip) makes it fail on oklab_cbrt alone. Says nothing about other changes"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"not_ported", .unknown, "not ported", "the original returns vec3 and takes vec2 and vec3; the generated functions take and return scalars, one function per component, and recompute the shared parts (GAPS.md 31)"⟩
]

def colorManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "the colour and noise helpers of koukan-art's painting-style shaders (color.wgsl): oklab and from_oklab (OKLab, Björn Ottosson 2020; one function per component), luma (Rec. 709), hash21 and value_noise, over f32 with one rounding per literal and operation; dot left to right, mix as a * (1 - t) + b * t, fract(x) = x - floor(x), and pow(x, 1/3) replaced by a cube root from exact scaling, a cubic and Newton steps (KoukanEvident.Color.cbrtR)"),
    ("original", Json.str "original koukan-art sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-art/shaders/color.wgsl (all five functions; a hand copy is crate/tests/color_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 colorClaims)]

end ColorGen

/-! ## The width shape of one brush stroke -/

section BrushGen
open KoukanEvident.Brush

def brushRustModule : String :=
  "//! The width shape of one brush stroke of koukan-art's painting-style shaders (`brush.wgsl`):\n" ++
  "//! `cv_stroke_lift` and `cv_stroke_width`. Generated from a Lean model by koukan-evident through\n" ++
  "//! the shared IR of evidentc; do not edit. Claims: brush-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def brushWeslModule : String :=
  "// The width shape of one brush stroke of koukan-art's painting-style shaders (brush.wgsl):\n" ++
  "// cv_stroke_lift and cv_stroke_width. Generated from a Lean model by koukan-evident through the\n" ++
  "// shared IR of evidentc; do not edit. Claims: brush-manifest.json. WGSL only; no WESL-only\n" ++
  "// syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- `brush <function> <arguments> <result>` in hex bits: the model's results under
`Binary32.rne` (`liftR`, `widthR`) on grids (see `crate/tests/brush.rs`). -/
def brushVectorLines : List String :=
  let line (n : String) (args : List (BitVec 32)) (r : BitVec 32) : String :=
    s!"brush {n} {" ".intercalate (args.map hex32)} {hex32 r}"
  let speeds := (List.range 33).map fun i => colorArg i 5
  let ts := (List.range 25).map fun i => if i ≥ 12 then colorArg (i - 12) 3 else colorArg (12 - i) 3 true
  let sp := (List.range 5).map fun i => colorArg i 2
  let wides := [colorArg 0 0, colorArg 1 3, colorArg 1 0, colorArg 4 0]
  let halves := [colorArg 0 0, colorArg 1 10, colorArg 1 0, colorArg 8 0]
  let edges : List (BitVec 32) := [0x80000000, 0x7F800000, 0xFF800000, 0x7FC00000]
  (speeds ++ edges).map (fun s => line "cv_stroke_lift" [s] (liftR Binary32.rne s)) ++
  (ts ++ edges).flatMap fun t => sp.flatMap fun s => wides.flatMap fun w => halves.map fun h =>
    line "cv_stroke_width" [t, s, w, h] (widthR Binary32.rne t s w h)

example := @programs_checked
example := @liftProgram_evalWith
example := @widthProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @clamp01_cases
example := @lift_ends
example := @width_at_entry

def brushClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Brush.liftProgram_evalWith, widthProgram_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the Evidentc.Ir.F32Program programs cv_stroke_lift and cv_stroke_width return the f32 readings liftR and widthR of KoukanEvident.Brush on every input, with one rounding per literal and operation: mix(a, b, t) = a * (1 - t) + b * t, smoothstep(lo, hi, x) = (u * u) * (3 - 2 * u) with u = clamp((x - lo) / (hi - lo), 0, 1), clamp and max by their WGSL definitions with <, t - (-1) as t + 1, (-0.6) - (-1) as 1 - 0.6, and pow(w, 2.0) as w * w"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Brush.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the two functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"clamp_cases", .proven, "KoukanEvident.Brush.clamp01_cases (every Evidentc.Binary32Ops)",
    "each clamp of cv_stroke_width returns 1, 0, or its argument when that is neither above 1 nor below 0 by the interface's <"⟩,
  ⟨"lift_ends", .proven, "KoukanEvident.Brush.lift_ends (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "under Binary32.rne, cv_stroke_lift(0) is the f32 0.5 and cv_stroke_lift(1) the f32 0.05"⟩,
  ⟨"width_at_entry", .proven, "KoukanEvident.Brush.width_at_entry (native_decide)",
    "under Binary32.rne, cv_stroke_width(-1, speed, wide, half_len) = 0x3F25E355 (about 0.648, the f32 product 1.08 * 0.6) for speed in {0, 1/8, ..., 1} and wide, half_len in {1/8, ..., 4} (9216 points)"⟩,
  ⟨"negated_operands_rewritten", .assumed,
    "argument, not proven: IEEE 754 defines a - b as a + (-b), and Rust and WGSL read the literal -c as the negated f32 of c",
    "t - (-1.0) equals t + 1.0 and (-0.6) - (-1.0) equals 1.0 - 0.6 under round to nearest even, bit for bit. Tested through cv_stroke_width against the reading of the original (width_rewrite_cpu)"⟩,
  ⟨"pow_two_as_square", .assumed,
    "a modelling choice, not a claim about the original: WGSL bounds pow(x, y) only through exp2(y * log2(x)); the IR has no real power (GAPS.md 30)",
    "the generated code computes pow(w, 2.0) as the correctly rounded w * w; the original's pow is whatever the target's pow gives"⟩,
  ⟨"width_rewrite_cpu", .tested, "crate/tests/brush.rs width_rewrite_matches_reading (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): the grid of the test and 10^7 random inputs (xorshift64*) and every f32 bit pattern t with (speed, wide, half_len) = (0.5, 1, 2)",
    "cv_stroke_lift and cv_stroke_width equal the CPU reading of the original (crate/tests/common/brush_reading.rs) with pow(w, 2.0) read as w * w, bit for bit on every input (NaN: both NaN)"⟩,
  ⟨"width_measured_cpu", .tested, "crate/tests/brush.rs width_matches_original_reading (same toolchain; the grid of the test and 10^7 random inputs; and every f32 w in [0, 1] for powf(w, 2) against w * w)",
    "cv_stroke_width equals the CPU reading of the original with pow as Rust's powf bit for bit on these inputs (the test asserts at most MAX_POWF_ULP = 0 ULP), and powf(w, 2) equals w * w on every f32 w in [0, 1] (asserted). Both are properties of this libm's powf, not of the WGSL pow"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/brush.rs model_vectors_equal_generated against `lake exe generate brush-vectors` (compiled Lean evaluation under Binary32.rne)",
    "the model's bits equal the generated Rust's on these inputs (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, sqrt and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs brush_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: t in [-1.5, 1.5] by 1/64 x speed in {0, 1/8, ..., 1} x 5 widths x 5 half lengths (43,425), 2^20 random (t, speed, wide, half_len) in [-1.5, 1.5) x [0, 1) x [0, 4)^2, and every 1024th f32 bit pattern of t with (speed, wide, half_len) = (0.5, 1, 2): 5,286,305 inputs",
    "the generated WESL equals the generated Rust bit for bit for both functions on every one of these inputs (NaN: both NaN; the test asserts 0 ULP). Printed, not asserted: the hand copy of the original on lavapipe differs from its CPU reading (pow as Rust powf) on 316,991 results of cv_stroke_lift (at most 6 ULP) and 143,107 of cv_stroke_width, 16,382 of them a NaN t, where lavapipe gives 0.648 and the CPU reading NaN"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/brush.wesl and on crate/tests/brush_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files", "CPU: 0.08 -> 0.09 in cv_stroke_width of src/brush.rs fails exactly model_vectors_equal_generated, width_matches_original_reading and width_rewrite_matches_reading; 0.05 -> 0.06 in cv_stroke_lift fails exactly model_vectors_equal_generated and width_rewrite_matches_reading. GPU: 0.08 -> 0.09 in cv_stroke_width of src/brush.wesl fails brush_on_gpu naming cv_stroke_width alone, with no mismatch in cv_stroke_lift"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩
]

def brushManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "the width shape of one brush stroke of koukan-art's painting-style shaders (brush.wgsl): cv_stroke_lift(speed) = mix(0.5, 0.05, speed) and cv_stroke_width(t, speed, wide, half_len), over f32 with one rounding per literal and operation; mix, smoothstep, clamp and max by their WGSL definitions, and pow(w, 2.0) as w * w"),
    ("original", Json.str "original koukan-art sources, koukan-art/shaders/brush.wgsl (git blob bb3bef853ab110349114935d0cd362b42cf100f5; both functions; a hand copy is crate/tests/brush_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 brushClaims)]

end BrushGen

/-! ## Colour grading: white balance and vignette parameters -/

section GradingGen
open KoukanEvident.Grading

def gradingRustModule : String :=
  "//! Colour grading of koukan-art (`grading.rs`, derived from Google Filament 1.77, Apache License\n" ++
  "//! 2.0): the white balance matrices `grading_in`, `grading_out` and `white_balance`, one function\n" ++
  "//! per entry (`_ij`: row i, column j), and the vignette parameters `vignette_mid_point`,\n" ++
  "//! `vignette_radius` and `vignette_aspect`. Generated from a Lean model by koukan-evident through\n" ++
  "//! the shared IR of evidentc; do not edit. Claims: grading-manifest.json.\n//!\n" ++
  "//! Derived from Filament (filament/src/details/ColorGrading.cpp and ColorSpaceUtils.h, Copyright\n" ++
  "//! (C) 2020 The Android Open Source Project; PostProcessManager.cpp, Copyright (C) 2016 The\n" ++
  "//! Android Open Source Project; shaders/src/inline_vignette.fs), licensed under the Apache\n" ++
  "//! License, Version 2.0\n" ++
  "//! (crates/original/koukan-art/LICENSE-Apache-2.0). Changed: ported to f32 programs, one\n" ++
  "//! function per matrix entry and vignette parameter.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def gradingWeslModule : String :=
  "// Colour grading of koukan-art (grading.rs, derived from Google Filament 1.77, Apache License\n" ++
  "// 2.0): the white balance matrices grading_in, grading_out and white_balance, one function per\n" ++
  "// entry (_ij: row i, column j), and the vignette parameters vignette_mid_point, vignette_radius\n" ++
  "// and vignette_aspect. Generated from a Lean model by koukan-evident through the shared IR of\n" ++
  "// evidentc; do not edit. Claims: grading-manifest.json. WGSL only; no WESL-only syntax.\n//\n" ++
  "// Derived from Filament (filament/src/details/ColorGrading.cpp and ColorSpaceUtils.h, Copyright\n" ++
  "// (C) 2020 The Android Open Source Project; PostProcessManager.cpp, Copyright (C) 2016 The\n" ++
  "// Android Open Source Project; shaders/src/inline_vignette.fs), licensed under the Apache\n" ++
  "// License, Version 2.0\n" ++
  "// (crates/original/koukan-art/LICENSE-Apache-2.0). Changed: ported to f32 programs, one\n" ++
  "// function per matrix entry and vignette parameter.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- `grading <function> <arguments> <result>` in hex bits: the programs evaluated under
`Binary32.rne` (equal to the readings by the `_evalWith` theorems), on grids (see
`crate/tests/grading.rs`). The `u32` arguments of `vignette_aspect` are hex words too. -/
def gradingVectorLines : List String :=
  let line (n : String) (args : List (BitVec 32)) (r : Option (BitVec 32)) : String :=
    s!"grading {n} {" ".intercalate (args.map hex32)} {match r with | some b => hex32 b | none => "none"}"
  let ts := (List.range 49).map (fun i => if i ≥ 24 then colorArg (i - 24) 4 else colorArg (24 - i) 4 true) ++
    [0x80000000, 0x7F800000, 0xFF800000, 0x7FC00000]
  let ij := (List.range 3).flatMap fun i => (List.range 3).map fun j => (i, j)
  let q := (List.range 5).map fun i => colorArg i 2
  let sizes : List (BitVec 32 × BitVec 32) := [(0, 0), (1, 0), (1920, 1080), (1080, 2400), (4096, 1)]
  let ev (p : Evidentc.Ir.F32Program) (args : List (BitVec 32 ⊕ BitVec 32)) := p.evalWith Binary32.rne args
  ts.flatMap (fun t => ij.flatMap fun (i, j) =>
    [line s!"grading_in_{i}{j}" [t] (ev (gradingInProgram i j) [.inr t]),
     line s!"white_balance_{i}{j}" [t] (ev (whiteBalanceProgram i j) [.inr t])]) ++
  ij.map (fun (i, j) => line s!"grading_out_{i}{j}" [] (ev (gradingOutProgram i j) [])) ++
  q.flatMap (fun m => q.flatMap fun r => q.map fun f =>
    line "vignette_mid_point" [m, r, f] (ev vMidProgram [.inr m, .inr r, .inr f])) ++
  q.flatMap (fun r => q.map fun f => line "vignette_radius" [r, f] (ev vRadiusProgram [.inr r, .inr f])) ++
  q.flatMap (fun r => sizes.map fun (w, h) =>
    line "vignette_aspect" [r, w, h] (ev vAspectProgram [.inr r, .inl w, .inl h]))

example := @programs_checked
example := @gradingInProgram_evalWith
example := @gradingOutProgram_evalWith
example := @whiteBalanceProgram_evalWith
example := @vMidProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @gradingK_of_unordered
example := @gradingIn_unordered
example := @neg_literals_exact

def gradingClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Grading.gradingInProgram_evalWith, gradingOutProgram_evalWith, whiteBalanceProgram_evalWith (rfl per entry), vMidProgram_evalWith, vRadiusProgram_evalWith, vAspectProgram_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the 30 Evidentc.Ir.F32Program programs return the entries of the f32 readings gradingIn, gradingOut, whiteBalance, vMid, vRadius and vAspect of KoukanEvident.Grading on every input, with one rounding per literal and operation in glam 0.33's order (Mat3 * Vec3 as (c0 x + c1 y) + c2 z over the columns, Mat3 * Mat3 per column, the literal zeros of from_diagonal multiplied), a negative literal -c as the negation of c, f32::max and f32::min of a value and a literal as one comparison that returns the literal on a NaN, f32::clamp(-1, 1) as FExpr.clamp, and height.max(1) as a u32 select"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Grading.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the 30 functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"neg_literals_exact", .proven, "KoukanEvident.Grading.neg_literals_exact (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "under Binary32.rne, 0 - c is the sign flip of the f32 of c for every negative literal -c of the six matrices: the value Rust gives -c, and the value of the IR's negation of c that the programs use"⟩,
  ⟨"unordered_temperature", .proven,
    "KoukanEvident.Grading.gradingK_of_unordered (every Evidentc.Binary32Ops with 0 < 0 false), gradingIn_of_above, gradingIn_of_below; gradingIn_unordered (Binary32.rne, comparisons by decide)",
    "grading_in depends on the clamped temperature k only through k.max(0) and k.min(0); every k neither above nor below 0 gives the matrix of +0, so under Binary32.rne grading_in of a NaN (0x7FC00000, 0xFFC00000, 0x7F800001, 0xFF800001) and of -0 is grading_in(+0); above 1 it is grading_in(1), below -1 grading_in(-1)"⟩,
  ⟨"white_balance_zero", .proven, "KoukanEvident.Grading.white_balance_zero (native_decide)",
    "under Binary32.rne, white_balance(0) is not the identity: its diagonal is 0x3f800514, 0x3f7ff7d4, 0x3f8011b2 (1 + 1.55e-4, 1 - 5.2e-7, 1 + 5.4e-4) and its largest off-diagonal entry 0x39c78f30 (3.8e-4). The f32 roundings of the original, which the generated code keeps (white_balance_cpu), and the chromaticity x = D65_X through the D-series curve, which does not give the y of D65 exactly, both contribute; how much each does is not measured"⟩,
  ⟨"glam_order", .assumed,
    "glam 0.33.0 and 0.33.12 source (src/f32/mat3.rs mul_vec3, Mul for Mat3, from_diagonal; src/f32/vec3.rs Div, Mul<f32>, Add), read by hand; the version of glam the original builds with is not recorded here",
    "the original computes its matrices in the order described in ir_programs_denote_f32_reading, without fused multiply-add"⟩,
  ⟨"white_balance_cpu", .tested, "crate/tests/grading.rs matrices_against_original (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu), against the copy of the original compiled on the glam stand-in crate/tests/common/glam_shim.rs: every 16th f32 bit pattern in [-1, 1] (both signs), every 2^16-th bit pattern of all 2^32 and the edges (133,234,698 temperatures)",
    "the 9 entries of grading_in and of white_balance equal the original bit for bit on every one of these temperatures (NaN: both NaN), and the 9 of grading_out equal the original too; grading_in of each of the 257 NaN temperatures among them equals grading_in(+0) bit for bit (asserted). That the stand-in computes as glam does is glam_order"⟩,
  ⟨"vignette_cpu", .tested, "crate/tests/grading.rs vignette_against_original (same toolchain and stand-in): (mid_point, roundness, feather) in {-0.5, 0, 0.25, 0.5, 0.75, 1, 1.5, NaN}^3 with 8 sizes including 0 and u32::MAX, and 10^7 random inputs (xorshift64*) in [-0.5, 1.5)^3 with sizes below 2^14 (10,004,096 inputs)", "vignette_mid_point, vignette_radius and vignette_aspect equal x, y and z of the original vignette_parameters bit for bit on these inputs (NaN: both NaN)"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/grading.rs model_vectors_equal_generated against `lake exe generate grading-vectors` (compiled Lean evaluation of the programs under Binary32.rne)",
    "the model's bits equal the generated Rust's on these inputs (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, negation, sqrt, as f32 from u32 and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs grading_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: every 4096th f32 bit pattern in [-1, 1] (both signs), every 2^20-th bit pattern and the edges (524,295 temperatures); 2^20 random (mid_point, roundness, feather) in [-0.5, 1.5)^3 with width and height below 2^14",
    "grading_out, vignette_mid_point and vignette_radius equal the generated Rust bit for bit; the entries of grading_in and white_balance are within 1.7e-6 absolute and vignette_aspect within 2.0e-3 absolute (the measured maxima rounded up, asserted), with no mismatch in grading_out: a measurement on these inputs, not a bound. Where lavapipe departs from one rounding per operation is not isolated (fused multiply-add or reassociation of a sum of products). Printed, not asserted: the entries of grading_in and white_balance differ on up to 99% of the temperatures, by at most 1.606e-6 absolute (some entries near 0 change sign); vignette_aspect differs on 118,378 of the 2^20 inputs, by at most 1.953e-3 absolute (one ULP of 16384)"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/grading.wesl",
    "the emitted Rust compiles without warnings, and the emitted WESL validates as a WGSL module with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files", "CPU: -0.6666738 -> -0.6666739 in white_balance_01 of src/grading.rs fails exactly matrices_against_original and model_vectors_equal_generated; 4 -> 4.01 in vignette_radius fails exactly model_vectors_equal_generated and vignette_against_original. GPU (src/grading.wesl): 1.7166634 -> 1.7176634 in white_balance_01 fails grading_on_gpu naming white_balance_01 alone, with no mismatch in grading_out_00; 4 -> 4.01 in vignette_radius fails it naming vignette_radius alone, with no mismatch in vignette_mid_point. A change of a matrix entry below the tolerance 1.7e-6 is not detected on the GPU"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"not_ported", .unknown, "not ported",
    "vignette_at (real powers, GAPS.md 30) and LUMINANCE_REC2020; the original returns Mat3 and Vec4 and takes a Vignette, the generated functions return one entry each and take scalars (GAPS.md 31)"⟩
]

def gradingManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "colour grading of koukan-art (grading.rs, derived from Google Filament 1.77: ColorGrading.cpp and ColorSpaceUtils.h, Copyright (C) 2020 The Android Open Source Project; PostProcessManager.cpp, Copyright (C) 2016 The Android Open Source Project; inline_vignette.fs; Apache License 2.0): grading_in, grading_out and white_balance (CIECAT16 white balance through linear Rec. 2020) entry by entry, and the vignette parameters mid point, radius and aspect, over f32 with one rounding per literal and operation in glam 0.33's order"),
    ("original", Json.str "original koukan-art sources, koukan-art/src/grading.rs (git blob 6aeb96daddacfbb636fc8019f988ea77155244e9; a hand copy is crates/original/koukan-art/src/grading.rs)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 gradingClaims)]

end GradingGen

/-! ## Four stroke marks -/

section MarksGen
open KoukanEvident.Marks

def marksRustModule : String :=
  "//! Four stroke marks of koukan-art's painting-style shaders (`marks.wgsl`): `cv_stroke_bend`,\n" ++
  "//! `cv_stroke_split`, `cv_stroke_outline`, and the parts `cv_stroke_paint_*` of `cv_stroke_paint`\n" ++
  "//! that the IR can express (the caller supplies `pow` and `sin`; see marks-manifest.json).\n" ++
  "//! Generated from a Lean model by koukan-evident through the shared IR of evidentc; do not edit.\n" ++
  "//! Claims: marks-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def marksWeslModule : String :=
  "// Four stroke marks of koukan-art's painting-style shaders (marks.wgsl): cv_stroke_bend,\n" ++
  "// cv_stroke_split, cv_stroke_outline, and the parts cv_stroke_paint_* of cv_stroke_paint that the\n" ++
  "// IR can express (the caller supplies pow and sin; see marks-manifest.json). Generated from a Lean\n" ++
  "// model by koukan-evident through the shared IR of evidentc; do not edit. Claims:\n" ++
  "// marks-manifest.json. WGSL only; no WESL-only syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- The next state of a 64-bit linear congruential generator (Knuth's MMIX constants), only to
spread the arguments of the vectors. -/
def marksNext (s : Nat) : Nat := (s * 6364136223846793005 + 1442695040888963407) % 2 ^ 64

/-- `n` arguments `k / 2^14 - 2` in `[-2, 2)`, `k` the bits 40 to 55 of successive states from
`s`, with the state after them. -/
def marksDraw : Nat → Nat → List (BitVec 32) × Nat
  | 0, s => ([], s)
  | n + 1, s =>
    let s' := marksNext s
    let k := (s' / 2 ^ 40) % 2 ^ 16
    let a := if k ≥ 2 ^ 15 then colorArg (k - 2 ^ 15) 14 else colorArg (2 ^ 15 - k) 14 true
    let (rest, s'') := marksDraw n s'
    (a :: rest, s'')

/-- `rows` random argument lists of `arity` arguments from the seed `seed`. -/
def marksRows (arity rows seed : Nat) : List (List (BitVec 32)) :=
  ((List.range rows).foldl (fun (acc, s) _ =>
    let (a, s') := marksDraw arity s
    (acc ++ [a], s')) ([], seed)).1

/-- The edge rows of a function of `arity` arguments: every argument `+0`, `-0`, `1`, `-1`,
`+inf`, `-inf` or NaN, except the argument at `keep` (if any), which stays random (the `ragged` of
`cv_stroke_outline`). -/
def marksEdges (arity : Nat) (keep : Option Nat) (seed : Nat) : List (List (BitVec 32)) :=
  let edges : List (BitVec 32) :=
    [0x00000000, 0x80000000, 0x3F800000, 0xBF800000, 0x7F800000, 0xFF800000, 0x7FC00000]
  (edges.zip (marksRows arity edges.length seed)).map fun (e, r) =>
    (List.range arity).map fun i => if keep = some i then r.getD i 0 else e

/-- `marks <function> <arguments> <result>` in hex bits: the model's results under
`Binary32.rne` on random arguments in `[-2, 2)` and on edge rows (see `crate/tests/marks.rs`);
`none` where the model has no value. -/
def marksVectorLines : List String :=
  let r := Binary32.rne
  let line (n : String) (args : List (BitVec 32)) (res : Option (BitVec 32)) : String :=
    s!"marks {n} {" ".intercalate (args.map hex32)} {(res.map hex32).getD "none"}"
  let rows (arity seed : Nat) (keep : Option Nat := none) :=
    marksRows arity 300 seed ++ marksEdges arity keep (seed + 1)
  let g (a : List (BitVec 32)) (i : Nat) : BitVec 32 := a.getD i 0
  (rows 4 11).map (fun a => line "cv_stroke_bend" a (some (bendR r (g a 0) (g a 1) (g a 2) (g a 3)))) ++
  (rows 6 12).map (fun a => line "cv_stroke_split" a
    (some (splitR r (g a 0) (g a 1) (g a 2) (g a 3) (g a 4) (g a 5)))) ++
  (rows 8 13 (some 6)).map (fun a => line "cv_stroke_outline" a
    (some (outlineR r (g a 0) (g a 1) (g a 2) (g a 3) (g a 4) (g a 5) (g a 6) (g a 7)))) ++
  (rows 1 14).map (fun a => line "cv_stroke_paint_along" a (some (alongR r (g a 0)))) ++
  (rows 1 15).map (fun a => line "cv_stroke_paint_exponent" a (some (exponentR r (g a 0)))) ++
  (rows 1 16).map (fun a => line "cv_stroke_paint_start_heap" a (startHeapR r (g a 0))) ++
  (rows 2 17).map (fun a => line "cv_stroke_paint_end_heap" a (endHeapR r (g a 0) (g a 1))) ++
  (rows 3 18).map (fun a => line "cv_stroke_paint_phase" a (some (phaseR r (g a 0) (g a 1) (g a 2)))) ++
  (rows 10 19).map (fun a => line "cv_stroke_paint_compose" a
    (some (composeR r (g a 0) (g a 1) (g a 2) (g a 3) (g a 4) (g a 5) (g a 6) (g a 7) (g a 8) (g a 9))))

example := @programs_checked
example := @bendProgram_evalWith
example := @splitProgram_evalWith
example := @outlineProgram_evalWith
example := @alongProgram_evalWith
example := @exponentProgram_evalWith
example := @startHeapProgram_evalWith
example := @endHeapProgram_evalWith
example := @phaseProgram_evalWith
example := @composeProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @absR_cases
example := @heap_chain
example := @step_edge_bits

def marksClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Marks.bendProgram_evalWith, splitProgram_evalWith, outlineProgram_evalWith, alongProgram_evalWith, exponentProgram_evalWith, phaseProgram_evalWith, composeProgram_evalWith (rfl), startHeapProgram_evalWith, endHeapProgram_evalWith (through heap_chain; every Evidentc.Binary32Ops); programs_checked (from bend_checked, ..., compose_checked, each decide +kernel)",
    "the nine Evidentc.Ir.F32Program programs return the f32 readings bendR, splitR, outlineR, alongR, exponentR, startHeapR, endHeapR, phaseR and composeR of KoukanEvident.Marks on every input (the two heaps: none where evidentc's exp program has none), with one rounding per literal and operation: mix, smoothstep, clamp, max and min by their WGSL definitions with <, abs(x) as x < 0 ? -x : x, step(e, 0.5) as e < 0.50000006 ? 1 : 0, length of a vec2 as sqrt(x * x + y * y), x - (-s) as x + s, pow(w, 2.0) as w * w, and exp as evidentc's Exp.program at -min(w * w, 87), the heap 0 from w * w = 87 on"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Marks.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the nine functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"abs_cases", .proven, "KoukanEvident.Marks.absR_cases (every Evidentc.Binary32Ops)",
    "abs as written returns -x where x < 0 holds and x otherwise; under round to nearest even this is abs(x) except on -0 (it returns -0) and in the sign of a NaN"⟩,
  ⟨"step_edge_bits", .proven, "KoukanEvident.Marks.step_edge_bits (decide +kernel)",
    "under Binary32.rne the literal 0.50000006 is 0x3F000001, the f32 after 0.5 (0x3F000000), so e < 0.50000006 holds exactly when e <= 0.5 for every f32 e and is false on a NaN: the value of WGSL's step(e, 0.5) on every f32 e (step_exhaustive_cpu tests the same with rustc's comparisons)"⟩,
  ⟨"negated_operands_rewritten", .assumed,
    "argument, not proven: IEEE 754 defines a - b as a + (-b), and Rust and WGSL read -s as the negation of s",
    "x - (-s) equals x + s and 0 - (-s) equals 0 + s under round to nearest even, bit for bit (smoothstep(-soft, 0.0, sd) of cv_stroke_outline). Tested through cv_stroke_outline against the reading of the original (marks_match_reading_cpu)"⟩,
  ⟨"not_generated", .unknown, "the IR has no real pow and no sin at the pin (GAPS.md 26, 30)",
    "cv_stroke_paint is not one generated function: pow(along, mix(1.2, 0.7, speed)) and sin(v * groove_f + h2 * 6.0) are computed by the caller, with its own pow and sin, between the generated parts cv_stroke_paint_along, _exponent, _phase, _start_heap, _end_heap and _compose (GAPS.md 38). The two exp calls are generated, as evidentc's Exp.program, not the target's exp"⟩,
  ⟨"step_exhaustive_cpu", .tested, "crate/tests/marks.rs step_matches_wgsl_step (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): every f32 bit pattern e",
    "e < 0.50000006 (as the generated code compares) is e <= 0.5 for every f32 e, NaN included (false)"⟩,
  ⟨"marks_match_reading_cpu", .tested, "crate/tests/marks.rs marks_match_reading (same toolchain): per function 10^7 random inputs (SplitMix64 of the index), every argument random, half of them in the ranges of the test and half in [-64, 64), and every combination of the edge values +0, -0, 1, -1, +inf, -inf, NaN for every argument but ragged, which is random in [-2, 2) in every row: 10,002,401 inputs of cv_stroke_bend, 10,117,649 of cv_stroke_split, 10,823,543 of cv_stroke_outline",
    "cv_stroke_bend, cv_stroke_split and cv_stroke_outline equal the CPU reading of the original (crate/tests/common/marks_reading.rs, built-ins by their WGSL definitions as in the model, abs as Rust's f32::abs) bit for bit on every input (NaN: both NaN)"⟩,
  ⟨"paint_composition_cpu", .tested, "crate/tests/marks.rs paint_matches_reading (same toolchain; 10^7 random inputs as for marks_match_reading and every combination of the seven edge values for all eight arguments: 15,764,801 inputs)",
    "the generated parts composed with Rust's powf and sin equal, bit for bit (NaN: both NaN), the CPU reading of cv_stroke_paint with pow(w, 2.0) read as w * w and exp read as a transcription of evidentc's Exp.program with the clamp at 87 (the model's choices); against the reading with Rust's powf and exp the test asserts no input where exactly one is NaN, at most MAX_PAINT_ULP = 32768 ULP on every input and at most MAX_PAINT_ABS = 1.2e-7 absolute on the inputs in the ranges of the test (the measured maxima, rounded up: a measurement, not a bound; the two exp differ). Printed, not asserted: how many differ (57,769)"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/marks.rs model_vectors_equal_generated against `lake exe generate marks-vectors` (compiled Lean evaluation under Binary32.rne)",
    "the model's bits equal the generated Rust's on these inputs (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, negation, sqrt, floor, trunc, as u32 of an f32 in range, from_bits and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs marks_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); 2^20 random inputs per kernel (bend, split, outline, paint), every argument random, every 8th in [-64, 64) (marks_inputs)",
    "the generated WESL equals the generated Rust bit for bit for cv_stroke_bend and the six cv_stroke_paint parts, and is within 571 ULP for cv_stroke_split and 65536 ULP for cv_stroke_outline: the measured maxima, asserted (MARKS_GPU_TOLERANCE), a measurement on these inputs, not a bound; where lavapipe departs from one rounding per operation is not isolated. cv_stroke_paint_compose takes rise and wave computed on the CPU, so that the GPU's pow and sin are not part of this comparison. Printed, not asserted: 3,142 of 2^20 cv_stroke_split results differ (at most 1.07e-6 absolute) and 3,959 cv_stroke_outline results (at most 7.73e-5 absolute); the hand copy of the original on lavapipe differs from its CPU reading on 0 (bend), 31,405 (split), 14,410 (outline) and 356,840 (paint) of 2^20 results"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/marks.wesl and on crate/tests/marks_original.wgsl after the hand copies of brush.wgsl and color.wgsl (which it imports)",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files", "CPU: 0.7 -> 0.71 in the tip of cv_stroke_split of src/marks.rs fails exactly marks_match_reading and model_vectors_equal_generated; 41 -> 42 in cv_stroke_outline fails exactly marks_match_reading and model_vectors_equal_generated; 0.14 -> 0.15 in cv_stroke_paint_compose fails exactly model_vectors_equal_generated and paint_matches_reading. GPU (src/marks.wesl): 41 -> 42 in cv_stroke_outline fails marks_on_gpu naming cv_stroke_outline alone, with no mismatch in cv_stroke_bend"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩
]

def marksManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "four stroke marks of koukan-art's painting-style shaders (marks.wgsl): cv_stroke_bend, cv_stroke_split and cv_stroke_outline, and cv_stroke_paint as six generated parts that a caller composes with its own pow and sin, over f32 with one rounding per literal and operation; mix, smoothstep, clamp, max, min, abs, step and length by their WGSL definitions, pow(w, 2.0) as w * w and exp as evidentc's Exp.program"),
    ("original", Json.str "original koukan-art sources, koukan-art marks.wgsl (the four functions cv_stroke_bend, cv_stroke_split, cv_stroke_paint and cv_stroke_outline, with the edge wobble of the outline as the argument ragged; a hand copy is crate/tests/marks_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 marksClaims)]

end MarksGen

/-! ## Tone steps of a woodblock print -/

section PrintGen
open KoukanEvident.PrintSteps

def printRustModule : String :=
  "//! The tone steps of a woodblock print, from koukan-art's painting-style shaders\n" ++
  "//! (`shin_hanga.wgsl`): `print_steps(l, steps, soft)`. Generated from a Lean model by koukan-evident\n" ++
  "//! through the shared IR of evidentc; do not edit. Claims: print-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def printWeslModule : String :=
  "// The tone steps of a woodblock print, from koukan-art's painting-style shaders (shin_hanga.wgsl):\n" ++
  "// print_steps(l, steps, soft). Generated from a Lean model by koukan-evident through the shared IR\n" ++
  "// of evidentc; do not edit. Claims: print-manifest.json. WGSL only; no WESL-only syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- `print print_steps <l> <steps> <soft> <result>` in hex bits: the model's results under
`Binary32.rne` (`stepsR`) on a grid (see `crate/tests/print.rs`): `l` in `{0, 1/64, ..., 1}` and
`-0`, `1.5`, `-0.25`, `±inf`, NaN; `steps` in `{3, 4, 5, 6, 8}`; `soft` in
`{0, 1/64, 1/16, 1/8, 1/4, 15/32}` (2130 lines). -/
def printVectorLines : List String :=
  let ls := (List.range 65).map (fun i => colorArg i 6) ++
    [0x80000000, colorArg 3 1, colorArg 1 2 true, 0x7F800000, 0xFF800000, 0x7FC00000]
  let steps := [3, 4, 5, 6, 8].map fun n => colorArg n 0
  let softs := [colorArg 0 0, colorArg 1 6, colorArg 1 4, colorArg 1 3, colorArg 1 2, colorArg 15 5]
  ls.flatMap fun x => steps.flatMap fun n => softs.map fun w =>
    s!"print print_steps {hex32 x} {hex32 n} {hex32 w} {hex32 (stepsR Binary32.rne x n w)}"

example := @programs_checked
example := @program_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @ends
example := @nan_at_half

def printClaims : List Claim := [
  ⟨"ir_program_denotes_f32_reading", .proven,
    "KoukanEvident.PrintSteps.program_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the Evidentc.Ir.F32Program print_steps returns the f32 reading stepsR of KoukanEvident.PrintSteps on every input, with one rounding per literal and operation: floor(s) as the IR's floor, fract(s) = s - floor(s), smoothstep(lo, hi, x) = (u * u) * (3 - 2 * u) with u = clamp((x - lo) / (hi - lo), 0, 1), clamp by its WGSL definition with <"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.PrintSteps.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of print_steps return what the program returns on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"ends", .proven, "KoukanEvident.PrintSteps.ends (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "under Binary32.rne, print_steps(0, steps, soft) = +0 and print_steps(1, steps, soft) = 1 for steps in {1, ..., 16} and soft in {0, 1/64, ..., 1/2} (1056 points)"⟩,
  ⟨"nan_at_half", .proven, "KoukanEvident.PrintSteps.nan_at_half (native_decide)",
    "under Binary32.rne, print_steps(1/8, 4, 0) is NaN: at soft = 0 the smoothstep formula divides 0 by 0 where fract(s) = 1/2. WGSL leaves the built-in smoothstep indeterminate for soft <= 0 (low >= high), so the original has no defined value there to compare with"⟩,
  ⟨"reading_cpu", .tested, "crate/tests/print.rs matches_reading (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): steps in {3, 4, 5, 6, 8} x soft in {0, 1/256, ..., 127/256} x every f32 l in [0, 1] whose low 16 bits are 0 (10,404,480 inputs), 10^7 random inputs (xorshift64*) with l in [0, 1), steps in {3, 4, 5, 6, 8} and soft in [0, 0.5), and every f32 bit pattern l with (steps, soft) = (5, 1/8)",
    "print_steps equals the CPU reading of the original (crate/tests/common/print_reading.rs, floor as Rust's f32::floor, fract(s) = s - floor(s), smoothstep by its formula) bit for bit on every input (NaN: both NaN)"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/print.rs model_vectors_equal_generated against `lake exe generate print-vectors` (compiled Lean evaluation under Binary32.rne)",
    "the model's bits equal the generated Rust's on these 2130 inputs (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, floor and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs print_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: l in [0, 1] by 1/1024 x steps in {3, 4, 5, 6, 8} x soft in {0, 1/64, ..., 31/64} (164,000), 2^20 random (l, steps, soft) in [0, 1) x {3, 4, 5, 6, 8} x [0, 0.5), and every 1024th f32 bit pattern of l with (steps, soft) = (5, 1/8): 5,406,880 inputs",
    "the generated WESL equals the generated Rust bit for bit on every one of these inputs (NaN: both NaN; the test asserts 0 ULP). Printed, not asserted: the hand copy of the original on lavapipe differs from its CPU reading on 118,755 of them: on 77,397 with l in [0, 1], 16 of these at soft = 0 with a NaN on one side, the others by at most 1.2e-7; and on 41,358 with l outside [0, 1], 39,322 of these with a NaN on one side"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/print.wesl and on crate/tests/print_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files", "CPU: 0.5 -> 0.51 in the lower edge of the smoothstep of src/print.rs fails exactly matches_reading and model_vectors_equal_generated. GPU: the same change in src/print.wesl fails print_on_gpu with mismatches in print_steps"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"real_error_bound", .unknown, "not proved", "no bound of the f32 result against the same formula over the real numbers; the test prints the measured largest difference only"⟩
]

def printManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "the tone steps of a woodblock print, from koukan-art's painting-style shaders (shin_hanga.wgsl): print_steps(l, steps, soft) = (floor(s) + smoothstep(0.5 - soft, 0.5 + soft, fract(s))) / steps with s = l * steps, over f32 with one rounding per literal and operation; fract(s) = s - floor(s), smoothstep and clamp by their WGSL definitions. steps and soft are arguments (in the original, fields of a parameter struct the library does not set)"),
    ("original", Json.str "original koukan-art sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-art/shaders/shin_hanga.wgsl (git blob c9d92f4cd0ba1820fdcb565fb320e35ef71c51cc; the tone-step function only, with its two parameters as arguments; a hand copy is crate/tests/print_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 printClaims)]

end PrintGen

/-! ## The reflection of sky and cloud on a pond seen from above -/

section PondGen
open KoukanEvident.EnvelopePond

def pondRustModule : String :=
  "//! The reflection of sky and cloud on still water seen from above, of the \"envelope\" technique\n" ++
  "//! of koukan-art's impressionist painting-style shaders (`impression.wgsl`): `envelope_pond_r`,\n" ++
  "//! `_g`, `_b`, the components of the reflected colour. Generated from a Lean model by koukan-evident\n" ++
  "//! through the shared IR of evidentc; do not edit. Claims: pond-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def pondWeslModule : String :=
  "// The reflection of sky and cloud on still water seen from above, of the \"envelope\" technique of\n" ++
  "// koukan-art's impressionist painting-style shaders (impression.wgsl): envelope_pond_r, _g, _b, the\n" ++
  "// components of the reflected colour. Generated from a Lean model by koukan-evident through the\n" ++
  "// shared IR of evidentc; do not edit. Claims: pond-manifest.json. WGSL only; no WESL-only syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- `pond <function> <cr> <cg> <cb> <px> <py> <pond_x> <pond_y> <night> <result>` in hex bits: the
model's results under `Binary32.rne` on a grid (see `crate/tests/pond.rs`): colour components in
`{0, 1/4, 1/2, 1}`, `p` in `{(0, 0), (517.25, 1033.5)}`, `(pond_x, pond_y)` in
`{(1/2, 1), (1, 24)}`, `night` in `{0, 1}`; three functions (1536 lines). -/
def pondVectorLines : List String :=
  let cs := [colorArg 0 0, colorArg 1 2, colorArg 1 1, colorArg 1 0]
  let ps := [(colorArg 0 0, colorArg 0 0), (colorArg 2069 2, colorArg 2067 1)]
  let ws := [(colorArg 1 1, colorArg 1 0), (colorArg 1 0, colorArg 24 0)]
  let ns := [colorArg 0 0, colorArg 1 0]
  let o := Binary32.rne
  cs.flatMap fun r => cs.flatMap fun g => cs.flatMap fun b => ps.flatMap fun (px, py) =>
    ws.flatMap fun (wx, wy) => ns.flatMap fun n =>
      let args := s!"{hex32 r} {hex32 g} {hex32 b} {hex32 px} {hex32 py} {hex32 wx} {hex32 wy} {hex32 n}"
      [s!"pond envelope_pond_r {args} {hex32 (pondR o r g b px py wx wy n)}",
       s!"pond envelope_pond_g {args} {hex32 (pondG o r g b px py wx wy n)}",
       s!"pond envelope_pond_b {args} {hex32 (pondB o r g b px py wx wy n)}"]

example := @programs_checked
example := @rProgram_evalWith
example := @gProgram_evalWith
example := @bProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @not_negative
example := @zero_weight

def pondClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.EnvelopePond.rProgram_evalWith, gProgram_evalWith, bProgram_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the three Evidentc.Ir.F32Program programs envelope_pond_r, _g, _b return the f32 readings pondR, pondG, pondB of KoukanEvident.EnvelopePond on every input, with one rounding per literal and operation: max(x, 0) as (x < 0) ? 0 : x, oklab and from_oklab as KoukanEvident.Color's (dot left to right, the cube root cbrtR in place of pow(x, 1/3), negative coefficients as subtractions), value_noise as Color's (floor as the IR's floor, fract(x) = x - floor(x)), smoothstep(0.45, 0.75, x) = (u * u) * (3 - 2 * u) with u = clamp((x - 0.45) / (0.75 - 0.45), 0, 1), clamp(x, lo, hi) as (hi < x) ? hi : ((x < lo) ? lo : x), mix(a, b, t) = a * (1 - t) + b * t, and -0.07 as the negation of 0.07"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.EnvelopePond.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the three functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"checked_cost", .tested,
    "lake build KoukanEvident.EnvelopePond (Lean v4.19.0, x86_64 Linux, one run): about 110 s and a peak resident memory of 10.2 GB; the module up to programs_checked alone (decide +kernel on the three programs), a peak of 10.0 GB",
    "the kernel check of evidentc's F32Program.checked on these programs (about 200 declarations each) is the heaviest part of the module; check.sh builds it alone (GAPS.md 43)"⟩,
  ⟨"not_negative", .proven, "KoukanEvident.EnvelopePond.not_negative (through Color.maxZero_not_lt; no Lean.ofReduceBool)",
    "on every interface on which 0 < 0 is false (Binary32.rne among them), no component is below 0 on any input (a component may be -0 or a NaN)"⟩,
  ⟨"zero_weight", .proven, "KoukanEvident.EnvelopePond.zero_weight (native_decide: trusts the Lean compiler, Lean.ofReduceBool)",
    "under Binary32.rne, with pond_x = 0 the three components equal from_oklab(oklab(c)) for c in {0, 1/4, ..., 1}^3, p in {(0, 0), (37, 123)}, pond_y in {1, 8} and night in {0, 1} (1000 points)"⟩,
  ⟨"negative_literals_rewritten", .assumed,
    "argument, not proven (GAPS.md 32): round to nearest even is symmetric",
    "the original's dot products with negative coefficients in oklab and from_oklab equal the generated subtractions under Binary32.rne except, possibly, in the sign of a zero result. Tested through the whole function by reading_with_generated_cbrt_cpu"⟩,
  ⟨"reading_with_generated_cbrt_cpu", .tested,
    "crate/tests/pond.rs matches_reading_with_generated_cbrt (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): the grid of 65,536 inputs (colours on k / 15, p in {(0, 0), (517.25, 1033.5)}, pond_x in {0.5, 1}, pond_y in {1, 24}, night in {0, 1}) and 10^7 random inputs with c in [-0.25, 1.25]^3, p in [0, 4096)^2, pond_x in [0, 1], pond_y in [0.5, 64], night in [0, 1]",
    "the three functions equal, bit for bit on every component, the CPU reading of the original (crate/tests/common/pond_reading.rs) with its cube root line replaced by the generated cube root oklab_cbrt"⟩,
  ⟨"reading_cpu", .tested,
    "crate/tests/pond.rs against_reading (same toolchain and inputs) against the CPU reading of the original with pow(x, 1/3) as Rust's powf",
    "no NaN on either side, and every component within 6.0e-6 of the reading (asserted; the measured maximum, rounded up, not a bound). The counts and the ULP distances are measurements in README.md, not claims"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/pond.rs model_vectors_equal_generated against `lake exe generate pond-vectors` (compiled Lean evaluation under Binary32.rne)",
    "the model's bits equal the generated Rust's on these 1536 results (512 inputs, three functions), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, floor, negation and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs pond_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: the grid of 65,536 inputs of crate/tests/pond.rs and 2^20 random inputs in its ranges (1,114,112 inputs, 3,342,336 results)",
    "the generated WESL is within 1.5e-6 of the generated Rust on every component, with no NaN on one side alone (asserted; the measured maximum, rounded up, not a bound). The original on lavapipe is a measurement in README.md, not a claim"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/pond.wesl and on crate/tests/color_original.wgsl followed by crate/tests/pond_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: 911. -> 912. in the noise point of envelope_pond_g fails exactly matches_reading_with_generated_cbrt, against_reading and model_vectors_equal_generated; 0.86 -> 0.87 in the sky of envelope_pond_b fails exactly matches_reading_with_generated_cbrt and model_vectors_equal_generated. GPU: 0.6 -> 0.61 in the night weight of envelope_pond_r in src/pond.wesl fails pond_on_gpu on envelope_pond_r alone"⟩,
  ⟨"texture_decision_not_modelled", .unknown, "not ported",
    "the original's texture reads (textureDimensions, bundle_at, kind_of, sb_base, sb_under), the decision whether to apply the reflection, and the computation of p from uv and the texture size; the caller supplies them"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"real_error_bound", .unknown, "not proved", "no bound of the f32 result against the same formula over the real numbers; the test prints the measured largest difference only"⟩
]

def pondManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "the reflection of sky and cloud on still water seen from above, of the envelope technique of koukan-art's impressionist painting-style shaders (impression.wgsl, the arithmetic of the reflection branch of its pond function): with lab = oklab(max(c, 0)), cloud = smoothstep(0.45, 0.75, value_noise(p / (pond_y, 0.45 * pond_y) + 911)), water = (clamp(lab.L + 0.12, 0.35, 0.7), 0.012, -0.07), sky = (0.86, 0.025, 0.012), refl = mix(water, sky, cloud), the result is max(from_oklab(mix(lab, refl, pond_x * (1 - 0.6 * night))), 0), one function per component (envelope_pond_r, _g, _b), over f32 with one rounding per literal and operation; oklab, from_oklab and value_noise are those of the colour helpers (KoukanEvident.Color: the cube root cbrtR in place of pow(x, 1/3), dot left to right, negative coefficients as subtractions, fract(x) = x - floor(x)), smoothstep, clamp and mix by their WGSL definitions. The texture reads of the original, and the decision whether to apply the reflection, are not modelled: the caller makes it. p, pond_x, pond_y (fields of a parameter struct the library does not set) and night (a uniform in the original) are arguments"),
    ("original", Json.str "original koukan-art sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-art/shaders/impression.wgsl (git blob ec1883573f2cfb8efbf79edce6a994f7e19b2e7b; the reflection branch of its pond function after its texture reads, with p, pond and night as arguments; a hand copy is crate/tests/pond_original.wgsl, which needs crate/tests/color_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 pondClaims)]

end PondGen

/-! ## Kubelka–Munk pigment mixing -/

section PigmentGen
open KoukanEvident.Pigment

def pigmentRustModule : String :=
  "//! Kubelka–Munk pigment mixing, from koukan-art's painting-style shaders (`pigment.wgsl`):\n" ++
  "//! `pg_ks` and `pg_body` per channel, `pg_km_r`, `_g`, `_b` the channels of `pg_km`. Generated from a\n" ++
  "//! Lean model by koukan-evident through the shared IR of evidentc; do not edit. Claims:\n" ++
  "//! pigment-manifest.json.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def pigmentWeslModule : String :=
  "// Kubelka–Munk pigment mixing, from koukan-art's painting-style shaders (pigment.wgsl): pg_ks and\n" ++
  "// pg_body per channel, pg_km_r, _g, _b the channels of pg_km. Generated from a Lean model by\n" ++
  "// koukan-evident through the shared IR of evidentc; do not edit. Claims: pigment-manifest.json.\n" ++
  "// WGSL only; no WESL-only syntax.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => (wgsl n p).print) ++ "\n"

/-- The edge values of the vectors: NaN, `+inf`, `-inf`, `-0`. -/
def pigmentEdges : List (BitVec 32) := [0x7FC00000, 0x7F800000, 0xFF800000, 0x80000000]

/-- `pigment <function> <arguments> <result>` in hex bits: the model's results under
`Binary32.rne` (see `crate/tests/pigment.rs`):
* `pg_ks` of `r` in `{0, 1/1024, 1/256, 1/128, 1/4, 1/2, 255/256, 1, 2, 4}`, the clamp bounds
  `0.005` and `0.995` and their neighbouring bit patterns, `-1/4` and the edges (21 lines);
* `pg_km_r`, `_g`, `_b` of every `a`, `b` in `{0, 1/2, 4}³` at `t = 1/4`, and of the input
  `(1/2, 1/4, 2, 1, 3/4, 1/8, 1/2)` with each of its seven arguments replaced by each edge
  (3 · (729 + 28) = 2271 lines);
* `pg_body` of `k` in `{0, 1/64, 1/4, 1, 4, 10}` and `s` in `{0, 1e-5, 1e-4, 1/1024, 1/4, 1, 10}`
  and the neighbours of `1e-4`, and of each edge in `k` (at `s = 1`) and in `s` (at `k = 1`)
  (54 + 8 = 62 lines). -/
def pigmentVectorLines : List String :=
  let o := Binary32.rne
  let lo := o.ofDecimal 5 3
  let hi := o.ofDecimal 995 3
  let rs := [colorArg 0 0, colorArg 1 10, colorArg 1 8, colorArg 1 7, colorArg 1 2, colorArg 1 1,
    colorArg 255 8, colorArg 1 0, colorArg 2 0, colorArg 4 0, lo - 1, lo, lo + 1, hi - 1, hi, hi + 1,
    colorArg 1 2 true] ++ pigmentEdges
  let ks := rs.map fun r => s!"pigment pg_ks {hex32 r} {hex32 (ksR o r)}"
  let cs := [colorArg 0 0, colorArg 1 1, colorArg 4 0]
  let t := colorArg 1 2
  let grid := cs.flatMap fun ar => cs.flatMap fun ag => cs.flatMap fun ab =>
    cs.flatMap fun br => cs.flatMap fun bg => cs.map fun bb => [ar, ag, ab, br, bg, bb, t]
  let base := [colorArg 1 1, colorArg 1 2, colorArg 2 0, colorArg 1 0, colorArg 3 2, colorArg 1 3,
    colorArg 1 1]
  let edges := (List.range 7).flatMap fun i => pigmentEdges.map fun e => base.set i e
  let km := (grid ++ edges).flatMap fun x =>
    match x with
    | [ar, ag, ab, br, bg, bb, t] =>
      let args := " ".intercalate (x.map hex32)
      [s!"pigment pg_km_r {args} {hex32 (kmR o ar ag ab br bg bb t)}",
       s!"pigment pg_km_g {args} {hex32 (kmG o ar ag ab br bg bb t)}",
       s!"pigment pg_km_b {args} {hex32 (kmB o ar ag ab br bg bb t)}"]
    | _ => []
  let kv := [colorArg 0 0, colorArg 1 6, colorArg 1 2, colorArg 1 0, colorArg 4 0, colorArg 10 0]
  let e4 := o.ofDecimal 1 4
  let sv := [colorArg 0 0, o.ofDecimal 1 5, e4 - 1, e4, e4 + 1, colorArg 1 10, colorArg 1 2,
    colorArg 1 0, colorArg 10 0]
  let bodies := (kv.flatMap fun k => sv.map fun s => (k, s)) ++
    pigmentEdges.map (fun e => (e, colorArg 1 0)) ++ pigmentEdges.map (fun e => (colorArg 1 0, e))
  let body := bodies.map fun (k, s) => s!"pigment pg_body {hex32 k} {hex32 s} {hex32 (bodyR o k s)}"
  ks ++ km ++ body

example := @programs_checked
example := @ksProgram_evalWith
example := @kmRProgram_evalWith
example := @kmGProgram_evalWith
example := @kmBProgram_evalWith
example := @bodyProgram_evalWith
example := @rust_evalF32
example := @wgsl_evalF32
example := @wgsl_noConstArith
example := @scale_of_unordered_first
example := @scale_of_unordered_last

def pigmentClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Pigment.ksProgram_evalWith, kmRProgram_evalWith, kmGProgram_evalWith, kmBProgram_evalWith, bodyProgram_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the five Evidentc.Ir.F32Program programs pg_ks, pg_km_r, pg_km_g, pg_km_b and pg_body return the f32 readings ksR, kmR, kmG, kmB and bodyR of KoukanEvident.Pigment on every input, with one rounding per literal and operation: max(a, b) as (a < b) ? b : a for two variables as for a variable and a literal, w = max(1, max(max(max(a.r, a.g), max(a.b, b.r)), max(b.g, b.b))) in that order, clamp(x, lo, hi) as (hi < x) ? hi : ((x < lo) ? lo : x), mix(a, b, t) = a * (1 - t) + b * t, (1 - c) * (1 - c) / (2 * c) and 1 + k - sqrt(k * k + 2 * k) left to right as written"⟩,
  ⟨"ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Pigment.rust_evalF32, wgsl_evalF32, wgsl_noConstArith",
    "the Rust and WGSL ASTs of the five functions return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"channels_independent", .assumed, "argument, not proven: WGSL's vector +, -, *, /, sqrt, max and clamp act per component; tested through the readings of the original (reading_cpu) and the original on lavapipe",
    "the original's pg_ks and pg_body compute each channel of their vec3 from that channel alone (componentwise operations), so the scalar pg_ks(r) and pg_body(k, s), called once per channel, are the whole functions; each channel of pg_km reads all six input channels through w, hence one program per output channel"⟩,
  ⟨"scale_of_unordered", .proven, "KoukanEvident.Pigment.scale_of_unordered_first, scale_of_unordered_last (every interface; no Lean.ofReduceBool)",
    "if a.r compares false with every value (a NaN under Binary32.rne), w = 1 whatever the other channels are; if b.b does, w is the scale of the other five channels. A NaN in one channel therefore gives different scales depending on its place, where IEEE 754 maxNum would skip it everywhere (GAPS.md 44)"⟩,
  ⟨"reading_cpu", .tested,
    "crate/tests/pigment.rs ks_every_bit_pattern, km_matches_reading, body_matches_reading (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu): pg_ks on every f32 bit pattern; pg_km_r, _g, _b on 12,657,205 inputs (every channel in {0, 1/8, 1/4, 1/2, 3/4, 1, 3/2, 2, 4} and t in {0, 1/4, ..., 1}, and 10^7 random inputs with channels in [0, 4) and t in [0, 1); the upper bound 4 is a choice of the tests) and on 423,296 edge inputs (every argument in {NaN, +0, -0, +inf, -inf, 1/2}, and 4096 random inputs with one argument replaced by NaN, +0, -0, +inf or -inf); pg_body on 13,447,171 inputs (k in [0, 10], s from 1e-5 to 10 with the 2049 bit patterns nearest 1e-4) and 41,009 edge inputs",
    "the five functions equal the CPU reading of the original (crate/tests/common/pigment_reading.rs: per component, max and clamp by their WGSL definitions with <, mix by its formula, f32::sqrt) bit for bit on every one of these inputs (NaN: both NaN), and give no NaN on the inputs that are not edge inputs"⟩,
  ⟨"model_matches_generated", .tested, "crate/tests/pigment.rs model_vectors_equal_generated against `lake exe generate pigment-vectors` (compiled Lean evaluation under Binary32.rne)",
    "the model's bits equal the generated Rust's on these 2354 results (NaN: both NaN), which tests rust_f32_is_rne there"⟩,
  ⟨"rust_f32_is_rne", .assumed, "Rust reference (f32 arithmetic, sqrt and decimal literals are IEEE 754 binary32, round to nearest even)",
    "the Rust AST's binary32 semantics with Evidentc.Binary32.rne is what rustc computes"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs pigment_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); in-range inputs: pg_km on 1,095,451 inputs (every channel in {0, 1/2, 1, 2, 4} and t in {0, 1/2, 1}, and 2^20 random inputs in the ranges of reading_cpu), pg_ks on 6,417,483 values (every 1024th f32 bit pattern from +0 below +inf and every bit pattern in [0.004, 0.006] and [0.994, 0.996]), pg_body on 1,481,253 values (k in {0, 1/64, ..., 10} x s in 675 values from 0 to 10, and 2^20 random pairs); edge inputs: 279,936 for pg_km, 2,088,966 for pg_ks, 49 pairs for pg_body",
    "on the in-range inputs the generated WESL equals the generated Rust bit for bit for pg_ks, and is within 2.1 (pg_km_r, _g, _b) and 2.0 (pg_body) ULP of 1 + k (times w for pg_km) of it, with no NaN on one side alone (asserted; the measured maxima, rounded up, not a bound); the difference reaches 3.05e-5 (pg_km) and 7.81e-3 (pg_body), where 1 + k and the square root cancel. Printed, not asserted: every differing result, on the in-range and on the edge inputs, equals the CPU reading with q * q + 2.0 * q written q * (q + 2.0), so lavapipe evaluated that rewrite (GAPS.md 33); the hand copy of the original on lavapipe equals the generated WESL bit for bit on the in-range inputs and differs on the edge inputs, where its built-in max and clamp return the operand that is not a NaN (GAPS.md 44)"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/pigment.wesl and on crate/tests/pigment_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: 0.005 -> 0.0051 in the comparison of the lower clamp bound of pg_ks fails exactly ks_every_bit_pattern and model_vectors_equal_generated; dropping b.b from the scale w of pg_km_g fails exactly km_matches_reading and model_vectors_equal_generated; 0.0001 -> 0.0002 in the comparison of the floor of s in pg_body fails exactly body_matches_reading and model_vectors_equal_generated. GPU: 2 -> 2.01 in the denominator of pg_ks of a in pg_km_r of src/pigment.wesl fails pigment_on_gpu on pg_km_r alone; the pg_body change in src/pigment.wesl fails it on pg_body alone"⟩,
  ⟨"not_ported", .unknown, "not ported",
    "pg_film (it needs tanh), pg_blend, pg_lay and the other functions of pigment.wgsl; the Pigment struct (pg_body takes its k and s of one channel)"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"real_error_bound", .unknown, "not proved", "no bound of the f32 result against the same formula over the real numbers; the test prints the measured largest differences only"⟩
]

def pigmentManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "Kubelka–Munk pigment mixing, from koukan-art's painting-style shaders (pigment.wgsl): pg_ks(r) = (1 - c) * (1 - c) / (2 * c) with c = clamp(r, 0.005, 0.995), per channel; pg_km(a, b, t) = (1 + k - sqrt(k * k + 2 * k)) * w with w = max(1, max(max(max(a.r, a.g), max(a.b, b.r)), max(b.g, b.b))) and k = mix(pg_ks(a / w), pg_ks(b / w), t), one function per output channel (pg_km_r, _g, _b); pg_body(k, s) = 1 + q - sqrt(q * q + 2 * q) with q = k / max(s, 1e-4), per channel (k and s of one channel of the original's Pigment struct); over f32 with one rounding per literal and operation; max, clamp and mix by their WGSL definitions"),
    ("original", Json.str "original koukan-art sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-art/shaders/pigment.wgsl (git blob 9b0534832b7e92f18e8a851b2ee6b4fd1e00fb33; pg_ks, pg_km and pg_body with the struct Pigment; a hand copy is crate/tests/pigment_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 pigmentClaims)]

end PigmentGen

/-- The commit of evidentc that Lake resolved: the `rev` of the package `evidentc` in
`lake-manifest.json` of the working directory (`gen.sh` runs from `lean/`). The manifests record
it, so that they name the evidentc the code was generated with; there is no fallback. -/
def resolvedEvidentcRev : IO String := do
  let fail (why : String) : IO.Error :=
    IO.userError s!"cannot read the evidentc commit from lake-manifest.json: {why}"
  let text ← try IO.FS.readFile "lake-manifest.json" catch e => throw (fail (toString e))
  let pkgs ← match Lean.Json.parse text >>= (·.getObjValAs? (Array Lean.Json) "packages") with
    | .ok pkgs => pure pkgs
    | .error e => throw (fail e)
  let isEvidentc (p : Lean.Json) : Bool :=
    match p.getObjValAs? String "name" with
    | .ok n => n == "evidentc"
    | .error _ => false
  match pkgs.toList.filter isEvidentc with
  | [p] =>
    match p.getObjValAs? String "rev" with
    | .ok rev =>
      if rev.length == 40 && rev.all (fun c => c.isDigit || ('a' ≤ c && c ≤ 'f')) then pure rev
      else throw (fail s!"rev is not a commit hash: {rev}")
    | .error e => throw (fail e)
  | ps => throw (fail s!"{ps.length} packages named evidentc")

def main (args : List String) : IO UInt32 := do
  match args with
  | ["rust"] => IO.print rustModule; pure 0
  | ["wesl"] => IO.print weslModule; pure 0
  | ["manifest"] => IO.println (manifest (← resolvedEvidentcRev)); pure 0
  | ["vectors"] => for l in vectorLines do IO.println l
                   pure 0
  | ["cost"] => IO.println costJson; pure 0
  | ["sky-rust"] => IO.print skyRustModule; pure 0
  | ["sky-wesl"] => IO.print skyWeslModule; pure 0
  | ["sky-manifest"] => IO.println (skyManifest (← resolvedEvidentcRev)); pure 0
  | ["sky-vectors"] => for l in skyVectorLines do IO.println l
                       pure 0
  | ["sumi-rust"] => IO.print sumiRustModule; pure 0
  | ["sumi-wesl"] => IO.print sumiWeslModule; pure 0
  | ["sumi-manifest"] => IO.println (sumiManifest (← resolvedEvidentcRev)); pure 0
  | ["sumi-vectors"] => for l in sumiVectorLines do IO.println l
                        pure 0
  | ["color-rust"] => IO.print colorRustModule; pure 0
  | ["color-wesl"] => IO.print colorWeslModule; pure 0
  | ["color-manifest"] => IO.println (colorManifest (← resolvedEvidentcRev)); pure 0
  | ["color-vectors"] => for l in colorVectorLines do IO.println l
                         pure 0
  | ["brush-rust"] => IO.print brushRustModule; pure 0
  | ["brush-wesl"] => IO.print brushWeslModule; pure 0
  | ["brush-manifest"] => IO.println (brushManifest (← resolvedEvidentcRev)); pure 0
  | ["brush-vectors"] => for l in brushVectorLines do IO.println l
                         pure 0
  | ["grading-rust"] => IO.print gradingRustModule; pure 0
  | ["grading-wesl"] => IO.print gradingWeslModule; pure 0
  | ["grading-manifest"] => IO.println (gradingManifest (← resolvedEvidentcRev)); pure 0
  | ["grading-vectors"] => for l in gradingVectorLines do IO.println l
                           pure 0
  | ["marks-rust"] => IO.print marksRustModule; pure 0
  | ["marks-wesl"] => IO.print marksWeslModule; pure 0
  | ["marks-manifest"] => IO.println (marksManifest (← resolvedEvidentcRev)); pure 0
  | ["marks-vectors"] => for l in marksVectorLines do IO.println l
                         pure 0
  | ["print-rust"] => IO.print printRustModule; pure 0
  | ["print-wesl"] => IO.print printWeslModule; pure 0
  | ["print-manifest"] => IO.println (printManifest (← resolvedEvidentcRev)); pure 0
  | ["print-vectors"] => for l in printVectorLines do IO.println l
                         pure 0
  | ["pond-rust"] => IO.print pondRustModule; pure 0
  | ["pond-wesl"] => IO.print pondWeslModule; pure 0
  | ["pond-manifest"] => IO.println (pondManifest (← resolvedEvidentcRev)); pure 0
  | ["pond-vectors"] => for l in pondVectorLines do IO.println l
                        pure 0
  | ["pigment-rust"] => IO.print pigmentRustModule; pure 0
  | ["pigment-wesl"] => IO.print pigmentWeslModule; pure 0
  | ["pigment-manifest"] => IO.println (pigmentManifest (← resolvedEvidentcRev)); pure 0
  | ["pigment-vectors"] => for l in pigmentVectorLines do IO.println l
                           pure 0
  | ["water-rust"] | ["water-wesl"] | ["water-manifest"] | ["water-vectors"] =>
    unless waterLowered do
      IO.eprintln "the checked lowering refused the water program"
      return 1
    match args with
    | ["water-rust"] => IO.print waterRustModule
    | ["water-wesl"] => IO.print waterWeslModule
    | ["water-manifest"] => IO.println (waterManifest (← resolvedEvidentcRev))
    | _ =>
      for (name, now, before, keep) in waterInputs do
        match (KoukanEvident.Water.program KoukanEvident.Water.side).run [now, before, keep] with
        | some [_, next, _] => IO.println s!"water {name} {next.length} {hex16 (fnv1a next)}"
        | _ => IO.eprintln s!"the program gave no value on {name}"; return 1
    pure 0
  | _ =>
    IO.eprintln "usage: generate (rust | wesl | manifest | vectors | cost | sky-rust | sky-wesl | sky-manifest | sky-vectors | water-rust | water-wesl | water-manifest | water-vectors | sumi-rust | sumi-wesl | sumi-manifest | sumi-vectors | color-rust | color-wesl | color-manifest | color-vectors | brush-rust | brush-wesl | brush-manifest | brush-vectors | grading-rust | grading-wesl | grading-manifest | grading-vectors | marks-rust | marks-wesl | marks-manifest | marks-vectors | print-rust | print-wesl | print-manifest | print-vectors | pond-rust | pond-wesl | pond-manifest | pond-vectors | pigment-rust | pigment-wesl | pigment-manifest | pigment-vectors)"
    pure 2
