package koukan.sky

import java.time.Duration
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.ZonedDateTime
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.days
import kotlin.time.Duration.Companion.hours
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.nanoseconds
import kotlin.time.Instant
import kotlin.time.toJavaInstant
import koukan.Native

/** That the numbers of Rust become the right times. The formulas are tested in Rust. */
class AlmanacTest {
    private val march20 = LocalDate.of(2026, 3, 20)

    /** What the clocks of [zone] show. */
    private fun Instant?.on(zone: ZoneId): ZonedDateTime = assertNotNull(this).toJavaInstant().atZone(zone)

    private fun assertNear(expected: LocalTime, actual: LocalTime, minutes: Long) =
        assertTrue(Duration.between(expected, actual).abs() <= Duration.ofMinutes(minutes), "$expected $actual")

    // At the equator near an equinox the sun is up from about 6 to about 18 o'clock
    @Test
    fun sunriseSunsetAndMoon() {
        val dates = List(30) { march20.plusDays(it.toLong()) }
        val days = Place(0.0, 0.0).almanac(dates, ZoneOffset.UTC)
        assertEquals(dates, days.map { it.sunrise.on(ZoneOffset.UTC).toLocalDate() })
        for (day in days) {
            assertNear(LocalTime.of(6, 0), day.sunrise.on(ZoneOffset.UTC).toLocalTime(), 15)
            assertNear(LocalTime.of(18, 0), day.sunset.on(ZoneOffset.UTC).toLocalTime(), 15)
            assertFalse(day.isSunUpAtStart)
        }
        // 30 days have a new moon and a full moon
        assertTrue(days.minOf { it.moonIllumination } < 0.02 && days.maxOf { it.moonIllumination } > 0.98)
        assertEquals(days[7].toString(), Place(0.0, 0.0).almanac(dates[7], ZoneOffset.UTC).toString())
    }

    // From another program, PyEphem 4.2.1: the center of the sun at -0.833 degrees, without refraction. In Reykjavik in
    // June the sun of the day before sets just after midnight
    @Test
    fun timesOfAnotherProgram() {
        fun check(place: Place, date: String, zone: String, sunrise: String, sunset: String) {
            val day = place.almanac(LocalDate.parse(date), ZoneId.of(zone))
            for ((expected, actual) in listOf(sunrise to day.sunrise, sunset to day.sunset)) {
                val off = Duration.between(LocalTime.parse(expected), actual.on(ZoneId.of(zone)).toLocalTime()).abs()
                assertTrue(off <= Duration.ofSeconds(10), "$expected $actual")
            }
        }
        check(Place(40.71, -74.01), "2026-03-09", "America/New_York", "07:17:18", "18:56:18")
        check(Place(64.15, -21.94), "2026-06-21", "Atlantic/Reykjavik", "02:55:07", "00:03:51")
        check(Place(-33.87, 151.21), "2026-12-21", "Australia/Sydney", "05:40:39", "20:05:24")
    }

    // The clocks of New York change on 2026-03-08 and 2026-11-01. The sun does not: from day to day it rises within
    // 2 minutes of 24 hours later, but an hour later or earlier on the clock
    @Test
    fun daylightSavingTime() {
        val zone = ZoneId.of("America/New_York")
        val place = Place(40.71, -74.01)
        for ((change, hours) in listOf(LocalDate.of(2026, 3, 8) to 1L, LocalDate.of(2026, 11, 1) to -1L)) {
            val rises = place.almanac(List(4) { change.plusDays(it - 2L) }, zone).map { it.sunrise.on(zone) }
            for ((a, b) in rises.zipWithNext()) {
                assertTrue(Duration.between(a, b).minusHours(24).abs() < Duration.ofMinutes(2), "$a $b")
            }
            assertNear(rises[1].toLocalTime().plusHours(hours), rises[2].toLocalTime(), 2)
            assertNear(rises[2].toLocalTime(), rises[3].toLocalTime(), 2)
        }
    }

    // Places where the sun rises around midnight on the clocks of New York, on days of 23, 24 and 25 hours. The same
    // sunrises, found with a clock of the place on which they are at about 6 o'clock, say on which day each one is
    @Test
    fun everySunriseIsOnItsDay() {
        val zone = ZoneId.of("America/New_York")
        var compared = 0
        for (change in listOf(LocalDate.of(2026, 3, 8), LocalDate.of(2026, 11, 1))) {
            for (longitude in 0..40) {
                val place = Place(0.0, longitude.toDouble())
                val own = ZoneOffset.ofTotalSeconds(longitude * 240)
                val rises = place.almanac(List(9) { change.plusDays(it - 4L) }, own)
                    .map { it.sunrise.on(zone) }
                val dates = List(5) { change.plusDays(it - 2L) }
                for ((date, day) in dates.zip(place.almanac(dates, zone))) {
                    // Too close to midnight to say on which side it is
                    if (rises.any { it.plusMinutes(1).toLocalDate() != it.minusMinutes(1).toLocalDate() }) continue
                    val expected = rises.firstOrNull { it.toLocalDate() == date }
                    assertEquals(expected == null, day.sunrise == null, "$longitude: $date $expected $day")
                    if (expected == null) continue
                    assertTrue(Duration.between(expected, day.sunrise.on(zone)).abs() <= Duration.ofSeconds(5), "$expected $day")
                    compared++
                }
            }
        }
        assertTrue(compared > 300, "$compared")
    }

    // Far north the June sun does not set and the December sun does not rise
    @Test
    fun aDayWithoutSunrise() {
        for (month in listOf(6, 12)) {
            val north = Place(80.0, 0.0).almanac(LocalDate.of(2026, month, 21), ZoneOffset.UTC)
            assertNull(north.sunrise)
            assertNull(north.sunset)
            assertEquals(month == 6, north.isSunUpAtStart)
        }
        assertNotNull(Place(0.0, 80.0).almanac(LocalDate.of(2026, 6, 21), ZoneOffset.UTC).sunset)
    }

    // At latitude 70 the first sunsets after the summer: one just after midnight and one before the next midnight.
    // PyEphem 4.2.1 gives 00:03:19 and 23:30:41
    @Test
    fun theLastOfTwoSunsets() {
        val zone = ZoneOffset.ofHoursMinutes(9, 20)
        val day = Place(70.0, 140.0).almanac(LocalDate.of(2027, 7, 28), zone)
        assertNear(LocalTime.of(23, 30, 41), day.sunset.on(zone).toLocalTime(), 1)
        // Up when the day starts, down when it ends
        assertTrue(day.isSunUpAtStart)
    }

    // The sun rises less than half a second before midnight, so a time rounded up would be on the next day. In the
    // second case it sets a few milliseconds before midnight, which is midnight in the minutes that Rust returns
    @Test
    fun aTimeIsNotRoundedIntoTheNextDay() {
        fun check(latitude: Double, longitude: Double, date: LocalDate, zone: ZoneId, event: (AlmanacDay) -> Instant?) =
            assertEquals(date, event(Place(latitude, longitude).almanac(date, zone)).on(zone).toLocalDate())
        check(-40.0, 0.0, LocalDate.of(2011, 1, 24), ZoneId.of("America/New_York")) { it.sunrise }
        check(-40.0, 36.0, LocalDate.of(2017, 8, 18), ZoneId.of("Asia/Tokyo")) { it.sunset }
    }

    // At the end of 2011-12-29 Samoa moved across the date line
    @Test
    fun aSkippedDate() {
        val zone = ZoneId.of("Pacific/Apia")
        val place = Place(-13.8, -171.8)
        val failure = assertFailsWith<IllegalArgumentException> { place.almanac(LocalDate.of(2011, 12, 30), zone) }
        assertEquals("2011-12-30 does not exist in Pacific/Apia", failure.message)
        assertNotNull(place.almanac(LocalDate.of(2011, 12, 29), zone).sunrise)
        assertNotNull(place.almanac(LocalDate.of(2011, 12, 31), zone).sunrise)
    }

    // Without java.time: the same day, a part of it, and two days in the order asked for
    @Test
    fun aDayBetweenTwoInstants() {
        val greenwich = Place(51.48, 0.0)
        val start = Instant.parse("2026-03-20T00:00:00Z")
        val day = greenwich.almanac(start, start + 1.days)
        assertEquals(greenwich.almanac(march20, ZoneOffset.UTC).toString(), day.toString())
        val part = greenwich.almanac(start, start + 18.hours)
        assertEquals(day.sunrise, part.sunrise)
        assertNull(part.sunset)
        val two = greenwich.almanac(listOf(start + 1.days..<start + 2.days, start..<start + 1.days))
        assertEquals(day.toString(), two[1].toString())
        assertTrue(assertNotNull(two[0].sunrise) > start + 1.days)
    }

    @Test
    fun aWrongDay() {
        val place = Place(0.0, 0.0)
        val start = Instant.parse("2026-03-20T00:00:00Z")
        for (length in listOf(0.days, -1.days, 2.days + 1.nanoseconds)) {
            assertFailsWith<IllegalArgumentException> { place.almanac(start, start + length) }
            assertFailsWith<IllegalArgumentException> { place.almanac(listOf(start..<start + 1.days, start..<start + length)) }
        }
        assertNotNull(place.almanac(start, start + 2.days).sunrise)
        assertNull(place.almanac(start, start + 1.milliseconds).sunrise)
    }

    // An instant can be further away than the 64-bit milliseconds of Rust
    @Test
    fun aDayTooFarAway() {
        val place = Place(0.0, 0.0)
        val first = Instant.fromEpochMilliseconds(Long.MIN_VALUE) + 2.days
        val last = Instant.fromEpochMilliseconds(Long.MAX_VALUE) - 2.days
        for (start in listOf(first, last - 1.days)) {
            // (the formulas are not made for these years, but the numbers do not overflow)
            assertTrue(place.almanac(start, start + 1.days).moonIllumination in 0.0..1.0)
        }
        val farther = listOf(-1, 1).map { Instant.fromEpochSeconds(it * 31_000_000_000_000_000) }
        for (start in listOf(first - 1.milliseconds, last - 1.days + 1.milliseconds) + farther) {
            val failure = assertFailsWith<IllegalArgumentException> { place.almanac(start, start + 1.days) }
            assertTrue("too far" in failure.message.orEmpty(), failure.message)
        }
        for (date in listOf(LocalDate.MIN, LocalDate.MAX)) {
            val failure = assertFailsWith<IllegalArgumentException> { place.almanac(date, ZoneOffset.UTC) }
            assertTrue("too far" in failure.message.orEmpty(), failure.message)
        }
    }

    @Test
    fun equalByAllValues() {
        val start = Instant.fromEpochSeconds(0)
        fun day(sunrise: Instant? = start, sunset: Instant? = start, moon: Double = 0.0, up: Boolean = false) =
            AlmanacDay(sunrise, sunset, moon, up)
        val others = listOf(day(sunrise = null), day(sunset = null), day(moon = 1.0), day(up = true))
        // A new value needs a day that differs in it, here and in equals
        assertEquals(others.size, AlmanacDay::class.java.declaredFields.size)
        assertEquals(others.size + 1, (others + day()).toSet().size)
        for (other in others) assertNotEquals(day(), other)
        assertNotEquals<Any>(day(), "")
        assertEquals(day(moon = Double.NaN), day(moon = Double.NaN))
        assertNotEquals(day(moon = 0.0), day(moon = -0.0))

        val place = Place(35.68, 139.77)
        val (first, second) = List(2) { place.almanac(march20, ZoneOffset.UTC) }
        assertEquals(first, second)
        assertEquals(first.hashCode(), second.hashCode())
    }

    @Test
    fun placesAndFailures() {
        for ((latitude, longitude) in listOf(90.0 to 180.0, -90.0 to -180.0)) Place(latitude, longitude).almanac(march20, ZoneOffset.UTC)
        for ((latitude, longitude) in listOf(90.1 to 0.0, -90.1 to 0.0, 0.0 to 180.1, 0.0 to -180.1, Double.NaN to 0.0, 0.0 to Double.NaN)) {
            assertFailsWith<IllegalArgumentException> { Place(latitude, longitude) }
        }
        assertEquals(emptyList(), Place(0.0, 0.0).almanac(emptyList(), ZoneOffset.UTC))
        // A failure in Rust is an exception and does not end the process
        val none = Native::class.java.getMethod("almanac", Double::class.java, Double::class.java, LongArray::class.java, LongArray::class.java)
        assertFailsWith<java.lang.reflect.InvocationTargetException> { none.invoke(null, 0.0, 0.0, null, null) }
        assertNotNull(Place(0.0, 0.0).almanac(march20, ZoneOffset.UTC).sunrise)
    }
}
