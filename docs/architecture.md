# Architecture Record

## Decision

Artifact Sentinel uses a layered, dependency-free design. The Rust library exposes typed data structures and returns structured errors. The command-line binary is a thin adapter that maps validated arguments to library calls and maps comparison state to an exit code.

| Layer | Owns | Does not own |
| --- | --- | --- |
| `src/lib.rs` | Path validation, traversal, byte-size capture, hashing, manifest comparison, drift classification. | Process exit, terminal output, argument syntax. |
| `src/sha256.rs` | Streaming SHA-256 primitive plus known-vector test. | Filesystem access or manifest semantics. |
| `src/manifest_json.rs` | Strict serializer/parser for this manifest schema. | Generic JSON support or network parsing. |
| `src/main.rs` | Command grammar, readable/JSON reporting, exit-code mapping. | Integrity business logic. |

## Determinism

The traversal includes regular files only, recursively skips known tooling directories, converts path separators to normalized relative `/` values, and sorts records lexicographically. Verification emits missing records first, modified records second, and unexpected records last. A manifest is therefore stable for equivalent directory contents regardless of directory enumeration order.

## Dependency decision

The initial implementation does not fetch crates. The first intended dependency resolution could not reach the package registry in the build environment, so the project adopted standard-library traversal, parsing, and streaming hashing rather than hiding the failure or weakening validation. The SHA-256 primitive is protected by the published `abc` known digest test; manifest comparison receives fixture tests. This trade-off favors offline reproducibility while explicitly limiting the manifest parser to Artifact Sentinel’s own schema.
