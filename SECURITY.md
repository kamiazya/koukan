# Security policy

## Reporting a vulnerability

Please report vulnerabilities privately through GitHub's private vulnerability reporting: open the **Security** tab of this repository and choose **Report a vulnerability**. Do not open a public issue for a security problem.

Please include what is affected, how to reproduce it, and what impact you expect. We will acknowledge the report and keep you informed while it is investigated.

## Scope

Reports are handled against the latest commit on `main`. The crates have no releases. The Kotlin bindings have: the files of a release are never replaced, so a fix for them is a new version.

In scope: the Rust and WGSL code in `crates/`; the bindings for other languages, with the native code they load and the released files (now those for Kotlin, in `kotlin/`; bindings added later are in scope as well); the CI configuration and the repository settings. For example: a panic, an unbounded allocation or loop, or a NaN or infinity reachable from inputs that the documentation says are accepted; WGSL that fails validation or reads out of bounds; a call of a binding that crashes the process or reads memory out of bounds; a released file that was not built from the commit it names; or a workflow that exposes a token or runs untrusted code with write access.
