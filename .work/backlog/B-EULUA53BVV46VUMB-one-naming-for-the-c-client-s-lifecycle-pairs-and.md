---
created: 2026-12-08
---

# B-EULUA53BVV46VUMB One naming for the C client's lifecycle pairs and its stderr prefixes

## Why
The C client undoes init with shutdown (terrain, actors_render, gpu_timer), destroy (lock, signal), free (ui_pool, crowd) or release (visit, actors_scene), and world_target_init has no counterpart. Most modules prefix their stderr lines with their name, but the mains, report.c, gpu.c and launch.c do not. A reader cannot tell from a name what a call undoes, or from a line where it came from.

## Notes
From the overarching review of 2026-12-08 (part 3). Suggested: init and shutdown for owned resources, start and stop for threads, a prefix on every module's lines.
