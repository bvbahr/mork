# Plan: task/map-squares

DESIGN.md holds the bound, the rules that keep it, and the pace. Each step below is one brief and one review, and leaves the branch whole. Nothing in the game asks for a square until the slice does.

The seconds are estimates of what a step adds to the suite. The sum may not pass 3 s of the 10 or so that main has left for everything. If one does, its wide part moves to a run by hand and a small sample stays.

1. **The bound, on paper:** DESIGN.md, then its review.
2. **Countries, places and links,** with their content keys and what is refused.
   - Tests, about 1 s: one refused entry a rule; the links' branch and bound in whole numbers (the longest link, 16 partners, 44 pairs); links joined and free of triangles, with ties made on purpose; hashes near the start and at the world's end; the same places whichever is asked for first.
3. **Roads without tunnels,** main roads, and the ground at a node. First the open proof: that a bank ends within 64 m of its corridor, with the refusal it needs.
   - Tests, about 0.5 s: every facet of a few seeds' treads; a node the same from both squares at borders and corners; no road or place left out that would shape a node.
4. **Tunnels,** with the 500 m, points in 256ths and one voxel more of cover.
   - Tests, about 0.5 s: cover from the room's outline, floor and room for every tunnel of a fixed set of seeds; every link near by checked, those that share a place included; the cover's ground equal to the finished list's.
   - By hand, once: the main roads on 18 seeds not used before, with and without the rules. More than 1 in 100 lost disproves them.
5. **Lone buildings, the finished list and the builder in its store.** Then the search for the costliest square, over seeds and content inside the ranges. The worst becomes a named case.
   - Tests, about 0.5 s: counts of every part against its cap, on the named case and a sample; nothing allocated after start; hashes in debug and release, on Linux and Windows.
   - By hand: the search itself.
6. **The costliest square on the reference machine,** by "Measuring" in DESIGN.md. It sets the pace, which goes to the slice with its waits.

If 6 allows no pace of 3 ticks or faster, the slice changes how one joins. A longer patience is the owner's to say.

## Verification
- *Bound*: step 5's counts fail past the caps, part by part.
- *Same everywhere*: the hashes of steps 2 to 5, checked by CI.
- *Content*: one refused entry for each range in DESIGN.md and each rule under "Refused at load" in DESIGN-map.md.
- *Tunnels*: step 4, on the final ground.
- *Time*: step 6, once, with both limits written before.
