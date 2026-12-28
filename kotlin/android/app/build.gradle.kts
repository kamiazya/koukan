// A small app that uses the files of a release, for `check.sh` and to check a device by hand: it shows what it found. It
// is not part of a release, and the Android Gradle plugin is a dependency of this build alone.
plugins {
    id("com.android.application") version "8.13.2"
}

android {
    namespace = "koukan.check"
    compileSdk = 36
    defaultConfig {
        minSdk = 26
        targetSdk = 36
        versionName = "0.1.0"
        buildConfigField("String", "COMMIT", "\"${providers.gradleProperty("sourceCommit").getOrElse("unknown")}\"")
        buildConfigField("String", "RUST", "\"${providers.gradleProperty("rustVersion").getOrElse("rustc unknown")}\"")
    }
    buildFeatures { buildConfig = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildTypes {
        release {
            // Without the rules of the plugin, which keep native methods too: those of koukan must be enough
            isMinifyEnabled = true
            // Of the computer that builds it: Android takes an app from another one only after the first is removed
            signingConfig = signingConfigs.getByName("debug")
        }
    }
    // The Lint of this version of the plugin reads Kotlin up to 2.2, and there is nothing to find in this app
    lint { checkReleaseBuilds = false }
    // The same app with and without koukan, to compare the sizes
    flavorDimensions += "library"
    productFlavors {
        create("koukan") { dimension = "library" }
        create("without") { dimension = "library" }
    }
}

/** Another dependency with a library of the same name. */
val second by tasks.registering(Zip::class) {
    archiveFileName = "second.aar"
    destinationDirectory = layout.buildDirectory
    from(resources.text.fromString("<manifest package=\"another.library\"/>")) { rename { "AndroidManifest.xml" } }
    from(resources.text.fromString("not the library of koukan")) {
        into("jni/x86_64")
        rename { "libkoukan_kt.so" }
    }
}

dependencies {
    "koukanImplementation"("koukan:koukan-kt-android:0.1.0")
    // For the two mistakes that `check.sh` makes
    if (providers.gradleProperty("second").isPresent) "koukanImplementation"(files(second))
    providers.gradleProperty("kotlinApi").orNull?.let { "koukanImplementation"("koukan:koukan-kt:$it") }
}
