---
created: 2026-12-04
---

# B-PYQWHCN7EXOY4HQR Bring launch to first frame under 3 s from a cold GPU

## Why
Launch to first frame is 4.27 s on rob1 against 3 s, about 4.2 s of it the Radeon waking (L-QJRSJPSAI3AV32QW). The owner counts the wake, since a player launching the game meets a cold GPU (D-CBCY4M2MH23FPM7A).

## Notes
perf. The premise, about 4.2 s of a cold GPU's wake, is rob1's Radeon; whether it holds on the reference machine waits on the owner's GPU call (D-I3IQ65MTM54VNXKW). Mark the context's creation apart from the client's own start, then start the GPU's wake at launch, in parallel with the rest of startup, and measure what is left.
- identity and fit read 4.29 s and 4.3-5.2 s on rob1, mostly the cold wake.
- Avatar doll-mesh crowd on rob1, 2026-12-08, f3efc743b3-bded071c: first frame 5162.183 ms, launch-to-init 4421.236 ms, content footprint 44.291 ms/load 11.152 ms. Full evidence on dert shelf avatar/doll-mesh-2026-12-08/drive-crowd-retry.log. Outside CPU 3.1%, powersave, Radeon; the cold-start budget remains unmet.
- doll-load close: retain the remaining motions-file parse-time attribution here when separating the measured cold launch from client loading. The loader's arena/no-net-heap tests pass and manifest trimming is done; no new startup timing is claimed for typed selection. Doll-mesh owns the full startup evidence.
