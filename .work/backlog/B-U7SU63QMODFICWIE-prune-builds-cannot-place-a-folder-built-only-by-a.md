---
created: 2026-12-10
---

# B-U7SU63QMODFICWIE prune-builds cannot place a folder built only by a bare cargo test of a crate with no workspace dependency

## Why
After task/prune-keyless, a folder with no record is judged by the checkout its build names, but a bare `cargo test -p mork-harness` (or --lib tests of mork-test-support or mork-tool-support) names the checkout only in its test executables' debug info, so such a folder stays unknown and is kept.

## Notes
Close it only if such folders turn up in prune-builds' unknown list: read the executables' DWARF comp_dir, or record the checkout from mise's env when cargo runs.
