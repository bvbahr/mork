# Plan

Each step is one brief and one review. The first three can show the idea wrong, so they come before anything that only completes it. Everything stays on `task/facet-body`, in `core/src/movement/facets` and its tests; `core/src/movement.rs` gets the module's declaration and nothing else.

A stop means: write down what was found, change DESIGN.md, and have it read again before going on.

Every test is first run with the fault DESIGN.md names for it, and the step's report lists each fault with the test that failed. A test that stays green with its fault in is not done. What would disprove a check is written down before it runs.

## 1. The ground and the exact sweep

Cells, marks, overlap and sweep in whole numbers; the two patches and the foam as test data. The convention for zero, rounding and a box's size, and what kind of face a sweep met.

- *Proves:* the box never overlaps the ground after a sweep, at any speed, for every habitus, and never ends on the far side of a thing.
- *Tests:* greatest depth against the brute search; random sweeps; the thin wall and the single voxel at 64 m/s; seams; the same cut floor in four kinds of field; middles and faces at a depth of exactly zero; all of these across a chunk's border, which the prototype did not have.
- *Stops the task:* one overlap that no plain mistake explains. The proof is then wrong, and the design falls with it.

## 2. Walking, standing and steep ground

What bears a body, legs in their parts, following the ground, the slide down and along, jumps and falls. The least movement content may set. No step up yet.

- *Proves:* criterion 3's one rule, and criterion 1 on natural ground.
- *Tests:* standing, wedge, jump and the promotion's question at 10, 30, 60, 120 and 1000 Hz; the limit on eight headings and along a leg, with the steep strip and legs of 1 m; sliding, alternating facets, cliff edges; the diagonal walk down, also with the second leg stopped; the narrow passage without a jump; the least speed at the fastest tick; random walks.
- *Stops the task:* a body that sticks on untouched ground of either patch where a jump cannot free it; or one that makes no way *without a jump* where every facet within its reach is within the limit.
- *Watch:* content's new check may refuse a kind that loads today. None of the base game's comes near it.

## 3. The first look at the cost, on the reference machine

Before the bench: the reach of a step worked out from content (DESIGN.md, section 7), the cells gathered within it, and the cells' flags, because without them the lookups hide everything else. A read outside the reach fails the test.

The bench runs today's step and the new one in turn, both on a chunk store shaped like the server's, on both patches: passes of 256 hunters with the jump each asks for, whole replays of 12, and single steps. The performance governor, and a fixed spin timed beside both. The step up is not there yet, so its place is taken by what it will ask at most: the same sweeps, with the answer thrown away.

- *Proves:* whether the limits in DESIGN.md are within reach before the rest is written.
- *Expect it to be close or over.* On the loaded build host the prototype was over both limits.
- *Goes on:* at most 1.3 ms added at p99 for 256 turns, and at most 167 µs at p99 for a whole replay.
- *Over a limit, under twice:* take the next choices from DESIGN.md's table one at a time, and measure each.
- *Stops the task:* over 2.6 ms or over 334 µs once the table's first four choices are in.
- *Before the run:* the parent says when the reference machine is free. The limits are not touched after it.

## 4. The step that counts

Levels by the naturally filled middles, the two ways up, and feeling for what lies ahead.

- *Proves:* criterion 2, for the player and for each mob's box and speed.
- *Tests:* one and two blocks, rows, holes, hollows, blocks in steps, against a steep facet; the hole through a sliver, the one filled again by half and the floor partly blocks; a slab one voxel up; a kind with a low `step_height`; under a roof: the rim of 0.65 m, a stepped tunnel, the overhang; a leg of 1 m at one cube and at two.
- *Records:* which voxel bore the body, each step given with its two levels and its rise, whether the fixture could be made, and how many approaches there were. Success is standing on the block meant. The last ticks of every miss are kept.
- *Passes:* on land under 28 degrees at least 99 % of single blocks stood on, on each patch, and no step given from the ground onto a second block. Each miss is listed with its reason.
- *Stops the task:* a miss on gentle ground that is none of three: a facet past the limit; a block on the side of steep ground, whose own column is two below it; a body two voxels or more below the block's top. The owner is then asked again, with the cases. The last two were added after the prototype met them, three times in some 6,000 approaches.

## 5. The questions beside the step, ladders and flight

Overlap, clearance for a changed mode and for a mob's promotion; whether a jump clears what the step refuses; ladders and flight over the same sweeps.

- *Proves:* the questions and the step never disagree.
- *Tests:* a random body for which "clear and borne" is true stays where it is in the next step, wedged ones included; ladders at a seam between facet and cube; reads stay within the declared reach.
- *Stops the task:* nothing expected. If ladders need more than the sweeps give, they become a step of their own.

## 6. Agreement over edits

The act that marks several voxels at once, the overlay, the replay against the step. Marks and `stands_in` take their numbers from where the step takes them.

- *Proves:* criterion 4, for the shared step. The client's own prediction is slice/faceted-ground's to prove.
- *Tests:* two stores, an edit in the middle, a replay from before it; an act across two chunks; the same with one of the chunks missing, broken off with state and judgements as they were, and tried again; an input path for each mark that goes wrong without it; feet under a block's ground made whole.
- *Another host:* the walk's hash is pinned in a test whose name goes into both lists of the Windows job in `.github/workflows/ci.yml`, the filter and the check of its log. The step is done when that job's log shows the line `… the_facet_step_is_pinned_across_builds ... ok`; a green job without it proves nothing.
- *Stops the task:* a difference between hosts. Whole numbers leave only the velocity's `f32` to blame, and that would be main's fault too.

## 7. The gate

Never left out, whatever step 3 said: step 3 measured no real step up. The finished step on the reference machine, with blocks, holes and rows strewn on the patches and hunters pressed against walls, which is the tail. Whole hunters' turns with their jump, whole replays, and single steps, compared as DESIGN.md's "Cost limits" says. Replays of 8 and of the longest the content allows are reported beside them.

- *Proves:* criterion 5, and that the table of choices was weighed with counts.
- *Within both limits:* the task can close.
- *Over a limit, under twice:* the choices left in the table are taken one at a time and measured, until it is within or they are used up. If it is still over then, the task does not close on its own word. The parent gets the figure, what each choice gave, and what it takes from the horde's headroom, and decides before slice/faceted-ground builds on the step. The limit is not moved to fit.
- *Over twice a limit:* the task stops.

## After this task

slice/faceted-ground takes over the generator's integer nodes, the store and the wire, prediction's overlay, the reduced tier and the callers in DESIGN.md's section 10. P256 and L512 are measured again there, with the real store.

When it can be played, two things are judged there that no test here can say:

- whether keeping level speed uphill feels right, at up to 1.56 times the speed along the ground;
- whether being held up by steep facets on rough hills is part of the land or a nuisance.
