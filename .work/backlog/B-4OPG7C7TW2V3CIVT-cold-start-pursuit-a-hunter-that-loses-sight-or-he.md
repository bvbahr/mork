---
created: 2026-12-17
---

# B-4OPG7C7TW2V3CIVT Cold-start pursuit: a hunter that loses sight or hears before its first route can stall at an obstacle until it forgets

## Why
Before routes stopped at their followers (f6035526), a zombie's first route over terrain whose graphs are not built yet took about 390 ticks on slice/flow's doorway course (about 430 for one hunter's box), against the 150 ticks `hunt.give_up_s` lets it remember. A hunter that loses sight early, or a wandering one woken by a brief sound on such terrain, steers straight at its remembered place, bumps the obstacle between, and forgets before a route exists. Flow's courses (1c's doorway, 1d's hearing and waking) stage sight or warm the graphs so a route is there; credible staged play does not establish general lost-sight pursuit, and in open play a zombie can still stall at a wall and give up.

## Done-when
- A course over unbuilt graphs at the shipped budget, the player out of sight (or one brief noise) before any route exists: the navigator reaches the remembered place within the course's bound from the tick it lost sight (or heard), where the steering control does not; or the owner rules the case out of scope.
- Whatever changes is the owner's choice among the levers (memory, budget, or a cheaper first route); none is changed without the owner's ruling.

## Notes
- Filed from the post-tracer direction review of slice/flow (horde/direction-flow.md, 2026-12-17), finding 2.
- Not a prerequisite of flow's 1d: its courses prove hearing where a route can exist.
- Figures: flow's STATE.md Evidence (1c's door; graph steps priced at `GRAPH_UNIT`, budget 12000 units a tick).
- The lever is chosen (the owner, 2026-12-22, zombie-routes): a cheaper first route, by slice/tiers' steps 3b (on main, f6035526) and 5, whose test is this item's course. Since 3b the doorway's route comes about 45 ticks after the first look, with the player in sight; the early loss itself is not yet tested.
