package koukan.sky

import kotlin.time.Duration.Companion.days
import kotlin.time.Duration.Companion.seconds
import kotlin.time.Instant
import koukan.Native

/**
 * A place on Earth, in degrees: [latitude] from -90 to 90 (north positive) and [longitude] from -180 to 180 (east
 * positive).
 */
public data class Place(public val latitude: Double, public val longitude: Double) {
    init {
        require(latitude in -90.0..90.0) { "latitude $latitude is not from -90 to 90 degrees" }
        require(longitude in -180.0..180.0) { "longitude $longitude is not from -180 to 180 degrees" }
    }

    /**
     * The sun and the moon on the day from [start], a local midnight, to [end], the next one. The clocks of the place
     * decide how long that is: 24 hours, or 23 or 25 where they change. If it is not a whole number of minutes, a
     * sunrise or sunset in the last part of a minute is not found: end a day at midnight, not at 23:59:59.
     *
     * The formulas are made for the present. Thousands of years from now there is still an answer, but do not rely on it.
     *
     * @throws IllegalArgumentException if [end] is not after [start], or is more than 2 days after it, or if one of them is
     * about 292 million years from now or further (the last 2 days that fit into epoch milliseconds are refused too).
     */
    public fun almanac(start: Instant, end: Instant): AlmanacDay = almanac(listOf(start..<end)).single()

    /** The same for many days, in the order of [days], in one call of the library. One wrong day fails them all. */
    public fun almanac(days: List<OpenEndRange<Instant>>): List<AlmanacDay> {
        for (day in days) {
            require(day.start < day.endExclusive) { "$day does not end after its start" }
            require(day.endExclusive - day.start <= LONGEST) { "$day is longer than $LONGEST" }
            require(day.start in TIMES && day.endExclusive in TIMES) { "$day is too far from now" }
        }
        fun millis(at: (OpenEndRange<Instant>) -> Instant) = LongArray(days.size) { at(days[it]).toEpochMilliseconds() }
        val found = Native.almanac(latitude, longitude, millis { it.start }, millis { it.endExclusive })
        return days.mapIndexed { i, day ->
            // Just before the end of the day, the minutes can round up to the end
            val last = ((day.endExclusive - day.start).inWholeSeconds - 1).coerceAtLeast(0)
            fun time(minutes: Float): Instant? =
                if (minutes.isNaN()) null else day.start + minOf((minutes * 60.0).toLong(), last).seconds
            val at = STEP * i
            AlmanacDay(time(found[at]), time(found[at + 1]), found[at + 2].toDouble(), found[at + 3] == 1f)
        }
    }

    private companion object {
        /** The numbers of a day in the answer of [Native.almanac]. */
        const val STEP = 4

        /** A date that a zone had twice, when it moved across the date line, is a day of 48 hours. */
        val LONGEST = 2.days

        /** What fits into epoch milliseconds, less a margin for the times that Rust looks at around a day. */
        val TIMES =
            Instant.fromEpochMilliseconds(Long.MIN_VALUE) + LONGEST..Instant.fromEpochMilliseconds(Long.MAX_VALUE) - LONGEST
    }
}

/**
 * The sun and the moon on a day.
 *
 * [sunrise] and [sunset] are whole seconds after the start of the day, rounded down (the formulas are not that exact).
 * Each is `null` on a day on which the sun does not cross the horizon that way, as in summer and in winter near the
 * poles; that is not a failure. A sun that is up or down for less than 5 minutes can be missed too: the formulas cannot
 * tell whether such a day has a sunrise. On the rare day with two of them, they are the first sunrise and the last sunset.
 * [isSunUpAtStart] is whether the sun is up when the day starts. Without sunrise and sunset, it tells a sun that is up
 * all day from one that is down all day.
 * [moonIllumination] is the lit part of the moon 22 hours after the start of the day, from 0 (new) to 1 (full).
 *
 * Two results are equal if all their values are equal. That includes values that a later version adds: with one more
 * value, results that were equal before can differ. Do not keep a hash code from one version to the next.
 */
public class AlmanacDay internal constructor(
    public val sunrise: Instant?,
    public val sunset: Instant?,
    public val moonIllumination: Double,
    public val isSunUpAtStart: Boolean,
) {
    // Not a data class: each new value would break the programs that are compiled with its copy and componentN
    private val values get() = listOf(sunrise, sunset, moonIllumination, isSunUpAtStart)

    override fun equals(other: Any?): Boolean = other is AlmanacDay && values == other.values

    override fun hashCode(): Int = values.hashCode()

    override fun toString(): String =
        "AlmanacDay(sunrise=$sunrise, sunset=$sunset, moonIllumination=$moonIllumination, " +
            "isSunUpAtStart=$isSunUpAtStart)"
}
