---
created: 2026-12-04
---

# B-HCCBSYAHGOLNOGEA Frame reports name their render path

## Why
chunk-light's frames report names its renderer but not whether it rendered headless, in a window or under Xvfb; the actor spike's does. A window run is compositor-paced and misleads, so every report must say which it was.

## Notes
When the spikes' clients become the real client, its frame reports carry renderer and render path in the header.
