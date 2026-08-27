# Spec: Artifact Sentinel

## Objective

Artifact Sentinel is a local Rust command-line tool for capturing and verifying the contents of a release-artifact directory. It writes a deterministic JSON manifest containing normalized relative paths, byte sizes, and SHA-256 digests. On verification, it reports modified, missing, and unexpected regular files with an explicit nonzero exit status when integrity drift is found.

## User problem

Teams frequently hand off a build directory, static release bundle, or generated artifact archive without an easily reviewable integrity record. Artifact Sentinel offers a local, reproducible check without claiming software provenance, signing, malware detection, or deployment approval.

## Commands

| Command | Purpose |
| --- | --- |
| `capture <root> --output <manifest>` | Traverse a local directory and write a deterministic manifest. |
| `verify <root> --manifest <manifest> [--json]` | Compare the current directory against a captured manifest. |
| `inspect <manifest>` | Print the manifest summary without touching the artifact directory. |

## Contract

Only regular files are recorded. Directory entries and symlinks are skipped, ignored directories include `.git`, `node_modules`, and `target`, and a path is normalized to a UTF-8 relative slash-separated form. A capture output is not a signature, an SBOM, an authorization record, a vulnerability scan, or a substitute for software supply-chain controls.

## Architecture

The `domain` module owns manifest types, path normalization, filesystem traversal, hashing, and comparison. The `cli` module owns argument parsing, formatting, and exit-code mapping. Domain code returns structured results and errors; process exit occurs only at the top-level binary.

## Validation

Unit and integration-style filesystem tests cover deterministic ordering, same-content verification, a modified file, a deleted file, an unexpected file, ignored directory handling, and malformed manifests. The release gate runs `cargo fmt --check`, `cargo test`, `cargo clippy -- -D warnings`, and `cargo build --release`.

## Boundaries

The application performs read-only directory traversal except when explicitly writing the user-named manifest path during `capture`. It never uploads artifacts, runs artifact binaries, follows symlinks, deletes files, signs claims, makes deployment decisions, or uses secrets. A future signing/provenance feature would require separate key-management and authorization design.
