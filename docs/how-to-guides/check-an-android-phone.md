# Check the Kotlin bindings on an Android phone

A small app calls the library on the phone and shows whether the answers are right. It needs Android 8 or later, has no
permission for the network, and is not a release.

1. In the **Actions** tab of the repository, choose **check-app**, then **Run workflow**. This needs write access.
2. On the phone, sign in to GitHub in the browser, open the finished run, and download `koukan-check.apk` under
   **Artifacts**. It stays there for 7 days, and everyone who is signed in to GitHub can download it.
3. If an older **koukan check** is on the phone, remove it first: each run signs the app with a new key, and Android does
   not replace an app with one of another key. The app stores nothing.
4. Open the file, and allow the browser to install apps if Android asks.
5. Open **koukan check**. The first line should be `result: passed (5 of 5)`. **Share this report** sends the text.

The page of the run also shows the commit and the SHA-256 of the file.
