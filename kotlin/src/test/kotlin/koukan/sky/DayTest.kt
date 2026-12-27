package koukan.sky

import koukan.Native
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertContains
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** That the numbers come through in their places. The formulas are tested in Rust. */
class DayTest {
    private val day = 86_400_000L
    private val march21 = 1_774_051_200_000L // 2026-03-21 00:00 UTC
    private val june21 = march21 + 92 * day

    // At the equator near an equinox the sun is up from about 6 to about 18 o'clock
    @Test
    fun sunriseSunsetAndMoon() {
        val days = Day.of(0.0, 0.0, march21, 30)
        assertEquals(30, days.size)
        for (it in days) {
            assertTrue(abs(assertNotNull(it.rise) - 6 * 60) < 15, "$it")
            assertTrue(abs(assertNotNull(it.set) - 18 * 60) < 15, "$it")
        }
        // 30 days have a new moon and a full moon
        assertTrue(days.minOf { it.moon } < 0.02 && days.maxOf { it.moon } > 0.98)
        assertEquals(days[7], Day.of(0.0, 0.0, march21 + 7 * day, 1).single())
    }

    // Far north the June sun does not set; on the same meridian at the equator it does
    @Test
    fun aDayWithoutSunrise() {
        val north = Day.of(80.0, 0.0, june21, 1).single()
        assertNull(north.rise)
        assertNull(north.set)
        assertNotNull(Day.of(0.0, 80.0, june21, 1).single().set)
    }

    @Test
    fun wrongArguments() {
        assertEquals(emptyList(), Day.of(0.0, 0.0, march21, 0))
        assertFailsWith<IllegalArgumentException> { Day.of(Double.NaN, 0.0, march21, 1) }
        assertFailsWith<IllegalArgumentException> { Day.of(0.0, 0.0, march21, -1) }
        // Past the check of Kotlin, a panic of Rust is an exception and does not end the process
        val panic = assertFailsWith<RuntimeException> { Native.almanac(0.0, 0.0, march21, -1) }
        assertContains(assertNotNull(panic.message), "days is negative")
        assertEquals(1, Day.of(0.0, 0.0, march21, 1).size)
    }
}
