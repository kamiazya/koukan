package koukan

import java.nio.file.Files
import java.nio.file.StandardCopyOption

/**
 * The functions of `native/src/lib.rs`. Loads the library when it is first used, unless a library that the app has
 * loaded before contains them.
 */
internal object Native {
    init {
        if (!isLoaded()) load()
        val library = version()
        if (library != VERSION) {
            throw UnsatisfiedLinkError("koukan-kt $VERSION found the library of version $library. Use one version of both")
        }
    }

    /** The version of the library. It has no arguments, so it is safe to ask a library of any version. */
    @JvmStatic private external fun version(): String

    @JvmStatic external fun almanac(latitude: Double, longitude: Double, midnights: LongArray, ends: LongArray): FloatArray

    private fun isLoaded(): Boolean =
        try {
            version()
            true
        } catch (_: UnsatisfiedLinkError) {
            false
        }

    // Android finds the library among those of the app. On a desktop (tests, tools) it can also be a resource, which
    // has to be a file before it can be loaded
    private fun load() {
        val missing =
            try {
                return System.loadLibrary(NAME)
            } catch (e: UnsatisfiedLinkError) {
                e
            }
        val computer = "${System.getProperty("os.name").lowercase().substringBefore(' ')}-${System.getProperty("os.arch")}"
        val file = System.mapLibraryName(NAME)
        val library =
            Native::class.java.getResourceAsStream("/koukan/native/$computer/$file")
                ?: throw UnsatisfiedLinkError(
                    "${missing.message}. Add koukan-kt-android on Android, or koukan-kt with the classifier natives-$computer",
                )
        val copy = Files.createTempFile("koukan", file)
        copy.toFile().deleteOnExit()
        library.use { Files.copy(it, copy, StandardCopyOption.REPLACE_EXISTING) }
        System.load(copy.toString())
    }

    private const val NAME = "koukan_kt"

    // Also in native/Cargo.toml and build.gradle.kts. If they differ, the tests fail
    private const val VERSION = "0.1.0"
}
