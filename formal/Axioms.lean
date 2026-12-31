import KoukanFormal
import Main
import Lean.Elab.Command
/-!
Fails if a declaration of the model, named here or not, rests on more than the three axioms of Lean's own logic, if a file of
the model is left out, or if one of the main theorems is gone. `check.sh` runs it. It is no part of the library: with the
modules of Lean that it needs, leanchecker crashed.
-/
open Lean

run_cmd
  let env ← getEnv
  for file in ← System.FilePath.walkDir "KoukanFormal" do
    unless file.extension == some "lean" do continue
    let module := (file.withExtension "").components.foldl .str .anonymous
    unless env.header.moduleNames.contains module do logError m!"{file} is not imported"
  let mut theorems := 0
  for (name, info) in env.constants.map₁.toList do
    let some i := env.getModuleIdxFor? name | continue
    unless [`KoukanFormal, `Main].contains env.header.moduleNames[i.toNat]!.getRoot do continue
    if info matches .thmInfo _ then theorems := theorems + 1
    let others := (← collectAxioms name).filter (· ∉ [``propext, ``Classical.choice, ``Quot.sound])
    unless others.isEmpty do logError m!"{name} rests on {others}"
  -- If the modules get other names, the loop must not look at nothing and pass
  if theorems < 25 then logError m!"only {theorems} theorems were looked at"

-- The main theorems are still there: a name that does not exist is an error
open KoukanFormal in
example : List Name := [
    ``energy_step, ``energy_lower, ``bounded, ``IsDrop.dry]
