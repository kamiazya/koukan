package koukan

import com.sun.management.ThreadMXBean
import java.lang.management.ManagementFactory
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.days
import kotlin.time.Instant
import koukan.sky.Place

/** The calls into Rust themselves: what goes in, what comes out and what they allocate. */
class NativeTest {
    private val start = Instant.parse("2026-03-20T00:00:00Z")
    private val midnights = LongArray(DAYS) { (start + it.days).toEpochMilliseconds() }
    private val ends = LongArray(DAYS) { (start + (it + 1).days).toEpochMilliseconds() }

    private fun almanac(from: LongArray, to: LongArray) = Native.almanac(35.0, 139.0, from, to)

    // A long array and one day at a time give the same bits, and the call does not change its arguments
    @Test
    fun manyDaysAreTheSameAsEachDay() {
        val (from, to) = midnights.copyOf() to ends.copyOf()
        val all = almanac(from, to)
        assertContentEquals(midnights, from)
        assertContentEquals(ends, to)
        val each = List(DAYS) { almanac(longArrayOf(from[it]), longArrayOf(to[it])).asList() }.flatten()
        assertEquals(each.map { it.toRawBits() }, all.map { it.toRawBits() })
        assertEquals(DAYS, all.asList().chunked(4).distinct().size)
        assertEquals(0, almanac(longArrayOf(), longArrayOf()).size)
    }

    // An error is an exception, and the next call works
    @Test
    fun fewerEndsThanMidnights() {
        assertFailsWith<RuntimeException> { almanac(midnights, ends.copyOf(DAYS - 1)) }
        assertEquals(4 * DAYS, almanac(midnights, ends).size)
    }

    // The class as it is in another version. The library that it finds is still the one of this version
    @Test
    fun libraryOfAnotherVersion() {
        val version = System.getProperty("koukan.version") // of build.gradle.kts
        val name = Native::class.java.name
        val bytes = Native::class.java.getResource("Native.class")!!.readBytes().toString(Charsets.ISO_8859_1)
        val other = bytes.replace(version, "9.9.9").toByteArray(Charsets.ISO_8859_1)
        val loader =
            object : ClassLoader(Native::class.java.classLoader) {
                override fun loadClass(asked: String, resolve: Boolean): Class<*> =
                    if (asked == name) findLoadedClass(name) ?: defineClass(name, other, 0, other.size)
                    else super.loadClass(asked, resolve)
            }
        val error = assertFailsWith<UnsatisfiedLinkError> { Class.forName(name, true, loader) }
        assertEquals("koukan-kt 9.9.9 found the library of version $version. Use one version of both", error.message)
    }

    // The bytes on the heap of the JVM do not depend on the speed of the computer. The library adds the array of its
    // answer and no other; the Kotlin API adds its two arrays and the times and the object of each day
    @Test
    fun allocations() {
        val answer = 4L * Float.SIZE_BYTES * DAYS
        val native = allocated { almanac(midnights, ends) }
        assertTrue(native in answer..answer + 64, "$native for an answer of $answer")
        val list = List(DAYS) { start + it.days..<start + (it + 1).days }
        val place = Place(35.0, 139.0)
        val kotlin = allocated { place.almanac(list) }
        assertTrue(kotlin <= 160L * DAYS, "$kotlin for $DAYS days")
    }

    /** The bytes that [call] allocates on this thread. The first call also loads classes and is not counted. */
    private fun allocated(call: () -> Any): Long {
        call()
        val threads = ManagementFactory.getThreadMXBean() as ThreadMXBean
        val before = threads.currentThreadAllocatedBytes
        call()
        return threads.currentThreadAllocatedBytes - before
    }

    private companion object {
        const val DAYS = 1000
    }
}
