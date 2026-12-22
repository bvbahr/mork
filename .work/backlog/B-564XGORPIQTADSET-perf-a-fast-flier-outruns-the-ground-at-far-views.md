---
created: 2026-12-22
---

# B-564XGORPIQTADSET perf: a fast flier outruns the ground at far views

## Why
With the walk fixed (8f7ee5df), a fast mover still outruns the ground: noclip at 20 m/s and 30 fps leaves 2,887 chunks of a 128 m view unasked for and 18,538 of a 184 m one, and long falls some, because a pump may change only `held_changes` (128) of what it holds. Beyond asking, making and meshing the chunks falls behind flight at 160 m with two workers, seen on a loaded host only.

## Done-when
- On the reference machine, how far behind the ground is for a flier at 10 and 20 m/s is recorded at the shipped views, with what limits it named: changes a pump, generation or meshing.
- If a setting alone cures it within the pump budget, it is set; else the finding is recorded with its cost.

## Notes
- Only builders fly today, so this waits on a use: vehicles or a flight in the game would make it matter.
