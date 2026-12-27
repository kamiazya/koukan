package koukan

import java.nio.file.Files
import java.nio.file.StandardCopyOption

/** The functions of `native/src/lib.rs`. Loads the library when it is first used. */
internal object Native {
    init {
        load()
    }

    @JvmStatic external fun almanac(latitude: Double, longitude: Double, midnights: LongArray, ends: LongArray): FloatArray

    // Android finds the library among those of the app. On a desktop (tests, tools) it can also be a resource, which
    // has to be a file before it can be loaded
    private fun load() {
        val missing =
            try {
                return System.loadLibrary(NAME)
            } catch (e: UnsatisfiedLinkError) {
                e
            }
        val os = System.getProperty("os.name").lowercase().substringBefore(' ')
        val file = System.mapLibraryName(NAME)
        val path = "/koukan/native/$os-${System.getProperty("os.arch")}/$file"
        val library = Native::class.java.getResourceAsStream(path) ?: throw missing
        val copy = Files.createTempFile("koukan", file)
        copy.toFile().deleteOnExit()
        library.use { Files.copy(it, copy, StandardCopyOption.REPLACE_EXISTING) }
        System.load(copy.toString())
    }

    private const val NAME = "koukan_kt"
}
