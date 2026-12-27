package koukan.sky

import java.time.LocalDate
import java.time.ZoneId
import kotlin.time.Instant
import kotlin.time.toKotlinInstant

/**
 * [Place.almanac] for the day that is [date] on the calendar and the clocks of [zone].
 *
 * @throws IllegalArgumentException if the zone skipped that date, as Samoa skipped 2011-12-30, or if the date is about
 * 292 million years from now or further.
 */
public fun Place.almanac(date: LocalDate, zone: ZoneId): AlmanacDay = almanac(listOf(date), zone).single()

/** The same for many days, in the order of [dates], in one call of the library. One skipped date fails them all. */
public fun Place.almanac(dates: List<LocalDate>, zone: ZoneId): List<AlmanacDay> =
    almanac(
        dates.map { date ->
            require(date < LocalDate.MAX) { "$date is too far from now" } // it has no next day
            val day = date.midnight(zone)..<date.plusDays(1).midnight(zone)
            require(!day.isEmpty()) { "$date does not exist in $zone" }
            day
        }
    )

private fun LocalDate.midnight(zone: ZoneId): Instant = atStartOfDay(zone).toInstant().toKotlinInstant()
