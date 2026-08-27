# QA Record

The final quality sequence completed `cargo fmt --all -- --check`, `cargo test --offline`, `cargo clippy --offline -- -D warnings`, and `cargo build --release --offline` on Rust 1.75.0. The test suite passed one SHA-256 known-vector unit test and four filesystem-manifest contract tests.

An optimized binary was exercised with a temporary directory. It captured one file to an external manifest, reported a clean verification, then reported a modified file through `--json` with the expected nonzero drift exit code `3`. No artifact content was uploaded or committed during the check.

The initial dependency-resolution attempt timed out against the remote crate registry. The project was revised to a standard-library implementation, then retested offline; this is documented as a reproducibility decision rather than concealed as a successful third-party dependency install.
