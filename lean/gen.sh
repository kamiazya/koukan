#!/usr/bin/env bash
# Builds the Lean project (the proofs) and writes the generated files into DIR (default:
# ../crates/generated; a relative DIR is taken from this directory): src/lib.rs, src/rng.wesl, manifest.json, tests/vectors.txt and cost.json (the static
# cost of the functions on words), and for the sky
# module src/sky.rs, src/sky.wesl, sky-manifest.json and tests/sky-vectors.txt, and for the
# water surface grid src/water.rs, src/water.wesl, water-manifest.json and tests/water-vectors.txt,
# and for the ink of the sumi medium src/sumi.rs, src/sumi.wesl, sumi-manifest.json and
# tests/sumi-vectors.txt, and for the colour and noise helpers src/color.rs, src/color.wesl,
# color-manifest.json and tests/color-vectors.txt, and for the brush stroke width src/brush.rs,
# src/brush.wesl, brush-manifest.json and tests/brush-vectors.txt, and for the colour grading
# src/grading.rs, src/grading.wesl, grading-manifest.json and tests/grading-vectors.txt, and for the
# stroke marks src/marks.rs, src/marks.wesl, marks-manifest.json and tests/marks-vectors.txt, and
# for the tone steps of a woodblock print src/print.rs, src/print.wesl, print-manifest.json and
# tests/print-vectors.txt, and for the pond reflection src/pond.rs, src/pond.wesl,
# pond-manifest.json and tests/pond-vectors.txt, and for the pigment mixing src/pigment.rs,
# src/pigment.wesl, pigment-manifest.json and tests/pigment-vectors.txt.
#
# The files are first written to a temporary directory in DIR and replace the old ones only after
# every command has succeeded with a non-empty output. If the build, a command or a replacement
# fails, or on SIGHUP, SIGINT or SIGTERM before the replacement starts, the old files stay (a
# failed replacement is undone) and the exit status is not 0; during the replacement these signals
# are ignored. Not covered: SIGKILL, a crash or a power loss during the replacement (each file is
# renamed on its own, so old and new files can be mixed), a failure of the undoing itself (it is
# reported and the old files are kept in the temporary directory), and two runs at once on one DIR.
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.elan/bin:$PATH"
trap 'exit 130' INT # also when only this shell gets the signal
out="${1:-../crates/generated}"
mkdir -p "$out/src" "$out/tests"
# The heaviest modules one at a time (see check.sh's lean step): together they exceed 16 GiB.
lake build KoukanEvident.Grading
lake build KoukanEvident.EnvelopePond
lake build
tmp="$(mktemp -d "$out/.gen.XXXXXX")"
trap 'trap "" HUP INT PIPE TERM; rm -rf "$tmp"' EXIT
dir="$tmp/new"
mkdir -p "$dir/src" "$dir/tests" "$tmp/old/src" "$tmp/old/tests"
set -C # a second command writing the same file fails
lake exe generate rust > "$dir/src/lib.rs"
lake exe generate wesl > "$dir/src/rng.wesl"
lake exe generate manifest > "$dir/manifest.json"
lake exe generate vectors > "$dir/tests/vectors.txt"
lake exe generate cost > "$dir/cost.json"
lake exe generate sky-rust > "$dir/src/sky.rs"
lake exe generate sky-wesl > "$dir/src/sky.wesl"
lake exe generate sky-manifest > "$dir/sky-manifest.json"
lake exe generate sky-vectors > "$dir/tests/sky-vectors.txt"
lake exe generate water-rust > "$dir/src/water.rs"
lake exe generate water-wesl > "$dir/src/water.wesl"
lake exe generate water-manifest > "$dir/water-manifest.json"
lake exe generate water-vectors > "$dir/tests/water-vectors.txt"
lake exe generate sumi-rust > "$dir/src/sumi.rs"
lake exe generate sumi-wesl > "$dir/src/sumi.wesl"
lake exe generate sumi-manifest > "$dir/sumi-manifest.json"
lake exe generate sumi-vectors > "$dir/tests/sumi-vectors.txt"
lake exe generate color-rust > "$dir/src/color.rs"
lake exe generate color-wesl > "$dir/src/color.wesl"
lake exe generate color-manifest > "$dir/color-manifest.json"
lake exe generate color-vectors > "$dir/tests/color-vectors.txt"
lake exe generate brush-rust > "$dir/src/brush.rs"
lake exe generate brush-wesl > "$dir/src/brush.wesl"
lake exe generate brush-manifest > "$dir/brush-manifest.json"
lake exe generate brush-vectors > "$dir/tests/brush-vectors.txt"
lake exe generate grading-rust > "$dir/src/grading.rs"
lake exe generate grading-wesl > "$dir/src/grading.wesl"
lake exe generate grading-manifest > "$dir/grading-manifest.json"
lake exe generate grading-vectors > "$dir/tests/grading-vectors.txt"
lake exe generate marks-rust > "$dir/src/marks.rs"
lake exe generate marks-wesl > "$dir/src/marks.wesl"
lake exe generate marks-manifest > "$dir/marks-manifest.json"
lake exe generate marks-vectors > "$dir/tests/marks-vectors.txt"
lake exe generate print-rust > "$dir/src/print.rs"
lake exe generate print-wesl > "$dir/src/print.wesl"
lake exe generate print-manifest > "$dir/print-manifest.json"
lake exe generate print-vectors > "$dir/tests/print-vectors.txt"
lake exe generate pond-rust > "$dir/src/pond.rs"
lake exe generate pond-wesl > "$dir/src/pond.wesl"
lake exe generate pond-manifest > "$dir/pond-manifest.json"
lake exe generate pond-vectors > "$dir/tests/pond-vectors.txt"
lake exe generate pigment-rust > "$dir/src/pigment.rs"
lake exe generate pigment-wesl > "$dir/src/pigment.wesl"
lake exe generate pigment-manifest > "$dir/pigment-manifest.json"
lake exe generate pigment-vectors > "$dir/tests/pigment-vectors.txt"
set +C

files="$(cd "$dir" && find . -type f)"
for f in $files; do
  [ -s "$dir/$f" ] || { echo "gen.sh: the output for $f is empty" >&2; exit 1; }
  if [ -e "$out/$f" ]; then
    cp -p "$out/$f" "$tmp/old/$f"
    # Give the new file the permissions of the old one.
    cp -p "$out/$f" "$tmp/file"
    cat "$dir/$f" > "$tmp/file"
    mv -f "$tmp/file" "$dir/$f"
  fi
done

# Puts the old files back, and removes the files that did not exist before.
restore() {
  local f ok=0
  for f in $files; do
    if [ ! -e "$tmp/old/$f" ]; then
      rm -f "$out/$f" || ok=1
    elif ! cmp -s "$tmp/old/$f" "$out/$f"; then
      mv -f "$tmp/old/$f" "$out/$f" || ok=1
    fi
  done
  return "$ok"
}

trap '' HUP INT PIPE TERM
for f in $files; do
  mv -f "$dir/$f" "$out/$f" || {
    echo "gen.sh: cannot replace $out/$f; putting the old files back" >&2 || true
    restore || { trap - EXIT; echo "gen.sh: could not put every old file back; they are in $tmp/old" >&2; }
    exit 1
  }
done
