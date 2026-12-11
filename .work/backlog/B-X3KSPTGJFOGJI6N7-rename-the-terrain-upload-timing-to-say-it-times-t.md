---
created: 2026-12-11
---

# B-X3KSPTGJFOGJI6N7 Rename the terrain-upload timing to say it times the whole step

## Why
`terrain-upload` times the whole terrain step, nearly all of it the cull, while `terrain-pages` times the C `terrain_upload`: the name says the part that is not the cost (task/terrain-spike).

## Notes
The budget names it, so the rename moves `trials.json` and the baselines with it (`terrain-step`, say).
