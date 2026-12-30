#!/usr/bin/env bash
# Every check of this repository. Steps: cpu (clippy, tests in the release and debug profiles,
# each crate with each feature alone, the tests of each public crate without features, the Python of a guide, and the
# heap-use tests in memory/), gpu (the WGSL on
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
    cargo test --locked --release --workspace --all-features --exclude koukan-gpu-check
    # Without features too, which is what a user gets who turns none on. One crate at a time: in one
    # run, the dev-dependencies of one crate would turn on features of another
    for p in $(awk '$1 == "public" { print $2 }' public-crates.txt); do
        cargo test --locked --release -p "$p" --no-default-features
    done
    # The debug profile too: the results must not depend on optimization
    cargo test --locked --workspace --all-features --exclude koukan-gpu-check
    cargo doc --locked --no-deps --workspace --all-features
    # The program of a guide: the place of the sun, compared with values of another program
    python3 docs/how-to-guides/check_sun.py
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
    local first
    first=$(mktemp)
    # Without the NDK, the Android library is not built. CI must not leave it out without a word
    [ -z "${CI:-}" ] || : "${ANDROID_NDK_HOME:?}"
    if [ -n "${ANDROID_NDK_HOME:-}" ]; then
        rustup target add aarch64-linux-android x86_64-linux-android
    fi
    (cd kotlin && ./gradlew --console=plain check release -PsourceCommit="$(git rev-parse HEAD)")
    # What is wrong with an Android library shows only on a device, so look at the file: the functions of
    # Kotlin are there, and it can be loaded with memory pages of 16 KB
    if [ -n "${ANDROID_NDK_HOME:-}" ]; then
        local readelf="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-readelf" so
        for so in kotlin/native/target/{aarch64,x86_64}-linux-android/release/libkoukan_kt.so; do
            for f in almanac version; do
                "$readelf" --dyn-syms "$so" | grep -E "FUNC +GLOBAL .* Java_koukan_Native_$f\$"
            done
            "$readelf" -lW "$so" | awk '$1 == "LOAD" { n++; if ($NF != "0x4000") bad = 1 } END { exit bad || !n }'
            # Every Android has these. Another library, such as the one of C++, would have to come with the app
            "$readelf" -dW "$so" | awk '/NEEDED/ { n++; print; if ($NF !~ /^\[lib(c|dl|m)\.so\]$/) bad = 1 } END { exit bad || !n }'
        done
    fi
    # The same commit gives the same files, also without anything from the first build
    cp kotlin/build/release/kotlin-v*/SHA256SUMS "$first"
    rm -r kotlin/build kotlin/native/target
    (cd kotlin && ./gradlew --console=plain --no-build-cache release -PsourceCommit="$(git rev-parse HEAD)")
    diff "$first" kotlin/build/release/kotlin-v*/SHA256SUMS
    ls -l kotlin/build/release/kotlin-v*
    cat kotlin/build/release/kotlin-v*/SHA256SUMS
}

for s in "${steps[@]}"; do
    case "$s" in
        cpu | gpu | kotlin) echo "== $s"; "$s" ;;
        neg-cpu | neg-gpu) echo "== $s"; bash negative-controls.sh "${s#neg-}" ;;
        *) echo "unknown step $s (cpu, neg-cpu, gpu, neg-gpu, kotlin)" >&2; exit 2 ;;
    esac
done
