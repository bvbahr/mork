---
created: 2026-12-04
---

# B-PNP4AKH5PAA6JZVW Make tools/assets read AssetsContent instead of its own copy

## Why
TODO: the need or problem, and who has it.

## Notes
The handshake slice found tools/assets parsing assets.json with its own types, beside core's AssetsContent; a field added to one is missed by the other.
