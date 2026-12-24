import KoukanEvident.Sumi
import KoukanEvident.Gen.Support
import Evidentc

/-!
The sumi area of the generator (`lake exe generate sumi-*`): the Rust and WESL modules, the test
vectors, the claims and the manifest of `KoukanEvident.Sumi`. The names stay in the root
namespace, as they were in `Main`.
-/

open KoukanEvident Evidentc

/-! ## The ink of the sumi medium -/

section SumiGen
open KoukanEvident.Sumi

def sumiRustModule : String :=
  "//! The ink of koukan-art's sumi (ink wash) medium: `paper * wash * exp(-v * K)` per channel of\n" ++
  "//! linear RGB, `K = ln(SUMI_PAPER / SUMI_INK)` (Beer–Lambert; `sumi_ink_r`, `_g`, `_b`). `exp`\n" ++
  "//! is evidentc's f32 program `Evidentc.Ir.Exp.program`, with its argument clamped to [-87, 87]\n" ++
  "//! (+0 where `-87 < -v * K` is false, NaN `v` included). Generated from a Lean model by\n" ++
  "//! koukan-evident through the shared IR of evidentc; do not edit. Claims: sumi-manifest.json.\n\n" ++
  "\n\n".intercalate (channels.map fun c => "#[must_use]\n" ++ (rust c).print) ++ "\n"

def sumiWeslModule : String :=
  "// The ink of koukan-art's sumi (ink wash) medium: paper * wash * exp(-v * K) per channel of\n" ++
  "// linear RGB, K = ln(SUMI_PAPER / SUMI_INK) (Beer–Lambert; sumi_ink_r, _g, _b). exp is\n" ++
  "// evidentc's f32 program Evidentc.Ir.Exp.program, with its argument clamped to [-87, 87] (+0\n" ++
  "// where -87 < -v * K is false, NaN v included). Generated from a Lean model by koukan-evident\n" ++
  "// through the shared IR of evidentc; do not edit. Claims: sumi-manifest.json. WGSL only; no\n" ++
  "// WESL-only syntax.\n\n" ++
  "\n\n".intercalate (channels.map fun c => (wgsl c).print) ++ "\n"

/-- 38 values of `v` outside `[0, 1]`: where the bit construction of `exp` wrapped before the
clamp (the first `+inf`, the real value above `f32::MAX`, the first `-0` and the first negative
value for each channel, numpy float32 emulation), where its reduction stopped reducing (`-0`, then
a NaN for red, and a larger `v`), the infinities, `±f32::MAX`, the smallest normal and subnormal
numbers with both signs, three NaNs, and for each channel the two `v` around each edge of the clamp
(`(-v) · K_c` reaching `-87`, and `87`). -/
def sumiEdges : List (BitVec 32) :=
  [0xC1D9BD3C, 0xC1DA97F6, 0xC1DB727C, 0xC1DD27BB, 0xC1DFE8A7, 0xC1E0C986, 0xC1E1AA65, 0xC1E36BEE,
   0xC1F5AA30, 0xC1F6A0C5, 0xC1F79759, 0xC1F984B6,
   0x545A97E5, 0x545A97E6, 0x5F000000,
   0x7F800000, 0xFF800000, 0x7F7FFFFF, 0xFF7FFFFF, 0x00800000, 0x80800000, 0x00000001, 0x80000001,
   0x7FC00000, 0xFFC00000, 0x7F800001,
   0x41D6593E, 0x41D6593F, 0xC1D6593E, 0xC1D6593F, 0x41DC6C1A, 0x41DC6C1B, 0xC1DC6C1A, 0xC1DC6C1B,
   0x41F1D6BF, 0x41F1D6C0, 0xC1F1D6BF, 0xC1F1D6C0]

#guard sumiEdges.length = 38

/-- `sumi c paper wash v result`: the model's bits (`Binary32.rne`) for each channel, on 513
values of `v` spread over the bit patterns of `[0, 1]` (`i · 0x3F800000 / 512`) and the 38 of
`sumiEdges`, with the original's paper constant of the channel and `wash` = 1 and 0.3. -/
def sumiVectorLines (_ : Unit) : List String :=
  channels.flatMap fun c =>
    let paper := Binary32.rne.ofDecimal c.paperM c.constE
    let k := Binary32.rne.ofDecimal c.kM c.kE
    let vs : List (BitVec 32) :=
      (List.range 513).map (fun i => BitVec.ofNat 32 (i * 0x3F800000 / 512)) ++ sumiEdges
    [Binary32.rne.ofDecimal 1 0, Binary32.rne.ofDecimal 3 1].flatMap fun wash =>
      vs.map fun v =>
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
example := @ink_of_within
example := @ink_zero_below
example := @ink_of_nan
example := @ink_not_negative

def sumiClaims : List Claim := [
  ⟨"ir_programs_denote_f32_reading", .proven,
    "KoukanEvident.Sumi.program_evalWith (every Evidentc.Binary32Ops), program_eval; programs_checked (decide)",
    "the Evidentc.Ir.F32Program programs sumi_ink_r, sumi_ink_g, sumi_ink_b (paper, wash, v: f32) return (paper * wash) * exp_ir(x) where -87 < a and +0 otherwise, with a = (-v) * K_c and x = a clamped to [-87, 87] (x = -87 where -87 < a is false, a NaN a included), where exp_ir is evidentc's f32 program Evidentc.Ir.Exp.program (Evidentc.Ir.Exp.value) and every literal and operation is rounded once; none where exp_ir has none"⟩,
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
  ⟨"clamp_unchanged_in_contract", .proven,
    "KoukanEvident.Sumi.ink_of_within (every Evidentc.Binary32Ops); its premise -87 < (-v) * K_c < 87 for every f32 v in [0, 1] (bits 0x00000000 to 0x3f800000) tested by crate/tests/sumi.rs ink_every_f32_v (rustc 1.97.1, x86_64-unknown-linux-gnu)",
    "where -87 < (-v) * K_c < 87 the clamp changes nothing: the result is (paper * wash) * exp_ir((-v) * K_c), the program without the clamp. Every f32 v in [0, 1] is such a v, so there the bits are those of the earlier program (the other claims on [0, 1] are unchanged)"⟩,
  ⟨"ink_zero_below", .proven, "KoukanEvident.Sumi.ink_zero_below; exp_limits (decide +kernel)",
    "under Binary32.rne, wherever -87 < (-v) * K_c is false (v from about 26.79, 27.55, 30.23 up for r, g, b, and +inf) every channel returns exactly +0 for every paper and wash. The real value paper * wash * e^((-v) K) is then below e^-87 paper wash (e^-87 is about 1.6e-38); the earlier program returned -0 or a NaN from v = 3.7554050e12 (red) on"⟩,
  ⟨"ink_nan", .proven, "KoukanEvident.Sumi.ink_of_nan",
    "under Binary32.rne, a NaN v gives +0 in every channel, for every paper and wash (chosen as for the heaps of the stroke marks; the original's exp would give a NaN)"⟩,
  ⟨"ink_above_top", .tested, "crate/tests/sumi.rs ink_every_f32_v, ink_edge_points (rustc 1.97.1, x86_64-unknown-linux-gnu): every f32 bit pattern v per channel",
    "where (-v) * K_c ≥ 87 (v from about -26.79, -27.55, -30.23 down for r, g, b, and -inf; a density the shader's clamp of v to [0, 1] excludes) the transmittance is exp_ir(87), about 6.08e37, finite and positive: the original's direction (large values) without its +inf, so paper * wash = 0 gives +0 and not the NaN of 0 * inf. The earlier program returned +inf, then -0 and negative values, from about v = -27.2174 (red) down"⟩,
  ⟨"ink_not_negative", .proven, "KoukanEvident.Sumi.ink_not_negative (with mul_notNeg, notNeg_ofNat)",
    "under Binary32.rne, for paper and wash finite with the sign bit clear and every v (NaN included), every channel returns a value that is not a NaN and has its sign bit clear (+0, a positive number or +inf), given the premise that exp_ir of the clamped exponent is finite and positive (not zero, sign bit clear) wherever -87 < (-v) * K_c. A paper or wash of -0 is outside the statement: (-0) * wash is -0"⟩,
  ⟨"exp_positive_every_v", .tested, "crate/tests/sumi.rs ink_every_f32_v (rustc 1.97.1, x86_64-unknown-linux-gnu): every f32 bit pattern v (4294967296) per channel",
    "the premise of ink_not_negative: with paper = wash = 1, where the result is the transmittance itself, it is finite and positive wherever -87 < (-v) * K_c, and +0 elsewhere. With paper = wash = f32::MAX (paper * wash = +inf) and paper = wash = 0 no result is a NaN or has its sign bit set. On the binary32 reading only through rust_f32_is_rne; the model's own values are compared at the 38 edge points of model_matches_generated"⟩,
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
  ⟨"model_matches_generated", .tested, "crate/tests/sumi.rs against `lake exe generate sumi-vectors` (compiled Lean evaluation under Binary32.rne): 3 channels × 2 wash values × (513 v spread over the bit patterns of [0, 1] and 38 v outside it: the edges of the clamp, where the earlier program wrapped, infinities, extreme normal and subnormal numbers, NaNs)",
    "the model's bits equal the generated Rust's on these 3306 inputs, which tests rust_f32_is_rne there"⟩,
  ⟨"cpu_gpu_measured", .tested,
    "crate/tests/gpu.rs sumi_on_gpu (cargo test --release --features gpu-test, wgpu 30.0.2, Vulkan) on Mesa lavapipe: mesa-vulkan-drivers 25.2.8-0ubuntu0.24.04.5, adapter llvmpipe (LLVM 20.1.2, 256 bits); inputs: every 256th f32 bit pattern v in [0, 1] and 1.0 with paper = wash = 1 (4161537), and 2^20 random (paper, wash, v) in [0, 1]^3",
    "on lavapipe only, the WESL sumi_ink_r, _g, _b equal the generated Rust bit for bit on all 15630339 results of these inputs, not on every f32: at v = 0x3f0c7e05 (sumi_ink_g) and v = 0x3df6a13e (sumi_ink_b), with paper = wash = 1, they are 1 ULP apart (sumi_points_on_gpu, which asserts at most 1 ULP at these two v)"⟩,
  ⟨"original_gpu_measured", .refuted,
    "an observation, printed and not asserted: crate/tests/gpu.rs sumi_on_gpu, same run, the original line (crate/tests/sumi_original.wgsl, a verbatim copy in a function) on lavapipe against its CPU reference (Rust f32 exp and ln); the numbers of the recorded run are in README",
    "the original line returns the bits of its CPU reference on lavapipe. False in the recorded run: most of the 15630339 results differ. Not asserted, because WGSL leaves exp and log to the implementation within a few ULP: a conforming driver whose exp and log happen to round like the CPU's would fail an assert of a difference, and one with other roundings an assert of the recorded counts or distances. So the original's bits depend on the GPU's exp and log, while the generated code's GPU bits are asserted equal to its Rust on lavapipe on the inputs of sumi_on_gpu (cpu_gpu_measured)"⟩,
  ⟨"outputs_parse", .tested, "check.sh: cargo build with RUSTFLAGS=-D warnings (rustc 1.97.1); naga-cli 30.0.2 on src/sumi.wesl and on crate/tests/sumi_original.wgsl",
    "the emitted Rust compiles without warnings, and the emitted WESL and the copy of the original line validate as WGSL modules with this naga"⟩,
  ⟨"negative_controls", .tested, "check.sh, on copies of the generated files",
    "CPU: changing K of sumi_ink_r from 3.2470467 to 3.2470472, or (-v) to (v) in sumi_ink_b, or removing the upper clamp of sumi_ink_b, or returning -0 instead of +0 below the clamp in sumi_ink_g, fails crate/tests/sumi.rs. GPU (lavapipe): changing K of sumi_ink_g from 3.1575754 to 3.1575760 in src/sumi.wesl makes sumi_on_gpu report mismatches. Says nothing about other changes"⟩,
  ⟨"other_gpus", .unknown, "not tested", "the WESL on any driver or GPU other than lavapipe"⟩,
  ⟨"rest_of_sumi", .unknown, "not ported: needs f32 comparisons, vectors, textures and more (README, GAPS.md 24 to 28)",
    "anything about the rest of fs_sumi (the ink density v, the wash, the paper fibre, the seal)"⟩
]

-- No two claims share an id (evidentc's `claimsWellFormed`; no build-profile claims here).
#guard claimsWellFormed sumiClaims []

def sumiManifest (evidentcRev : String) : String :=
  Json.objectLines 0 [
    ("model", Json.str "the ink of koukan-art's sumi medium (fs_sumi): color = paper * wash * exp(-v * log(SUMI_PAPER / SUMI_INK)) per channel of linear RGB (Beer–Lambert), SUMI_PAPER = (0.90, 0.87, 0.80), SUMI_INK = (0.035, 0.037, 0.045); exp is evidentc's f32 program Evidentc.Ir.Exp.program and the constant log is a literal; outside the original's range of v the exponent is clamped to [-87, 87], and the result is +0 where -87 < exponent is false (NaN v included)"),
    ("original", Json.str "original koukan sources 7f08981e83693d7d9cef3687ff104f9676429bce, koukan-art/shaders/sumi.wgsl (line 470)"),
    ("evidentc", Json.str s!"git {evidentcRev}"),
    ("claims", claimsJson 1 sumiClaims)]

end SumiGen

/-- The commands `sumi-rust`, `sumi-wesl`, `sumi-manifest` and `sumi-vectors`. -/
def sumiCommands : List (String × IO UInt32) :=
  areaCommands "sumi" sumiRustModule sumiWeslModule sumiManifest sumiVectorLines
