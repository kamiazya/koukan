#!/usr/bin/env bash
# Builds an Android app from the files of a release (`./gradlew release` with ANDROID_NDK_HOME), shrunk with R8, and
# runs it in an emulator. Needs ANDROID_HOME and /dev/kvm, and neither Rust nor the NDK.
set -euo pipefail
shopt -s inherit_errexit
cd "$(dirname "$0")"

app() { ../../gradlew --console=plain -p . "$@"; }
apk() { echo "build/outputs/apk/$1/release/check-$1-release.apk"; }
tools=$(printf '%s\n' "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)

echo "== the app with and without koukan"
app assembleRelease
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
source, target = release / f"v{old}", release / f"v{new}"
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
rm -r ../../build/release/v9.9.9

echo "== in an emulator"
export ANDROID_AVD_HOME=$PWD/build/avd
mkdir -p "$ANDROID_AVD_HOME"
# This image can also run libraries for ARM, which it translates. The smaller ones for tests (aosp_atd, google_atd) cannot
image="system-images;android-34;google_apis;x86_64"
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" "$image" emulator platform-tools > /dev/null
echo no | "$ANDROID_HOME/cmdline-tools/latest/bin/avdmanager" create avd --force --name koukan --package "$image"
adb="$ANDROID_HOME/platform-tools/adb"
"$ANDROID_HOME/emulator/emulator" -avd koukan -no-window -no-audio -no-boot-anim -no-snapshot \
    -gpu swiftshader_indirect > build/emulator.log 2>&1 &
trap '"$adb" emu kill || true' EXIT
# shellcheck disable=SC2016 # for the shell of the emulator
timeout 300 "$adb" wait-for-device shell 'until [ "$(getprop sys.boot_completed)" = 1 ]; do sleep 1; done' ||
    { tail -50 build/emulator.log; exit 1; }

# What the app in $1, installed for the processor $2, writes to the log
run() {
    "$adb" install -r --abi "$2" "$1" >&2
    "$adb" logcat -c
    "$adb" shell am start -W -n koukan.check/.MainActivity >&2
    local line
    for _ in $(seq 30); do
        line=$("$adb" logcat -d -v raw -s koukan-check | grep -v '^-' || true)
        [ -z "$line" ] || break
        sleep 1
    done
    echo "$line"
}
"$adb" shell getprop ro.product.cpu.abilist
for abi in x86_64 arm64-v8a; do
    right=$(run build/right.apk "$abi")
    echo "$abi: $right"
    # As on a desktop JVM. The last digits of the moon can depend on the mathematical functions of the system
    if [[ $right != "AlmanacDay(sunrise=2026-06-20T19:25:20Z, sunset=2026-06-21T09:59:59Z, moonIllumination=0.46408"*", isSunUpAtStart=false)" ]]; then
        "$adb" logcat -d | grep "koukan-probe\|koukan-check\|AndroidRuntime"
        for extra in "--ez load true" "--ez load false"; do
            echo "== $extra"
            "$adb" shell am force-stop koukan.check
            "$adb" logcat -c
            # shellcheck disable=SC2086 # words
            "$adb" shell am start -W -n koukan.check/.MainActivity $extra
            sleep 5
            "$adb" logcat -d | grep -i "koukan\|native\|linker\|jni" || true
        done
        exit 1
    fi
    "$adb" shell dumpsys package koukan.check | grep "primaryCpuAbi=$abi"
done
mixed=$(run build/mixed.apk x86_64)
echo "$mixed"
[[ $mixed == *"koukan-kt 9.9.9 found the library of version 0.1.0. Use one version of both" ]]
