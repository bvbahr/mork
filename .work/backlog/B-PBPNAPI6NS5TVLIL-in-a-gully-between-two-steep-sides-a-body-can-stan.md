---
created: 2026-12-28
---

# B-PBPNAPI6NS5TVLIL In a gully between two steep sides a body can stand still, and a crowd there costs most of a tick

## Why
Between two sides past 50 degrees whose own line is gentle, the question whether a body is borne takes up to 68 sweeps and is asked after every part of a walk, so a step reaches its cap of 384 sweeps and the body stands or creeps. The owner dropped the cure from the new ground's work on 2026-12-28 (sheet `narrow-gullies` on the shelf), as it hasn't been met in the game's own ground: over 43,491 places the cap held no body fast, and of 247 million ticks one reached it in a gully. A siege's packs stop at such a gully's mouth.

It is real in made-up gullies: 18 of 19,968 walks still stood after 4 s (`facet-body/step4c2-probe-after-slide.txt` on the shelf), and 256 steps at the cap in one take 29 ms on the reference machine (`facet-body/step7-rob1.txt`). Take it up when a body is seen to stand still in a gully in play, or when players or mods can shape such ground.

Where to begin: `facet-body/step4c2-trial-report.md` (four variants, none of which passed all its checks), `step4c2-choice-review.md` (a finite fall that solves a lasting crease by geometry) and `step4c2-branch.diff` (all of the trial's code, with its probe). In the code: `fall` in core/src/movement/facets/step.rs.

## Done-when
- `held_gully_walk_gets_at_least_half_as_far_with_the_cap` (core/src/movement/facets/cap_tests.rs) runs without `#[ignore]` and passes
- No body's question of bearing is answered otherwise than DESIGN's rule has it, over the patches and pairs the facet tests use
- The step's sweeps at p99 are no more than today's on every patch

## Notes
Two more effects of the same steps, both only on made-up ground so far (`new-ground/triage-2026-12-28.md` on the shelf):
- A replay has room for 5,200 sweeps, 13 steps at the cap (core/src/movement/facets/step.rs). In such a gully it can run out again and again, and the player's view then jumps back each time. Ordinary ground takes 7.9 sweeps a step on average and 37 at p99.
- A body was held between the floor and a low roof with 1.5 mm to spare.
