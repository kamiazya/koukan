# Results of `research/km-large-q`

Written by `../run.sh`; read with `docs/research/km-large-q.md`.

**Paths in the logs.** The absolute scratch paths in the logs were replaced by `$SCRATCH` after the
run. `$SCRATCH/vec/` is the layout used during that run (the vectors and diff records were kept in a
`vec/` subdirectory of the scratch directory), and `$SCRATCH/target/` was `CARGO_TARGET_DIR`; `run.sh`
itself writes these files directly under `$SCRATCH`.

**Monotonicity positions (`mono_at`).** A violation is a pair of consecutive binary32 inputs
`(q_i, q_i+1)` with `y(q_i+1) > y(q_i)`, located by the pair's first element `q_i`. `measure.py`
records that convention now, but `segs/*.json` were written by the sweep before it was fixed and were
not regenerated. In them, a value `v` in a segment starting at `lo` is the pair's first element when
`v < lo + 2^22` (the first chunk of the segment) and its second element otherwise, so the first
element is then `v - 1` in bit patterns. `assembled.json` and `tables.md` copy those values
unchanged; their pairs across segment boundaries were re-assembled and are first elements. For
example, F's list in `tables.md` reads `0x400001` and `0x28638e3a`, whose pairs start at `0x400000`
and `0x28638e39`. The counts of violations are not affected.
