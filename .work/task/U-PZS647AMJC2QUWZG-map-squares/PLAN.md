# Plan: task/map-squares

DESIGN.md holds the bound, the rules that keep it, and the pace. Each step below is one brief and one review, and leaves the branch whole. Nothing in the game asks for a square until the slice does.

The seconds are estimates of what a step adds to the suite. The sum may not pass 3 s of the 10 or so that main has left for everything. If one does, its wide part moves to a run by hand and a small sample stays.

"Closes" names the finding of the design's review that the step closes in code.

1. **The bound, on paper:** DESIGN.md, its review and the one fix round.
2. **Countries, places and links,** with their content keys and what is refused. Closes 4 (ties), 5 (the octagon) and 6 (what is asked for).
   - Tests, about 1 s: one refused entry a rule; the links' branch and bound in whole numbers (the longest link, 16 partners, 44 pairs with the generator's own octagon test); the count of places and links asked for, from the rectangles the generator uses; the grid of equal lengths, joined, with no triangle; hashes near the start and at the world's end; the same places whichever is asked for first.
3. **Roads without tunnels,** main roads, and the ground at a node, with the bank that ends at 127 voxels. Closes 5 at the node.
   - Tests, about 0.5 s: every facet of a few seeds' treads; a node the same from both squares at borders and corners; no road or place left out that would shape a node; no road that does anything at 127 voxels, in the steepest content that loads.
4. **Tunnels,** with the 500 m, points in 256ths and the layer of rock. Closes 1 (the strip), 2 (rock) and 8 (the budget).
   - Tests, about 0.5 s: the strip's nodes equal to a search of the whole box, none twice; nodes kept and looked at under their caps; the layer of rock, floor and room for every tunnel of a fixed set of seeds; every link near by checked, those that share a place included; the cover's ground equal to the finished list's, a tunnel by a town's bank among them.
   - By hand, once: the main roads on 18 seeds not used before, with and without the rules. More than 1 in 100 lost disproves them.
5. **Lone buildings, the finished list and the builder in its store.** Closes 7 (scratch, draws and sides) and the counts of 8. Then the search for the costliest squares, over seeds and content inside the ranges. The worst 32 become named cases.
   - Tests, about 0.5 s: counts of every row against its cap, on the costliest case and a sample; the list's and the scratch's bytes; nothing allocated after start; hashes in debug and release, on Linux and Windows.
   - By hand: the search itself.
6. **The costliest squares on the reference machine,** by "Measuring" in DESIGN.md. Closes 3 (the pace). It sets the pace, which goes to the slice with its waits.

**What the slice owes:** one worker that makes squares and nothing else, beside at least one for chunks. The pace is measured that way and does not hold otherwise.

If 6 allows no pace of 3 ticks or faster, the slice changes how one joins. A longer patience is the owner's to say.

## Verification
- *Bound*: step 5's counts fail past the caps, row by row.
- *Same everywhere*: the hashes of steps 2 to 5, checked by CI.
- *Content*: one refused entry for each range in DESIGN.md and each rule under "Refused at load" in DESIGN-map.md.
- *Tunnels*: step 4, on the final ground.
- *Time*: step 6, with its limit written before.
