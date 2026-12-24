import Evidentc

/-!
Helpers that several areas of the generator share: hex printing of words and hashes, the FNV-1a
hash of the water vectors, the `f32` arguments of the vectors, the evidentc commit that the
manifests record, and the commands of an area. They stay in the root namespace, so every area
names them unqualified.
-/

open Evidentc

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

def hex32 (b : BitVec 32) : String :=
  let s := String.mk (Nat.toDigits 16 b.toNat)
  "".pushn '0' (8 - s.length) ++ s

/-- `k / 2^s` as `f32` bits (exact for the small values used here), negated if `neg`. -/
def colorArg (k s : Nat) (neg : Bool := false) : BitVec 32 :=
  let b := Binary32.rne.div (Binary32.rne.ofDecimal k 0) (Binary32.rne.ofDecimal (2 ^ s) 0)
  if neg then b ^^^ 0x80000000 else b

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

/-- The four commands of an area, `<area>-rust`, `-wesl`, `-manifest` and `-vectors`, each with
the action that prints its output and returns the exit code. `Main` dispatches on the names and
prints them as its usage. The vectors are a function of `Unit` run by
`IO.lazyPure`: a constant, or `vectorLines ()` in the loop, would be computed at every start of the
generator, whatever the command. -/
def areaCommands (area rustModule weslModule : String) (manifest : String → String)
    (vectorLines : Unit → List String) : List (String × IO UInt32) := [
  (s!"{area}-rust", do IO.print rustModule; pure 0),
  (s!"{area}-wesl", do IO.print weslModule; pure 0),
  (s!"{area}-manifest", do IO.println (manifest (← resolvedEvidentcRev)); pure 0),
  (s!"{area}-vectors", do
    for l in ← IO.lazyPure vectorLines do IO.println l
    pure 0)]
