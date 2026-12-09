---
created: 2026-12-09
priority: '3'
---

# B-EUUGFBCFZL2CCRLN perf: measure the bundle archive's size and the packaging's time

## Why
perf (task/trial-driver). Nothing measures the bundle archive's size, nor the time `mise run bundle` (scripts/bundle-archive.sh) and trial.sh's results archive (`trials-<host>-<name>.tar.gz`, rewritten after every trial) take, so the packaging's cost is unknown before the owner's machine runs it.

## Notes
Measure both on the build host and the reference machine and record them: the archive's bytes, `mise run bundle`'s wall time cold and with the build already made, and trial.sh's archive step after a full view trial. Related: B-QC7NA3U4P2F2E7IH (shrink the deploy bundle).
