---
created: 2026-12-04
---

# B-QC7NA3U4P2F2E7IH Shrink the deploy bundle

## Why
perf. The bundle is 61 MB, unstripped with debug info, compressed only in transit; fine on the LAN, slow over anything else.

## Notes
Strip the release binaries or split the debug info, keeping symbols here for crash reports (B-OYVBBPOAE3MX4GN2).
- Measured split (task/bundle-cost): strip --strip-debug on every binary, the server's included, takes the bundle from 253 to 61 MB unpacked and 61.7 to 17.8 MB packed.
