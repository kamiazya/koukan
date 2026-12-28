#!/usr/bin/env bash
# Every check of this repository. Steps: cpu (clippy, tests in the release and debug profiles,
# each crate with each feature alone, and the heap-use tests in memory/), gpu (the WGSL on
# Mesa lavapipe against the Rust), neg-cpu and neg-gpu (negative controls: the same tests
# must fail on wrong formulas, negative-controls.sh), and kotlin (the Kotlin bindings).
#
#   bash check.sh            # every step
#   bash check.sh cpu        # one step
#
# The gpu steps use lavapipe (mesa-vulkan-drivers) through VK_ICD_FILENAMES; gpu takes a few
# minutes, most of them the water step. kotlin needs a JDK (17 or later).
set -euo pipefail
cd "$(dirname "$0")"

steps=("$@")
[ ${#steps[@]} -eq 0 ] && steps=(cpu neg-cpu gpu neg-gpu kotlin)

cpu() {
    local -x RUSTFLAGS="-D warnings"
    cargo clippy --locked --release --workspace --all-features --all-targets -- -D warnings
    for f in "" rng units digest density; do
        cargo clippy --locked --release -p koukan-util ${f:+--features "$f"} --all-targets -- -D warnings
    done
    for f in "" sky water wind season plant motion watch "sky wesl" "water wesl" gpu; do
        cargo clippy --locked --release -p koukan-nature ${f:+--features "$f"} --all-targets -- -D warnings
    done
    for f in "" grading framing painting wesl; do
        cargo clippy --locked --release -p koukan-art ${f:+--features "$f"} --all-targets -- -D warnings
    done
    cargo clippy --locked --release -p koukan-color --all-targets -- -D warnings
    cargo test --locked --release --workspace --all-features --exclude koukan-gpu-check
    # The debug profile too: the results must not depend on optimization
    cargo test --locked --workspace --all-features --exclude koukan-gpu-check
    cargo doc --locked --no-deps --workspace --all-features
    # The heap-use tests live in a workspace of their own (memory/Cargo.toml says why).
    (cd memory && cargo clippy --locked --release --all-targets -- -D warnings)
    (cd memory && cargo test --locked --release)
}

gpu() {
    VK_ICD_FILENAMES="${VK_ICD_FILENAMES:-/usr/share/vulkan/icd.d/lvp_icd.json}" \
        cargo test --locked --release -p koukan-gpu-check -- --nocapture --test-threads 1
}

kotlin() {
    (cd kotlin/native && cargo clippy --locked --release --all-targets -- -D warnings)
    (cd kotlin && ./gradlew --console=plain check)
}

for s in "${steps[@]}"; do
    case "$s" in
        cpu | gpu | kotlin) echo "== $s"; "$s" ;;
        neg-cpu | neg-gpu) echo "== $s"; bash negative-controls.sh "${s#neg-}" ;;
        *) echo "unknown step $s (cpu, neg-cpu, gpu, neg-gpu, kotlin)" >&2; exit 2 ;;
    esac
done
