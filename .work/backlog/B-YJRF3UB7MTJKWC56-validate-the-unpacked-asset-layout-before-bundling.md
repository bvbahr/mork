---
created: 2026-12-08
---

# B-YJRF3UB7MTJKWC56 Validate the unpacked asset layout before bundling

## Why
A marker's existence does not establish that unpacked assets match the current layout. The doll-mesh deploy accepted an older .unpacked folder lacking the placed manifest and doll pack, then failed at runtime. Packaging should reject or refresh incompatible inputs before shipping rather than make a valid build fail at client load.

## Notes
From U-2PXDSVTF7DRXZ6MB. scripts/bundle.sh only checks for .unpacked; tools/assets/src/unpack.rs owns the layout-aware stamp. Reuse that authority during preparation and cover the old-layout/missing-manifest case. Do not duplicate its stamp format in shell. This differs from compiled-content launch defaults (B-2WDRF7ZP3EXZWRI7).
- The bare `.unpacked` marker test is repeated in scripts/bundle.sh, fixtures.sh, ui-screen.sh and frames.sh (and pitch.sh on task/pitch); one layout-aware check through tools/assets' stamp serves all.
