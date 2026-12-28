package koukan.check;

import android.app.Activity;
import android.os.Bundle;
import android.util.Log;
import java.time.LocalDate;
import java.time.ZoneId;
import koukan.sky.AlmanacDay;
import koukan.sky.JavaTimeKt;
import koukan.sky.Place;

/** Writes the almanac of a day to the log, or why there is none. */
public final class MainActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        String result;
        try {
            if (getIntent().getBooleanExtra("load", false)) System.loadLibrary("koukan_kt");
            Place tokyo = new Place(35.68, 139.77);
            AlmanacDay day = JavaTimeKt.almanac(tokyo, LocalDate.of(2026, 6, 21), ZoneId.of("Asia/Tokyo"));
            result = day.toString();
        } catch (Throwable e) {
            result = e.toString();
        }
        Log.i("koukan-check", result);
    }
}
