import KoukanEvident.Pigment
import KoukanEvident.Gen.Support
import Evidentc

/-!
The pigment area of the generator (`lake exe generate pigment-*`): the Rust and WESL modules, the
test vectors, the claims and the manifest of `KoukanEvident.Pigment`. The names stay in the root
namespace, as they were in `Main`.
-/

open KoukanEvident Evidentc

/-! ## Kubelka–Munk pigment mixing -/

section PigmentGen
open KoukanEvident.Pigment

def pigmentRustModule : String :=
  "//! Kubelka–Munk pigment mixing, from koukan-art's painting-style shaders (`pigment.wgsl`):\n" ++
  "//! `pg_ks` and `pg_body` per channel, `pg_km_r`, `_g`, `_b` the channels of `pg_km`. Generated from a\n" ++
  "//! Lean model by koukan-evident through the shared IR of evidentc; do not edit. Claims:\n" ++
  "//! pigment-manifest.json.\n" ++
  "//! `pg_km_stable_r`, `_g`, `_b` and `pg_body_stable`: the same with the reflectance written\n" ++
  "//! `q < 0 ? sqrt(q) : 1 / ((1 + q) + sqrt(q (q + 2)))`, without the cancellation at large `q`.\n" ++
  "//! Accuracy (tested, not proven): on every 64th `f32` `q` in [0, 2^17], at most 4 ULP from an `f64`\n" ++
  "//! oracle of the real reflectance (measured maximum 2 ULP). Above about `q = 1.84e19`, `q (q + 2)`\n" ++
  "//! overflows and the result is `+0` instead of about `1 / (2 q)`. The functions above them are\n" ++
  "//! unchanged and stay the default.\n\n" ++
  "\n\n".intercalate (programs.map fun (n, p) => "#[must_use]\n" ++ (rust n p).print) ++ "\n"

def pigmentWeslModule : String :=
  "// Kubelka–Munk pigment mixing, from koukan-art's painting-style shaders (pigment.wgsl): pg_ks and\n" ++
  "// pg_body per channel, pg_km_r, _g, _b the channels of pg_km. Generated from a Lean model by\n" ++
  "// koukan-evident through the shared IR of evidentc; do not edit. Claims: pigment-manifest.json.\n" ++
  "// WGSL only; no WESL-only syntax.\n" ++
  "// pg_km_stable_r, _g, _b and pg_body_stable: the same with the reflectance written\n" ++
  "// q < 0 ? sqrt(q) : 1 / ((1 + q) + sqrt(q (q + 2))), without the cancellation at large q.\n" ++
  "// Accuracy (tested, not proven): on every 64th f32 q in [0, 2^17], at most 4 ULP from an f64\n" ++
  "// oracle of the real reflectance (measured maximum 2 ULP). Above about q = 1.84e19, q (q + 2)\n" ++
  "// overflows and the result is +0 instead of about 1 / (2 q) (in IEEE 754; on other GPUs\n" ++
  "// unknown). The functions above them are unchanged and stay the default.\n\n" ++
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
  (54 + 8 = 62 lines);
* `pg_km_stable_r`, `_g`, `_b` of the inputs of `pg_km` (2271 lines), and `pg_body_stable` of the
  inputs of `pg_body`, of `(9.350367546081543, 2.733606015681289e-05)` (the input where `pg_body`
  is negative), and of `k` in `{-1/4, -1, -2, -3, 2^100}` at `s = 1` (62 + 6 = 68 lines). -/
def pigmentVectorLines (_ : Unit) : List String :=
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
  let kmStable := (grid ++ edges).flatMap fun x =>
    match x with
    | [ar, ag, ab, br, bg, bb, t] =>
      let args := " ".intercalate (x.map hex32)
      [s!"pigment pg_km_stable_r {args} {hex32 (kmStableR o ar ag ab br bg bb t)}",
       s!"pigment pg_km_stable_g {args} {hex32 (kmStableG o ar ag ab br bg bb t)}",
       s!"pigment pg_km_stable_b {args} {hex32 (kmStableB o ar ag ab br bg bb t)}"]
    | _ => []
  let bodiesStable := bodies ++ [(0x41159B1B, 0x37E54FBE), (colorArg 1 2 true, colorArg 1 0),
    (colorArg 1 0 true, colorArg 1 0), (colorArg 2 0 true, colorArg 1 0),
    (colorArg 3 0 true, colorArg 1 0), (0x71800000, colorArg 1 0)]
  let bodyStable := bodiesStable.map fun (k, s) =>
    s!"pigment pg_body_stable {hex32 k} {hex32 s} {hex32 (bodyStableR o k s)}"
  ks ++ km ++ body ++ kmStable ++ bodyStable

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
example := @kmStableRProgram_evalWith
example := @kmStableGProgram_evalWith
example := @kmStableBProgram_evalWith
example := @bodyStableProgram_evalWith
example := @stable_edges
example := @stable_counterexample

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
  ⟨"stable_programs_denote_f32_reading", .proven,
    "KoukanEvident.Pigment.kmStableRProgram_evalWith, kmStableGProgram_evalWith, kmStableBProgram_evalWith, bodyStableProgram_evalWith (rfl, every Evidentc.Binary32Ops); programs_checked (decide +kernel)",
    "the four Evidentc.Ir.F32Program programs pg_km_stable_r, pg_km_stable_g, pg_km_stable_b and pg_body_stable return the f32 readings kmStableR, kmStableG, kmStableB and bodyStableR of KoukanEvident.Pigment on every input: the declarations of pg_km and pg_body as above, then the reflectance of the ratio q (k for pg_km) written q < 0 ? sqrt(q) : 1 / ((1 + q) + sqrt(q * (q + 2))), left to right as written, one rounding per literal and operation, the comparison by Binary32Ops.lt and both operands of the choice evaluated"⟩,
  ⟨"stable_ir_lowering_exact", .proven,
    "Evidentc.Ir.F32Program.toRust_evalF32, toWgsl_evalF32, toWgsl_noConstArith; instances KoukanEvident.Pigment.rust_evalF32, wgsl_evalF32, wgsl_noConstArith (programs holds the four)",
    "the Rust and WGSL ASTs of pg_km_stable_r, _g, _b and pg_body_stable return what the programs return on every input for every binary32 interface, and no WGSL +, -, * or / of them is a const-expression"⟩,
  ⟨"stable_edges", .proven, "KoukanEvident.Pigment.stable_edges (decide +kernel, no Lean.ofReduceBool)",
    "under Binary32.rne the stable reflectance is +0 at q = +inf, 1 at q = +0 and q = -0, and a NaN at a NaN, at -1, at the negative number nearest zero and at -inf"⟩,
  ⟨"stable_counterexample", .proven, "KoukanEvident.Pigment.stable_counterexample (decide +kernel, no Lean.ofReduceBool)",
    "under Binary32.rne, at k = 9.350367546081543 (0x41159B1B) and s = 2.733606015681289e-05 (0x37E54FBE), q = 93503.68 (0x47B69FD7), pg_body is -0.0078125 (0xBC000000) and pg_body_stable is 0x36B36D2E (5.347326e-06), which crate/tests/pigment.rs stable_counterexample asserts bit for bit; that it is the correctly rounded real value was computed with exact arithmetic outside this repository (not proven here)"⟩,
  ⟨"stable_reading_cpu", .tested,
    "crate/tests/pigment.rs stable_matches_candidate_c, stable_guard, stable_counterexample, stable_error_on_a_grid (cargo test --release, rustc 1.97.1, x86_64-unknown-linux-gnu)",
    "pg_body_stable(q, 1) equals the hand-written f32 candidate C with its guard bit for bit on every f32 bit pattern q (NaN: both NaN); pg_body_stable and pg_km_stable_r, _g, _b equal it at the ratio of the CPU reading of the original on the in-range and edge inputs of reading_cpu; the guard values of stable_edges and NaN at the negative values tried; on every 64th f32 q in [0, 2^17] pg_body_stable(q, 1) is in (0, 1], never increases, and is at most 4 ULP from the real R(q) evaluated in f64 and rounded to f32 (an approximate oracle; a measurement on these inputs, not a bound)"⟩,
  ⟨"stable_model_matches_generated", .tested, "crate/tests/pigment.rs model_vectors_equal_generated against `lake exe generate pigment-vectors` (compiled Lean evaluation under Binary32.rne)",
    "the model's bits equal the generated Rust's on the 2339 results of pg_km_stable_r, _g, _b and pg_body_stable (NaN: both NaN)"⟩,
  ⟨"stable_cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs pigment_stable_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); in-range inputs: pg_km_stable_r, _g, _b on the 1,095,451 in-range inputs of cpu_gpu_measured, pg_body_stable on its 1,481,253 values and on s = 1 with k every 256th f32 bit pattern from 0 to 2^17 (6,199,848 results in all); edge inputs: 279,936 for pg_km_stable, 2,089,011 results for pg_body_stable (the 49 pairs and every 1024th negative f32 bit pattern at s = 1)",
    "the generated WESL equals the generated Rust bit for bit on every in-range result (NaN: both NaN; asserted); the edge results are printed, not compared"⟩,
  ⟨"stable_sqrt_of_negative_on_gpu", .unknown, "not established beyond lavapipe",
    "the guard returns sqrt(q) for q < 0, a NaN under IEEE 754 and in Rust; WGSL does not guarantee a NaN for sqrt outside its domain and lets an implementation assume that no value is a NaN or an infinity, so on another driver the WESL's value for q < 0, q = +inf or a NaN may differ"⟩,
  ⟨"stable_large_q", .unknown, "not established; pinned by the vectors at q = 2^100 only",
    "above about q = 1.84e19 (the square root of the largest f32) q * (q + 2) overflows to +inf and pg_body_stable and pg_km_stable_r, _g, _b return +0, where the real reflectance is about 1 / (2 q); the distance from the real value for q in (2^17, 1.84e19] is not measured here"⟩,
  ⟨"stable_negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: the guard q < 0 -> q < -3 in pg_body_stable fails exactly model_vectors_equal_generated, stable_guard and stable_matches_candidate_c; k + 2 -> k + 2.01 under the square root of pg_km_stable_g fails exactly model_vectors_equal_generated and stable_matches_candidate_c"⟩,
  ⟨"not_ported", .unknown, "not ported",
    "pg_film (it needs tanh), pg_blend, pg_lay and the other functions of pigment.wgsl; the Pigment struct (pg_body takes its k and s of one channel)"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"real_error_bound", .unknown, "not proved", "no bound of the f32 result against the same formula over the real numbers; the test prints the measured largest differences only"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed pigmentClaims []

def pigmentManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "Kubelka–Munk pigment mixing, from koukan-art's painting-style shaders (pigment.wgsl): pg_ks(r) = (1 - c) * (1 - c) / (2 * c) with c = clamp(r, 0.005, 0.995), per channel; pg_km(a, b, t) = (1 + k - sqrt(k * k + 2 * k)) * w with w = max(1, max(max(max(a.r, a.g), max(a.b, b.r)), max(b.g, b.b))) and k = mix(pg_ks(a / w), pg_ks(b / w), t), one function per output channel (pg_km_r, _g, _b); pg_body(k, s) = 1 + q - sqrt(q * q + 2 * q) with q = k / max(s, 1e-4), per channel (k and s of one channel of the original's Pigment struct); pg_km_stable_r, _g, _b and pg_body_stable, not in the original: the same with the reflectance written q < 0 ? sqrt(q) : 1 / ((1 + q) + sqrt(q * (q + 2))) (for q >= 0 the real number 1 + q - sqrt(q * q + 2 * q) by the identity (1 + q)^2 - (q^2 + 2 q) = 1, proven over the reals in lean/km-real: refl_eq_reflB and reflC_eq_reflB); over f32 with one rounding per literal and operation; max, clamp and mix by their WGSL definitions"),
    ("original", Json.str "original koukan-art sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-art/shaders/pigment.wgsl (git blob 9b0534832b7e92f18e8a851b2ee6b4fd1e00fb33; pg_ks, pg_km and pg_body with the struct Pigment; a hand copy is crate/tests/pigment_original.wgsl)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 pigmentClaims)]

end PigmentGen

/-- The commands `pigment-rust`, `pigment-wesl`, `pigment-manifest` and `pigment-vectors`. -/
def pigmentCommands : List (String × IO UInt32) :=
  areaCommands "pigment" pigmentRustModule pigmentWeslModule pigmentManifest pigmentVectorLines
