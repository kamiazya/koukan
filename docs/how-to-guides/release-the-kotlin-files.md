# Release the files of the Kotlin bindings

The workflow `release-kotlin` builds the files and writes a draft. A person publishes it. This needs write access to the
repository.

1. For a new version, change it everywhere in `kotlin/` (search for the old one, such as `0.1.0`) and in
   [Use koukan from Kotlin](use-from-kotlin.md), and merge that into `main`.
2. In the **Actions** tab, choose **release-kotlin**, then **Run workflow** on `main`, with that version, such as `0.1.0`.
   It stops if the version differs from `kotlin/build.gradle.kts`, or if there is already a release, a draft or a tag
   `kotlin-v<version>`. It overwrites nothing.
3. Open the draft under **Releases**. Compare the commit, the list of the files and their SHA-256 with `SHA256SUMS` in the
   log of the job `build`, and complete the notes.
4. Publish it. Only now does GitHub make the tag, on the commit of the draft.
5. Choose **check-release**, then **Run workflow** on `main`. It builds an Android app from the published files, without
   the sources of koukan, Rust or the NDK, and runs it in two emulators: with memory pages of 4 KB and of 16 KB.

To repeat a run before that, delete the draft first, also one that a failed run left behind. An attestation of
the earlier files stays, and does no harm: it names them by their SHA-256.

After publishing, do not replace a file, even a wrong one: release a new version.

To see that a downloaded file was built by this workflow:

```sh
gh attestation verify <file> --repo kamiazya/koukan \
  --signer-workflow kamiazya/koukan/.github/workflows/release-kotlin.yml
```
