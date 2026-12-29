#!/usr/bin/env bash
# Builds an Android app from the files of a release (`./gradlew release` with ANDROID_NDK_HOME), shrunk with R8, and
# runs it in an emulator. Needs ANDROID_HOME and /dev/kvm, and neither Rust nor the NDK.
#
#   bash check.sh          # everything
#   bash check.sh build    # only the app, in build/right.apk, with the checks of what it contains
#
# With RELEASES=https://github.com/kamiazya/koukan/releases/download, it builds the app from the published files instead.
# With PAGES="4 16", it also runs the app in a second emulator, whose memory pages are of 16 KB instead of 4 KB.
set -euo pipefail
shopt -s inherit_errexit
cd "$(dirname "$0")"

app() { ../../gradlew --console=plain -p . "$@"; }
apk() { echo "build/outputs/apk/$1/release/check-$1-release.apk"; }
tools=$(printf '%s\n' "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)

published=()
if [[ -n ${RELEASES:-} ]]; then
    echo "== the published files"
    published=("-Preleases=$RELEASES")
    # Gradle downloads its own for the app. These are for what the checks below read and change
    mkdir -p ../../build/release/kotlin-v0.1.0
    (
        cd ../../build/release/kotlin-v0.1.0
        curl -fsSL --fail-early --remote-name-all \
            "$RELEASES/kotlin-v0.1.0/"{SHA256SUMS,koukan-kt-0.1.0.{jar,ivy.xml},koukan-kt-android-0.1.0.{aar,ivy.xml}}
        sha256sum --check --strict --ignore-missing SHA256SUMS
    )
fi

echo "== the app with and without koukan"
commit=$(unzip -p ../../build/release/kotlin-v0.1.0/koukan-kt-0.1.0.jar META-INF/MANIFEST.MF | tr -d '\r' | sed -n 's/^Source-Commit: //p')
rust=$(unzip -p ../../build/release/kotlin-v0.1.0/koukan-kt-android-0.1.0.aar META-INF/MANIFEST.MF | tr -d '\r' | sed -n 's/^Rust-Version: //p')
[[ $rust == "rustc "* ]]
app assembleRelease "${published[@]}" -PsourceCommit="$commit" -PrustVersion="$rust"
for flavor in without koukan; do
    stat -c '%s bytes: %n' "$(apk $flavor)"
done
unzip -v "$(apk koukan)"
grep '^koukan\.sky\.AlmanacDay -> [^k]' build/outputs/mapping/koukanRelease/mapping.txt # R8 renamed the API
for file in lib/{arm64-v8a,x86_64}/libkoukan_kt.so META-INF/koukan/{LICENSE,COPYRIGHT-library.html}; do
    unzip -l "$(apk koukan)" "$file" > /dev/null || { echo "The app has no $file" >&2; exit 1; }
done
"$tools/zipalign" -c -P 16 4 "$(apk koukan)"
cp "$(apk koukan)" build/right.apk
[[ ${1:-} != build ]] || exit 0

echo "== a second dependency with a library of the same name"
if app assembleKoukanRelease -Psecond > build/second.log 2>&1; then
    echo "The build took one of the two without a word" >&2
    exit 1
fi
grep -F "2 files found with path 'lib/x86_64/libkoukan_kt.so'" build/second.log || { cat build/second.log; exit 1; }

echo "== the Kotlin API of another version"
python3 - ../../build/release <<'PY'
import pathlib
import sys
import zipfile

release = pathlib.Path(sys.argv[1])
old, new = "0.1.0", "9.9.9"
source, target = release / f"kotlin-v{old}", release / f"kotlin-v{new}"
target.mkdir(exist_ok=True)
with zipfile.ZipFile(source / f"koukan-kt-{old}.jar") as right, zipfile.ZipFile(target / f"koukan-kt-{new}.jar", "w") as wrong:
    for entry in right.infolist():
        data = right.read(entry)
        if entry.filename == "koukan/Native.class":
            assert old.encode() in data
            data = data.replace(old.encode(), new.encode())
        wrong.writestr(entry, data)
ivy = (source / f"koukan-kt-{old}.ivy.xml").read_text()
(target / f"koukan-kt-{new}.ivy.xml").write_text(ivy.replace(f'revision="{old}"', f'revision="{new}"'))
PY
app assembleKoukanRelease -PkotlinApi=9.9.9
cp "$(apk koukan)" build/mixed.apk
rm -r ../../build/release/kotlin-v9.9.9

export ANDROID_AVD_HOME=$PWD/build/avd
mkdir -p "$ANDROID_AVD_HOME"
adb="$ANDROID_HOME/platform-tools/adb"

# Starts the emulator of the system image $1
start() {
    "$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" "$1" emulator platform-tools > /dev/null
    echo no | "$ANDROID_HOME/cmdline-tools/latest/bin/avdmanager" create avd --force --name koukan --package "$1"
    # With the memory of the image itself (2.5 GB with pages of 16 KB), Android sometimes ended the app to free some
    "$ANDROID_HOME/emulator/emulator" -avd koukan -no-window -no-audio -no-boot-anim -no-snapshot -memory 4096 \
        -gpu swiftshader_indirect > build/emulator.log 2>&1 &
    emulator=$!
    trap stop EXIT
    # shellcheck disable=SC2016 # for the shell of the emulator
    timeout 300 "$adb" wait-for-device shell 'until [ "$(getprop sys.boot_completed)" = 1 ]; do sleep 1; done' ||
        { tail -50 build/emulator.log; exit 1; }
}

# `emu kill` returns before the emulator, whose files are in build/, has ended
stop() {
    trap - EXIT
    "$adb" emu kill || true
    timeout 60 tail --pid="$emulator" -f /dev/null || kill "$emulator" || true
}

# What the app in $1, installed for the processor $2, writes to the log
run() {
    "$adb" install -r --abi "$2" "$1" >&2 || { "$adb" logcat -d -b crash >&2; return 1; }
    "$adb" logcat -c
    "$adb" shell am start -W -n koukan.check/.MainActivity >&2
    local lines
    for _ in $(seq 120); do
        lines=$("$adb" logcat -d -v raw -s koukan-check | grep -v '^-' || true)
        [[ $lines != *"device: "* ]] || break # the last line
        sleep 1
    done
    if [[ $lines != *"device: "* ]]; then
        {
            echo "The app wrote no result. Is it still running or why did it end, and what is the emulator busy with?"
            "$adb" shell 'pidof koukan.check; uptime; top -b -n 1 -m 10' || true
            "$adb" shell dumpsys activity exit-info koukan.check || true
            "$adb" logcat -d -b crash || true
            "$adb" logcat -d -b main,system,events | grep -F koukan.check || true
        } >&2
        return 1
    fi
    echo "$lines"
}

for pages in ${PAGES:-4}; do
    echo "== in an emulator with memory pages of $pages KB"
    case $pages in
        # This image can also run libraries for ARM, which it translates. The smaller ones for tests (aosp_atd,
        # google_atd) cannot
        4) image="system-images;android-34;google_apis;x86_64" abis=(x86_64 arm64-v8a) ;;
        16) image="system-images;android-36;google_apis_ps16k;x86_64" abis=(x86_64) ;;
        *) echo "unknown PAGES $pages (4, 16)" >&2; exit 2 ;;
    esac
    start "$image"
    [[ $("$adb" shell getconf PAGE_SIZE | tr -d '\r') == $((pages * 1024)) ]]
    for abi in "${abis[@]}"; do
        right=$(run build/right.apk $abi)
        echo "$right"
        [[ $right == "result: passed (5 of 5)"* ]]
        [[ $right == *"koukan: 0.1.0, commit $commit"* ]]
        [[ $right == *"built with: $rust"* ]]
        case $abi in
            x86_64) [[ $right == *"library: x86_64, processor: x86_64"* ]] ;;
            *) [[ $right == *"library: arm64, processor: x86_64 (translated)"* ]] ;;
        esac
    done
    mixed=$(run build/mixed.apk x86_64)
    echo "$mixed"
    [[ $mixed == "result: FAILED (0 of 5)"* ]]
    [[ $mixed == *"koukan-kt 9.9.9 found the library of version 0.1.0. Use one version of both"* ]]
    stop
done
