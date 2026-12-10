---
date: 2026-12-10
read_if:
  - you find which checkout a cargo target folder was built from
refs:
  - scripts/prune-builds.sh#built_from
---

# L-F2KTXHF442YSOWH6 A bare cargo test names the workspace path only in library metadata and debug info

## Observation
A bare `cargo test` names the workspace's absolute path only in the metadata of the workspace libraries it compiles (*.rmeta) and in executables' debug info; its deps/*.d dep-info names workspace sources relative to the workspace root. Only a `cargo build`'s uplifted <profile>/*.d names them absolutely.

## Why it matters
To tell a target folder's checkout from its contents, read the *.rmeta files as well as the dep-info; a crate with no workspace library dependency leaves only the debug info.
