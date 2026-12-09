---
created: 2026-12-09
priority: '3'
---

# B-OEN3T3IUT2PGAZC3 prune-builds takes a lookup that failed as proof its checkout is gone

## Why
D-KMHXC6H3SEWTS7QP keeps an output whenever the lookup itself fails, but `lookup` (scripts/prune-builds.sh) judges by `[ -e ]`, `[ -L ]` and `[ -d ]`, which are false on any error: an entry that cannot be read (an I/O error, a dead mount) under a searchable folder reads as absent, and `--remove` removes its output.

## Notes
- From overarching review 18. sh's test cannot tell why it failed, so prove absence positively: at the nearest ancestor that is a searchable folder, the next component is absent only when the folder's listing can be read and does not name it; a listing that fails, or names an entry that cannot be looked up, is unknown.
- prune-builds-test.sh: such a path is listed unknown and survives `--remove`.
- Land before any unattended `--remove` (B-Z2G566HU4QPTEJET).
