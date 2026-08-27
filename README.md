# Artifact Sentinel

Artifact Sentinel is a **local Rust CLI for release-artifact integrity checks**. It captures a deterministic manifest of regular files, then verifies a later directory against that manifest to expose modified, missing, and unexpected files.

It is designed for practical handoffs of build output, generated asset bundles, or staged release folders. It is not a signature system, SBOM generator, malware scanner, deployment gate, or provenance authority.

## Commands

```text
artifact-sentinel capture <root> --output <manifest>
artifact-sentinel verify <root> --manifest <manifest> [--json]
artifact-sentinel inspect <manifest>
```

Capture and manifest paths must be outside the artifact root. This avoids the manifest appearing as an unexpected artifact during a future verification.

```sh
cargo run --release -- capture ./dist --output ./dist.manifest.json
cargo run --release -- verify ./dist --manifest ./dist.manifest.json
```

| Verification exit code | Meaning |
| --- | --- |
| `0` | Every captured regular file currently matches and no unexpected regular file exists. |
| `2` | Command usage or input error. |
| `3` | Integrity drift was found; review the reported entries. |

## Integrity contract

Each manifest records format version, algorithm name, normalized relative path, byte size, and SHA-256 digest. Capture follows neither symlinks nor ignored build/tooling directories. `.git`, `node_modules`, and `target` are skipped deliberately.

> A clean verification result means only that the local regular files match the supplied manifest under this tool’s comparison contract. It does **not** establish publisher identity, trust, safety, approval, vulnerability status, or permission to deploy.

## Design

The library owns filesystem traversal, path normalization, streaming SHA-256 computation, manifest validation, and drift comparison. The binary owns argument handling, user-readable output, JSON report formatting, and process exit codes. This separation keeps the core deterministic and testable without coupling it to the terminal.

```text
artifact root
    |
    v
regular-file traversal -> normalized relative paths -> SHA-256 + byte size
    |                                                    |
    v                                                    v
deterministic manifest JSON                         verification report
                                                          |
                                             clean / missing / modified / unexpected
```

The current implementation intentionally uses only the Rust standard library. That reduces the dependency surface and permits offline compilation in constrained build environments. See [the architecture record](docs/architecture.md) and [security boundary](docs/security.md) for the design rationale.

## Validation

```sh
cargo fmt --all -- --check
cargo test --offline
cargo clippy --offline -- -D warnings
cargo build --release --offline
```

The test suite covers known SHA-256 output, deterministic capture ordering, default ignored directories, clean verification, modified/missing/unexpected file states, and malformed manifests. The local end-to-end check captures a fixture, verifies it cleanly, then verifies an intentional modification as JSON with exit code `3`.

## Limitations and boundaries

Artifact Sentinel does not upload, execute, delete, mutate, sign, or approve artifact files. It reads selected directories and writes a manifest only when `capture` is explicitly invoked. Non-UTF-8 filenames and symlinks are excluded rather than silently followed. Large directories are processed file by file with a fixed-size buffer, but there is no parallel hashing or progress UI in this release.

Future signing, provenance, or attestation work would require dedicated key custody, trust, authorization, and cryptographic design; it must not be inferred from this file-hash tool.

## License

MIT. See [LICENSE](LICENSE).
