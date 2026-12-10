# Review: task/night-tune (U-C6Q227MPER5U6YTO), look D

The built look matches D and the owner's comment in logic, and I found no correctness fault in the shader or the sim. One thing blocks the merge (the cost is unmeasured), and the floor's value needs the owner's eye.

## Must

1. **The blend is unmeasured, so the merge gate is not met.** The owner's `blend-cost` answer was measure-prototype, and the unit's second criterion is "inside the GPU and terrain budgets on the reference machine". STATE's Evidence says "Nothing measured", and its own perf line estimates seven carriers "probably over". The nine-read loop (`client/src/terrain.c:204-211`) should not reach main until the frame and walkers runs exist. The three decisions wait with it, since draft 3 fixes "nine reads a light".

## Should

2. **`sky_floor: 1` meets the owner's words in the sim but barely in the picture** (`content/packs/mork.day-cycle.libsonnet:10`).
   - At exponent 2.2, level 1 draws 0.07 encoded, before face shares (0.5 to 0.8) and occlusion (0.55). DESIGN calls that "near black on most screens" and says "a floor that shows would take two or three levels".
   - The floor only changes the picture where sky light × 4/15 is below 1, the last three or four voxels of sky reach.
   - Main drew those places at 0.24 encoded (the old curve's floor), so sheltered-but-reached places are now darker than before, not brighter.
   - Evidence has no shot of such a place: `final-*.png` shows open ground (level 4) and a sealed tunnel. Add a shot under an overhang or at a cave's mouth at floor 1 against 2 or 3, and let the owner pick. The night's bound is `0..=4`, and it is a content value, so no code changes.
   - `sky_floor: 1` by day is the right reading: it is inert at level 15, and it keeps the floor constant through dusk.

3. **Draft 3's "up to half a level brighter than the sim" is not true of the code.** Each corner is the brightest of four voxels, and flood-filled light falls along both u and v on diagonals. There the square's four corners are L, L+1, L+1 and L+2, so mid-square draws L+1 and the far corner L+2 over a front voxel at L. It should read "half a level to a level mid-square, up to two at a corner, as the mesh's corners". DESIGN options A and C carry the same figure.

4. **Drafts 1 and 2 pull against each other.** Draft 1's why says "perception counts the moonlit overhang as lit". Draft 2 says levels 1 and 2 are not visibly lit and "seen" starts at a threshold chosen later. Draft 1 should say "perceived at the floor" and leave "seen" to draft 2.

5. **The amendment leaves criteria on main that now contradict it.** D-DN5S2O3ILYK6OQWP is `importance: structural`, not a cornerstone, so amending it is sound. These still say the old thing and are the lead's to edit with the decision:
   - milestone `STATE.md:15`, "pitch black without light sources";
   - slice/night `STATE.md:10` and its `DESIGN.md:14,180-181`;
   - the `unlit-black` "always" log line.

6. **The floor's ramp below sky light 1 is held only by the text pin** (`core/src/world/mesh.rs:510`). `pictured` (`mesh.rs:520-524`) works on whole corner levels, so no value test covers an interpolated level between 0 and 1. A float mirror asserting `sky_lit(0.5)` is half the floor and `sky_lit(0)` is 0 would hold it, as `brightness` has one.

## Nit

- `client/src/sky.c:17`: the local `float floor` shadows libm's `floor`; `sky_floor` would be clearer. `log2f` is gone, so check whether `<math.h>` is still needed there.
- `client/src/sky.c:26`, `sky.h:24`: "a slot unused" (`curve.y = 0`) is a leftover of the old layout; move `own` down or name the slot reserved.
- `client/src/actors_render.c:18-19`: the edited comment line overruns the wrap.
- Draft 2's "the picture's never-darker test is unchanged" should say "unchanged in meaning"; `SKIES` gained floors.
- `mesh.rs` `CARRIED_LIGHT_GLSL` lists the `for` line after the lines inside it. The check is unordered `contains`, so it passes, but shader order reads better.
- A grid whose edge voxel is lit (a level-15 source) fades one voxel past the grid, where the view cull (`carried_seen`) may drop it: a pop of under a level, not worth code now.

## What I checked and found sound

1. **Look and sim.**
   - `perceived` (`core/src/world/light.rs:53-58`) gives 0 where sky light is 0 and at least the floor where any reaches.
   - The floor mixes linearly per phase and stays at most the level through the mix (`core/src/world/day.rs:151-162`).
   - Never-darker holds: every corner is at least the front voxel, so where the sim has sky light the blend is at least 1 and the floor is whole; the sim rounds both down.
   - `perceived`, `perceived_with` and `sim_levels` have no callers outside tests, so nothing that reads perception changes.
2. **Shader.**
   - `square` needs no `front[axis]` clamp: along the axis `r` sits 0.5 off the plane.
   - Corners on a shared edge are the same four voxels from either square, so seams are continuous by construction, including where a floor meets a wall (the solid voxels read 0).
   - `carried_cell` returns 0 past the grid, and the reach margin of 5.5 covers the nine reads.
   - The coarse path is untouched.
   - The text mirrors follow the repo's existing pattern and are no more brittle than the ones already there.
3. **Content.**
   - No reader of `falloff` or `floor` is left in code, content or scripts.
   - The exponent refuses 0, negatives, NaN and infinity.
   - `sky_floor` is in the identity hash (`core/src/content/time.rs:92`) and bounded by its phase's level.
   - Logic is in code and values are in content.
4. **Tests.**
   - The one-lit-voxel test (`mesh.rs`, `at(centre - 0.5)`) fails under the old blend.
   - The perception floor, the content bounds and the day mix are each tested in their module, with no server.
   - The seam loop alone would also pass the old blend, which is fine alongside the one-lit-voxel test.
