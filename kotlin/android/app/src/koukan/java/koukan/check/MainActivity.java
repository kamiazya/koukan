package koukan.check;

import android.app.Activity;
import android.content.Intent;
import android.os.Build;
import android.os.Bundle;
import android.system.Os;
import android.util.Log;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import java.io.File;

/**
 * Checks the library on this device, and shows a report that can be read and shared without a computer. The app has no
 * permission for the network: a report leaves the device only if somebody shares it.
 */
public final class MainActivity extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        TextView text = new TextView(this);
        text.setText("Checking...");
        text.setTextIsSelectable(true);
        Button share = new Button(this);
        share.setText("Share this report");
        share.setEnabled(false);
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        page.addView(share);
        page.addView(text);
        ScrollView scroll = new ScrollView(this);
        scroll.setFitsSystemWindows(true); // below the bars of the system
        scroll.addView(page);
        setContentView(scroll);

        new Thread(() -> {
            String report = report();
            for (String line : report.split("\n")) Log.i("koukan-check", line);
            runOnUiThread(() -> {
                text.setText(report);
                share.setOnClickListener(view -> startActivity(Intent.createChooser(
                    new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, report), null)));
                share.setEnabled(true);
            });
        }).start();
    }

    private String report() {
        // Where Android looks for the libraries: its name is that of the processor they are for
        String library = new File(getApplicationInfo().nativeLibraryDir).getName();
        String processor = Os.uname().machine;
        // On a processor of another kind, Android translates the library
        boolean same = library.equals(processor) || library.equals("arm64") && processor.equals("aarch64");
        return Checks.run()
            + "koukan: " + BuildConfig.VERSION_NAME + ", commit " + BuildConfig.COMMIT + "\n"
            + "built with: " + BuildConfig.RUST + "\n"
            + "library: " + library + ", processor: " + processor + (same ? "" : " (translated)") + "\n"
            + "Android: " + Build.VERSION.RELEASE + " (API " + Build.VERSION.SDK_INT + ")\n"
            + "device: " + Build.MANUFACTURER + " " + Build.MODEL + "\n";
    }
}
