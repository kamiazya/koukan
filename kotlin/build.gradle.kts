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

java { targetCompatibility = JavaVersion.VERSION_17 }

val cargo by tasks.registering(Exec::class) {
    workingDir = file("native")
    commandLine("cargo", "build", "--release", "--locked")
    // cargo knows what is up to date
    outputs.upToDateWhen { false }
}

/** The library for the computer that builds it, where `koukan.Native` finds it without a library path. */
val nativesJar by tasks.registering(Jar::class) {
    dependsOn(cargo)
    val computer = "${System.getProperty("os.name").lowercase().substringBefore(' ')}-${System.getProperty("os.arch")}"
    archiveClassifier = "natives-$computer"
    from("native/target/release/${System.mapLibraryName("koukan_kt")}") { into("koukan/native/$computer") }
}

dependencies {
    testImplementation(kotlin("test"))
    testRuntimeOnly(files(nativesJar))
}

tasks.test {
    useJUnitPlatform()
    testLogging { events("passed", "failed") }
}
