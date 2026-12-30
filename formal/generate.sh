#!/usr/bin/env bash
# Writes the file that the Rust tests read: bash formal/generate.sh > crates/koukan-nature/tests/water-model.txt
set -euo pipefail
cd "$(dirname "$0")"
lake build --quiet --wfail reference >&2
.lake/build/bin/reference
