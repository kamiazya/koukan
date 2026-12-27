# Instructions for agents

- Write in English. Keep every document self-contained: do not link to, quote or mention private repositories, private issue numbers or internal discussions.
- The Rust and the WGSL in `crates/` are the source. There is no proof assistant and no code generator; edit the files directly.
- Keep claims honest. Distinguish measured (with the command and the inputs), tested (with the inputs), assumed and unknown. Do not present a finite test as a guarantee for all inputs.
- Do not weaken a test, a tolerance or a negative control to make a check pass. Report it as unmet.
- Run `bash check.sh` before a pull request (`bash check.sh cpu` for the CPU steps only). A change to a formula must keep the recorded vectors unless the formula is meant to change; say which property the change relies on and how it is tested. If a negative control in `negative-controls.sh` stops failing, the tests no longer notice that wrong formula: fix the tests, not the control.
- `kotlin/native` calls the crates; no crate depends on it, and it holds no formula. When the version or the dependencies of a crate it uses change, update `kotlin/native/Cargo.lock` too.
- A change to WGSL must pass the `gpu` step (Mesa lavapipe) and should be checked with inputs at and around its clamps and thresholds, not only on the existing cases.
- Every file is AGPL-3.0-only unless `THIRD_PARTY_NOTICES.md` says otherwise. Do not add third-party material without its source and license next to it. A new dependency must pass `cargo deny check` (`deny.toml`); do not widen the allowed licenses or sources without saying why.
- Never put links to AI assistant sessions (for example `claude.ai/code/session_...` or a `Claude-Session:` trailer) in commit messages, pull requests, issues or files. They point to private conversations. Run `git config core.hooksPath .githooks` once per clone; the commit-msg hook strips such lines, and CI rejects pull requests that contain them.
