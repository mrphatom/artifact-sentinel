# Security Boundary

## What the tool does

Artifact Sentinel reads regular files selected by a local path, computes SHA-256 digests with a fixed-size read buffer, and compares the observed record set with a parsed local manifest. It writes a manifest only through the explicit `capture --output` command.

| Area | Control | Limitation |
| --- | --- | --- |
| Symlink traversal | Symlinks are skipped. | Symlink targets are not attested. |
| Path escape | Records must be normalized relative UTF-8 paths; malformed manifest paths are rejected. | Filesystem permissions and mount behavior remain host concerns. |
| Manifest self-inclusion | The CLI rejects a manifest path lexically inside the selected root. | Users should keep manifests alongside, not inside, release directories. |
| Memory use | Files are read with a fixed 64 KiB buffer. | Metadata records still scale with the file count. |
| Integrity interpretation | Drift receives explicit states and exit code `3`. | A matching hash is not a signature or a security approval. |

The utility never executes files, follows links, connects to the network, uploads artifacts, accesses credentials, or performs deletion. The manifest contains artifact filenames, byte sizes, and hashes; it should be handled according to the sensitivity of the artifact inventory.
