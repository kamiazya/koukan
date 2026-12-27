package koukan.sky

import koukan.Native

/** Sunrise and sunset (minutes from local midnight; `null` on a day without one) and the lit part of the moon (0 to 1). */
public data class Day(public val rise: Float?, public val set: Float?, public val moon: Float) {
    public companion object {
        /**
         * [days] days at a place (degrees), from the local midnight [firstMidnight] (epoch milliseconds). Steps by 24
         * hours, so it assumes a place without daylight saving time.
         */
        public fun of(latitude: Double, longitude: Double, firstMidnight: Long, days: Int): List<Day> {
            require(latitude.isFinite() && longitude.isFinite() && days >= 0) { "$latitude, $longitude, $days days" }
            val found = Native.almanac(latitude, longitude, firstMidnight, days)
            fun time(i: Int) = found[i].takeUnless { it.isNaN() }
            return List(days) { Day(time(STEP * it), time(STEP * it + 1), found[STEP * it + 2]) }
        }

        private const val STEP = 3
    }
}
