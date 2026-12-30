import KoukanFormal.Water
/-!
Small pools, stepped by the model with exact fractions, for the tests of the Rust code. All numbers have few binary digits, so
that `f32` can hold them and must give the same ones.
-/
open KoukanFormal

def side : Nat := 7

def field (cells : Array Rat) (i j : Nat) : Rat := cells.getD (j * side + i) 0

def cells (f : Nat → Nat → Rat) : Array Rat :=
  .ofFn fun k : Fin (side * side) => f (k.val % side) (k.val / side)

/-- Some number that depends on the cell -/
def pick (seed i j : Nat) (from_ : List Rat) : Rat :=
  from_.getD ((seed * 7919 + i * 31 + j * 17 + i * j * 13 + i * i * 7 + j * j * 3) % 1009 % from_.length) 0

def line (name : String) (cells : Array Rat) : IO Unit :=
  IO.println s!"{name} {" ".intercalate (cells.toList.map toString)}"

def main : IO Unit := do
  IO.println "# Written by the reference model (formal/generate.sh), not by the Rust code. Do not edit."
  IO.println s!"# {side} cells a side, row by row: what is kept, the heights now and before, and then those after each of 4 steps"
  for seed in [1, 2, 3, 4] do
    let keep := cells fun i j => pick seed i j [1 / 2, 3 / 4, 0, 1 / 4, 1]
    let wet (f : Nat → Nat → Rat) := cells fun i j =>
      if field keep i j = 0 ∨ i = 0 ∨ j = 0 ∨ i + 1 = side ∨ j + 1 = side then (if seed = 4 then f i j else 0) else f i j
    let mut now := wet fun i j => pick (seed + 10) i j [3, 0, -2, 7, -5, 1, 0]
    let mut before := wet fun i j => pick (seed + 20) i j [0, -1, 4, 0, -6, 2]
    line "keep" keep
    line "now" now
    line "before" before
    for _ in [0:4] do
      let after := cells (next side (field keep) (field now) (field before))
      before := now
      now := after
      line "after" now
