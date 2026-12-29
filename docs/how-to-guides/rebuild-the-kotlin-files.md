# Rebuild the files of the Kotlin bindings, and compare them

With the same commit, you can build the files of `./gradlew release` again and compare their SHA-256. If they are the
same, the files come from the sources that you see. This says what must be the same for that.

| File | What must be the same |
|---|---|
| `koukan-kt-<version>.jar`, `koukan-kt-<version>-sources.jar` | The commit (Gradle and Kotlin follow from it) and the version of Rust |
| `koukan-kt-<version>-natives-linux-amd64.jar` | Also the folder of koukan, and the revision of the package of GCC |
| `koukan-kt-android-<version>.aar` | Also the folder of koukan, and the version of the NDK. Not tried on a second computer |

The commit is written in the files, as `Source-Commit` in the manifest, with all 40 digits.

- **Rust**: `Rust-Version` in the manifest of the two files with a library (the `-natives-` one and the AAR). CI takes it
  from `RUST_VERSION` of the job `kotlin` in `.github/workflows/ci.yml`, and a release from that of
  `.github/workflows/release-kotlin.yml`.
- **The folder**: CI builds in `/home/runner/work/koukan/koukan`. cargo gives koukan's own crates a hash from their
  absolute path, and the hash can change the order of the functions in the library. In 8 folders on one computer, there
  were 3 different libraries. The folder where cargo keeps the other crates made no difference.
- **GCC**: two of its files become part of the library, with their version as text. To see the version in a library:
  `readelf -p .comment libkoukan_kt.so`.
- **The NDK**: the one that `ANDROID_NDK_HOME` names in the image of the runner. The log of a run links to the list of
  what the image contains.

## Build and compare

On Ubuntu 24.04 (x86_64), with that version of Rust and a JDK, get the commit into the folder `/home/runner/work/koukan/koukan`.
Then, in `kotlin/`,
with all 40 digits of the commit:

```sh
./gradlew release -PsourceCommit=<commit>
cat build/release/kotlin-v*/SHA256SUMS
```

For the AAR, run `rustup target add aarch64-linux-android x86_64-linux-android` and set `ANDROID_NDK_HOME` first.
Without `ANDROID_NDK_HOME`, it is left out.

CI does the same for each commit of `main`, and prints its `SHA256SUMS` in the log of the job `kotlin`. It builds the
files twice, the second time from nothing, and fails if one of them differs.

## What was tried

Commit `c6b94b7e8e78eb6bb1a5f09ded4ae5a735a8da10` was built in CI and on another computer with Ubuntu 24.04, in the same
folder:

- The JAR of the Kotlin API and the sources were the same, although CI has JDK 17 and the other computer JDK 21.
- The JAR of the library for Linux was not the same. The other computer had the revision `13.3.0-6ubuntu2~24.04.2` of
  GCC. With the text changed to `~24.04.1`, the revision before, in the two files of GCC, the JAR was the same as that
  of CI.
