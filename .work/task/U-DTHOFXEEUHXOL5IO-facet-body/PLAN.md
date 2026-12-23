# Plan

Each step is one brief and one review. The first three can show the idea wrong, so they come before anything that only completes it. Everything stays on `task/facet-body`, in `core/src/movement/facets` and its tests; `core/src/movement.rs` gets the module's declaration and nothing else.

A stop means: write down what was found, change DESIGN.md, and have it read again before going on.

## 1. The ground and the exact sweep

Cells, marks, overlap and sweep in whole numbers; the two patches and the foam as test data.

- *Proves:* the box never overlaps the ground after a sweep, at any speed, for every habitus.
- *Tests:* greatest depth against the brute search; random sweeps; speed; seams and chunk borders.
- *Stops the task:* one overlap that no plain mistake explains. The proof is then wrong, and the design falls with it.

## 2. Walking, standing and steep ground

Legs with their lift, following the ground, the slide down and along, the wedge, jumps and falls. No step up yet.

- *Proves:* criterion 3's one rule, and criterion 1 on natural ground.
- *Tests:* standing, the limit on eight headings, sliding, alternating facets, wedge, cliff edges; the passage that slopes down under a low roof; random walks in which every body that stops can leave again.
- *Stops the task:* a body that sticks on untouched ground of either patch where a jump cannot free it.
- *Watch:* the low passage. The prototype did not try it, and going on after the roof is new here.

## 3. The first look at the cost, on the reference machine

A bench of 256 walking bodies on each patch and of one body replayed 12 times, today's step and the new one in turn, both reading a chunk store shaped like the server's. The cells' flags and the gathering of cells are built here, because without them the lookups hide everything else. The performance governor, and a fixed spin timed beside both.

- *Proves:* whether the limits in DESIGN.md are within reach before the rest is written.
- *Goes on:* at most 1.3 ms added at p99 for 256, and 15 µs for one step.
- *Over the limit, under twice:* take the next choices from DESIGN.md's table one at a time, and measure each.
- *Stops the task:* over 2.6 ms or over 30 µs after the cells are gathered.
- *Before the run:* the parent says when the reference machine is free. The limits are not touched after it.

## 4. The step that counts

Levels, the three cases, the two lifts.

- *Proves:* criterion 2, for the player and for each mob's box and speed.
- *Tests:* one and two blocks, rows, holes, hollows, blocks in steps, against a steep facet, hanging by a voxel.
- *Passes:* on land under 28 degrees at least 99 % of single blocks walked up on each patch, and no step given from the ground onto a second block. The first allows for a facet too steep to stand on in front of a block; each miss is listed with its reason.
- *Stops the task:* a miss on gentle ground that is not such a facet. The owner is then asked again, with the cases.

## 5. The questions beside the step, ladders and flight

Overlap, bearing, clearance for a changed mode and for a mob's promotion; whether a jump clears what the step refuses; ladders and flight over the same sweeps; the box a step reads.

- *Proves:* the questions and the step never disagree.
- *Tests:* a random body for which "clear and borne" is true stays where it is in the next step; ladders at a seam between facet and cube; reads stay within the declared box.
- *Stops the task:* nothing expected. If ladders need more than the sweeps give, they become a step of their own.

## 6. Agreement over edits

The act that marks several voxels at once, the overlay, the replay against the step.

- *Proves:* criterion 4.
- *Tests:* two stores, an edit in the middle, a replay from before it; feet under a block's ground made whole; the walk's hash on Linux and on CI's Windows build.
- *Stops the task:* a difference between hosts. Whole numbers leave only the velocity's `f32` to blame, and that would be main's fault too.

## 7. The gate

The finished step on the reference machine, as in step 3, with steps, holes and rows strewn on the patches, and with hunters pressed against walls: that is the tail.

- *Proves:* criterion 5, and that the table of choices was weighed with counts.
- *Stops the task:* as in step 3.

## After this task

slice/faceted-ground takes over the generator's integer nodes, the store and the wire, prediction's overlay, the reduced tier and the callers in DESIGN.md's section 9. P256 and L512 are measured again there, with the real store.
