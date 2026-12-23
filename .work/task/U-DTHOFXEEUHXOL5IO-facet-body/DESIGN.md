# A body's box on facets

How an actor's box walks, lands, stands, jumps and steps up on faceted ground (D-BBQJOQ6UQIO44Q34).

"Checked" below means run in a throwaway prototype on gpc21, on the trial's own field with its nodes rounded to whole numbers. Its source and its last results are in `/scratch/agent1/mork/facet-body/` (`U-DTHOFXEEUHXOL5IO-design-proto`, `…-design-results.txt`). "Inferred" means nobody has run it.

## The design in short

- The box stays an upright box and still moves one axis at a time. On facets, each move is an exact sweep in whole numbers.
- A facet of 50 degrees or less is a floor. A steeper one is never a floor: it is a wall to a body that walks and a slide to one that falls.
- A walking body is lifted over a floor-like facet by no more than the limit allows for the distance it goes, and is set down again on what bears it.
- A step up is given by counting voxels built above or dug below the natural ground, not by height.

## Cost limits

Written and committed (42f7f013) before any of the new step was run, so that no figure of it could shape them.

**256 hunters: the step may add at most 1.3 ms to the tick's CPU p99, over today's step of the same bodies.** The tick's budget is 8 ms p99 on the reference machine. The newest recorded P256 with its burst stands at 5.31 ms there on the performance governor (run 20261223T195613Z-scenario-world), today's step included. That leaves 2.69 ms, and half of it is the most the ground may take: bashing, corpses and the wire of the new ground want the rest. It comes to 5 µs a hunter over today's.

**One player: a step takes at most 15 µs at p99.** The server steps few players, so the bound comes from prediction, which steps again every input the server has not answered. A connection of 250 ms has some 12 of them at 30 Hz. All of them together may take 2 % of a frame at 120 Hz, 0.17 ms. The 2 % is a choice, not a record.

**What disproves them.** Either figure over its limit on the reference machine. Over twice the limit the task stops and goes back to the design: at 2.6 ms the horde has no headroom left at all.

No recorded figure isolates today's stepping of 256 hunters on the performance governor. The gate run therefore measures both steps side by side.

## 1. What a box meets

| Voxel | Solid |
|---|---|
| marked whole | its cube |
| marked empty | nothing |
| unmarked | the part of its cube where the field's depth is above zero |

The field is linear in each of a cell's six tetrahedra, so an unmarked voxel's solid is at most six convex pieces, each cut by one plane. At a seam each voxel follows its own row of the table: a natural voxel beside a dug one ends in an upright cut face. A chunk border is no seam at all, because a cell lies within one chunk and both chunks compute the border's nodes from the same seed.

**A body overlaps the ground** when its open box and a piece share volume, so a box that only touches is clear. For one tetrahedron the question is the greatest depth on the box clipped to the voxel (or to the whole cell where nothing in it is marked) and to the tetrahedron. The tetrahedron only orders the three coordinates, so the greatest depth lies at a point whose coordinates are all bounds of the clipped box. It is found in a few integer operations with no rounding. *Checked:* two million random cases agree with a brute search.

**A sweep** along an axis asks the same question of the volume the box newly enters. That volume only grows with distance, so its greatest depth does too, and the first contact is found exactly by halving.

Why nothing passes through or sinks in, at any speed: a move ends at the largest whole distance whose entered volume is clear. If the box was clear before the move it is clear after it, and every move of the step is such a sweep. Speed only makes the volume longer. *Checked:* no overlap in 4.4 million ticks on the trial's rough and calm fields, untouched and with 20,000 edits each, nor in 2.4 million ticks in a foam of random nodes full of roofs and pinches. Both included throws of up to 64 m/s an axis; the foam was run with three body sizes.

Not sticking has no such proof. It is argued in sections 2 and 4 and rests on tests.

A body that starts inside the ground (an edit raced it) is held only by what it would newly enter, so it can leave and cannot go deeper.

*Alternatives.* Sampling points of the box is cheaper but passes thin slivers and edges, and no density of samples is a proof. Sweeping along the slanted path, or a general convex solver, needs divisions and tolerances, and tolerances are what makes a body stick or sink. A capsule or a single foot point changes what fits through a gap and says nothing of the box, which is what this task has to show.

## 2. Standing

**What bears a body** is what stops a downward sweep: a cube, a cut floor, a ladder's top, or a facet within the limit. If several stop it at the same distance, one that bears is enough. So two facets, a ridge narrower than the box, and a facet beside a cube need no rule of their own.

**A walking body follows the ground.** After each leg it is swept down by at most the leg's length times the limit's tangent, and put down if something there bears it. Without this, walking downhill would be a row of small falls in which a player cannot jump. It has to happen after *each* leg: with it only at the end of the tick, 9 to 28 % of rows one block high held a body sliding along them. Off a cliff or a block nothing is found within that reach and the body falls, as today.

**A wedged body stands.** Between two steep facets, or a steep facet and a cube, nothing bears and nothing gives. A body that sinks less than 1/256 m in a tick is taken to stand, or it could never jump out. From rest, a free slide at the limit sinks four times that in its first tick. *Checked:* of some 12,000 roaming bodies 12 could not leave where they were. All 12 were in dug ground, came to stand, and jumped to full height. The strewn pits are 1.5 m deep and a jump rises 1.3 m, which explains them, but each pit's walls were not checked.

**The questions beside the step** use the same two operations: "overlaps nothing" is the overlap test, "something bears it" is a downward sweep of one unit. A mob's promotion and a change of mode therefore cannot disagree with the step. This removes the trap of L-6FAJBNIF3TNMU2FA, where a second way of summing gave a second answer.

## 3. The step up

**The rule.** Every floor has a level: how many voxels it was built above the natural ground of its column, or dug below it.

- Natural ground is level 0, and so is a natural voxel made whole.
- A placed block's level is the number of voxels from it down to the first whose middle the field fills, itself included.
- A cut floor's level is minus the number of dug voxels above it. Where the columns under the feet differ, the deepest counts.

A walking body that is blocked, and that the slope rule does not carry over, steps up if it lands on something that bears it, the rise is under two voxels, and one of these holds:

1. the level rises by exactly one, whatever the height, from a floor less than two from the natural ground;
2. the level stays the same and either floor is a whole cube or a cut one;
3. it stands on a built or cut floor and the rise is at most content's `step_height`.

The third keeps today's rule indoors, where every rise is a whole voxel. The count stops at two, which stands for two or more, so it costs a few voxel reads, and only when a body is blocked. That is why the first case leaves out floors that far from the ground: a difference between two such counts means nothing.

The step is tried by lifting to the next voxel layer and then to just under two voxels, going on, and sweeping down. The second lift must not be exactly two voxels: a cut floor lies on a layer, and a natural rim 0.5 to 0.75 m above it was missed in the prototype for that reason.

*Checked, player's box, no jump:*

| | under 12° | 12–28° | over 28° |
|---|---|---|---|
| one block walked up, rough / calm | 100 / 100 % | 100 / 99.95 % | 99.4 / 99.85 % |
| two blocks walked up, rough / calm | 0.06 / 0 % | 0.03 / 0 % | 0.14 / 0 % |
| row of ones walked up while sliding along it, rough / calm | 100 / 100 % | 100 / 100 % | 99.8 / 99.9 % |
| row of twos got onto, rough / calm | 0.3 / 0 % | 1.7 / 0.1 % | 13.2 / 8.5 % |
| hole one deep walked out of, rough / calm | 99.4 / 100 % | 97.8 / 99.9 % | 79.4 / 87.6 % |
| hole two deep walked out of, rough / calm | 7.1 / 0.5 % | 15.7 / 9.0 % | 31.7 / 32.9 % |

The degrees are the land's lean without its noise. A walk that never reached the block is not in the table. For comparison, no single step height does it: 0.6 m fails 27 to 31 % of single blocks, and 0.75 m still fails 3 to 7 % and lets 3 to 7 % of twos through.

**Where it does not hold.**

- *Twos that are got onto.* No step from the ground onto a row of two was ever given. In the runs of single stacks all 11 cases were ground that came within 0.10 m of the top, so the slope rule carried the body on. For the rows this is inferred: a row across a slope has columns whose tops the ground beside them reaches. A wall is as high as the ground beside it lets it be, and no rule of the step changes that.
- *Holes two deep.* Some are one deep on their lower side. Inferred, not traced.
- *Holes one deep that hold a body.* Those traced had a rim steeper than the limit, which does not bear. A jump gets out.
- *A hanging block.* The prototype counted cubes, not voxels, so a slab hanging one voxel above the ground counted as one. The rule as written makes it two. That difference is not checked.
- *A block in a hollow, two blocks set in steps, a block against a steep facet.* By the rule: one; one and then one more; one, if the body can stand in front of it. Each needs its own test.

**For the owner's rule this means** it holds on gentle ground, for a player and for a mob sliding along a wall. It changes D-4DJW22T654YXHX4K, which goes by the rise. The mobs' own boxes and speeds have not been run through the table.

*Alternatives.* A step height: see the figures. Counting in blocks as if the ground were cubes: natural ground itself climbs a voxel every other step at 27 degrees, so a block on a slope counts as two. Levelling the ground round a placed block: it changes what the owner said yes to.

## 4. Steep ground

**The rule: a facet steeper than the limit never bears a body.** Everything else follows.

- *Going up:* it is a wall. What is left of the walk is turned along the facet's level line, and the axis that leads away from the facet goes first, so the body slides along instead of stopping dead.
- *Going down:* the body is no longer borne. It falls, and the facet turns the fall into a slide, until something bears it.
- *Jumping:* a sliding body cannot jump. A jump from good ground may cross a steep piece, and lands on it as a fall does.
- *Falling onto it:* the part of the fall that goes into the facet is lost and the rest goes on along it.
- *Alternating facets:* each is judged alone. A steep one is crossed by jumping or by the momentum of a fall, never by walking. An average over a distance would depend on speed and heading, and would let a player zigzag up any slope.

The comparison needs neither angle nor root. The depth's gradient is three differences of nodes, and a facet is within the limit when it faces up and `(gx² + gz²) · 65536 ≤ T · gy²`, where `T` is the tangent squared times 65536: 93,080 for 50 degrees. Content states degrees. The server turns them into `T` once and sends `T`, so no client computes a tangent.

The lift of a leg is not itself the limit. A leg along x and one along z can together rise more steeply than either. What enforces the limit is that the leg must end on something that bears.

Checked, 20 m walks straight ahead without a jump, held up for over 0.7 s:

| steepest land on the way | rough | calm |
|---|---|---|
| 12–24° | 3.3 % | 0 % |
| 24–36° | 10.1 % | 0 % |
| 36–48° | 25.8 % | 3.1 % |

Only 12 walks kept to land under 12°, too few to say anything.

Allowing steep pieces of up to 0.5 m to be walked over changed none of this by more than a few tenths of a per cent, so there is no such allowance. On rough hills people will have to look for a way or jump. That is a matter for the field's roughness, not for the step.

A walking body keeps its level speed uphill, as it does on steps today, so at 50 degrees it moves 1.56 times as fast along the ground.

## 5. Tunnels, roofs, edges and gaps

A roof is a facet that faces down, met by the same sweeps: it stops a jump, limits the lift, and is a wall to the head. Three consequences:

- A step needs room for the body raised by the step on *both* sides of the riser. In a stepped tunnel 2 m high a body of 1.8 m does not get up a voxel. Cubes do the same today.
- Where roof and floor both fall away, the head meets the roof before the feet have gone down. The body gets as far as its headroom allows, is put down, and goes on with the rest of the walk, at most four times a tick. The prototype does not do this: it goes on in the next tick, more slowly. Only a test in a low sloping passage can show whether four is enough.
- The lattice is 2 m wide, so a natural passage lower than a body is a pinch in a larger one, not a long crawl. Low tunnels are dug, and those have cut faces.

Cliff edges need nothing special: a corner on the edge bears the body, as today. A gap is passed exactly when the box fits. There is no skin any more, so a player 0.6 m wide enters a gap of 0.6 m and not one of 0.5 m.

*Not checked:* no scene in the prototype was a low tunnel or an overhang as such. The foam covers them for sinking and passing through, not for how well one gets along.

## 6. Numbers

| Quantity | Type | Why |
|---|---|---|
| node depth | `i16`, 1/256 voxel | what the field is rounded to already; ±128 voxels, clamped |
| lengths and places in the step | `i32`, 2⁻¹⁴ m (0.06 mm), from the body's own chunk | a cell is 2¹⁵ of them, and from the body's chunk nothing overflows |
| depth on a box | `i64`, 1/256 voxel times 2¹⁵ | products of the two above, exact |
| slope | `i64` | exact, section 4 |
| velocity | `f32`, as today | acceleration and wishes are today's arithmetic |
| the state's position | chunk and `f32` offset, as today, always a multiple of 2⁻¹⁴ m | a chunk is 2¹⁷ of them, so an `f32` holds each exactly |

A tick turns velocity into a whole distance once per axis, by cutting off the fraction. From there to the new position nothing rounds, so the order of arithmetic cannot matter and a chunk's border adds nothing. The wire already sends the body exactly, so it stays as it is. A position from elsewhere (a save, a spawn, a grant) is put on the grid when it enters, and then asked whether it overlaps.

**The skin goes.** It kept a rounded sum from ending inside a face, and no sum is rounded now. `off_the_seams` loses its reason with it.

**Depths** are kept per chunk as its own 5×5×5 nodes, 250 bytes, borders included. A cell then never waits for a neighbour. The copies cannot drift apart, because an edit marks voxels and never changes a node.

**Edits.** One act marks up to seven voxels: a dig takes its slivers with it, and a placed block makes the ground under it whole. Prediction has to lay all of an act's marks over its replay, or none, and must get them from the same function as the server. Today's table keeps one voxel for each build. In this task the overlay is a test's; the client's is slice/faceted-ground's.

A placed block's ground may rise by up to a quarter of a metre into the feet of somebody standing there. The judge must ask `stands_in` of every voxel an act makes whole, not only of the block's.

*Alternatives.* `f32` planes need a tolerance and one fixed order in every caller, which is what L-6FAJBNIF3TNMU2FA warns of. `f64` moves the problem without ending it. Fixed-point velocity as well would be tidier, but would change the wire and content for no fault anyone has seen.

## 7. Cost

Counted over 184,320 steps each of walking bodies, with no jumps:

| a step | today | rough | calm |
|---|---|---|---|
| voxels read | 7 | | |
| sweeps, mean / median / p99 | | 14 / 8 / 67 | 10 / 8 / 67 |
| cell visits, mean | | 31 | 22 |
| different cells, median / p99 / most | | 4 / 12 / 12 | 4 / 9 / 12 |
| tetrahedra, mean | | 150 | 99 |
| time on this loaded host | 0.2 to 0.5 µs | 3.0 µs | 4.1 µs |

These times judge nothing. Runs of the same code differed by nearly two times, and both sides read a flat array, not the server's store of chunks. They say only that the plain version adds about 3 to 4 µs a step here, or 0.7 to 0.9 ms for 256, which is the order of the limit and not ten times it.

| Choice | Saves | Costs | Verdict |
|---|---|---|---|
| Gather the cells the step can reach once, then sweep over that | most of the chunk lookups: 31 visits become 4 to 12 | a fixed array on the stack; its reach must be proven (a cell outside it counts as solid) | do it first |
| A flag for each cell: all solid, all empty, mixed | the nodes and tetrahedra of most cells | two bits for each of 64 cells, 16 bytes a chunk | do it; the prototype has it |
| A flag for each chunk: no surface and no marks | the cell loop in deep rock and open air | one bit | do it with the cells' flags |
| Skip the shorter tries where the first contact is a steep facet or a cube's side | much of the tail of 67 sweeps, which is bodies pressed against something | a branch; the body may stop a little short of a steep facet | try it, and count |
| A body at rest whose cells did not change is not swept | nearly all of an idle body's step | a stamp of edits to compare | only if a gate needs it: hunters move |
| Solve the first contact directly instead of by halving | up to 15 evaluations a contact | a division and its rounding to prove | only if a gate needs it |
| Today's step where a neighbourhood holds only cubes | the tetrahedra there | two steps whose answers must agree at the seam | no: cubes are already the cheap piece here |
| Step far hunters every other tick | half | jerky mobs, and jumps on promotion | no |

## 8. The reduced tier

A mob there should ask the same sweeps of the same cells. Its ground then differs from the near mob's in where cells come from and in nothing else, and it cannot jump when a player comes near.

- *What it reads:* the eight nodes of a cell, and the marks saved for its chunk. Where nobody holds the chunk the nodes come from the generator, a pure function of seed and place, so a cell costs at most eight evaluations and no voxels.
- *The bound* becomes a count of cells and not of voxels, as reads are what the tier's budget counts. A walking step met 4 cells at the median and 12 at most. How many cells a tick 500 voxel reads are worth can only be said once the generator's integer nodes exist.
- *The memo* keeps cells instead of voxels: 64 cells cover what 4,096 voxels do now.
- *Longer pieces:* the tier moves a body several ticks' way at once. The sweeps are exact at any length, but a lift over a long leg can pass over a dip, so a piece should be at most half a cell, 1 m.

## 9. Who asks the step and its questions

| Caller | Asks |
|---|---|
| `server/src/sim.rs`, player and `step_mob` | `step`, `stepping_mode`, `jump_clears_step`, `held_to_speeds`, `StepBox::of` |
| `server/src/sim/reduced.rs` | `step` (falling), `overlaps_solid`, `rests_on` |
| `server/src/actors.rs`, rejoin and spawn | `overlaps_solid`, `rests_on`, `stand`, `reach_columns` |
| `server/src/nav/graph.rs`, `nav/class.rs` | `Collider` directly (routes, off for the zombie) |
| `server/src/residency.rs`, `residency/step_box.rs` | answers `Solids` and `Ladders`; the box a step reads |
| `core/src/world/slope/reach.rs` | the step's reach, for `StepBox` |
| `core/src/predict.rs`, `predict/view.rs` | `step` and `stepping_mode` in the replay, over predicted edits |
| `core/src/build.rs` | `stands_in`, for the server's judge and prediction's |
| `core/src/movement/climb.rs` | `Collider`'s slide, rest and overlap, on ladders |
| `capi/src/actors.rs`, `capi/src/remotes.rs` | the ladder seen; easing of a step |

What changes for them later:

- `StepBox` must allow for a lift of two voxels and the reach of following the ground.
- A mob jumps only over what the step refuses, so `jump_clears_step` must ask the step and not the step height.
- D-BWD3ZZNLOFHRNKOO eases a rise of up to a step and takes a higher one for a teleport. That bound becomes two voxels.

## 10. Proof beside main

**Where it sits.** A new module, `core/src/movement/facets`, with its own trait for ground that answers with cells. Nothing in the server, the client or prediction calls it. `core/src/movement.rs` is not edited except for the line that declares the module, and what the module needs from it is reached from there. That main's step is untouched is shown by that diff and by main's own tests of it.

**What it runs on.**

- Two patches of the trial's nodes, rough and calm, each 64 by 32 by 64 voxels and holding the cave's mouth or the overhang, as `i16` files of about 5 kB. A throwaway program writes them from the trial once, and none of its `f64` code comes along. The files hold nodes only: the acts are written out in the tests as marks.
- Foam: nodes from an integer hash of a seed, for the random check.
- Small hand-made cells for the table: one plane, a ridge, a valley, a roof.

**Server and prediction.** Two grounds hold the same nodes and marks, one as a store of chunks and one as another store with an overlay. The same inputs run through both, with an edit arriving in the middle and the replay starting from an earlier state. The states must be equal bit for bit. Another host is CI's Windows build, against a hash of the walk kept in the test.

## 11. Tests

Each is first run with its fault put in, and must fail.

| Test | Place or claim | Fault it must catch |
|---|---|---|
| greatest depth against a brute search, random | exactness | one tetrahedron's axes swapped |
| the box is clear after every step, random walks on both patches and in foam, all habitus | no sinking, no passing through | a sweep that samples only its end; a contact one unit too far |
| a fall and a run at 64 m/s onto a sliver, an edge, a roof | speed | the same, seen without luck |
| a stand on a facet, two facets, a ridge narrower than the box, facet and cube | standing | bearing judged under the middle of the feet |
| a natural voxel beside a dug one, a cube beside a facet, on and off a chunk's border | seams | a marked voxel read as field; a border's nodes taken from the wrong side |
| a walk down 45° stays grounded and can jump every tick | following the ground | put down only at the end of the tick |
| 49° is walked up and 51° is not, on eight headings | the limit | the limit taken for each axis alone |
| a body pressed at 45° on a steep facet turned from the axes moves along it | sliding | no turn along the level line; the wrong axis first |
| a fall onto steep ground slides to the foot and then stands; no jump on the way | steep, falling | a steep facet that bears |
| facets of 45° and 55° in turn: walking stops at the steep one from below and slides over it from above | alternating | an average over the leg |
| a body wedged between two steep facets jumps out | sticking | the 1/256 m rule left out |
| one block, two blocks, in twelve heights over the ground, four sides, both patches, player and all mobs | the count | a step by height |
| the same in a hollow, set in steps, against a steep facet, hanging by a voxel | the count's corners | cubes counted instead of voxels |
| rows of one and of two, pressed on at 45° | a mob along a wall | put down only at the end of the tick |
| holes one and two deep, floor on and off a cell's border | dug ground | the level taken from the cell and not from the voxel under the feet; the second lift of two voxels |
| a dug tunnel 2 m high, level and stepped; a natural passage sloping down; under the overhang | low tunnels, roofs | no going on after the roof; a lift that ignores the roof |
| off a cliff: grounded until the last corner leaves | cliff edges | following the ground without a bound |
| a gap one unit wider and one narrower than the box | gaps | a skin left in |
| a block's ground made whole under somebody's feet; a body inside the ground can leave | edits | the judge asks of the block alone |
| the replay equals the server's step, edits in the middle, two stores | determinism | half of an act's marks laid over |
| the walk's hash, on Linux and Windows | another host | a rounding order that differs |
| every step reads only within its declared box | the gathered cells | reach short by one voxel |

Random checks run with a fixed seed in the suite, and longer by hand with others.
