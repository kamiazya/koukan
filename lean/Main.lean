import KoukanEvident.Gen.Rng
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

/-!
Generator. Prints the Rust module, the WESL module, the claims manifest and test vectors.

The random-number module (`KoukanEvident.Lower`, `KoukanEvident.Array`, `KoukanEvident.F32`) is
printed from Rust and WGSL ASTs plus fixed text, with its manifest, vectors and static cost, by
`KoukanEvident.Gen.Rng`.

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

/-- Every command, in the order of the usage message: the name `generate` dispatches on, and the
action that prints its output and returns the exit code. -/
def commands : List (String × IO UInt32) :=
  rngCommands ++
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
