import java.security.MessageDigest
import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.dsl.abi.ExperimentalAbiValidation

plugins {
    kotlin("jvm") version "2.4.21"
}

group = "koukan"
version = "0.1.0"

repositories { mavenCentral() }

kotlin {
    explicitApi()
    @OptIn(ExperimentalAbiValidation::class)
    abiValidation()
    compilerOptions {
        jvmTarget = JvmTarget.JVM_17
        allWarningsAsErrors = true
    }
}

java {
    targetCompatibility = JavaVersion.VERSION_17
    withSourcesJar()
}

// The same sources give the same bytes
tasks.withType<AbstractArchiveTask>().configureEach {
    isPreserveFileTimestamps = false
    isReproducibleFileOrder = true
}

/** The licenses of all that the artifacts contain. Every crate must allow Apache-2.0, the text of which is there. */
val licenses by tasks.registering(Sync::class) {
    val crates = providers.exec {
        workingDir = file("native")
        commandLine("cargo", "tree", "--locked", "--prefix=none", "--edges=normal,no-proc-macro", "--target=all", "--format={p}|{l}")
    }.standardOutput.asText
    inputs.property("crates", crates)
    from("../LICENSE", "../THIRD_PARTY_NOTICES.md")
    from("../LICENSES") { into("LICENSES") }
    val folder = layout.buildDirectory.dir("licenses")
    into(folder)
    doLast {
        // The crates of koukan come with a path
        val others = crates.get().lines().filter { it.isNotEmpty() && "(/" !in it }.map { it.split('|') }.distinct()
        for ((crate, license) in others) check("Apache-2.0" in license.split(" OR ", "/")) { "$crate is $license" }
        folder.get().file("RUST_CRATES.md").asFile.writeText(
            "The compiled library also contains parts of the standard library of Rust, the notices of which are in " +
                "COPYRIGHT-library.html, which comes with the library, and, depending on the system, of these crates (of " +
                "crates.io, if no address is given), all under the Apache License 2.0 (LICENSES/Apache-2.0.txt):\n\n" +
                others.map { "- ${it[0]}\n" }.sorted().joinToString(""),
        )
    }
}

/** The notices of the standard library of Rust, for the artifacts that contain the compiled library. */
val rustNotices = providers.exec {
    workingDir = file("native")
    commandLine("rustc", "--print=sysroot")
}.standardOutput.asText.map { sysroot ->
    file("${sysroot.trim()}/share/doc/rust/COPYRIGHT-library.html").also { check(it.exists()) { "Rust has no $it" } }
}

/** The compiler of the library, as it names itself. */
val rustVersion = providers.exec {
    workingDir = file("native")
    commandLine("rustc", "--version")
}.standardOutput.asText.map { it.trim() }

/** The commit that the artifacts are built from. */
val sourceCommit = providers.gradleProperty("sourceCommit")

tasks.withType<Jar>().configureEach {
    from(licenses) { into("META-INF/koukan") }
    manifest { attributes("Implementation-Version" to version, "Source-Commit" to sourceCommit.getOrElse("unknown")) }
}

/** Builds the library for [target], a target of Rust, or for this computer. */
fun cargo(name: String, target: String?, setup: Exec.() -> Unit = {}) =
    tasks.register<Exec>(name) {
        workingDir = file("native")
        commandLine("cargo", "rustc", "--release", "--locked", "--crate-type=cdylib")
        if (target != null) args("--target=$target")
        // The messages of a panic have the paths of the sources: none of this computer
        val cargoHome = System.getenv("CARGO_HOME") ?: "${System.getProperty("user.home")}/.cargo"
        val paths = listOf("$cargoHome=/cargo", "${rootDir.parentFile.canonicalPath}=/koukan")
        environment("CARGO_ENCODED_RUSTFLAGS", paths.joinToString("\u001f") { "--remap-path-prefix=$it" })
        // cargo knows what is up to date
        outputs.upToDateWhen { false }
        setup()
    }

val cargo = cargo("cargo", null)

/** The library for the computer that builds it, where `koukan.Native` finds it without a library path. */
val nativesJar by tasks.registering(Jar::class) {
    dependsOn(cargo)
    val computer = "${System.getProperty("os.name").lowercase().substringBefore(' ')}-${System.getProperty("os.arch")}"
    archiveClassifier = "natives-$computer"
    from(rustNotices) { into("META-INF/koukan") }
    manifest { attributes("Rust-Version" to rustVersion) }
    from("native/target/release/${System.mapLibraryName("koukan_kt")}") { into("koukan/native/$computer") }
}

val ndk: String? = System.getenv("ANDROID_NDK_HOME")?.takeIf { it.isNotEmpty() }

/** The names that Android and Rust have for a processor, and the build for it: phones, and the emulator on a PC. */
val androidBuilds = listOf("arm64-v8a" to "aarch64-linux-android", "x86_64" to "x86_64-linux-android").map { (abi, target) ->
    val build = cargo("cargo-$abi", target) {
        val linker = "$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/${target}26-clang"
        environment("CARGO_TARGET_${target.uppercase().replace('-', '_')}_LINKER", linker)
        // Also for devices with memory pages of 16 KB
        args("--", "-Clink-arg=-Wl,-z,max-page-size=16384")
        doFirst { check(File(linker).exists()) { "ANDROID_NDK_HOME has no $linker" } }
    }
    Triple(abi, target, build)
}

/** Of an AAR, only the files in `classes.jar` get into an app. */
val androidNotices by tasks.registering(Zip::class) {
    archiveFileName = "classes.jar"
    destinationDirectory = layout.buildDirectory.dir("android")
    from(rustNotices) { into("META-INF/koukan") }
}

/** The library for Android 8 (API level 26, the first with `java.time`) and later. */
val aar by tasks.registering(Jar::class) {
    archiveBaseName = "koukan-kt-android"
    archiveExtension = "aar"
    destinationDirectory = layout.buildDirectory.dir("libs")
    from("android/AndroidManifest.xml", androidNotices)
    manifest { attributes("Rust-Version" to rustVersion) }
    for ((abi, target, build) in androidBuilds) {
        dependsOn(build)
        from("native/target/$target/release/libkoukan_kt.so") { into("jni/$abi") }
    }
}

/**
 * The files for a release, in `build/release/kotlin-v<version>`, named like the tag: the artifacts, an Ivy description
 * of each module, from which Gradle knows its dependencies, and the SHA-256 of each file. Needs `-PsourceCommit=`. The
 * Android library needs `ANDROID_NDK_HOME`; without it, it is left out. Nothing is published.
 */
val release by tasks.registering(Sync::class) {
    val folder = layout.buildDirectory.dir("release/kotlin-v$version")
    into(folder)
    val commit = sourceCommit.orNull
    doFirst { check(!commit.isNullOrEmpty()) { "Name the commit: -PsourceCommit=" } }
    from(tasks.jar, tasks.named("sourcesJar"), nativesJar)
    if (ndk != null) from(aar)
    val version = version.toString()
    val modules = buildList {
        add(listOf("koukan-kt", "jar", "org.jetbrains.kotlin", "kotlin-stdlib", kotlin.coreLibrariesVersion))
        if (ndk != null) add(listOf("koukan-kt-android", "aar", "koukan", "koukan-kt", version))
    }
    doLast {
        for ((module, type, organisation, name, revision) in modules) {
            folder.get().file("$module-$version.ivy.xml").asFile.writeText(
                """
                <ivy-module version="2.0">
                  <info organisation="koukan" module="$module" revision="$version"/>
                  <configurations><conf name="default"/></configurations>
                  <publications><artifact name="$module" type="$type" ext="$type" conf="default"/></publications>
                  <dependencies>
                    <dependency org="$organisation" name="$name" rev="$revision" conf="default->default"/>
                  </dependencies>
                </ivy-module>

                """.trimIndent(),
            )
        }
        val sums = folder.get().asFile.listFiles().orEmpty().sortedBy { it.name }.map { file ->
            val digest = MessageDigest.getInstance("SHA-256").digest(file.readBytes())
            digest.joinToString("") { "%02x".format(it) } + "  ${file.name}\n"
        }
        folder.get().file("SHA256SUMS").asFile.writeText(sums.joinToString(""))
    }
}

dependencies {
    testImplementation(kotlin("test"))
    testRuntimeOnly(files(nativesJar))
}

tasks.test {
    useJUnitPlatform()
    systemProperty("koukan.version", version)
    testLogging { events("passed", "failed") }
}
