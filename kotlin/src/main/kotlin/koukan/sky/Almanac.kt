package koukan.sky

import java.time.LocalDate
import java.time.ZoneId
import java.time.ZonedDateTime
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
     * The sun and the moon on [date], a day of the calendar in [zone].
     *
     * @throws IllegalArgumentException if the zone skipped that date, as Samoa skipped 2011-12-30.
     */
    public fun almanac(date: LocalDate, zone: ZoneId): AlmanacDay = almanac(listOf(date), zone).single()

    /** The same for many days, in the order of [dates], in one call of the library. One skipped date fails them all. */
    public fun almanac(dates: List<LocalDate>, zone: ZoneId): List<AlmanacDay> {
        val starts = dates.map { it.atStartOfDay(zone) }
        val ends = dates.map { it.plusDays(1).atStartOfDay(zone) }
        for (i in dates.indices) require(starts[i] < ends[i]) { "${dates[i]} does not exist in $zone" }
        fun millis(at: List<ZonedDateTime>) = LongArray(at.size) { at[it].toInstant().toEpochMilli() }
        val found = Native.almanac(latitude, longitude, millis(starts), millis(ends))
        return dates.mapIndexed { i, date ->
            fun time(minutes: Float): ZonedDateTime? =
                // Just before the end of the day, the minutes can round up to the end
                if (minutes.isNaN()) null
                else minOf(starts[i].plusSeconds((minutes * 60.0).toLong()), ends[i].minusSeconds(1))
            val at = STEP * i
            AlmanacDay(date, time(found[at]), time(found[at + 1]), found[at + 2].toDouble(), found[at + 3] == 1f)
        }
    }

    private companion object {
        /** The numbers of a day in the answer of [Native.almanac]. */
        const val STEP = 4
    }
}

/**
 * The sun and the moon on [date].
 *
 * [sunrise] and [sunset] are in the zone asked for, cut to the second (the formulas are not that exact). Each is `null`
 * on a day on which the sun does not cross the horizon that way, as in summer and in winter near the poles; that is not
 * a failure. On the rare day with two of them, they are the first sunrise and the last sunset.
 * [isSunUpAtStart] is whether the sun is up when the day starts. Without sunrise and sunset, it tells a sun that is up
 * all day from one that is down all day.
 * [moonIllumination] is the lit part of the moon in the evening, from 0 (new) to 1 (full).
 */
public class AlmanacDay internal constructor(
    public val date: LocalDate,
    public val sunrise: ZonedDateTime?,
    public val sunset: ZonedDateTime?,
    public val moonIllumination: Double,
    public val isSunUpAtStart: Boolean,
) {
    override fun toString(): String =
        "AlmanacDay(date=$date, sunrise=$sunrise, sunset=$sunset, moonIllumination=$moonIllumination, " +
            "isSunUpAtStart=$isSunUpAtStart)"
}
