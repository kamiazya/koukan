package koukan.check;

import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.time.LocalDate;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.Callable;
import koukan.sky.AlmanacDay;
import koukan.sky.JavaTimeKt;
import koukan.sky.Place;

/** Calls the library in different ways and writes what came out. Nothing here is of Android. */
final class Checks {
    private static final Place TOKYO = new Place(35.68, 139.77);
    private static final ZoneId JAPAN = ZoneId.of("Asia/Tokyo");
    private static final int ROUNDS = 200;

    private final StringBuilder lines = new StringBuilder();
    private int passed;
    private int all;

    /** A line for each check, after a line with the result. */
    static String run() {
        Checks checks = new Checks();
        checks.check("a day in Tokyo", () -> {
            String day = tokyo(LocalDate.of(2026, 6, 21)).toString();
            // As on a desktop JVM. The last digits of the moon can depend on the mathematical functions of the system
            require(day.startsWith("AlmanacDay(sunrise=2026-06-20T19:25:20Z, sunset=2026-06-21T09:59:59Z, moonIllumination=0.46408")
                && day.endsWith(", isSunUpAtStart=false)"), day);
            return day;
        });
        checks.check("summer and winter in the far north", () -> {
            Place north = new Place(69.65, 18.96);
            ZoneId norway = ZoneId.of("Europe/Oslo");
            AlmanacDay summer = JavaTimeKt.almanac(north, LocalDate.of(2026, 6, 21), norway);
            AlmanacDay winter = JavaTimeKt.almanac(north, LocalDate.of(2026, 12, 21), norway);
            require(summer.getSunrise() == null && summer.getSunset() == null && summer.isSunUpAtStart(), summer.toString());
            require(winter.getSunrise() == null && winter.getSunset() == null && !winter.isSunUpAtStart(), winter.toString());
            return "the sun is up all day, then down all day";
        });
        List<LocalDate> year = new ArrayList<>();
        for (int i = 0; i < 365; i++) year.add(LocalDate.of(2026, 1, 1).plusDays(i));
        checks.check("a year in one call is the same as day by day", () -> {
            List<AlmanacDay> days = new ArrayList<>();
            for (LocalDate date : year) days.add(tokyo(date));
            require(JavaTimeKt.almanac(TOKYO, year, JAPAN).equals(days), "the days differ");
            return year.size() + " days";
        });
        checks.check("an error of the library arrives as an exception", () -> {
            Method almanac = Class.forName("koukan.Native")
                .getDeclaredMethod("almanac", double.class, double.class, long[].class, long[].class);
            almanac.setAccessible(true);
            try {
                almanac.invoke(null, 0.0, 0.0, null, null);
            } catch (InvocationTargetException e) {
                require(e.getCause() instanceof RuntimeException, String.valueOf(e.getCause()));
                return String.valueOf(e.getCause());
            }
            throw new IllegalStateException("there was no exception");
        });
        checks.check("the same answer again and again, also after an error", () -> {
            List<AlmanacDay> first = JavaTimeKt.almanac(TOKYO, year, JAPAN);
            long[] times = new long[ROUNDS];
            for (int i = 0; i < ROUNDS; i++) {
                long start = System.nanoTime();
                List<AlmanacDay> again = JavaTimeKt.almanac(TOKYO, year, JAPAN);
                times[i] = System.nanoTime() - start;
                require(again.equals(first), "round " + i + " differs");
            }
            Arrays.sort(times);
            return ROUNDS + " times a year: median " + times[ROUNDS / 2] / 1000 + " us, 99% below " + times[ROUNDS * 99 / 100] / 1000
                + " us, longest " + times[ROUNDS - 1] / 1000 + " us";
        });
        String result = checks.passed == checks.all ? "passed" : "FAILED";
        return "result: " + result + " (" + checks.passed + " of " + checks.all + ")\n" + checks.lines;
    }

    private static AlmanacDay tokyo(LocalDate date) {
        return JavaTimeKt.almanac(TOKYO, date, JAPAN);
    }

    private static void require(boolean right, String found) {
        if (!right) throw new IllegalStateException(found);
    }

    private void check(String name, Callable<String> check) {
        all++;
        try {
            String found = check.call();
            passed++;
            lines.append("ok: ").append(name).append(": ").append(found).append('\n');
        } catch (Throwable e) {
            lines.append("FAILED: ").append(name).append(": ").append(e).append('\n');
        }
    }
}
