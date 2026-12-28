# Use koukan from Kotlin

This adds the Kotlin bindings to a program for a PC or to an Android app. The program needs neither Rust nor the NDK.

There is no release yet, so nothing can be downloaded: write the files yourself first, with
`./gradlew release -PsourceCommit=<commit>` in `kotlin/`. For Android, `ANDROID_NDK_HOME` must be set. The names of the
files may change before the first release.

## 1. Tell Gradle where the files are

In `settings.gradle.kts`:

```kotlin
dependencyResolutionManagement {
    repositories {
        mavenCentral()
        exclusiveContent {
            forRepository {
                ivy {
                    url = uri("/path/to/koukan/kotlin/build/release/")
                    patternLayout {
                        artifact("v[revision]/[module]-[revision](-[classifier]).[ext]")
                        ivy("v[revision]/[module]-[revision].ivy.xml")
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

For a PC, the Kotlin API and the compiled library. The library is for the system that the files were built on:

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

R8 needs no rules from you: they are in the JAR.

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

The first call loads the library, and an error of loading comes from there.

## Notice a changed file

Gradle does not read `SHA256SUMS`. Let it record the hash of every dependency once, and commit the file that it writes,
`gradle/verification-metadata.xml`. After that, a build fails if a file is another one:

```sh
./gradlew --write-verification-metadata sha256 build
```

## If it fails

| What you see | Why | What to do |
|---|---|---|
| `UnsatisfiedLinkError`: "Add koukan-kt-android on Android, or koukan-kt with the classifier …" | The compiled library is not there | Add the dependency that the message names |
| `UnsatisfiedLinkError`: "koukan-kt … found the library of version …" | The Kotlin API and the library have different versions, for example because another dependency asks for a newer `koukan-kt` | Use one version of both |
| An Android build stops because two files have the path `lib/…/libkoukan_kt.so` | Two dependencies contain the library | Keep one of them. Do not use `pickFirsts`: it takes one without a look at the version |
