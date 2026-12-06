import KoukanEvident.Kernel

/-!
# The Rust and WGSL ASTs of the `Evidentc.Ir` programs

Each AST is the output of the lowering of evidentc on a program of `Kernel.lean`. The
theorems compose the lowering theorems (`Evidentc.Ir.Program.toRust_eval`,
`Evidentc.Ir.Program.toWgsl_eval`, for every checked program) with the `_eval` theorems of
the programs: each AST returns the model's value on every argument list of the right shape,
under the AST semantics of evidentc (`Evidentc.Rust.U32FnDef.eval`,
`Evidentc.Wgsl.U32FnDef.eval`).
-/

namespace KoukanEvident

open Evidentc

def nextS0FnName : String := "xoshiro128pp_next_s0"
def nextS0Rust : Rust.U32FnDef := nextS0Program.toRust nextS0FnName
def nextS0Wgsl : Wgsl.U32FnDef := nextS0Program.toWgsl nextS0FnName

theorem nextS0Rust_eval (s : State) : nextS0Rust.eval [s.s0, s.s1, s.s3] = some ((step s).s0) := by
  rw [nextS0Rust, Ir.Program.toRust_eval _ _ nextPrograms_checked.1]
  exact nextS0Program_eval s

theorem nextS0Wgsl_eval (s : State) : nextS0Wgsl.eval [s.s0, s.s1, s.s3] = some ((step s).s0) := by
  rw [nextS0Wgsl, Ir.Program.toWgsl_eval _ _ nextPrograms_checked.1]
  exact nextS0Program_eval s

def nextS1FnName : String := "xoshiro128pp_next_s1"
def nextS1Rust : Rust.U32FnDef := nextS1Program.toRust nextS1FnName
def nextS1Wgsl : Wgsl.U32FnDef := nextS1Program.toWgsl nextS1FnName

theorem nextS1Rust_eval (s : State) : nextS1Rust.eval [s.s0, s.s1, s.s2] = some ((step s).s1) := by
  rw [nextS1Rust, Ir.Program.toRust_eval _ _ nextPrograms_checked.2.1]
  exact nextS1Program_eval s

theorem nextS1Wgsl_eval (s : State) : nextS1Wgsl.eval [s.s0, s.s1, s.s2] = some ((step s).s1) := by
  rw [nextS1Wgsl, Ir.Program.toWgsl_eval _ _ nextPrograms_checked.2.1]
  exact nextS1Program_eval s

def nextS2FnName : String := "xoshiro128pp_next_s2"
def nextS2Rust : Rust.U32FnDef := nextS2Program.toRust nextS2FnName
def nextS2Wgsl : Wgsl.U32FnDef := nextS2Program.toWgsl nextS2FnName

theorem nextS2Rust_eval (s : State) : nextS2Rust.eval [s.s0, s.s1, s.s2] = some ((step s).s2) := by
  rw [nextS2Rust, Ir.Program.toRust_eval _ _ nextPrograms_checked.2.2.1]
  exact nextS2Program_eval s

theorem nextS2Wgsl_eval (s : State) : nextS2Wgsl.eval [s.s0, s.s1, s.s2] = some ((step s).s2) := by
  rw [nextS2Wgsl, Ir.Program.toWgsl_eval _ _ nextPrograms_checked.2.2.1]
  exact nextS2Program_eval s

def nextS3FnName : String := "xoshiro128pp_next_s3"
def nextS3Rust : Rust.U32FnDef := nextS3Program.toRust nextS3FnName
def nextS3Wgsl : Wgsl.U32FnDef := nextS3Program.toWgsl nextS3FnName

theorem nextS3Rust_eval (s : State) : nextS3Rust.eval [s.s1, s.s3] = some ((step s).s3) := by
  rw [nextS3Rust, Ir.Program.toRust_eval _ _ nextPrograms_checked.2.2.2]
  exact nextS3Program_eval s

theorem nextS3Wgsl_eval (s : State) : nextS3Wgsl.eval [s.s1, s.s3] = some ((step s).s3) := by
  rw [nextS3Wgsl, Ir.Program.toWgsl_eval _ _ nextPrograms_checked.2.2.2]
  exact nextS3Program_eval s

def xorshift32FnName : String := "xorshift32_step"
def xorshift32Rust : Rust.U32FnDef := xorshift32Program.toRust xorshift32FnName
def xorshift32Wgsl : Wgsl.U32FnDef := xorshift32Program.toWgsl xorshift32FnName

theorem xorshift32Rust_eval (x : BitVec 32) : xorshift32Rust.eval [x] = some (xorshift32 x) := by
  rw [xorshift32Rust, Ir.Program.toRust_eval _ _ xorshiftPrograms_checked.1]
  exact xorshift32Program_eval x

theorem xorshift32Wgsl_eval (x : BitVec 32) : xorshift32Wgsl.eval [x] = some (xorshift32 x) := by
  rw [xorshift32Wgsl, Ir.Program.toWgsl_eval _ _ xorshiftPrograms_checked.1]
  exact xorshift32Program_eval x

def xorshift64LoFnName : String := "xorshift64_lo"
def xorshift64LoRust : Rust.U32FnDef := xorshift64LoProgram.toRust xorshift64LoFnName
def xorshift64LoWgsl : Wgsl.U32FnDef := xorshift64LoProgram.toWgsl xorshift64LoFnName

theorem xorshift64LoRust_eval (z : BitVec 64) : xorshift64LoRust.eval [lo z, hi z] = some (lo (xorshift64 z)) := by
  rw [xorshift64LoRust, Ir.Program.toRust_eval _ _ xorshiftPrograms_checked.2.1]
  exact xorshift64LoProgram_eval z

theorem xorshift64LoWgsl_eval (z : BitVec 64) : xorshift64LoWgsl.eval [lo z, hi z] = some (lo (xorshift64 z)) := by
  rw [xorshift64LoWgsl, Ir.Program.toWgsl_eval _ _ xorshiftPrograms_checked.2.1]
  exact xorshift64LoProgram_eval z

def xorshift64HiFnName : String := "xorshift64_hi"
def xorshift64HiRust : Rust.U32FnDef := xorshift64HiProgram.toRust xorshift64HiFnName
def xorshift64HiWgsl : Wgsl.U32FnDef := xorshift64HiProgram.toWgsl xorshift64HiFnName

theorem xorshift64HiRust_eval (z : BitVec 64) : xorshift64HiRust.eval [lo z, hi z] = some (hi (xorshift64 z)) := by
  rw [xorshift64HiRust, Ir.Program.toRust_eval _ _ xorshiftPrograms_checked.2.2]
  exact xorshift64HiProgram_eval z

theorem xorshift64HiWgsl_eval (z : BitVec 64) : xorshift64HiWgsl.eval [lo z, hi z] = some (hi (xorshift64 z)) := by
  rw [xorshift64HiWgsl, Ir.Program.toWgsl_eval _ _ xorshiftPrograms_checked.2.2]
  exact xorshift64HiProgram_eval z


/-! ## The programs with wrapping `+`, `*` and `rotl` -/

def outputRust : Rust.U32FnDef := outputProgram.toRust "xoshiro128pp_output"
def outputWgsl : Wgsl.U32FnDef := outputProgram.toWgsl "xoshiro128pp_output"

theorem outputRust_eval (s : State) : outputRust.eval [s.s0, s.s3] = some (output s) := by
  rw [outputRust, Ir.Program.toRust_eval _ _ arithPrograms_checked.1]
  exact outputProgram_eval s

theorem outputWgsl_eval (s : State) : outputWgsl.eval [s.s0, s.s3] = some (output s) := by
  rw [outputWgsl, Ir.Program.toWgsl_eval _ _ arithPrograms_checked.1]
  exact outputProgram_eval s

def seedS0Rust : Rust.U32FnDef := seedS0Program.toRust "xoshiro128pp_seed_s0"
def seedS0Wgsl : Wgsl.U32FnDef := seedS0Program.toWgsl "xoshiro128pp_seed_s0"

theorem seedS0Rust_eval (seed : BitVec 64) :
    seedS0Rust.eval [lo seed, hi seed] = some (seedState seed).s0 := by
  rw [seedS0Rust, Ir.Program.toRust_eval _ _ arithPrograms_checked.2.1]
  exact seedS0Program_eval seed

theorem seedS0Wgsl_eval (seed : BitVec 64) :
    seedS0Wgsl.eval [lo seed, hi seed] = some (seedState seed).s0 := by
  rw [seedS0Wgsl, Ir.Program.toWgsl_eval _ _ arithPrograms_checked.2.1]
  exact seedS0Program_eval seed

def seedS1Rust : Rust.U32FnDef := seedS1Program.toRust "xoshiro128pp_seed_s1"
def seedS1Wgsl : Wgsl.U32FnDef := seedS1Program.toWgsl "xoshiro128pp_seed_s1"

theorem seedS1Rust_eval (seed : BitVec 64) :
    seedS1Rust.eval [lo seed, hi seed] = some (seedState seed).s1 := by
  rw [seedS1Rust, Ir.Program.toRust_eval _ _ arithPrograms_checked.2.2.1]
  exact seedS1Program_eval seed

theorem seedS1Wgsl_eval (seed : BitVec 64) :
    seedS1Wgsl.eval [lo seed, hi seed] = some (seedState seed).s1 := by
  rw [seedS1Wgsl, Ir.Program.toWgsl_eval _ _ arithPrograms_checked.2.2.1]
  exact seedS1Program_eval seed

def seedS2Rust : Rust.U32FnDef := seedS2Program.toRust "xoshiro128pp_seed_s2"
def seedS2Wgsl : Wgsl.U32FnDef := seedS2Program.toWgsl "xoshiro128pp_seed_s2"

theorem seedS2Rust_eval (seed : BitVec 64) :
    seedS2Rust.eval [lo seed, hi seed] = some (seedState seed).s2 := by
  rw [seedS2Rust, Ir.Program.toRust_eval _ _ arithPrograms_checked.2.2.2.1]
  exact seedS2Program_eval seed

theorem seedS2Wgsl_eval (seed : BitVec 64) :
    seedS2Wgsl.eval [lo seed, hi seed] = some (seedState seed).s2 := by
  rw [seedS2Wgsl, Ir.Program.toWgsl_eval _ _ arithPrograms_checked.2.2.2.1]
  exact seedS2Program_eval seed

def seedS3Rust : Rust.U32FnDef := seedS3Program.toRust "xoshiro128pp_seed_s3"
def seedS3Wgsl : Wgsl.U32FnDef := seedS3Program.toWgsl "xoshiro128pp_seed_s3"

theorem seedS3Rust_eval (seed : BitVec 64) :
    seedS3Rust.eval [lo seed, hi seed] = some (seedState seed).s3 := by
  rw [seedS3Rust, Ir.Program.toRust_eval _ _ arithPrograms_checked.2.2.2.2.1]
  exact seedS3Program_eval seed

theorem seedS3Wgsl_eval (seed : BitVec 64) :
    seedS3Wgsl.eval [lo seed, hi seed] = some (seedState seed).s3 := by
  rw [seedS3Wgsl, Ir.Program.toWgsl_eval _ _ arithPrograms_checked.2.2.2.2.1]
  exact seedS3Program_eval seed

def mixLoRust : Rust.U32FnDef := mixLoProgram.toRust "splitmix64_mix_lo"
def mixLoWgsl : Wgsl.U32FnDef := mixLoProgram.toWgsl "splitmix64_mix_lo"

theorem mixLoRust_eval (z : BitVec 64) : mixLoRust.eval [lo z, hi z] = some (lo (mix64 z)) := by
  rw [mixLoRust, Ir.Program.toRust_eval _ _ arithPrograms_checked.2.2.2.2.2.1]
  exact mixLoProgram_eval z

theorem mixLoWgsl_eval (z : BitVec 64) : mixLoWgsl.eval [lo z, hi z] = some (lo (mix64 z)) := by
  rw [mixLoWgsl, Ir.Program.toWgsl_eval _ _ arithPrograms_checked.2.2.2.2.2.1]
  exact mixLoProgram_eval z

def mixHiRust : Rust.U32FnDef := mixHiProgram.toRust "splitmix64_mix_hi"
def mixHiWgsl : Wgsl.U32FnDef := mixHiProgram.toWgsl "splitmix64_mix_hi"

theorem mixHiRust_eval (z : BitVec 64) : mixHiRust.eval [lo z, hi z] = some (hi (mix64 z)) := by
  rw [mixHiRust, Ir.Program.toRust_eval _ _ arithPrograms_checked.2.2.2.2.2.2.1]
  exact mixHiProgram_eval z

theorem mixHiWgsl_eval (z : BitVec 64) : mixHiWgsl.eval [lo z, hi z] = some (hi (mix64 z)) := by
  rw [mixHiWgsl, Ir.Program.toWgsl_eval _ _ arithPrograms_checked.2.2.2.2.2.2.1]
  exact mixHiProgram_eval z

def unitOfRust : Rust.U32FnDef := unitOfProgram.toRust "unit_of_numerator"
def unitOfWgsl : Wgsl.U32FnDef := unitOfProgram.toWgsl "unit_of_numerator"

theorem unitOfRust_eval (key : BitVec 64) :
    ∃ w, unitOfRust.eval [lo key, hi key] = some w ∧ w.toNat = unitOfNumerator key := by
  rw [unitOfRust, Ir.Program.toRust_eval _ _ arithPrograms_checked.2.2.2.2.2.2.2.1]
  exact unitOfProgram_eval key

theorem unitOfWgsl_eval (key : BitVec 64) :
    ∃ w, unitOfWgsl.eval [lo key, hi key] = some w ∧ w.toNat = unitOfNumerator key := by
  rw [unitOfWgsl, Ir.Program.toWgsl_eval _ _ arithPrograms_checked.2.2.2.2.2.2.2.1]
  exact unitOfProgram_eval key

def mix32Rust : Rust.U32FnDef := mix32Program.toRust "mix32"
def mix32Wgsl : Wgsl.U32FnDef := mix32Program.toWgsl "mix32"

theorem mix32Rust_eval (x : BitVec 32) : mix32Rust.eval [x] = some (mix32 x) := by
  rw [mix32Rust, Ir.Program.toRust_eval _ _ arithPrograms_checked.2.2.2.2.2.2.2.2]
  exact mix32Program_eval x

theorem mix32Wgsl_eval (x : BitVec 32) : mix32Wgsl.eval [x] = some (mix32 x) := by
  rw [mix32Wgsl, Ir.Program.toWgsl_eval _ _ arithPrograms_checked.2.2.2.2.2.2.2.2]
  exact mix32Program_eval x

end KoukanEvident
