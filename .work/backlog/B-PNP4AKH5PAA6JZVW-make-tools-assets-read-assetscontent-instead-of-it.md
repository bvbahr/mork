---
created: 2026-12-04
---

# B-PNP4AKH5PAA6JZVW Make tools/assets read AssetsContent instead of its own copy

## Why
Two Rust types read assets.json, tools/assets' AssetContent and core's AssetsContent: a field added to one is missed by the other, the tool skips core's validate, and PILLARS has types live in one place per language.

## Notes
The handshake slice found tools/assets parsing assets.json with its own types, beside core's AssetsContent; a field added to one is missed by the other.
