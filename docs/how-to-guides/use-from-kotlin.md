# Use koukan from Kotlin

This adds the Kotlin bindings to a program for a PC or to an Android app. The program needs neither Rust nor the NDK.

Gradle downloads the files of a [release](https://github.com/kamiazya/koukan/releases). They have the library for Android
(arm64-v8a and x86_64) and for Linux on x86-64; for another system,
[write the files yourself](#use-files-that-you-wrote-yourself).

Your program needs Kotlin 2.3 or later (tried: 2.3.21 and 2.4.21), and Java 17 on a PC.

## 1. Tell Gradle where the files are

In `settings.gradle.kts`:

```kotlin
dependencyResolutionManagement {
    repositories {
        mavenCentral()
        exclusiveContent {
            forRepository {
                ivy {
                    url = uri("https://github.com/kamiazya/koukan/releases/download/")
                    patternLayout {
                        artifact("kotlin-v[revision]/[module]-[revision](-[classifier]).[ext]")
                        ivy("kotlin-v[revision]/[module]-[revision].ivy.xml")
                    }
                    metadataSources { ivyDescriptor() }
                }
            }
            filter { includeGroup("koukan") }
        }
    }
}
```

An Android app also needs `google()`. Do not add `artifact()` to `metadataSources`: if the description of a module is
missing, Gradle would then go on without the dependencies of the module.

## 2. Add the dependency

For a PC, the Kotlin API and the compiled library, which is for Linux on x86-64:

```kotlin
dependencies {
    implementation("koukan:koukan-kt:0.1.0")
    runtimeOnly("koukan:koukan-kt:0.1.0:natives-linux-amd64")
}
```

For Android 8 (API level 26) and later, one line. It brings the Kotlin API, and the library for arm64-v8a and x86_64:

```kotlin
dependencies {
    implementation("koukan:koukan-kt-android:0.1.0")
}
```

R8 needs no rules from you: they are in the JAR. CI builds such an app with version 8.13.2 of the Android Gradle plugin
and `compileSdk` 36. Lint is off in its release build (`lint { checkReleaseBuilds = false }`), because the Lint of that
version reads Kotlin only up to 2.2.

## 3. Call it

```kotlin
import java.time.LocalDate
import java.time.ZoneId
import koukan.sky.Place
import koukan.sky.almanac

fun main() {
    val zone = ZoneId.of("America/New_York")
    val day = Place(latitude = 40.71, longitude = -74.01).almanac(LocalDate.of(2026, 6, 21), zone)
    println(day.sunrise ?: "The sun does not rise on this day")
}
```

The first call loads the library, and an error of loading comes from there. [How exact a sunrise is, and how to check
it](check-the-sun.md).

## Use files that you wrote yourself

`./gradlew release -PsourceCommit=<commit>` in `kotlin/` writes them, with Rust and a JDK. The one for Android also needs
`rustup target add aarch64-linux-android x86_64-linux-android`, and `ANDROID_NDK_HOME`.

- In `settings.gradle.kts`, change `url` to `uri("/path/to/koukan/kotlin/build/release/")`.
- The library for a PC is then for the system of that PC, and has its name in the place of `natives-linux-amd64`: use the
  one in the name of the file `koukan-kt-<version>-natives-….jar`.

## See what it adds to your app

Build the release of your app with koukan and without it (neither the dependency nor the code that calls it), and compare
the sizes of the two files. `unzip -v app-release.apk` shows what each part takes. In the small app that CI checks, koukan
0.1.0 is about 1 MB: 442,704 bytes for the library for arm64-v8a, 483,104 for the one for x86_64, and about 65,000 for the
licenses. From an app bundle, a phone gets only the library for its own processor.

For the build time, let Gradle build each of the two once. Then run `./gradlew clean` and time
`./gradlew assembleRelease --no-build-cache`, several times for each, in turns, and compare the medians.

## Notice a changed file

Gradle does not read `SHA256SUMS`. Let it record the hash of every dependency once, and commit the file that it writes,
`gradle/verification-metadata.xml`. After that, a build fails if a file is another one:

```sh
./gradlew --write-verification-metadata sha256 build
```

## If it fails

| What you see | Why | What to do |
|---|---|---|
| "Module was compiled with an incompatible version of Kotlin" | The Kotlin of your program is older than 2.3 | Update it |
| `UnsatisfiedLinkError`: "Add koukan-kt-android on Android, or koukan-kt with the classifier …" | The compiled library is not there | Add the dependency that the message names |
| `UnsatisfiedLinkError`: "koukan-kt … found the library of version …" | The Kotlin API and the library have different versions, for example because another dependency asks for a newer `koukan-kt` | Use one version of both |
| An Android build stops because two files have the path `lib/…/libkoukan_kt.so` | Two dependencies contain the library | Keep one of them. Do not use `pickFirsts`: it takes one without a look at the version |

The build does not stop if a library of your own, with another name, also contains the Rust of these bindings (the crate
in `kotlin/native`). The app then has koukan twice, and uses the one that is loaded first, if its version is right. To
see the libraries that contain it:

```sh
unzip -q app-release.apk 'lib/*' -d app-libraries
grep -rl Java_koukan_Native_version app-libraries
```

One file for each processor is right.
